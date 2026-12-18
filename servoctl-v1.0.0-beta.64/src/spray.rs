//! Spray mode: the arm paints the object hung in front of it, one face at a time, and the object
//! is turned between faces; then the conveyor brings the next object. Every object is painted
//! the same way.
//!
//! **The object.** A board hung in front of the arm as it rests: so wide, so tall and so thick
//! (Spray tab). It has four faces: its front, its left side, its back and its right side. The arm
//! does not go round it. It paints whatever face is towards it, straight in front; then it stands
//! clear and waits while the object is turned a quarter of the way round, and paints the face
//! that has come round: the front, the left side, the back, the right side. A fourth quarter
//! turn brings the front round again, and the arm goes to rest.
//!
//! **Where it hangs.** Either the program works that out (the distance at which this arm paints
//! all four faces best), or the arm is shown: the tip of the tool is brought to the middle of
//! the object's front and "Set from the tool" takes from the joints as they then read how far
//! out the object is, how high, and which way the base faces it. The strokes are then laid on
//! the object where it is, not where it was supposed to be.
//!
//! **The turning.** While the object turns the arm does nothing: it has drawn back to where the
//! object's corners cannot reach it, and it waits there. Either the turn is given a time (so many
//! seconds a quarter turn), or the object is turned by hand and the arm waits until it is told
//! that it has been ("Turn object").
//!
//! **The conveyor.** When an object is done the arm is at rest, and it stays there while the
//! conveyor carries that object away and brings the next one in: a leg of the loop like the
//! turns, given a time (ten seconds as it comes) or waited for ("Next object") when the objects
//! are moved by hand. No stroke is begun before that leg is over: the arm never sprays at an
//! empty hook. The program has no motor for the object or for the conveyor: it keeps time
//! with them, or waits to be told.
//!
//! **No paint wasted.** The tool never leaves the face it is painting: a stroke stops short of
//! the edge and the turn to the next stroke is made there, over the face. The front and the back
//! are painted twice over, crosswise: so many strokes across (from the top-left: across, round
//! and down a row, back across, … to the bottom), then strokes up and down the same distance
//! apart as those. A side of a board is a narrow strip: strokes across it would be nearly all
//! turn. So a narrow face gets no strokes across at all, and only as many up and down as its
//! width calls for at the spacing of the front's.
//!
//! **The hand.** The gripper is shut on the way to a face, opens when the arm begins to spray
//! there and shuts when it has done; and the wrist's roll is turned to an angle chosen for the
//! left side and another for the right. It is a show of what the arm is doing, no more: a
//! gripper that cannot shut (it is holding the tool) or a roll that stops short is found out
//! once, and from then on is sent only as far as it got, so that it does not stand there
//! pushing at every face, heating itself and pulling the supply down for the other joints.
//!
//! **The way a spray gun is moved.** The tool is held level all the way, square to what it paints
//! and never fanned: the arm carries it up and down, a hand's breadth off the face. A stroke does
//! not come to a stand at its end: the tool moves over to the next stroke in one round turn (a
//! *hairpin*), losing speed towards the end of a stroke and picking it up after the turn. The
//! hairpins are within the face, no deeper than the strokes are apart.
//!
//! **One movement.** The whole road over a face (a *trail*) is laid out beforehand, strokes and
//! the hairpins that join them, and a *plan* gives the tool's speed at every millimetre of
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
//! straight out from the base. That is why the object is turned and not the arm: every face is
//! painted from straight in front, where the tool is square to it.
//!
//! **Which way round the servos are.** The measurements say how the joints of an SO-101 turn, not
//! which way a given servo counts. The base is taken to count up to the right. The shoulder and
//! the elbow are read off the rest pose: an SO-101 rests with its shoulder right back and its
//! elbow folded, so the ends of their travel they rest at say which way they count. Two switches
//! on the Spray tab turn either assumption round for an arm that is built the other way.
//!
//! **The picture and the arm are one.** What the picture shows of the spray goes by the plan's
//! clock, and the plan's clock goes by the arm: on a stroke it slows as soon as a joint is behind
//! and stands still for one that is far behind, so the mark never runs on without the tool. A
//! joint that does not come is given a second and a half; then that pass is left out, said with
//! what the servo reports of itself (how far short, how hard it is pushing, on what voltage,
//! where the tool was), and the spray goes on from the next. A pass on which a joint lets go is
//! taken up again from its beginning twice, and left out the third time. The spray tells the
//! picture how far the tool's tip really is from its mark, and the picture lays paint only where
//! the cone covers the mark: what the arm did not paint is not painted there either. And the
//! first minutes of every spray are written to a file tick by tick, so that what the arm really
//! did can be looked at afterwards.
//!
//! **The pace the arm keeps.** A pace is what an arm with its full supply can follow. One whose
//! supply sags has less speed and far less strength to lift itself with; sent at the pace all
//! the same, each joint falls behind its setpoint, runs flat out after it and stops with a jolt
//! when it has caught up, stroke after stroke. So the strokes and the moves are run at a share of
//! their pace (the same movement, more slowly): first guessed from the voltage the servos read,
//! then found from the arm itself. On a stroke it is taken down while a joint is behind where
//! the plan has it; on a move between places, where nothing is being painted, only for a joint
//! pushing with nearly all it has (these servos are soft: a joint lifting the arm with less
//! than half its push is degrees behind its goal, by design). It is put back, a little after
//! each leg, as long as no joint was waited for, none kept pushing with more than seven
//! tenths of what it has, and the supply held; a leg on which one kept at eight tenths takes
//! a little off. Where a joint last fell behind is not climbed back to. The share is kept for
//! strokes across, strokes up and down and the moves between, each by itself, and remembered
//! for the next spray. An arm that keeps up is never slowed by this.
//!
//! **What each joint is told.** A servo stands short of its goal by as much as it takes to
//! push what it has to push: its lateness when it is moving (it is told that much ahead), the
//! weight of the arm, and the friction of its own gears, which is against it whichever way it
//! goes. That last is different going up and coming down, so what it takes is kept for each
//! joint for each way of going, on each kind of stroke, and is on the goal already when the
//! plan turns the joint round. A joint the plan holds still is left alone within the play of
//! its gears.
//!
//! **Setting a joint going.** A joint that is barely turning is held up more than one that
//! runs, and a servo this soft pushes harder only as its goal gets further ahead; while the
//! plan, for its part, stands for a joint that is behind. Left to that, the two wait for each
//! other and creep. So a joint that is asked to move, is behind and is standing or creeping
//! is given more at once, until it is going as it is asked, and then that is taken off
//! again; what it took is remembered and is there from the start the next time.
//!
//! **Short strokes.** A stroke across a narrow face is over in a fraction of a second, and the
//! arm would shake its way down the face, turn after turn. A stroke with its turn is given a
//! least time (most at Slow, least at Fast), and a trail of strokes shorter than that is run as
//! slowly as it takes: the rhythm of long strokes, and gentler for being short.
//!
//! **Between faces.** The moves that are not strokes (to a face, clear of it, to rest) are one
//! movement of all the joints together, each taking the same share of its own way at every
//! moment: a ramp up, a steady run and a ramp down, with the corners of that rounded off over a
//! sixth of a second, so that no joint is started or stopped with a jerk.
//!
//! **How much is painted, and the tool by hand.** See `touch.rs` (part of this module): every
//! face is kept as a grid of small squares that paint lands on, which is what the meter on the
//! Spray tab reads; and a person can make the program wait and take the tool over the object
//! with the keys, opening and shutting the paint, for whatever was left bare.
//!
//! **Every loop the same.** A loop is one object. It begins at rest and ends at rest; it is a
//! fixed list of legs, always in the same order and direction; every leg takes a time worked out
//! beforehand, to the tick; and no leg is begun until the joints are near where the one before
//! sent them.
//!
//! Like the dance it is a latch: on until it is switched off (or until the objects asked for are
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
    /// The least time a stroke takes with the turn after it (seconds). A stroke across a wide
    /// face takes longer than this anyway. Across a narrow one it would be over in a fraction of
    /// a second, turn after turn: the arm would shake its way down the face. So short strokes
    /// are run as slowly as it takes for each to have this long: the rhythm of long strokes,
    /// and gentler for being short.
    pub stroke_s: f32,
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
        stroke_s: 1.5,
    },
    Pace {
        tool: 0.25,
        joints: [100.0, 80.0, 90.0, 115.0],
        joint_push: 500.0,
        tool_push: 0.7,
        travel: 80.0,
        ramp: 450.0,
        grip: 140.0,
        stroke_s: 1.1,
    },
    Pace {
        tool: 0.40,
        joints: [130.0, 105.0, 120.0, 150.0],
        joint_push: 1000.0,
        tool_push: 1.4,
        travel: 110.0,
        ramp: 700.0,
        grip: 180.0,
        stroke_s: 0.7,
    },
];
/// The most strokes each way.
pub const MOST_STROKES: usize = 16;

include!("touch.rs");
/// The faces of the object, in the order they come round to the arm: there are four places to
/// paint, and each is painted straight in front.
pub const PLACES: usize = 4;
pub const STATION_NAMES: [&str; PLACES] = ["front", "left side", "back", "right side"];
/// How far off the face the tool's tip is carried, as a small nozzle is held off what it paints
/// (metres).
pub const STANDOFF_M: f32 = 0.06;
/// With one coat of few strokes the tool is held further off, so that its spray (a cone of
/// `SPRAY_DEG` either way) is as wide where it lands as the strokes are apart, and a little
/// over: as a spray gun is drawn back to paint a wider band. Never nearer than `STANDOFF_M`,
/// nor further than this (a can is held 15 to 25 cm off its work).
pub const STANDOFF_MOST_M: f32 = 0.18;
pub const SPRAY_DEG: f32 = 15.0;
/// Of what the spray reaches from its middle, this much is counted on to paint: a stroke
/// paints a band this share of the spray's reach either side of it, and the rest is what the
/// bands overlap by, and what the arm may be off its mark without leaving anything bare.
pub const SPRAY_COUNTED: f32 = 0.72;
/// And no corner of a face is further from the tool's road than this share of the reach.
const CORNER_COUNTED: f32 = 0.95;

/// What the spray reaches from its middle, held so far off (metres).
pub fn reach_at(standoff: f32) -> f32 {
    standoff * SPRAY_DEG.to_radians().tan()
}

/// How far off the face the tool is held, as the Spray tab has it set.
pub fn standoff_of(area: &SprayConfig) -> f32 {
    if area.cross {
        return STANDOFF_M;
    }
    // One coat: the height is so many bands, a stroke along the middle of each, and the
    // spray has to reach from there to the band's edge with room to spare. A thin side has
    // one stroke down its middle, which stops short of its top and its bottom: the spray has
    // to reach its corners from there.
    let strokes = area.strokes.clamp(1, MOST_STROKES);
    let (wide, tall, thick) = object_of(area);
    let band = tall / (2.0 * strokes as f32) / SPRAY_COUNTED;
    let corner = [wide, thick]
        .into_iter()
        .filter(|across| *across < ROWS_FROM_M)
        .map(|across| (across / 2.0).hypot(EDGE_M) / CORNER_COUNTED)
        .fold(0.0f32, f32::max);
    // (And the top stroke and the bottom one are never nearer the edge than `EDGE_M`, however
    // many strokes there are: the spray has to reach the edge from there too.)
    let edge = EDGE_M / SPRAY_COUNTED;
    (band.max(corner).max(edge) / SPRAY_DEG.to_radians().tan()).clamp(STANDOFF_M, STANDOFF_MOST_M)
}
/// The object, at the least and at the most (metres): how wide, how tall, how thick.
/// (No wider than the booth, the hall and the factory floor are drawn for: the booth is built
/// round the object, and round a wider one it outgrows them.)
pub const WIDE_M: (f32, f32) = (0.03, 0.16);
pub const TALL_M: (f32, f32) = (0.06, 0.21);
pub const THICK_M: (f32, f32) = (0.005, 0.08);
/// And how long a quarter turn of it may be given (seconds).
pub const TURN_S: (f32, f32) = (1.0, 20.0);
/// Once the object has been turned by hand, how long the picture of it takes to follow.
const HAND_TURN_S: f32 = 1.0;
/// How long the conveyor may be given to carry the finished object out and the next one in
/// (seconds); and, moved by hand, how long the picture takes to follow.
pub const LINE_S: (f32, f32) = (2.0, 60.0);
const HAND_LINE_S: f32 = 3.0;
/// Where the object may be shown to hang (metres): its middle out from the base's axis, and its
/// foot above the foot of the arm.
pub const OUT_M: (f32, f32) = (0.2, 0.5);
pub const FOOT_M: (f32, f32) = (0.0, 0.3);
/// A face narrower than this gets no strokes across: there is no room on it to turn between
/// them.
pub const ROWS_FROM_M: f32 = 0.03;
/// The tool never leaves the face it is painting. A stroke stops short of the edge of the face
/// and the turn to the next stroke is made in the room that leaves, touching the edge and not
/// crossing it: as far short as the tool needs to lose its speed (`TURN_SPARE` times as far as
/// that takes), but never more than `EDGE_M`, nor more than a fifth of the face.
const TURN_SPARE: f32 = 1.2;
pub const EDGE_M: f32 = 0.015;
/// A move from one place to another (to a face, clear of the object, to rest) is not started or
/// stopped with a jerk: the corners of its speed are rounded off over this long (seconds).
const MOVE_EASE_S: f32 = 0.16;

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
const PLAN_STEP_M: f32 = 0.001;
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
/// **What a joint has to be told beyond where it is to go, to go there.** A servo of this
/// kind pushes in proportion to how far it is from its goal and no more: against the friction
/// of its gearbox and the weight of the arm it stands short of its goal by as much as it takes
/// to hold them off (on the arm this was measured on, a joint did not start to move until its
/// goal was one to two and a half degrees ahead of it, half a second into the stroke; and it
/// then leapt). What it takes is different going up and going down, and different again on a
/// stroke across and a stroke up and down. So for each of the four joints it is kept for each
/// way of going, on each kind of stroke, found as the standing error always was (added to
/// slowly while the joint is short, taken off when it is over) and put on the joint's goal as
/// soon as the plan has it going that way: at the start of a stroke it is there already. A
/// joint the plan holds still keeps what it has, and is not chased within the play of its
/// gears, which only made it hunt from one side of its mark to the other.
/// (Slower than this a joint is not going either way: degrees a second. What it is told
/// changes over from one way's to the other's at this many degrees a second. And a joint that
/// is to stand still is let be within this many counts.)
const BIAS_GOING_DEG_S: f32 = 6.0;
const BIAS_SLEW_DEG_S: f32 = 30.0;
const STILL_BAND: f32 = 8.0;
/// (How quickly what is kept is added to while the joint is within `BIAS_NEAR` counts of where
/// it should be: a second. Twice as far off and beyond, it is `KEEP_GAIN`.)
const BIAS_GAIN: f32 = 1.0;
const BIAS_NEAR: f32 = 8.0;
/// **And what it takes to set a joint going.** A joint that has stopped does not start again
/// for what keeps it going: its gears have to be got moving first, and until its goal is far
/// enough ahead for that it stands, and then it leaps (which is the worst of what the
/// recording showed: every stroke up and down began with a joint standing for half a second).
/// And there is a trap in waiting for it: the plan's clock stands for a joint that is behind,
/// and a servo this soft only pushes harder as its goal gets further ahead; so the plan
/// waited for the joint while the joint waited for the plan, and the two crept along
/// together (on the real arm the elbow took half a second to get under way on a stroke up,
/// with the tool up to 30 mm off its mark meanwhile, and a move was taken for one the arm
/// could not keep up with).
/// So a joint that is asked to move, is behind, and is not moving is given more at once: its
/// goal is put further the way it is to go, quickly (`UNSTICK_RATE` counts a second), until it
/// moves, and that is taken off again as soon as it does (over `UNSTICK_FADE_S`), so that it
/// sets off and does not leap. What it took is remembered for the joint and the way, and most
/// of it (`UNSTICK_FIRST`) is there from the first moment the next time. It never asks a
/// servo for more than `UNSTICK_PUSH` counts in all between where it is and where it is told
/// (nine tenths of all its push on the arm this was measured on), and it is given up after
/// `UNSTICK_FOR_S`: a joint that has not moved by then is not held by its own gears.
/// (Asked to move: faster than `UNSTICK_ASKED_DEG_S`. Behind: by `UNSTICK_SHORT` counts.
/// Going: at `UNSTICK_GOING` of the speed it is asked for, taken over the last
/// `UNSTICK_SPAN` ticks; creeping: at less than `UNSTICK_CREEPING` of it, which is where a
/// joint is held up most, and where it must not be left.)
const UNSTICK_RATE: f32 = 350.0;
const UNSTICK_MOST: f32 = 70.0;
const UNSTICK_FIRST: f32 = 0.7;
const UNSTICK_FIRST_S: f32 = 0.06;
const UNSTICK_FADE_S: f32 = 0.08;
const UNSTICK_PUSH: f32 = 120.0;
const UNSTICK_FOR_S: f32 = 0.6;
const UNSTICK_ASKED_DEG_S: f32 = 6.0;
const UNSTICK_SHORT: f32 = 2.0;
const UNSTICK_GOING: f32 = 0.6;
const UNSTICK_CREEPING: f32 = 0.3;
const UNSTICK_AFTER_S: f32 = 0.03;
const UNSTICK_SPAN: usize = 5;
/// **How hard the arm is working, which is what says whether it can go faster.** A servo of
/// this kind pushes in proportion to how far it is from its goal, and softly: on the arm this
/// was measured on, with 0.75% of all it has for each count, so that a joint lifting the arm
/// at an ordinary speed, pushing with 40% of what it has, is five degrees behind its goal and
/// in no difficulty at all. How far behind a joint is on a move therefore says little; what it
/// reads as its load says it outright (that is the push itself). So a move between places is
/// slowed, and the share of their pace the moves are given taken down, only when a joint that
/// carries the arm pushes with nearly all it has (from `PUSH_FROM` percent, in full at
/// `PUSH_FULL`).
///
/// What is put back, on strokes and on moves alike, goes by what the push has been *for a
/// while* (evened over `PUSH_LONG_S`: a moment's push is what sets a joint going, and says
/// nothing against the pace). After a leg on which no joint kept pushing with more than
/// `PUSH_EASY` a little is put back, and more after one on which none came to `PUSH_IDLE`.
/// A leg on which one kept at `PUSH_HARD` or more takes a little off (`KEEPS_EASE`): that is
/// near what the servo itself cuts out at when it lasts. So the arm settles where its
/// hardest-working joint has a quarter of its push to spare.
///
/// (These were first set at 60% and at 84% of the supply at rest. The real arm showed what
/// that did: on the strokes up and down a joint that crept as it set off pushed hard for a
/// moment at any pace, the slower the worse, and the supply read 4.0 V at its lowest at 45%
/// of the pace and at 72% alike. So the arm was kept at 45%, where it was both slower and
/// rougher than at 72%: 33 s of strokes up and down with the tool up to 30 mm from its mark,
/// against 20 s and 13 mm.)
/// (The readings are evened over `PUSH_OVER_S` for what is waited for: one of them alone can
/// be noise.)
const PUSH_FROM: f32 = 85.0;
const PUSH_FULL: f32 = 100.0;
const PUSH_EASY: f32 = 70.0;
const PUSH_IDLE: f32 = 55.0;
const PUSH_HARD: f32 = 80.0;
const PUSH_OVER_S: f32 = 0.06;
const PUSH_LONG_S: f32 = 0.3;
const KEEPS_EASE: f32 = 0.96;
/// And the supply: these servos share one, and it sinks as they push (on that arm by three
/// quarters of a volt for each servo's worth of push, from 5.1 V). Below `SUPPLY_EASY` of the
/// most it has read (evened over `SUPPLY_OVER_S`) nothing is given more of its pace, and
/// below `SUPPLY_LOW` a little is taken off: what is left of it then is the margin against a
/// servo cutting out.
const SUPPLY_EASY: f32 = 0.76;
const SUPPLY_LOW: f32 = 0.70;
const SUPPLY_OVER_S: f32 = 0.15;
/// A joint on a move is still waited for if it is this far behind (degrees: from, and in
/// full): further than its push alone would leave it, which is a joint that is not coming.
const MOVE_LATE_FROM_DEG: f32 = 9.0;
const MOVE_LATE_FULL_DEG: f32 = 14.0;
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
/// **The mark never leaves the arm behind.** On a stroke the plan's clock does not only run
/// slow for a joint that is behind: with one as far behind as counts in full it stands still.
/// What the picture shows of the spray (the mark, the strokes done, the paint) goes by that
/// clock, so the picture cannot paint what the arm has not been to. A joint that is still that
/// far behind after `STUCK_S` is not going to get there: it is let be where it is, said, and
/// the spray goes on from the next pass (less than the two seconds after which a servo pushing
/// with all it has backs off to a fifth of it, as these servos come).
const TRAIL_WAIT_SLOWEST: f32 = 0.0;
/// The clock is slowed for a joint that is behind as soon as it is (over this long), and let
/// run again gently (over `WAIT_EASE_S`): eased down as slowly as up, the mark was centimetres
/// ahead of a joint that had stopped before the plan had so much as slowed.
const WAIT_BRAKE_S: f32 = 0.04;
const STUCK_S: f32 = 1.5;
/// A pass that a joint lets go on (or stops answering on) is taken up again from its beginning
/// this many times; if the joint lets go on it once more, the arm cannot do that pass as it is:
/// it is left unpainted and the spray goes on from the next, instead of trying it for ever.
const RETAKES: u32 = 2;
/// How long a spray writes itself down for (seconds), and how many of those files are kept.
const SPRAY_RECORD_S: f64 = 300.0;
const SPRAY_RECORDS_KEPT: usize = 3;
/// (The plan stands still for a joint 4.5° behind, so this has to be less than that.)
/// Gliding is given up for good if a joint is this far behind, pushing with less than this much
/// of what it has, for this long: it is the servo's own speed that holds it, not a load.
const GLIDE_OFF_DEG: f32 = 3.0;
const GLIDE_OFF_LOAD: i32 = 50;
const GLIDE_OFF_S: f32 = 0.3;
/// **The pace the arm keeps.** A pace (Slow, Medium, Fast) is what a servo with its full supply
/// can follow. A servo whose supply sags has less speed and far less strength to lift the arm
/// with, and an arm sent faster than it can go does not go smoothly more slowly: each joint
/// falls behind, runs flat out to catch up and stops with a jolt when it has. So the whole plan
/// is run at a share of its pace, the same movement more slowly (speeds by that share, pushes
/// by its square), and that share is found from the arm itself. While any joint is falling
/// behind it is taken down, quickly; a road or a move on which one did is followed by a
/// little more taken off, to stand clear of what the arm was found unable to do; and each one
/// done with no joint behind puts a little back. So the arm settles just under what it can
/// follow, and stays there. It is kept for the strokes across, the strokes up and down, and
/// the moves between, each by itself, and remembered from one spray to the next.
const KEEPS_LEAST: f32 = 0.4;
/// What counts for it is a joint that is on the move and behind the way it is going: one that
/// is not keeping up. A joint standing a little off its mark under the arm's weight, or one
/// that is ahead, says nothing about pace, and running the plan more slowly would not mend it.
/// (A joint asked to move slower than this is not on the move: degrees a second.)
const KEEPS_MOVING_DEG_S: f32 = 5.0;
/// Nor is anything more taken off once the plan is already waiting this much for the arm
/// (its clock at so small a share of what the arm is given): if a joint is still behind then,
/// going slower is not what it needs.
const KEEPS_WAITING: f32 = 0.5;
/// How quickly it is taken down while a joint is as far behind as counts in full (a second);
/// what is taken off after a road on which a joint fell behind; what one without puts back.
const KEEPS_DOWN: f32 = 1.5;
const KEEPS_CLEAR: f32 = 0.9;
const KEEPS_BACK: f32 = 1.02;
/// A joint a little behind for a moment (at a turn, as a stroke sets off) is not an arm that
/// cannot keep up: it has to add up to this much, in seconds as far behind as counts in full,
/// before anything is taken off for it.
const KEEPS_BLIP_S: f32 = 0.06;
/// And a little is put back only after a leg on which no joint was ever more than this share
/// of the way to being waited for: between the two nothing is changed, so that an arm that has
/// found its pace stays at it, and one loop is like the next.
const KEEPS_EASY: f32 = 1.0;
/// The share at which a joint last fell behind is not gone back up to: what is put back stops
/// this much under it, and that mark itself is let up only very slowly (by `KEEPS_FORGETS` for
/// each leg gone well). So the arm does not climb back to where it stumbled, stumble, and
/// climb again, loop after loop: it settles a little under what it can do, and tries a little
/// more only now and then.
const KEEPS_UNDER: f32 = 0.93;
const KEEPS_FORGETS: f32 = 1.004;
/// (More is put back after one on which they were never even this share of the way there: an
/// arm sent well under what it can do is not left there long.)
const KEEPS_IDLE: f32 = 0.6;
const KEEPS_BACK_IDLE: f32 = 1.04;
/// Where the share starts, before the arm has shown what it keeps: from the supply the servos
/// read. The paces are set for the supply the arm comes with (5 V for servos rated at 7.4 V,
/// 12 V for those rated at 12). Lifting the arm takes about `CARRIES` of the strength a servo
/// has at its rated voltage, so what is left to move it with falls much faster than the supply
/// does: at 4.2 V a 7.4 V servo has about three fifths of what it has left at 5 V. It is only
/// a first guess (the arm is not weighed): what the arm then does is what counts.
const CARRIES: f32 = 0.4;
/// A hand joint (the gripper, the roll) that stopped short of where it was sent is sent that
/// much short of where it stopped from then on, so that it does not push there again (degrees).
const SHORT_BACK_DEG: f32 = 2.0;

