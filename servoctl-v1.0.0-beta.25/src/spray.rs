//! Spray mode: the arm paints what is in front of it, then goes round to its left side and to its
//! right, and goes back to rest. Every loop is the same loop.
//!
//! **The places.** The thing to be painted stands in front of the arm as it rests. The tool goes
//! round it on an oval about its middle, in three parts: the front (its near face), the left side
//! (out beside it and round its flank) and the right side. How wide the oval is for its depth
//! follows from how far the base is set to swing: the two ends of that swing are chosen, the
//! front is half way between them, and the oval is the least wide that takes the base that far.
//!
//! **The hand.** The gripper is shut on the way to a place, opens when the arm begins to spray
//! there and shuts when it has done; and the wrist's roll is turned to an angle chosen for the
//! left side and another for the right. It is a show of what the arm is doing, no more. The thing is taken to be as big
//! as the arm can go round, and the strokes as low and as high as it can reach all the way
//! round: the whole of what the arm has for this.
//!
//! **The way a spray gun is moved.** The tool is held level all the way, square to what it paints
//! and never fanned: the arm carries it up and down. A stroke does not come to a stand at its
//! end: the tool goes a little way past it, moves over to the next stroke and comes back (a
//! *hairpin*), losing speed towards the end of a stroke and picking it up after the turn.
//!
//! **Three faces of one thing.** The front is the thing's front, and the two side places are its
//! left side and its right. They meet edge to edge: nothing between them, and nothing of one
//! over another. Where a place meets its neighbour a stroke across stops a little short of the
//! edge and makes its turn there, touching the edge and not crossing it.
//!
//! **The strokes.** Each place is painted twice over, crosswise: first so many strokes across
//! (from the top-left: across, round and down a row, back across, … to the bottom), then as many
//! up and down over the same patch. A stroke across carries the tool's tip along its part of the
//! path about the thing at one height; a stroke up or down is a straight upright line.
//!
//! **One movement.** The whole road over a place (a *trail*) is laid out beforehand, strokes and
//! the hairpins that join them, and a *plan* gives the tool's speed at every two millimetres of
//! it, such that no joint is asked for more speed than it is allowed nor to change speed harder
//! than it should, with the corners of that rounded off. Smoothness comes first: the limits are
//! well inside what the arm can do. A hundred times a second the program works out, from the
//! published measurements of the SO-101, where each joint has to be for where the tool is.
//!
//! **Taking up again.** If a joint lets go or stops answering, or the board goes, the spray
//! waits; and when all is well again it shuts the gripper, goes back to where the pass it was on
//! began, opens the gripper and goes on from there.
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

/// How hard the arm is driven while it sprays. There are three of these, slow, medium and fast,
/// and everything that has to do with pace goes by the one chosen.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pace {
    /// How fast the tool goes along a stroke, in metres a second.
    pub tool: f32,
    /// The most speed asked of each of the four joints that carry the tool, on a trail: base,
    /// shoulder, elbow, wrist (degrees a second).
    pub joints: [f32; 4],
    /// The hardest any of them is asked to pick up speed or lose it (degrees a second, a second),
    /// and the hardest the tool itself is pushed, along its road or round a bend in it (metres a
    /// second, a second).
    pub joint_push: f32,
    pub tool_push: f32,
    /// Joint-by-joint moves (to a place, back to rest): their speed, and the ramp they start
    /// and stop on (degrees a second; degrees a second, a second). And the gripper's speed.
    pub travel: f32,
    pub ramp: f32,
    pub grip: f32,
}

/// Slow is steadiness first; fast is what the dance asks of these joints, and no more.
pub const PACES: [Pace; 3] = [
    Pace {
        tool: 0.14,
        joints: [70.0, 55.0, 65.0, 80.0],
        joint_push: 280.0,
        tool_push: 0.35,
        travel: 60.0,
        ramp: 300.0,
        grip: 120.0,
    },
    Pace {
        tool: 0.25,
        joints: [100.0, 80.0, 90.0, 115.0],
        joint_push: 500.0,
        tool_push: 0.7,
        travel: 80.0,
        ramp: 450.0,
        grip: 140.0,
    },
    Pace {
        tool: 0.40,
        joints: [130.0, 105.0, 120.0, 150.0],
        joint_push: 1000.0,
        tool_push: 1.4,
        travel: 110.0,
        ramp: 700.0,
        grip: 180.0,
    },
];
/// How much of the biggest thing the arm can go round is painted, across and in height: half,
/// three quarters, all of it.
pub const SPRAY_SIZES: [f32; 3] = [0.5, 0.75, 1.0];
/// The most strokes each way.
pub const MOST_STROKES: usize = 16;
/// The part of the path about the thing that each place covers, in degrees round from straight
/// in front (positive to the left): from its left edge to its right, as the arm sees it.
pub const ARCS_DEG: [(f32, f32); 3] = [(28.0, -28.0), (95.0, 28.0), (-28.0, -95.0)];
pub const STATION_NAMES: [&str; 3] = ["front", "left side", "right side"];
/// How wide the tool's path about the thing may be for its depth, at the least and at the most:
/// the width is whatever makes the base swing as far as it is asked to.
const WIDE: (f32, f32) = (1.0, 8.0);
/// The least the base is taken to swing either way of the front (degrees).
const LEAST_SWEEP_DEG: f32 = 10.0;
/// A turn between strokes goes beyond the edge of a place: far enough, where there is room, for
/// the tool to lose its speed out there and not over the work (`TURN_SPARE` times as far as that
/// takes). At the two outer ends of the path there is only the room the places are given when it
/// is seen what the arm can reach (so many degrees wider), and above the top and below the
/// bottom only so many metres, so that the strokes keep their height.
const TURN_SPARE: f32 = 1.2;
const TURN_ROOM_DEG: f32 = 10.0;
const EDGE_M: f32 = 0.015;

/// The lowest the tool is carried, above the foot of the arm.
const FLOOR_M: f32 = 0.08;
/// And the highest: higher than this the arm is reaching up over what it paints.
const TOP_M: f32 = 0.29;
/// The nearest the tool's tip comes to the base's axis: nearer, the hand is in among the arm's
/// own shoulder.
const NEAREST_M: f32 = 0.22;
/// The tool would be level with its tip this high above the foot of the arm, tipped down below
/// that and up above it so many degrees for every metre, and never more than so many; but the
/// degrees for every metre are nought: it is held level.
const LEVEL_M: f32 = 0.24;
const TIP_DEG_PER_M: f32 = 0.0;
const MOST_TIP_DEG: f32 = 45.0;
/// How near to stretched out straight the arm is taken: at the very end of its reach the joints
/// would have to race to keep the tool on its path.
const STRETCH: f32 = 0.96;
/// And how near to folded right up: with the wrist this close to the shoulder (metres) the joints
/// would have to race just the same, and every stroke through there would have to crawl.
const FOLD_M: f32 = 0.07;
/// Of the push a joint may be given, the share a bend in the road may use; the rest is for
/// picking up speed along it.
const BEND_SHARE: f32 = 0.6;
/// The slowest the tool is ever planned to go (metres a second).
const SLOWEST_M_S: f32 = 0.01;
/// How far apart the steps of a plan are (metres), and how many times its corners are taken off.
const PLAN_STEP_M: f32 = 0.002;
const SOFTEN: usize = 100;
/// Every leg is given the time its move takes and this much more for the servos to settle, and
/// then the next is begun: the same leg always takes the same time, to the tick.
/// Keeping to the mark. A servo is late by a time of its own, and stands off its goal under a
/// load; the plan knows neither. So, while the tool is on a trail, each joint is compared every
/// tick with where the plan has it at that moment. What of the difference goes with its speed is
/// lateness, and the joint is told that much ahead (`lead`, found at `LEAD_GAIN` a second, at
/// most `LEAD_MOST_S`, and only from a joint that is moving, near its mark and not straining:
/// `LEAD_SLOW_DEG_S`, `LEAD_REACH_DEG`, `LEAD_LOAD`). What is left is standing error, and the joint's goal is moved over to
/// take it up (`KEEP_GAIN` a second, at most `KEEP_MOST_DEG`, which is less than a setpoint may
/// be ahead of its joint, so that the two can never cancel), unless the servo is already
/// pushing with nearly all it has (`KEEP_LOAD` %) or the joint is too far off for this to be
/// what is wrong (`KEEP_REACH_DEG`).
const KEEP_GAIN: f32 = 4.0;
const KEEP_MOST_DEG: f32 = 7.0;
const KEEP_REACH_DEG: f32 = 15.0;
const KEEP_LOAD: i32 = 70;
const LEAD_GAIN: f32 = 1.5;
const LEAD_FIRST_S: f32 = 0.03;
const LEAD_MOST_S: f32 = 0.15;
const LEAD_SLOW_DEG_S: f32 = 15.0;
const LEAD_LOAD: i32 = 70;
const LEAD_REACH_DEG: f32 = 6.0;
/// The mark waits for the arm: a joint more than `WAIT_FROM_DEG` from where it is asked to be
/// slows the plan's clock, down to `WAIT_SLOWEST` of its rate at `WAIT_FULL_DEG`; the rate is
/// eased over `WAIT_EASE_S`, so that the tool is slowed and not checked.
const WAIT_FROM_DEG: f32 = 1.5;
const WAIT_FULL_DEG: f32 = 4.5;
const WAIT_SLOWEST: f32 = 0.3;
const WAIT_EASE_S: f32 = 0.35;
/// Gliding is given up for good if a joint is this far behind, pushing with less than this much
/// of what it has, for this long: it is the servo's own speed that holds it, not a load.
const GLIDE_OFF_DEG: f32 = 5.0;
const GLIDE_OFF_LOAD: i32 = 50;
const GLIDE_OFF_S: f32 = 0.3;
const SETTLE_S: f32 = 0.15;
const MOVE_SETTLE_S: f32 = 0.25;
/// Unless a joint is still further than this from where the leg sent it: then it is waited for.
const NEAR_DEG: f32 = 3.0;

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

/// How far the tool is tipped down from level with its tip `z` up, in degrees (tipped up, below
/// nought). With `TIP_DEG_PER_M` at nought, as it is, the tool is level at every height: a spray
/// gun is held square to the work and not fanned. (A tip that grows with the distance from
/// `LEVEL_M` lets the arm reach lower and higher; it was tried, and it looked wrong.)
pub(crate) fn lean_at(z: f32) -> f32 {
    (TIP_DEG_PER_M * (LEVEL_M - z)).clamp(-MOST_TIP_DEG, MOST_TIP_DEG)
}

