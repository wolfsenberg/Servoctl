//! The arm as the operator set it up: which servos, in what order, called what, and each one's
//! calibration. Saved as JSON in the user's config directory so it survives restarts.
//!
//! The servo's own registers (`Homing_Offset`, `Min/Max_Position_Limit`) remain the source of truth
//! for its frame and travel; this file keeps a copy plus what the servo cannot hold: the joint's
//! name, whether its direction is reversed on screen, and whether it turns freely.

use crate::protocol::*;
use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

pub const DEFAULT_NAMES: [&str; 6] = [
    "shoulder_pan",
    "shoulder_lift",
    "elbow_flex",
    "wrist_flex",
    "wrist_roll",
    "gripper",
];

/// Limits are written this far inside each measured end, so a jog stops short rather than stalling.
pub const LIMIT_MARGIN_DEG: f32 = 2.0;

/// The folder that, found beside the program or one folder up, makes the program keep its
/// settings there and not on the computer (see `ArmConfig::carried`).
pub const CARRIED: &str = "servoctl-data";

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct ServoCal {
    pub id: u8,
    pub name: String,
    /// The `Homing_Offset` written at Set zero, as a signed count. Compared against the servo's
    /// register on connect: a mismatch means the servo was zeroed by something else.
    pub zero_offset: Option<i32>,
    /// Measured travel in the calibrated frame, counts. Also written into the servo's limit registers.
    pub min_counts: i32,
    pub max_counts: i32,
    /// The servo's positive direction is the joint's negative: readout and keys are flipped.
    pub inverted: bool,
    /// No stops: the limits are the whole turn and nothing is clamped.
    pub free_rotation: bool,
    pub calibrated: bool,
    /// Where this joint parks when the operator asks for Rest, in the servo's counts.
    pub rest_counts: Option<i32>,
    /// The reading that is this joint's 0°. Always the middle of the scale, except on a servo that
    /// does not apply an offset, where the zero has to be kept here.
    #[serde(default = "centre")]
    pub zero_counts: i32,
}

fn centre() -> i32 {
    CENTRE
}

/// About how far each joint of a standard SO-101 travels, in degrees, by its usual name (from the
/// arm's published model). A joint that measures much less than this was stopped by something else.
/// Nothing is assumed about a joint with another name, or about the wrist roll, which has no ends.
pub fn expected_travel_deg(name: &str) -> Option<f32> {
    match name {
        "shoulder_pan" => Some(220.0),
        "shoulder_lift" => Some(200.0),
        "elbow_flex" => Some(190.0),
        "wrist_flex" => Some(190.0),
        "gripper" => Some(100.0),
        _ => None,
    }
}

impl Default for ServoCal {
    fn default() -> Self {
        Self::new(0, "")
    }
}

impl ServoCal {
    pub fn new(id: u8, name: &str) -> Self {
        Self {
            id,
            name: name.to_string(),
            zero_offset: None,
            min_counts: 0,
            max_counts: POSITION_MAX,
            inverted: false,
            free_rotation: false,
            calibrated: false,
            rest_counts: None,
            zero_counts: CENTRE,
        }
    }

    /// Counts in the joint's sense: flipped for a reversed servo.
    pub fn degrees_of(&self, counts: i32) -> f32 {
        let d = counts_to_degrees(counts - self.zero_counts + CENTRE);
        if self.inverted {
            -d
        } else {
            d
        }
    }

    pub fn counts_of(&self, degrees: f32) -> i32 {
        degrees_to_counts(if self.inverted { -degrees } else { degrees }) + self.zero_counts
            - CENTRE
    }

    /// The travel in degrees, low to high, in the joint's sense.
    pub fn travel_degrees(&self) -> (f32, f32) {
        let a = self.degrees_of(self.min_counts);
        let b = self.degrees_of(self.max_counts);
        (a.min(b), a.max(b))
    }

    pub fn clamp_counts(&self, counts: i32) -> i32 {
        if self.free_rotation {
            counts.clamp(0, POSITION_MAX)
        } else {
            counts.clamp(self.min_counts, self.max_counts)
        }
    }
}

/// How the servos' own position loop is set. Written into each servo's own settings.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
pub enum Strength {
    /// Half the factory proportional gain. This is what LeRobot, the reference software for the
    /// SO-101, writes into this arm's servos "to avoid shakiness": the joints stop without ringing.
    /// A softer loop sags a little more under load (the hold trim takes that out) and answers more
    /// slowly, which is why it is a choice and not the default.
    Smooth,
    /// The factory settings: the servo's own position loop, and it backs off to 20 % after two
    /// seconds over 80 % load. Brisk; with stops planned on the servo's own ramp it has nothing to
    /// ring about.
    #[default]
    Normal,
    /// Factory gains with more damping, full torque, and the load-based back-off disabled so the
    /// arm never goes weak mid-move. No integral term: a version with one bounced and hunted on a
    /// real arm. The temperature (70 °C) and current protections stay.
    Strong,
}

