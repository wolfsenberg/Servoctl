# servoctl v0.1.0 — speed and compatibility audit

Measured on 2026-11-06 on the Linux build, running against the simulated bus under a virtual display
with **software** OpenGL (Mesa llvmpipe), which makes the drawing numbers pessimistic. Where a number
could not be measured here it is calculated and marked so.

## 1. Speed

### Startup
| | |
|---|---|
| Launch → window on screen | **40–58 ms** (three runs) |
| Loading screen | 1.4 s minimum, then until the board search ends (max 8 s; a Continue button after 2.5 s) |
| Board search, real hardware (calculated) | one broadcast ping per adapter port, 150 ms listen each: **~0.2 s per port**, so 0.2–0.6 s typical |

### The control loop (the part that moves the arm)
| | |
|---|---|
| Tick | 10 ms, fixed; its own thread, independent of the window |
| Measured rate on the mock | **100 Hz** (test asserts 95–105) |
| Worst tick lateness against schedule | **< 5 ms** (test asserts; measured 0–2 ms); shown live in the second row's tooltip |
| CPU of the bus thread | **0 %** at idle and during a three-joint jog (`top -H`) |
| Bus time per tick on the mock | ~0 ms |

**Bus time per tick on real hardware (calculated at 1 Mbaud, 6 servos):**

| Transaction | Bytes | Wire time |
|---|---|---|
| Sync read request (reg 56–66, 6 IDs) | 13 | 0.13 ms |
| Six status replies, 17 bytes each | 102 | 1.02 ms |
| Sync write (goal block, 6 servos) | 56 | 0.56 ms |
| **Total per tick** | 171 | **~1.7 ms of wire time** |

Add the USB adapter's turnaround: the Waveshare board's CH343 delivers serial data in ≤1 ms USB
frames, so a read transaction costs **~2–3 ms** end to end and a tick uses **~3–4 ms of its 10 ms**.
An FTDI adapter at its default 16 ms latency timer turns every read into **~17 ms** and the loop
drops to ~50 Hz with 7+ ms lateness — the second-row tooltip shows exactly this, and the guide says
how to set the timer to 1 ms. The loop degrades gracefully: a late tick resynchronises rather than
bursting.

