//! Spray mode: the arm paints what is in front of it, then curves round to its left side and to its
//! right, and goes back to rest. Every loop is the same loop.
//!
//! **The patch.** At each of the three places it paints the same patch, twice over, crosswise:
//! first eight strokes across (from the top-left: across, down a row, back across, … ending at the
//! bottom-left), then eight strokes up and down over the same patch (from the bottom-left: up,
//! along a little, down, … ending at the bottom-right).
//!
//! **The curve.** A stroke across is not the base turning on the spot: it is the tool carried along
//! an arc *about the thing in front*, the front strokes round its near face, the side strokes out
//! and round its flank. That takes the base, the shoulder, the elbow and the wrist working
//! together, and for that the program has to know the arm: it has the published measurements of
//! the SO-101 in it (the lengths of its links and which way its joints turn), and works out, for
//! every point of every stroke, where each joint has to be.
//!
//! **What it cannot do.** The arm has no joint that turns the tool sideways: the tool always points
//! straight out from the base. So the tool's *path* goes round the thing; its *aim* cannot turn
//! in towards the flank. This is as near to going round something as these joints come.
//!
//! **Which way round the servos are.** The measurements say how the joints of an SO-101 turn, not
//! which way a given servo counts. The base is taken to count up to the right. The shoulder and
//! the elbow are read off the rest pose: an SO-101 rests with its shoulder right back and its
//! elbow folded, so the ends of their travel they rest at say which way they count. Two switches
//! on the Spray tab turn either assumption round for an arm that is built the other way.
//!
//! **Every loop the same.** It begins at rest and ends at rest; it is a fixed list of legs, always
//! in the same order and direction; every leg takes a time worked out beforehand, to the tick; and
//! no leg is begun until the joints are near where the one before sent them.
//!
//! Like the dance it is a latch: on until it is switched off (or until the loops asked for are
//! done), then at rest. A motor that fails is put right and the spraying goes on.

use super::*;

/// How fast the tool goes along a stroke across, in metres a second: slow, medium, fast.
pub const SPRAY_SPEEDS_M_S: [f32; 3] = [0.04, 0.07, 0.11];
/// The size of what is being painted: the radius of the arc the tool goes round it on, and how
/// far the wrist tilts either side of level over the rows, in metres and degrees. Small, medium,
/// large. Its middle is taken to be `STANDOFF_M` further out than that radius.
pub const SPRAY_SIZES: [(f32, f32); 3] = [(0.08, 9.0), (0.10, 14.0), (0.12, 18.0)];
/// How far out from the base's axis the tool is when it is square in front of the thing.
pub const STANDOFF_M: f32 = 0.24;
/// How high the tool is carried, above the foot of the arm.
const HEIGHT_M: f32 = 0.20;
/// The part of the arc about the thing that each place covers, in degrees round from straight in
/// front (positive to the left): from its left edge to its right, as the arm sees it.
pub const ARCS_DEG: [(f32, f32); 3] = [(28.0, -28.0), (95.0, 32.0), (-32.0, -95.0)];
pub const STATION_NAMES: [&str; 3] = ["front", "left side", "right side"];

/// A stroke up or down, and a tilt down to the next row: the wrist alone.
const TILT_DEG_S: f32 = 30.0;
/// Going from rest to a place, from one place to the next, and back to rest.
const TRAVEL_DEG_S: f32 = 50.0;
/// The ramp every joint-by-joint move starts and stops on: gentle.
const RAMP_DEG_S2: f32 = 400.0;
/// How long a stroke along the arc takes to get up to speed, and to come down from it.
const STROKE_RAMP_S: f32 = 0.35;
/// Every leg is given the time its move takes and this much more for the servos to catch up, and
/// then the next is begun: the same leg always takes the same time, to the tick.
const DWELL_S: f32 = 0.35;
/// Unless a joint is still further than this from where the leg sent it: then it is waited for.
const NEAR_DEG: f32 = 4.0;
/// How many points of an arc a stroke is worked out at.
const SAMPLES: usize = 24;

// -- the arm, as published ---------------------------------------------------------------------
//
// The SO-101 in the plane the arm bends in: `r` out from the base's axis, `z` up from its foot, in
// metres. From the "so101_new_calib" model (generated from the arm's CAD): where the shoulder's
// axis is, and the three links as they lie with every joint in the middle of its travel, which is
// where that model has zero. A positive angle on the shoulder, the elbow or the wrist turns what is
// beyond it forwards and down; a positive angle on the base turns the arm to its right.