/// The angles of the shoulder, the elbow and the wrist (radians) that put the tool's tip at `r`,
/// `z` with the tool level, elbow up; or none if that is out of reach.
#[cfg_attr(not(test), allow(dead_code))]
pub(crate) fn angles_for(r: f32, z: f32) -> Option<(f32, f32, f32)> {
    angles_at(r, z, 0.0)
}

/// Where the wrist is, out and up from the shoulder, with the tool's tip at `r`, `z` and the tool
/// tipped `lean` down from level (radians).
fn wrist_from_shoulder(r: f32, z: f32, lean: f32) -> (f32, f32) {
    let tool = turned(lean, TOOL);
    (r - tool.0 - SHOULDER.0, z - tool.1 - SHOULDER.1)
}

/// The same with the tool tipped `lean` down from level (radians).
pub(crate) fn angles_at(r: f32, z: f32, lean: f32) -> Option<(f32, f32, f32)> {
    let d = wrist_from_shoulder(r, z, lean);
    let wrist = (d.0 + SHOULDER.0, d.1 + SHOULDER.1);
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
    Some((shoulder, elbow, lean - shoulder - elbow))
}

/// How one joint's angle in the model becomes a place on its servo: a place and the angle that is
/// there, and which way the servo counts.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Scale {
    pub id: u8,
    pub at: f32,
    pub angle_deg: f32,
    pub sense: f32,
    pub room: (f32, f32),
}

impl Scale {
    /// Where the servo is for this angle, or the end of its room if that is beyond it.
    pub(crate) fn counts(&self, angle_deg: f32) -> f32 {
        (self.at + self.sense * counts(angle_deg - self.angle_deg)).clamp(self.room.0, self.room.1)
    }

    /// Whether the servo has room for this angle.
    fn has(&self, angle_deg: f32) -> bool {
        let at = self.at + self.sense * counts(angle_deg - self.angle_deg);
        at >= self.room.0 && at <= self.room.1
    }

    pub(crate) fn degrees(&self, at: f32) -> f32 {
        self.angle_deg + self.sense * deg(at - self.at)
    }
}

/// The four joints that carry the tool, as the program takes this arm to be.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Geometry {
    pub base: Scale,
    pub shoulder: Scale,
    pub elbow: Scale,
    pub wrist: Scale,
    /// How far the base is asked to swing either way of the front, over the whole loop (degrees).
    pub sweep_deg: f32,
}

/// The thing that is painted, as the tool goes round it. The tool's path about its middle is an
/// oval: `radius` towards the arm and away from it, and `wide` times that to either side. `near`
/// is how far out from the base's axis the near side of that path is, and `low` and `high` from
/// how high to how high above the foot of the arm the strokes go (metres).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Thing {
    pub near: f32,
    pub radius: f32,
    pub wide: f32,
    pub low: f32,
    pub high: f32,
}

impl Thing {
    /// How far out from the base's axis its middle is.
    pub(crate) fn centre(&self) -> f32 {
        self.near + self.radius
    }

    /// The furthest the base turns to either side as the tool goes round it (degrees).
    pub(crate) fn base_turns(&self) -> f32 {
        let mut most = 0.0f32;
        for (a, b) in ARCS_DEG {
            for n in 0..=16 {
                let p = self.point(a + (b - a) * n as f32 / 16.0, 0.0);
                most = most.max(p[1].atan2(p[0]).to_degrees().abs());
            }
        }
        most
    }

    /// Where the tool is on its path about the thing, `turn` degrees round from straight in
    /// front (positive to the left) and `z` up: metres forwards, to the left and up.
    pub(crate) fn point(&self, turn: f32, z: f32) -> [f32; 3] {
        let (sin, cos) = turn.to_radians().sin_cos();
        [
            self.centre() - self.radius * cos,
            self.radius * self.wide * sin,
            z,
        ]
    }
}

/// How many places across a sheet it is written down how far round the thing the tool is.
const MARKS: usize = 32;

/// One of the three places, as a sheet to paint on: its part of the path round the thing, laid
/// out flat. A point of it is so many metres across from its left edge and so many metres up.
#[derive(Clone, Copy, Debug)]
pub struct Sheet {
    pub thing: Thing,
    /// How far round the thing the tool is (degrees) at evenly spaced shares of the way across:
    /// on an oval, equal turns are not equal distances, and the tool is to go at an even pace.
    marks: [f32; MARKS + 1],
    /// How far it is from its left edge to its right, in metres.
    pub across: f32,
}

impl Sheet {
    /// The sheet from one turn round the thing to another (degrees).
    pub(crate) fn new(thing: Thing, left: f32, right: f32) -> Sheet {
        // How far along it is at each of many small equal turns; then, the other way about, how
        // far round it is at each of a few equal shares of the way across.
        const FINE: usize = 256;
        let mut along = [0.0f32; FINE + 1];
        let mut before = thing.point(left, 0.0);
        for i in 1..=FINE {
            let now = thing.point(left + (right - left) * i as f32 / FINE as f32, 0.0);
            along[i] = along[i - 1] + (now[0] - before[0]).hypot(now[1] - before[1]);
            before = now;
        }
        let across = along[FINE];
        let mut marks = [left; MARKS + 1];
        let mut i = 0;
        for (k, mark) in marks.iter_mut().enumerate() {
            let wanted = across * k as f32 / MARKS as f32;
            while i + 1 < FINE && along[i + 1] < wanted {
                i += 1;
            }
            let step = (along[i + 1] - along[i]).max(1e-9);
            let part = ((wanted - along[i]) / step).clamp(0.0, 1.0);
            *mark = left + (right - left) * (i as f32 + part) / FINE as f32;
        }
        marks[MARKS] = right;
        Sheet {
            thing,
            marks,
            across,
        }
    }

    /// How far round the thing the tool is, `u` metres across from the left edge: on the smooth
    /// curve through the marks, and a little beyond either edge as if they went on as they were.
    pub(crate) fn turn(&self, u: f32) -> f32 {
        let marks = &self.marks;
        let place = u / self.across.max(1e-6) * MARKS as f32;
        let mark = |k: isize| -> f32 {
            if k < 0 {
                marks[0] + (marks[1] - marks[0]) * k as f32
            } else if k as usize > MARKS {
                marks[MARKS] + (marks[MARKS] - marks[MARKS - 1]) * (k as f32 - MARKS as f32)
            } else {
                marks[k as usize]
            }
        };
        let i = place.floor();
        let u = place - i;
        let i = i as isize;
        let (a, b, c, d) = (mark(i - 1), mark(i), mark(i + 1), mark(i + 2));
        b + 0.5
            * u
            * ((c - a) + u * ((2.0 * a - 5.0 * b + 4.0 * c - d) + u * (3.0 * (b - c) + d - a)))
    }

    /// How much room there is beyond an edge of it for the turns between strokes, in metres: the
    /// room the outer ends of the path are given.
    fn room_beyond(&self, right_edge: bool) -> f32 {
        let (a, b) = if right_edge {
            (self.marks[MARKS - 1], self.marks[MARKS])
        } else {
            (self.marks[0], self.marks[1])
        };
        let degrees_a_metre = (b - a).abs() / (self.across / MARKS as f32).max(1e-6);
        TURN_ROOM_DEG / degrees_a_metre.max(1e-3)
    }

    /// Where the tool's tip is at a point of the sheet (metres across, metres up): metres
    /// forwards, to the left and up.
    pub(crate) fn point(&self, at: (f32, f32)) -> [f32; 3] {
        self.thing.point(self.turn(at.0), at.1)
    }
}

/// How many places along a turn it is written down where the tool is.
const CURVE: usize = 32;

/// A piece of the tool's road over a sheet, in metres across and up.
#[derive(Clone, Copy, Debug)]
#[allow(clippy::large_enum_variant)]
pub(crate) enum Piece {
    /// Straight from one point to another.
    Line { from: (f32, f32), to: (f32, f32) },
    /// A smooth curve through points that are evenly spaced along it.
    Curve {
        points: [(f32, f32); CURVE + 1],
        length: f32,
    },
}

impl Piece {
    fn length(&self) -> f32 {
        match self {
            Piece::Line { from, to } => (to.0 - from.0).hypot(to.1 - from.1),
            Piece::Curve { length, .. } => *length,
        }
    }

    /// The point a share of the way along it.
    fn at(&self, share: f32) -> (f32, f32) {
        match self {
            Piece::Line { from, to } => (
                from.0 + (to.0 - from.0) * share,
                from.1 + (to.1 - from.1) * share,
            ),
            Piece::Curve { points, .. } => {
                // Between two of its points, on the smooth curve through them and their
                // neighbours (beyond either end, as if the points went on as they were going).
                let place = share.clamp(0.0, 1.0) * CURVE as f32;
                let i = (place.floor() as usize).min(CURVE - 1);
                let u = place - i as f32;
                let point = |k: isize| -> (f32, f32) {
                    if k < 0 {
                        (
                            2.0 * points[0].0 - points[1].0,
                            2.0 * points[0].1 - points[1].1,
                        )
                    } else if k as usize > CURVE {
                        (
                            2.0 * points[CURVE].0 - points[CURVE - 1].0,
                            2.0 * points[CURVE].1 - points[CURVE - 1].1,
                        )
                    } else {
                        points[k as usize]
                    }
                };
                let i = i as isize;
                let (a, b, c, d) = (point(i - 1), point(i), point(i + 1), point(i + 2));
                let through = |a: f32, b: f32, c: f32, d: f32| {
                    b + 0.5
                        * u
                        * ((c - a)
                            + u * ((2.0 * a - 5.0 * b + 4.0 * c - d) + u * (3.0 * (b - c) + d - a)))
                };
                (through(a.0, b.0, c.0, d.0), through(a.1, b.1, c.1, d.1))
            }
        }
    }
}

