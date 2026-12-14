//! The dances: what every joint should be doing at any moment, as one smooth function of time.
//!
//! Nothing here is a list of poses to stop at. Each move gives every joint a part (how far, how many
//! times a beat, how far ahead or behind the others, and how it gets there: swaying, hitting,
//! locking or pumping), and the pose at any instant is what the parts of the move that is playing
//! add up to, cross-faded into the next move over a beat and a half. So no joint ever stops to wait
//! for another, nothing starts or ends with a jerk, and when the last move of a dance has played the
//! first one fades in again: it goes round for as long as it is left on.
//!
//! There are five dances. Each has its own tempo and nine or ten moves nobody else has (combos of
//! its own among them), mixed with a few from a pool they share (bounce, body wave, big swing,
//! strike a pose), so they look like different dances and still like the same dancer. A lap is a
//! dozen moves long: about a minute before anything comes round again.
//!
//! Explosive, and in balance. Every move uses all six joints. The punch is put where it costs
//! least: the wrist, its roll and the gripper are light and get the fast accents; the shoulder and
//! the elbow carry the arm and get big moves at a speed they can afford, usually against each other
//! (one opens as the other closes), so the weight of the hand stays near the base instead of being
//! thrown about; and the base, which swings everything, is kept the gentlest for its size. The
//! tests hold every move to a budget per joint, in speed and in how hard it changes speed, at the
//! tempo used on a 5 V supply.
//!
//! Angles are in degrees from the middle of each joint's travel (for the base: from where it was
//! facing when the dance began), in the arm's order (on an SO-101: base, shoulder, elbow, wrist
//! flex, wrist roll, gripper). Time is in beats.

use std::f32::consts::TAU;

/// How a part moves.
#[derive(Clone, Copy, PartialEq)]
pub enum Shape {
    /// Evenly from side to side, like a pendulum.
    Sway,
    /// Across quicker, with a moment's rest at each end: a hit.
    Hit,
    /// Across in a snap and held at each end for most of the time: pop and lock.
    Lock,
    /// Out one way and back, then a pause before the next: a pump, a punch, a clap.
    Pump,
}

/// What a part's `amp` and `lean` are measured in.
#[derive(Clone, Copy, PartialEq)]
pub enum Unit {
    /// Degrees, around the stance the dance is written about (for the base: the way it faces).
    Degrees,
    /// Shares of the joint's own travel, around the middle of that travel: 1.0 is all the way to
    /// its end, whatever the joint and however far that is on this arm.
    Travel,
}

/// One joint's part in a move: `amp` (either side for a sway, a hit or a lock; out and back one way
/// for a pump), `rate` times a beat, starting `phase` of a cycle in, around a pose `lean` off the
/// middle. In degrees, unless it is `.full()`: then in shares of the joint's whole travel.
#[derive(Clone, Copy)]
pub struct Part {
    pub amp: f32,
    pub rate: f32,
    pub phase: f32,
    pub lean: f32,
    pub shape: Shape,
    pub unit: Unit,
}

impl Part {
    /// The same part around a pose this far off the middle.
    const fn at(mut self, lean: f32) -> Part {
        self.lean = lean;
        self
    }

    /// The same part measured in shares of the joint's whole travel: `s(0.9, ..).full()` takes a
    /// joint to within a tenth of each end, on any arm.
    const fn full(mut self) -> Part {
        self.unit = Unit::Travel;
        self
    }
}

const fn part(shape: Shape, amp: f32, rate: f32, phase: f32) -> Part {
    Part {
        amp,
        rate,
        phase,
        lean: 0.0,
        shape,
        unit: Unit::Degrees,
    }
}

/// A sway.
const fn s(amp: f32, rate: f32, phase: f32) -> Part {
    part(Shape::Sway, amp, rate, phase)
}

/// A hit.
const fn h(amp: f32, rate: f32, phase: f32) -> Part {
    part(Shape::Hit, amp, rate, phase)
}

/// A lock.
const fn k(amp: f32, rate: f32, phase: f32) -> Part {
    part(Shape::Lock, amp, rate, phase)
}

/// A pump: out `amp` degrees (either sign) and back.
const fn p(amp: f32, rate: f32, phase: f32) -> Part {
    part(Shape::Pump, amp, rate, phase)
}

/// Held, leaning this far off the middle.
const fn l(lean: f32) -> Part {
    part(Shape::Sway, 0.0, 0.0, 0.0).at(lean)
}

pub struct Move {
    pub name: &'static str,
    pub beats: f32,
    pub parts: [Part; 6],
}

pub struct Genre {
    pub name: &'static str,
    /// One line for the person choosing.
    pub blurb: &'static str,
    /// Seconds a beat on a full supply. On 5 V it is played a little slower.
    pub beat: f32,
    pub moves: &'static [Move],
}

/// How much a hit differs from a sway: the higher, the quicker across and the longer at each end.
const HIT: f32 = 1.6;
/// The same for a lock: most of the time it is standing at one end or the other.
const LOCK: f32 = 2.4;
/// How many beats one move takes to give way to the next.
const FADE: f32 = 1.5;
/// The same for a joint going to or from the ends of its travel.
const WIDE_FADE: f32 = 4.0;
/// How much slower a dance is played where the servos are on 5 V.
pub const SLOW_ON_FIVE_VOLTS: f32 = 1.15;

/// The most each joint may be asked for, at the 5 V tempo: (°/s, °/s²). The joints that carry the
/// arm get less than the light ones at its end, and the base, which swings all of it, the least for
/// its size.
pub const BUDGET: [(f32, f32); 6] = [
    (130.0, 1500.0),
    (105.0, 1300.0),
    (120.0, 1500.0),
    (150.0, 2200.0),
    (160.0, 2400.0),
    (150.0, 2400.0),
];
/// No joint is taken further than this from the middle of its travel.
#[cfg_attr(not(test), allow(dead_code))]
pub const REACH: f32 = 55.0;

// -- the moves they share -----------------------------------------------------------------------

/// On the beat: the shoulder and the elbow against each other, the wrist nodding between them, the
/// gripper clapping, the base and the roll swinging slowly underneath.
const BOUNCE: Move = Move {
    name: "bounce",
    beats: 8.0,
    parts: [
        s(18.0, 0.25, 0.0),
        s(8.0, 1.0, 0.0),
        s(9.0, 1.0, 0.5),
        s(11.0, 1.0, 0.25),
        s(20.0, 0.5, 0.0),
        p(18.0, 1.0, 0.0),
    ],
};