const SHOULDER: (f32, f32) = (0.0304, 0.1166);
const UPPER_ARM: (f32, f32) = (0.0280, 0.1126);
const FOREARM: (f32, f32) = (0.1349, 0.0052);
const TOOL: (f32, f32) = (0.1593, -0.0079);
/// The ends of the shoulder's and the elbow's travel that the arm rests at, in the model's degrees.
const SHOULDER_BACK_DEG: f32 = -100.0;
const ELBOW_FOLDED_DEG: f32 = 96.8;

fn turned(angle: f32, v: (f32, f32)) -> (f32, f32) {
    let (s, c) = angle.sin_cos();
    (v.0 * c + v.1 * s, -v.0 * s + v.1 * c)
}

/// Where the tool's tip is, for these angles of the shoulder, the elbow and the wrist (radians).
#[cfg_attr(not(test), allow(dead_code))]
pub(crate) fn tip_at(shoulder: f32, elbow: f32, wrist: f32) -> (f32, f32) {
    let a = turned(shoulder, UPPER_ARM);
    let b = turned(shoulder + elbow, FOREARM);
    let c = turned(shoulder + elbow + wrist, TOOL);
    (SHOULDER.0 + a.0 + b.0 + c.0, SHOULDER.1 + a.1 + b.1 + c.1)
}

/// The angles of the shoulder, the elbow and the wrist (radians) that put the tool's tip at `r`,
/// `z` with the tool level, elbow up; or none if that is out of reach.
pub(crate) fn angles_for(r: f32, z: f32) -> Option<(f32, f32, f32)> {
    let wrist = (r - TOOL.0, z - TOOL.1);
    let d = (wrist.0 - SHOULDER.0, wrist.1 - SHOULDER.1);
    let far = d.0.hypot(d.1);
    let (l1, l2) = (UPPER_ARM.0.hypot(UPPER_ARM.1), FOREARM.0.hypot(FOREARM.1));
    if far > l1 + l2 - 0.002 || far < (l1 - l2).abs() + 0.002 {
        return None;
    }
    let rise = |v: (f32, f32)| v.1.atan2(v.0);
    let corner = ((l1 * l1 + far * far - l2 * l2) / (2.0 * l1 * far))
        .clamp(-1.0, 1.0)
        .acos();
    let shoulder = -(rise(d) + corner - rise(UPPER_ARM));
    let upper = turned(shoulder, UPPER_ARM);
    let elbow_at = (SHOULDER.0 + upper.0, SHOULDER.1 + upper.1);
    let both = -(rise((wrist.0 - elbow_at.0, wrist.1 - elbow_at.1)) - rise(FOREARM));
    let elbow = both - shoulder;
    Some((shoulder, elbow, -shoulder - elbow))
}

/// How one joint's angle in the model becomes a place on its servo: a place and the angle that is
/// there, and which way the servo counts.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Scale {
    pub id: u8,
    pub at: f32,
    pub angle_deg: f32,
    pub sense: f32,
    pub room: (f32, f32),
}

impl Scale {
    pub(crate) fn counts(&self, angle_deg: f32) -> f32 {
        (self.at + self.sense * counts(angle_deg - self.angle_deg)).clamp(self.room.0, self.room.1)
    }

    #[cfg_attr(not(test), allow(dead_code))]
    pub(crate) fn degrees(&self, at: f32) -> f32 {
        self.angle_deg + self.sense * deg(at - self.at)
    }
}

/// The four joints that carry the tool, as the program takes this arm to be.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Geometry {
    pub base: Scale,
    pub shoulder: Scale,
    pub elbow: Scale,
    pub wrist: Scale,
}

/// One leg of the loop.
enum Motion {
    /// These joints to these places, joint by joint, the one with furthest to go at this speed
    /// (degrees a second).
    Move { targets: Vec<(u8, i32)>, speed: f32 },
    /// The base, the shoulder, the elbow and the wrist together along a path: where each is at
    /// evenly spaced points of it, and how long the whole of it takes.
    Path {
        ids: [u8; 4],
        points: Vec<[f32; 4]>,
        seconds: f32,
    },
}

struct Leg {
    motion: Motion,
    /// What it is, for the window: "left side  ·  across 3 of 8".
    name: String,
}