/// The turn from the end of one stroke into the start of the next, which lies `gap` to one side:
/// the tool goes on past the end, `depth` beyond it at the furthest, losing its speed as it goes,
/// moves over to the next stroke while it is slowest, and comes back picking its speed up, to
/// arrive at the start of the next stroke already at its pace. It is how a painter turns a spray
/// gun round off the edge of the work. `heading` is the way the stroke that is ending goes and
/// `side` the way the next one lies, each as a step across and a step up.
fn hairpin(end: (f32, f32), heading: (f32, f32), side: (f32, f32), gap: f32, depth: f32) -> Piece {
    // Beyond the end by depth × (1 − p²), and over to the side by gap × a smooth step, as p goes
    // from −1 to 1: it leaves along the stroke that ends and arrives along the one that begins.
    let at = |p: f32| -> (f32, f32) {
        let out = depth * (1.0 - p * p);
        let over = gap * (0.5 + 0.75 * p - 0.25 * p * p * p);
        (
            end.0 + heading.0 * out + side.0 * over,
            end.1 + heading.1 * out + side.1 * over,
        )
    };
    // How far along it is at many small equal steps of p; then, the other way about, where it is
    // at evenly spaced shares of its length.
    const FINE: usize = 512;
    let mut along = [0.0f32; FINE + 1];
    let mut before = at(-1.0);
    for i in 1..=FINE {
        let now = at(-1.0 + 2.0 * i as f32 / FINE as f32);
        along[i] = along[i - 1] + (now.0 - before.0).hypot(now.1 - before.1);
        before = now;
    }
    let length = along[FINE];
    let mut points = [end; CURVE + 1];
    let mut i = 0;
    for (k, point) in points.iter_mut().enumerate() {
        let wanted = length * k as f32 / CURVE as f32;
        while i + 1 < FINE && along[i + 1] < wanted {
            i += 1;
        }
        let step = (along[i + 1] - along[i]).max(1e-9);
        let part = ((wanted - along[i]) / step).clamp(0.0, 1.0);
        *point = at(-1.0 + 2.0 * (i as f32 + part) / FINE as f32);
    }
    points[CURVE] = at(1.0);
    Piece::Curve { points, length }
}

impl Geometry {
    /// Where the base, the shoulder, the elbow and the wrist are with the tool's tip at `p`
    /// (metres forwards, to the left and up from the foot of the base's axis), tipped as it is at
    /// that height;
    /// or none if that is beyond the arm's length.
    pub(crate) fn pose(&self, p: [f32; 3]) -> Option<[f32; 4]> {
        let (shoulder, elbow, wrist) =
            angles_at(p[0].hypot(p[1]), p[2], lean_at(p[2]).to_radians())?;
        Some([
            // Left is a turn of the base to the left: against the way it is taken to count.
            self.base.counts(-p[1].atan2(p[0]).to_degrees()),
            self.shoulder.counts(shoulder.to_degrees()),
            self.elbow.counts(elbow.to_degrees()),
            self.wrist.counts(wrist.to_degrees()),
        ])
    }

    /// Whether the tool can be carried at this distance out and this height, tipped as it is at
    /// that height: within the arm's length with something to spare, and within the room each of
    /// its servos has.
    fn reaches(&self, r: f32, z: f32) -> bool {
        let lean = lean_at(z).to_radians();
        let wrist = wrist_from_shoulder(r, z, lean);
        let length = UPPER_ARM.0.hypot(UPPER_ARM.1) + FOREARM.0.hypot(FOREARM.1);
        let away = wrist.0.hypot(wrist.1);
        if away > STRETCH * length || away < FOLD_M {
            return false;
        }
        match angles_at(r, z, lean) {
            Some((shoulder, elbow, wrist)) => {
                self.shoulder.has(shoulder.to_degrees())
                    && self.elbow.has(elbow.to_degrees())
                    && self.wrist.has(wrist.to_degrees())
            }
            None => false,
        }
    }

    /// The biggest thing of this shape (so many times as wide as it is deep) that this arm can
    /// take the tool round, and how low and how high it can paint it: of all the distances out and
    /// all the sizes, the one where size times height comes out largest.
    pub(crate) fn thing(&self, wide: f32) -> Option<Thing> {
        let mut best: Option<(f32, Thing)> = None;
        // Its near side every half centimetre out from the nearest the tool may come, over 14 cm;
        // its radius every half centimetre from 3 cm to 19; and every half centimetre up from
        // the floor.
        for i in 0..=28 {
            let near = NEAREST_M + 0.005 * i as f32;
            for j in 0..=32 {
                let radius = 0.03 + 0.005 * j as f32;
                let round = Thing {
                    near,
                    radius,
                    wide,
                    low: 0.0,
                    high: 0.0,
                };
                // The furthest out the tool gets on the way round, and the furthest the base has
                // to turn for it.
                let (mut far, mut turned) = (near, 0.0f32);
                for (a, b) in ARCS_DEG {
                    // (Each place with room at either edge for the turns between strokes.)
                    let (a, b) = (a + TURN_ROOM_DEG, b - TURN_ROOM_DEG);
                    for n in 0..=16 {
                        let p = round.point(a + (b - a) * n as f32 / 16.0, 0.0);
                        far = far.max(p[0].hypot(p[1]));
                        turned = turned.max(p[1].atan2(p[0]).to_degrees().abs());
                    }
                }
                if !self.base.has(turned) || !self.base.has(-turned) {
                    continue;
                }
                let mut run: Option<(f32, f32)> = None;
                let mut tallest: Option<(f32, f32)> = None;
                for k in 0..=((TOP_M - FLOOR_M) / 0.005).round() as usize {
                    let z = FLOOR_M + 0.005 * k as f32;
                    if (0..=6).all(|n| self.reaches(near + (far - near) * n as f32 / 6.0, z)) {
                        let now = (run.map(|r| r.0).unwrap_or(z), z);
                        run = Some(now);
                        if tallest.map(|t| now.1 - now.0 > t.1 - t.0).unwrap_or(true) {
                            tallest = Some(now);
                        }
                    } else {
                        run = None;
                    }
                }
                let Some((low, high)) = tallest else {
                    continue;
                };
                if high - low < 0.04 {
                    continue;
                }
                let worth = radius * (high - low);
                if best.map(|b| worth > b.0 + 1e-6).unwrap_or(true) {
                    best = Some((
                        worth,
                        Thing {
                            near,
                            radius,
                            wide,
                            low,
                            high,
                        },
                    ));
                }
            }
        }
        best.map(|b| b.1)
    }

    /// The thing to go round so that the base swings as far either way as it is asked to
    /// (`sweep_deg`): the least wide path that takes it that far, or, if none does, the widest
    /// there is. The wider the path for its depth, the further the base turns.
    pub(crate) fn thing_for_sweep(&self) -> Option<Thing> {
        let (mut narrow, mut wide) = WIDE;
        let reaches = |thing: &Option<Thing>| {
            thing
                .map(|t| t.base_turns() >= self.sweep_deg)
                .unwrap_or(false)
        };
        let widest = self.thing(wide);
        if !reaches(&widest) {
            // Not even the widest takes it that far: the widest that can be gone round at all.
            return widest.or_else(|| self.thing(narrow));
        }
        let narrowest = self.thing(narrow);
        if reaches(&narrowest) {
            return narrowest;
        }
        let mut best = widest;
        for _ in 0..7 {
            let middle = (narrow + wide) / 2.0;
            let thing = self.thing(middle);
            if reaches(&thing) {
                wide = middle;
                best = thing;
            } else {
                narrow = middle;
            }
        }
        best
    }
}

/// The hand, where the arm has one that is calibrated: the wrist's roll and where it is turned to
/// at each of the three places, and the gripper and where it is shut and open (counts).
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Hand {
    pub roll: Option<(u8, [i32; 3])>,
    pub grip: Option<(u8, i32, i32)>,
}

/// How fast the tool goes at every step of a trail, and when it is there: worked out before the
/// trail is run, so that it never asks a joint for more speed than it has, never asks one to pick
/// up speed or lose it harder than it should, and slows for a bend as much as the bend needs.
#[derive(Clone, Debug, Default)]
pub(crate) struct Plan {
    /// Where on the trail it begins (metres along), and how far apart its steps are.
    from: f32,
    step: f32,
    speed: Vec<f32>,
    time: Vec<f32>,
}

impl Plan {
    /// How long the whole of it takes.
    pub(crate) fn seconds(&self) -> f32 {
        self.time.last().copied().unwrap_or(0.0)
    }

    /// How far along the trail the tool is `t` seconds into it (metres).
    pub(crate) fn along(&self, t: f32) -> f32 {
        let last = self.time.len().saturating_sub(1);
        if last == 0 || t <= 0.0 {
            return self.from;
        }
        if t >= self.time[last] {
            return self.from + self.step * last as f32;
        }
        // The step it is in: the last one that began at or before `t`.
        let k = self.time.partition_point(|at| *at <= t).clamp(1, last) - 1;
        let since = t - self.time[k];
        let (v0, v1) = (self.speed[k], self.speed[k + 1]);
        let push = (v1 * v1 - v0 * v0) / (2.0 * self.step);
        let gone = (v0 * since + 0.5 * push * since * since).clamp(0.0, self.step);
        self.from + self.step * k as f32 + gone
    }

    /// The fastest the tool goes on it.
    #[cfg_attr(not(test), allow(dead_code))]
    pub(crate) fn fastest(&self) -> f32 {
        self.speed.iter().copied().fold(0.0, f32::max)
    }
}

/// The tool's road over one sheet, from where the gripper opens to where it has to stop: strokes,
/// and the turns that join them, with no stand between.
#[derive(Clone, Debug)]
pub(crate) struct Trail {
    sheet: Sheet,
    pieces: Vec<Piece>,
    /// How far along the trail each piece ends (metres).
    ends: Vec<f32>,
    /// What each piece is, for the window: "across 3 of 12", "down a row".
    labels: Vec<String>,
    /// The piece that begins the pass each piece belongs to: a stroke, and the turn after it.
    pass: Vec<usize>,
    /// The strokes of it go up and down, not across.
    upright: bool,
    plan: Plan,
}

impl Trail {
    fn length(&self) -> f32 {
        self.ends.last().copied().unwrap_or(0.0)
    }

    /// Where a piece begins, in metres along the trail.
    fn begins(&self, piece: usize) -> f32 {
        if piece == 0 {
            0.0
        } else {
            self.ends[piece - 1]
        }
    }

    /// The piece that is `along` metres along the trail.
    fn piece_at(&self, along: f32) -> usize {
        self.ends
            .partition_point(|end| *end <= along)
            .min(self.pieces.len().saturating_sub(1))
    }

    /// Where the tool's tip is `along` metres along the trail.
    fn point(&self, along: f32) -> [f32; 3] {
        let piece = self.piece_at(along);
        let from = self.begins(piece);
        let length = (self.ends[piece] - from).max(1e-9);
        self.sheet
            .point(self.pieces[piece].at(((along - from) / length).clamp(0.0, 1.0)))
    }

    /// The same trail from the start of one of its pieces on, setting out from a stand there.
    fn starting_at(&self, geometry: &Geometry, piece: usize, pace: &Pace) -> Trail {
        let mut trail = self.clone();
        trail.plan = plan(geometry, &trail, trail.begins(piece), pace);
        trail
    }
}