/// A wave that starts at the base and runs out to the gripper, each joint a little after the last.
const BODY_WAVE: Move = Move {
    name: "body wave",
    beats: 8.0,
    parts: [
        s(14.0, 0.5, 0.0),
        s(16.0, 0.5, 0.15),
        s(20.0, 0.5, 0.30),
        s(24.0, 0.5, 0.45),
        s(26.0, 0.5, 0.60),
        s(22.0, 0.5, 0.75),
    ],
};

/// The whole arm swung wide from side to side, opening on the way out and closing on the way back.
const BIG_SWING: Move = Move {
    name: "big swing",
    beats: 8.0,
    parts: [
        h(40.0, 0.125, 0.0),
        s(14.0, 0.25, 0.25),
        s(18.0, 0.25, 0.75),
        s(16.0, 0.5, 0.0),
        s(40.0, 0.25, 0.5),
        s(0.9, 0.25, 0.0).full(),
    ],
};

/// Thrown out to one side and held, the gripper snapping on the beat.
const POSE_RIGHT: Move = Move {
    name: "strike a pose",
    beats: 4.0,
    parts: [
        l(30.0),
        l(-14.0),
        l(20.0),
        l(-24.0),
        l(35.0),
        p(-14.0, 1.0, 0.0).at(16.0),
    ],
};

/// And to the other.
const POSE_LEFT: Move = Move {
    name: "strike a pose",
    beats: 4.0,
    parts: [
        l(-30.0),
        l(14.0),
        l(-20.0),
        l(24.0),
        l(-35.0),
        p(14.0, 1.0, 0.0).at(-16.0),
    ],
};

// -- the five dances --------------------------------------------------------------------------

