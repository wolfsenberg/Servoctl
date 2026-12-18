# servoctl — how it works inside

For whoever maintains this. The user guide is GUIDE.md.

## The parts

| File | What it is | Depends on |
|---|---|---|
| `protocol.rs` | The Feetech STS wire format: packets, registers, encodings. Pure functions. | nothing |
| `bus.rs` | `trait Bus` and the real serial port. Retries, timeouts, echo stripping. | protocol |
| `sim.rs` | A simulated bus of physically modelled servos, on a clock the caller advances. | protocol, bus |
| `motion.rs` | `Axis`: one joint's setpoint generator. Pure, no bus, no clock. | nothing |
| `arm.rs` | The settings file: joints, calibration, leader pairing, tuning. | protocol |
| `controller.rs` | The control thread: the tick, commands, programs, safety, connection. | all of the above |
| `calib.rs` | Calibration: measuring (automatic, by hand) and storing. `impl Controller`. | controller |
| `diag.rs` | The hardware report. `impl Controller`. | controller |
| `app.rs`, `theme.rs` | The window (egui). Sends `Command`s, draws a snapshot (`Shared`). | controller types |

The window and the control thread share nothing but a command channel one way and a snapshot behind
a mutex the other. The window can freeze without the arm noticing; the arm's bus can stall without
the window noticing.

## The tick (100 Hz)

1. `read_feedback`: one sync read of every servo's status block (position, speed, load, voltage,
   temperature). Speed is taken from successive positions.
2. What each joint should do: keys set `Drive::Jog`, a pose sets `Drive::Goto`, a program (dance,
   check, self-calibration) drives its joints, the leader arm sets a `Goto` every tick.
3. `stream`: every powered joint's `Axis` is advanced by the tick's real `dt` and the goals are sent
   in one sync write (`Acceleration` 254, `Goal_Position`, `Goal_Velocity` 0).

Between ticks the thread waits on the command channel, so a command is handled when it arrives; a
jog also steps and writes its own joint immediately (`kick`).

Time inside the loop is `self.t`, advanced by `dt`. Real `dt` on an arm; whatever a test says in a
test. Nothing in the control logic reads the wall clock.

## Why the path is planned here

Up to 0.5.1 the servo was given a far goal with a speed and an acceleration and left to plan the
move. That depends on what the firmware does between one goal and the next (restart the ramp? carry
its speed over?), which is not documented and cannot be observed. Streaming small steps makes the
servo a plain position follower, which is the one thing every firmware does the same way, and is
what LeRobot does with this arm.

## The three rules of an `Axis`

* Its speed changes no faster than `accel` (starting) or `decel` (stopping, 2.5 times brisker).
* It stays inside `[lo, hi]` and slows in time to stop exactly on a limit.
* It is never more than `lead` (8°) ahead of the measured position. This is what bounds the run-on
  after a key is let go, makes a blocked joint detectable (`held_back` and standing still), and
  makes "faster than the servo can go" degrade into "as fast as it can".

On release the setpoint is also pulled back to within a small allowance of the joint and its speed
capped at the joint's measured speed, so the joint stops on its own momentum and nothing more.

## Calibration

Everything is measured with `Homing_Offset` = 0, where a reading is the encoder. Then
`store_calibration` writes offset, min and max in one go, reads the registers back, and checks that
the reading changed by exactly the change in offset. If it did not (a servo that ignores the
register), the old offset is restored and the zero is kept in `ServoCal::zero_counts` instead.

The offset is the middle of the travel minus 2048, so its magnitude is at most 2047, and the travel
lies inside 0..4095 of the encoder; therefore every reading in the stored frame lies inside 0..4095
with plain subtraction. Whether a given firmware would wrap an out-of-range reading round the turn
is never relied upon. (The hardware report tests it and says which it is.)

Automatic measuring is a state machine per joint (`Stage`: Down, BackToRest, Up, Home) driven by
`Drive::Jog` at 45°/s with a 4° lead and a torque limit scaled to the supply voltage. An end is
"asked on, and no progress for 0.4 s". The result is refused when it is under 60% of what the SO-101
model gives for a joint of that name.

## Safety, in one place