/// The arm spraying.
pub(crate) struct Spray {
    /// The whole loop, from rest to rest. The first leg is the way to rest; a loop after the first
    /// starts from the second, the last leg having brought it there already.
    legs: Vec<Leg>,
    at: usize,
    /// The move this leg needs has been begun, when, and when it will have had its time.
    asked: bool,
    since: f64,
    until: f64,
    coat: u32,
    /// How many loops before it stops by itself; 0 for until it is switched off.
    coats: u32,
    /// Joints already said to be in something's way on this leg.
    nagged: HashSet<u8>,
}

impl Spray {
    /// What it is doing, for the window.
    pub(crate) fn figure(&self) -> String {
        let coat = if self.coats == 1 {
            String::new()
        } else {
            format!("loop {}  ·  ", self.coat)
        };
        format!("{coat}{}", self.legs[self.at.min(self.legs.len() - 1)].name)
    }

    /// Which place it is at (0 the front, 1 the left side, 2 the right), if any.
    pub(crate) fn station(&self) -> Option<usize> {
        let name = &self.legs[self.at.min(self.legs.len() - 1)].name;
        STATION_NAMES.iter().position(|s| name.starts_with(s))
    }
}

/// How far along a stroke it is after `t` of its `seconds`: up to speed over a ramp, steady, and
/// down again over a ramp. From 0 to 1.
fn along(t: f32, seconds: f32) -> f32 {
    let ramp = STROKE_RAMP_S.min(seconds / 3.0);
    let t = t.clamp(0.0, seconds);
    let steady = 1.0 / (seconds - ramp);
    if t < ramp {
        0.5 * steady * t * t / ramp
    } else if t <= seconds - ramp {
        steady * (t - ramp / 2.0)
    } else {
        1.0 - 0.5 * steady * (seconds - t) * (seconds - t) / ramp
    }
}

/// Where the four joints are `t` into a path.
fn on_path(points: &[[f32; 4]], seconds: f32, t: f32) -> [f32; 4] {
    let last = points.len() - 1;
    let place = along(t, seconds) * last as f32;
    let i = (place.floor() as usize).min(last.saturating_sub(1));
    let part = (place - i as f32).clamp(0.0, 1.0);
    let mut out = [0.0; 4];
    for (j, value) in out.iter_mut().enumerate() {
        *value = points[i][j] + (points[(i + 1).min(last)][j] - points[i][j]) * part;
    }
    out
}