/// The share of its pace the arm starts at on such a supply (volts, as the servos read it).
pub(crate) fn first_share(volts: f32) -> f32 {
    if volts < 0.5 {
        return 1.0; // not read
    }
    let (rated, comes_with) = if volts > 9.0 {
        (12.0, 12.0)
    } else {
        (7.4, 5.0)
    };
    let left = |v: f32| ((v / rated - CARRIES) / (1.0 - CARRIES)).max(0.0);
    // (Under what it comes with, what a pace asks is more than is left sooner than what is
    // left falls: the first guess is set lower than the share of strength alone.)
    (left(volts) / left(comes_with))
        .powf(1.5)
        .clamp(KEEPS_LEAST, 1.0)
}
const SETTLE_S: f32 = 0.15;
const MOVE_SETTLE_S: f32 = 0.25;
/// (A move of the hand alone, the gripper opening or shutting, carries nothing and has
/// nowhere to swing: it is given this long to come to rest.)
const HAND_SETTLE_S: f32 = 0.1;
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
}

/// The object that is painted: a board hung in front of the arm, turning about an upright line
/// through its middle. `centre` is how far out from the base's axis that line is; `wide` and
/// `thick` are its front and its side; and `low` and `high` are from how high to how high above
/// the foot of the arm the strokes go (metres). The board itself goes `EDGE_M` lower and higher
/// than the strokes: that is where the strokes up and down make their turns.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Board {
    pub centre: f32,
    pub wide: f32,
    pub thick: f32,
    pub low: f32,
    pub high: f32,
    /// How far off the face the tool's tip is carried (metres): see `standoff_of`.
    pub standoff: f32,
}

impl Board {
    /// How wide the face is that is towards the arm when the object has made so many quarter
    /// turns (0 the front, 1 the left side, 2 the back, 3 the right side).
    pub fn across(&self, face: usize) -> f32 {
        if face % 2 == 0 {
            self.wide
        } else {
            self.thick
        }
    }

    /// And how far the object goes through, from that face to the one opposite.
    pub fn through(&self, face: usize) -> f32 {
        if face % 2 == 0 {
            self.thick
        } else {
            self.wide
        }
    }

    /// How far out from the base's axis that face is, when it is towards the arm.
    pub fn face(&self, face: usize) -> f32 {
        self.centre - self.through(face) / 2.0
    }

    /// And how far out the tool's tip is carried in front of it.
    pub fn plane(&self, face: usize) -> f32 {
        self.face(face) - self.standoff
    }

    /// Its bottom and its top.
    pub fn bottom(&self) -> f32 {
        self.low - EDGE_M
    }

    pub fn top(&self) -> f32 {
        self.high + EDGE_M
    }

    /// How far from its middle its corners come as it turns.
    pub fn swept(&self) -> f32 {
        self.wide.hypot(self.thick) / 2.0
    }

    /// The booth the object turns in: its front (metres ahead of the base's axis), and how far
    /// it goes to the arm's left of the middle of its door and to its right. The door is 2.9
    /// times as wide as the object's widest face; the front wall stands clear of its corners
    /// as they come round.
    pub fn booth(&self) -> [f32; 3] {
        let door = (self.wide.max(self.thick) * 1.45).max(self.swept() + 0.045);
        [self.centre - self.swept() - 0.035, door * 2.6, door * 3.9]
    }

    /// The least the tool, carried `standoff` off `face`, is from the object's middle, wherever
    /// on that face it is.
    pub fn off_middle(&self, face: usize) -> f32 {
        self.through(face) / 2.0 + self.standoff
    }

    /// Where the tool's tip waits while the object turns: straight in front, at the middle of
    /// its height, as far back as the nearest the tool ever comes to the arm in painting it,
    /// which is clear of its corners whichever way round it is.
    pub fn clear(&self) -> [f32; 3] {
        [
            self.plane(0).min(self.plane(1)),
            0.0,
            (self.low + self.high) / 2.0,
        ]
    }
}

/// One face of the object, as a sheet to paint on: flat, upright, square to the arm, straight in
/// front of it. A point of it is so many metres across from its left edge (as the arm sees it)
/// and so many metres up from the foot of the arm.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sheet {
    /// How far out from the base's axis the tool's tip is carried over it.
    pub plane: f32,
    /// How far it is from its left edge to its right, in metres.
    pub across: f32,
}

impl Sheet {
    /// Where the tool's tip is at a point of the sheet (metres across, metres up): metres
    /// forwards, to the left and up.
    pub fn point(&self, at: (f32, f32)) -> [f32; 3] {
        [self.plane, self.across / 2.0 - at.0, at.1]
    }
}

/// The furthest any part of the arm gets from its base's axis (metres): the shoulder's offset
/// and every link after it laid out straight, and the jaw's few centimetres past the tool's tip.
/// This is the arm's motion range, all of it, whichever way it turns.
pub fn reach_most() -> f32 {
    SHOULDER.0 + UPPER_ARM.0.hypot(UPPER_ARM.1) + FOREARM.0.hypot(FOREARM.1) + TOOL.0.hypot(TOOL.1)
        + 0.02
}

/// How far clear of the object's corners, as it turns, the tool waits where its last stroke
/// ended (metres).
pub const CLEAR_SPARE_M: f32 = 0.04;

/// Whether the tool, where it ends the strokes on `face`, is clear of the object's corners as it
/// turns, by `CLEAR_SPARE_M` at the least.
fn clear_where_it_is(board: &Board, face: usize) -> bool {
    board.off_middle(face) >= board.swept() + CLEAR_SPARE_M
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

    /// With a board so wide and so thick hung with its middle so far out: the tallest run of
    /// heights the tool can be carried at everywhere it has to go, over all four faces (metres
    /// above the foot of the arm); none if the base cannot turn far enough, or the arm reaches
    /// no height at all there.
    fn run_at(&self, centre: f32, wide: f32, thick: f32, standoff: f32) -> Option<(f32, f32)> {
        let flat = Board {
            centre,
            wide,
            thick,
            standoff,
            low: 0.0,
            high: 0.0,
        };
        // Either way round: how far out the tool is carried, at the middle of the face and at
        // its edges (the tool never goes beyond them); and whether the base can turn that far.
        let mut spans = [(0.0f32, 0.0f32); 2];
        for (face, span) in spans.iter_mut().enumerate() {
            let (plane, half) = (flat.plane(face), flat.across(face) / 2.0);
            let turned = half.atan2(plane).to_degrees();
            if !(self.base.has(turned) && self.base.has(-turned)) {
                return None;
            }
            *span = (plane, plane.hypot(half));
        }
        let mut run: Option<(f32, f32)> = None;
        let mut tallest: Option<(f32, f32)> = None;
        for k in 0..=((TOP_M - FLOOR_M) / 0.005).round() as usize {
            let z = FLOOR_M + 0.005 * k as f32;
            let reached = spans.iter().all(|(from, to)| {
                (0..=6).all(|n| self.reaches(from + (to - from) * n as f32 / 6.0, z))
            });
            if reached {
                let now = (run.map(|r| r.0).unwrap_or(z), z);
                run = Some(now);
                if tallest.map(|t| now.1 - now.0 > t.1 - t.0).unwrap_or(true) {
                    tallest = Some(now);
                }
            } else {
                run = None;
            }
        }
        tallest
    }

    /// Where to hang a board so wide and so thick for this arm to paint all four of its faces,
    /// and from how low to how high it can paint it: of all the distances out, one at which it
    /// can be painted tallest (and, where it can be painted as tall as is asked at several,
    /// with the most to spare above and below). Where several distances are as good as each
    /// other, the middle one: as far as may be both from where the arm is folded up, and its
    /// joints have to race, and from where it is stretched out. None if the arm cannot paint
    /// it at all.
    ///
    /// `placed` is where the object really hangs, if the arm has been shown: its middle so far
    /// out and its foot so high. Then it is painted there, as much of its height as the arm
    /// reaches there; none if that is next to nothing.
    pub(crate) fn board(
        &self,
        wide: f32,
        thick: f32,
        tall: f32,
        placed: Option<(f32, f32)>,
        standoff: f32,
    ) -> Option<Board> {
        if let Some((centre, foot)) = placed {
            let (low, high) = self.run_at(centre, wide, thick, standoff)?;
            let (low, high) = (low.max(foot), high.min(foot + tall));
            if high - low < 2.0 * EDGE_M + 0.02 {
                return None;
            }
            return Some(Board {
                centre,
                wide,
                thick,
                standoff,
                low: low + EDGE_M,
                high: high - EDGE_M,
            });
        }
        let mut found: Vec<(f32, Board)> = Vec::new();
        // The nearest the tool comes to the arm (in front of the object's deeper way through)
        // every half centimetre out from the nearest it may come, over 14 cm.
        for i in 0..=28 {
            let near = NEAREST_M + 0.005 * i as f32;
            let centre = near + standoff + wide.max(thick) / 2.0;
            let Some((low, high)) = self.run_at(centre, wide, thick, standoff) else {
                continue;
            };
            let got = (high - low).min(tall);
            if got < 2.0 * EDGE_M + 0.02 {
                continue;
            }
            let middle = (low + high) / 2.0;
            found.push((
                got * 100.0 + (high - low),
                Board {
                    centre,
                    wide,
                    thick,
                    standoff,
                    low: middle - got / 2.0 + EDGE_M,
                    high: middle + got / 2.0 - EDGE_M,
                },
            ));
        }
        let best = found.iter().map(|f| f.0).fold(f32::MIN, f32::max);
        let good: Vec<Board> = found
            .into_iter()
            .filter(|f| f.0 >= best - 1e-5)
            .map(|f| f.1)
            .collect();
        good.get(good.len() / 2).copied()
    }
}