### Input → motion latency (calculated from the design)
| Stage | v0.1.0 worst | v0.2.0 worst |
|---|---|---|
| Key event → the window handles it | 16 ms (held for the display's next frame) | ~1 ms (vsync off: handled on arrival) |
| Command → acted on by the control thread | 10 ms (waited for the next tick) | **0.3 ms measured** (the thread waits on the command channel itself) |
| Goal on the wire | after that tick's 3 ms read | at once: one sync write, about 0.3 ms at 1 Mbaud, plus the USB frame (1 ms) |
| **Key press → goal in the servo** | **~30 ms** | **~3 ms** |
| Six-servo sync read, bytes on the wire | 4.2 ms (1.2 ms of bytes + six servos each waiting 0.5 ms to answer) | 1.2 ms (reply delay set to 0) |
| Servo position → shown on screen | tick 10 ms + frame 16 ms + 80 ms easing | tick 10 ms + redraw 10 ms, no easing |

What is left is the USB adapter's own millisecond and the servo's physics: a motor cannot be at speed
in no time, and the 0.12 s ramp is chosen, not waited for. The table is the design's worst case; the
0.3 ms is measured on the simulated bus (`the_real_thread_acts_on_a_key_at_once`), the USB and
servo figures are from the protocol's byte counts and the registers' documented units, not from a
scope on a real arm.

### Leader → follower
Leader read and follower write are in the same tick, so the follower lags the leader by **one tick
(10 ms) plus the servo's tracking**. The follower's speed is set to close the gap in two ticks, capped at
the servo's 3000 counts/s (~264 °/s).

### Drawing
| | |
|---|---|
| Window frame rate | 60 fps (vsync); repaints are requested every 16 ms whether or not anything changed, so the cards are never stale |
| GUI thread CPU with **software** OpenGL | 10–20 % of one core (llvmpipe threads another 80 % each — this is the virtual display's cost, not the app's) |
| GUI thread CPU with a real GPU (expected) | a few percent; egui draws ~6 cards and a side panel |
| Memory (RSS) with software GL | 116 MB; a real GPU driver typically halves this |
| Binary | 9.8 MB (panics unwind so the loop can be caught), statically linked Rust with its two fonts embedded, no runtime |

### Capacity
The sync read grows by 17 bytes per servo and the sync write by 8. At 1 Mbaud the 10 ms tick has room
for **~20 servos at 100 Hz** with USB overhead; the protocol allows IDs 1–252. The interface shows up
to 8 joints with key pairs; more than that get cards and arrows but no dedicated keys.

## 2. Compatibility

### Operating systems
| OS | Status |
|---|---|
| **Linux x86_64** | Built and tested here. The released binary is linked against glibc **2.17** (so it runs on anything from about 2014 on: Ubuntu 14.04+, Debian 8+, RHEL/CentOS 7+, Fedora, Arch) and needs only `libudev.so.1` (present on every desktop distro). X11 or Wayland. Full screen was run here on GNOME's own window manager (Mutter 46, Wayland, headless), on Weston and on X11 with Openbox: into it, out, and in again on each. Run here on Ubuntu 24.04 only; older systems are by the symbol versions the binary asks for, not by trying them. |
| **Windows 10/11 x64** | The released `servoctl.exe` is built here (cross-compiled, C runtime linked in). It imports only DLLs that Windows itself has (`kernel32`, `user32`, `gdi32`, `opengl32`, `setupapi`, `msvcrt` and the like): nothing to install. Run here under Wine as Windows 10 on the simulated arm: self-calibration, a whole spray, the live picture, the settings folder. **Not run on a real Windows computer, and never with a real servo board on Windows.** |
| **macOS** (Intel and Apple Silicon) | Builds from source; `serialport` and `eframe` both support it. Not tested. |
| **Linux ARM64** (Raspberry Pi 4/5, 64-bit OS) | Builds from source. Expected to run; the loop's cost is tiny. Not tested. |
| 32-bit systems, Windows 7/8 | Not supported (Rust toolchain and winit). |

### Graphics
OpenGL **2.1 or OpenGL ES 2.0** (egui's `glow` backend) — any machine from the last 15 years,
including Intel integrated graphics and software rendering (`LIBGL_ALWAYS_SOFTWARE=1` works, as this
audit shows). HiDPI scaling follows the OS; the A−/A+ text size is on top of that.

### Serial adapters
| Chip | Auto-detected | Notes |
|---|---|---|
| WCH CH340 / CH343 (Waveshare Bus Servo Adapter) | yes (VID 1A86) | best latency; the board the project was written against |
| Silicon Labs CP210x | yes (VID 10C4) | fine |
| FTDI FT232 | yes (VID 0403) | set the latency timer to 1 ms (guide §9) |
| Any other USB serial chip | yes, after the three above | every USB serial port is pinged for servos; the one that answers wins |
| PCI / Bluetooth serial | no | choose the port by hand in the Connect box, or `--port` |

**v0.4.0** (2026-11-20). Faults. Automatic: a servo whose torque went off by itself is re-held at its
present position, at most 3 times in 60 s, not at 65 °C or above (resumed below 55 °C); overload or
overcurrent bits seen on two consecutive half-second looks while torque is on trigger a torque cycle.
On connecting, free servos are repaired if their operating mode is not 0, their limits satisfy
min ≥ max (and an open EEPROM lock is closed, silently). The check (`Doctor`) runs joint by joint as a state machine
in the control loop, so Space stops it: it writes back mode, limits and (for a calibrated joint) the
saved zero and travel, resets tripped protections, then asks for a 3° move at 70 °/s and calls the
motor working if it covered half of it. Tested on the simulated bus with a servo in mode 3, one with
a 10-count travel, one seized, one tripped and one absent: Repaired, Repaired, Needs you, Repaired,
Needs you. What it cannot detect: a fault the servo neither reports nor shows as lack of motion
(intermittent wiring, a worn gear that still moves 3° unloaded). Calibration is now a guided
assistant (four screens); the controller side is unchanged from 0.3.0. 48 unit tests. Not verified
on a real arm.

**v0.3.0** (2026-11-20). 0.2.0 was reported slower on the real arm. Nothing in the simulated numbers
explains that (same cruise speeds as before), so the causes are the things the simulation does not
model or that were chosen cautiously: the Smooth default halved the servo's position gain (a softer
loop answers more slowly and lags more under load), the goal velocity lost its 30 % headroom, Rest ran
at the jog speed (20 °/s when the speed was Slow), the hold trim crept at 26 °/s, and the window
redrew 100 times a second where it used to redraw 60, which on a machine without a real GPU makes the
whole program sluggish. 0.3.0: Factory gain is the default again, speeds are 30/120/240 °/s, every
ramp takes 0.10 s, Rest moves at 120 °/s at least, the trim at 70 °/s, and the window redraws 100
times a second only while something is moving (30 otherwise). On the simulated servo: cruise 30–32,
121–123, 243–244 °/s; coast after release 1.8°, 6.9°, 15.0°; return 0.1° or less; key to wire 0.4 ms.
Rest no longer blocks anything (test: a key works during a rest move, a joint held 17° short does not
keep it open, Rest can be clicked again mid-move). Dance: 43 figures, 21 s, clamped into each joint's
calibrated travel, back to the start within 1°, stopped by a key, by Space, by a 60 °C servo, or by
the window ceasing to confirm it. Whole-arm calibration: two commands (zero all, save all swept
limits). 44 unit tests. Not verified on a real arm.

**v0.2.0 — motion pass** (2026-11-20). The simulated servo used for every earlier test moved at a
constant speed with no ramp, so it could not show what a real STS3215 does; it now follows the
servo's trapezoid (acceleration register × 100 counts/s², goal velocity in counts/s, 1 ms steps) and
can carry a load that makes it settle short. On that model the previous build, at Fast, cruised
between 176 and 204 °/s (its goal sat inside the servo's own braking distance, so it surged and
sagged) and, when the key was let go, ran on 37° and came back 35° — the bounce. At Medium: 8° on,
8° back. v0.2.0 on the same model: 202–202 °/s at Fast, 100–104 at Medium, 19–21 at Slow; after
release 13.7° / 7.4° / 1.9° of coast on the ramp and 0.1° or less of return. What changed: the goal
sits 0.15 s of travel ahead and is moved on only when a quarter of that is used; the goal velocity is
the jog speed itself (it was 1.3× it); the acceleration is chosen per move so every ramp takes 0.12 s;
a release sends the point where that ramp ends, corrected for the age of the last reading; Home and
Rest are planned once with per-joint speeds and accelerations so all joints ramp and arrive together;
the emergency stop is the only thing that still says "be where you are, now". Servo tuning defaults
to P 16 / D 32 / I 0 (LeRobot's SO-101 values) and return delay 0. The hold trim brings a joint with
30 counts of sag back to within 3 counts of its target in the test. The model's one assumption that
matters: a servo given a goal inside its braking distance overshoots and returns. Verified through
the real serial path on the pty rig (ramp 0.117 s, brake 0.130 s over 11.5°, 0.08° past the goal).
Not verified on a real arm. 41 unit tests.

**Load and speed pass** (2026-11-09, revised the same day after a real arm bounced): the jog target
leads the servo by at least 5° (was 2°), because a loaded STS3215 settles 2–3° short of its goal
with a ~1° dead band on top, so a 2° lead produced no torque and the joint did not move at all at
slow speed; release pulls the goal to 1° ahead. Speeds stay 20/100/200 °/s with the 3000 counts/s
ceiling; acceleration register 60 for jogs and 50 for pose moves (was 40). A first revision with
300 °/s, acceleration 120 and a stiffened PID (P 48, I 8) made a real arm bounce and hunt and was
withdrawn; a saved choice of that profile is migrated back to Normal. *Strong* now means factory
gains, D 48, max torque 1000, overload threshold 100 %, written only when the servo is free. The
angle readout no longer eases (it showed the reply 80 ms late) and the window redraws every 10 ms,
the loop's own rate. A joint sent more than 3° away that has not moved 1° in 0.6 s is diagnosed on
the status line from the servo's own error bits, limits, load and voltage. One-click Rest pose.
35 unit tests.

**Blindspot pass** (2026-11-06, verified on the same rig): a held key survives neither focus loss nor a
frozen window (released in ≤ 300 ms); Space stops the arm after a Tab (the toolkit used to hand focus
to a button); closing, disconnecting and a leader-cable loss hold rather than release; a servo that
reboots is noticed (torque re-read every 0.5 s); a missing servo no longer costs every tick a timeout;
a slow adapter widens the reply timeout instead of failing every read; Home skips uncalibrated joints;
Nudge stays inside the travel and no longer blocks the loop (the stop lands during it); the config file
is written atomically and a damaged one is set aside; a panic in the loop is caught; the window fits a
1366 × 768 screen. 31 unit tests.

**Plug and play** (verified on a pseudo-terminal with a servo emulator and an unprivileged user):
the board is searched for every 2.5 s while disconnected, a port that is busy or refused is retried
until it opens, an unplugged board is noticed within 0.3 s (30 failed ticks) and re-found when it
returns, and a bare board is rescanned every 3 s until a servo appears. Linux "Permission denied" is
recognised and fixed from the UI through `pkexec` (udev rule for the board's USB chip, MODE 0666 +
`uaccess`, plus `dialout`); `linux/run.sh` does the same from the shell. Windows "Access is denied"
is reported as "in use by another program", which is what it means there.

### Servos
| | |
|---|---|
| Supported | Feetech **STS3215**, STS3250 and the rest of the STS/SMS series: little-endian registers, Homing_Offset sign in bit 11, Present_Load sign in bit 10 |
| Verified assumption | `Present_Position = actual − Homing_Offset` on firmware 3.10 (bench-verified in the Comfac project); the zero write is read back and reverted if a firmware disagrees |
| Not supported | SCS series (big-endian; SCS0009 is listed by model number only) |
| Baud | 1,000,000 fixed (the STS factory default) |
| Bus | one data line, half duplex; IDs 1–252; two servos on one ID are detected, not driven |

### Keyboard layouts
Keys are matched by their **letter**, not their position. On a QWERTY keyboard the pairs line up as six
vertical pairs; on AZERTY, `Q` and `A` are the same physical keys swapped, so joint 1's pair is still
Q/A but sits on the first row. The labels on the cards are always right. Numeric keys 0–3 are the
top-row digits; the numeric keypad also works for 0.

### Input devices
Keyboard and mouse; touch screens work for the hold-to-move buttons; no gamepad.

### Accessibility
No screen-reader support in this build: egui's `accesskit` integration is not enabled. Everything is
usable by mouse alone and the text can be scaled to 1.5×; states are shown as words, not only colours.
Enabling `accesskit` in `Cargo.toml` is a one-line change if it is ever needed.

### Files and persistence
The settings (`arm.json`), the log, the recordings, `production.csv` and what the arm has learnt of
the roads it sprays (`roads.json`) are all in one folder: the OS's user config folder, or
`servoctl-data` beside the program if that is there. Nothing is written anywhere else.
Calibration lives in the servos, so a replaced computer finds a calibrated arm.

## 3. Safety behaviour under failure
| Event | Behaviour |
|---|---|
| A servo stops answering | After 3 missed ticks its card says *Not answering* and it drops out of the jog; the others keep working |
| The USB cable is pulled | The next read fails, every tick logs an error, nothing is written; reconnect from the first screen |
| The window freezes or is closed | The bus thread holds its last goals; on exit every servo is let go deliberately, after the window closes |
| STOP | One sync write pinning every powered servo at its present position; goals refused until cleared |
| Two servos on one ID | Scan marks it (!), assign and calibration refuse to act on it |
| Self-calibration: Space, or the window hidden or frozen for 0.3 s | The joint under way slows to a halt and holds, full strength is restored, the report says which joint was cut short; joints already measured keep their calibration |
| Self-calibration: the arm cannot reach its saved rest pose | Nothing is measured; the joint that fell short is named |
| Self-calibration: a servo cuts out, stops answering, or refuses a settings write | It ends there with the arm holding; what is saved for every joint is what its servo holds |
| Self-calibration: a joint moves less than 10° in all | It is left uncalibrated and named, and the next joint is measured |
| A motor with no calibration is found | A bar counts down eight seconds with **Not now**; the arm then measures that motor only. The stop, a held key, a program under way or Leader mode hold the countdown, and it starts again from eight |
| A motor holds another zero than the one saved | The joint is let go if it was held, and takes what its motor holds; a motor holding nothing where something is saved is treated as a new motor |
| A motor's reply about its calibration | Asked twice; nothing is changed unless both replies agree |
| Spraying by hand: the window stops confirming the arrow keys for 0.3 s | The tool stops where it is |
| Spraying by hand: STOP | The paint is shut and the keys let go; Enter gives the tool back by hand, paint shut |
| Spraying by hand: a key held against the edge of the face | The tool stops at the edge: it is never taken off the face or off the plane it paints from |

## 4. Honesty note

The speed figures in section 1 were measured on versions 0.2 to 0.5, whose motion engine was replaced
in 1.0.0-beta.1. They are kept as a record; ARCHITECTURE.md describes the engine that replaced it.

What is known about 1.0.0-beta.1, and how:

* 57 tests pass against a simulated servo with a real position loop, friction, a voltage-dependent
  top speed, gravity, end stops and a frame that is not wrapped round the turn: driving, stopping,
  limits, a blocked joint, a loaded joint, Rest, Home, the dance, the leader arm, faults, both ways
  of calibrating, a joint stopped early, a horn mounted off-centre, a servo that ignores its offset,
  and the hardware report.
* The whole program was run over a real serial port (a pty) against a servo emulator with IDs 0 to 5
  on a 5.1 V supply and a firmware that does wrap readings: connect, self-calibrate, hardware report,
  jog, Rest.
* It has not been run on a physical arm. Three things only an arm can show: whether the gentle push
  lifts every joint through its whole travel from the chosen rest pose; how far the real servo's
  response differs from the simulated one (start delay, overshoot, sag); and the real adapter's
  latency. The hardware report measures the last two and records what bears on the first.