impl Controller {
    /// How this arm's four tool-carrying joints are taken to lie: what the Spray works from.
    pub(crate) fn spray_geometry(&self) -> Result<(Geometry, Vec<String>)> {
        let order = self.config.ids();
        if order.len() < 4 {
            bail!("Spraying is written for an arm like the SO-101: a base, a shoulder, an elbow and a wrist at least. This arm has {} joint{}.", order.len(), if order.len() == 1 { "" } else { "s" });
        }
        let uncalibrated: Vec<String> = self
            .config
            .servos
            .iter()
            .take(4)
            .filter(|c| !c.calibrated)
            .map(|c| c.name.clone())
            .collect();
        if !uncalibrated.is_empty() {
            bail!("Spraying needs the arm calibrated, so it knows where every joint is and how far it may go: {} still to do (Calibrate tab).", uncalibrated.join(", "));
        }
        let rest = self.rest_targets();
        let area = &self.config.spray;
        let margin = counts(4.0);
        let cal = |i: usize| {
            self.config
                .find(order[i])
                .cloned()
                .unwrap_or(ServoCal::new(order[i], "?"))
        };
        let room = |c: &ServoCal| -> (f32, f32) {
            if c.free_rotation {
                (margin, POSITION_MAX as f32 - margin)
            } else {
                (c.min_counts as f32 + margin, c.max_counts as f32 - margin)
            }
        };
        let rests_at =
            |c: &ServoCal| -> Option<f32> { rest.iter().find(|t| t.0 == c.id).map(|t| t.1 as f32) };
        let mut notes: Vec<String> = Vec::new();
        // The base: the front is the way it rests, and it is taken to count up to the right.
        let base = cal(0);
        let base_room = room(&base);
        let widest = counts(24.0);
        let resting = rests_at(&base).unwrap_or((base_room.0 + base_room.1) / 2.0);
        let facing = if base_room.1 - base_room.0 >= 2.0 * widest {
            resting.clamp(base_room.0 + widest, base_room.1 - widest)
        } else {
            (base_room.0 + base_room.1) / 2.0
        };
        if (facing - resting).abs() > counts(1.0) {
            notes.push(format!(
                "The base rests too near an end of its travel to turn both ways from there: the front is taken {:.0}° in from where it rests.",
                deg((facing - resting).abs())
            ));
        }
        let base_scale = Scale {
            id: base.id,
            at: facing,
            angle_deg: 0.0,
            sense: if area.swap_sides { -1.0 } else { 1.0 },
            room: base_room,
        };
        // The shoulder and the elbow: an SO-101 rests with its shoulder right back and its elbow
        // folded, so the end of its travel each rests at says which way its servo counts, and that
        // end is a place whose angle is known.
        let (shoulder, elbow, wrist) = (cal(1), cal(2), cal(3));
        let end_rested_at = |c: &ServoCal| -> Option<bool> {
            let at = rests_at(c)?;
            let share = (at - c.min_counts as f32) / (c.max_counts - c.min_counts).max(1) as f32;
            if share <= 0.3 {
                Some(false) // the low end
            } else if share >= 0.7 {
                Some(true) // the high end
            } else {
                None
            }
        };
        let (shoulder_end, elbow_end) = (end_rested_at(&shoulder), end_rested_at(&elbow));
        // Counting the usual way, the shoulder rests at its low end and the elbow at its high one.
        let usual = match (shoulder_end, elbow_end) {
            (Some(high), Some(elbow_high)) if high != elbow_high => Some(!high),
            (Some(high), None) => Some(!high),
            (None, Some(elbow_high)) => Some(elbow_high),
            (Some(_), Some(_)) => {
                notes.push("The shoulder and the elbow rest at the same end of their travel, which an SO-101 at rest does not: the program cannot tell from that which way they count, and takes the usual way. If the arm reaches the wrong way, turn 'Up and down' round on the Spray tab.".into());
                None
            }
            (None, None) => {
                notes.push("The arm does not rest with its shoulder and elbow at the ends of their travel, so the program cannot tell from the rest pose which way they count, and takes the usual way with the middle of their travel as the middle of the arm's. If the arm reaches the wrong way, turn 'Up and down' round on the Spray tab.".into());
                None
            }
        };
        let sense = if usual.unwrap_or(true) != area.swap_updown {
            1.0
        } else {
            -1.0
        };
        let ended = |c: &ServoCal, end: Option<bool>, angle: f32| -> (f32, f32) {
            match end {
                // (The travel kept is two degrees inside the end the servo was found to have.)
                Some(true) => (c.max_counts as f32 + counts(2.0), angle),
                Some(false) => (c.min_counts as f32 - counts(2.0), angle),
                None => ((c.min_counts + c.max_counts) as f32 / 2.0, 0.0),
            }
        };
        let (shoulder_at, shoulder_angle) = ended(&shoulder, shoulder_end, SHOULDER_BACK_DEG);
        let (elbow_at, elbow_angle) = ended(&elbow, elbow_end, ELBOW_FOLDED_DEG);
        let geometry = Geometry {
            base: base_scale,
            shoulder: Scale {
                id: shoulder.id,
                at: shoulder_at,
                angle_deg: shoulder_angle,
                sense,
                room: room(&shoulder),
            },
            elbow: Scale {
                id: elbow.id,
                at: elbow_at,
                angle_deg: elbow_angle,
                sense,
                room: room(&elbow),
            },
            // The wrist: the middle of its travel is the tool in line with the forearm.
            wrist: Scale {
                id: wrist.id,
                at: (wrist.min_counts + wrist.max_counts) as f32 / 2.0,
                angle_deg: 0.0,
                sense,
                room: room(&wrist),
            },
        };
        Ok((geometry, notes))
    }