/// The hand, where the arm has one that is calibrated: the wrist's roll and where it is turned to
/// at each of the four faces, and the gripper and where it is shut and open (counts).
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Hand {
    pub roll: Option<(u8, [i32; PLACES])>,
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
    /// Not one of the roads laid out for the face: a stroke over a patch that was left bare
    /// (see `touch.rs`). Nothing is learnt from it for the roads.
    extra: bool,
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

    /// A number that stands for the road itself: where it goes, piece by piece. Two trails with
    /// the same number are the same road, and what was learnt of one holds for the other (see
    /// `KeptRoad`). `with` is whatever else the learning hangs on (the pace, the joints' scales).
    fn print(&self, with: u64) -> u64 {
        let mut print = Print(with ^ 0xcbf2_9ce4_8422_2325);
        print.take(self.upright as i64);
        print.take(self.pieces.len() as i64);
        let tenths = |metres: f32| (metres * 10_000.0).round() as i64;
        for end in &self.ends {
            print.take(tenths(*end));
        }
        const PLACES_ALONG: usize = 24;
        for k in 0..=PLACES_ALONG {
            let p = self.point(self.length() * k as f32 / PLACES_ALONG as f32);
            p.iter().for_each(|x| print.take(tenths(*x)));
        }
        print.0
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

/// A joint that is asked to move and is not moving (see `UNSTICK_`).
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Unstick {
    /// What is added to its goal for it now (counts, the way it is asked to go).
    push: f32,
    /// Which way it was last asked to go, and for how long it has been behind and hardly
    /// moving though asked.
    way: f32,
    stood: f32,
    /// Where it was over the last few ticks (to tell how fast it is really going).
    was: [f32; UNSTICK_SPAN],
    seen: usize,
    /// On this run the way it is asked: it had to be given something, and it has got going.
    needed: bool,
    going: bool,
}

impl Unstick {
    /// A tick: the speed the joint is asked for (counts a second), how far it is from where
    /// it should be, where it is, how far it is already being told beyond where it is, and
    /// what it took the last time, each way. Gives what to add to its goal.
    pub(crate) fn given(
        &mut self,
        asked: f32,
        error: f32,
        here: f32,
        told: f32,
        broke: &mut [f32; 2],
    ) -> f32 {
        // How fast it is really going, over the last few ticks.
        let before = if self.seen >= UNSTICK_SPAN {
            self.was[self.seen % UNSTICK_SPAN]
        } else {
            here
        };
        self.was[self.seen % UNSTICK_SPAN] = here;
        self.seen += 1;
        let fade = |push: f32| push - push * (TICK_S / UNSTICK_FADE_S).min(1.0);
        let way = if asked.abs() < counts(UNSTICK_ASKED_DEG_S) {
            0.0
        } else {
            asked.signum()
        };
        if way != self.way {
            // A run one way is over. One that needed nothing leaves a little less kept for
            // the next: what a joint took once it may not take for ever.
            if self.way != 0.0 && !self.needed {
                broke[(self.way > 0.0) as usize] *= 0.8;
            }
            self.way = way;
            self.stood = 0.0;
            self.needed = false;
            self.going = false;
        }
        if way == 0.0 {
            self.push = fade(self.push);
            return self.push;
        }
        let memory = &mut broke[(way > 0.0) as usize];
        let speed = (here - before) * way / (UNSTICK_SPAN as f32 * TICK_S);
        let behind = error * way > UNSTICK_SHORT;
        if !behind || speed >= UNSTICK_GOING * asked.abs() {
            // Where it should be, or going as it is asked: nothing more is wanted.
            if self.push.abs() > 1.0 && !self.going {
                // (What it took this time, half and half with what it took before.)
                *memory = 0.5 * *memory + 0.5 * self.push.abs();
            }
            self.going = true;
            self.stood = 0.0;
            self.push = fade(self.push);
            return self.push;
        }
        if speed >= UNSTICK_CREEPING * asked.abs() {
            // Under way, if not yet at speed: what it has is left on it.
            self.stood = 0.0;
            return self.push;
        }
        // Behind, and standing or creeping.
        self.stood += TICK_S;
        if self.stood < UNSTICK_AFTER_S || self.stood > UNSTICK_FOR_S {
            if self.stood > UNSTICK_FOR_S {
                self.push = fade(self.push);
            }
            return self.push;
        }
        self.needed = true;
        self.going = false;
        let first = UNSTICK_FIRST * *memory;
        let now = self.push * way;
        let more = if now < first {
            // (What it took before is put on quickly, but not at a jump: over six hundredths
            // of a second, however much it is.)
            (now + (first / UNSTICK_FIRST_S).max(UNSTICK_RATE) * TICK_S).min(first)
        } else {
            now + UNSTICK_RATE * TICK_S
        };
        // Never more in all than a servo should be asked for.
        let room = (UNSTICK_PUSH - (told * way).max(0.0)).max(0.0);
        self.push = way * more.min(UNSTICK_MOST).min(room);
        self.push
    }
}

/// A move of several joints together from one place to another, each going the same share of
/// its way at every moment, so they set out together and arrive together. The share is that of
/// a move that picks up speed steadily, keeps it, and loses it steadily, with the corners of
/// that rounded off (averaged over `MOVE_EASE_S`): nothing starts or stops with a jerk.
#[derive(Clone, Debug)]
pub(crate) struct Sweep {
    /// Each joint: where it sets out from and where it is going (counts).
    pub joints: Vec<(u8, f32, f32)>,
    /// The most speed, and the pick-up of speed, as shares of the way a second (and a second).
    pub top: f32,
    pub push: f32,
    /// The most speed any of the joints is to have on it (counts a second).
    pub limit: f32,
    /// How long its corners are rounded off over (seconds).
    pub ease: f32,
}

impl Sweep {
    /// How long it would take with nothing rounded off, and how long it is picking up speed.
    fn plain(&self) -> (f32, f32) {
        let ramp = self.top / self.push;
        if self.push * ramp * ramp >= 1.0 {
            // Too short to get up to speed: up, and straight down again.
            let ramp = (1.0 / self.push).sqrt();
            (2.0 * ramp, ramp)
        } else {
            (1.0 / self.top + ramp, ramp)
        }
    }

    /// How long it takes.
    pub(crate) fn seconds(&self) -> f32 {
        self.plain().0 + self.ease
    }

    /// The share of the way gone `t` seconds in.
    pub(crate) fn share(&self, t: f32) -> f32 {
        let (whole, ramp) = self.plain();
        let fastest = self.push * ramp;
        let plain = |t: f32| -> f32 {
            if t <= 0.0 {
                0.0
            } else if t < ramp {
                0.5 * self.push * t * t
            } else if t < whole - ramp {
                0.5 * self.push * ramp * ramp + fastest * (t - ramp)
            } else if t < whole {
                1.0 - 0.5 * self.push * (whole - t) * (whole - t)
            } else {
                1.0
            }
        };
        const PARTS: usize = 16;
        (0..PARTS)
            .map(|k| plain(t - self.ease * (k as f32 + 0.5) / PARTS as f32))
            .sum::<f32>()
            / PARTS as f32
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
    /// Nothing: the arm stands where it is while the object is turned a quarter of the way
    /// round. It takes so many seconds; `from` is how much of the turn was done already (when
    /// the stop came in the middle of it); and `by_hand`, the seconds do not begin until the
    /// arm is told that the object has been turned.
    Wait {
        seconds: f32,
        from: f32,
        by_hand: bool,
        /// It is not the object turning but the conveyor moving: the finished object is
        /// carried out and the next one in.
        line: bool,
    },
}

#[derive(Clone)]
struct Leg {
    motion: Motion,
    /// What it is, for the window: "left side  ·  getting there"; for a trail, the place, and
    /// the piece of the trail it is on is added to it.
    name: String,
    /// The face it is painting (or getting to, or opening and shutting the gripper at), if any.
    place: Option<usize>,
    /// Which face of the object is towards the arm while it is at this (0 the front, 1 the left
    /// side, 2 the back, 3 the right side): for a wait, the face before the turn.
    face: usize,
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
    /// The share of its pace the arm keeps up with (see `KEEPS_`): on the strokes across, on
    /// the strokes up and down, and on the moves between places.
    keeps: [f32; 3],
    /// The share of it at which a joint last fell behind on each (see `KEEPS_UNDER`), and the
    /// share this leg began at.
    fell_at: [f32; 3],
    began_at: f32,
    /// How much the joints have been behind on this leg, added up (seconds as far behind as
    /// counts in full).
    lagged: f32,
    /// And the furthest any of them has been behind on it (degrees).
    worst: f32,
    #[cfg(test)]
    behind_now: [f32; 4],
    /// How hard the hardest-working of the joints that carry the tool is pushing (percent of
    /// all it has, evened: see `PUSH_`), the most that has been on this leg, and the lowest
    /// the supply has been on it (volts).
    effort: f32,
    pushed: f32,
    sank: f32,
    /// The same push evened over longer (see `PUSH_LONG_S`) and the most that has been on
    /// this leg; and the supply evened (see `SUPPLY_OVER_S`).
    strain: f32,
    strained: f32,
    supply: f32,
    /// What each of the four joints is told beyond where it is to go (counts), going down its
    /// scale and going up it, on the strokes across and on the strokes up and down (see
    /// `BIAS_`).
    bias: [[[f32; 2]; 4]; 2],
    /// A joint asked to move that is not moving (see `UNSTICK_`): what each is being given
    /// for it now, and what it took to set each going the last time, down its scale and up it.
    unstick: [Unstick; 4],
    broke: [[f32; 2]; 4],
    /// Whether anything has been found yet for a joint on a kind of stroke. Until it has, what
    /// the joint was being told as it stood (which is what holds it up there) is where both
    /// ways begin.
    bias_begun: [[bool; 4]; 2],
    /// On a stroke: how far the tool's tip is from its mark, by what the servos read (metres).
    off: Option<f32>,
    /// How long the plan has stood still for a joint that is not getting to its place, and the
    /// nearest that joint has come to it meanwhile (degrees): one that is still coming, however
    /// slowly, is waited for.
    stuck_for: f32,
    stuck_nearest: f32,
    /// The pass last taken up again after a joint let go on it (the leg, and the piece the
    /// pass begins with), and how many times it has been.
    retaken: Option<((usize, usize), u32)>,
    /// On a trail of short strokes: the share of its pace it is run at so that each stroke has
    /// the time a stroke is given at the least (see `Pace::stroke_s`); 1 on any other.
    eased: f32,
    /// A hand joint that stopped short of where it was sent: where it was sent, and where it
    /// is sent instead from then on. And the joints that has been said of.
    short: HashMap<(u8, i32), i32>,
    told_short: HashSet<u8>,
    /// On hold under the stop.
    held: bool,
    /// How closely the tool keeps to its mark, this loop and the one before.
    meter: Meter,
    /// What has been learnt of each road, by place and road.
    learnt: HashMap<(usize, usize), Learnt>,
    /// The roads of this spray, by face and by way: what stands for each (`Trail::print`).
    prints: HashMap<(usize, usize), u64>,
    /// The road under way was taken from its beginning and has not been broken off.
    clean: bool,
    /// For how long each joint has been far behind without straining while its goals glide:
    /// the sign of a servo that does not take a goal's speed as this program means it.
    dragging: [f32; 4],
    /// Until when a joint that stands still is not taken to have met something.
    forgiven_until: f64,
    /// While the object turns (or the conveyor moves): how much of that is done.
    share: f32,
    /// The move under way from one place to another: which joints, from where to where, and
    /// how it is timed.
    sweep: Option<Sweep>,
    /// The arm has been told that the object was turned by hand.
    hand_turned: bool,
    /// The object and its four faces as sheets, and how long a quarter turn of it takes.
    board: Board,
    sheets: [Sheet; PLACES],
    turn_s: f32,
    /// What is painted of the object in front of the arm (see `touch.rs`).
    cover: Coverage,
    /// By hand: the program waits while a person takes the tool over the object.
    touch: Option<Touch>,
    /// The share of their pace the strokes across are given since they read as shaking.
    steadied: f32,
    /// The faces whose bare patches have been gone over on this object (once each).
    touched: [bool; PLACES],
    /// When this object was begun.
    object_began: f64,
}

impl Spray {
    /// (For the tests: how fast the plan's clock is running.)
    #[cfg(test)]
    pub(crate) fn rate_now(&self) -> f32 {
        self.rate
    }
    /// (For the tests: how far each joint is from where the plan has it now, in degrees,
    /// counted the way it is going.)
    #[cfg(test)]
    pub(crate) fn behind_now(&self) -> [f32; 4] {
        self.behind_now
    }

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
            format!("object {}  ·  ", self.coat)
        };
        if let Some(touch) = &self.touch {
            return format!("{coat}{}", self.touch_figure(touch));
        }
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
            Motion::Move { .. } | Motion::Wait { .. } => leg.name.clone(),
        };
        match &self.waiting {
            Some(what_for) => format!("{coat}{what}  ·  waiting for {what_for}"),
            None if self.held => format!("{coat}{what}  ·  on hold"),
            None => format!("{coat}{what}"),
        }
    }

    /// How closely the tool has kept to its mark, this loop and the last.
    pub(crate) fn stats(&self) -> SprayStats {
        SprayStats {
            loop_no: self.coat,
            now: self.meter.places(),
            last: self.meter.last,
            keeps: self.keeps,
            rough: self.meter.roughness(),
            rough_last: self.meter.rough_last,
            supply_low: self.meter.supply_low,
            steadied: self.steadied,
        }
    }

    /// Where the tool is asked to be at this moment, while it is on a road.
    pub(crate) fn mark(&self) -> Option<[f32; 3]> {
        match &self.leg().motion {
            Motion::Trail(trail) if self.asked && !self.held => {
                self.along.map(|along| trail.point(along))
            }
            _ => None,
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
        self.clean = false;
        // (By hand, the program is waiting already: the keys are let go and the paint is shut.)
        if let Some(touch) = self.touch.as_mut() {
            touch.keys = (0, 0);
            touch.paint = false;
            touch.spraying = false;
            touch.sent = false;
            self.held = true;
            return;
        }
        let leg = self.leg().clone();
        if let (Motion::Trail(trail), true, Some(along)) = (&leg.motion, self.asked, self.along) {
            let mut onward = (**trail).clone();
            let from = along.clamp(onward.plan.from, onward.length());
            onward.plan = plan(&self.geometry, &onward, from, &self.pace);
            let onward = Leg {
                motion: Motion::Trail(Box::new(onward)),
                ..leg.clone()
            };
            match self.detour.front_mut() {
                Some(front) => *front = onward,
                None => self.detour.push_back(onward),
            }
        }
        // In the middle of a turn of the object: what is left of the turn, from where it is.
        if let (
            Motion::Wait {
                seconds,
                from,
                by_hand,
                line,
            },
            true,
        ) = (&leg.motion, self.asked)
        {
            let done = ((self.share - from) / (1.0 - from).max(1e-3)).clamp(0.0, 1.0);
            let onward = Leg {
                motion: Motion::Wait {
                    seconds: (seconds * (1.0 - done)).max(0.1),
                    from: self.share.clamp(0.0, 1.0),
                    by_hand: *by_hand && !self.hand_turned,
                    line: *line,
                },
                ..leg.clone()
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

    /// The object has been turned by hand. Says whether the spray was waiting for that.
    pub(crate) fn object_turned(&mut self) -> bool {
        let waited = self.wants_turn();
        if waited {
            self.hand_turned = true;
        }
        waited
    }

    /// It is waiting for the object to be turned by hand.
    pub(crate) fn wants_turn(&self) -> bool {
        matches!(self.leg().motion, Motion::Wait { by_hand: true, .. })
            && !self.hand_turned
            && self.waiting.is_none()
    }

    /// Where it is on its loop, for the picture of it.
    pub(crate) fn now(&self) -> SprayAt {
        if let Some(touch) = &self.touch {
            return self.touch_now(touch);
        }
        let along = match &self.leg().motion {
            // On hold on a trail: the mark stands where the rest of the trail sets out from.
            Motion::Trail(trail) if self.held => Some((trail.upright as usize, trail.plan.from)),
            Motion::Trail(trail) if self.asked && self.waiting.is_none() => {
                self.along.map(|along| (trail.upright as usize, along))
            }
            _ => None,
        };
        let leg = self.leg();
        let turning = matches!(leg.motion, Motion::Wait { line: false, .. });
        let moving = matches!(leg.motion, Motion::Wait { line: true, .. });
        SprayAt {
            coat: self.coat,
            place: self.station(),
            along,
            waiting: self.waiting.is_some() || self.held,
            facing: leg.face as f32 + if turning { self.share } else { 0.0 },
            turning,
            wants_turn: self.wants_turn(),
            moving,
            moved: (self.coat - 1) as f32 + if moving { self.share } else { 0.0 },
            off: if along.is_some() { self.off } else { None },
            by_hand: false,
            paint: false,
            hand: None,
        }
    }

    /// Which face it is at (0 the front, 1 the left side, 2 the back, 3 the right side), if any.
    pub(crate) fn station(&self) -> Option<usize> {
        match &self.touch {
            Some(touch) => Some(touch.face),
            None => self.leg().place,
        }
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
            Motion::Move { .. } | Motion::Wait { .. } => 0,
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
        self.take_up(from_next_pass, true);
    }

    /// `broke`: something went wrong on the pass (and it was not a person taking the tool).
    fn take_up(&mut self, from_next_pass: bool, broke: bool) {
        self.asked = false;
        self.nagged.clear();
        self.clean = false;
        let leg = self.leg().clone();
        let Motion::Trail(trail) = &leg.motion else {
            return;
        };
        // A pass that had to be broken off (a servo cut out, the board went, a joint could
        // not get there) is not gone at again as fast: that kind of stroke is given a tenth
        // less of its pace, and what it was going at is not climbed back to (see `KEEPS_`).
        let kind = trail.upright as usize;
        if broke {
            self.fell_at[kind] = self.fell_at[kind].min(self.began_at);
            self.keeps[kind] = (self.keeps[kind] * KEEPS_CLEAR).max(KEEPS_LEAST);
        }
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
                        ..leg.clone()
                    });
                    return;
                }
            }
        }
        let g = self.geometry;
        let index = leg.place.unwrap_or(0).min(PLACES - 1);
        let at = |motion: Motion, name: String| Leg {
            motion,
            name,
            place: leg.place,
            face: leg.face,
        };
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
            legs.push_back(at(
                Motion::Move {
                    targets: vec![(id, shut)],
                    speed: self.pace.grip,
                },
                format!("{}  ·  closing the gripper", leg.name),
            ));
        }
        legs.push_back(at(
            Motion::Move {
                targets: back,
                speed: self.pace.travel,
            },
            format!("{}  ·  going back to {}", leg.name, trail.labels[piece]),
        ));
        if let Some((id, _, open)) = self.hand.grip {
            legs.push_back(at(
                Motion::Move {
                    targets: vec![(id, open)],
                    speed: self.pace.grip,
                },
                format!("{}  ·  opening the gripper", leg.name),
            ));
        }
        legs.push_back(at(
            Motion::Trail(Box::new(trail.starting_at(&g, piece, &self.pace))),
            leg.name.clone(),
        ));
        self.detour = legs;
        self.piece = piece;
    }

    /// The board went away with the spray switched on: it waits for it, and takes up again at
    /// the pass it was on.
    pub(crate) fn board_went(&mut self) {
        // (By hand: the program was waiting already, at the pass it was on.)
        if self.touch.take().is_none() {
            self.take_up_again(false);
        }
        self.asked = false;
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
    // The base faces the object half way between the two angles kept for it (as its card shows
    // them; the app sets both to the one angle).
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
            "The base cannot turn to where it is set to face the object ({:.1}° to {:.1}°): it is taken as far as its travel goes, {:.1}° to {:.1}°.",
            area.pan_from.min(area.pan_to),
            area.pan_from.max(area.pan_to),
            base.degrees_of(low.round() as i32).min(base.degrees_of(high.round() as i32)),
            base.degrees_of(low.round() as i32).max(base.degrees_of(high.round() as i32)),
        ));
    }
    let facing = (low + high) / 2.0;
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
    };
    Ok((geometry, notes))
}

/// One face of the object as it is to be painted: its sheet, and the two roads over it (the
/// strokes across, then the strokes up and down), each a list of pieces with what each is and the
/// piece its pass begins with. A narrow face has no strokes across.
pub(crate) struct Place {
    pub sheet: Sheet,
    pub rows: Vec<(Piece, String, usize)>,
    pub columns: Vec<(Piece, String, usize)>,
}

/// The whole of what is painted, laid out: the object, and its four faces; and what there is
/// to say about it (it could not be painted as tall as it was set, say).
pub(crate) struct Layout {
    pub board: Board,
    pub places: Vec<Place>,
    pub notes: Vec<String>,
    /// One coat (see `SprayConfig::cross`): the paint is laid where the tool really is.
    pub one_coat: bool,
}

/// The object as the Spray tab has it set, in metres: how wide, how tall, how thick.
pub(crate) fn object_of(area: &SprayConfig) -> (f32, f32, f32) {
    let within = |cm: f32, (least, most): (f32, f32)| {
        if cm.is_finite() {
            (cm / 100.0).clamp(least, most)
        } else {
            least
        }
    };
    (
        within(area.wide_cm, WIDE_M),
        within(area.tall_cm, TALL_M),
        within(area.thick_cm, THICK_M),
    )
}

/// Where the object really hangs, if the arm has been shown: its middle out from the base's
/// axis and its foot above the foot of the arm (metres).
pub(crate) fn placed_of(area: &SprayConfig) -> Option<(f32, f32)> {
    (area.placed && area.out_cm.is_finite() && area.foot_cm.is_finite()).then(|| {
        (
            (area.out_cm / 100.0).clamp(OUT_M.0, OUT_M.1),
            (area.foot_cm / 100.0).clamp(FOOT_M.0, FOOT_M.1),
        )
    })
}