pub const GENRES: [Genre; 6] = [
    Genre {
        name: "Hip-hop",
        blurb: "Heavy and on the beat: pop and drop, the rock, tutting, scratch. 90 beats a minute.",
        beat: 0.667,
        moves: &[
            BOUNCE,
            Move {
                // The shoulder drops as the elbow opens, every other beat; the wrist and the roll lock in between.
                name: "pop and drop",
                beats: 8.0,
                parts: [
                    k(14.0, 0.25, 0.0),
                    p(34.0, 0.5, 0.0),
                    p(-38.0, 0.5, 0.0),
                    k(12.0, 0.5, 0.125),
                    k(15.0, 0.5, 0.25),
                    p(22.0, 1.0, 0.0),
                ],
            },
            Move {
                // Locked from side to side every two beats, the arm bouncing on top of it.
                name: "the rock",
                beats: 8.0,
                parts: [
                    k(22.0, 0.25, 0.0),
                    s(9.0, 1.0, 0.0),
                    s(11.0, 1.0, 0.5),
                    h(12.0, 0.5, 0.25),
                    k(22.0, 0.25, 0.5),
                    s(0.9, 0.25, 0.0).full(),
                ],
            },
            Move {
                // Square angles, one joint after another: each snaps to its other corner and stands.
                name: "tutting",
                beats: 8.0,
                parts: [
                    k(10.0, 0.5, 0.125),
                    k(8.0, 0.5, 0.0),
                    k(10.0, 0.5, 0.25),
                    k(13.0, 0.5, 0.5),
                    k(14.0, 0.5, 0.75),
                    k(12.0, 0.5, 0.375),
                ],
            },
            POSE_RIGHT,
            Move {
                // On every beat the elbow and the wrist punch out against each other.
                name: "chest pop",
                beats: 8.0,
                parts: [
                    s(16.0, 0.25, 0.0),
                    h(10.0, 0.5, 0.25),
                    p(18.0, 1.0, 0.0),
                    p(-24.0, 1.0, 0.0),
                    h(18.0, 0.5, 0.0),
                    p(22.0, 1.0, 0.5),
                ],
            },
            Move {
                // The wrist nods hard on every beat, the gripper answering on the off beat.
                name: "the nod",
                beats: 8.0,
                parts: [
                    s(24.0, 0.25, 0.0),
                    s(9.0, 1.0, 0.0),
                    s(10.0, 1.0, 0.5),
                    p(26.0, 1.0, 0.0),
                    s(30.0, 0.25, 0.25),
                    p(22.0, 1.0, 0.5),
                ],
            },
            Move {
                // Short and fast, back and forth on the base and the roll, like a hand on a record.
                name: "scratch",
                beats: 8.0,
                parts: [
                    h(8.0, 1.0, 0.0),
                    p(20.0, 0.5, 0.0),
                    p(-22.0, 0.5, 0.5),
                    h(9.0, 1.0, 0.25),
                    h(10.0, 1.0, 0.5),
                    s(0.9, 0.25, 0.5).full(),
                ],
            },
            BODY_WAVE,
            Move {
                // A combo: the rock underneath, pop and drop on top of it.
                name: "rock and pop",
                beats: 8.0,
                parts: [
                    k(22.0, 0.25, 0.0),
                    p(30.0, 0.5, 0.0),
                    p(-34.0, 0.5, 0.0),
                    h(12.0, 0.5, 0.25),
                    k(20.0, 0.25, 0.5),
                    s(0.9, 0.25, 0.25).full(),
                ],
            },
            Move {
                // Every joint out to one end of its travel and back to the other, the gripper opening and shutting all the way.
                name: "the big stretch",
                beats: 16.0,
                parts: [
                    h(0.92, 0.0625, 0.0).full(),
                    s(0.92, 0.0625, 0.25).full(),
                    s(0.92, 0.0625, 0.5).full(),
                    s(0.9, 0.125, 0.25).full(),
                    s(0.95, 0.0625, 0.5).full(),
                    s(0.92, 0.25, 0.0).full(),
                ],
            },
            Move {
                // Slow and wide, gathering itself for the next round.
                name: "wind up",
                beats: 8.0,
                parts: [
                    s(40.0, 0.125, 0.0),
                    s(20.0, 0.25, 0.0),
                    s(24.0, 0.25, 0.5),
                    s(26.0, 0.25, 0.25),
                    s(44.0, 0.25, 0.0),
                    s(0.92, 0.25, 0.0).full(),
                ],
            },
            Move {
                // Stopped dead in a crooked pose, only the hand still ticking.
                name: "the freeze",
                beats: 4.0,
                parts: [
                    k(8.0, 0.5, 0.0),
                    l(-20.0),
                    l(28.0),
                    l(-30.0),
                    k(12.0, 0.5, 0.5),
                    p(-14.0, 1.0, 0.0).at(14.0),
                ],
            },
        ],
    },
    Genre {
        name: "Disco",
        blurb: "Up and across: the point, the bus stop, the lasso, funky chicken, mirror ball. 110 beats a minute.",
        beat: 0.545,
        moves: &[
            Move {
                // The whole arm thrown up to one side and held, then down across to the other.
                name: "the point",
                beats: 8.0,
                parts: [
                    k(19.0, 0.25, 0.0),
                    k(16.0, 0.25, 0.0),
                    k(-18.0, 0.25, 0.0),
                    k(16.0, 0.25, 0.0),
                    k(20.0, 0.25, 0.0),
                    s(0.9, 0.25, 0.0).full(),
                ],
            },
            BOUNCE,
            Move {
                // The roll going round one way and the wrist a quarter behind it: the hand draws circles.
                name: "roll the wrist",
                beats: 8.0,
                parts: [
                    s(22.0, 0.25, 0.0),
                    s(10.0, 0.5, 0.0),
                    s(14.0, 0.5, 0.5),
                    s(20.0, 0.5, 0.25),
                    s(28.0, 0.5, 0.0),
                    s(14.0, 1.0, 0.0),
                ],
            },
            Move {
                // Two beats one way, two beats the other, the wrist kicking and the gripper clapping in turn.
                name: "the bus stop",
                beats: 8.0,
                parts: [
                    k(18.0, 0.25, 0.0),
                    s(8.0, 1.0, 0.0),
                    s(9.0, 1.0, 0.5),
                    p(20.0, 1.0, 0.0),
                    h(14.0, 0.5, 0.25),
                    p(19.0, 1.0, 0.5),
                ],
            },
            BIG_SWING,
            Move {
                // Stepping side to side, the elbow pumping and the gripper clapping on the off beat.
                name: "the hustle",
                beats: 8.0,
                parts: [
                    h(12.0, 0.5, 0.0),
                    s(8.0, 1.0, 0.0),
                    p(12.5, 1.0, 0.5),
                    h(13.0, 0.5, 0.25),
                    h(13.0, 0.5, 0.5),
                    p(19.0, 1.0, 0.0),
                ],
            },
            Move {
                // Everything going round together, a quarter apart: the hand circles overhead.
                name: "the lasso",
                beats: 8.0,
                parts: [
                    s(22.0, 0.5, 0.0),
                    s(12.0, 0.5, 0.25),
                    s(14.0, 0.5, 0.75),
                    s(22.0, 0.5, 0.0),
                    s(21.0, 0.5, 0.25),
                    s(0.9, 0.25, 0.5).full(),
                ],
            },
            Move {
                // From one end of everything to the other: the whole of every joint's travel, with the hand turning right round.
                name: "wall to wall",
                beats: 16.0,
                parts: [
                    s(0.92, 0.0625, 0.0).full(),
                    s(0.9, 0.0625, 0.5).full(),
                    s(0.9, 0.0625, 0.75).full(),
                    s(0.9, 0.125, 0.0).full(),
                    s(0.92, 0.0625, 0.5).full(),
                    s(0.92, 0.25, 0.5).full(),
                ],
            },
            Move {
                // The elbow flapping on every beat, the hand locking from side to side.
                name: "funky chicken",
                beats: 8.0,
                parts: [
                    h(12.0, 0.5, 0.0),
                    s(8.0, 1.0, 0.5),
                    p(14.0, 1.0, 0.0),
                    k(10.0, 0.5, 0.0),
                    k(8.0, 0.5, 0.25),
                    p(19.0, 1.0, 0.25),
                ],
            },
            POSE_LEFT,
            Move {
                // A bump out to one side and back, the hand thrown the other way.
                name: "the bump",
                beats: 8.0,
                parts: [
                    p(22.0, 0.5, 0.0),
                    p(18.0, 0.5, 0.5),
                    p(-20.0, 0.5, 0.5),
                    h(14.0, 0.5, 0.25),
                    p(-30.0, 0.5, 0.0),
                    s(0.9, 0.25, 0.25).full(),
                ],
            },
            Move {
                // Stretched right up and brought back down, every other beat.
                name: "the reach",
                beats: 8.0,
                parts: [
                    s(26.0, 0.25, 0.25),
                    p(30.0, 0.5, 0.0),
                    p(-36.0, 0.5, 0.0),
                    p(30.0, 0.5, 0.25),
                    s(30.0, 0.25, 0.0),
                    s(0.92, 0.25, 0.75).full(),
                ],
            },
            Move {
                // The hand turning all the way round and back while the whole arm drifts across.
                name: "mirror ball",
                beats: 8.0,
                parts: [
                    s(44.0, 0.125, 0.25),
                    s(14.0, 0.25, 0.0),
                    s(16.0, 0.25, 0.5),
                    s(20.0, 0.5, 0.0),
                    s(46.0, 0.25, 0.0),
                    s(13.0, 1.0, 0.0),
                ],
            },
        ],
    },
    Genre {
        name: "Waltz",
        blurb: "Wide and flowing, in three: box step, the whisk, the turn, the spiral, a curtsy and a bow. 86 beats a minute.",
        beat: 0.70,
        moves: &[
            Move {
                // One bar out, one bar back, the arm rising on the first beat of each.
                name: "box step",
                beats: 12.0,
                parts: [
                    h(40.0, 0.16667, 0.0),
                    s(24.0, 0.33333, 0.0),
                    s(28.0, 0.33333, 0.5),
                    s(26.0, 0.33333, 0.25),
                    s(44.0, 0.16667, 0.25),
                    s(0.9, 0.33333, 0.0).full(),
                ],
            },
            Move {
                // A flick of the wrist on the first beat of every bar, the hand turning through it.
                name: "the whisk",
                beats: 12.0,
                parts: [
                    s(30.0, 0.16667, 0.0),
                    s(22.0, 0.33333, 0.5),
                    s(26.0, 0.33333, 0.0),
                    p(40.0, 0.33333, 0.0),
                    s(44.0, 0.33333, 0.25),
                    p(40.0, 0.33333, 0.5),
                ],
            },
            Move {
                // All the way round one way and all the way back, the hand turning against it.
                name: "the turn",
                beats: 12.0,
                parts: [
                    h(50.0, 0.08333, 0.0),
                    s(26.0, 0.33333, 0.0),
                    s(30.0, 0.33333, 0.5),
                    s(28.0, 0.33333, 0.25),
                    h(50.0, 0.08333, 0.5),
                    s(0.9, 0.33333, 0.5).full(),
                ],
            },
            BODY_WAVE,
            Move {
                // Up on one, down through two and three.
                name: "rise and fall",
                beats: 12.0,
                parts: [
                    s(28.0, 0.16667, 0.25),
                    p(38.0, 0.33333, 0.0),
                    p(-44.0, 0.33333, 0.0),
                    s(32.0, 0.33333, 0.25),
                    s(40.0, 0.33333, 0.0),
                    p(42.0, 0.33333, 0.5),
                ],
            },
            Move {
                // A step, and then held through the rest of the bar.
                name: "hesitation",
                beats: 12.0,
                parts: [
                    k(26.0, 0.16667, 0.0),
                    k(16.0, 0.16667, 0.0),
                    k(-20.0, 0.16667, 0.0),
                    k(22.0, 0.16667, 0.25),
                    k(30.0, 0.16667, 0.5),
                    k(18.0, 0.33333, 0.0),
                ],
            },
            Move {
                // The hand going round twice for every once of the base: a figure of eight.
                name: "the spiral",
                beats: 12.0,
                parts: [
                    s(36.0, 0.16667, 0.0),
                    s(24.0, 0.33333, 0.25),
                    s(28.0, 0.33333, 0.75),
                    s(30.0, 0.33333, 0.25),
                    s(46.0, 0.33333, 0.0),
                    s(0.9, 0.33333, 0.75).full(),
                ],
            },
            BIG_SWING,
            Move {
                // Walking it across and back, the hand leading the way.
                name: "promenade",
                beats: 12.0,
                parts: [
                    h(40.0, 0.16667, 0.0),
                    s(24.0, 0.33333, 0.25),
                    s(28.0, 0.33333, 0.75),
                    s(30.0, 0.16667, 0.0),
                    h(40.0, 0.16667, 0.5),
                    s(0.9, 0.33333, 0.25).full(),
                ],
            },
            Move {
                // Twice as quick: a turn on every bar, the arm stepping two to the bar.
                name: "pivot",
                beats: 12.0,
                parts: [
                    h(20.0, 0.33333, 0.0),
                    s(14.0, 0.66667, 0.0),
                    s(16.0, 0.66667, 0.5),
                    s(22.0, 0.66667, 0.25),
                    h(30.0, 0.33333, 0.5),
                    p(34.0, 0.66667, 0.0),
                ],
            },
            Move {
                // The widest it can go: every joint from end to end of its travel, two bars each way.
                name: "grand sweep",
                beats: 24.0,
                parts: [
                    h(0.92, 0.08333, 0.0).full(),
                    s(0.92, 0.08333, 0.25).full(),
                    s(0.92, 0.08333, 0.5).full(),
                    s(0.9, 0.16667, 0.0).full(),
                    s(0.95, 0.08333, 0.75).full(),
                    s(0.92, 0.33333, 0.0).full(),
                ],
            },
            Move {
                // Drawn back and up, the hand opening once.
                name: "curtsy",
                beats: 6.0,
                parts: [
                    s(10.0, 0.33333, 0.0),
                    l(-22.0),
                    l(30.0),
                    l(-34.0),
                    s(18.0, 0.33333, 0.25),
                    p(20.0, 0.33333, 0.0).at(-10.0),
                ],
            },
            Move {
                // Folded forward and held, the hand turned out and open.
                name: "the bow",
                beats: 6.0,
                parts: [
                    s(8.0, 0.33333, 0.0),
                    l(20.0),
                    l(-26.0),
                    l(36.0),
                    s(14.0, 0.33333, 0.25),
                    l(-16.0),
                ],
            },
        ],
    },
    Genre {
        name: "Robot",
        blurb: "Pop and lock: boot up, tick tock, the scan, the crank, assembly line, a glitch, power down. 100 beats a minute.",
        beat: 0.60,
        moves: &[
            Move {
                // Coming upright joint by joint, the gripper testing itself.
                name: "boot up",
                beats: 4.0,
                parts: [
                    k(6.0, 0.5, 0.5),
                    l(-18.0),
                    l(24.0),
                    l(-30.0),
                    k(10.0, 0.5, 0.0),
                    p(16.0, 1.0, 0.0).at(-6.0),
                ],
            },
            Move {
                // Every joint snaps to the other side and stands, one after another down the arm.
                name: "tick tock",
                beats: 8.0,
                parts: [
                    k(11.0, 0.5, 0.0),
                    k(8.0, 0.5, 0.125),
                    k(10.0, 0.5, 0.25),
                    k(12.0, 0.5, 0.375),
                    k(13.0, 0.5, 0.5),
                    k(12.0, 0.5, 0.625),
                ],
            },
            Move {
                // A wide turn in two snaps, the arm and the hand re-aiming in between.
                name: "the scan",
                beats: 8.0,
                parts: [
                    k(40.0, 0.125, 0.0),
                    k(14.0, 0.25, 0.25),
                    k(18.0, 0.25, 0.5),
                    k(20.0, 0.25, 0.0),
                    k(26.0, 0.25, 0.25),
                    h(0.9, 0.125, 0.0).full(),
                ],
            },
            POSE_RIGHT,
            Move {
                // The shoulder and the elbow taking turns to wind, like a ratchet.
                name: "the crank",
                beats: 8.0,
                parts: [
                    k(22.0, 0.25, 0.5),
                    p(24.0, 0.5, 0.0),
                    p(28.0, 0.5, 0.5),
                    k(12.0, 0.5, 0.25),
                    k(26.0, 0.25, 0.0),
                    p(22.0, 1.0, 0.0),
                ],
            },
            Move {
                // A short fit of small fast locks, all over.
                name: "glitch",
                beats: 4.0,
                parts: [
                    k(8.0, 0.5, 0.0),
                    k(5.0, 0.5, 0.25),
                    k(7.0, 0.5, 0.75),
                    k(5.0, 1.0, 0.0),
                    k(5.5, 1.0, 0.25),
                    k(5.5, 1.0, 0.5),
                ],
            },
            Move {
                // Left, right, left, right: the shoulder and the elbow swapping sides as the base steps.
                name: "the robot walk",
                beats: 8.0,
                parts: [
                    k(20.0, 0.25, 0.0),
                    k(8.0, 0.5, 0.0),
                    k(10.0, 0.5, 0.5),
                    k(18.0, 0.25, 0.25),
                    k(13.0, 0.5, 0.25),
                    k(12.0, 0.5, 0.75),
                ],
            },
            Move {
                // Reach down, grip, lift, turn, put down, and back for the next one.
                name: "assembly line",
                beats: 8.0,
                parts: [
                    k(34.0, 0.125, 0.0),
                    p(30.0, 0.5, 0.0),
                    p(-32.0, 0.5, 0.0),
                    k(14.0, 0.25, 0.25),
                    k(20.0, 0.25, 0.5),
                    s(0.92, 0.25, 0.0).full(),
                ],
            },
            BOUNCE,
            Move {
                // The wrist pecking on every beat while the carriage moves across, then back.
                name: "typewriter",
                beats: 8.0,
                parts: [
                    k(30.0, 0.125, 0.0),
                    k(8.0, 0.5, 0.0),
                    k(9.0, 0.5, 0.5),
                    p(22.0, 1.0, 0.0),
                    k(11.0, 0.5, 0.25),
                    p(22.0, 1.0, 0.5),
                ],
            },
            Move {
                // Every joint driven to one end of its travel, held there a moment, and driven to the other.
                name: "range check",
                beats: 16.0,
                parts: [
                    h(0.92, 0.0625, 0.0).full(),
                    s(0.92, 0.0625, 0.25).full(),
                    s(0.92, 0.0625, 0.5).full(),
                    h(0.9, 0.0625, 0.5).full(),
                    s(0.92, 0.0625, 0.0).full(),
                    h(0.9, 0.125, 0.0).full(),
                ],
            },
            Move {
                // Stiff as a shop dummy, turned to face the other way.
                name: "the mannequin",
                beats: 4.0,
                parts: [
                    k(30.0, 0.125, 0.0),
                    l(16.0),
                    l(-22.0),
                    l(26.0),
                    k(24.0, 0.25, 0.25),
                    l(12.0),
                ],
            },
            Move {
                // Slumped forward, the hand hanging open, twitching.
                name: "power down",
                beats: 4.0,
                parts: [
                    k(6.0, 0.5, 0.0),
                    l(22.0),
                    l(-28.0),
                    l(36.0),
                    k(8.0, 0.5, 0.5),
                    l(-16.0),
                ],
            },
        ],
    },
    Genre {
        name: "Salsa",
        blurb: "Quick and loose: basic step, shimmy, the cha, suzy q, the spin, a dip. 115 beats a minute.",
        beat: 0.52,
        moves: &[
            Move {
                // Side, together, side: the base stepping, the hand turning the other way.
                name: "basic step",
                beats: 8.0,
                parts: [
                    h(12.0, 0.5, 0.0),
                    s(7.0, 1.0, 0.0),
                    s(9.0, 1.0, 0.5),
                    s(11.0, 1.0, 0.25),
                    h(16.0, 0.5, 0.5),
                    p(20.0, 1.0, 0.0),
                ],
            },
            Move {
                // The hand shaking twice a beat while the arm keeps stepping.
                name: "shimmy",
                beats: 8.0,
                parts: [
                    s(20.0, 0.25, 0.0),
                    s(8.0, 1.0, 0.25),
                    s(10.0, 1.0, 0.75),
                    s(11.0, 1.0, 0.0),
                    s(5.0, 2.0, 0.0),
                    s(5.0, 2.0, 0.25),
                ],
            },
            Move {
                // Out to one side and held for two beats, then the other, the hand rolling all the while.
                name: "side step",
                beats: 8.0,
                parts: [
                    k(16.0, 0.25, 0.0),
                    s(8.0, 1.0, 0.5),
                    s(9.0, 1.0, 0.0),
                    h(13.0, 0.5, 0.0),
                    s(28.0, 0.5, 0.25),
                    s(0.9, 0.25, 0.0).full(),
                ],
            },
            BOUNCE,
            Move {
                // Swung right across and back, the elbow tucking in as it passes the middle.
                name: "cross-body turn",
                beats: 8.0,
                parts: [
                    h(42.0, 0.125, 0.0),
                    s(14.0, 0.5, 0.0),
                    p(-26.0, 0.5, 0.0),
                    h(14.0, 0.5, 0.25),
                    s(46.0, 0.25, 0.25),
                    s(0.9, 0.25, 0.5).full(),
                ],
            },
            Move {
                // Everything on every beat: the base and the hand shaking against each other.
                name: "the cha",
                beats: 8.0,
                parts: [
                    s(8.5, 1.0, 0.0),
                    s(7.0, 1.0, 0.0),
                    s(9.0, 1.0, 0.5),
                    s(11.0, 1.0, 0.25),
                    s(13.0, 1.0, 0.5),
                    s(5.0, 2.0, 0.0),
                ],
            },
            Move {
                // Long and loose: the arm opening out and folding in, the hand trailing after it.
                name: "arm styling",
                beats: 8.0,
                parts: [
                    s(30.0, 0.25, 0.0),
                    s(16.0, 0.5, 0.0),
                    s(19.0, 0.5, 0.5),
                    s(23.0, 0.5, 0.25),
                    s(26.0, 0.5, 0.6),
                    s(0.9, 0.25, 0.25).full(),
                ],
            },
            BODY_WAVE,
            Move {
                // Twisting from side to side, the wrist kicking across on every beat.
                name: "suzy q",
                beats: 8.0,
                parts: [
                    h(11.0, 0.5, 0.0),
                    s(7.0, 1.0, 0.25),
                    p(10.0, 1.0, 0.5),
                    p(17.0, 1.0, 0.0),
                    h(16.0, 0.5, 0.5),
                    p(20.0, 1.0, 0.25),
                ],
            },
            Move {
                // The hand spun right round and back, the arm ducking under it.
                name: "the spin",
                beats: 8.0,
                parts: [
                    h(20.0, 0.25, 0.25),
                    p(20.0, 0.5, 0.0),
                    p(-24.0, 0.5, 0.5),
                    s(22.0, 0.5, 0.0),
                    s(50.0, 0.25, 0.0),
                    s(0.92, 0.25, 0.75).full(),
                ],
            },
            Move {
                // Stretched out as far as every joint will go, one way and then the other.
                name: "full extension",
                beats: 16.0,
                parts: [
                    s(0.92, 0.0625, 0.5).full(),
                    s(0.9, 0.0625, 0.75).full(),
                    s(0.9, 0.0625, 0.0).full(),
                    s(0.9, 0.125, 0.5).full(),
                    s(0.95, 0.0625, 0.25).full(),
                    s(0.92, 0.25, 0.25).full(),
                ],
            },
            BIG_SWING,
            Move {
                // Laid right over and held, the hand still playing.
                name: "the dip",
                beats: 4.0,
                parts: [
                    h(10.0, 0.5, 0.0),
                    l(22.0),
                    l(-30.0),
                    l(34.0),
                    s(24.0, 0.5, 0.0),
                    p(18.0, 1.0, 0.0).at(-12.0),
                ],
            },
        ],
    },
    Genre {
        name: "Full range",
        blurb: "For testing the arm: slow and wide, every joint to both ends of its travel, held there a moment. 80 beats a minute.",
        beat: 0.75,
        moves: &[
            Move {
                // The base and the hand turned from one end to the other and held at each.
                name: "side to side",
                beats: 16.0,
                parts: [
                    h(1.0, 0.0625, 0.0).full(),
                    s(0.5, 0.0625, 0.25).full(),
                    s(0.5, 0.0625, 0.5).full(),
                    s(0.6, 0.125, 0.0).full(),
                    h(1.0, 0.0625, 0.5).full(),
                    s(1.0, 0.25, 0.0).full(),
                ],
            },
            Move {
                // The shoulder and the elbow from end to end, a quarter apart: when one is at an end the other is in the middle.
                name: "up and over",
                beats: 16.0,
                parts: [
                    s(0.5, 0.0625, 0.25).full(),
                    s(1.0, 0.0625, 0.0).full(),
                    s(1.0, 0.0625, 0.25).full(),
                    s(1.0, 0.125, 0.5).full(),
                    s(0.6, 0.0625, 0.0).full(),
                    s(1.0, 0.25, 0.5).full(),
                ],
            },
            Move {
                // The gripper right open and right shut, the wrist and its roll from end to end.
                name: "open and shut",
                beats: 16.0,
                parts: [
                    s(0.6, 0.0625, 0.5).full(),
                    s(0.5, 0.0625, 0.75).full(),
                    s(0.5, 0.0625, 0.0).full(),
                    h(1.0, 0.0625, 0.25).full(),
                    h(1.0, 0.0625, 0.0).full(),
                    h(1.0, 0.125, 0.0).full(),
                ],
            },
            Move {
                // All six joints from end to end together.
                name: "everything at once",
                beats: 16.0,
                parts: [
                    h(1.0, 0.0625, 0.0).full(),
                    s(1.0, 0.0625, 0.25).full(),
                    s(1.0, 0.0625, 0.5).full(),
                    s(1.0, 0.125, 0.25).full(),
                    s(1.0, 0.0625, 0.5).full(),
                    s(1.0, 0.25, 0.0).full(),
                ],
            },
        ],
    },
];