/// Work out the plan for a trail from `from` metres along it to its end, at `pace` where nothing
/// calls for less.
#[allow(clippy::needless_range_loop)]
fn plan(geometry: &Geometry, trail: &Trail, from: f32, pace: &Pace) -> Plan {
    let length = (trail.length() - from).max(0.0);
    // (Never fewer than two steps: with one, the tool would have to be at a stand at both ends
    // of it and so never get anywhere. That is what is left of a trail when it is taken up
    // again within a millimetre or two of its end.)
    let steps = ((length / PLAN_STEP_M).ceil() as usize).max(2);
    let step = (length / steps as f32).max(1e-6);
    // Where the tool and the four joints are at every step.
    let mut tool: Vec<[f32; 3]> = Vec::with_capacity(steps + 1);
    let mut joints: Vec<[f32; 4]> = Vec::with_capacity(steps + 1);
    for k in 0..=steps {
        let at = trail.point(from + step * k as f32);
        let pose = geometry
            .pose(at)
            .or(joints.last().copied())
            .unwrap_or([0.0; 4]);
        tool.push(at);
        joints.push(pose);
    }
    // At every step: the most speed the tool may have there, and the hardest it may be pushed
    // along its road there (metres a second, and a second).
    let (mut most, mut push) = (vec![pace.tool; steps + 1], vec![pace.tool_push; steps + 1]);
    let hardest = counts(pace.joint_push);
    for k in 0..=steps {
        let (a, b) = (k.saturating_sub(1), (k + 1).min(steps));
        let span = (b - a) as f32 * step;
        for j in 0..4 {
            // How fast the joint turns for every metre the tool goes, and how fast that changes.
            let slope = ((joints[b][j] - joints[a][j]) / span).abs();
            if slope > 1e-3 {
                most[k] = most[k].min(counts(pace.joints[j]) / slope);
                push[k] = push[k].min(hardest * (1.0 - BEND_SHARE) / slope);
            }
            if k > 0 && k < steps {
                let bend = ((joints[k + 1][j] - 2.0 * joints[k][j] + joints[k - 1][j])
                    / (step * step))
                    .abs();
                if bend > 1e-3 {
                    most[k] = most[k].min((hardest * BEND_SHARE / bend).sqrt());
                }
            }
        }
        if k > 0 && k < steps {
            // The tool itself is not thrown round a bend either.
            let bend = (0..3)
                .map(|i| (tool[k + 1][i] - 2.0 * tool[k][i] + tool[k - 1][i]).powi(2))
                .sum::<f32>()
                .sqrt()
                / (step * step);
            if bend > 1e-3 {
                most[k] = most[k].min((pace.tool_push / bend).sqrt());
            }
        }
        most[k] = most[k].max(SLOWEST_M_S);
    }
    // From a stand, picking up speed no harder than allowed; and to a stand, the same going back.
    let mut speed = most.clone();
    speed[0] = 0.0;
    for k in 0..steps {
        speed[k + 1] = speed[k + 1].min((speed[k] * speed[k] + 2.0 * push[k] * step).sqrt());
    }
    speed[steps] = 0.0;
    for k in (0..steps).rev() {
        speed[k] = speed[k].min((speed[k + 1] * speed[k + 1] + 2.0 * push[k + 1] * step).sqrt());
    }
    // The corners of that taken off, so that speed is picked up and lost gradually. (Over a
    // road of only a few steps there is less to take off: rounding those as much would round
    // the speed away altogether, and the last few millimetres of a trail would take for ever.)
    for _ in 0..SOFTEN.min((steps / 4).pow(2)) {
        let before = speed.clone();
        for k in 1..steps {
            speed[k] = before[k].min((before[k - 1] + 2.0 * before[k] + before[k + 1]) / 4.0);
        }
    }
    let mut time = vec![0.0f32; steps + 1];
    for k in 0..steps {
        time[k + 1] = time[k] + 2.0 * step / (speed[k] + speed[k + 1]).max(1e-4);
    }
    Plan {
        from,
        step,
        speed,
        time,
    }
}

/// One leg of the loop.
#[derive(Clone)]
enum Motion {
    /// These joints to these places, joint by joint, the one with furthest to go at this speed
    /// (degrees a second).
    Move { targets: Vec<(u8, i32)>, speed: f32 },
    /// The tool's tip along a trail: the base, the shoulder, the elbow and the wrist together.
    Trail(Box<Trail>),
}

#[derive(Clone)]
struct Leg {
    motion: Motion,
    /// What it is, for the window: "left side  ·  getting there"; for a trail, the place, and
    /// the piece of the trail it is on is added to it.
    name: String,
}

/// The arm spraying.
pub(crate) struct Spray {
    /// The whole loop, from rest to rest. The first leg is the way to rest; a loop after the first
    /// starts from the second, the last leg having brought it there already.
    legs: Vec<Leg>,
    /// The arm and its hand, as they were taken to be when the loop was worked out; and the pace.
    geometry: Geometry,
    hand: Hand,
    pace: Pace,
    at: usize,
    /// When something went wrong on a trail: the way back to the pass it was on and the rest of
    /// the trail from there, run in place of the leg at `at`.
    detour: VecDeque<Leg>,
    /// The move this leg needs has been begun, when, and when it will have had its time.
    asked: bool,
    since: f64,
    until: f64,
    coat: u32,
    /// How many loops before it stops by itself; 0 for until it is switched off.
    coats: u32,
    /// Joints already said to be in something's way on this leg.
    nagged: HashSet<u8>,
    /// On a trail: the piece of it the tool is on, and how far along the trail it is asked to
    /// be (metres).
    piece: usize,
    along: Option<f32>,
    /// What it is waiting for before it can go on, and when it last tried to hold a joint again.
    waiting: Option<String>,
    tried: f64,
    /// When each of its joints was powered, as it was when this leg began: one that has been
    /// powered again since let go in between, however briefly.
    born: HashMap<u8, f64>,
    /// How long each of the four joints that carry the tool runs behind what it is told
    /// (seconds), as found while spraying: each is told that much ahead.
    lead: [f32; 4],
    /// How fast the plan's clock is running: 1 for as it was planned, less while it waits for a
    /// joint that has fallen behind.
    rate: f32,
    /// On hold under the stop.
    held: bool,
    /// For how long each joint has been far behind without straining while its goals glide:
    /// the sign of a servo that does not take a goal's speed as this program means it.
    dragging: [f32; 4],
    /// Until when a joint that stands still is not taken to have met something.
    forgiven_until: f64,
}

impl Spray {
    fn leg(&self) -> &Leg {
        self.detour
            .front()
            .unwrap_or(&self.legs[self.at.min(self.legs.len() - 1)])
    }

    /// What it is doing, for the window.
    pub(crate) fn figure(&self) -> String {
        let coat = if self.coats == 1 {
            String::new()
        } else {
            format!("loop {}  ·  ", self.coat)
        };
        // (While it waits to take a trail up again, it says which pass it will take up.)
        let leg = match (&self.waiting, self.detour.back()) {
            (Some(_), Some(trail)) => trail,
            _ => self.leg(),
        };
        let what = match &leg.motion {
            Motion::Trail(trail) => format!(
                "{}  ·  {}",
                leg.name,
                trail.labels[self.piece.min(trail.labels.len() - 1)]
            ),
            Motion::Move { .. } => leg.name.clone(),
        };
        match &self.waiting {
            Some(what_for) => format!("{coat}{what}  ·  waiting for {what_for}"),
            None if self.held => format!("{coat}{what}  ·  on hold"),
            None => format!("{coat}{what}"),
        }
    }

    /// The four joints that carry the tool.
    pub(crate) fn tool_joints(&self) -> [u8; 4] {
        self.geometry.ids()
    }

    /// The stop was pressed. The spray is not over: it is on hold, to carry on from this very
    /// spot. If the tool was on a trail, the rest of that trail is laid from where the tool was
    /// asked to be at that moment, setting out from a stand; a move that was under way is
    /// simply asked again.
    pub(crate) fn stopped(&mut self) {
        let leg = self.leg().clone();
        if let (Motion::Trail(trail), true, Some(along)) = (&leg.motion, self.asked, self.along) {
            let mut onward = (**trail).clone();
            let from = along.clamp(onward.plan.from, onward.length());
            onward.plan = plan(&self.geometry, &onward, from, &self.pace);
            let onward = Leg {
                motion: Motion::Trail(Box::new(onward)),
                name: leg.name.clone(),
            };
            match self.detour.front_mut() {
                Some(front) => *front = onward,
                None => self.detour.push_back(onward),
            }
        }
        self.asked = false;
        self.nagged.clear();
        self.rate = 1.0;
        self.held = true;
    }

    /// The stop was cleared: on from there.
    pub(crate) fn carry_on(&mut self) {
        self.held = false;
    }

    /// Where it is on its loop, for the picture of it.
    pub(crate) fn now(&self) -> SprayAt {
        let along = match &self.leg().motion {
            // On hold on a trail: the mark stands where the rest of the trail sets out from.
            Motion::Trail(trail) if self.held => Some((trail.upright as usize, trail.plan.from)),
            Motion::Trail(trail) if self.asked && self.waiting.is_none() => {
                self.along.map(|along| (trail.upright as usize, along))
            }
            _ => None,
        };
        SprayAt {
            coat: self.coat,
            place: self.station(),
            along,
            waiting: self.waiting.is_some() || self.held,
        }
    }

    /// Which place it is at (0 the front, 1 the left side, 2 the right), if any.
    pub(crate) fn station(&self) -> Option<usize> {
        let name = &self.leg().name;
        STATION_NAMES.iter().position(|s| name.starts_with(s))
    }

    /// The most the plans of the whole loop ask for: of the tool, in metres a second; of any
    /// joint, as a share of the speed it is allowed; and of any joint in picking up speed or
    /// losing it, in degrees a second, a second. Found by running through every trail.
    /// And how evenly the tool goes over the work at the front: the least of its pace
    /// (as a share) that it has over the middle half of a stroke across there, and the least
    /// it has anywhere on one (at its ends, where it slows to turn), the first and the last
    /// stroke (which set out from a stand and come to one) left out.
    #[cfg(test)]
    pub(crate) fn asked_and_evenness(&self) -> ((f32, f32, f32), (f32, f32)) {
        let (mut middle, mut least) = (1.0f32, 1.0f32);
        if let Some(Motion::Trail(trail)) = self
            .legs
            .iter()
            .map(|leg| &leg.motion)
            .find(|motion| matches!(motion, Motion::Trail(_)))
        {
            let last = trail.pieces.len() - 1;
            for (k, speed) in trail.plan.speed.iter().enumerate() {
                let along = trail.plan.from + trail.plan.step * k as f32;
                let piece = trail.piece_at(along);
                if piece != 0 && piece != last && trail.labels[piece].starts_with("across") {
                    least = least.min(speed / self.pace.tool);
                    let from = trail.begins(piece);
                    let share = (along - from) / (trail.ends[piece] - from).max(1e-6);
                    if (0.25..=0.75).contains(&share) {
                        middle = middle.min(speed / self.pace.tool);
                    }
                }
            }
        }
        (self.asked(), (middle, least))
    }