/// The servo registers one strength setting writes (all EEPROM, written only when they differ).
pub struct StrengthProfile {
    pub p: u8,
    pub d: u8,
    pub i: u8,
    pub integral_limit: u8,
    pub min_start_torque: u8,
    pub overload_torque: u8,
    pub protect_torque: u8,
    pub protect_time: u8,
}

impl Strength {
    pub fn profile(self) -> StrengthProfile {
        match self {
            Strength::Smooth => StrengthProfile {
                p: 16,
                d: 32,
                i: 0,
                integral_limit: 0,
                min_start_torque: 16,
                overload_torque: 80,
                protect_torque: 20,
                protect_time: 200,
            },
            Strength::Normal => StrengthProfile {
                p: 32,
                d: 32,
                i: 0,
                integral_limit: 0,
                min_start_torque: 16,
                overload_torque: 80,
                protect_torque: 20,
                protect_time: 200,
            },
            Strength::Strong => StrengthProfile {
                p: 32,
                d: 48,
                i: 0,
                integral_limit: 0,
                min_start_torque: 16,
                overload_torque: 100,
                protect_torque: 50,
                protect_time: 250,
            },
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Strength::Smooth => "Smooth",
            Strength::Normal => "Factory",
            Strength::Strong => "Strong",
        }
    }
}

impl StrengthProfile {
    /// (register, value) pairs, one byte each.
    pub fn registers(&self) -> Vec<(u8, u8)> {
        vec![
            (REG_P_GAIN, self.p),
            (REG_D_GAIN, self.d),
            (REG_I_GAIN, self.i),
            (REG_MIN_START_TORQUE, self.min_start_torque),
            (REG_INTEGRAL_LIMIT, self.integral_limit),
            (REG_PROTECT_TORQUE, self.protect_torque),
            (REG_PROTECT_TIME, self.protect_time),
            (REG_OVERLOAD_TORQUE, self.overload_torque),
            // Not tuning but timing, the same in every setting: answer at once instead of after 0.5 ms.
            (REG_RETURN_DELAY, 0),
        ]
    }
}

/// How one leader joint drives one follower joint.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub enum PairMode {
    /// Copy the angle: the two joints have the same geometry (the five arm joints).
    Degrees,
    /// Scale the leader's measured travel onto the follower's (a trigger driving a jaw).
    Range,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct LeaderPair {
    pub leader: ServoCal,
    pub mode: PairMode,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
#[serde(default)]
pub struct LeaderConfig {
    /// A second serial port, or empty when the leader shares the follower's bus (with its own IDs).
    pub port: String,
    /// One entry per follower servo, in the same order.
    pub pairs: Vec<LeaderPair>,
}

/// Every field has a default, so a file from an older or newer version still loads.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct ArmConfig {
    pub name: String,
    pub servos: Vec<ServoCal>,
    pub leader: Option<LeaderConfig>,
    /// The last port that worked, tried first next time.
    pub last_port: String,
    /// Interface text size, 1.0 = normal. Remembered so an operator sets it once.
    pub ui_scale: f32,
    pub light_theme: bool,
    pub strength: Strength,
    /// Bumped when the tuning choices change, so a saved choice from before is not carried over.
    /// A file without it is from before there was one.
    #[serde(default)]
    pub strength_version: u8,
    /// A joint that settles short of where it was told to stand is nudged the rest of the way.
    pub precise_hold: bool,
    /// A servo that cuts out (power dip, overload protection) is held again by itself.
    pub auto_recover: bool,
    /// The two registers of the servo's own that hold back how fast it answers a goal (81 and 85)
    /// are set for the quickest answer, and every goal is streamed with no acceleration ramp.
    /// Experimental: what those registers do is measured by others, not published.
    pub fast_response: bool,
    /// The gripper gives up a long squeeze sooner, and at a lower current, as LeRobot sets it.
    /// Off as it comes. (Saved under a name of its own: 1.0.0-beta.26 had it on as it came, and
    /// a file from then is not taken to have chosen it.)
    #[serde(rename = "guard_gripper")]
    pub protect_gripper: bool,
    /// Which dance the Dance switch plays (an index into `dance::GENRES`).
    #[serde(default)]
    pub dance_genre: usize,
    /// The area the Spray switch paints, and how.
    #[serde(default)]
    pub spray: SprayConfig,
    /// A motor that has no calibration in it is calibrated by the arm itself when it is found,
    /// without being asked (see `plug`). On as it comes.
    #[serde(default = "yes")]
    pub auto_calibrate: bool,
    /// Operator mode: with a PIN set here, the window opens locked. Locked, it offers what an
    /// operator of the cell needs (the Spray switch, Stop, Rest, the meter, the tool by hand)
    /// and nothing that changes how the arm is set up. A convenience against slips, not a
    /// security measure: the PIN is kept as it is typed.
    #[serde(default)]
    pub operator_pin: String,
    /// Motors on the bus that the operator took off the arm: they are not put back by
    /// themselves when they are found again.
    #[serde(default)]
    pub left_out: Vec<u8>,
    /// The simulated LiDAR is on: it watches the cell round the arm and holds the arm while
    /// anyone or anything is inside its reach (see `lidar`). Off as it comes.
    #[serde(default)]
    pub lidar: bool,
    /// How far from the arm's base the LiDAR's danger zone goes (metres), when it is set by
    /// hand in the LiDAR tab. Nought: as far as the standard works it out for the arm.
    #[serde(default)]
    pub lidar_zone_m: f32,
}