/// The dance with this number, or the first if there is no such one.
pub fn genre(index: usize) -> &'static Genre {
    GENRES.get(index).unwrap_or(&GENRES[0])
}

/// How many beats a dance lasts before it goes round again.
pub fn lap_beats(genre: &Genre) -> f32 {
    genre.moves.iter().map(|m| m.beats).sum()
}

fn smooth(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

fn part_at(part: &Part, beats: f32) -> f32 {
    if part.amp == 0.0 {
        return part.lean;
    }
    let turn = TAU * (part.rate * beats + part.phase);
    let wave = match part.shape {
        Shape::Sway => turn.sin(),
        Shape::Hit => (HIT * turn.sin()).tanh() / HIT.tanh(),
        Shape::Lock => (LOCK * turn.sin()).tanh() / LOCK.tanh(),
        // Out and back in the first part of the cycle, standing for the rest of it.
        Shape::Pump => {
            let out = (1.0 - turn.cos()) / 2.0;
            out * out
        }
    };
    part.lean + part.amp * wave
}

/// Where a dance has every joint at one moment. A joint's place is made of two things, because a
/// part is written either in degrees about the stance or in shares of the joint's own travel:
/// `deg` degrees from the stance, plus `travel` shares of its travel from the middle of that
/// travel, with `share` saying how much of it is the second kind (0: all stance, 1: all travel;
/// in between while one kind of move fades into the other).
#[derive(Clone, Copy, Default)]
pub struct Pose {
    pub deg: [f32; 6],
    pub travel: [f32; 6],
    pub share: [f32; 6],
}

impl Pose {
    /// In degrees from the middle of each joint's travel, for a joint whose stance is that middle
    /// and which has `room` degrees of travel either side of it.
    #[cfg_attr(not(test), allow(dead_code))]
    pub fn degrees(&self, room: &[f32; 6]) -> [f32; 6] {
        let mut out = [0.0; 6];
        for j in 0..6 {
            out[j] = self.deg[j] + self.travel[j] * room[j];
        }
        out
    }
}

/// Where every joint is `beats` into a dance, and the name of the move that is playing.
pub fn pose(genre: &Genre, beats: f32) -> (Pose, &'static str) {
    let lap = beats.rem_euclid(lap_beats(genre));
    let mut start = 0.0;
    let mut index = 0;
    for (i, m) in genre.moves.iter().enumerate() {
        if lap < start + m.beats {
            index = i;
            break;
        }
        start += m.beats;
    }
    let playing = &genre.moves[index];
    let before = &genre.moves[(index + genre.moves.len() - 1) % genre.moves.len()];
    let mut out = Pose::default();
    let into = lap - start;
    for j in 0..6 {
        // For its first beat and a half a move is still fading in over the one before. A joint
        // that is on its way to or from the ends of its travel is given four beats for it: there
        // is much further to go.
        let wide = playing.parts[j].unit == Unit::Travel || before.parts[j].unit == Unit::Travel;
        let weight = smooth(into / if wide { WIDE_FADE } else { FADE });
        for (part, w, since) in [
            (&before.parts[j], 1.0 - weight, into + before.beats),
            (&playing.parts[j], weight, into),
        ] {
            match part.unit {
                // Read on the dance's own clock, not the lap's, so it never skips when the dance
                // goes round.
                Unit::Degrees => out.deg[j] += part_at(part, beats) * w,
                // Read from where its move began, so it sets out from the same place every time.
                Unit::Travel => {
                    out.travel[j] += part_at(part, since) * w;
                    out.share[j] += w;
                }
            }
        }
    }
    (out, playing.name)
}

/// The furthest each joint is ever taken from its stance by the parts written in degrees.
pub fn reach(genre: &Genre) -> [f32; 6] {
    let mut most = [0.0f32; 6];
    for m in genre.moves {
        for (j, part) in m.parts.iter().enumerate() {
            if part.unit != Unit::Degrees {
                continue;
            }
            let far = match part.shape {
                Shape::Pump => part.lean.abs().max((part.lean + part.amp).abs()),
                _ => part.amp.abs() + part.lean.abs(),
            };
            most[j] = most[j].max(far);
        }
    }
    most
}

/// The fastest each joint's share of its travel ever changes in a dance, in shares a beat: with
/// the size of a joint's travel and the tempo, how fast its widest moves ask it to go.
pub fn travel_rate(genre: &Genre) -> [f32; 6] {
    let step = 0.02;
    let mut most = [0.0f32; 6];
    let mut last = pose(genre, 0.0).0.travel;
    let mut t = step;
    while t < lap_beats(genre) + 2.0 {
        let now = pose(genre, t).0.travel;
        for j in 0..6 {
            most[j] = most[j].max((now[j] - last[j]).abs() / step);
        }
        last = now;
        t += step;
    }
    most
}

#[cfg(test)]
mod tests {
    use super::*;

    /// How much travel a stock SO-101 has either side of the middle of each joint, less the four
    /// degrees kept clear of each end: what the widest moves are measured against here.
    const ROOM: [f32; 6] = [106.0, 87.0, 78.0, 91.0, 174.0, 46.0];

    /// The fastest and the hardest each joint is ever asked to go, sampled every hundredth of a beat
    /// over three laps at the tempo used on 5 V: (°/s, °/s²).
    fn demands(genre: &Genre) -> ([f32; 6], [f32; 6]) {
        let step = 0.01;
        let seconds = genre.beat * SLOW_ON_FIVE_VOLTS;
        let mut fastest = [0.0f32; 6];
        let mut hardest = [0.0f32; 6];
        let mut last = pose(genre, 0.0).0.degrees(&ROOM);
        let mut last_speed = [0.0f32; 6];
        let mut t = step;
        while t < lap_beats(genre) * 3.0 {
            let now = pose(genre, t).0.degrees(&ROOM);
            for j in 0..6 {
                let speed = (now[j] - last[j]) / (step * seconds);
                fastest[j] = fastest[j].max(speed.abs());
                if t > 2.0 * step {
                    hardest[j] = hardest[j].max(((speed - last_speed[j]) / (step * seconds)).abs());
                }
                last_speed[j] = speed;
            }
            last = now;
            t += step;
        }
        (fastest, hardest)
    }

    /// The same for one move played on its own, to see which move asks for what.
    #[test]
    #[ignore]
    fn print_what_each_move_asks_for() {
        for genre in &GENRES {
            let seconds = genre.beat * SLOW_ON_FIVE_VOLTS;
            for m in genre.moves {
                let step = 0.005;
                let mut fastest = [0.0f32; 6];
                let mut hardest = [0.0f32; 6];
                let size = |j: usize| match m.parts[j].unit {
                    Unit::Degrees => 1.0,
                    Unit::Travel => ROOM[j],
                };
                let mut last: Vec<f32> = (0..6)
                    .map(|j| part_at(&m.parts[j], 0.0) * size(j))
                    .collect();
                let mut last_speed = [0.0f32; 6];
                let mut t = step;
                while t < 16.0 {
                    for j in 0..6 {
                        let now = part_at(&m.parts[j], t) * size(j);
                        let speed = (now - last[j]) / (step * seconds);
                        fastest[j] = fastest[j].max(speed.abs());
                        if t > 2.0 * step {
                            hardest[j] =
                                hardest[j].max(((speed - last_speed[j]) / (step * seconds)).abs());
                        }
                        last_speed[j] = speed;
                        last[j] = now;
                    }
                    t += step;
                }
                println!(
                    "{:8} {:16} v {fastest:4.0?} a {hardest:5.0?}",
                    genre.name, m.name
                );
            }
        }
    }

    /// Where in each dance each joint is asked for the most, to see which change of move does it.
    #[test]
    #[ignore]
    fn print_where_each_joint_peaks() {
        for genre in &GENRES {
            let seconds = genre.beat * SLOW_ON_FIVE_VOLTS;
            let step = 0.01;
            let mut best = [(0.0f32, 0.0f32, ""); 6];
            let mut last = pose(genre, 0.0).0.degrees(&ROOM);
            let mut t = step;
            while t < lap_beats(genre) * 2.0 {
                let (now, name) = pose(genre, t);
                let now = now.degrees(&ROOM);
                for j in 0..6 {
                    let v = ((now[j] - last[j]) / (step * seconds)).abs();
                    if v > best[j].0 {
                        best[j] = (v, t % lap_beats(genre), name);
                    }
                }
                last = now;
                t += step;
            }
            println!("{:8} {best:.0?}", genre.name);
        }
    }

    #[test]
    fn every_dance_is_explosive_within_what_each_joint_can_take_and_uses_the_whole_arm() {
        for genre in &GENRES {
            let (fastest, hardest) = demands(genre);
            println!(
                "{:8} fastest {fastest:.0?} hardest {hardest:.0?} reach {:.0?}",
                genre.name,
                reach(genre)
            );
        }
        for genre in &GENRES {
            let (fastest, hardest) = demands(genre);
            for j in 0..6 {
                let (speed, push) = BUDGET[j];
                assert!(
                    fastest[j] <= speed,
                    "{}: joint {j} is asked for {:.0} °/s, more than its {speed:.0}",
                    genre.name,
                    fastest[j]
                );
                assert!(
                    hardest[j] <= push,
                    "{}: joint {j} is pushed at {:.0} °/s², more than its {push:.0}",
                    genre.name,
                    hardest[j]
                );
                assert!(
                    fastest[j] >= 55.0 || genre.name == "Full range",
                    "{}: every joint really moves: joint {j} only reaches {:.0} °/s",
                    genre.name,
                    fastest[j]
                );
            }
            // Explosive: somewhere in it a joint goes at three quarters of all it may. (The one
            // for testing the arm is slow on purpose.)
            let punch = (0..6)
                .map(|j| fastest[j] / BUDGET[j].0)
                .fold(0.0f32, f32::max);
            assert!(
                punch >= 0.75 || genre.name == "Full range",
                "{} has a punch: {punch:.2}",
                genre.name
            );
            // The shoulder and the elbow are never both sent near an end at once: with the arm
            // in its dance stance that is where it would be stretched out flat, or folded on itself.
            let mut t = 0.0;
            while t < lap_beats(genre) {
                let (at, _) = pose(genre, t);
                let (shoulder, elbow) = (
                    at.degrees(&ROOM)[1].abs() / ROOM[1],
                    at.degrees(&ROOM)[2].abs() / ROOM[2],
                );
                assert!(
                    shoulder.min(elbow) <= 0.75,
                    "{}: at beat {t:.1} the shoulder is {shoulder:.2} and the elbow {elbow:.2} of the way to an end",
                    genre.name
                );
                t += 0.05;
            }
            // To their extent: somewhere in every dance every joint, the gripper too, is taken
            // to within a tenth of each end of its travel, and never past it.
            let mut low = [0.0f32; 6];
            let mut high = [0.0f32; 6];
            let mut t = 0.0;
            while t < lap_beats(genre) {
                let (at, _) = pose(genre, t);
                for j in 0..6 {
                    assert!(
                        at.travel[j].abs() <= 1.0 && at.share[j] <= 1.001,
                        "{}: joint {j} is never sent past its end",
                        genre.name
                    );
                    if at.share[j] > 0.99 {
                        low[j] = low[j].min(at.travel[j]);
                        high[j] = high[j].max(at.travel[j]);
                    }
                }
                t += 0.02;
            }
            for j in 0..6 {
                assert!(
                    low[j] <= -0.85 && high[j] >= 0.85,
                    "{}: joint {j} goes to both ends of its travel: {:.2} to {:.2}",
                    genre.name,
                    low[j],
                    high[j]
                );
            }
            // The gripper is busy: over a whole dance it is on the move more than half the time.
            let seconds = genre.beat * SLOW_ON_FIVE_VOLTS;
            let (mut moving, mut all) = (0, 0);
            let mut last = pose(genre, 0.0).0.degrees(&ROOM)[5];
            let mut t = 0.05;
            while t < lap_beats(genre) {
                let now = pose(genre, t).0.degrees(&ROOM)[5];
                if ((now - last) / (0.05 * seconds)).abs() > 15.0 {
                    moving += 1;
                }
                all += 1;
                last = now;
                t += 0.05;
            }
            assert!(
                moving * 2 > all,
                "{}: the gripper is moving {moving} of {all}",
                genre.name
            );
            assert!(
                reach(genre).iter().all(|r| *r <= REACH),
                "{}: no joint is taken more than {REACH}° from its middle: {:?}",
                genre.name,
                reach(genre)
            );
            // Combinations: in every move at least five of the six joints have a part, and in
            // every move that is not a held pose at least four are moving.
            for m in genre.moves {
                let taking_part = m
                    .parts
                    .iter()
                    .filter(|p| p.amp != 0.0 || p.lean != 0.0)
                    .count();
                let moving = m.parts.iter().filter(|p| p.amp != 0.0).count();
                assert!(
                    taking_part >= 5,
                    "{} / {}: {taking_part} joints",
                    genre.name,
                    m.name
                );
                let pose = m
                    .parts
                    .iter()
                    .filter(|p| p.amp == 0.0 && p.lean != 0.0)
                    .count()
                    >= 3;
                assert!(
                    pose || moving == 6,
                    "{} / {}: {moving} joints moving",
                    genre.name,
                    m.name
                );
            }
        }
    }

    #[test]
    fn the_five_dances_are_five_different_dances_and_each_goes_round() {
        use std::collections::BTreeSet;
        let names: BTreeSet<&str> = GENRES.iter().map(|g| g.name).collect();
        assert_eq!(names.len(), 6);
        // The five dances proper. (The sixth is for testing the arm, and is judged above.)
        for (index, genre) in GENRES.iter().enumerate().take(5) {
            let lap = lap_beats(genre);
            // The same moves come round again, lap after lap.
            for beats in [0.5, 7.25, lap * 0.5, lap - 0.3] {
                assert_eq!(pose(genre, beats).1, pose(genre, beats + lap).1);
                assert_eq!(pose(genre, beats).1, pose(genre, beats + 5.0 * lap).1);
            }
            // Most of its moves are ones no other dance has, mixed with a few they share.
            let mine: BTreeSet<&str> = genre.moves.iter().map(|m| m.name).collect();
            let others: BTreeSet<&str> = GENRES
                .iter()
                .enumerate()
                .filter(|(i, _)| *i != index)
                .flat_map(|(_, g)| g.moves.iter().map(|m| m.name))
                .collect();
            let own: Vec<&&str> = mine.difference(&others).collect();
            let shared: Vec<&&str> = mine.intersection(&others).collect();
            assert!(
                own.len() >= 8,
                "{} has plenty of moves of its own: {own:?}",
                genre.name
            );
            assert!(
                genre.moves.len() >= 12,
                "{} is a dozen moves long",
                genre.name
            );
            let seconds = lap * genre.beat * SLOW_ON_FIVE_VOLTS;
            println!(
                "{:8} {} moves, {} its own, {seconds:.0} s a lap",
                genre.name,
                genre.moves.len(),
                own.len()
            );
            assert!(
                seconds >= 50.0,
                "{} goes for {seconds:.0} s before it comes round",
                genre.name
            );
            assert!(
                !shared.is_empty(),
                "{} shares a move: {shared:?}",
                genre.name
            );
            // And it does not open the way another does.
            for (i, other) in GENRES.iter().enumerate() {
                if i != index {
                    assert_ne!(genre.moves[0].name, other.moves[0].name);
                }
            }
        }
        // Their tempos are their own.
        let tempos: BTreeSet<i32> = GENRES.iter().map(|g| (g.beat * 1000.0) as i32).collect();
        assert_eq!(tempos.len(), 6);
        assert_eq!(genre(99).name, GENRES[0].name);
    }
}