/// How many strokes up and down go on a face, over so much of its width, where the strokes
/// across the object are `apart`: as many as lie as far apart as those do, so that the paint
/// goes on as thick one way as the other and the turns between strokes are as easy. Never fewer
/// than two if there are to be any (one stroke up and one back down), nor more than the most
/// strokes there may be. (`narrow`: the face is too narrow for strokes across.)
pub(crate) fn columns_for(over: f32, apart: f32, strokes: usize, narrow: bool) -> usize {
    if strokes < 2 {
        // (One stroke each way: a wide face has its one stroke across, and a narrow face, which
        // has none across, its one stroke down.)
        return usize::from(narrow);
    }
    ((over / apart.max(1e-4)).round() as usize + 1).clamp(2, MOST_STROKES)
}

/// Lay the loop out for an arm that lies as `geometry` says, as the Spray tab has it set. The
/// arm does not come into it beyond that: the spray drives the arm along this, and the picture on
/// the Spray tab is drawn from the very same.
pub(crate) fn layout(geometry: &Geometry, area: &SprayConfig) -> Result<Layout> {
    let strokes = area.strokes.clamp(1, MOST_STROKES);
    let pace = PACES[area.speed.min(2)];
    let (wide, tall, thick) = object_of(area);
    let placed = placed_of(area);
    let standoff = standoff_of(area);
    let Some(board) = geometry.board(wide, thick, tall, placed, standoff) else {
        if let Some((centre, foot)) = placed {
            bail!("This arm cannot paint the object where it was shown to hang (its middle {:.1} cm out, its foot {:.1} cm up): it reaches next to none of it there. Show it again with the object nearer the middle of the arm's reach, or set Position back to Automatic (Spray tab).", centre * 100.0, foot * 100.0);
        }
        bail!("This arm cannot reach an object {:.0} cm wide and {:.1} cm thick anywhere in front of it: set a smaller one on the Spray tab. If it reaches nothing at all, its shoulder, elbow or wrist has too little travel: calibrate them over their whole travel (Calibrate tab); and if the arm reaches the wrong way, turn 'It reaches back or down' round on the Spray tab.", wide * 100.0, thick * 100.0);
    };
    let mut notes = Vec::new();
    let painted = board.top() - board.bottom();
    if painted < tall - 0.004 {
        notes.push(match placed {
            Some((_, foot)) => format!(
                "The object hangs from {:.1} to {:.1} cm up where it was shown, and there this arm can paint from {:.1} to {:.1}: it paints that much of it.",
                foot * 100.0,
                (foot + tall) * 100.0,
                board.bottom() * 100.0,
                board.top() * 100.0,
            ),
            None => format!(
                "The object is set {:.0} cm tall, and at that width this arm can paint {:.0} cm of height: it paints the middle {:.0} cm.",
                tall * 100.0,
                painted * 100.0,
                painted * 100.0,
            ),
        });
    }
    let (low, high) = (board.low, board.high);
    // The rows, from the top one to the bottom one.
    let spread = |n: usize| -> f32 {
        if strokes > 1 {
            n as f32 / (strokes - 1) as f32
        } else {
            0.5
        }
    };
    let heights: Vec<f32> = (0..strokes)
        .map(|n| high - (high - low) * spread(n))
        .collect();
    // How far past the end of a stroke the tool needs to lose its speed and pick it up again;
    // and how far apart the strokes across are (the strokes up and down are set as far apart).
    let enough = (TURN_SPARE * pace.tool * pace.tool / (2.0 * pace.tool_push)).max(0.02);
    let apart = (high - low) / (strokes.max(2) - 1) as f32;
    // One coat: the face from its bottom to its top is so many bands, each with its stroke
    // along its middle. Every stroke then has as much of the face above it as below, the top
    // one and the bottom one included: nothing is left to the edge of the spray.
    let reach = reach_at(standoff);
    let (heights, apart) = if area.cross {
        (heights, apart)
    } else {
        let band = (board.top() - board.bottom()) / strokes as f32;
        (
            (0..strokes)
                .map(|n| (board.top() - band * (n as f32 + 0.5)).clamp(low, high))
                .collect(),
            band,
        )
    };
    let mut places = Vec::with_capacity(PLACES);
    for face in 0..PLACES {
        let across = board.across(face);
        let sheet = Sheet {
            plane: board.plane(face),
            across,
        };
        // Across: from the top-left, across, round and down a row, back across, … to the
        // bottom, without a stand anywhere. The tool stays over the face: each stroke stops a
        // little short of the edge, and the turn to the next is made in the room that leaves,
        // touching the edge and not crossing it. (What the tool sprays reaches the edge.) A
        // narrow face has none of these: there is no room on it to turn.
        // (A turn is never deeper than the strokes are apart, so that it is a round turn and
        // not a hairpin too sharp to take without all but stopping.)
        let within = enough.min(EDGE_M).min(across * 0.2).min(apart * 0.9);
        // (One coat: and never so far short of the edge that the spray, from where a stroke
        // ends, does not reach the corner of the face beyond it.)
        let within = if area.cross {
            within
        } else {
            let ends = (apart / 2.0).max(EDGE_M);
            let to_corner = (CORNER_COUNTED * reach).powi(2) - ends.powi(2);
            within.min(to_corner.max(0.0).sqrt()).max(0.002)
        };
        let (lo, hi) = (within, across - within);
        let mut rows: Vec<(Piece, String, usize)> = Vec::new();
        let mut u = lo;
        if across >= ROWS_FROM_M {
            for (row, z) in heights.iter().enumerate() {
                let to = if u == lo { hi } else { lo };
                let first = rows.len();
                rows.push((
                    Piece::Line {
                        from: (u, *z),
                        to: (to, *z),
                    },
                    format!("across {} of {strokes}", row + 1),
                    first,
                ));
                if let Some(next) = heights.get(row + 1) {
                    let heading = (if to > u { 1.0 } else { -1.0 }, 0.0);
                    rows.push((
                        hairpin((to, *z), heading, (0.0, -1.0), z - next, within),
                        "down a row".into(),
                        first,
                    ));
                }
                u = to;
            }
        }
        // Up and down, over the same face: on a wide face from where the strokes across ended
        // (the bottom, at the left if they were an even number), up, round and along, down, …
        // to the other side, the outermost strokes as far in from the edges as the strokes
        // across stop short of them. On a narrow face, which has had no strokes across, from
        // the top: down, round and along, up, with the strokes set in from its edges.
        let narrow = across < ROWS_FROM_M;
        let count = if area.cross {
            columns_for(
                if narrow { across } else { hi - lo },
                apart,
                strokes,
                narrow,
            )
        } else if !narrow {
            // One coat: a face that has had its strokes across has had its coat.
            0
        } else {
            // And a thin side is one stroke down its middle: the spray is wider than it is.
            1
        };
        let mut columns: Vec<(Piece, String, usize)> = Vec::new();
        if count > 0 {
            let (first_u, gap, mut z) = if rows.is_empty() {
                (across * 0.5 / count as f32, across / count as f32, high)
            } else {
                (lo, (hi - lo) / (count - 1).max(1) as f32, low)
            };
            let side = if rows.is_empty() || u < across / 2.0 {
                1.0
            } else {
                -1.0
            };
            let mut u = if side > 0.0 {
                first_u
            } else {
                across - first_u
            };
            for column in 0..count {
                let end = if z == low { high } else { low };
                let first = columns.len();
                columns.push((
                    Piece::Line {
                        from: (u, z),
                        to: (u, end),
                    },
                    format!("up and down {} of {count}", column + 1),
                    first,
                ));
                if column + 1 < count {
                    let heading = (0.0, if end > z { 1.0 } else { -1.0 });
                    columns.push((
                        hairpin(
                            (u, end),
                            heading,
                            (side, 0.0),
                            gap,
                            enough.min(EDGE_M).min(gap * 0.9),
                        ),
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
            columns,
        });
    }
    Ok(Layout {
        board,
        places,
        notes,
        one_coat: !area.cross,
    })
}

// -- the picture ---------------------------------------------------------------------------------
//
// What the Spray tab draws is not a drawing of the spray: it is the spray's own layout, sampled.
// The window works it out for itself from the arm's settings (it is the same function the control
// loop lays its trails with, and it needs nothing else), so the loop is never asked to stop and
// describe itself; all the loop gives out, every tick, is how far along it is.

// -- how closely it keeps to its mark ---------------------------------------------------------

/// How closely the tool kept to its mark at one place over one loop.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PlaceStats {
    /// How far the tool was from the point of the road it was asked to be at, on the average
    /// and at the most, in millimetres; by the arm's model, from what the servos read.
    pub mean_mm: f32,
    pub worst_mm: f32,
    /// How many times a joint stepped back while it was meant to be going forwards: the jerks
    /// and stutters a servo makes when it sticks and lets go.
    pub stutters: u32,
    /// How many readings went into it (none: the place was not reached this loop).
    pub samples: u32,
}

/// The same for the four faces, this loop so far and the whole of the loop before.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SprayStats {
    pub loop_no: u32,
    pub now: [PlaceStats; PLACES],
    pub last: Option<(u32, [PlaceStats; PLACES])>,
    /// The share of the pace it is set to that the arm is run at, because that is what it
    /// keeps up with: on the strokes across, on the strokes up and down, and on the moves
    /// between places. (All of it, on an arm with its full supply.)
    pub keeps: [f32; 3],
    /// Steadiness (see `ROUGH_`): how far the joints' speed is from the speed they are asked
    /// for, on the average, in degrees a second: on the strokes across and on the strokes up
    /// and down, this object so far; and the whole of the object before.
    pub rough: [f32; 2],
    pub rough_last: Option<[f32; 2]>,
    /// The lowest the servos' supply has read on this object (volts; 0 before it is known).
    pub supply_low: f32,
    /// The strokes across are given this share of their pace because they read as shaking.
    pub steadied: f32,
}

/// **Steadiness.** An arm that shakes is one whose joints are thrown: they stand, then go
/// faster than anything they were asked for, then stand again. A joint that merely runs behind
/// what it is asked (as every servo does, by a fifteenth of a second) is not shaking, however
/// fast the stroke. So every tick on a stroke the speed of each of the four joints over the
/// last twentieth of a second is set against the fastest it was asked to go at any moment of
/// the last fifth of a second, and what it goes over that by, if anything, is taken for the
/// worst of the four; the average of that over an object's strokes is its roughness, in
/// degrees a second.
///
/// The figures below are not guesses. On the arm this was written for, by its own recordings:
/// the runs its operator let go on for an hour each read 0.5 to 1.1 on the strokes across;
/// the two runs that were switched off after twenty seconds for shaking read 2.4 and 3.0.
/// (On the strokes up and down the runs that were let go on read 0.4 to 2.9 and the two that
/// were switched off 1.2 and 1.4, so there is no line to draw there: that figure is shown
/// and nothing is done about it.)
pub const ROUGH_STEADY: f32 = 1.75;
pub const ROUGH_SHAKING: f32 = 2.2;
/// An object whose strokes across read as shaking: the next one's are given this much of the
/// pace they had, and never less than `STEADIED_LEAST` of what they were planned at.
const STEADIED_BY: f32 = 0.88;
const STEADIED_LEAST: f32 = 0.6;
const ROUGH_TICKS: usize = 5;
/// The share of its resting voltage at which the supply begins to slow the plan, and at which
/// it has slowed it all it will (see `supply_ease`).
const SUPPLY_EASES: f32 = 0.81;
const SUPPLY_GIVES: f32 = 0.77;
/// How far back what a joint was asked is looked at (ticks).
const ROUGH_BACK: usize = 20;

/// A joint counts as stepping back if the plan moves it at least this many counts in a tick one
/// way and it moves at least this many the other.
const STUTTER_PLAN_COUNTS: f32 = 1.0;
const STUTTER_BACK_COUNTS: f32 = 2.0;

#[derive(Clone, Debug, Default)]
pub(crate) struct Meter {
    sum: [f64; PLACES],
    n: [u32; PLACES],
    worst: [f32; PLACES],
    stutters: [u32; PLACES],
    /// What the plan asked of each joint and where it read, the tick before.
    prev: Option<([f32; 4], [f32; 4])>,
    /// Each joint is stepping back at the moment (so that one step back counts once).
    against: [bool; 4],
    last: Option<(u32, [PlaceStats; PLACES])>,
    /// For the steadiness: what was asked and read over the last few ticks; and the roughness
    /// added up, by kind of stroke (across, up and down), with what the object before came to.
    lately: VecDeque<([f32; 4], [f32; 4])>,
    asked_lately: VecDeque<[f32; 4]>,
    rough: [(f64, u32); 2],
    rough_last: Option<[f32; 2]>,
    /// The lowest the supply has read on this object.
    supply_low: f32,
}

impl Meter {
    /// `set`: where each joint's setpoint stands (what its servo is being walked to), which is
    /// what the steadiness is taken against, as it is in the recordings the figures come from.
    pub(crate) fn note(
        &mut self,
        place: usize,
        kind: usize,
        off_m: f32,
        asked: [f32; 4],
        read: [f32; 4],
        set: [f32; 4],
    ) {
        let p = place.min(PLACES - 1);
        if self.prev.is_none() {
            self.lately.clear();
            self.asked_lately.clear();
        }
        self.lately.push_back((set, read));
        if self.lately.len() > ROUGH_TICKS + 1 {
            self.lately.pop_front();
        }
        if self.lately.len() == ROUGH_TICKS + 1 {
            let (then_set, then_read) = self.lately[0];
            let over = ROUGH_TICKS as f32 * TICK_S;
            // How fast each joint is asked to go now, kept for a fifth of a second.
            let asked: [f32; 4] = std::array::from_fn(|j| deg((set[j] - then_set[j]) / over).abs());
            self.asked_lately.push_back(asked);
            if self.asked_lately.len() > ROUGH_BACK + 1 {
                self.asked_lately.pop_front();
            }
            let worst = (0..4)
                .map(|j| {
                    let most = self
                        .asked_lately
                        .iter()
                        .map(|a| a[j])
                        .fold(0.0f32, f32::max);
                    (deg((read[j] - then_read[j]) / over).abs() - most).max(0.0)
                })
                .fold(0.0f32, f32::max);
            let kind = kind.min(1);
            self.rough[kind].0 += worst as f64;
            self.rough[kind].1 += 1;
        }
        self.sum[p] += (off_m * 1000.0) as f64;
        self.n[p] += 1;
        self.worst[p] = self.worst[p].max(off_m * 1000.0);
        if let Some((was_asked, was_read)) = self.prev {
            for j in 0..4 {
                let planned = asked[j] - was_asked[j];
                let moved = read[j] - was_read[j];
                if planned.abs() >= STUTTER_PLAN_COUNTS && moved * planned < 0.0 {
                    if moved.abs() >= STUTTER_BACK_COUNTS && !self.against[j] {
                        self.stutters[p] += 1;
                        self.against[j] = true;
                    }
                } else if moved * planned > 0.0 {
                    self.against[j] = false;
                }
            }
        }
        self.prev = Some((asked, read));
    }

    /// The roughness of this object so far, by kind of stroke (0 until there is enough of it).
    pub(crate) fn roughness(&self) -> [f32; 2] {
        self.rough.map(|(sum, n)| {
            if n >= 50 {
                (sum / n as f64) as f32
            } else {
                0.0
            }
        })
    }

    fn places(&self) -> [PlaceStats; PLACES] {
        std::array::from_fn(|p| PlaceStats {
            mean_mm: if self.n[p] > 0 {
                (self.sum[p] / self.n[p] as f64) as f32
            } else {
                0.0
            },
            worst_mm: self.worst[p],
            stutters: self.stutters[p],
            samples: self.n[p],
        })
    }

    /// The loop is over: keep what it came to, start afresh, and say it in a line.
    fn close(&mut self, loop_no: u32) -> String {
        let places = self.places();
        let rough = self.roughness();
        *self = Meter {
            last: Some((loop_no, places)),
            rough_last: Some(rough),
            ..Meter::default()
        };
        let parts: Vec<String> = places
            .iter()
            .zip(STATION_NAMES)
            .filter(|(s, _)| s.samples > 0)
            .map(|(s, name)| {
                format!(
                    "{name} {:.1} mm on the average, {:.1} at the most, {} stutter{}",
                    s.mean_mm,
                    s.worst_mm,
                    s.stutters,
                    if s.stutters == 1 { "" } else { "s" }
                )
            })
            .collect();
        let word = |r: f32| {
            if r < ROUGH_STEADY {
                "steady"
            } else if r < ROUGH_SHAKING {
                "rough"
            } else {
                "shaking"
            }
        };
        format!(
            "Spray, loop {loop_no}: how far the tool was from its mark: {}. Steadiness (how far the joints were thrown over the speed they were asked, on the average): {:.1}°/s on the strokes across ({}), {:.1}°/s up and down.",
            parts.join("; "),
            rough[0],
            word(rough[0]),
            rough[1],
        )
    }
}

// -- learning from the loop before -------------------------------------------------------------

/// What has been learnt of one road (the strokes across, or up and down, on one face): for
/// every few millimetres along it, how much more (or less) to ask of each of the four joints
/// than the plan says. Every loop runs the same road, so whatever puts a joint off its mark there
/// the same way every time (the weight of the arm out at that reach, the play in a gear taken up
/// at the turn, the servo's own lag) shows up in the same place every time, and can be asked
/// for beforehand. After each loop, so much of the error measured along the road is added to
/// what is asked there, smoothed along the road and held within bounds. (This is what is known as
/// iterative learning control.)
/// (A number made out of numbers, the same on every computer and in every version: FNV-1a.)
struct Print(u64);

impl Print {
    fn take(&mut self, v: i64) {
        for byte in v.to_le_bytes() {
            self.0 = (self.0 ^ byte as u64).wrapping_mul(0x0000_0100_0000_01b3);
        }
    }
}

/// What has been learnt of one road, kept: from one spray to the next, and (in `roads.json`,
/// beside the settings) from one day to the next. Without it every spray begins knowing
/// nothing of its roads, and the first object of every spray is the roughest one: the one
/// that is watched. It is only ever used on the road it was learnt on (`print`: the same
/// object in the same place, the same strokes, the same pace, the joints calibrated as they
/// were); and if the arm does worse with it than without, it is halved like anything else
/// that was learnt (see `Learnt::learn`).
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub(crate) struct KeptRoad {
    pub face: usize,
    pub upright: bool,
    pub print: u64,
    pub before: Option<(f32, f32)>,
    pub add: Vec<[f32; 4]>,
}

/// The most roads kept: a few objects' worth. The oldest go first.
const ROADS_KEPT: usize = 36;

#[derive(Clone, Debug)]
struct Learnt {
    /// What to add, by place along the road (counts), one entry every `LEARN_STEP_M`.
    add: Vec<[f32; 4]>,
    /// The error noted this time round, summed, and how many times, at each place.
    sum: Vec<[f32; 4]>,
    n: Vec<[u16; 4]>,
    /// Where along the road a joint was at the end of what it can do this time round.
    strain: Vec<bool>,
    /// How far off the joints were over the road the time before, on the average and at the
    /// worst (counts): learning that made it worse is backed off instead of carried on.
    before: Option<(f32, f32)>,
}

/// How far apart the places along a road are that it learns at (metres); how much of what it
/// measured it takes on each time; how far it may ever go; how much it smooths along the road.
const LEARN_STEP_M: f32 = 0.004;
const LEARN_GAIN: f32 = 0.5;
const LEARN_MOST_DEG: f32 = 5.0;
const LEARN_SMOOTH: usize = 3;

impl Learnt {
    fn new(length: f32) -> Learnt {
        let n = (length / LEARN_STEP_M).ceil() as usize + 2;
        Learnt {
            add: vec![[0.0; 4]; n],
            sum: vec![[0.0; 4]; n],
            n: vec![[0; 4]; n],
            strain: vec![false; n],
            before: None,
        }
    }

    /// What to add to joint `j` at `along` metres along the road.
    fn at(&self, along: f32, j: usize) -> f32 {
        let place = (along / LEARN_STEP_M).max(0.0);
        let k = (place.floor() as usize).min(self.add.len() - 1);
        let next = (k + 1).min(self.add.len() - 1);
        let t = (place - k as f32).clamp(0.0, 1.0);
        self.add[k][j] + (self.add[next][j] - self.add[k][j]) * t
    }

    fn note(&mut self, along: f32, j: usize, error: f32) {
        let k = ((along / LEARN_STEP_M).round().max(0.0) as usize).min(self.add.len() - 1);
        self.sum[k][j] += error;
        self.n[k][j] = self.n[k][j].saturating_add(1);
    }

    fn strained(&mut self, along: f32) {
        let k = ((along / LEARN_STEP_M).round().max(0.0) as usize).min(self.add.len() - 1);
        self.strain[k] = true;
    }

    /// What was kept of this road, if it is this road and is sound.
    fn kept(length: f32, road: &KeptRoad) -> Option<Learnt> {
        let mut learnt = Learnt::new(length);
        let most = counts(LEARN_MOST_DEG) * 1.01;
        let sound = road.add.len() == learnt.add.len()
            && road
                .add
                .iter()
                .flatten()
                .all(|v| v.is_finite() && v.abs() <= most);
        sound.then(|| {
            learnt.add.clone_from(&road.add);
            learnt.before = road.before.filter(|b| b.0.is_finite() && b.1.is_finite());
            learnt
        })
    }

    fn forget_notes(&mut self) {
        self.sum.iter_mut().for_each(|s| *s = [0.0; 4]);
        self.n.iter_mut().for_each(|n| *n = [0; 4]);
        self.strain.iter_mut().for_each(|s| *s = false);
    }

    /// The road has been run: take on so much of what was measured, smooth it, keep it bounded.
    /// If the road came out worse than the time before (what was learnt is pushing a joint past
    /// what it can do somewhere), what was learnt is halved instead.
    fn learn(&mut self) {
        let (mut total, mut count, mut worst) = (0.0f32, 0u32, 0.0f32);
        for (sum, n) in self.sum.iter().zip(&self.n) {
            for j in 0..4 {
                if n[j] > 0 {
                    let e = (sum[j] / n[j] as f32).abs();
                    total += e;
                    count += 1;
                    worst = worst.max(e);
                }
            }
        }
        let now = (total / count.max(1) as f32, worst);
        if let Some(before) = self.before {
            if now.0 > before.0 * 1.05 || now.1 > before.1 * 1.1 + 2.0 {
                for a in &mut self.add {
                    a.iter_mut().for_each(|v| *v *= 0.5);
                }
                self.before = Some(now);
                self.forget_notes();
                return;
            }
        }
        self.before = Some(now);
        // Where a joint was straining, and a little either side of it (what is asked there is
        // asked a moment early), what was learnt is halved.
        let reach = (0.02 / LEARN_STEP_M).ceil() as usize;
        let strained: Vec<bool> = (0..self.add.len())
            .map(|k| {
                let (a, b) = (k.saturating_sub(reach), (k + reach).min(self.add.len() - 1));
                self.strain[a..=b].iter().any(|s| *s)
            })
            .collect();
        for (a, strained) in self.add.iter_mut().zip(&strained) {
            if *strained {
                a.iter_mut().for_each(|v| *v *= 0.5);
            }
        }
        let most = counts(LEARN_MOST_DEG);
        for j in 0..4 {
            for k in 0..self.add.len() {
                if self.n[k][j] > 0 {
                    let error = self.sum[k][j] / self.n[k][j] as f32;
                    self.add[k][j] += LEARN_GAIN * error;
                }
            }
            // Smoothed along the road both ways, so that nothing is shifted and no single
            // reading (a servo that stuck for a tick) is taken on as it is.
            for _ in 0..LEARN_SMOOTH {
                let before: Vec<f32> = self.add.iter().map(|a| a[j]).collect();
                let last = before.len() - 1;
                for k in 0..=last {
                    let (a, b) = (before[k.saturating_sub(1)], before[(k + 1).min(last)]);
                    self.add[k][j] = (a + 2.0 * before[k] + b) / 4.0;
                }
            }
            for a in &mut self.add {
                a[j] = a[j].clamp(-most, most);
            }
        }
        self.forget_notes();
    }
}

/// Where the spray is on its loop.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SprayAt {
    /// Which loop this is, counting from one.
    pub coat: u32,
    /// The face it is at (0 the front, 1 the left side, 2 the back, 3 the right side), if it
    /// is at one.
    pub place: Option<usize>,
    /// While the tool is on a road over that place: which road (0 the strokes across, 1 the
    /// strokes up and down) and how far along it the tool is asked to be, in metres.
    pub along: Option<(usize, f32)>,
    /// It is waiting for a joint or for the board before it can go on.
    pub waiting: bool,
    /// Which face of the object is towards the arm, in quarter turns from the front: 1 the left
    /// side, 2 the back, 3 the right side, 4 the front again; between two while it turns.
    pub facing: f32,
    /// The arm stands clear and waits while the object is turned; and it is waiting to be told
    /// that the object has been turned by hand (or, with `moving`, that the next one has been
    /// brought).
    pub turning: bool,
    pub wants_turn: bool,
    /// The arm rests and waits while the conveyor carries the finished object out and the next
    /// one in.
    pub moving: bool,
    /// How many objects the conveyor has carried through since the spray was switched on;
    /// between two whole numbers while it moves.
    pub moved: f32,
    /// While the tool is on a road: how far its tip really is from the point it is asked to
    /// be at, by what the servos read (metres); none if they could not be read.
    pub off: Option<f32>,
    /// A person has the tool (see `touch.rs`); the paint is on; and where on the face that is
    /// towards the arm the tool is asked to be (metres across from its left edge, metres up).
    pub by_hand: bool,
    pub paint: bool,
    pub hand: Option<(f32, f32)>,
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

/// One face of the picture: its sheet and the two roads over it.
#[derive(Clone, Debug)]
pub struct PlacePicture {
    pub sheet: Sheet,
    pub roads: [Road; 2],
}

/// All that the picture of the spray is drawn from.
#[derive(Clone, Debug)]
pub struct Picture {
    pub geometry: Geometry,
    /// The object, where it hangs, and the heights it is painted between.
    pub board: Board,
    /// Its four faces, in the order they come round to the arm.
    pub places: Vec<PlacePicture>,
    /// How far apart the strokes across are (metres).
    #[allow(dead_code)]
    pub gap: f32,
}

/// The picture for an arm with these settings; or why there is none.
pub fn picture(config: &ArmConfig) -> Result<Picture> {
    let (geometry, _) = geometry_of(config)?;
    let Layout { board, places, .. } = layout(&geometry, &config.spray)?;
    let strokes = config.spray.strokes.clamp(1, MOST_STROKES);
    let between = (strokes.max(2) - 1) as f32;
    let road = |parts: &[(Piece, String, usize)]| -> Road {
        let mut road = Road::default();
        for (piece, _, _) in parts {
            let length = piece.length();
            let (stroke, steps) = match piece {
                // (A stroke is straight: the face is flat.)
                Piece::Line { .. } => (true, 1),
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
        board,
        gap: (board.high - board.low) / between,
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
        // The roll: as it rests at the front and at the back, and at the angles chosen for the
        // two sides.
        match part(4) {
            Some((cal, rests, room)) => {
                hand.roll = Some((
                    cal.id,
                    [
                        rests.round() as i32,
                        place(&cal, chosen.roll_left, room),
                        rests.round() as i32,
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

    /// The arm is shown where the object hangs: the tip of the tool is touching the middle of
    /// its front. From where the servos read, by the arm's own model (the model it then paints
    /// by, so whatever that model has a little wrong is wrong the same way both times): the
    /// base faces the object the way it is turned now; the object's front is as far out as the
    /// tip, and its middle as high.
    pub(crate) fn teach_object(&mut self) -> Result<()> {
        if matches!(self.program, Program::Spray(_))
            || self.spray_when_back.is_some()
            || self.spray_stopped.is_some()
        {
            bail!("The arm is spraying. Switch Spray off to show it where the object hangs.");
        }
        let before = self.config.spray.clone();
        let (geometry, _) = self.spray_geometry()?;
        let ids = geometry.ids();
        let mut read = [0.0f32; 4];
        for (k, id) in ids.iter().enumerate() {
            read[k] = self.measured(*id).ok_or_else(|| {
                anyhow!("The arm is not answering, so it cannot be seen where its tool is. Connect it, and hold it (H) so it stays where you put it.")
            })?;
        }
        // The base faces the object the way it is turned now, as its card shows it.
        let base = self
            .config
            .find(ids[0])
            .cloned()
            .ok_or_else(|| anyhow!("This arm has no base joint."))?;
        let faces = base.degrees_of(read[0].round() as i32);
        let tip = skeleton(geometry.angles(read))[4];
        let (_, tall, thick) = object_of(&before);
        let out = tip[0].hypot(tip[1]) + thick / 2.0;
        let foot = tip[2] - tall / 2.0;
        if !(OUT_M.0..=OUT_M.1).contains(&out) || !(FOOT_M.0 - 0.02..=FOOT_M.1).contains(&foot) {
            bail!("The tool is {:.1} cm out and {:.1} cm up: an object {:.0} cm tall with its middle there is not where this arm can paint. Hang the object 30 to 40 cm in front of the base with its middle 15 to 20 cm above the foot of the arm, touch the tip of the tool to the middle of its front, and try again.", tip[0].hypot(tip[1]) * 100.0, tip[2] * 100.0, tall * 100.0);
        }
        let area = &mut self.config.spray;
        (area.pan_from, area.pan_to) = (faces, faces);
        area.placed = true;
        area.out_cm = (out * 1000.0).round() / 10.0;
        area.foot_cm = (foot.max(FOOT_M.0) * 1000.0).round() / 10.0;
        // It has to be somewhere the arm can paint: if not, nothing is changed.
        let laid = self
            .spray_geometry()
            .and_then(|(geometry, _)| layout(&geometry, &self.config.spray));
        let laid = match laid {
            Ok(laid) => laid,
            Err(e) => {
                self.config.spray = before;
                return Err(e);
            }
        };
        self.config.save()?;
        self.log(
            &format!(
                "Spray: the object is taken to hang where the tool is: its front {:.1} cm out from the base, its middle {:.1} cm above the foot of the arm, the base facing it at {faces:.1}°. The arm paints it from {:.1} to {:.1} cm up.",
                (out - thick / 2.0) * 100.0,
                tip[2] * 100.0,
                laid.board.bottom() * 100.0,
                laid.board.top() * 100.0,
            ),
            false,
        );
        for note in laid.notes {
            self.log(&format!("Spray: {note}"), true);
        }
        Ok(())
    }

    /// Begin spraying: to rest first; then the front of the object, and a quarter turn of it;
    /// its left side, and a turn; its back, and a turn; its right side, and the turn that brings
    /// its front round again; then to rest.
    pub(crate) fn start_spray(&mut self) -> Result<()> {
        self.require_free_arm("spray with")?;
        let area = self.config.spray.clone();
        let rest = self.rest_targets();
        if rest.is_empty() {
            bail!("Spraying starts and ends at rest, and the arm has no rest pose yet: calibrate it first (Calibrate tab).");
        }
        let (geometry, mut notes) = self.spray_geometry()?;
        // What the arm learnt of itself the last time it sprayed this object at this pace is
        // where it starts from, if nothing has been learnt since the program was started.
        if self.spray_bias.is_none() {
            if let Some(l) = self.config.spray.learnt.filter(|l| {
                l.speed == self.config.spray.speed
                    && (l.wide_cm - self.config.spray.wide_cm).abs() < 0.05
                    && (l.tall_cm - self.config.spray.tall_cm).abs() < 0.05
            }) {
                self.spray_bias = Some((l.bias, l.broke, l.lead));
            }
        }
        let (hand, hand_notes) = self.spray_hand();
        notes.extend(hand_notes);
        let strokes = area.strokes.clamp(1, MOST_STROKES);
        let pace = PACES[area.speed.min(2)];
        let laid = layout(&geometry, &area)?;
        let cover = Coverage::of(&laid);
        let sheets: [Sheet; PLACES] =
            std::array::from_fn(|k| laid.places[k.min(laid.places.len() - 1)].sheet);
        let Layout {
            board,
            places,
            notes: layout_notes,
            one_coat: _,
        } = laid;
        notes.extend(layout_notes);
        let ids = [
            geometry.base.id,
            geometry.shoulder.id,
            geometry.elbow.id,
            geometry.wrist.id,
        ];
        let turn_s = if area.turn_s.is_finite() {
            area.turn_s.clamp(TURN_S.0, TURN_S.1)
        } else {
            TURN_S.0
        };
        let line_s = if area.line_s.is_finite() {
            area.line_s.clamp(LINE_S.0, LINE_S.1)
        } else {
            LINE_S.0
        };
        // Where the tool waits while the object turns, clear of its corners.
        let clear = geometry.pose(board.clear()).ok_or_else(|| {
            anyhow!("This arm cannot draw back far enough to let the object turn: set a smaller one on the Spray tab.")
        })?;
        let mut legs = vec![Leg {
            motion: Motion::Move {
                targets: rest.clone(),
                speed: pace.travel,
            },
            name: "to rest".into(),
            place: None,
            face: 0,
        }];
        let mut counts_at: Vec<String> = Vec::new();
        for (index, place) in places.into_iter().enumerate() {
            let name = STATION_NAMES[index];
            let sheet = place.sheet;
            let at = |motion: Motion, name: String| Leg {
                motion,
                name,
                place: Some(index),
                face: index,
            };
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
                    extra: false,
                };
                trail.plan = plan(&geometry, &trail, 0.0, &pace);
                trail
            };
            let across = place
                .rows
                .iter()
                .filter(|p| p.1.starts_with("across"))
                .count();
            let upright = place
                .columns
                .iter()
                .filter(|p| p.1.starts_with("up"))
                .count();
            counts_at.push(match (across, upright) {
                (0, n) => format!("the {name} {n} up and down"),
                (a, 0) => format!("the {name} {a} across"),
                (a, n) => format!("the {name} {a} across and {n} up and down"),
            });
            // The roads over this face: the strokes across (a narrow face has none), then the
            // strokes up and down.
            let mut trails: Vec<Trail> = Vec::new();
            if !place.rows.is_empty() {
                trails.push(trail(place.rows, false));
            }
            if !place.columns.is_empty() {
                trails.push(trail(place.columns, true));
            }
            let Some(first_trail) = trails.first() else {
                continue;
            };
            // To the face: the four joints to where its first stroke begins, the gripper shut,
            // and the hand turned for the side it is.
            let first = geometry.pose(first_trail.point(0.0)).ok_or_else(|| {
                anyhow!("The {name} of the object is out of this arm's reach: set a smaller object on the Spray tab.")
            })?;
            let mut targets: Vec<(u8, i32)> = ids
                .iter()
                .zip(first.iter())
                .map(|(id, at)| (*id, at.round() as i32))
                .collect();
            if let Some((id, turned)) = hand.roll {
                targets.push((id, turned[index]));
            }
            // (One coat: the gripper opens on the way, with the arm, and is open as the tool
            // gets to where the first stroke begins. Nothing is painted before that: paint
            // lands on a stroke, where the tool is. Two coats: it is shut on the way, and
            // opens with the arm standing there.)
            let flying = !area.cross;
            if let Some((id, shut, open)) = hand.grip {
                targets.push((id, if flying { open } else { shut }));
            }
            legs.push(at(
                Motion::Move {
                    targets,
                    speed: pace.travel,
                },
                format!("{name}  ·  getting there"),
            ));
            // The gripper opens: it is spraying.
            if let Some((id, _, open)) = hand.grip.filter(|_| !flying) {
                legs.push(at(
                    Motion::Move {
                        targets: vec![(id, open)],
                        speed: pace.grip,
                    },
                    format!("{name}  ·  opening the gripper"),
                ));
            }
            for trail in trails {
                legs.push(at(Motion::Trail(Box::new(trail)), name.into()));
            }
            // The gripper shuts: this face is done. (One coat: it shuts as the arm draws back.)
            if let Some((id, shut, _)) = hand.grip.filter(|_| !flying) {
                legs.push(at(
                    Motion::Move {
                        targets: vec![(id, shut)],
                        speed: pace.grip,
                    },
                    format!("{name}  ·  closing the gripper"),
                ));
            }
            // The arm draws back to where the object's corners cannot reach it, the hand as it
            // rests; and there it waits while the object is turned a quarter of the way round,
            // which brings the next face to the front (after the right side, the front again).
            // (One coat: the tool is carried so far off the face that where its last stroke
            // ends it is already clear of the corners as the object turns. It waits there, and
            // only the gripper shuts: no going back and forth, a second or two a face.)
            let stays = flying && clear_where_it_is(&board, index);
            let mut targets: Vec<(u8, i32)> = if stays {
                Vec::new()
            } else {
                ids.iter()
                    .zip(clear.iter())
                    .map(|(id, at)| (*id, at.round() as i32))
                    .collect()
            };
            if let Some((id, turned)) = hand.roll.filter(|_| !stays) {
                targets.push((id, turned[0]));
            }
            if let Some((id, shut, _)) = hand.grip.filter(|_| flying) {
                targets.push((id, shut));
            }
            let next = STATION_NAMES[(index + 1) % PLACES];
            if !targets.is_empty() {
                legs.push(Leg {
                    motion: Motion::Move {
                        targets,
                        speed: if stays { pace.grip } else { pace.travel },
                    },
                    name: "standing clear of the object".into(),
                    place: None,
                    face: index,
                });
            }
            legs.push(Leg {
                motion: Motion::Wait {
                    seconds: if area.turn_by_hand {
                        HAND_TURN_S
                    } else {
                        turn_s
                    },
                    from: 0.0,
                    by_hand: area.turn_by_hand,
                    line: false,
                },
                name: if area.turn_by_hand {
                    format!("turn the object so its {next} faces the arm, then press Turn object")
                } else {
                    format!("the object is turning  ·  its {next} comes round")
                },
                place: None,
                face: index,
            });
        }
        legs.push(Leg {
            motion: Motion::Move {
                targets: rest,
                speed: pace.travel,
            },
            name: "back to rest".into(),
            place: None,
            face: 0,
        });
        // The object is done. The arm waits at rest while the conveyor carries it out and the
        // next one in: there is always an object in front of it before it sprays again.
        legs.push(Leg {
            motion: Motion::Wait {
                seconds: if area.turn_by_hand {
                    HAND_LINE_S
                } else {
                    line_s
                },
                from: 0.0,
                by_hand: area.turn_by_hand,
                line: true,
            },
            name: if area.turn_by_hand {
                "bring the next object in front of the arm, then press Next object".into()
            } else {
                "the conveyor is moving  ·  the next object comes in".into()
            },
            place: None,
            face: 0,
        });
        // The share of this pace the arm starts at: what it kept up with the last time, if
        // nothing has changed since; else a first guess from the supply its servos read.
        let volts = geometry
            .ids()
            .iter()
            .filter_map(|id| self.view(*id).map(|v| v.voltage))
            .filter(|v| *v > 0.5)
            .fold(f32::MAX, f32::min);
        let volts = if volts == f32::MAX { 0.0 } else { volts };
        // (Read while the arm is still on its way to rest from the spray before, the supply
        // is lower than it is at rest: the real arm read 4.6 V so, on a 5.1 V supply, and
        // took that for a supply that had changed. What it has read at the most stands.)
        let volts = volts.max(self.supply_rest);
        let keeps = match self.spray_keeps.or(self.config.spray.kept) {
            Some((speed, then, keeps))
                if speed == self.config.spray.speed && (then - volts).abs() < 0.35 =>
            {
                keeps
            }
            _ => [first_share(volts); 3],
        }
        .map(|share| share.clamp(KEEPS_LEAST, 1.0));
        self.spray_keeps = Some((self.config.spray.speed, volts, keeps));
        if keeps[1] < 0.97 {
            self.log(
                &format!(
                    "Spray: the servos read {volts:.1} V, which leaves them less speed and much less strength than this pace asks, so the arm starts at {:.0}% of it and finds from there what it keeps up with: the same strokes, more slowly, so that no joint falls behind and jolts to catch up.",
                    keeps[1] * 100.0
                ),
                false,
            );
        }
        // Whatever else had the arm gives it up.
        self.end_program("stopped");
        self.stop_all();
        self.keys_alive = self.t;
        self.spray_when_back = None;
        self.spray_stopped = None;
        self.twin_said = false;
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
            lead: self.spray_bias.map(|b| b.2).unwrap_or([LEAD_FIRST_S; 4]),
            rate: 1.0,
            keeps,
            fell_at: self.spray_fell_at,
            began_at: 1.0,
            lagged: 0.0,
            worst: 0.0,
            #[cfg(test)]
            behind_now: [0.0; 4],
            effort: 0.0,
            pushed: 0.0,
            sank: f32::MAX,
            strain: 0.0,
            strained: 0.0,
            supply: 0.0,
            bias: self.spray_bias.map(|b| b.0).unwrap_or_default(),
            unstick: Default::default(),
            broke: self.spray_bias.map(|b| b.1).unwrap_or_default(),
            bias_begun: [[self.spray_bias.is_some(); 4]; 2],
            off: None,
            stuck_for: 0.0,
            stuck_nearest: f32::MAX,
            retaken: None,
            eased: 1.0,
            short: HashMap::new(),
            told_short: HashSet::new(),
            held: false,
            meter: Meter::default(),
            learnt: HashMap::new(),
            prints: HashMap::new(),
            clean: false,
            dragging: [0.0; 4],
            forgiven_until: 0.0,
            share: 0.0,
            sweep: None,
            hand_turned: false,
            board,
            sheets,
            turn_s,
            cover,
            touch: None,
            steadied: self.spray_steadied,
            touched: [false; PLACES],
            object_began: self.t,
        });
        self.take_up_the_roads();
        self.turn_table(0, 2.0);
        self.record_the_spray();
        for note in notes {
            self.log(&format!("Spray: {note}"), true);
        }
        self.log(
            &format!(
                "Spray: the object is {:.1} cm wide, {:.1} cm tall and {:.1} cm thick, hung with its middle {:.0} cm out from the base and its foot {:.0} cm above the foot of the arm; the tool is carried {:.0} cm off the face it paints.",
                board.wide * 100.0,
                (board.top() - board.bottom()) * 100.0,
                board.thick * 100.0,
                board.centre * 100.0,
                board.bottom() * 100.0,
                board.standoff * 100.0,
            ),
            false,
        );
        self.log(
            &format!(
                "Spraying, {strokes} stroke{} across the front: {}. The object is turned a quarter of the way round between faces, and the arm stands clear and waits while it turns; when the object is done the arm rests while the conveyor brings the next. {}, {}. Space stops it dead.",
                if strokes == 1 { "" } else { "s" },
                counts_at.join(", "),
                if area.turn_by_hand {
                    "It is turned and brought by hand: press the button when it has been".to_string()
                } else {
                    format!("A quarter turn is given {turn_s:.0} s and the conveyor {line_s:.0} s")
                },
                match area.coats {
                    0 => "until it is switched off".to_string(),
                    1 => "one object".to_string(),
                    n => format!("{n} objects"),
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

    /// The servos' supply sinking towards where they cut out: the plan's clock is slowed at
    /// once, in step with how far it has sunk, so that less is asked of them before they give
    /// up rather than after. On the arm this was written for every motor went silent together
    /// with the supply reading 4.0 V of its 5.1 (78%): the clock runs as it is down to 81% of
    /// what the supply reads with nothing asked, and at six tenths by 77%.
    fn supply_ease(&self, spray: &Spray) -> f32 {
        let rest = self.supply_rest;
        if rest < 0.5 || spray.supply < 0.5 {
            return 1.0;
        }
        (0.6 + 0.4 * (spray.supply / rest - SUPPLY_GIVES) / (SUPPLY_EASES - SUPPLY_GIVES))
            .clamp(0.6, 1.0)
    }

    /// The spraying is over, however it ended: nothing is left following a trail, and the joints
    /// have their usual ramp again.
    /// The first minutes of every spray are written to a file of their own in the sessions
    /// folder beside the settings, tick by tick: what each joint was told, where it read, how
    /// hard it pushed and on what voltage, where the tool was and where its mark. So that when
    /// the arm has not done what the picture showed, what it did do is on file. The newest
    /// few are kept. (Not if a recording is on already: that one has it all.)
    fn record_the_spray(&mut self) {
        if crate::arm::quiet() || self.recorder.is_some() {
            return;
        }
        let simulated = self.bus.as_mut().is_some_and(|bus| bus.sim().is_some());
        let prefix = if simulated { "sim-spray" } else { "spray" };
        let dir = ArmConfig::path()
            .parent()
            .map(|p| p.join("sessions"))
            .unwrap_or_else(|| std::path::PathBuf::from("sessions"));
        for old in
            crate::record::older_than_the_newest(&dir, prefix, SPRAY_RECORDS_KEPT.saturating_sub(1))
        {
            let _ = std::fs::remove_file(old);
        }
        let names: Vec<String> = self.config.servos.iter().map(|c| c.name.clone()).collect();
        let geometry = geometry_of(&self.config).ok().map(|g| g.0);
        if let Ok(recorder) = crate::record::Recorder::start_named(&dir, prefix, &names, geometry) {
            self.log(
                &format!(
                    "Spray: what the arm really does is being written down for its first {} minutes, in {} (the last {SPRAY_RECORDS_KEPT} sprays are kept).",
                    (SPRAY_RECORD_S / 60.0).round(),
                    recorder.path.display()
                ),
                false,
            );
            self.recorder = Some(recorder);
            self.spray_recording = Some(self.t);
        }
    }

    /// That file is closed: the spray is over, or it has run as long as is written down.
    pub(crate) fn end_the_sprays_record(&mut self, only_if_long: bool) {
        match self.spray_recording {
            Some(since) if !only_if_long || self.t - since >= SPRAY_RECORD_S => {
                self.spray_recording = None;
                self.recorder = None;
            }
            _ => {}
        }
    }

    /// Where what was learnt of the roads is kept (see `KeptRoad`).
    fn roads_file() -> std::path::PathBuf {
        ArmConfig::folder().join("roads.json")
    }

    /// At the start of a spray: each of its roads is given what was learnt of it before, if it
    /// is the road it was learnt on.
    fn take_up_the_roads(&mut self) {
        if !self.roads_read {
            self.roads_read = true;
            if !crate::arm::quiet() {
                if let Ok(text) = std::fs::read_to_string(Self::roads_file()) {
                    // (A file that cannot be read is no loss: the roads are learnt again.)
                    self.roads = serde_json::from_str(&text).unwrap_or_default();
                }
            }
        }
        // What the learning hangs on besides the road: the pace, and the scale of each of the
        // four joints (what is learnt is so many counts more, of that scale).
        let mut with = Print(self.config.spray.speed as u64);
        for id in self.config.ids().into_iter().take(4) {
            if let Some(cal) = self.config.find(id) {
                with.take(cal.zero_counts as i64);
                with.take(cal.inverted as i64);
            }
        }
        let learn = self.config.spray.learn;
        let Program::Spray(spray) = &mut self.program else {
            return;
        };
        let mut taken = 0;
        for leg in &spray.legs {
            let (Motion::Trail(trail), Some(face)) = (&leg.motion, leg.place) else {
                continue;
            };
            if trail.extra {
                continue;
            }
            let key = (face, trail.upright as usize);
            let print = trail.print(with.0);
            spray.prints.insert(key, print);
            if !learn || spray.learnt.contains_key(&key) {
                continue;
            }
            let kept = self
                .roads
                .iter()
                .rev()
                .find(|r| r.face == face && r.upright == trail.upright && r.print == print)
                .and_then(|road| Learnt::kept(trail.length(), road));
            if let Some(kept) = kept {
                spray.learnt.insert(key, kept);
                taken += 1;
            }
        }
        if taken > 0 {
            self.log(
                &format!(
                    "Spray: the arm knows {} from before (the same object in the same place at the same speed), and begins as it left off.",
                    if taken == 1 { "one of these strokes' roads".to_string() } else { format!("{taken} of these roads") }
                ),
                false,
            );
        }
    }

    /// Everything the arm has learnt of its roads and of its joints is forgotten: the next
    /// spray begins as the first one did. (For after the arm has been worked on: a servo
    /// changed, a screw tightened, another gripper. What it keeps up with is kept: that is
    /// found again at once in any case.)
    pub(crate) fn forget_the_roads(&mut self) {
        let had = self.roads.len();
        self.roads.clear();
        self.roads_read = true;
        self.spray_bias = None;
        if let Program::Spray(spray) = &mut self.program {
            spray.learnt.clear();
        }
        if self.config.spray.learnt.take().is_some() {
            if let Err(e) = self.config.save() {
                self.log(&format!("Could not save the settings: {e}"), true);
            }
        }
        if !crate::arm::quiet() {
            let _ = std::fs::remove_file(Self::roads_file());
        }
        self.log(
            &format!(
                "Spray: what the arm had learnt is forgotten ({had} roads). The next objects are painted as the first ones were, and it learns again from each."
            ),
            false,
        );
    }

    /// What has just been learnt of a road is kept: here, for the next spray, and in
    /// `roads.json` for the next day. (Written by a thread of its own, so that a slow disk
    /// never holds the arm up; to a file of its own and renamed into place, so that a power
    /// cut leaves the one before.)
    fn keep_road(&mut self, road: KeptRoad) {
        self.roads.retain(|r| {
            !(r.face == road.face && r.upright == road.upright && r.print == road.print)
        });
        self.roads.push(road);
        if self.roads.len() > ROADS_KEPT {
            let over = self.roads.len() - ROADS_KEPT;
            self.roads.drain(..over);
        }
        if crate::arm::quiet() {
            return;
        }
        let Ok(text) = serde_json::to_string(&self.roads) else {
            return;
        };
        self.roads_written += 1;
        let n = self.roads_written;
        std::thread::spawn(move || {
            let path = Self::roads_file();
            let tmp = path.with_extension(format!("json.{n}.tmp"));
            if std::fs::write(&tmp, text).is_ok() && std::fs::rename(&tmp, &path).is_err() {
                let _ = std::fs::remove_file(&tmp);
            }
        });
    }

    pub(crate) fn after_spray(&mut self) {
        self.gliding.clear();
        self.end_the_sprays_record(false);
        // What the arm was found to keep up with is where it starts the next time.
        // And what it learnt of its joints goes with it (see `SprayConfig::learnt`).
        let learnt = self
            .spray_bias
            .map(|(bias, broke, lead)| crate::arm::Learnt {
                speed: self.config.spray.speed,
                wide_cm: self.config.spray.wide_cm,
                tall_cm: self.config.spray.tall_cm,
                bias,
                broke,
                lead,
            });
        let sound = learnt.is_none_or(|l| {
            l.bias.iter().flatten().flatten().all(|x| x.is_finite())
                && l.broke.iter().flatten().all(|x| x.is_finite())
                && l.lead.iter().all(|x| x.is_finite())
        });
        if (self.spray_keeps.is_some() && self.config.spray.kept != self.spray_keeps)
            || (sound && learnt.is_some() && self.config.spray.learnt != learnt)
        {
            if self.spray_keeps.is_some() {
                self.config.spray.kept = self.spray_keeps;
            }
            if sound && learnt.is_some() {
                self.config.spray.learnt = learnt;
            }
            if let Err(e) = self.config.save() {
                self.log(&format!("Could not save the settings: {e}"), true);
            }
        }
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
        // In a person's hands: the program waits.
        if spray.touch.is_some() {
            return self.drive_touch(spray);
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
                    // (On a stroke: which pass, and how many times it has been taken up
                    // again already.)
                    let pass = match &spray.leg().motion {
                        Motion::Trail(trail) => {
                            Some((spray.at, trail.pass[spray.piece.min(trail.pass.len() - 1)]))
                        }
                        Motion::Move { .. } | Motion::Wait { .. } => None,
                    };
                    let again = match (pass, spray.retaken) {
                        (Some(pass), Some((last, times))) if pass == last => times + 1,
                        _ => 1,
                    };
                    if let Some(pass) = pass {
                        spray.retaken = Some((pass, again));
                    }
                    let given_up = pass.is_some() && again > RETAKES;
                    spray.take_up_again(given_up);
                    spray.waiting = Some(name.clone());
                    self.off_the_trail();
                    self.log(
                        &if given_up {
                            format!("{name} {why} while spraying ({doing}), for the {} time on this pass: the arm cannot do it as it is. That pass is left unpainted; the spray waits for the joint, then goes on from the next.", match again { 3 => "third".to_string(), n => format!("{n}th") })
                        } else {
                            format!("{name} {why} while spraying ({doing}). The spray stays on: it waits for it, then takes up again where that pass began.")
                        },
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
                        .map(|(id, to)| (*id, spray.short.get(&(*id, *to)).copied().unwrap_or(*to)))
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
                    // The joints go together, each the same share of its way at every moment,
                    // the one with furthest to go no faster than the leg's speed (nor so fast
                    // that the tool's tip goes faster than a move by itself may take it).
                    let plan: Vec<(u8, f32, f32)> = able
                        .iter()
                        .filter_map(|(id, target)| {
                            let from = self.joints.get(id)?.axis.pos;
                            Some((*id, *target as f32, *target as f32 - from))
                        })
                        .collect();
                    // (At the share of that the arm keeps up with: the same move, more slowly.
                    // A move of the hand alone, which carries nothing, goes as it is set.)
                    let carries = plan.iter().any(|(id, _, _)| ids.contains(id));
                    let share = if carries { spray.keeps[2] } else { 1.0 };
                    // (What comes next is the object turning, or the conveyor: the arm is out
                    // of the way as soon as it is there, and need not have come to rest.)
                    let then_waits = spray.detour.is_empty()
                        && matches!(
                            spray.legs.get(spray.at + 1).map(|l| &l.motion),
                            Some(Motion::Wait { .. })
                        );
                    let top = self.tool_speed_ceiling(&plan, counts(*speed)) * share;
                    spray.sweep = (furthest >= 1.0).then(|| Sweep {
                        joints: plan
                            .iter()
                            .map(|(id, to, gone)| (*id, to - gone, *to))
                            .collect(),
                        top: top / furthest,
                        push: counts(spray.pace.ramp) * share * share / furthest,
                        limit: top * 1.2,
                        ease: MOVE_EASE_S,
                    });
                    spray.sweep.as_ref().map_or(0.0, Sweep::seconds)
                        + if !carries {
                            HAND_SETTLE_S
                        } else if then_waits {
                            SETTLE_S
                        } else {
                            MOVE_SETTLE_S
                        }
                }
                Motion::Trail(trail) => {
                    for id in ids {
                        if self.view(id).is_some() {
                            let _ = self.ensure_held(id);
                        }
                    }
                    trail.plan.seconds() + SETTLE_S
                }
                // The object is turned: nothing is sent, and nothing moves.
                Motion::Wait {
                    seconds,
                    from,
                    by_hand,
                    line,
                } => {
                    spray.share = *from;
                    // (A cell with a motor for it: the object is turned as the picture is.)
                    if !*by_hand && !*line && *from <= 0.0 {
                        self.turn_table(leg.face + 1, *seconds);
                    }
                    if *by_hand {
                        spray.hand_turned = false;
                        self.log(if *line {
                            "Spray: this object is done and the arm is at rest. Bring the next object in front of the arm, then press Next object (Spray tab)."
                        } else {
                            "Spray: the arm is standing clear. Turn the object a quarter of the way round, then press Turn object (Spray tab)."
                        }, false);
                    }
                    *seconds
                }
            };
            spray.asked = true;
            spray.since = self.t;
            // (A stroke sets out at the share of its pace the arm keeps; a move has that in
            // how it was timed, and its clock runs as it is unless a joint falls behind.)
            spray.eased = match &leg.motion {
                Motion::Trail(trail) => {
                    // (What is left of it, when it is taken up again part of the way along.)
                    let first = trail.piece_at(trail.plan.from);
                    let mut passes: Vec<usize> = trail.pass[first..].to_vec();
                    passes.dedup();
                    let each = trail.plan.seconds() / passes.len().max(1) as f32;
                    (each / spray.pace.stroke_s).clamp(KEEPS_LEAST, 1.0)
                        * if trail.upright { 1.0 } else { spray.steadied }
                }
                Motion::Move { .. } | Motion::Wait { .. } => 1.0,
            };
            spray.rate = match &leg.motion {
                Motion::Trail(trail) => spray.keeps[trail.upright as usize].min(spray.eased),
                Motion::Move { .. } | Motion::Wait { .. } => 1.0,
            };
            spray.lagged = 0.0;
            spray.worst = 0.0;
            spray.began_at = match &leg.motion {
                Motion::Trail(trail) => spray.keeps[trail.upright as usize],
                Motion::Move { .. } | Motion::Wait { .. } => spray.keeps[2],
            };
            spray.pushed = 0.0;
            spray.strained = 0.0;
            spray.sank = f32::MAX;
            spray.off = None;
            spray.stuck_for = 0.0;
            spray.stuck_nearest = f32::MAX;
            spray.meter.prev = None;
            // A road taken from its beginning, with nothing in the way, is one to learn from.
            spray.clean = match &leg.motion {
                Motion::Trail(trail) => trail.plan.from <= 1e-6,
                Motion::Move { .. } | Motion::Wait { .. } => false,
            };
            spray.until = self.t + takes as f64;
            spray.nagged.clear();
            spray.born = spray
                .joints()
                .into_iter()
                .filter_map(|id| self.joints.get(&id).map(|joint| (id, joint.born)))
                .collect();
        }
        let leg = match spray.detour.front() {
            Some(leg) => leg,
            None => &spray.legs[spray.at],
        };
        // The object turning: the arm waits. Turned by hand, the wait does not begin to run
        // out until the arm is told it has been turned; then (and when the turn is given a
        // time) the picture of the object goes round with the time the turn takes.
        if let Motion::Wait {
            seconds,
            from,
            by_hand,
            ..
        } = &leg.motion
        {
            if *by_hand && !spray.hand_turned {
                spray.since = self.t;
                spray.until = self.t + *seconds as f64;
                return true;
            }
            let gone = ((self.t - spray.since) as f32 / seconds.max(1e-3)).clamp(0.0, 1.0);
            spray.share = from + (1.0 - from) * gone;
        }
        // How hard the joints that carry the tool are pushing, and what the supply reads (the
        // middle one of their readings: one servo's alone can be out).
        {
            let now = ids
                .iter()
                .filter_map(|id| self.view(*id).map(|v| load_percent(v.load) as f32))
                .fold(0.0f32, f32::max);
            spray.effort += (now - spray.effort) * (TICK_S / PUSH_OVER_S).min(1.0);
            spray.pushed = spray.pushed.max(spray.effort);
            spray.strain += (now - spray.strain) * (TICK_S / PUSH_LONG_S).min(1.0);
            spray.strained = spray.strained.max(spray.strain);
            let mut volts: Vec<f32> = ids
                .iter()
                .filter_map(|id| self.view(*id).map(|v| v.voltage))
                .filter(|v| *v > 0.5)
                .collect();
            volts.sort_by(f32::total_cmp);
            if let Some(middle) = volts.get(volts.len() / 2) {
                if spray.supply < 0.5 {
                    spray.supply = *middle;
                }
                spray.supply += (*middle - spray.supply) * (TICK_S / SUPPLY_OVER_S).min(1.0);
                spray.sank = spray.sank.min(spray.supply);
                spray.meter.supply_low = if spray.meter.supply_low < 0.5 {
                    spray.supply
                } else {
                    spray.meter.supply_low.min(spray.supply)
                };
                // (The most the supply has read: what it gives with little asked of it. It is
                // let down slowly, so that a supply that has been changed is found out.)
                self.supply_rest = (self.supply_rest - 3.0e-6).max(*middle);
            }
        }
        // A move from one place to another: every tick, how much of the way each joint has
        // gone and how fast it is going; and when the time is up, the place it was going to.
        if let (Motion::Move { .. }, Some(sweep)) = (&leg.motion, &spray.sweep) {
            let t = (self.t - spray.since) as f32;
            let h = 0.005;
            let over = t >= sweep.seconds();
            let (share, rate) = (
                sweep.share(t),
                (sweep.share(t + h) - sweep.share(t - h)) / (2.0 * h),
            );
            // How far the joints that carry the arm are behind where the move has them now,
            // the way they are going.
            let behind = sweep
                .joints
                .iter()
                .filter(|(id, _, _)| ids.contains(id))
                .filter_map(|(id, from, to)| {
                    self.measured(*id)
                        .map(|here| deg((from + (to - from) * share - here) * (to - from).signum()))
                })
                .fold(0.0f32, f32::max);
            for (id, from, to) in &sweep.joints {
                let here = self.measured(*id);
                let Some(joint) = self.joints.get_mut(id) else {
                    continue;
                };
                joint.posing = false;
                if !over {
                    joint.axis.drive = Drive::Follow {
                        target: from + (to - from) * share,
                        vel: (to - from) * rate * spray.rate,
                        limit: sweep.limit,
                    };
                    // (A joint that carries the arm and does not set off: see `UNSTICK_`.)
                    if let (Some(j), Some(here)) = (ids.iter().position(|k| k == id), here) {
                        let told_now = joint.axis.pos + joint.trim - here;
                        joint.boost = spray.unstick[j].given(
                            (to - from) * rate * spray.rate.max(0.3),
                            from + (to - from) * share - here,
                            here,
                            told_now,
                            &mut spray.broke[j],
                        );
                    }
                } else if matches!(joint.axis.drive, Drive::Follow { .. }) {
                    joint.axis.drive = Drive::Goto {
                        target: *to,
                        speed: counts(20.0),
                    };
                }
            }
            // The move waits for a joint that falls behind, as a stroke does; and the share
            // of their pace the moves are given is taken down for it, or put back when none is.
            if !over {
                // (How hard they are pushing says whether they keep up: see `PUSH_`. How far
                // behind counts only past what a push would leave them.)
                let behind = ((spray.effort - PUSH_FROM) / (PUSH_FULL - PUSH_FROM))
                    .max((behind - MOVE_LATE_FROM_DEG) / (MOVE_LATE_FULL_DEG - MOVE_LATE_FROM_DEG))
                    .clamp(0.0, 1.0);
                spray.worst = spray.worst.max(behind);
                spray.lagged += behind * TICK_S;
                if spray.lagged > KEEPS_BLIP_S && spray.rate > KEEPS_WAITING {
                    spray.keeps[2] =
                        (spray.keeps[2] * (1.0 - KEEPS_DOWN * behind * TICK_S)).max(KEEPS_LEAST);
                }
                let wanted = (1.0 - behind * (1.0 - WAIT_SLOWEST)) * self.supply_ease(spray);
                spray.rate += (wanted - spray.rate) * (TICK_S / WAIT_EASE_S).min(1.0);
                let held = ((1.0 - spray.rate) * TICK_S) as f64;
                spray.since += held;
                spray.until += held;
                if let Some(kept) = self.spray_keeps.as_mut() {
                    kept.2 = spray.keeps;
                }
            }
        }
        // (A joint the plan has stood still for and that has not come.)
        let mut stuck: Option<u8> = None;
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
            let mut furthest: Option<u8> = None;
            // (And how far the one furthest behind the way it is going is.)
            let mut furthest_behind = 0.0f32;
            // What has been learnt of this road in the loops before: so much more to ask of each
            // joint at every few millimetres of it (see `Learnt`).
            let key = (spray.station().unwrap_or(0), trail.upright as usize);
            // (What is learnt of a road is kept by face and road; a stroke over a bare patch is
            // no road, and has a place of its own that nothing is learnt into.)
            let learn_key = (key.0, if trail.extra { 2 } else { key.1 });
            let learning = self.config.spray.learn && !trail.extra;
            let mut readings = [None; 4];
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
                let learnt = if learning {
                    spray
                        .learnt
                        .get(&learn_key)
                        .map(|l| l.at(trail.plan.along(t + ahead), j))
                        .unwrap_or(0.0)
                } else {
                    0.0
                };
                joint.axis.drive = Drive::Follow {
                    target: to[j] + learnt,
                    vel: spray.rate * (after[j] - before[j]) / (2.0 * h),
                    limit: counts(spray.pace.joints[j] * 1.5),
                };
                readings[j] = measured;
                // Keeping to the mark: how far the joint is from where it is asked to be now.
                let (Some(now), Some(was), Some(next), Some(measured)) =
                    (asked.0, asked.1, asked.2, measured)
                else {
                    continue;
                };
                let error = now[j] - measured;
                let speed = spray.rate * (next[j] - was[j]) / (2.0 * h);
                if deg(error.abs()) > furthest_off {
                    furthest_off = deg(error.abs());
                    furthest = Some(id);
                }
                if speed.abs() >= counts(KEEPS_MOVING_DEG_S) {
                    furthest_behind = furthest_behind.max(deg(error * speed.signum()));
                }
                #[cfg(test)]
                {
                    spray.behind_now[j] = deg(error);
                }
                // Written down against where on the road it is, for the next loop to learn from:
                // not from a joint held back, or one so far off that something else is wrong, or
                // one already pushing with nearly all it has, or while the plan is waiting for the
                // arm. (There the arm is at the end of what it can do, which asking more of it
                // next time does not mend: it only makes it strain harder.)
                let learnt = spray
                    .learnt
                    .entry(learn_key)
                    .or_insert_with(|| Learnt::new(trail.length()));
                if !joint.held_back
                    && error.abs() <= counts(KEEP_REACH_DEG)
                    && load < KEEP_LOAD
                    && spray.rate > 0.95 * spray.keeps[key.1].min(spray.eased)
                {
                    learnt.note(along, j, error);
                } else {
                    // And there, what was learnt before is let go of, a little each time.
                    learnt.strained(along);
                }
                // A joint far behind that is hardly pushing is not too weak: it is being held
                // to a speed. If that goes on, this servo does not glide as it is meant to.
                // (Whether the plan has the joint moving there: at the pace it was planned
                // at, since a plan that has slowed down to wait for this very joint would
                // otherwise say it has not.)
                let planned = (next[j] - was[j]) / (2.0 * h);
                if glides
                    && error.abs() > counts(GLIDE_OFF_DEG)
                    && load < GLIDE_OFF_LOAD
                    && planned.abs() >= counts(LEAD_SLOW_DEG_S)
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
                // (Kept for the way the joint is going: see `BIAS_`.)
                let most = counts(KEEP_MOST_DEG);
                // (Quickly while the joint is far from where it should be, which is a joint
                // that has not been told enough yet; slowly once it is near, where what is
                // left is the stroke's own ups and downs, and following those would leave
                // what is kept at wherever the stroke happened to end.)
                let near = ((error.abs() - BIAS_NEAR) / BIAS_NEAR).clamp(0.0, 1.0);
                // (And from a joint that is going slowly: what one going fast is behind by
                // is its lateness, which the lead above is for. Taken from both at once, what
                // was kept for a way of going grew to hold the lateness too, and then pushed
                // the joint past its mark wherever it slowed down.)
                let slow = (2.0 - speed.abs() / counts(LEAD_SLOW_DEG_S)).clamp(0.0, 1.0);
                let step = (BIAS_GAIN + (KEEP_GAIN - BIAS_GAIN) * near) * slow * error * TICK_S;
                // (Which way it is going, from all the one way to all the other; and nothing
                // is added while the plan is waiting for the arm, where a joint is behind
                // because it cannot come and not because it has been told too little.)
                let way = (planned / counts(BIAS_GOING_DEG_S)).clamp(-1.0, 1.0);
                let may = sound
                    && load < KEEP_LOAD
                    && spray.rate > 0.95 * spray.keeps[key.1].min(spray.eased);
                let kept = &mut spray.bias[key.1][j];
                if !spray.bias_begun[key.1][j] {
                    spray.bias_begun[key.1][j] = true;
                    *kept = [joint.trim.clamp(-most, most); 2];
                }
                // (On the strokes across, the joints that lift the arm only step down a row
                // and stand again, twice a second: a way of going lasts a fifth of a second
                // there. Kept apart for each way, what they were told leapt two degrees at
                // every turn and back, and the real arm twitched with it. There it is one
                // amount, as it always was; the two ways are for the long strokes up and down.)
                let apart = trail.upright;
                if !apart {
                    let one = 0.5 * (kept[0] + kept[1]);
                    let takes_off = (one + step).abs() < one.abs();
                    let off = if way.abs() >= 0.5 { 1.5 } else { STILL_BAND };
                    let one = if error.abs() > off && (takes_off || may) {
                        (one + step).clamp(-most, most)
                    } else {
                        one
                    };
                    *kept = [one; 2];
                } else if way.abs() >= 0.5 {
                    let one = &mut kept[(way > 0.0) as usize];
                    let takes_off = (*one + step).abs() < one.abs();
                    if error.abs() > 1.5 && (takes_off || may) {
                        *one = (*one + step).clamp(-most, most);
                    }
                } else if error.abs() > STILL_BAND && may {
                    // (Standing, or as good as: what it is short by is not the way's.)
                    for one in kept.iter_mut() {
                        *one = (*one + step).clamp(-most, most);
                    }
                }
                // What the joint is told goes over from the one way's to the other's as the
                // plan turns it round, and never at a jump.
                let told = 0.5 * (kept[0] + kept[1]) + 0.5 * way * (kept[1] - kept[0]);
                let slew = counts(BIAS_SLEW_DEG_S) * TICK_S;
                joint.trim += (told - joint.trim).clamp(-slew, slew);
                // (And if it is asked to move and does not: see `UNSTICK_`. By the plan's own
                // speed, not the clock's: a plan that stands for this joint is still asking.)
                // (Nor on the strokes across: a step down a row is over before a joint could
                // be said to creep, and being set going there is a jolt for nothing.)
                if apart {
                    let told_now = joint.axis.pos + joint.trim - measured;
                    joint.boost = spray.unstick[j].given(
                        planned * spray.rate.max(0.3),
                        error,
                        measured,
                        told_now,
                        &mut spray.broke[j],
                    );
                }
            }
            self.spray_bias = Some((spray.bias, spray.broke, spray.lead));
            // How far the tool is from its mark, and whether any joint stepped back.
            if let (Some(now), [Some(a), Some(b), Some(c), Some(d)]) = (asked.0, readings) {
                let mark = trail.point(along);
                let tool = skeleton(spray.geometry.angles([a, b, c, d]))[4];
                let off = ((mark[0] - tool[0]).powi(2)
                    + (mark[1] - tool[1]).powi(2)
                    + (mark[2] - tool[2]).powi(2))
                .sqrt();
                let set = ids.map(|id| self.joints.get(&id).map_or(0.0, |j| j.axis.pos));
                spray
                    .meter
                    .note(key.0, trail.upright as usize, off, now, [a, b, c, d], set);
                spray.off = Some(off);
                // Paint lands where the mark is, on a stroke, while the tool is with its mark.
                // (And a film of it builds up for as long as the spray stands over a square,
                // strokes and turns alike: see `touch.rs`.)
                let piece = trail.piece_at(along);
                if spray.cover.real {
                    // One coat: paint lands where the tool is, as the servos read it, as
                    // far round it as the spray reaches from where it is held; on the
                    // strokes and on the turns between them. Nothing is taken from the
                    // plan: what the arm did is what is painted.
                    let at = (trail.sheet.across / 2.0 - tool[1], tool[2]);
                    spray.cover.stamp(key.0, at, BY_PROGRAM);
                    spray.cover.expose(key.0, at);
                } else if off <= COVERS_M {
                    let from = trail.begins(piece);
                    let length = (trail.ends[piece] - from).max(1e-9);
                    let at = trail.pieces[piece].at(((along - from) / length).clamp(0.0, 1.0));
                    if matches!(trail.pieces[piece], Piece::Line { .. }) {
                        spray.cover.stamp(key.0, at, BY_PROGRAM);
                    }
                    spray.cover.expose(key.0, at);
                }
            } else {
                spray.off = None;
            }
            if drags {
                self.glide_refused = true;
                self.gliding.clear();
                spray.dragging = [0.0; 4];
                // (A joint that was held to a crawl meanwhile has not met anything: it is given
                // a moment to catch up before a joint standing still counts as one in the way.)
                spray.forgiven_until = self.t + 1.5;
                // (And it is not tried again on this arm every time the program is started:
                // the switch is turned off, and stays off until it is turned on by hand.)
                self.config.spray.glide = false;
                self.config.spray.glide_asked = false;
                if let Err(e) = self.config.save() {
                    self.log(&format!("Could not save the settings: {e}"), true);
                }
                self.log("Spray: the servos fell behind when their goals were sent with a speed, so the goals go out without one again, as they did before. 'Glide between goals' (Spray tab) is switched off for this arm from now on; it can be switched on there to try it again.", true);
            }
            // The mark waits for the arm. If a joint is falling behind all the same (the servo
            // has not the speed or the strength for this pace here), the plan's clock is run
            // slower until it has caught up: the tool then goes more slowly along its road
            // rather than leave it. An arm that keeps up never comes near this.
            let behind =
                ((furthest_off - WAIT_FROM_DEG) / (WAIT_FULL_DEG - WAIT_FROM_DEG)).clamp(0.0, 1.0);
            // And an arm that keeps falling behind is not sent at that pace again: the share
            // of it these strokes are run at comes down while any joint is behind. So the arm
            // settles at what it can follow, instead of being hurried and waited for stroke
            // after stroke. (What is put back, and when, is at the end of the leg.)
            let keeps = &mut spray.keeps[key.1];
            let short = ((furthest_behind - WAIT_FROM_DEG) / (WAIT_FULL_DEG - WAIT_FROM_DEG))
                .clamp(0.0, 1.0);
            spray.lagged += short * TICK_S;
            spray.worst = spray.worst.max(furthest_behind);
            if spray.lagged > KEEPS_BLIP_S && spray.rate > KEEPS_WAITING * keeps.min(spray.eased) {
                *keeps = (*keeps * (1.0 - KEEPS_DOWN * short * TICK_S)).max(KEEPS_LEAST);
            }
            let rate = keeps.min(spray.eased)
                * (1.0 - behind * (1.0 - TRAIL_WAIT_SLOWEST))
                * self.supply_ease(spray);
            if let Some(kept) = self.spray_keeps.as_mut() {
                kept.2 = spray.keeps;
            }
            let over = if rate < spray.rate {
                WAIT_BRAKE_S
            } else {
                WAIT_EASE_S
            };
            spray.rate += (rate - spray.rate) * (TICK_S / over).min(1.0);
            // (Standing still for a joint that does not come: see `STUCK_S`.)
            if behind >= 1.0 {
                spray.stuck_for += TICK_S;
                if furthest_off < spray.stuck_nearest - 0.2 {
                    spray.stuck_nearest = furthest_off;
                    spray.stuck_for = 0.0;
                }
            } else {
                spray.stuck_for = 0.0;
                spray.stuck_nearest = f32::MAX;
            }
            if spray.stuck_for >= STUCK_S && self.t >= spray.forgiven_until {
                stuck = furthest;
            }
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
            Motion::Wait { .. } => Vec::new(),
            Motion::Move { targets, .. } => targets
                .iter()
                .map(|t| (t.0, spray.short.get(t).copied().unwrap_or(t.1) as f32))
                .collect(),
            Motion::Trail(trail) => match spray.geometry.pose(trail.point(trail.length())) {
                Some(end) => ids.into_iter().zip(end).collect(),
                None => Vec::new(),
            },
        };
        let on_a_trail = matches!(leg.motion, Motion::Trail(_));
        // Where the tool's tip is, for saying where a joint could not get to.
        let tool_now = {
            let read = ids.map(|id| self.measured(id));
            match read {
                [Some(a), Some(b), Some(c), Some(d)] => {
                    Some(skeleton(spray.geometry.angles([a, b, c, d]))[4])
                }
                _ => None,
            }
        };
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
            if stuck == Some(id)
                || (!matches!(joint.axis.drive, Drive::Hold)
                    && joint.held_back
                    && still >= 1.0
                    && self.t >= spray.forgiven_until)
            {
                let stopped_at = view.as_ref().map(|v| v.position as f32);
                // (How far short of where it was sent, for the telling.)
                let short_by = match (&joint.axis.drive, stopped_at) {
                    (Drive::Follow { target, .. }, Some(at))
                    | (Drive::Goto { target, .. }, Some(at)) => Some(deg((target - at).abs())),
                    _ => None,
                };
                joint.axis.release(stopped_at, 0.0);
                // A joint of the hand (the gripper, the roll) that stops short carries nothing
                // and spoils no stroke: it has met what it holds, or the end of what it has the
                // strength for. From now on it is sent only as far as it got, less a little, so
                // that it does not stand there pushing every time (which heats it and pulls the
                // supply down for the joints that carry the arm). Said once.
                if !ids.contains(&id) {
                    if let (Some(at), Motion::Move { targets, .. }) = (stopped_at, &leg.motion) {
                        if let Some(asked) = targets.iter().find(|t| t.0 == id) {
                            let back = counts(SHORT_BACK_DEG) * (at - asked.1 as f32).signum();
                            spray.short.insert(*asked, (at + back).round() as i32);
                        }
                    }
                    if spray.told_short.insert(id) {
                        let name = self.name(id);
                        self.log(
                            &format!("Spray: {name} stopped short of where it is sent (it is holding something, or has not the strength there). It is sent only as far as it got from now on, and the spraying goes on."),
                            false,
                        );
                    }
                    continue;
                }
                blocked = true;
                if spray.nagged.insert(id) {
                    let name = self.name(id);
                    // What the servo itself says of it, and where the tool was: a joint
                    // pushing with all it has on a low supply is too weak for what it carries
                    // there; one hardly pushing has met something, or is held to a speed.
                    let how = view
                        .as_ref()
                        .map(|v| {
                            format!(
                                " It is{} pushing with {}% of what it has, on {:.1} V{}.",
                                short_by
                                    .map(|d| format!(" {d:.0}° short,"))
                                    .unwrap_or_default(),
                                load_percent(v.load),
                                v.voltage,
                                tool_now
                                    .map(|p| format!(
                                        ", with the tool {:.0} cm out and {:.0} cm up",
                                        p[0].hypot(p[1]) * 100.0,
                                        p[2] * 100.0
                                    ))
                                    .unwrap_or_default(),
                            )
                        })
                        .unwrap_or_default();
                    self.log(
                        &format!("{name} cannot get to its place in the spray: something is in its way, or it is too heavy for it there.{how} That pass is left unpainted, and the spraying goes on from the next."),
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
            let sent = on_a_trail || matches!(joint.axis.drive, Drive::Hold);
            let near = (here - *target).abs() <= counts(NEAR_DEG);
            sent && (near || self.still_for(*id) >= 1.2)
        });
        if !blocked && (!done || self.t < spray.until) {
            return true;
        }
        // A road run from end to end without a break: learn from it for the next loop.
        if on_a_trail && !blocked {
            if let Motion::Trail(trail) = &leg.motion {
                let key = (
                    spray.station().unwrap_or(0),
                    if trail.extra {
                        2
                    } else {
                        trail.upright as usize
                    },
                );
                let clean = spray.clean && !trail.extra;
                if let Some(learnt) = spray.learnt.get_mut(&key) {
                    if clean && self.config.spray.learn {
                        learnt.learn();
                        // And it is kept, for the next spray and the next day.
                        if let Some(print) = spray.prints.get(&key) {
                            let road = KeptRoad {
                                face: key.0,
                                upright: key.1 == 1,
                                print: *print,
                                before: learnt.before,
                                add: learnt.add.clone(),
                            };
                            self.keep_road(road);
                        }
                    } else {
                        learnt.forget_notes();
                    }
                }
            }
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
        // The share of its pace the arm keeps: a little off after a leg on which a joint fell
        // behind, a little back after one on which none did.
        let kind = match &leg.motion {
            Motion::Trail(trail) => Some(trail.upright as usize),
            Motion::Move { .. } => spray
                .sweep
                .as_ref()
                .filter(|sweep| sweep.joints.iter().any(|(id, _, _)| ids.contains(id)))
                .map(|_| 2),
            Motion::Wait { .. } => None,
        };
        if let (Some(kind), false) = (kind, blocked) {
            // (On a stroke: how far behind a joint was. On a move: nothing was waited for.
            // And on either, how hard the joints were pushing and what the supply sank to.)
            let (easy, idle) = if kind == 2 {
                (spray.worst <= 0.0, spray.worst <= 0.0)
            } else {
                (
                    spray.worst < KEEPS_EASY * WAIT_FROM_DEG,
                    spray.worst < KEEPS_IDLE * WAIT_FROM_DEG,
                )
            };
            let rested = self.supply_rest;
            let supplied = rested < 0.5 || spray.sank >= SUPPLY_EASY * rested;
            let low = rested >= 0.5 && spray.sank < SUPPLY_LOW * rested;
            let by = if spray.lagged > KEEPS_BLIP_S {
                KEEPS_CLEAR
            } else if low || spray.strained >= PUSH_HARD {
                KEEPS_EASE
            } else if !supplied || spray.strained >= PUSH_EASY {
                1.0
            } else if idle && spray.strained < PUSH_IDLE {
                KEEPS_BACK_IDLE
            } else if easy {
                KEEPS_BACK
            } else {
                1.0
            };
            if spray.lagged > KEEPS_BLIP_S {
                spray.fell_at[kind] = spray.began_at;
            } else if by > 1.0 {
                spray.fell_at[kind] *= KEEPS_FORGETS;
            }
            let most = if by > 1.0 {
                (spray.fell_at[kind] * KEEPS_UNDER).max(spray.keeps[kind])
            } else {
                1.0
            };
            spray.keeps[kind] = (spray.keeps[kind] * by).min(most).clamp(KEEPS_LEAST, 1.0);
            self.spray_fell_at = spray.fell_at;
            if let Some(kept) = self.spray_keeps.as_mut() {
                kept.2 = spray.keeps;
            }
        }
        spray.asked = false;
        spray.share = 0.0;
        spray.sweep = None;
        spray.hand_turned = false;
        // A leg of the way back is done: the next of them; and when the last is, the leg they
        // stood in for is done too.
        if spray.detour.pop_front().is_some() && !spray.detour.is_empty() {
            spray.piece = spray.first_piece();
            return true;
        }
        // The face is done as far as the plan goes: what the meter finds bare of it is gone
        // over before the arm leaves it.
        if self.config.spray.touch_up {
            if let Some((legs, patches, share)) = spray.touch_up() {
                self.log(
                    &format!(
                        "Spray: the {} is {:.0}% painted when its strokes are done: the arm goes over what is bare ({patches} stroke{}).",
                        STATION_NAMES[spray.legs[spray.at].place.unwrap_or(0).min(PLACES - 1)],
                        (share * 100.0).floor(),
                        if patches == 1 { "" } else { "s" }
                    ),
                    false,
                );
                spray.detour = legs;
                spray.piece = spray.first_piece();
                return true;
            }
        }
        if spray.at + 1 < spray.legs.len() {
            spray.at += 1;
            spray.piece = spray.first_piece();
            return true;
        }
        spray.piece = 0;
        // Back at rest: that loop is done. How it went.
        let summary = spray.meter.close(spray.coat);
        self.log(&summary, false);
        // Strokes across that read as shaking are given more time on the next object.
        if let Some([across, _]) = spray.meter.rough_last {
            if across >= ROUGH_SHAKING && spray.steadied > STEADIED_LEAST {
                spray.steadied = (spray.steadied * STEADIED_BY).max(STEADIED_LEAST);
                self.spray_steadied = spray.steadied;
                self.log(
                    &format!(
                        "Spray: the strokes across read as shaking (the joints were thrown {across:.1}°/s over what they were asked, on the average; under {ROUGH_STEADY} is steady), so they are given more time from here: {:.0}% of their pace.",
                        spray.steadied * 100.0
                    ),
                    true,
                );
            }
        }
        // One more object made: counted, and written down in the production record.
        let painted = spray.cover.painted();
        let rough = spray.meter.rough_last.unwrap_or_default();
        let took = (self.t - spray.object_began) as f32;
        spray.object_began = self.t;
        self.production.objects += 1;
        self.production.all_over += u32::from(painted.all >= ALL_OVER);
        self.production.seconds += took;
        self.production.last_s = took;
        self.write_production(spray.coat, took, &painted, rough);
        self.against_the_twin(spray.coat, took);
        let covered = spray.cover.said(true);
        self.log(
            &format!("Spray: object {} is {covered}.", spray.coat),
            !covered.starts_with("painted all over"),
        );
        if spray.coats > 0 && spray.coat >= spray.coats {
            self.after_spray();
            self.log(
                &format!(
                    "Spray done: {}. The arm is at rest.",
                    match spray.coats {
                        1 => "one object".to_string(),
                        n => format!("{n} objects"),
                    }
                ),
                false,
            );
            return false;
        }
        spray.coat += 1;
        spray.cover.clear(spray.coat);
        spray.touched = [false; PLACES];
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

// -- the arm's twin ----------------------------------------------------------------------------

/// What the arm's twin made of the object as the Spray tab has it set: the same program, run
/// on a model of this arm (its joints as they were measured, its supply sinking as it sinks)
/// instead of on the arm, a hundred times as fast as the clock. Before a stroke is painted it
/// says how long an object will take and whether all of it gets painted; and afterwards, what
/// the arm really took is held against it: an arm that falls behind its twin has something
/// holding it back (its supply, a joint) that was not there when the two were alike.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Forecast {
    /// What it is a forecast of (see `forecast_stamp`).
    pub stamp: u64,
    /// One object, from its first move to the conveyor having brought the next (seconds).
    pub seconds: f32,
    /// How long the strokes of each face take (seconds), and how much of each gets painted.
    pub faces: [f32; PLACES],
    pub painted: [f32; PLACES],
    pub all: f32,
    /// How far the tool is from its mark on the strokes, on the average (millimetres).
    pub off_mm: f32,
    /// The lowest the supply sinks to (volts), and what it rests at.
    pub volts_low: f32,
    pub volts: f32,
    /// The twin is of an arm as it was measured (a real arm is connected), not the simulated one.
    pub measured: bool,
    /// Why there is none: the object cannot be painted as it is set.
    pub failed: Option<String>,
}

/// What a forecast hangs on: everything the Spray tab sets and each joint's calibration.
pub fn forecast_stamp(config: &ArmConfig) -> u64 {
    let mut area = config.spray.clone();
    (area.kept, area.learnt, area.coats) = (None, None, 0);
    let mut print = Print(0xcbf2_9ce4_8422_2325);
    for byte in serde_json::to_string(&area).unwrap_or_default().bytes() {
        print.take(byte as i64);
    }
    for cal in &config.servos {
        for v in [
            cal.id as i64,
            cal.calibrated as i64,
            cal.zero_counts as i64,
            cal.min_counts as i64,
            cal.max_counts as i64,
            cal.inverted as i64,
            cal.rest_counts.unwrap_or(-1) as i64,
        ] {
            print.take(v);
        }
    }
    print.0
}

/// A servo of the arm this was written for, as its own recordings show it, joint by joint:
/// how soft its hold is (counts for all its push), what it takes to set it going and to keep
/// it going, its damping, its speed with nothing on it, and how it creeps when barely pushed.
const TWIN_SERVOS: [[f32; 6]; 6] = [
    [133.0, 0.05, 0.008, 0.03, 3400.0, 0.02],
    [133.0, 0.11, 0.045, 0.03, 4500.0, 0.03],
    [133.0, 0.14, 0.05, 0.03, 4000.0, 0.07],
    [143.0, 0.07, 0.010, 0.03, 3700.0, 0.02],
    [145.0, 0.05, 0.010, 0.03, 3700.0, 0.02],
    [145.0, 0.05, 0.010, 0.03, 3700.0, 0.02],
];
/// What the arm's weight asks of its shoulder, elbow and wrist, as a share of all a servo has
/// at its rated supply, for each metre the weight is out from the joint; and how far the
/// supply sinks for each servo's worth of push (volts).
const TWIN_WEIGHS: [f32; 3] = [0.3, 0.65, 0.7];
const TWIN_DROOP_V: f32 = 0.76;

/// Run the object as `config` has it on the arm's twin, and say what came of it. `measured`:
/// the twin of a real arm, resting at `volts`; otherwise of the simulated arm as it is.
pub fn forecast(mut config: ArmConfig, measured: bool, volts: f32) -> Forecast {
    use std::sync::{Arc, Mutex};
    // (Nothing is written from here on, on this thread; and that ends with this.)
    struct Dry;
    impl Drop for Dry {
        fn drop(&mut self) {
            crate::arm::set_dry(false);
        }
    }
    crate::arm::set_dry(true);
    let _dry = Dry;
    let mut out = Forecast {
        stamp: forecast_stamp(&config),
        measured,
        volts,
        volts_low: volts,
        ..Default::default()
    };
    // Two objects: the first is the one on which the twin finds its pace, as the arm does;
    // the second is the one that is told.
    config.spray.coats = 2;
    config.spray.kept = None;
    config.spray.learnt = None;
    config.spray.turntable = None;
    config.spray.turn_by_hand = false;
    config.leader = None;
    let (tx, rx) = std::sync::mpsc::channel();
    let shared = Arc::new(Mutex::new(Shared::default()));
    let mut c = Controller::new(shared, rx, tx, config, true);
    c.twin = true;
    c.roads_read = true;
    let fail = |c: &Controller, e: String| -> String {
        // (What the twin's own log last said was wrong says more than the refusal does.)
        let s = c.shared.lock().unwrap_or_else(|e| e.into_inner());
        s.log
            .iter()
            .rev()
            .find(|l| l.error)
            .map(|l| l.text.clone())
            .unwrap_or(e)
    };
    if let Err(e) = c.handle(Command::Connect { port: None }) {
        out.failed = Some(fail(&c, e.to_string()));
        return out;
    }
    let ids = c.config.ids();
    if measured {
        if let Some(sim) = c.bus.as_mut().and_then(|b| b.sim()) {
            for (i, id) in ids.iter().take(6).enumerate() {
                let s = sim.servo(*id);
                [s.soft, s.stiction, s.friction, s.damping, s.free, s.creep] = TWIN_SERVOS[i];
            }
            sim.droop = Some((volts, TWIN_DROOP_V));
        }
    }
    let geometry = c.spray_geometry().ok().map(|g| g.0);
    let weigh = |c: &mut Controller| {
        let (Some(g), true) = (&geometry, measured) else {
            return;
        };
        let Some(sim) = c.bus.as_mut().and_then(|b| b.sim()) else {
            return;
        };
        let at = g.ids().map(|id| sim.servo(id).reading() as f32);
        let joints = skeleton(g.angles(at));
        let reach = |k: usize| joints[k][0].hypot(joints[k][1]);
        for (scale, lever, per_metre) in [
            (
                g.shoulder,
                (reach(3) + reach(4)) / 2.0 - reach(1),
                TWIN_WEIGHS[0],
            ),
            (
                g.elbow,
                (reach(3) + reach(4)) / 2.0 - reach(2),
                TWIN_WEIGHS[1],
            ),
            (g.wrist, (reach(4) - reach(3)) / 2.0, TWIN_WEIGHS[2]),
        ] {
            sim.servo(scale.id).load = -scale.sense * per_metre * lever;
        }
    };
    let step = |c: &mut Controller| -> bool {
        weigh(c);
        c.touch_keys();
        c.tick(TICK_S).is_ok()
    };
    for _ in 0..100 {
        if !step(&mut c) {
            break;
        }
    }
    if let Err(e) = c.handle(Command::Spray(true)) {
        out.failed = Some(fail(&c, e.to_string()));
        return out;
    }
    let (mut off, mut off_n) = (0.0f32, 0u32);
    let mut ticks = 0u32;
    while let Program::Spray(spray) = &c.program {
        if spray.coat >= 2 {
            out.seconds += TICK_S;
            let leg = spray.leg();
            if let (Motion::Trail(_), Some(face)) = (&leg.motion, leg.place) {
                out.faces[face.min(PLACES - 1)] += TICK_S;
                if let Some(o) = spray.off {
                    off += o;
                    off_n += 1;
                }
            }
            let painted = spray.cover.painted();
            (out.painted, out.all) = (painted.faces, painted.all);
        }
        for v in &c.views {
            if v.online && v.voltage > 0.5 {
                out.volts_low = out.volts_low.min(v.voltage);
            }
        }
        ticks += 1;
        if ticks > 60_000 || !step(&mut c) {
            out.failed = Some(fail(&c, "The twin did not get through the object.".into()));
            return out;
        }
    }
    out.off_mm = off / off_n.max(1) as f32 * 1000.0;
    if out.seconds < 1.0 {
        out.failed = Some(fail(&c, "The twin could not begin the object.".into()));
    }
    out
}

impl Controller {
    /// The window asks what the twin makes of the object as it is set now. One at a time, on
    /// a thread of its own: the arm's own loop never waits for it.
    pub(crate) fn ask_the_twin(&mut self) {
        if self.forecasting {
            return;
        }
        self.forecasting = true;
        let config = self.config.clone();
        let measured = !self.mock;
        // What the supply rests at: the most any servo reads now (5.1 V if none says).
        let volts = self
            .views
            .iter()
            .filter(|v| v.online)
            .map(|v| v.voltage)
            .fold(0.0f32, f32::max);
        let volts = if volts > 3.0 { volts } else { 5.1 };
        let tx = self.self_tx.clone();
        let made = std::thread::Builder::new()
            .name("twin".into())
            .spawn(move || {
                let told = std::panic::catch_unwind(|| forecast(config.clone(), measured, volts))
                    .unwrap_or_else(|_| Forecast {
                        stamp: forecast_stamp(&config),
                        failed: Some("The twin could not be run.".into()),
                        ..Default::default()
                    });
                let _ = tx.send(Command::Forecast(Box::new(told)));
            });
        if made.is_err() {
            self.forecasting = false;
        }
    }

    /// An object is done: what it took, against what the twin takes. Said once a spray, and
    /// only when the arm is a quarter slower than its twin or more.
    fn against_the_twin(&mut self, object: u32, took: f32) {
        let forecast = {
            let s = self.shared.lock().unwrap_or_else(|e| e.into_inner());
            s.forecast.clone()
        };
        let Some(f) = forecast.filter(|f| {
            f.failed.is_none() && f.seconds > 1.0 && f.stamp == forecast_stamp(&self.config)
        }) else {
            return;
        };
        if object >= 2 && took > f.seconds * 1.25 && !self.twin_said {
            self.twin_said = true;
            self.log(
                &format!(
                    "Spray: object {object} took {took:.0} s; this arm's twin does it in {:.0} s. Something holds the arm back that its twin has not got: Setup → Connection says whether it is the supply, and Measured (Spray tab) whether a joint is behind.",
                    f.seconds
                ),
                false,
            );
        }
    }
}