fn yes() -> bool {
    true
}

/// Spray mode: the object that is painted, and how.
///
/// (Strokes and speed are saved under names of their own, so that what an earlier version saved
/// for them, when they meant something else and were smaller, is not taken for a choice made in
/// this one.)
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct SprayConfig {
    /// How many strokes it makes across the front of the object, and then as many again up and
    /// down. (Its narrow sides get as many as their width calls for at the same spacing.)
    #[serde(rename = "lines")]
    pub strokes: usize,
    /// The object: a board hung in front of the arm, so wide, so tall and so thick (centimetres).
    pub wide_cm: f32,
    pub tall_cm: f32,
    pub thick_cm: f32,
    /// Which version's object these measurements were saved for (none: before there was one).
    /// The object as it comes was changed once, and what an earlier version saved as its own
    /// default is not taken for a choice.
    #[serde(default = "no_object_yet")]
    pub object_version: u8,
    /// How long the object takes to turn a quarter of the way round (seconds): the arm stands
    /// clear and waits that long between two faces.
    pub turn_s: f32,
    /// The object is turned by hand: the arm stands clear and waits until it is told the object
    /// has been turned (Spray tab, "Turn object").
    pub turn_by_hand: bool,
    /// Which way round it turns, seen from above.
    pub turn_clockwise: bool,
    /// How long the conveyor takes to carry a finished object out and the next one in
    /// (seconds): the arm rests and waits that long between two objects.
    pub line_s: f32,
    /// The arm has been shown where the object really hangs: its middle so far out from the
    /// base's axis and its foot so high above the arm's foot (centimetres). Otherwise the
    /// program hangs it where the arm reaches best.
    pub placed: bool,
    pub out_cm: f32,
    pub foot_cm: f32,
    /// How fast a stroke goes: 0 slow, 1 medium, 2 fast.
    #[serde(rename = "pace")]
    pub speed: usize,
    /// How many objects it paints (a loop each: rest, the four faces of the object, rest, and
    /// the conveyor bringing the next) before it stops by itself; 0 for until it is switched off.
    pub coats: u32,
    /// This arm's base counts up to the left, not to the right.
    pub swap_sides: bool,
    /// This arm's shoulder, elbow and wrist count the other way from what the rest pose says.
    pub swap_updown: bool,
    /// Which way the base faces the object, as its card shows it: half way between these two.
    /// (They were the two ends of the base's swing when the arm went round the object; the app
    /// now sets both to the one angle.)
    pub pan_from: f32,
    pub pan_to: f32,
    /// Where the wrist's roll is turned to while the left side is painted, and the right; and
    /// where the gripper is when it is open: degrees, as the joints' cards show them.
    pub roll_left: f32,
    pub roll_right: f32,
    pub grip_open: f32,
    /// While it follows a stroke, each goal goes out with the speed the joint is going at, so the
    /// servo runs to it at that speed instead of jumping at it: a ramp between two goals where
    /// there was a step.
    pub glide: bool,
    /// It was switched on by hand. (It used to be on as the program came, and on the arm this
    /// was written for the servos fell behind with it in every session, until the program
    /// gave it up for that session. So it now comes switched off, and a setting saved with it
    /// on is taken to be the old default unless this says it was asked for.)
    #[serde(default)]
    pub glide_asked: bool,
    /// Each loop learns from the one before where the tool was off its mark, and asks for that
    /// much more (or less) of each joint there the next time round.
    pub learn: bool,
    /// What the meter finds bare on a face when its strokes are done is gone over by the arm
    /// itself before it leaves that face (see `touch.rs`). On as it comes.
    #[serde(default = "yes")]
    pub touch_up: bool,
    /// The motor that turns the object, if the cell has one on the arm's bus: a joint of the
    /// arm beyond its sixth, by its servo ID. It is turned a quarter of a turn with every
    /// quarter turn of the object.
    #[serde(default)]
    pub turntable: Option<u8>,
    /// The share of its pace this arm was last found to keep up with while spraying (on the
    /// strokes across, the strokes up and down, and the moves between), with the pace it was
    /// set to and the supply its servos read then: where the next spray starts from, if
    /// neither has changed.
    #[serde(default)]
    pub kept: Option<(usize, f32, [f32; 3])>,
    /// Two coats, crossed: strokes across a face and then strokes up and down it, with the tool
    /// held close and the gripper opened and shut with the arm standing (the loop as it was up
    /// to beta.51). Off, a face gets one coat of as few strokes as cover it, the tool held as
    /// far off as makes its spray as wide as the strokes are apart, and the gripper opens and
    /// shuts on the way to the face and away from it (see `spray::standoff_of`).
    #[serde(default)]
    pub cross: bool,
    /// What the arm has learnt of itself while spraying this object at this pace (see
    /// `spray::BIAS_`, `UNSTICK_` and the leads): what each of its four joints is told beyond
    /// where it is to go, what it takes to set each going, and how long each runs behind.
    /// Kept so that the first object of a day is painted as well as the last of the day
    /// before; with the pace and the object's width and height it was learnt on.
    #[serde(default)]
    pub learnt: Option<Learnt>,
}