| Event | What happens |
|---|---|
| Space | Moving joints are frozen at their measured position with no ramp; standing joints are not touched; nothing is accepted until Enter |
| Key released, window unfocused, window frozen (0.3 s) | The setpoint ramps to a stand |
| Self-calibration with the window gone | Ended; the arm goes to rest (`rest_after_fault`) |
| A spray (`spray.rs`, `Program::Spray`) | A latch like the dance. `spray.rs` holds a planar model of the SO-101 (`SHOULDER`, `UPPER_ARM`, `FOREARM`, `TOOL`; `tip_at`, `angles_at(r, z, lean)`) and `spray_geometry` maps its angles to this arm's servos (base sense assumed, shoulder/elbow sense and anchor read off the rest end of their travel, two config switches to turn them round). The tool goes round a `Thing { near, radius, wide, low, high }` in front of the base on an oval, over the three parts of it in `ARCS_DEG`; the base's facing and `sweep_deg` come from the two angles in the config (`pan_from`, `pan_to`), and `Geometry::thing_for_sweep` bisects on the oval's width for the least wide `thing(wide)` whose `base_turns()` reaches that sweep. `thing(wide)` searches for the biggest one every point of which is reachable between `FLOOR_M` and `TOP_M` (servo rooms, `FOLD_M`..`STRETCH` of the arm's length, `NEAREST_M`, with `TURN_ROOM_DEG` to spare at the edges), the tool level (`lean_at(z)` is nought while `TIP_DEG_PER_M` is). Each place is a `Sheet` (the oval's part laid flat: metres across, by arc length, and metres up). `start_spray` writes one loop as legs: `Motion::Move` (joint by joint: to rest, getting there with the roll turned, the gripper opening and shutting) and two `Motion::Trail`s a place: the strokes across joined by `hairpin`s (out beyond the edge by depth × (1 − p²) while moving over to the next stroke by a smooth step, resampled evenly along its length), and the strokes up and down likewise, each a list of `Piece`s (`Line`, `Curve`) with a label and the piece its pass begins with. `plan()` samples a trail every `PLAN_STEP_M`, limits the tool's speed at each step by the chosen `Pace` (one of `PACES`: tool speed, joint speeds, joint and tool push, travel speed and ramp): by its tool speed, by its joint speeds over the joints' slope, by its pushes over their bend, runs a forward and a backward pass for the pick-up of speed, and softens the corners; `Plan::along(t)` gives the place on the trail. Every tick `drive_spray` solves the four joints there and just before and after and drives them with `Drive::Follow`. It first checks that every joint it moves is answering, held, and has not been powered again since the leg began (`Spray.born`); if not, `Spray::take_up_again` queues a `detour` (gripper shut, back to the start of the pass, gripper open, the trail from that piece with a fresh plan) and it waits, helping as `auto_recover` allows. `lose_board` keeps the whole `Spray` in `spray_when_back` and `resync_torque` puts it back. The hold trim is not integrated while it sprays. It ends on `Spray(false)`, `GoRest`, the stop, or when its loops are done **Keeping to the mark** (`drive_spray`, on a trail): each tick the joint's reading is compared with `pose(plan(t))`. `Spray.lead[j]` (seconds) is adapted by `LEAD_GAIN·dt·error/speed` when the joint is moving (`LEAD_SLOW_DEG_S`), not straining and near, and the joint's `Drive::Follow` target is `pose(plan(t + lead·rate))`. The rest of the error is integrated into `Joint.trim` (`KEEP_GAIN` 4/s, ±`KEEP_MOST_DEG` 10°, not above `KEEP_LOAD` 70 %, not while held back); standing at a place the same against the setpoint with a 4-count dead band; trim is eased out everywhere else. `Spray.rate` slows the plan's clock (by moving `since` and `until` forward) when the worst joint is between `WAIT_FROM_DEG` 1° and `WAIT_FULL_DEG` 3° off, eased over 0.15 s, down to 0.2. **The stop** (`hard_stop`) takes a `Program::Spray` out, freezes the joints, calls `Spray::stopped()` (which re-plans the trail it was on from `along` and marks it `held`) and keeps it in `Controller.spray_stopped`; `Estop(false)` puts it back; `Spray(false)`, a release, a disconnect, a calibration or a new configuration drops it. **Gliding**: while on a trail `Controller.gliding` holds the four ids and `stream` sends `goal_block(0, goal, 1.25·|axis.vel| + 40)` for them; `Spray.dragging` counts time a joint is over 5° behind under 50 % load, and 0.3 s of it sets `glide_refused`. **Measured and learned** (beta.26): `Meter` (per place: mean and worst tool error in mm, stutters = a joint moving ≥ 2 counts against a plan moving ≥ 1 count a tick) is closed into `last` at the end of each loop; `Spray::stats()` → `Shared.spray_stats`. `Learnt` per (place, road): `add` (counts, every `LEARN_STEP_M` 4 mm), error notes, `strain` bins; `learn()` adds `LEARN_GAIN` 0.5 × mean error, three 1-2-1 passes, clamp ±5°, halves near strained bins and wholly if the road got worse; applied as `target + add.at(plan.along(t + lead·rate))`; only from roads run whole (`clean`). |
| The picture of the spray (`scene.rs`) | The Spray tab's live view in three dimensions. It only draws: `scene::Scene::show` is given the settings, where each servo is and `Shared.spray_at` (the loop number, the place, which road and how many metres along it), and does the rest itself. The layout comes from `spray::picture(&ArmConfig)`, which calls the same `geometry_of` and `layout` the control loop lays its trails with and samples the pieces into `Road`s of `Stretch`es; it takes about 0.17 s, so it runs on its own thread when the settings change and the last picture is drawn until it arrives. The arm is `spray::skeleton(geometry.angles(positions))`. A `Camera` (round, up, far, aim) and a `Lens` put points on the screen; everything is drawn with egui's painter (lines, and `Mesh`es for the body of the thing, the bands of paint and the cone), about 700 shapes and half a millisecond a frame. What has been sprayed is a high-water mark per place and road kept in `Scene`, so it survives a pass being taken up again. The control loop never waits for any of it. `Shared.stamp` is the instant of each publish; `Scene` keeps the last two samples and `present(now)` carries positions and `along` on from the last by `min((now − t1)/(t1 − t0), 1.5)`, or not at all if the samples are over 50 ms old or oddly spaced. |
| Anything going wrong during a dance | The dance is a latch and stays on: `rest_after_fault` returns at once; `drive_dance` marks the joint out, has it held again when allowed, and eases it back in (`Dancer::since`/`walk`, `Joint::born`); heat halves the size (`Dance::calm`); a lost board sets `dance_when_back` and the dance restarts when servos answer. Only `Dance(false)`, `GoRest` and the stop end it; move keys, Home and the mode switch are ignored |
| A servo's torque found off (restart, protection) | Its setpoint is dropped; it is held again, three times a minute at most, not while hot; the arm goes to rest |
| A servo stops answering (3 missed replies) | Its setpoint stands still; the held joints go to rest; it is owed a rest (`owed_rest`) and follows when it answers |
| Leader arm lost | Keyboard mode; the follower goes to rest |
| A reading outside 0..4095 | The joint is not powered or driven until calibrated |
| Board gone (30 failed ticks) | Everything about the bus is forgotten; reconnects by itself; if the arm was held (`rest_when_back`) it goes to rest once servos answer again |
| Any of the above while stopped (Space) | Nothing moves, then or after Resume |
| Program closed, Disconnect | Servos are left holding |

## Testing

`sim.rs` models each servo as a DC motor behind a proportional-derivative loop: push proportional to
the error up to the torque limit, falling off with speed, scaled by the supply voltage; static and
sliding friction; a steady load; end stops; the overload protection; and a frame with no wrap.
`controller_tests.rs` runs the real controller against it in simulated time. `--mock` runs the same
simulation in the window, as a small arm with ends, weight and a 5 V supply.

What the simulation cannot tell: the real firmware's quirks, the real adapter's latency, the real
arm's geometry. That is what the hardware report is for.
| Servo response and recording (`controller.rs`, `record.rs`, beta.26) | `apply_response` writes 85/81 (`fast_response`: 0/1, else 254/20) on connect, in `set_torque(true)`, in `apply_strength`, and `keep_response` checks one servo every 300 ticks; `stream_acceleration()` is 0 when fast. `phase` (reg 18) per servo: `speed_units` divides by 50 for bit 2, `no_speed_limit` avoids 0 for bit 3. `tool_speed_ceiling` scales `go_together`'s top so the FK tip speed stays under 0.88 × `AUTO_TOOL_M_S`. `record::Recorder`: bounded `sync_channel` (1000 rows) to a writer thread, `try_send` from the loop. `record::lerobot_calibration` maps zero and range to LeRobot's 2047-centred readings. |