    #[cfg(test)]
    fn asked(&self) -> (f32, f32, f32) {
        let (mut pace, mut share, mut hardest) = (0.0f32, 0.0f32, 0.0f32);
        let dt = 0.01f32;
        for leg in &self.legs {
            let Motion::Trail(trail) = &leg.motion else {
                continue;
            };
            pace = pace.max(trail.plan.fastest());
            let at = |t: f32| {
                self.geometry
                    .pose(trail.point(trail.plan.along(t)))
                    .unwrap()
            };
            let mut before: Option<[f32; 4]> = None;
            let mut t = 0.0;
            while t < trail.plan.seconds() {
                let (a, b) = (at(t), at(t + dt));
                let mut speed = [0.0f32; 4];
                for j in 0..4 {
                    speed[j] = (b[j] - a[j]) / dt;
                    share = share.max(speed[j].abs() / counts(self.pace.joints[j]));
                    if let Some(was) = before {
                        hardest = hardest.max(deg((speed[j] - was[j]).abs() / dt));
                    }
                }
                before = Some(speed);
                t += dt;
            }
        }
        (pace, share, hardest)
    }

    /// The piece the leg it is on begins with, if that leg is a trail.
    fn first_piece(&self) -> usize {
        match &self.leg().motion {
            Motion::Trail(trail) => trail.piece_at(trail.plan.from),
            Motion::Move { .. } => 0,
        }
    }

    /// Every joint the spray moves: the four that carry the tool, and the hand.
    fn joints(&self) -> Vec<u8> {
        let g = &self.geometry;
        let mut ids = vec![g.base.id, g.shoulder.id, g.elbow.id, g.wrist.id];
        ids.extend(self.hand.roll.map(|r| r.0));
        ids.extend(self.hand.grip.map(|g| g.0));
        ids
    }

    /// Something has stopped it part of the way through a leg (a joint let go or stopped
    /// answering, or the board went). A joint-by-joint move is simply begun again when it can
    /// be. A trail is taken up again at the start of the pass it was on: the gripper shut, back
    /// to where that pass begins, the gripper open, and on from there.
    fn take_up_again(&mut self, from_next_pass: bool) {
        self.asked = false;
        self.nagged.clear();
        let leg = self.leg().clone();
        let Motion::Trail(trail) = &leg.motion else {
            return;
        };
        let here = self.piece.min(trail.pieces.len() - 1);
        let mut piece = trail.pass[here];
        if from_next_pass {
            match (here..trail.pieces.len()).find(|p| trail.pass[*p] > piece) {
                Some(next) => piece = next,
                None => {
                    // There is no pass after this one: the trail is over.
                    self.detour.clear();
                    self.detour.push_back(Leg {
                        motion: Motion::Move {
                            targets: Vec::new(),
                            speed: self.pace.travel,
                        },
                        name: leg.name.clone(),
                    });
                    return;
                }
            }
        }
        let g = self.geometry;
        let index = STATION_NAMES
            .iter()
            .position(|s| leg.name.starts_with(s))
            .unwrap_or(0);
        let mut back: Vec<(u8, i32)> = Vec::new();
        if let Some(pose) = g.pose(trail.point(trail.begins(piece))) {
            let ids = [g.base.id, g.shoulder.id, g.elbow.id, g.wrist.id];
            back.extend(
                ids.iter()
                    .zip(pose)
                    .map(|(id, at)| (*id, at.round() as i32)),
            );
        }
        if let Some((id, turned)) = self.hand.roll {
            back.push((id, turned[index]));
        }
        let mut legs: VecDeque<Leg> = VecDeque::new();
        if let Some((id, shut, _)) = self.hand.grip {
            legs.push_back(Leg {
                motion: Motion::Move {
                    targets: vec![(id, shut)],
                    speed: self.pace.grip,
                },
                name: format!("{}  ·  closing the gripper", leg.name),
            });
        }
        legs.push_back(Leg {
            motion: Motion::Move {
                targets: back,
                speed: self.pace.travel,
            },
            name: format!("{}  ·  going back to {}", leg.name, trail.labels[piece]),
        });
        if let Some((id, _, open)) = self.hand.grip {
            legs.push_back(Leg {
                motion: Motion::Move {
                    targets: vec![(id, open)],
                    speed: self.pace.grip,
                },
                name: format!("{}  ·  opening the gripper", leg.name),
            });
        }
        legs.push_back(Leg {
            motion: Motion::Trail(Box::new(trail.starting_at(&g, piece, &self.pace))),
            name: leg.name.clone(),
        });
        self.detour = legs;
        self.piece = piece;
    }

    /// The board went away with the spray switched on: it waits for it, and takes up again at
    /// the pass it was on.
    pub(crate) fn board_went(&mut self) {
        self.take_up_again(false);
        self.waiting = Some("the board".into());
    }
}

/// How this arm's four tool-carrying joints are taken to lie: what the Spray works from, and what
/// the picture of it on the Spray tab is drawn from. It needs nothing but the arm's settings.
pub(crate) fn geometry_of(config: &ArmConfig) -> Result<(Geometry, Vec<String>)> {
    let order = config.ids();
    if order.len() < 4 {
        bail!("Spraying is written for an arm like the SO-101: a base, a shoulder, an elbow and a wrist at least. This arm has {} joint{}.", order.len(), if order.len() == 1 { "" } else { "s" });
    }
    let uncalibrated: Vec<String> = config
        .servos
        .iter()
        .take(4)
        .filter(|c| !c.calibrated)
        .map(|c| c.name.clone())
        .collect();
    if !uncalibrated.is_empty() {
        bail!("Spraying needs the arm calibrated, so it knows where every joint is and how far it may go: {} still to do (Calibrate tab).", uncalibrated.join(", "));
    }
    let rest = config.rest_targets();
    let area = &config.spray;
    let margin = counts(4.0);
    let cal = |i: usize| {
        config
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
    // The base swings between the two angles chosen for it (as its card shows them), and the
    // front is half way between them.
    let place = |degrees: f32| -> f32 {
        let turned = if base.inverted { -degrees } else { degrees };
        base.zero_counts as f32 + counts(turned)
    };
    let (from, to) = (place(area.pan_from), place(area.pan_to));
    let (low, high) = (
        from.min(to).clamp(base_room.0, base_room.1),
        from.max(to).clamp(base_room.0, base_room.1),
    );
    if (low - from.min(to)).abs() > counts(1.0) || (high - from.max(to)).abs() > counts(1.0) {
        notes.push(format!(
            "The base cannot turn all the way from {:.1}° to {:.1}°: it is taken as far as its travel goes, {:.1}° to {:.1}°.",
            area.pan_from.min(area.pan_to),
            area.pan_from.max(area.pan_to),
            base.degrees_of(low.round() as i32).min(base.degrees_of(high.round() as i32)),
            base.degrees_of(low.round() as i32).max(base.degrees_of(high.round() as i32)),
        ));
    }
    let facing = (low + high) / 2.0;
    let sweep_deg = (deg(high - low) / 2.0).max(LEAST_SWEEP_DEG);
    let _ = rests_at;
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
        sweep_deg,
    };
    Ok((geometry, notes))
}

/// One of the three places as it is to be painted: its sheet, and the two roads over it (the
/// strokes across, then the strokes up and down), each a list of pieces with what each is and the
/// piece its pass begins with.
pub(crate) struct Place {
    pub sheet: Sheet,
    pub rows: Vec<(Piece, String, usize)>,
    pub columns: Vec<(Piece, String, usize)>,
}

/// The whole of what is painted, laid out: the thing, and the three places round it.
pub(crate) struct Layout {
    pub thing: Thing,
    pub places: Vec<Place>,
}