/// (See `SprayConfig::learnt`.)
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq)]
pub struct Learnt {
    pub speed: usize,
    pub wide_cm: f32,
    pub tall_cm: f32,
    pub bias: [[[f32; 2]; 4]; 2],
    pub broke: [[f32; 2]; 4],
    pub lead: [f32; 4],
}

thread_local! {
    static DRY: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// On a thread that runs the arm's twin (see `spray::forecast`) nothing is written anywhere:
/// not the settings, not the log, not what is learnt, not the production record.
pub fn set_dry(on: bool) {
    DRY.with(|d| d.set(on));
}

pub fn dry() -> bool {
    DRY.with(|d| d.get())
}

/// Nothing is to be written to disk here: in a test, or on a twin's thread.
pub fn quiet() -> bool {
    cfg!(test) || dry()
}

impl Default for SprayConfig {
    fn default() -> Self {
        Self {
            strokes: OBJECT_STROKES,
            wide_cm: OBJECT_CM.0,
            tall_cm: OBJECT_CM.1,
            thick_cm: OBJECT_CM.2,
            object_version: OBJECT_VERSION,
            turn_s: TURN_COMES_S,
            turn_by_hand: false,
            turn_clockwise: true,
            line_s: LINE_COMES_S,
            placed: false,
            out_cm: 37.5,
            foot_cm: 8.0,
            speed: 1,
            coats: 0,
            swap_sides: false,
            swap_updown: false,
            pan_from: -35.5,
            pan_to: 40.0,
            glide: false,
            glide_asked: false,
            learn: true,
            touch_up: true,
            turntable: None,
            kept: None,
            learnt: None,
            // (The tests of the loop were written round two coats, crossed; the loop of one
            // coat has tests of its own.)
            cross: cfg!(test),
            roll_left: 70.8,
            roll_right: -122.9,
            grip_open: 46.0,
        }
    }
}

/// The object as it comes: a panel wide enough for the arm to sweep across (centimetres wide,
/// tall and thick), as tall as an SO-101 can paint. (It was a slim one, 5 cm wide: the strokes
/// across it were over in a fraction of a second each, and the arm shook its way down it.)
pub const OBJECT_CM: (f32, f32, f32) = (12.0, 21.0, 1.2);
/// The object version 4 came with for a day: 20 cm wide. The booth is built round the object,
/// and round that one it outgrew the hall and the factory floor it stands in: the pictures of
/// both were spoilt. Version 5 puts back the object the cell was drawn for.
pub const OBJECT_WIDE_CM: (f32, f32, f32) = (20.0, 19.0, 1.2);
/// How long a quarter turn of the object and the conveyor's move take, as they come (seconds).
/// They came as 3 and 10: with no turntable and no conveyor on the arm's bus those are seconds
/// the arm stands still for, 22 of every 46 on the arm this was written for.
pub const TURN_COMES_S: f32 = if cfg!(test) { TURN_WAS_S } else { 1.5 };
pub const LINE_COMES_S: f32 = if cfg!(test) { LINE_WAS_S } else { 4.0 };
pub const TURN_WAS_S: f32 = 3.0;
pub const LINE_WAS_S: f32 = 10.0;
/// And the strokes it gets as it comes: three across each wide face, one coat, the tool held
/// 18 cm off so that its spray is as wide as they are apart: a face in under five seconds.
/// (Up to beta.51, and in the tests of that loop: eight each way, crossed, 2.6 cm apart.)
pub const OBJECT_STROKES: usize = if cfg!(test) { 8 } else { 3 };
/// An object saved before this version (the board of 9 by 18 cm that came first, the panel of
/// 5 by 21 after it) is replaced by the one that comes now; and strokes saved before the loop
/// of one coat (version 3) by the strokes that come with that.
/// Version 4: shorter waits for the turn and the conveyor, in place of the ones version 3 came
/// with (only where those were left as they came: what was set by hand is kept). Version 5:
/// the object version 4 came with is put back to the one the cell is drawn for.
pub const OBJECT_VERSION: u8 = 5;

fn no_object_yet() -> u8 {
    0
}

/// A choice saved before this version is replaced by the default (Factory), unless it was Strong
/// chosen in the version just before.
pub const STRENGTH_VERSION: u8 = 4;

impl Default for ArmConfig {
    fn default() -> Self {
        Self {
            name: "SO-101".into(),
            servos: Vec::new(),
            leader: None,
            last_port: String::new(),
            ui_scale: 1.0,
            light_theme: false,
            strength: Strength::Normal,
            strength_version: STRENGTH_VERSION,
            precise_hold: true,
            auto_recover: true,
            fast_response: false,
            protect_gripper: false,
            dance_genre: 0,
            spray: SprayConfig::default(),
            auto_calibrate: true,
            operator_pin: String::new(),
            left_out: Vec::new(),
            lidar: false,
            lidar_zone_m: 0.0,
        }
    }
}

impl ArmConfig {
    /// Where every joint is at rest: the pose saved for it, or its zero if it has none.
    pub fn rest_targets(&self) -> Vec<(u8, i32)> {
        self.servos
            .iter()
            .filter_map(|cal| match cal.rest_counts {
                Some(r) => Some((cal.id, cal.clamp_counts(r))),
                None if cal.calibrated => Some((cal.id, cal.clamp_counts(cal.zero_counts))),
                None => None,
            })
            .collect()
    }

    pub fn path() -> PathBuf {
        Self::folder().join("arm.json")
    }

    /// Where the settings, the log and the recordings are kept: with the program if it
    /// carries a `servoctl-data` folder (see `carried`), otherwise in this computer's own
    /// place for such things (`~/.config/servoctl`, `%APPDATA%\servoctl`).
    pub fn folder() -> PathBuf {
        let program = std::env::current_exe().ok();
        Self::carried(program.as_deref()).unwrap_or_else(|| {
            dirs::config_dir()
                .unwrap_or_else(|| PathBuf::from("."))
                .join("servoctl")
        })
    }

    /// The program taken from computer to computer on a stick: a folder called
    /// `servoctl-data` beside the program, or one folder up (so that `windows\servoctl.exe`
    /// and `linux/servoctl` of the same download share one), is where everything is kept
    /// instead. The arm's calibration then goes wherever the program goes, and nothing is
    /// left behind on the computer. No such folder: `None`, and nothing changes.
    pub fn carried(program: Option<&std::path::Path>) -> Option<PathBuf> {
        let beside = program?.parent()?;
        [Some(beside), beside.parent()]
            .into_iter()
            .flatten()
            .map(|folder| folder.join(CARRIED))
            .find(|folder| folder.is_dir())
    }

    /// Whether the settings are carried with the program (for saying so).
    pub fn is_carried() -> bool {
        Self::carried(std::env::current_exe().ok().as_deref()).is_some()
    }

    /// A file that does not parse is set aside as `arm.json.broken` rather than silently replaced,
    /// so a calibration is never lost to a half-written file or a stray edit.
    pub fn load() -> Self {
        let path = Self::path();
        match std::fs::read_to_string(&path) {
            Ok(text) => match serde_json::from_str::<Self>(&text) {
                Ok(config) => config.sanitised(),
                Err(e) => {
                    let broken = path.with_extension("json.broken");
                    log::warn!(
                        "{} could not be read ({e}); moved to {}",
                        path.display(),
                        broken.display()
                    );
                    let _ = std::fs::rename(&path, &broken);
                    Self::default()
                }
            },
            Err(_) => Self::default(),
        }
    }

    /// Nothing in the file can make a joint unsafe: limits are kept in range and in order.
    fn sanitised(mut self) -> Self {
        for s in &mut self.servos {
            s.min_counts = s.min_counts.clamp(0, POSITION_MAX);
            s.max_counts = s.max_counts.clamp(0, POSITION_MAX);
            if s.min_counts > s.max_counts {
                std::mem::swap(&mut s.min_counts, &mut s.max_counts);
            }
            if s.min_counts == s.max_counts {
                s.min_counts = 0;
                s.max_counts = POSITION_MAX;
                s.calibrated = false;
            }
        }
        self.ui_scale = if self.ui_scale.is_finite() {
            self.ui_scale.clamp(0.5, 2.0)
        } else {
            1.0
        };
        if self.strength_version < STRENGTH_VERSION {
            // Smooth was the default for one version and made the arm answer slowly; before that the
            // choices meant other settings altogether. Only a Strong picked in that last version is kept.
            if !(self.strength_version == 3 && self.strength == Strength::Strong) {
                self.strength = Strength::Normal;
            }
            self.strength_version = STRENGTH_VERSION;
        }
        if !self.spray.glide_asked {
            self.spray.glide = false;
        }
        if self.spray.object_version < OBJECT_VERSION {
            if self.spray.object_version < 2 {
                (self.spray.wide_cm, self.spray.tall_cm, self.spray.thick_cm) = OBJECT_CM;
            }
            if self.spray.object_version < 3 {
                self.spray.strokes = OBJECT_STROKES;
                self.spray.cross = false;
            }
            // (Version 4: the waits left as version 3 came are what comes now. Version 5: the
            // object version 4 came with is the cell's own again.)
            let s = &mut self.spray;
            if (s.wide_cm, s.tall_cm, s.thick_cm) == OBJECT_WIDE_CM {
                (s.wide_cm, s.tall_cm, s.thick_cm) = OBJECT_CM;
            }
            if s.turn_s == TURN_WAS_S {
                s.turn_s = TURN_COMES_S;
            }
            if s.line_s == LINE_WAS_S {
                s.line_s = LINE_COMES_S;
            }
            self.spray.object_version = OBJECT_VERSION;
        }
        self
    }

    /// Written to a temporary file first and renamed into place, so a crash or a power cut mid-write
    /// leaves the previous file intact rather than an empty one.
    pub fn save(&self) -> Result<()> {
        // The tests run many arms at once and must neither fight over the file nor touch a real one.
        if quiet() {
            return Ok(());
        }
        let path = Self::path();
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir).with_context(|| format!("creating {}", dir.display()))?;
        }
        let text = serde_json::to_string_pretty(self)?;
        let tmp = path.with_extension("json.tmp");
        std::fs::write(&tmp, text).with_context(|| format!("writing {}", tmp.display()))?;
        std::fs::rename(&tmp, &path).with_context(|| format!("replacing {}", path.display()))?;
        Ok(())
    }

    pub fn ids(&self) -> Vec<u8> {
        self.servos.iter().map(|s| s.id).collect()
    }

    pub fn find(&self, id: u8) -> Option<&ServoCal> {
        self.servos.iter().find(|s| s.id == id)
    }

    pub fn find_mut(&mut self, id: u8) -> Option<&mut ServoCal> {
        self.servos.iter_mut().find(|s| s.id == id)
    }

    /// Add a scanned servo the arm does not have yet, named by its position in the arm.
    pub fn add_servo(&mut self, id: u8) {
        if self.find(id).is_some() {
            return;
        }
        self.left_out.retain(|left| *left != id);
        let name = DEFAULT_NAMES
            .get(self.servos.len())
            .map(|s| s.to_string())
            .unwrap_or_else(|| format!("servo_{id}"));
        self.servos.push(ServoCal::new(id, &name));
        if let Some(leader) = &mut self.leader {
            while leader.pairs.len() < self.servos.len() {
                let idx = leader.pairs.len();
                let mode = if self.servos[idx].name == "gripper" {
                    PairMode::Range
                } else {
                    PairMode::Degrees
                };
                leader.pairs.push(LeaderPair {
                    leader: ServoCal::new(0, &self.servos[idx].name),
                    mode,
                });
            }
        }
    }

    pub fn remove_servo(&mut self, id: u8) {
        if let Some(i) = self.servos.iter().position(|s| s.id == id) {
            self.servos.remove(i);
            if !self.left_out.contains(&id) {
                self.left_out.push(id);
            }
            if let Some(leader) = &mut self.leader {
                if i < leader.pairs.len() {
                    leader.pairs.remove(i);
                }
            }
        }
    }

    pub fn ensure_leader(&mut self) -> &mut LeaderConfig {
        if self.leader.is_none() {
            let pairs = self
                .servos
                .iter()
                .map(|s| LeaderPair {
                    leader: ServoCal::new(0, &s.name),
                    mode: if s.name == "gripper" {
                        PairMode::Range
                    } else {
                        PairMode::Degrees
                    },
                })
                .collect();
            self.leader = Some(LeaderConfig {
                port: String::new(),
                pairs,
            });
        }
        self.leader.as_mut().unwrap()
    }
}