    /// Begin spraying: to rest first, then the front, the left side, the right side, then to rest.
    pub(crate) fn start_spray(&mut self) -> Result<()> {
        self.require_free_arm("spray with")?;
        let area = self.config.spray.clone();
        let rest = self.rest_targets();
        if rest.is_empty() {
            bail!("Spraying starts and ends at rest, and the arm has no rest pose yet: calibrate it first (Calibrate tab).");
        }
        let (geometry, notes) = self.spray_geometry()?;
        let strokes = area.strokes.clamp(1, 12);
        let (radius, half_height) = SPRAY_SIZES[area.size.min(2)];
        let centre = STANDOFF_M + radius;
        let speed = SPRAY_SPEEDS_M_S[area.speed.min(2)];
        // Where the four joints are with the tool `turn` degrees round the thing from straight in
        // front (positive to the left) and tilted `tilt` degrees down from level.
        let pose = |turn: f32, tilt: f32| -> Option<[f32; 4]> {
            let turn = turn.to_radians();
            let (x, y) = (centre - radius * turn.cos(), radius * turn.sin());
            let (shoulder, elbow, wrist) = angles_for(x.hypot(y), HEIGHT_M)?;
            Some([
                // Left is a turn of the base to the left: against the way it is taken to count.
                geometry.base.counts(-y.atan2(x).to_degrees()),
                geometry.shoulder.counts(shoulder.to_degrees()),
                geometry.elbow.counts(elbow.to_degrees()),
                geometry.wrist.counts(wrist.to_degrees() + tilt),
            ])
        };
        let ids = [
            geometry.base.id,
            geometry.shoulder.id,
            geometry.elbow.id,
            geometry.wrist.id,
        ];
        // The rows, from the top one to the bottom one: the tool tilted up, through level, to down.
        let tilts: Vec<f32> = (0..strokes)
            .map(|row| {
                if strokes > 1 {
                    half_height * (row as f32 / (strokes - 1) as f32 * 2.0 - 1.0)
                } else {
                    0.0
                }
            })
            .collect();
        let (top, bottom) = (tilts[0], tilts[strokes - 1]);
        let mut legs = vec![Leg {
            motion: Motion::Move {
                targets: rest.clone(),
                speed: TRAVEL_DEG_S,
            },
            name: "to rest".into(),
        }];
        for (index, (left, right)) in ARCS_DEG.iter().enumerate() {
            let name = STATION_NAMES[index];
            // How far round the thing, a share `u` of the way from the left edge to the right.
            let turn = |u: f32| left + (right - left) * u;
            let unreachable = || {
                anyhow!("The {name} is out of this arm's reach at that size: choose a smaller size on the Spray tab.")
            };
            // A stroke along the arc from one share of the way to another, at one tilt.
            let stroke = |from: f32, to: f32, tilt: f32, pace: f32| -> Result<Motion> {
                let mut points = Vec::with_capacity(SAMPLES + 1);
                for i in 0..=SAMPLES {
                    let u = from + (to - from) * i as f32 / SAMPLES as f32;
                    points.push(pose(turn(u), tilt).ok_or_else(unreachable)?);
                }
                let length = radius * ((right - left) * (to - from)).to_radians().abs();
                Ok(Motion::Path {
                    ids,
                    points,
                    seconds: (length / pace).max(0.7),
                })
            };
            let wrist_to = |u: f32, tilt: f32| -> Result<Motion> {
                let at = pose(turn(u), tilt).ok_or_else(unreachable)?;
                Ok(Motion::Move {
                    targets: vec![(ids[3], at[3].round() as i32)],
                    speed: TILT_DEG_S,
                })
            };
            // To the place: the four joints to the top-left corner of its patch.
            let first = pose(turn(0.0), top).ok_or_else(unreachable)?;
            legs.push(Leg {
                motion: Motion::Move {
                    targets: ids
                        .iter()
                        .zip(first.iter())
                        .map(|(id, at)| (*id, at.round() as i32))
                        .collect(),
                    speed: TRAVEL_DEG_S,
                },
                name: format!("{name}  ·  getting there"),
            });
            // Across: from the top-left, across, down a row, back across, … to the bottom.
            let mut u = 0.0;
            for (row, tilt) in tilts.iter().enumerate() {
                let to = 1.0 - u;
                legs.push(Leg {
                    motion: stroke(u, to, *tilt, speed)?,
                    name: format!("{name}  ·  across {} of {strokes}", row + 1),
                });
                u = to;
                if let Some(next) = tilts.get(row + 1) {
                    legs.push(Leg {
                        motion: wrist_to(u, *next)?,
                        name: format!("{name}  ·  down a row"),
                    });
                }
            }
            // Up and down, over the same patch: from where it is (the bottom, at the left if the
            // strokes across were an even number), up, along a little, down, … to the other side.
            let (mut u, heading) = if u < 0.5 { (0.0, 1.0) } else { (1.0, -1.0) };
            let mut at_bottom = true;
            for column in 0..strokes {
                let end = if at_bottom { top } else { bottom };
                if strokes > 1 {
                    legs.push(Leg {
                        motion: wrist_to(u, end)?,
                        name: format!("{name}  ·  up and down {} of {strokes}", column + 1),
                    });
                    at_bottom = !at_bottom;
                }
                if column + 1 < strokes {
                    let to = u + heading / (strokes - 1) as f32;
                    legs.push(Leg {
                        motion: stroke(u, to, end, speed)?,
                        name: format!("{name}  ·  along"),
                    });
                    u = to;
                }
            }
        }
        legs.push(Leg {
            motion: Motion::Move {
                targets: rest,
                speed: TRAVEL_DEG_S,
            },
            name: "back to rest".into(),
        });
        // Whatever else had the arm gives it up.
        self.end_program("stopped");
        self.stop_all();
        self.keys_alive = self.t;
        self.program = Program::Spray(Spray {
            legs,
            at: 0,
            asked: false,
            since: self.t,
            until: self.t,
            coat: 1,
            coats: area.coats,
            nagged: HashSet::new(),
        });
        for note in notes {
            self.log(&format!("Spray: {note}"), true);
        }
        self.log(
            &format!(
                "Spraying: the front, the left side, the right side, then rest; {strokes} across and {strokes} up and down at each, {}. Space stops it dead.",
                match area.coats {
                    0 => "until it is switched off".to_string(),
                    1 => "one loop".to_string(),
                    n => format!("{n} loops"),
                }
            ),
            false,
        );
        Ok(())
    }