/// Lay the loop out for an arm that lies as `geometry` says, as the Spray tab has it set. The
/// arm does not come into it beyond that: the spray drives the arm along this, and the picture on
/// the Spray tab is drawn from the very same.
pub(crate) fn layout(geometry: &Geometry, area: &SprayConfig) -> Result<Layout> {
    let strokes = area.strokes.clamp(1, MOST_STROKES);
    let pace = PACES[area.speed.min(2)];
    let Some(whole) = geometry.thing_for_sweep() else {
        bail!("This arm cannot reach round anything worth painting: its shoulder, elbow or wrist has too little travel. Calibrate them over their whole travel (Calibrate tab); and if the arm reaches the wrong way, turn 'It reaches back, or down' round on the Spray tab.");
    };
    // The thing asked for: so much of the whole one, its near side where that one's is, and
    // so much of the height, about its middle. (The strokes keep a turn's width inside the
    // height the arm reaches, so that the turns at the top and the bottom are within it.)
    let share = SPRAY_SIZES[area.size.min(2)];
    let middle = (whole.low + whole.high) / 2.0;
    let tall = ((whole.high - whole.low) * share - 2.0 * EDGE_M).max(0.02);
    let (low, high) = (middle - tall / 2.0, middle + tall / 2.0);
    let thing = Thing {
        near: whole.near,
        radius: whole.radius * share,
        wide: whole.wide,
        low,
        high,
    };
    // The rows, from the top one to the bottom one.
    let spread = |n: usize| -> f32 {
        if strokes > 1 {
            n as f32 / (strokes - 1) as f32
        } else {
            0.5
        }
    };
    let rows: Vec<f32> = (0..strokes)
        .map(|n| high - (high - low) * spread(n))
        .collect();
    let mut places = Vec::with_capacity(ARCS_DEG.len());
    for (index, (left, right)) in ARCS_DEG.iter().enumerate() {
        let sheet = Sheet::new(thing, *left, *right);
        let across = sheet.across;
        // The three places are three faces of one thing: the front, and its two sides. They
        // meet edge to edge, with nothing between them and nothing of one over another. So where
        // a place meets its neighbour, a stroke across stops a little short of that edge and
        // its turn is made in the room that leaves, touching the edge and not crossing it. At
        // the two outer ends of the path, where there is no neighbour, the stroke runs to the
        // edge and the turn goes beyond it, as far as there is room.
        let enough = (TURN_SPARE * pace.tool * pace.tool / (2.0 * pace.tool_push)).max(0.02);
        let meets = (index != 1, index != 2);
        let within = enough.min(EDGE_M).min(across * 0.2);
        let (lo, hi) = (
            if meets.0 { within } else { 0.0 },
            across - if meets.1 { within } else { 0.0 },
        );
        let beyond = (
            if meets.0 {
                within
            } else {
                enough.min(sheet.room_beyond(false))
            },
            if meets.1 {
                within
            } else {
                enough.min(sheet.room_beyond(true))
            },
        );
        // Across: from the top-left, across, round and down a row, back across, … to the
        // bottom, without a stand anywhere.
        let mut parts: Vec<(Piece, String, usize)> = Vec::new();
        let mut u = lo;
        for (row, z) in rows.iter().enumerate() {
            let to = if u == lo { hi } else { lo };
            let first = parts.len();
            parts.push((
                Piece::Line {
                    from: (u, *z),
                    to: (to, *z),
                },
                format!("across {} of {strokes}", row + 1),
                first,
            ));
            if let Some(next) = rows.get(row + 1) {
                let heading = (if to > u { 1.0 } else { -1.0 }, 0.0);
                let depth = if to > u { beyond.1 } else { beyond.0 };
                parts.push((
                    hairpin((to, *z), heading, (0.0, -1.0), z - next, depth),
                    "down a row".into(),
                    first,
                ));
            }
            u = to;
        }
        let rows = parts;
        // Up and down, over the same sheet: from where that ended (the bottom, at the left if
        // the strokes across were an even number), up, round and along, down, … to the
        // other side.
        let mut parts: Vec<(Piece, String, usize)> = Vec::new();
        if strokes > 1 {
            let side = if u < across / 2.0 { 1.0 } else { -1.0 };
            let gap = (hi - lo) / (strokes - 1) as f32;
            let mut z = low;
            for column in 0..strokes {
                let end = if z == low { high } else { low };
                let first = parts.len();
                parts.push((
                    Piece::Line {
                        from: (u, z),
                        to: (u, end),
                    },
                    format!("up and down {} of {strokes}", column + 1),
                    first,
                ));
                if column + 1 < strokes {
                    let heading = (0.0, if end > z { 1.0 } else { -1.0 });
                    parts.push((
                        hairpin((u, end), heading, (side, 0.0), gap, enough.min(EDGE_M)),
                        "along".into(),
                        first,
                    ));
                    u += side * gap;
                }
                z = end;
            }
        }
        places.push(Place {
            sheet,
            rows,
            columns: parts,
        });
    }
    Ok(Layout { thing, places })
}

// -- the picture ---------------------------------------------------------------------------------
//
// What the Spray tab draws is not a drawing of the spray: it is the spray's own layout, sampled.
// The window works it out for itself from the arm's settings (it is the same function the control
// loop lays its trails with, and it needs nothing else), so the loop is never asked to stop and
// describe itself; all the loop gives out, every tick, is how far along it is.

/// Where the spray is on its loop.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SprayAt {
    /// Which loop this is, counting from one.
    pub coat: u32,
    /// The place it is at (0 the front, 1 the left side, 2 the right), if it is at one.
    pub place: Option<usize>,
    /// While the tool is on a road over that place: which road (0 the strokes across, 1 the
    /// strokes up and down) and how far along it the tool is asked to be, in metres.
    pub along: Option<(usize, f32)>,
    /// It is waiting for a joint or for the board before it can go on.
    pub waiting: bool,
}

/// A piece of a road over a place, as it is drawn: a stroke over the work, or the turn between
/// two strokes out beyond the edge of it.
#[derive(Clone, Debug)]
pub struct Stretch {
    /// How far along the road it begins and ends, in metres.
    pub from: f32,
    pub to: f32,
    /// A stroke over the work, and not a turn.
    pub stroke: bool,
    /// Points evenly spaced along it: metres across the sheet and metres up.
    pub points: Vec<(f32, f32)>,
}

/// One of the two roads over a place: the strokes across, or the strokes up and down.
#[derive(Clone, Debug, Default)]
pub struct Road {
    pub stretches: Vec<Stretch>,
    pub length: f32,
}

impl Road {
    /// The point of the sheet that is `along` metres along the road.
    pub fn at(&self, along: f32) -> Option<(f32, f32)> {
        let stretch = self
            .stretches
            .iter()
            .find(|s| along <= s.to)
            .or(self.stretches.last())?;
        Some(stretch.at(along))
    }
}

impl Stretch {
    /// The point of the sheet that is `along` metres along the road this is a piece of.
    pub fn at(&self, along: f32) -> (f32, f32) {
        let share = ((along - self.from) / (self.to - self.from).max(1e-9)).clamp(0.0, 1.0);
        let last = self.points.len() - 1;
        let place = share * last as f32;
        let k = (place.floor() as usize).min(last.saturating_sub(1));
        let (a, b) = (self.points[k], self.points[(k + 1).min(last)]);
        let t = place - k as f32;
        (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t)
    }
}

/// One place of the picture: its sheet and the two roads over it.
#[derive(Clone, Debug)]
pub struct PlacePicture {
    pub sheet: Sheet,
    pub roads: [Road; 2],
}

/// All that the picture of the spray is drawn from.
#[derive(Clone, Debug)]
pub struct Picture {
    pub geometry: Geometry,
    /// The path of the tool round the thing, and the heights it paints between.
    pub thing: Thing,
    pub places: Vec<PlacePicture>,
    /// How far apart the strokes across are (metres).
    pub gap: f32,
}

/// The picture for an arm with these settings; or why there is none.
pub fn picture(config: &ArmConfig) -> Result<Picture> {
    let (geometry, _) = geometry_of(config)?;
    let Layout { thing, places } = layout(&geometry, &config.spray)?;
    let strokes = config.spray.strokes.clamp(1, MOST_STROKES);
    let between = (strokes.max(2) - 1) as f32;
    let road = |parts: &[(Piece, String, usize)]| -> Road {
        let mut road = Road::default();
        for (piece, _, _) in parts {
            let length = piece.length();
            let (stroke, steps) = match piece {
                // A stroke up or down is straight in space too; one across bends with the path.
                Piece::Line { from, to } if (from.0 - to.0).abs() < 1e-6 => (true, 1),
                Piece::Line { .. } => (true, ((length / 0.008).ceil() as usize).clamp(2, 64)),
                Piece::Curve { .. } => (false, 14),
            };
            road.stretches.push(Stretch {
                from: road.length,
                to: road.length + length,
                stroke,
                points: (0..=steps)
                    .map(|k| piece.at(k as f32 / steps as f32))
                    .collect(),
            });
            road.length += length;
        }
        road
    };
    Ok(Picture {
        geometry,
        thing,
        gap: (thing.high - thing.low) / between,
        places: places
            .iter()
            .map(|place| PlacePicture {
                sheet: place.sheet,
                roads: [road(&place.rows), road(&place.columns)],
            })
            .collect(),
    })
}

/// The arm in space for these angles of its base, shoulder, elbow and wrist (the model's
/// degrees): the foot of the base's axis, the shoulder's axis, the elbow, the wrist and the
/// tool's tip, in metres forwards, to the left and up.
pub fn skeleton(angles_deg: [f32; 4]) -> [[f32; 3]; 5] {
    let [base, shoulder, elbow, wrist] = angles_deg.map(f32::to_radians);
    let a = turned(shoulder, UPPER_ARM);
    let b = turned(shoulder + elbow, FOREARM);
    let c = turned(shoulder + elbow + wrist, TOOL);
    let mut at = SHOULDER;
    let mut plane = [(0.0, 0.0), at, at, at, at];
    for (k, link) in [a, b, c].into_iter().enumerate() {
        at = (at.0 + link.0, at.1 + link.1);
        plane[k + 2] = at;
    }
    // A positive angle of the base turns the arm to its right; left is the positive side here.
    let (sin, cos) = (-base).sin_cos();
    plane.map(|(r, z)| [r * cos, r * sin, z])
}

impl Geometry {
    /// The model's angles for where the four servos are (their own counts).
    pub fn angles(&self, at: [f32; 4]) -> [f32; 4] {
        [
            self.base.degrees(at[0]),
            self.shoulder.degrees(at[1]),
            self.elbow.degrees(at[2]),
            self.wrist.degrees(at[3]),
        ]
    }

    /// Their ids, in that order.
    pub fn ids(&self) -> [u8; 4] {
        [self.base.id, self.shoulder.id, self.elbow.id, self.wrist.id]
    }
}

impl Controller {
    /// How this arm's four tool-carrying joints are taken to lie.
    pub(crate) fn spray_geometry(&self) -> Result<(Geometry, Vec<String>)> {
        geometry_of(&self.config)
    }

    /// The hand's part in the spray: how the wrist's roll and the gripper of this arm show what it
    /// is doing. An arm without them, or with them not calibrated, sprays without the show.
    pub(crate) fn spray_hand(&self) -> (Hand, Vec<String>) {
        let order = self.config.ids();
        let rest = self.rest_targets();
        let margin = counts(4.0);
        let mut notes = Vec::new();
        let mut hand = Hand::default();
        let part = |i: usize| -> Option<(ServoCal, f32, (f32, f32))> {
            let cal = self.config.find(*order.get(i)?)?.clone();
            if !cal.calibrated {
                return None;
            }
            let rests = rest.iter().find(|t| t.0 == cal.id)?.1 as f32;
            let room = if cal.free_rotation {
                (margin, POSITION_MAX as f32 - margin)
            } else {
                (
                    cal.min_counts as f32 + margin,
                    cal.max_counts as f32 - margin,
                )
            };
            Some((cal, rests, room))
        };
        // Where a joint is for an angle as its card shows it.
        let place = |cal: &ServoCal, degrees: f32, room: (f32, f32)| -> i32 {
            let turned = if cal.inverted { -degrees } else { degrees };
            (cal.zero_counts as f32 + counts(turned))
                .clamp(room.0, room.1)
                .round() as i32
        };
        let chosen = &self.config.spray;
        // The roll: as it rests at the front, and at the angles chosen for the two sides.
        match part(4) {
            Some((cal, rests, room)) => {
                hand.roll = Some((
                    cal.id,
                    [
                        rests.round() as i32,
                        place(&cal, chosen.roll_left, room),
                        place(&cal, chosen.roll_right, room),
                    ],
                ));
            }
            None => notes.push("The wrist's roll is not calibrated (or this arm has none), so the hand is not turned towards the side being painted.".into()),
        }
        // The gripper: shut is where it rests; open is the angle chosen for it.
        match part(5) {
            Some((cal, rests, room)) => {
                let open = place(&cal, chosen.grip_open, room);
                if (open as f32 - rests).abs() >= counts(5.0) {
                    hand.grip = Some((cal.id, rests.round() as i32, open));
                } else {
                    notes.push(format!("The gripper's open place ({:.1}°) is where it rests, so it is not seen opening: choose another on the Spray tab.", chosen.grip_open));
                }
            }
            None => notes.push("The gripper is not calibrated (or this arm has none), so it does not open to show that the arm is spraying.".into()),
        }
        (hand, notes)
    }