/// The follower goal, in counts, for one leader reading.
pub fn map_pair(leader: &ServoCal, follower: &ServoCal, mode: PairMode, leader_counts: i32) -> i32 {
    match mode {
        PairMode::Degrees => {
            follower.clamp_counts(follower.counts_of(leader.degrees_of(leader_counts)))
        }
        PairMode::Range => {
            let (l_lo, l_hi) = leader.travel_degrees();
            let (f_lo, f_hi) = follower.travel_degrees();
            let span = (l_hi - l_lo).max(1e-3);
            let t = ((leader.degrees_of(leader_counts) - l_lo) / span).clamp(0.0, 1.0);
            follower.clamp_counts(follower.counts_of(f_lo + t * (f_hi - f_lo)))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_damaged_file_cannot_make_a_joint_unsafe() {
        let mut config = ArmConfig::default();
        config.add_servo(1);
        config.add_servo(2);
        {
            let a = config.find_mut(1).unwrap();
            a.min_counts = 3000;
            a.max_counts = 1000; // the wrong way round
            a.calibrated = true;
            let b = config.find_mut(2).unwrap();
            b.min_counts = 9999; // out of range, and equal after clamping
            b.max_counts = 9999;
            b.calibrated = true;
        }
        config.ui_scale = f32::NAN;
        let fixed = config.sanitised();
        let a = fixed.find(1).unwrap();
        assert_eq!((a.min_counts, a.max_counts), (1000, 3000));
        let b = fixed.find(2).unwrap();
        assert!(!b.calibrated);
        assert_eq!((b.min_counts, b.max_counts), (0, POSITION_MAX));
        assert_eq!(fixed.ui_scale, 1.0);
    }

    #[test]
    fn a_data_folder_beside_the_program_or_one_up_is_where_the_settings_go() {
        let root = std::env::temp_dir().join(format!("servoctl-carried-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("windows")).unwrap();
        std::fs::create_dir_all(root.join("linux")).unwrap();
        let (exe, bin) = (
            root.join("windows").join("servoctl.exe"),
            root.join("linux").join("servoctl"),
        );
        // No such folder: the computer's own place, as always.
        assert_eq!(ArmConfig::carried(Some(&exe)), None);
        assert_eq!(ArmConfig::carried(None), None);
        // One folder up: both programs of one download share it.
        std::fs::create_dir_all(root.join(CARRIED)).unwrap();
        assert_eq!(ArmConfig::carried(Some(&exe)), Some(root.join(CARRIED)));
        assert_eq!(ArmConfig::carried(Some(&bin)), Some(root.join(CARRIED)));
        // Beside the program comes first.
        std::fs::create_dir_all(root.join("windows").join(CARRIED)).unwrap();
        assert_eq!(
            ArmConfig::carried(Some(&exe)),
            Some(root.join("windows").join(CARRIED))
        );
        assert_eq!(ArmConfig::carried(Some(&bin)), Some(root.join(CARRIED)));
        // A file of that name is not a folder.
        std::fs::remove_dir_all(root.join(CARRIED)).unwrap();
        std::fs::write(root.join(CARRIED), "not a folder").unwrap();
        assert_eq!(ArmConfig::carried(Some(&bin)), None);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn the_waits_left_as_they_came_are_shortened_and_the_wide_object_of_a_day_is_put_back() {
        // Saved by version 3 as it came: the turn and the conveyor become what comes now; the
        // object and the strokes it chose stay.
        let text = format!(
            r#"{{"name":"x","servos":[],"spray":{{"lines":5,"wide_cm":12.0,"tall_cm":21.0,"thick_cm":1.2,"turn_s":{TURN_WAS_S},"line_s":{LINE_WAS_S},"object_version":3}}}}"#
        );
        let s = serde_json::from_str::<ArmConfig>(&text).unwrap().sanitised().spray;
        assert_eq!((s.wide_cm, s.tall_cm, s.thick_cm), OBJECT_CM);
        assert_eq!((s.turn_s, s.line_s, s.strokes, s.object_version), (TURN_COMES_S, LINE_COMES_S, 5, OBJECT_VERSION));
        // Saved by version 4 as it came (the wide object): the cell's own object again.
        let text = r#"{"name":"x","servos":[],"spray":{"lines":3,"wide_cm":20.0,"tall_cm":19.0,"thick_cm":1.2,"turn_s":1.5,"line_s":4.0,"object_version":4}}"#;
        let s = serde_json::from_str::<ArmConfig>(text).unwrap().sanitised().spray;
        assert_eq!((s.wide_cm, s.tall_cm, s.thick_cm, s.turn_s, s.line_s), (12.0, 21.0, 1.2, 1.5, 4.0));
        // Set by hand: kept.
        let text = r#"{"name":"x","servos":[],"spray":{"lines":3,"wide_cm":9.0,"tall_cm":15.0,"thick_cm":2.0,"turn_s":6.0,"line_s":20.0,"object_version":3}}"#;
        let s = serde_json::from_str::<ArmConfig>(text).unwrap().sanitised().spray;
        assert_eq!((s.wide_cm, s.tall_cm, s.thick_cm, s.turn_s, s.line_s), (9.0, 15.0, 2.0, 6.0, 20.0));
    }

    #[test]
    fn the_board_an_earlier_version_saved_is_replaced_by_the_panel_once() {
        // Saved by the version that hung a board 9 by 18 cm (no version with it), and by one
        // before there was an object at all: the panel that comes now.
        for text in [
            r#"{"name":"x","servos":[],"spray":{"lines":16,"wide_cm":9.0,"tall_cm":18.0,"thick_cm":1.2,"turn_s":5.0}}"#,
            r#"{"name":"x","servos":[],"spray":{"lines":16,"reach":2}}"#,
            r#"{"name":"x","servos":[]}"#,
        ] {
            let config: ArmConfig = serde_json::from_str(text).unwrap();
            let fixed = config.sanitised();
            let s = &fixed.spray;
            assert_eq!((s.wide_cm, s.tall_cm, s.thick_cm), OBJECT_CM, "{text}");
            assert_eq!(s.object_version, OBJECT_VERSION);
        }
        // What is set from this version on is kept, and so is everything else that was saved.
        let kept: ArmConfig = serde_json::from_str(
            r#"{"name":"x","servos":[],"spray":{"lines":16,"wide_cm":12.0,"tall_cm":15.0,"thick_cm":3.0,"turn_s":5.0,"object_version":2}}"#,
        )
        .unwrap();
        let s = kept.sanitised().spray;
        assert_eq!((s.wide_cm, s.tall_cm, s.thick_cm), (12.0, 15.0, 3.0));
        let old: ArmConfig = serde_json::from_str(
            r#"{"name":"x","servos":[],"spray":{"lines":16,"wide_cm":9.0,"turn_s":5.0}}"#,
        )
        .unwrap();
        let s = old.sanitised().spray;
        // (The strokes go with the object: the one that comes now comes with its own.)
        assert_eq!((s.strokes, s.turn_s), (OBJECT_STROKES, 5.0));
    }

    #[test]
    fn the_withdrawn_strength_profile_is_not_carried_over() {
        // Saved by a build that had no version at all, by an old one, and by the one that defaulted to Smooth.
        for text in [
            r#"{"name":"x","servos":[],"strength":"Strong"}"#,
            r#"{"name":"x","servos":[],"strength":"Strong","strength_version":2}"#,
            r#"{"name":"x","servos":[],"strength":"Smooth","strength_version":3}"#,
        ] {
            let config: ArmConfig = serde_json::from_str(text).unwrap();
            let fixed = config.sanitised();
            assert_eq!(fixed.strength, Strength::Normal, "{text}");
            assert_eq!(fixed.strength_version, STRENGTH_VERSION);
        }
        for kept in [
            r#"{"name":"x","servos":[],"strength":"Strong","strength_version":3}"#,
            r#"{"name":"x","servos":[],"strength":"Smooth","strength_version":4}"#,
        ] {
            let config: ArmConfig = serde_json::from_str(kept).unwrap();
            assert_ne!(config.sanitised().strength, Strength::Normal, "{kept}");
        }
        assert!(ArmConfig::default().precise_hold);
    }

    #[test]
    fn an_older_file_with_missing_fields_still_loads() {
        let text = r#"{"name":"old","servos":[{"id":3,"name":"elbow"}]}"#;
        let config: ArmConfig = serde_json::from_str(text).unwrap();
        assert_eq!(config.servos[0].id, 3);
        assert_eq!(config.servos[0].max_counts, POSITION_MAX);
        assert_eq!(config.ui_scale, 1.0);
    }

    #[test]
    fn inverted_servo_flips_degrees_and_counts() {
        let mut cal = ServoCal::new(1, "x");
        cal.inverted = true;
        assert!((cal.degrees_of(2048 + 114) + 10.02).abs() < 0.05);
        assert_eq!(cal.counts_of(-10.02), 2048 + 114);
    }

    #[test]
    fn range_pair_scales_a_trigger_onto_a_jaw() {
        let mut leader = ServoCal::new(1, "trigger");
        leader.min_counts = degrees_to_counts(0.0);
        leader.max_counts = degrees_to_counts(45.0);
        let mut follower = ServoCal::new(6, "gripper");
        follower.min_counts = degrees_to_counts(-10.0);
        follower.max_counts = degrees_to_counts(100.0);
        let half = map_pair(&leader, &follower, PairMode::Range, degrees_to_counts(22.5));
        assert!((counts_to_degrees(half) - 45.0).abs() < 0.2);
        let past = map_pair(&leader, &follower, PairMode::Range, degrees_to_counts(80.0));
        assert_eq!(past, follower.max_counts);
    }

    #[test]
    fn degrees_pair_copies_and_clamps() {
        let leader = ServoCal::new(1, "pan");
        let mut follower = ServoCal::new(1, "pan");
        follower.min_counts = degrees_to_counts(-30.0);
        follower.max_counts = degrees_to_counts(30.0);
        assert_eq!(
            map_pair(
                &leader,
                &follower,
                PairMode::Degrees,
                degrees_to_counts(10.0)
            ),
            degrees_to_counts(10.0)
        );
        assert_eq!(
            map_pair(
                &leader,
                &follower,
                PairMode::Degrees,
                degrees_to_counts(50.0)
            ),
            follower.max_counts
        );
    }
}