    /// The ramp joints start and stop on: gentle while spraying, the usual one otherwise.
    fn spray_ramp(&mut self, gentle: bool) {
        let accel = if gentle {
            counts(RAMP_DEG_S2)
        } else {
            self.accel()
        };
        for joint in self.joints.values_mut() {
            joint.axis.accel = accel;
            joint.axis.decel = accel * if gentle { 1.5 } else { 2.5 };
        }
    }

    /// The spraying is over, however it ended: nothing is left following a path, and the joints
    /// have their usual ramp again.
    pub(crate) fn after_spray(&mut self) {
        for joint in self.joints.values_mut() {
            if matches!(joint.axis.drive, Drive::Follow { .. }) {
                joint.axis.vel = 0.0;
                joint.axis.drive = Drive::Hold;
            }
        }
        self.spray_ramp(false);
    }

    /// One tick of the spraying. False when it is over (the loops asked for are done).
    pub(crate) fn drive_spray(&mut self, spray: &mut Spray) -> bool {
        let leg = &spray.legs[spray.at];
        if !spray.asked {
            self.spray_ramp(true);
            let takes = match &leg.motion {
                Motion::Move { targets, speed } => {
                    // A joint that cannot be driven just now (not answering, off its scale) is
                    // left out and does not hold the others up.
                    let able: Vec<(u8, i32)> = targets
                        .iter()
                        .copied()
                        .filter(|(id, _)| self.view(*id).is_some() && self.ensure_held(*id).is_ok())
                        .collect();
                    // How long the move takes from where the setpoints stand: the furthest joint
                    // at the leg's speed, with the ramp up and the ramp down.
                    let furthest = able
                        .iter()
                        .filter_map(|(id, target)| {
                            self.joints
                                .get(id)
                                .map(|j| (*target as f32 - j.axis.pos).abs())
                        })
                        .fold(0.0f32, f32::max);
                    let (pace, ramp) = (counts(*speed), counts(RAMP_DEG_S2));
                    if let Err(e) = self.go_together(&able, pace, false) {
                        self.log(&format!("Spray: {e}"), true);
                    }
                    furthest / pace + pace / ramp
                }
                Motion::Path { ids, seconds, .. } => {
                    for id in ids {
                        if self.view(*id).is_some() {
                            let _ = self.ensure_held(*id);
                        }
                    }
                    *seconds
                }
            };
            spray.asked = true;
            spray.since = self.t;
            spray.until = self.t + (takes + DWELL_S) as f64;
            spray.nagged.clear();
            if matches!(leg.motion, Motion::Move { .. }) {
                return true;
            }
        }
        // A stroke along the arc: every tick, where the four joints are on it now and how fast
        // each is going there.
        if let Motion::Path {
            ids,
            points,
            seconds,
        } = &leg.motion
        {
            let t = (self.t - spray.since) as f32;
            let h = 0.004;
            let now = on_path(points, *seconds, t);
            let before = on_path(points, *seconds, t - h);
            let after = on_path(points, *seconds, t + h);
            for (j, id) in ids.iter().enumerate() {
                if let Some(joint) = self.joints.get_mut(id) {
                    joint.posing = false;
                    joint.axis.drive = Drive::Follow {
                        target: now[j],
                        vel: (after[j] - before[j]) / (2.0 * h),
                        limit: counts(200.0),
                    };
                }
            }
        }
        let targets: Vec<(u8, f32)> = match &leg.motion {
            Motion::Move { targets, .. } => targets.iter().map(|t| (t.0, t.1 as f32)).collect(),
            Motion::Path { ids, points, .. } => {
                let end = points[points.len() - 1];
                ids.iter().copied().zip(end).collect()
            }
        };
        // A joint on its way that has come up against something is let be where it is, and said.
        let mut blocked = false;
        for (id, _) in &targets {
            let still = self.still_for(*id);
            let view = self.view(*id).cloned();
            let Some(joint) = self.joints.get_mut(id) else {
                continue;
            };
            if !matches!(joint.axis.drive, Drive::Hold) && joint.held_back && still >= 1.0 {
                joint.axis.release(view.map(|v| v.position as f32), 0.0);
                blocked = true;
                if spray.nagged.insert(*id) {
                    let name = self.name(*id);
                    self.log(
                        &format!("{name} cannot get to its place in the spray: something is in its way, or it is too heavy for it there. The spraying goes on from the next leg."),
                        true,
                    );
                }
            }
        }
        // The leg is done when it has had its time and every joint it moves has been sent all the
        // way and is near where it was sent (or has plainly stopped short). The time is what makes
        // every loop take as long as the last; the check is what stops a loop going on from the
        // wrong place.
        let path = matches!(leg.motion, Motion::Path { .. });
        let done = targets.iter().all(|(id, target)| {
            let Some(here) = self.measured(*id) else {
                return true; // not answering: not waited for
            };
            let Some(joint) = self.joints.get(id) else {
                return true;
            };
            let sent = path || !matches!(joint.axis.drive, Drive::Goto { .. });
            let near = (here - *target).abs() <= counts(NEAR_DEG);
            sent && (near || self.still_for(*id) >= 1.2)
        });
        if !blocked && (!done || self.t < spray.until) {
            return true;
        }
        // Whatever followed a path stands where the path ended.
        if path {
            for (id, target) in &targets {
                if let Some(joint) = self.joints.get_mut(id) {
                    if matches!(joint.axis.drive, Drive::Follow { .. }) {
                        joint.axis.drive = Drive::Goto {
                            target: *target,
                            speed: counts(20.0),
                        };
                    }
                }
            }
        }
        spray.asked = false;
        if spray.at + 1 < spray.legs.len() {
            spray.at += 1;
            return true;
        }
        // Back at rest: that loop is done.
        if spray.coats > 0 && spray.coat >= spray.coats {
            self.after_spray();
            self.log(
                &format!(
                    "Spray done: {}. The arm is at rest.",
                    match spray.coats {
                        1 => "one loop".to_string(),
                        n => format!("{n} loops"),
                    }
                ),
                false,
            );
            return false;
        }
        spray.coat += 1;
        // The next one sets out from here: the way to rest has just been gone.
        spray.at = 1.min(spray.legs.len() - 1);
        true
    }

    /// The spraying was switched off part of the way through: the arm goes to its rest pose.
    pub(crate) fn rest_after_spray(&mut self, why: &str) {
        self.after_spray();
        self.jog_keys.clear();
        self.homing = false;
        self.later.clear();
        let targets = self.rest_targets();
        let top = self.jog_speed().max(counts(REST_MIN_DEG_S));
        match self.go_together(&targets, top, true) {
            Ok(()) => {
                self.resting = Some(targets);
                self.log(&format!("{why}. Going back to rest."), false);
            }
            Err(e) => {
                self.stop_all();
                self.log(
                    &format!("{why}. It could not go back to rest ({e}); it is holding where it stopped."),
                    true,
                );
            }
        }
    }
}