    /// Begin spraying: to rest first, then the front, the left side, the right side, then to rest.
    pub(crate) fn start_spray(&mut self) -> Result<()> {
        self.require_free_arm("spray with")?;
        let area = self.config.spray.clone();
        let rest = self.rest_targets();
        if rest.is_empty() {
            bail!("Spraying starts and ends at rest, and the arm has no rest pose yet: calibrate it first (Calibrate tab).");
        }
        let (geometry, mut notes) = self.spray_geometry()?;
        let (hand, hand_notes) = self.spray_hand();
        notes.extend(hand_notes);
        let strokes = area.strokes.clamp(1, MOST_STROKES);
        let pace = PACES[area.speed.min(2)];
        let Layout { thing, places } = layout(&geometry, &area)?;
        let (low, high) = (thing.low, thing.high);
        let ids = [
            geometry.base.id,
            geometry.shoulder.id,
            geometry.elbow.id,
            geometry.wrist.id,
        ];
        let mut legs = vec![Leg {
            motion: Motion::Move {
                targets: rest.clone(),
                speed: pace.travel,
            },
            name: "to rest".into(),
        }];
        for (index, place) in places.into_iter().enumerate() {
            let name = STATION_NAMES[index];
            let sheet = place.sheet;
            // A trail out of pieces, each with what it is and the piece its pass begins with.
            let trail = |parts: Vec<(Piece, String, usize)>, upright: bool| -> Trail {
                let mut ends = Vec::with_capacity(parts.len());
                let mut so_far = 0.0;
                for (piece, _, _) in &parts {
                    so_far += piece.length();
                    ends.push(so_far);
                }
                let mut trail = Trail {
                    sheet,
                    pieces: parts.iter().map(|p| p.0).collect(),
                    ends,
                    labels: parts.iter().map(|p| p.1.clone()).collect(),
                    pass: parts.iter().map(|p| p.2).collect(),
                    upright,
                    plan: Plan::default(),
                };
                trail.plan = plan(&geometry, &trail, 0.0, &pace);
                trail
            };
            let rows_trail = trail(place.rows, false);
            let parts = place.columns;
            // To the place: the four joints to the top-left corner of its sheet, the gripper shut,
            // and the hand turned for the side it is going to.
            let first = geometry.pose(rows_trail.point(0.0)).ok_or_else(|| {
                anyhow!("The {name} is out of this arm's reach at that size: choose a smaller size on the Spray tab.")
            })?;
            let mut targets: Vec<(u8, i32)> = ids
                .iter()
                .zip(first.iter())
                .map(|(id, at)| (*id, at.round() as i32))
                .collect();
            if let Some((id, turned)) = hand.roll {
                targets.push((id, turned[index]));
            }
            if let Some((id, shut, _)) = hand.grip {
                targets.push((id, shut));
            }
            legs.push(Leg {
                motion: Motion::Move {
                    targets,
                    speed: pace.travel,
                },
                name: format!("{name}  ·  getting there"),
            });
            // The gripper opens: it is spraying.
            if let Some((id, _, open)) = hand.grip {
                legs.push(Leg {
                    motion: Motion::Move {
                        targets: vec![(id, open)],
                        speed: pace.grip,
                    },
                    name: format!("{name}  ·  opening the gripper"),
                });
            }
            legs.push(Leg {
                motion: Motion::Trail(Box::new(rows_trail)),
                name: name.into(),
            });
            if !parts.is_empty() {
                legs.push(Leg {
                    motion: Motion::Trail(Box::new(trail(parts, true))),
                    name: name.into(),
                });
            }
            // The gripper shuts: this place is done.
            if let Some((id, shut, _)) = hand.grip {
                legs.push(Leg {
                    motion: Motion::Move {
                        targets: vec![(id, shut)],
                        speed: pace.grip,
                    },
                    name: format!("{name}  ·  closing the gripper"),
                });
            }
        }
        legs.push(Leg {
            motion: Motion::Move {
                targets: rest,
                speed: pace.travel,
            },
            name: "back to rest".into(),
        });
        // Whatever else had the arm gives it up.
        self.end_program("stopped");
        self.stop_all();
        self.keys_alive = self.t;
        self.spray_when_back = None;
        self.spray_stopped = None;
        self.program = Program::Spray(Spray {
            legs,
            geometry,
            hand,
            pace,
            at: 0,
            detour: VecDeque::new(),
            asked: false,
            since: self.t,
            until: self.t,
            coat: 1,
            coats: area.coats,
            nagged: HashSet::new(),
            piece: 0,
            along: None,
            waiting: None,
            tried: self.t,
            born: HashMap::new(),
            lead: [LEAD_FIRST_S; 4],
            rate: 1.0,
            held: false,
            dragging: [0.0; 4],
            forgiven_until: 0.0,
        });
        for note in notes {
            self.log(&format!("Spray: {note}"), true);
        }
        self.log(
            &format!(
                "Spray: the base swings {:.0}° either way of the front; the tool's path round the thing is {:.0} cm wide and {:.0} cm deep, its middle {:.0} cm out from the base; it paints from {:.0} cm above the foot of the arm up to {:.0}.",
                thing.base_turns(),
                thing.radius * thing.wide * 200.0,
                thing.radius * 200.0,
                thing.centre() * 100.0,
                low * 100.0,
                high * 100.0,
            ),
            false,
        );
        self.log(
            &format!(
                "Spraying: the front, the left side, the right side, then rest; {strokes} strokes across and {strokes} up and down at each, {}. Space stops it dead.",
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

    /// The ramp joints start and stop on: the spray's own while spraying, the usual one otherwise.
    /// (A joint following a trail may change its speed harder than any plan asks of it, so that
    /// it is the plan and not the ramp that decides how it moves.)
    fn spray_ramp(&mut self, pace: Option<&Pace>) {
        let (accel, decel) = match pace {
            Some(pace) => (
                counts(pace.ramp),
                counts((pace.ramp * 1.5).max(pace.joint_push * 1.3)),
            ),
            None => (self.accel(), self.accel() * 2.5),
        };
        for joint in self.joints.values_mut() {
            joint.axis.accel = accel;
            joint.axis.decel = decel;
        }
    }

    /// Nothing is left following a trail: every joint that was comes to a stand on its ramp.
    fn off_the_trail(&mut self) {
        for joint in self.joints.values_mut() {
            if matches!(joint.axis.drive, Drive::Follow { .. }) {
                joint.axis.drive = Drive::Hold;
            }
        }
    }

    /// The spraying is over, however it ended: nothing is left following a trail, and the joints
    /// have their usual ramp again.
    pub(crate) fn after_spray(&mut self) {
        self.gliding.clear();
        for joint in self.joints.values_mut() {
            if matches!(joint.axis.drive, Drive::Follow { .. }) {
                joint.axis.vel = 0.0;
                joint.axis.drive = Drive::Hold;
            }
        }
        self.spray_ramp(None);
    }

    /// One tick of the spraying. False when it is over (the loops asked for are done).
    pub(crate) fn drive_spray(&mut self, spray: &mut Spray) -> bool {
        self.gliding.clear();
        // What had been added to a joint's goal to hold it exactly where it stood before is let
        // go, gently: it belongs to that pose, and would put every stroke off by as much.
        // (The four joints that carry the tool keep what holds them to their mark, for as long as
        // they are at a place: see further down.)
        let ids = [
            spray.geometry.base.id,
            spray.geometry.shoulder.id,
            spray.geometry.elbow.id,
            spray.geometry.wrist.id,
        ];
        let at_a_place = spray.station().is_some();
        let ease = counts(5.0) * TICK_S;
        for (id, joint) in self.joints.iter_mut() {
            if !(at_a_place && ids.contains(id)) {
                joint.trim -= joint.trim.clamp(-ease, ease);
            }
        }
        // Is every joint it moves answering and held? If one is not (it let go, it stopped
        // answering, the board was away), the spray waits for it, helps where it may, and then
        // takes up again at the pass it was on.
        if spray.asked || spray.waiting.is_some() {
            let mine = spray.joints();
            // (One that let go and was held again between two looks is found by when it was
            // powered: it sagged meanwhile, and the pass is not what it should be.)
            let waiting = spray.waiting.is_some();
            let down: Vec<u8> = mine
                .iter()
                .copied()
                .filter(|id| {
                    self.view(*id).is_none()
                        || !self.holding(*id)
                        || (!waiting
                            && spray.born.get(id).copied()
                                != self.joints.get(id).map(|joint| joint.born))
                })
                .collect();
            if let Some(first) = down.first().copied() {
                if spray.waiting.is_none() {
                    let name = self.name(first);
                    let why = if self.view(first).is_none() {
                        "stopped answering"
                    } else {
                        "let go"
                    };
                    spray.born.clear();
                    let doing = spray.figure();
                    spray.take_up_again(false);
                    spray.waiting = Some(name.clone());
                    self.off_the_trail();
                    self.log(
                        &format!("{name} {why} while spraying ({doing}). The spray stays on: it waits for it, then takes up again where that pass began."),
                        true,
                    );
                }
                // Help, where help is allowed: a joint that is answering and simply not held is
                // held again (once a second at most); one that cut out too often or too hot is
                // left to the rule that looks after it, and tried again when that lets it be.
                if self.t - spray.tried >= 1.0 {
                    spray.tried = self.t;
                    for id in down {
                        if self.view(id).is_none() || self.cooling.contains(&id) {
                            continue;
                        }
                        if self.gave_up.contains(&id) {
                            if self.may_recover(id) {
                                self.gave_up.remove(&id);
                                self.auto_recover(id);
                            }
                        } else {
                            let _ = self.ensure_held(id);
                        }
                    }
                }
                return true;
            }
            if spray.waiting.take().is_some() {
                self.log(
                    &format!(
                        "Everything is answering and held again: the spray goes on ({}).",
                        spray.figure()
                    ),
                    false,
                );
            }
        }
        if !spray.asked {
            self.spray_ramp(Some(&spray.pace));
            let leg = match spray.detour.front() {
                Some(leg) => leg,
                None => &spray.legs[spray.at],
            };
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
                    let (pace, ramp) = (counts(*speed), counts(spray.pace.ramp));
                    if let Err(e) = self.go_together(&able, pace, false) {
                        self.log(&format!("Spray: {e}"), true);
                    }
                    furthest / pace + pace / ramp + MOVE_SETTLE_S
                }
                Motion::Trail(trail) => {
                    for id in ids {
                        if self.view(id).is_some() {
                            let _ = self.ensure_held(id);
                        }
                    }
                    trail.plan.seconds() + SETTLE_S
                }
            };
            spray.asked = true;
            spray.since = self.t;
            spray.rate = 1.0;
            spray.until = self.t + takes as f64;
            spray.nagged.clear();
            spray.born = spray
                .joints()
                .into_iter()
                .filter_map(|id| self.joints.get(&id).map(|joint| (id, joint.born)))
                .collect();
            if matches!(leg.motion, Motion::Move { .. }) {
                return true;
            }
        }
        let leg = match spray.detour.front() {
            Some(leg) => leg,
            None => &spray.legs[spray.at],
        };
        // A trail: every tick, where the tool is on it now, where that puts the four joints, and
        // how fast each is going there.
        if let Motion::Trail(trail) = &leg.motion {
            let t = (self.t - spray.since) as f32;
            let h = 0.004;
            let along = trail.plan.along(t);
            spray.piece = trail.piece_at(along);
            spray.along = Some(along);
            let on_trail = |t: f32| spray.geometry.pose(trail.point(trail.plan.along(t)));
            // Where each joint is asked to be at this moment, and how fast it is going there.
            let asked = (on_trail(t), on_trail(t - h), on_trail(t + h));
            let mut furthest_off = 0.0f32;
            // The goals of the four glide: each goes out with the speed its joint is going at.
            let glides = self.config.spray.glide && !self.glide_refused;
            if glides {
                self.gliding.extend(ids);
            }
            let mut drags = false;
            for (j, id) in ids.into_iter().enumerate() {
                // A servo runs behind what it is told by a time of its own. So each joint is
                // told where the plan has it that much later, and is where the plan has it now.
                // (The plan's clock may be running slow, waiting for the arm: see below. The
                // lead is so much of the servo's time, which is then less of the plan's.)
                let lead = spray.lead[j];
                let ahead = lead * spray.rate;
                let (Some(to), Some(before), Some(after)) = (
                    on_trail(t + ahead),
                    on_trail(t + ahead - h),
                    on_trail(t + ahead + h),
                ) else {
                    continue;
                };
                let measured = self.measured(id);
                let load = self.view(id).map(|v| load_percent(v.load)).unwrap_or(100);
                let Some(joint) = self.joints.get_mut(&id) else {
                    continue;
                };
                joint.posing = false;
                joint.axis.drive = Drive::Follow {
                    target: to[j],
                    vel: spray.rate * (after[j] - before[j]) / (2.0 * h),
                    limit: counts(spray.pace.joints[j] * 1.5),
                };
                // Keeping to the mark: how far the joint is from where it is asked to be now.
                let (Some(now), Some(was), Some(next), Some(measured)) =
                    (asked.0, asked.1, asked.2, measured)
                else {
                    continue;
                };
                let error = now[j] - measured;
                let speed = spray.rate * (next[j] - was[j]) / (2.0 * h);
                furthest_off = furthest_off.max(deg(error.abs()));
                // A joint far behind that is hardly pushing is not too weak: it is being held
                // to a speed. If that goes on, this servo does not glide as it is meant to.
                if glides
                    && error.abs() > counts(GLIDE_OFF_DEG)
                    && load < GLIDE_OFF_LOAD
                    && speed.abs() >= counts(LEAD_SLOW_DEG_S)
                {
                    spray.dragging[j] += TICK_S;
                    drags |= spray.dragging[j] >= GLIDE_OFF_S;
                } else {
                    spray.dragging[j] = (spray.dragging[j] - TICK_S).max(0.0);
                }
                // Whether the joint is where this can be trusted: not so far behind that its
                // setpoint is being held back for it, and not further off than a lag or a load
                // would put it.
                let sound = !joint.held_back && error.abs() <= counts(KEEP_REACH_DEG);
                // What of it goes with the joint's speed is lateness: the lead is made longer or
                // shorter until there is none. (Only a joint that is really moving says anything
                // about how late it is: one that creeps is held up by its friction, not its lag.)
                // (Nor one that is pushing with all it has, or is far off: that is a servo that
                // cannot keep up, which telling it further ahead does not mend.)
                if sound
                    && speed.abs() >= counts(LEAD_SLOW_DEG_S)
                    && load < LEAD_LOAD
                    && error.abs() <= counts(LEAD_REACH_DEG)
                {
                    spray.lead[j] =
                        (lead + LEAD_GAIN * TICK_S * error / speed).clamp(0.0, LEAD_MOST_S);
                }
                // What is left is the joint standing off its mark, under the weight of the arm
                // or against its own friction: its goal is moved over, slowly, until it does not.
                // More of that is added only to a joint that is sound and not straining; but it
                // is always taken off again when the joint is off the other way. (Otherwise what
                // was added for one direction could stay on and hold the joint back in the
                // other: it did, once, and the joint stood still with its setpoint as far ahead
                // of it as a setpoint may be and its goal moved back by as much.)
                let step = KEEP_GAIN * error * TICK_S;
                let takes_off = (joint.trim + step).abs() < joint.trim.abs();
                if error.abs() > 1.5 && (takes_off || (sound && load < KEEP_LOAD)) {
                    let most = counts(KEEP_MOST_DEG);
                    joint.trim = (joint.trim + step).clamp(-most, most);
                }
            }
            if drags {
                self.glide_refused = true;
                self.gliding.clear();
                spray.dragging = [0.0; 4];
                // (A joint that was held to a crawl meanwhile has not met anything: it is given
                // a moment to catch up before a joint standing still counts as one in the way.)
                spray.forgiven_until = self.t + 1.5;
                self.log("Spray: the servos fell behind when their goals were sent with a speed, so the goals go out without one again, as they did before. (Spray tab, 'Glide between goals', is the switch for it.)", true);
            }
            // The mark waits for the arm. If a joint is falling behind all the same (the servo
            // has not the speed or the strength for this pace here), the plan's clock is run
            // slower until it has caught up: the tool then goes more slowly along its road
            // rather than leave it. An arm that keeps up never comes near this.
            let behind =
                ((furthest_off - WAIT_FROM_DEG) / (WAIT_FULL_DEG - WAIT_FROM_DEG)).clamp(0.0, 1.0);
            let rate = 1.0 - behind * (1.0 - WAIT_SLOWEST);
            spray.rate += (rate - spray.rate) * (TICK_S / WAIT_EASE_S).min(1.0);
            let held = ((1.0 - spray.rate) * TICK_S) as f64;
            spray.since += held;
            spray.until += held;
        } else if at_a_place {
            // Standing at a place between two roads (it has got there; the gripper is opening or
            // shutting): the same, against where each joint has been put.
            for id in ids {
                let measured = self.measured(id);
                let load = self.view(id).map(|v| load_percent(v.load)).unwrap_or(100);
                let Some(joint) = self.joints.get_mut(&id) else {
                    continue;
                };
                let Some(measured) = measured else {
                    continue;
                };
                // (Standing, a joint within a third of a degree is let be: nearer than that is
                // the play in its gears, and chasing it would only make it fidget.)
                let error = joint.axis.pos - measured;
                let step = KEEP_GAIN * error * TICK_S;
                let takes_off = (joint.trim + step).abs() < joint.trim.abs();
                if !joint.axis.moving()
                    && error.abs() > 4.0
                    && (takes_off || (error.abs() <= counts(KEEP_REACH_DEG) && load < KEEP_LOAD))
                {
                    let most = counts(KEEP_MOST_DEG);
                    joint.trim = (joint.trim + step).clamp(-most, most);
                }
            }
        }
        let targets: Vec<(u8, f32)> = match &leg.motion {
            Motion::Move { targets, .. } => targets.iter().map(|t| (t.0, t.1 as f32)).collect(),
            Motion::Trail(trail) => match spray.geometry.pose(trail.point(trail.length())) {
                Some(end) => ids.into_iter().zip(end).collect(),
                None => Vec::new(),
            },
        };
        let on_a_trail = matches!(leg.motion, Motion::Trail(_));
        // A joint on its way that has come up against something is let be where it is, and said.
        let mut blocked = false;
        let watched: Vec<u8> = if on_a_trail {
            ids.to_vec()
        } else {
            targets.iter().map(|t| t.0).collect()
        };
        for id in watched {
            let still = self.still_for(id);
            let view = self.view(id).cloned();
            let Some(joint) = self.joints.get_mut(&id) else {
                continue;
            };
            if !matches!(joint.axis.drive, Drive::Hold)
                && joint.held_back
                && still >= 1.0
                && self.t >= spray.forgiven_until
            {
                joint.axis.release(view.map(|v| v.position as f32), 0.0);
                blocked = true;
                if spray.nagged.insert(id) {
                    let name = self.name(id);
                    self.log(
                        &format!("{name} cannot get to its place in the spray: something is in its way, or it is too heavy for it there. The spraying goes on from the next pass."),
                        true,
                    );
                }
            }
        }
        if blocked && on_a_trail {
            // Not this pass, then: on to where the next one begins.
            self.off_the_trail();
            spray.take_up_again(true);
            return true;
        }
        // The leg is done when it has had its time and every joint it moves has been sent all the
        // way and is near where it was sent (or has plainly stopped short). The time is what makes
        // every loop take as long as the last; the check is what stops a loop going on from the
        // wrong place.
        let done = targets.iter().all(|(id, target)| {
            let Some(here) = self.measured(*id) else {
                return true; // not answering: not waited for
            };
            let Some(joint) = self.joints.get(id) else {
                return true;
            };
            let sent = on_a_trail || !matches!(joint.axis.drive, Drive::Goto { .. });
            let near = (here - *target).abs() <= counts(NEAR_DEG);
            sent && (near || self.still_for(*id) >= 1.2)
        });
        if !blocked && (!done || self.t < spray.until) {
            return true;
        }
        // Whatever followed a trail stands where the trail ended.
        if on_a_trail {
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
        // A leg of the way back is done: the next of them; and when the last is, the leg they
        // stood in for is done too.
        if spray.detour.pop_front().is_some() && !spray.detour.is_empty() {
            spray.piece = spray.first_piece();
            return true;
        }
        if spray.at + 1 < spray.legs.len() {
            spray.at += 1;
            spray.piece = spray.first_piece();
            return true;
        }
        spray.piece = 0;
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
