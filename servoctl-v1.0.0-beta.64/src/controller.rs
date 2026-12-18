//! The control thread: owns the serial port, runs at 100 Hz, and is the only thing that talks to the servos.
//!
//! One loop, one tick, always in this order:
//!
//! 1. read every servo's status in one sync read;
//! 2. decide what each joint should be doing (keys, a pose, a dance, a calibration, the leader arm);
//! 3. advance each joint's setpoint by one small step (`motion::Axis`) and send all the goals in one
//!    sync write.
//!
//! The path of every joint is planned here and streamed to the servos, which only follow it. Nothing
//! depends on the servo's own speed and acceleration planner. The setpoint is never allowed more than
//! a few degrees ahead of where the joint really is, so a joint that cannot keep up does not run on
//! when it is let go, and a joint that is blocked is noticed.
//!
//! Time inside the loop is `self.t`, advanced by each tick's `dt`: on the arm that is real time, in
//! the tests it is whatever the test says, so the same code is tested in milliseconds.

use crate::arm::*;
use crate::bus::*;
use crate::calib::write_settings;
use crate::motion::*;
use crate::protocol::*;
use crate::sim::SimBus;
use anyhow::{anyhow, bail, Result};
use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::mpsc::{Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

pub const TICK: Duration = Duration::from_millis(10);
pub const TICK_S: f32 = 0.01;
/// Jog speeds in degrees per second: slow, medium, fast. On a 5 V supply the servos top out a little
/// under 200 °/s; asked for more, a joint simply goes as fast as it can.
pub const SPEEDS_DEG_S: [f32; 3] = [30.0, 120.0, 240.0];
/// Shift held: this share of the chosen speed.
pub const FINE_FACTOR: f32 = 0.25;
/// How quickly a setpoint picks up and loses speed, degrees/s². 120 °/s is reached in 60 ms.
pub const ACCEL_DEG_S2: f32 = 2000.0;
/// The furthest a setpoint may be ahead of its joint, degrees.
pub const LEAD_DEG: f32 = 8.0;
/// A joint is standing still while its reading stays within this many counts.
pub const STILL_BAND: i32 = 2;
/// Hold trim: a standing joint that is short of where it should be has its goal moved, slowly, until
/// it is there. The servo's own loop is proportional and settles short under load; this closes the gap.
pub const TRIM_AFTER_S: f64 = 0.15;
/// The gripper, protected: a lower protection current and an earlier overload trip (LeRobot's
/// settings for this arm's gripper).
pub const GRIPPER_CURRENT: u16 = 250;
pub const GRIPPER_OVERLOAD: u8 = 25;
/// The fastest the tip of the tool is taken anywhere by a move the program makes by itself (to
/// rest, home, back to a pass, to a place), in metres a second: the speed industrial robots keep to
/// when people may be near. Strokes keep their own pace, and keys their own speed.
pub const AUTO_TOOL_M_S: f32 = 0.25;
/// On a controlled stop (the LiDAR's), how much of a joint's speed it is let run on by before
/// it is held: half the time the arm is given to come to a stand (`lidar::ARM_STOP_S`), which
/// is how far a joint goes while it loses its speed evenly over that time.
pub const COAST_S: f32 = 0.05;
/// A goal that glides goes out with the speed of its setpoint times this, plus this many counts
/// a second: enough to be there before the next goal comes, a hundredth of a second later.
pub const GLIDE_SPARE: f32 = 1.25;
pub const GLIDE_LEAST: f32 = 40.0;
/// A joint that is behind its setpoint is not held to its setpoint's speed, or it could never
/// catch up (least of all when the plan has slowed down to wait for it): what it is further
/// behind than `GLIDE_BEHIND_DEG` it is given this many times a second on top (so a joint
/// five degrees further behind may go forty degrees a second faster).
pub const GLIDE_BEHIND_DEG: f32 = 2.0;
pub const GLIDE_CATCH_UP: f32 = 8.0;
pub const TRIM_GAIN: f32 = 4.0;
pub const TRIM_MAX_DEG: f32 = 4.0;
pub const TRIM_REACH_DEG: f32 = 5.0;
/// A standing joint given all the trim there is and still this far short of where it should
/// stand, for `PUSH_GIVE_UP_S`, is not getting there: it rests on something, or the arm is too
/// heavy for it there. It is held where it is, without pushing: a servo held short of its goal
/// pushes for as long as it is held, and heats up (the real arm's shoulder, left so at rest for
/// half an hour with the program closed, read 57 °C and cut out on the next spray).
pub const PUSH_SHORT_DEG: f32 = 0.3;
pub const PUSH_GIVE_UP_S: f64 = 2.0;
/// A joint that ends a Rest further than this from its rest pose is held where it stopped.
pub const REST_GIVE_DEG: f32 = 1.5;
/// A goal that has not changed is sent again this often, so a servo that restarted is back on it.
pub const REFRESH_S: f64 = 0.25;
/// A joint asked to move that has stood still this long is looked at.
pub const STUCK_AFTER_S: f64 = 0.8;
/// Rest moves at least this fast, whatever the jog speed.
pub const REST_MIN_DEG_S: f32 = 120.0;
/// A dancing joint that is held back and has not moved for this long has met something. Short:
/// it is pushing with all it has meanwhile.
pub const DANCE_STUCK_AFTER_S: f64 = 0.4;
/// How fast the arm goes back to rest by itself after something has gone wrong: unhurried.
pub const FAULT_REST_DEG_S: f32 = 60.0;
/// A sweep smaller than this is not a travel.
pub const MIN_SWEEP_DEG: f32 = 10.0;
/// A joint with ends measured as travelling more than this beyond what a joint of its kind has
/// had its reading go round the end of the scale on the way.
pub const WRAP_SLACK_DEG: f32 = 45.0;
pub const RECOVERIES_PER_MINUTE: usize = 3;
pub const EXAM_SWING_DEG: f32 = 3.0;
pub const IDENTIFY_SWING_DEG: f32 = 9.0;
pub const LOG_LINES: usize = 200;
/// Held keys, a dance and a self-calibration go on only while the window keeps saying it is there.
pub const KEYS_WATCHDOG_S: f64 = 0.3;
pub const RESYNC_TICKS: u32 = 50;
pub const HOT_C: u8 = 60;
/// How long a joint's card goes on saying Moving after it was last driven (seconds): a joint
/// between two strokes of the spray, or two moves of a dance, is still on the move.
pub const MOVING_HOLD_S: f64 = 0.5;
/// Over how long the load on a card is steadied (seconds).
pub const LOAD_SHOWN_S: f32 = 0.3;
/// Below this the servo supply is sagging. A stock SO-101 runs its "7.4 V" servos from 5 V and reads
/// about 5.1 V, which is normal; 12 V arms read about 12.
pub const LOW_VOLTAGE: f32 = 4.5;
/// How far from the centre a servo may read after being zeroed.
pub const ZERO_TOLERANCE: i32 = 8;

pub fn deg(counts: f32) -> f32 {
    counts * DEG_PER_COUNT
}
pub fn counts(degrees: f32) -> f32 {
    degrees / DEG_PER_COUNT
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Keyboard,
    Teleop,
}

#[derive(Debug, Clone)]
#[allow(dead_code)]
pub enum Command {
    Connect {
        port: Option<String>,
    },
    Disconnect,
    /// Linux: install a udev rule and add the user to `dialout` through `pkexec`, then reconnect.
    FixAccess,
    /// A line for the status bar from a helper thread (text, is_problem).
    Note(String, bool),
    /// Sent by the window every frame while a key is held or the arm is moving by itself.
    KeysAlive,
    /// How long the window takes between two frames (seconds), when that changes.
    WindowPace(f32),
    Scan,
    SetConfig(ArmConfig),
    /// -1, 0 or +1 for one servo, in the joint's sense.
    Jog {
        id: u8,
        direction: i8,
    },
    SetSpeed(usize),
    SetFine(bool),
    /// Hold-to-move to the zero of every calibrated joint.
    Home(bool),
    /// One click: every joint goes to its rest pose, together.
    GoRest,
    SaveRestPose,
    /// The dance switch: on, it dances until it is switched off; off, it goes back to rest.
    Dance(bool),
    /// The spray switch: on, the area that was shown is painted; off, back to rest.
    Spray(bool),
    /// While it follows a stroke, send each goal with the speed the joint is going at.
    SprayGlide(bool),
    /// Each loop of the spray learns from the one before.
    SprayLearn(bool),
    /// What is left bare on a face is gone over by the arm itself.
    SprayTouchUp(bool),
    /// One coat (false) or two, crossed (true): see `SprayConfig::cross`.
    SprayCross(bool),
    /// Ask the arm's twin what it makes of the object as it is set; and its answer.
    SprayForecast,
    Forecast(Box<spray::Forecast>),
    /// Forget what the arm has learnt of its roads and of its joints (see `spray::KeptRoad`).
    SprayForget,
    /// Which joint beyond the sixth turns the object (its servo ID), if any.
    SprayTurntable(Option<u8>),
    /// Write every tick of this session to a file, or stop.
    Record(bool),
    /// Write the calibration out in LeRobot's format.
    ExportLeRobot,
    /// The object the spray paints (centimetres), how long a quarter turn of it is given
    /// (seconds), whether it is turned by hand, and which way round it turns.
    SprayObject {
        wide_cm: f32,
        tall_cm: f32,
        thick_cm: f32,
        turn_s: f32,
        turn_by_hand: bool,
        turn_clockwise: bool,
        /// How long the conveyor is given to bring the next object (seconds).
        line_s: f32,
    },
    /// The object has been turned by hand, or the next one brought: the spray, which was
    /// waiting for that, goes on.
    SprayTurned,
    /// By hand: the program's strokes wait while a person takes the tool over the object; or
    /// on with the program again.
    SprayByHand(bool),
    /// By hand: the arrow keys that are held (to the right, up), and Shift for slowly.
    SprayHand {
        right: i8,
        up: i8,
        slow: bool,
    },
    /// By hand: the paint open or shut (none: the other of the two).
    SprayPaint(Option<bool>),
    /// By hand: turn the object a quarter of the way round.
    SprayHandTurn,
    /// The tip of the tool is touching the middle of the object's front: that is where the
    /// object hangs, and the way the base faces it.
    SprayTeach,
    /// Paint the object where it was shown to hang (true), or where the arm reaches best.
    SprayPlaced(bool),
    SpraySettings {
        strokes: usize,
        speed: usize,
        coats: u32,
        swap_sides: bool,
        swap_updown: bool,
        /// Which way the base faces the object, as its card shows it: half way between these
        /// two (the app sets both to the one angle).
        pan_from: f32,
        pan_to: f32,
        /// Where the wrist's roll is turned to at the left side and at the right, and where the
        /// gripper is when it is open: degrees, as the joints' cards show them.
        roll_left: f32,
        roll_right: f32,
        grip_open: f32,
    },
    /// Which of the dances it does (an index into `dance::GENRES`). Chosen while it is dancing, the
    /// new one takes over.
    SetGenre(usize),
    /// Check every joint (or one), repair what can be repaired, and report the rest.
    Doctor(Option<u8>),
    /// The arm measures its own travel, joint by joint, from rest.
    SelfCalibrate,
    /// The calibration of new motors that the arm is counting down to: now, or not now.
    AutoCalibrateNow,
    /// Give the arm's own ID-1 joint another ID, so that ID 1 is free for new motors.
    FreeIdOne,
    AutoCalibrateNotNow,
    /// Whether a motor with no calibration is calibrated without being asked.
    SetAutoCalibrate(bool),
    /// Calibration by hand: every joint (or only those not yet calibrated) is let go and measured as
    /// it is moved.
    ZeroAll,
    ZeroUncalibrated,
    /// Calibration by hand: what was measured becomes each joint's zero and travel.
    SaveAllLimits,
    CancelArmCalibration,
    /// Question the servos and the bus and write down what they say. With `moving`, each joint is
    /// also let go for a moment and moved a little, to see how it really behaves.
    HardwareReport {
        moving: bool,
    },
    Estop(bool),
    /// The simulated LiDAR (see `lidar`): on or off, and what happens in the cell.
    Lidar(LidarAsk),
    Torque {
        id: u8,
        on: bool,
    },
    ReleaseAll,
    HoldAll,
    SetMode(Mode),
    /// One joint: the pose it is in becomes its 0°.
    SetZero(u8),
    Sweep {
        id: u8,
        on: bool,
    },
    SaveLimits {
        id: u8,
        min_counts: i32,
        max_counts: i32,
        free_rotation: bool,
    },
    Nudge(u8),
    ClearCalibration(u8),
    AssignId {
        from: u8,
        to: u8,
    },
    Identify(u8),
    ConnectLeader {
        port: String,
    },
    DisconnectLeader,
    LeaderScan,
    SetLeaderZero(usize),
    LeaderSweep {
        index: usize,
        on: bool,
    },
    SaveLeaderLimits {
        index: usize,
        min_counts: i32,
        max_counts: i32,
    },
    Shutdown,
}

#[derive(Debug, Clone, Default)]
pub struct ServoView {
    pub id: u8,
    pub online: bool,
    pub position: i32,
    pub load: i32,
    pub voltage: f32,
    pub temperature: u8,
    pub moving: bool,
    /// How fast it is turning, counts/s, signed, from successive positions.
    pub speed: f32,
    pub torque: bool,
    pub error: u8,
    /// Where it is being taken, while it is being driven.
    pub target: Option<i32>,
    /// What its card says and shows, which does not flicker: it is being driven, or was within
    /// the last `MOVING_HOLD_S` (the servo's own "moving" flag comes and goes many times a second
    /// on the way to a goal that is fed to it a step at a time, and a card that followed it
    /// blinked between Moving and Holding); and where it is being taken, kept as long as that.
    pub active: bool,
    pub aim: Option<i32>,
    /// Its load, steadied over `LOAD_SHOWN_S`: the figure and the colour on its card.
    pub load_shown: f32,
    pub register_offset: Option<i32>,
    pub register_limits: Option<(i32, i32)>,
    /// A live sweep's min/max so far.
    pub sweep: Option<(i32, i32)>,
    /// While it is being calibrated: how far it has been taken below and above where it started, and
    /// where it is now, in degrees from where it started. Drawn as a bar with its dot starting dead centre.
    pub bar: Option<(f32, f32, f32)>,
}

#[derive(Debug, Clone)]
#[allow(dead_code)]
pub struct ScannedServo {
    pub id: u8,
    pub model: String,
    pub firmware: String,
    pub position: i32,
    pub offset: i32,
    pub limits: (i32, i32),
    pub voltage: f32,
    pub temperature: u8,
    pub error: String,
    pub suspect_duplicate: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verdict {
    Good,
    /// Something was wrong and has been put right.
    Fixed,
    /// Something only a person can put right.
    NeedsYou,
}

#[derive(Debug, Clone)]
#[allow(dead_code)]
pub struct HealthLine {
    pub id: u8,
    pub name: String,
    pub verdict: Verdict,
    pub text: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ReportKind {
    #[default]
    Check,
    SelfCalibration,
}

#[derive(Debug, Clone, Default)]
pub struct HealthReport {
    pub kind: ReportKind,
    pub running: bool,
    pub checking: String,
    pub done: usize,
    pub total: usize,
    /// The joint being measured right now.
    pub active: Option<u8>,
    pub lines: Vec<HealthLine>,
}

/// A hardware report that has been written.
#[derive(Debug, Clone, Default)]
pub struct HardwareReport {
    pub path: String,
    pub text: String,
}

/// The connection and the servo power since the program was started: what a person needs to
/// tell a bad cable from a weak supply from a slow computer.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Link {
    /// Times the board itself went away (the USB link) and was found again.
    pub board_lost: u32,
    /// Times several motors went silent together with the servo power low: a power dip.
    pub power_dips: u32,
    /// Times several went silent together with the power steady: the data lead.
    pub silences: u32,
    /// Replies that had to be asked for again.
    pub retries: u64,
    /// The worst a tick has been late (ms), and how far the waits of this computer run over.
    pub worst_late_ms: f32,
    pub wait_over_ms: f32,
    /// The lowest the servo power has read (volts), and what it reads with nothing asked.
    pub supply_low: f32,
    pub supply_rest: f32,
}

/// What the spray has made since the program was started: how many objects, how many of them
/// painted all over, and how long they took in all (seconds). Every object is also written
/// as a line to `production.csv` beside the settings.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Production {
    pub objects: u32,
    pub all_over: u32,
    pub seconds: f32,
    /// What the last object took (seconds).
    pub last_s: f32,
}

#[derive(Debug, Clone, Default)]
pub struct ScanResult {
    pub servos: Vec<ScannedServo>,
    pub garbled: bool,
}

#[derive(Debug, Clone)]
pub struct LogLine {
    pub at: Instant,
    pub text: String,
    pub error: bool,
}

#[derive(Debug, Default)]
pub struct Shared {
    pub port: String,
    pub connected: bool,
    pub connecting: String,
    pub config: ArmConfig,
    pub servos: Vec<ServoView>,
    pub leader: Vec<ServoView>,
    pub leader_connected: bool,
    pub leader_port: String,
    pub scan: Option<ScanResult>,
    pub leader_scan: Option<ScanResult>,
    pub loop_hz: f32,
    pub bus_ms: f32,
    /// The worst lateness of a tick against its schedule in the last half second, ms.
    pub late_ms: f32,
    pub estop: bool,
    pub mode: Option<Mode>,
    pub speed_index: usize,
    pub log: VecDeque<LogLine>,
    pub ports: Vec<PortInfo>,
    pub access_problem: Option<String>,
    pub watching: bool,
    pub resting: bool,
    pub dancing: Option<String>,
    /// Spraying, and what it is on: "front  ·  pass 2 of 4"; and which station it is at.
    pub spraying: Option<String>,
    pub spray_station: Option<usize>,
    /// And where on its loop, for the picture of it: given out afresh every tick.
    pub spray_at: Option<SprayAt>,
    /// When all of this was given out: the picture draws the arm as it is now, not as it was
    /// then, by going on from the last two of these.
    pub stamp: Option<Instant>,
    /// How closely the tool keeps to its mark while it sprays.
    pub spray_stats: Option<spray::SprayStats>,
    /// How much of the object in front of the arm is painted, face by face; and the grid itself.
    /// What has been made since the program was started (see `Production`).
    pub production: Production,
    pub link: Link,
    pub spray_painted: Option<Painted>,
    /// What the arm's twin makes of the object as it is set (see `spray::Forecast`).
    pub forecast: Option<spray::Forecast>,
    pub spray_cover: Option<Arc<Coverage>>,
    /// The file the session is being written to, while it is.
    pub recording: Option<String>,
    pub health: Option<HealthReport>,
    pub calibrating: bool,
    /// New motors the arm is about to calibrate by itself, and in how long.
    pub auto_calibration: Option<crate::plug::AutoCalibration>,
    pub strength_pending: Vec<u8>,
    /// The last hardware report, once one has been made.
    pub hardware_report: Option<HardwareReport>,
    /// A hardware report is being made.
    pub reporting: bool,
    /// What the LiDAR sees, scan by scan, while it is on.
    pub lidar: Option<Arc<crate::lidar::Picture>>,
}

/// What the window asks of the simulated LiDAR.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum LidarAsk {
    On(bool),
    /// People come and go by themselves, now and then.
    Traffic(bool),
    /// A person walks in, stands inside the danger zone for a few seconds, and goes.
    Person,
    /// Something is put down in the cell, somewhere.
    Object,
    /// Everyone and everything out of the cell.
    Clear,
    /// The scanner stops sending scans (as a broken or unplugged one would).
    Fault(bool),
    /// The danger zone is set by hand: so many metres from the arm's base (nought: as the
    /// standard works it out). `true` when the hand has let go of the slider: it is kept then.
    Zone(f32, bool),
}

/// The simulated LiDAR and the guard that watches its scans.
pub(crate) struct LidarSim {
    pub world: crate::lidar::World,
    pub guard: crate::lidar::Guard,
    pub fields: crate::lidar::Fields,
    next_scan: f64,
    scans: u64,
    /// The last scan's points, as the guard sorted them into fields.
    points: Arc<Vec<([f32; 2], crate::lidar::Zone)>>,
    /// What the fields were worked out for (the object's size and place), to know when to work
    /// them out again.
    made_for: (u32, u32, u32, u32, u32, u32),
}

impl Shared {
    pub fn view(&self, id: u8) -> Option<&ServoView> {
        self.servos.iter().find(|v| v.id == id)
    }
}

/// One joint that is powered: its setpoint, and what has been done to get the joint onto it.
pub(crate) struct Joint {
    pub axis: Axis,
    /// Counts added to the goal so a loaded joint stands on its setpoint.
    pub trim: f32,
    /// Counts added to the goal for the moment, to set going a joint that is asked to move
    /// and is not (see `spray::UNSTICK_`). Whoever wants it gives it every tick: left alone
    /// it is gone within a tenth of a second.
    pub boost: f32,
    pub sent: i32,
    pub sent_t: f64,
    /// The setpoint was held back on the last step: the joint is not keeping up.
    pub held_back: bool,
    /// Part of a Rest or a Home that is under way.
    pub posing: bool,
    pub warned_stuck: bool,
    /// When it was powered: a joint that cut out and was held again is a new one.
    pub born: f64,
    /// Since when it has had all the trim there is and still stood short (see `PUSH_SHORT_DEG`).
    pub pushing_since: Option<f64>,
    /// Trim was given up on: it is held where it stood, until it is next moved.
    pub no_trim: bool,
}

/// A joint's calibration as drawn: where it started (a reading in the frame it is in now), and how
/// far below and above that it has been taken, in counts.
pub(crate) struct Bar {
    pub origin: f32,
    pub lo: f32,
    pub hi: f32,
}

/// When and where a servo was last seen, and since when it has not moved.
pub(crate) struct Seen {
    pub at: f64,
    pub pos: i32,
    pub anchor: i32,
    pub still_since: f64,
    /// When it was last being driven (see `ServoView::active`).
    pub driven_at: f64,
    /// The last few temperatures and voltages the servo answered with (see `steadied`).
    pub temperatures: [u8; STEADIED],
    pub voltages: [f32; STEADIED],
    pub answers: usize,
}

/// A servo's temperature and its voltage come back wrong now and then: one reading out of a
/// few hundred is nothing like the ones before and after it (a wrist at 37 °C that says 68 once
/// and 37 again; a gripper that says 150; a supply at 4.6 V that says 2.4 for a hundredth of a
/// second). Acted on as they came, those gave warnings of servos overheating that were not,
/// and of a supply lower than it was. So what is shown, warned of and acted on is the middle
/// one of the last five readings: a servo that is really hot says so five times running, and
/// is believed three hundredths of a second later than it was.
pub(crate) const STEADIED: usize = 5;
/// How long the supply has to have read as it should before it is said to be sagging again
/// (seconds).
const SUPPLY_SAID_AGAIN_S: f64 = 120.0;

impl Seen {
    fn new(at: f64, position: i32) -> Self {
        Seen {
            at,
            pos: position,
            anchor: position,
            still_since: at,
            driven_at: f64::NEG_INFINITY,
            temperatures: [0; STEADIED],
            voltages: [0.0; STEADIED],
            answers: 0,
        }
    }

    /// Takes a reading of each, and gives the middle one of the last few.
    fn steadied(&mut self, temperature: u8, voltage: f32) -> (u8, f32) {
        let at = self.answers % STEADIED;
        self.temperatures[at] = temperature;
        self.voltages[at] = voltage;
        self.answers += 1;
        let have = self.answers.min(STEADIED);
        let mut temperatures = self.temperatures;
        let mut voltages = self.voltages;
        temperatures[..have].sort_unstable();
        voltages[..have].sort_by(f32::total_cmp);
        // (Of two, the lower temperature and the higher voltage: one reading alone is not
        // believed against the one before it.)
        (temperatures[(have - 1) / 2], voltages[have / 2])
    }
}

/// A goal to give later: a nudge coming back, an identify letting go.
struct Later {
    at: f64,
    id: u8,
    target: f32,
    release: bool,
}

/// One joint's part in the dance.
struct Dancer {
    id: u8,
    /// Which part it plays: its place in the arm's order.
    role: usize,
    /// Where its setpoint was when the dance began, and the middle of its travel, in counts.
    from: f32,
    middle: f32,
    /// How much of the written move it is given: less than all of it when its travel is short.
    scale: f32,
    /// -1 for a reversed joint.
    sense: f32,
    /// When it joined (the start of the dance, or coming back into it) and how many seconds it
    /// takes to ease in from `from`.
    since: f64,
    walk: f32,
    /// Which powering of the joint it was cast with: a joint held again since is eased back in.
    born: f64,
    /// Not dancing just now: not answering, cut out, or let go.
    out: bool,
    /// When it was last said to be in something's way, and when it was last found to be.
    nagged: f64,
    met: f64,
    /// The middle of its travel, and how far either side of it a move written in shares of the
    /// travel takes it at 1.0: to four degrees short of each end (less only if its travel is so
    /// long that going all the way in time would ask more speed than the joint may be asked for).
    mid: f32,
    room: f32,
    /// The ends it is kept between, in counts: its travel less four degrees at each end, drawn
    /// in where it has met something. It is not sent into that again while this dance is on.
    limit: (f32, f32),
}

/// What every dancer needs to know about the dance, for one tick.
#[derive(Clone, Copy)]
struct DanceFrame {
    genre: usize,
    began: f64,
    beat: f32,
    walk_in: f32,
    calm: f32,
}

/// The arm dancing. It goes on until it is switched off.
struct Dance {
    dancers: Vec<Dancer>,
    /// Which dance (an index into `dance::GENRES`).
    genre: usize,
    began: f64,
    /// Seconds a beat: a little slower on a 5 V supply, where the servos are slower.
    beat: f32,
    /// Seconds it takes to walk from where it stood to the middle of its travel.
    walk_in: f32,
    figure: &'static str,
    /// How much of its full size it is danced at: less while a servo is hot.
    calm: f32,
    hot: bool,
}

impl Dance {
    fn frame(&self) -> DanceFrame {
        DanceFrame {
            genre: self.genre,
            began: self.began,
            beat: self.beat,
            walk_in: self.walk_in,
            calm: self.calm,
        }
    }
}

enum ExamStage {
    Out,
    Back,
}

struct Exam {
    id: u8,
    stage: ExamStage,
    since: f64,
    start: f32,
    was_holding: bool,
    fixed: Vec<String>,
    moved: f32,
    load: i32,
}

struct Check {
    queue: VecDeque<u8>,
    exam: Option<Exam>,
}

/// Something that has the arm to itself until it is over or stopped.
#[derive(Default)]
#[allow(clippy::large_enum_variant)]
enum Program {
    #[default]
    None,
    Dance(Dance),
    Spray(spray::Spray),
    Check(Check),
    AutoCal(crate::calib::AutoCal),
}

pub(crate) struct Controller {
    pub(crate) shared: Arc<Mutex<Shared>>,
    rx: Receiver<Command>,
    pub(crate) bus: Option<Box<dyn Bus>>,
    leader_bus: Option<Box<dyn Bus>>,
    pub(crate) config: ArmConfig,
    /// Seconds since the loop started, advanced by each tick.
    pub(crate) t: f64,
    pub(crate) views: Vec<ServoView>,
    leader_views: Vec<ServoView>,
    pub(crate) torque: HashMap<u8, bool>,
    pub(crate) joints: HashMap<u8, Joint>,
    pub(crate) seen: HashMap<u8, Seen>,
    jog_keys: HashMap<u8, i8>,
    speed_index: usize,
    fine: bool,
    pub(crate) estop: bool,
    pub(crate) mode: Mode,
    homing: bool,
    /// Where a Rest under way is taking each joint.
    resting: Option<Vec<(u8, i32)>>,
    program: Program,
    later: Vec<Later>,
    /// Travel and lead that replace a joint's own while something special is done with it.
    pub(crate) bounds_override: HashMap<u8, (f32, f32)>,
    pub(crate) lead_override: HashMap<u8, f32>,
    /// Each servo's Phase byte, as read on connecting (shown in the hardware report only).
    pub(crate) phase: HashMap<u8, u8>,
    /// What register 81 of each servo held before Fast response first changed it.
    found_81: HashMap<u8, u8>,
    /// Which servo's response registers are looked at next (one every few seconds, in turn).
    response_turn: usize,
    /// The session being written to a file, while there is one.
    pub(crate) recorder: Option<crate::record::Recorder>,
    /// The recording that is on was begun by the spray itself (see `record_the_spray`), and
    /// when it began.
    pub(crate) spray_recording: Option<f64>,
    /// Joints being measured by hand: the lowest and highest reading so far.
    pub(crate) sweeping: HashMap<u8, (i32, i32)>,
    /// For each joint being measured by hand: its last reading, and where that puts it counted
    /// straight on from where it started (past the end of the encoder's scale if it goes there).
    pub(crate) sweep_track: HashMap<u8, (i32, i32)>,
    pub(crate) bars: HashMap<u8, Bar>,
    leader_sweeping: HashMap<usize, (i32, i32)>,
    offline_ticks: HashMap<u8, u32>,
    pub(crate) ticks: u32,
    stats_since: Instant,
    stats_ticks: u32,
    bus_time: Duration,
    worst_late: Duration,
    pub(crate) mock: bool,
    auto_connect: bool,
    last_attempt: Instant,
    last_auto_message: String,
    access_problem: Option<String>,
    pinned_port: Option<String>,
    tick_failures: u32,
    last_scan: Instant,
    keys_alive: f64,
    catching_up: HashSet<u8>,
    warned_uncalibrated: HashSet<u8>,
    warned_hot: HashSet<u8>,
    warned_frame: HashSet<u8>,
    pub(crate) warned_low_voltage: bool,
    /// When the supply last read low.
    pub(crate) supply_low_at: f64,
    pub(crate) strength_pending: HashSet<u8>,
    pub(crate) health: Option<HealthReport>,
    pub(crate) hardware_report: Option<HardwareReport>,
    recoveries: HashMap<u8, Vec<f64>>,
    cooling: HashSet<u8>,
    gave_up: HashSet<u8>,
    fault_seen: HashSet<u8>,
    /// Servos that stopped answering while they were holding: they go to rest when they answer again.
    owed_rest: HashSet<u8>,
    /// The board went while the arm was held: the arm goes to rest when the board is back.
    pub(crate) rest_when_back: bool,
    /// The board went while the arm was dancing: it dances on when the board is back, facing
    /// the way it was.
    pub(crate) dance_when_back: bool,
    /// The board went away with the spray switched on: the spray, as far as it had got, to be
    /// taken up again at the pass it was on when the board is back.
    pub(crate) spray_when_back: Option<spray::Spray>,
    /// The stop was pressed with the spray switched on: the spray, on hold exactly where it
    /// was, to carry on from there when the stop is cleared.
    pub(crate) spray_stopped: Option<spray::Spray>,
    /// Joints whose goals go out with a speed, so that the servo glides to each instead of
    /// jumping at it: the four that carry the tool, while they follow a stroke.
    pub(crate) gliding: HashSet<u8>,
    /// The servos did not keep up when left to glide, so they are not asked to again.
    pub(crate) glide_refused: bool,
    /// The pace this arm has been found to keep up with while spraying, with the pace it was
    /// set to and the supply it had then (see `spray::Keeps`).
    pub(crate) spray_keeps: Option<(usize, f32, [f32; 3])>,
    /// What each joint is told beyond where it is to go on a stroke, as the last spray found
    /// it (see `spray::BIAS_`).
    pub(crate) spray_bias: Option<([[[f32; 2]; 4]; 2], [[f32; 2]; 4], [f32; 4])>,
    /// What has been learnt of the roads of the spray (see `spray::KeptRoad`); whether the file of
    /// them has been read yet; and how many times it has been written.
    pub(crate) roads: Vec<spray::KeptRoad>,
    pub(crate) roads_read: bool,
    pub(crate) roads_written: u32,
    /// This is not the arm but its twin (see `spray::forecast`); the twin has been asked and
    /// has not answered yet; and it has been said this spray that the arm is behind it.
    pub(crate) twin: bool,
    pub(crate) forecasting: bool,
    pub(crate) twin_said: bool,
    /// The share of its pace at which a joint last fell behind (see `spray::KEEPS_UNDER`).
    pub(crate) spray_fell_at: [f32; 3],
    /// The share of their pace the strokes across are given since they read as shaking (see
    /// `spray::ROUGH_`): kept from one spray to the next while the program runs.
    pub(crate) spray_steadied: f32,
    pub(crate) production: Production,
    /// The most the servo supply has read lately (volts): what it gives with little asked
    /// of it. Nothing yet: 0.
    pub(crate) supply_rest: f32,
    dance_facing: Option<f32>,
    /// The last thing said about a fault, and when: a servo that comes and goes is not said over and over.
    last_fault: (String, f64),
    /// What is done by itself when an arm is plugged in (see `plug`).
    pub(crate) plug: crate::plug::Plug,
    /// The bus was held up on purpose (a look at who is on it): the tick after is not a late one.
    late_excused: bool,
    /// By how much this computer's waits have been found to run over (see `run`).
    wait_runs_over: Duration,
    /// How long the window takes between two of its frames (seconds): on a slow computer it
    /// cannot say it is alive as often as on a fast one, and is not taken for frozen for that.
    window_pace: f64,
    /// The connection and the servo power, as they have been since the program started.
    pub(crate) link: Link,
    /// The lowest the supply has read in this second and in the one before, and when the
    /// second began: what the supply was doing just before something went wrong.
    supply_lately: (f32, f32, f64),
    logfile: Option<std::fs::File>,
    pub(crate) self_tx: Sender<Command>,
    /// The simulated LiDAR, while it is on; and whether it is what holds the arm stopped.
    pub(crate) lidar: Option<LidarSim>,
    pub(crate) lidar_stopped: bool,
    /// The danger zone the log last spoke of, so that it speaks once of each.
    lidar_zone_said: f32,
    /// While a stop is being made that may let each joint run on a little (see `COAST_S`).
    coasting: bool,
    /// The dance was on when the LiDAR held the arm: it is on hold, as a spray is, and goes on
    /// by itself when the LiDAR lets the arm go.
    pub(crate) dance_held: bool,
}

impl Controller {
    pub(crate) fn new(
        shared: Arc<Mutex<Shared>>,
        rx: Receiver<Command>,
        self_tx: Sender<Command>,
        config: ArmConfig,
        mock: bool,
    ) -> Self {
        Self {
            shared,
            rx,
            bus: None,
            leader_bus: None,
            config,
            t: 0.0,
            views: Vec::new(),
            leader_views: Vec::new(),
            torque: HashMap::new(),
            joints: HashMap::new(),
            seen: HashMap::new(),
            jog_keys: HashMap::new(),
            speed_index: 1,
            fine: false,
            estop: false,
            mode: Mode::Keyboard,
            homing: false,
            resting: None,
            program: Program::None,
            later: Vec::new(),
            bounds_override: HashMap::new(),
            lead_override: HashMap::new(),
            phase: HashMap::new(),
            found_81: HashMap::new(),
            response_turn: 0,
            recorder: None,
            spray_recording: None,
            sweeping: HashMap::new(),
            sweep_track: HashMap::new(),
            bars: HashMap::new(),
            leader_sweeping: HashMap::new(),
            offline_ticks: HashMap::new(),
            ticks: 0,
            stats_since: Instant::now(),
            stats_ticks: 0,
            bus_time: Duration::ZERO,
            worst_late: Duration::ZERO,
            mock,
            auto_connect: true,
            last_attempt: Instant::now() - Duration::from_secs(10),
            last_auto_message: String::new(),
            access_problem: None,
            pinned_port: None,
            tick_failures: 0,
            last_scan: Instant::now(),
            keys_alive: 0.0,
            catching_up: HashSet::new(),
            warned_uncalibrated: HashSet::new(),
            warned_hot: HashSet::new(),
            warned_frame: HashSet::new(),
            warned_low_voltage: false,
            supply_low_at: -1.0e9,
            strength_pending: HashSet::new(),
            health: None,
            hardware_report: None,
            recoveries: HashMap::new(),
            cooling: HashSet::new(),
            gave_up: HashSet::new(),
            fault_seen: HashSet::new(),
            owed_rest: HashSet::new(),
            rest_when_back: false,
            dance_when_back: false,
            spray_when_back: None,
            spray_stopped: None,
            gliding: HashSet::new(),
            glide_refused: false,
            spray_keeps: None,
            spray_bias: None,
            roads: Vec::new(),
            roads_read: false,
            roads_written: 0,
            twin: false,
            forecasting: false,
            twin_said: false,
            spray_fell_at: [f32::MAX; 3],
            spray_steadied: 1.0,
            production: Production::default(),
            supply_rest: 0.0,
            dance_facing: None,
            last_fault: (String::new(), -1000.0),
            plug: Default::default(),
            late_excused: false,
            wait_runs_over: Duration::from_micros(200),
            window_pace: 0.0,
            link: Link::default(),
            supply_lately: (f32::MAX, f32::MAX, 0.0),
            logfile: open_logfile(),
            self_tx,
            lidar: None,
            lidar_stopped: false,
            lidar_zone_said: f32::NAN,
            coasting: false,
            dance_held: false,
        }
    }

    fn run(&mut self) {
        self.log(
            &format!(
                "servoctl {} started. Looking for the servo board…",
                env!("CARGO_PKG_VERSION")
            ),
            false,
        );
        if ArmConfig::is_carried() {
            self.log(
                &format!(
                    "The settings, the log and the recordings are carried with the program, in {}: nothing is kept on this computer.",
                    ArmConfig::folder().display()
                ),
                false,
            );
        }
        let mut next = Instant::now();
        let mut last = Instant::now();
        loop {
            let due = next;
            next += TICK;
            let t0 = Instant::now();
            let late = t0.saturating_duration_since(due);
            if std::mem::take(&mut self.late_excused) {
                next = t0 + TICK;
            } else if late > self.worst_late {
                self.worst_late = late;
            }
            if self.bus.is_some() && self.t > 5.0 {
                self.link.worst_late_ms = self.link.worst_late_ms.max(late.as_secs_f32() * 1000.0);
            }
            // The time that really passed since the last tick: a late tick takes a bigger step, so a
            // joint's speed is what was asked whatever the loop's rate.
            let dt = t0.duration_since(last).as_secs_f32().clamp(0.002, 0.05);
            last = t0;
            if self.bus.is_some()
                && self.config.servos.is_empty()
                && self.last_scan.elapsed() > Duration::from_millis(3000)
            {
                self.last_scan = Instant::now();
                if let Err(e) = self.scan_with(true) {
                    self.log(&e.to_string(), true);
                }
            }
            self.run_watchdog();
            if self.bus.is_some() {
                match self.tick(dt) {
                    Ok(()) => self.tick_failures = 0,
                    Err(e) => {
                        self.tick_failures += 1;
                        if self.tick_failures == 1 {
                            self.log(&e.to_string(), true);
                        }
                        // Thirty straight failures (0.3 s) is a board that has gone, not a missed reply.
                        if self.tick_failures >= 30 {
                            self.lose_board();
                            self.tick_failures = 0;
                        }
                    }
                }
            } else {
                self.t += dt as f64;
                if self.auto_connect
                    && !self.mock
                    && self.last_attempt.elapsed() > Duration::from_millis(1000)
                {
                    self.last_attempt = Instant::now();
                    self.try_auto_connect();
                }
            }
            self.bus_time += t0.elapsed();
            self.stats_ticks += 1;
            self.publish();
            // Until the next tick is due the thread waits on the command channel itself, so a key or
            // a stop is acted on the moment it arrives. A computer's waits run over (by a tenth of
            // a millisecond on one, by several on another): so it waits until that much before the
            // tick is due, and watches the clock for the rest.
            loop {
                let now = Instant::now();
                if now >= next {
                    // (A tick that is a little late does not make the next one late too:
                    // the ticks keep their places on the clock, a hundred a second on the
                    // average however this computer's waits run. Only one that is a whole
                    // tick late starts the count afresh.)
                    if now.duration_since(next) >= TICK {
                        next = now;
                    }
                    break;
                }
                let left = next - now;
                // (A wait that runs a millisecond over makes a tick a millisecond late, which
                // no arm can tell. Only a computer whose waits run well over, which would lose
                // ticks by it, has the end of the wait watched: that costs processor.)
                let early = if self.wait_runs_over > Duration::from_micros(1500) {
                    self.wait_runs_over
                } else {
                    Duration::ZERO
                };
                let got = if left > early {
                    let asked = left - early;
                    let got = self.rx.recv_timeout(asked);
                    if matches!(got, Err(std::sync::mpsc::RecvTimeoutError::Timeout)) {
                        // How far over this wait ran: what the next ones allow for (the worst of
                        // late, eased off slowly; never more than a third of a tick).
                        let over = now.elapsed().saturating_sub(asked);
                        let eased = self.wait_runs_over.mul_f32(0.98);
                        self.wait_runs_over = (over + over / 4)
                            .max(eased)
                            .min(TICK / 3)
                            .max(Duration::from_micros(50));
                    }
                    got
                } else {
                    match self.rx.try_recv() {
                        Ok(cmd) => Ok(cmd),
                        Err(std::sync::mpsc::TryRecvError::Empty) => {
                            std::thread::yield_now();
                            continue;
                        }
                        Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                            Err(std::sync::mpsc::RecvTimeoutError::Disconnected)
                        }
                    }
                };
                match got {
                    Ok(Command::Shutdown)
                    | Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => {
                        // Leave every servo holding: closing the program must not drop the arm.
                        self.stop_all();
                        let _ = self.stream(TICK_S);
                        self.log("servoctl closed. The servos keep holding.", false);
                        return;
                    }
                    Ok(cmd) => {
                        if let Err(e) = self.handle(cmd) {
                            self.log(&e.to_string(), true);
                        }
                        self.publish();
                    }
                    Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {}
                }
            }
        }
    }

    /// The board has stopped answering altogether. Nothing can be asked of the arm until it is back;
    /// if the arm was being held, it goes to rest then.
    pub(crate) fn lose_board(&mut self) {
        self.link.board_lost += 1;
        self.rest_when_back = !self.estop && self.torque.values().any(|on| *on);
        // A dance is a latch: losing the board does not switch it off.
        if let Program::Dance(d) = &self.program {
            self.dance_when_back = !self.estop;
            self.dance_facing = d.dancers.iter().find(|x| x.role == 0).map(|x| x.middle);
        }
        // Nor a spray: it is kept as far as it had got, and taken up again at the pass it was on.
        if matches!(self.program, Program::Spray(_)) && !self.estop {
            if let Program::Spray(mut spray) = std::mem::take(&mut self.program) {
                spray.board_went();
                self.spray_when_back = Some(spray);
            }
        }
        self.forget_bus();
        self.log(
            if self.dance_when_back {
                "The board stopped answering. Unplugged? Looking for it again. The dance is still switched on: it goes on as soon as the board is back."
            } else if self.spray_when_back.is_some() {
                "The board stopped answering. Unplugged? Looking for it again. The spray is still switched on: when the board is back it takes up again where the pass it was on began."
            } else if self.rest_when_back {
                "The board stopped answering. Unplugged? Looking for it again. When it is back, the arm goes to rest."
            } else {
                "The board stopped answering. Unplugged? Looking for it again."
            },
            true,
        );
    }

    /// The port is gone: nothing that was known about the servos on it can be trusted.
    fn forget_bus(&mut self) {
        self.end_program("ended: the board stopped answering");
        self.bus = None;
        self.views.clear();
        self.torque.clear();
        self.joints.clear();
        self.seen.clear();
        self.jog_keys.clear();
        self.later.clear();
        self.homing = false;
        self.resting = None;
        self.sweeping.clear();
        self.sweep_track.clear();
        self.bars.clear();
        self.bounds_override.clear();
        self.lead_override.clear();
        self.recoveries.clear();
        self.cooling.clear();
        self.gave_up.clear();
        self.fault_seen.clear();
        self.owed_rest.clear();
    }

    // -- small things everything uses ---------------------------------------------------

    pub(crate) fn name(&self, id: u8) -> String {
        self.config
            .find(id)
            .map(|c| c.name.clone())
            .unwrap_or_else(|| format!("servo {id}"))
    }

    pub(crate) fn view(&self, id: u8) -> Option<&ServoView> {
        self.views.iter().find(|v| v.id == id && v.online)
    }

    pub(crate) fn measured(&self, id: u8) -> Option<f32> {
        self.view(id).map(|v| v.position as f32)
    }

    /// How long a servo has been standing still, seconds.
    pub(crate) fn still_for(&self, id: u8) -> f64 {
        self.seen
            .get(&id)
            .map(|s| self.t - s.still_since)
            .unwrap_or(0.0)
    }

    pub(crate) fn holding(&self, id: u8) -> bool {
        self.torque.get(&id).copied().unwrap_or(false)
    }

    /// Wait, with the simulated servos living through the wait as real ones would.
    pub(crate) fn pause(&mut self, seconds: f32) {
        match self.bus.as_mut().and_then(|b| b.sim()) {
            Some(sim) => {
                sim.advance(seconds);
                self.t += seconds as f64;
            }
            None => std::thread::sleep(Duration::from_secs_f32(seconds)),
        }
    }

    /// The travel a joint's setpoint is kept inside.
    fn bounds(&self, id: u8) -> (f32, f32) {
        if let Some(b) = self.bounds_override.get(&id) {
            return *b;
        }
        match self.config.find(id) {
            Some(c) if c.calibrated && !c.free_rotation => {
                (c.min_counts as f32, c.max_counts as f32)
            }
            _ => (0.0, POSITION_MAX as f32),
        }
    }

    fn accel(&self) -> f32 {
        counts(ACCEL_DEG_S2)
    }

    fn jog_speed(&self) -> f32 {
        counts(SPEEDS_DEG_S[self.speed_index.min(2)]) * if self.fine { FINE_FACTOR } else { 1.0 }
    }

    pub(crate) fn log(&mut self, text: &str, error: bool) {
        // (The arm's twin keeps what it says to itself.)
        if crate::arm::dry() {
        } else if error {
            log::warn!("{text}");
        } else {
            log::info!("{text}");
        }
        if let Some(file) = self.logfile.as_mut() {
            use std::io::Write;
            let _ = writeln!(
                file,
                "{} {} {text}",
                clock_text(),
                if error { "PROBLEM" } else { "       " }
            );
        }
        let mut s = self.shared.lock().unwrap_or_else(|e| e.into_inner());
        s.log.push_back(LogLine {
            at: Instant::now(),
            text: text.to_string(),
            error,
        });
        while s.log.len() > LOG_LINES {
            s.log.pop_front();
        }
    }

    // -- the tick -----------------------------------------------------------------------

    pub(crate) fn tick(&mut self, dt: f32) -> Result<()> {
        self.t += dt as f64;
        self.ticks = self.ticks.wrapping_add(1);
        if let Some(bus) = self.bus.as_mut() {
            bus.advance(dt);
        }
        self.read_feedback()?;
        self.watch_lidar(dt);
        if self.ticks % RESYNC_TICKS == 0 {
            self.resync_torque()?;
        }
        if self.ticks % (RESYNC_TICKS * 6) == 3 {
            self.keep_response();
        }
        if !self.estop {
            match self.mode {
                Mode::Keyboard => {
                    self.run_later();
                    self.run_program()?;
                    self.watch_rest();
                }
                Mode::Teleop => self.follow_leader()?,
            }
        }
        self.stream(dt)?;
        self.watch_stuck();
        // The lowest the supply reads, second by second (and since the start).
        let volts = self
            .views
            .iter()
            .filter(|v| v.online && v.voltage > 0.5)
            .map(|v| v.voltage)
            .fold(f32::MAX, f32::min);
        if self.t - self.supply_lately.2 >= 1.0 {
            self.supply_lately = (f32::MAX, self.supply_lately.0, self.t);
        }
        if volts < f32::MAX {
            self.supply_lately.0 = self.supply_lately.0.min(volts);
            self.link.supply_low = if self.link.supply_low < 0.5 {
                volts
            } else {
                self.link.supply_low.min(volts)
            };
        }
        self.plug_tick();
        if self.recorder.is_some() {
            self.record_tick();
            self.end_the_sprays_record(true);
        }
        Ok(())
    }

    fn read_feedback(&mut self) -> Result<()> {
        // A servo that stopped answering is left out of the sync read (each missing reply costs a
        // full timeout) and asked again every half second, so it comes back when it can.
        let probe = self.ticks % RESYNC_TICKS == 1;
        let ids: Vec<u8> = self
            .config
            .ids()
            .into_iter()
            .filter(|id| {
                probe
                    || self
                        .views
                        .iter()
                        .find(|v| v.id == *id)
                        .map(|v| v.online)
                        .unwrap_or(true)
            })
            .collect();
        let bus = self.bus.as_mut().ok_or_else(|| anyhow!("not connected"))?;
        let replies = bus.sync_read(&ids, STATUS_BLOCK_START, STATUS_BLOCK_LEN)?;
        let mut returned: Vec<u8> = Vec::new();
        let mut lost: Vec<u8> = Vec::new();
        let mut hot: Vec<(u8, u8)> = Vec::new();
        let mut low_voltage: Option<f32> = None;
        let mut off_scale: Vec<(u8, i32)> = Vec::new();
        for (id, status) in replies {
            let index = match self.views.iter().position(|v| v.id == id) {
                Some(i) => i,
                None => {
                    self.views.push(ServoView {
                        id,
                        ..Default::default()
                    });
                    self.views.len() - 1
                }
            };
            let view = &mut self.views[index];
            match status.and_then(|s| decode_status_block(&s.params).map(|b| (b, s.error))) {
                Some((block, error)) => {
                    if !view.online {
                        returned.push(id);
                    }
                    let seen = self
                        .seen
                        .entry(id)
                        .or_insert(Seen::new(self.t, block.position));
                    let (temperature, voltage) = seen.steadied(block.temperature, block.voltage);
                    let dt = (self.t - seen.at) as f32;
                    let moved = block.position - seen.pos;
                    if moved.abs() > COUNTS_PER_TURN / 3 {
                        // Not a movement: the reading went off one end of the scale and came back
                        // on the other.
                        view.speed = 0.0;
                    } else if dt > 0.0005 {
                        view.speed = 0.5 * view.speed + 0.5 * (moved as f32 / dt);
                    }
                    seen.at = self.t;
                    seen.pos = block.position;
                    if (block.position - seen.anchor).abs() > STILL_BAND {
                        seen.anchor = block.position;
                        seen.still_since = self.t;
                    }
                    view.online = true;
                    view.position = block.position;
                    view.load = block.load;
                    view.voltage = voltage;
                    view.temperature = temperature;
                    view.moving = block.moving;
                    view.error = error;
                    view.torque = *self.torque.get(&id).unwrap_or(&false);
                    if view.target.is_some() {
                        seen.driven_at = self.t;
                    }
                    view.active = view.torque && self.t - seen.driven_at < MOVING_HOLD_S;
                    view.aim = match view.target {
                        Some(goal) => Some(goal),
                        None if view.active => view.aim,
                        None => None,
                    };
                    let k = (dt / (LOAD_SHOWN_S + dt)).clamp(0.0, 1.0);
                    view.load_shown += (block.load as f32 - view.load_shown) * k;
                    self.offline_ticks.insert(id, 0);
                    if !(0..=POSITION_MAX).contains(&block.position) {
                        off_scale.push((id, block.position));
                    }
                    if temperature >= HOT_C {
                        if self.warned_hot.insert(id) {
                            hot.push((id, temperature));
                        }
                    } else if temperature < HOT_C - 10 {
                        self.warned_hot.remove(&id);
                    }
                    if voltage > 0.5 && voltage < LOW_VOLTAGE {
                        low_voltage = Some(low_voltage.map_or(voltage, |v: f32| v.min(voltage)));
                    }
                    let mut counted = block.position;
                    match self.sweeping.get_mut(&id) {
                        Some(range) => {
                            // Counted straight on: a step of more than half a turn is the encoder
                            // starting again, not the joint flying round.
                            let track = self
                                .sweep_track
                                .entry(id)
                                .or_insert((block.position, block.position));
                            let mut step = block.position - track.0;
                            if step > COUNTS_PER_TURN / 2 {
                                step -= COUNTS_PER_TURN;
                            } else if step < -COUNTS_PER_TURN / 2 {
                                step += COUNTS_PER_TURN;
                            }
                            track.0 = block.position;
                            track.1 += step;
                            counted = track.1;
                            range.0 = range.0.min(counted);
                            range.1 = range.1.max(counted);
                            view.sweep = Some(*range);
                            if let Some(bar) = self.bars.get_mut(&id) {
                                bar.lo = range.0 as f32 - bar.origin;
                                bar.hi = range.1 as f32 - bar.origin;
                            }
                        }
                        None => view.sweep = None,
                    }
                    view.bar = self
                        .bars
                        .get(&id)
                        .map(|b| (deg(b.lo), deg(b.hi), deg(counted as f32 - b.origin)));
                }
                None => {
                    // One missed reply is a collision or a slow adapter; three in a row is a servo gone.
                    let misses = self.offline_ticks.entry(id).or_insert(0);
                    *misses += 1;
                    if *misses >= 3 && view.online {
                        view.online = false;
                        lost.push(id);
                    }
                }
            }
        }
        // A servo that has just started answering. Until a joint is calibrated, where it rests is its
        // 0°: one with no rest pose yet takes the pose it is found in.
        let mut fresh = 0;
        for id in returned {
            self.refresh_registers(id);
            if self.default_zero(id) {
                fresh += 1;
            }
        }
        if fresh > 0 {
            let _ = self.config.save();
            self.log(
                &format!(
                    "Not calibrated yet: where {} now is taken as its rest, and reads 0°. Calibrating puts 0° in the middle of each joint's travel.",
                    if fresh == 1 { "one joint is".to_string() } else { format!("the arm ({fresh} joints) is") }
                ),
                false,
            );
        }
        if !lost.is_empty() {
            self.servos_lost(lost);
        }
        for (id, reading) in off_scale {
            if self.warned_frame.insert(id) {
                let name = self.name(id);
                self.log(
                    &format!("{name} reads {reading}, off the servo's scale of 0 to 4095: the zero stored in it does not suit where it is. It will not be driven until it is calibrated again."),
                    true,
                );
            }
        }
        for (id, t) in hot {
            let name = self.name(id);
            self.log(
                &format!("{name} (servo {id}) is at {t} °C. Let it rest; it cuts out on its own at 70 °C."),
                true,
            );
        }
        if low_voltage.is_some() {
            self.supply_low_at = self.t;
        }
        // What the supply gives with nothing asked of it, read whenever no program runs and the
        // arm stands still: what a spray's first pace is guessed from. (Read only while a spray
        // ran, a spray started straight after connecting went by one reading at that moment;
        // the real arm read 4.1 V so and set off at 42% of its pace.)
        if matches!(self.program, Program::None) && self.resting.is_none() && !self.homing {
            let still = self
                .views
                .iter()
                .filter(|v| v.online)
                .all(|v| self.still_for(v.id) >= 0.5);
            let mut volts: Vec<f32> = self
                .views
                .iter()
                .filter(|v| v.online && v.voltage > 0.5)
                .map(|v| v.voltage)
                .collect();
            volts.sort_by(f32::total_cmp);
            // (Standing idle, what it reads is what it gives with nothing asked of it: followed
            // over a second, either way, so a supply that has been changed is found at once.)
            if let (true, Some(middle)) = (still, volts.get(volts.len() / 2)) {
                if self.supply_rest < 0.5 {
                    self.supply_rest = *middle;
                }
                self.supply_rest += (*middle - self.supply_rest) * (TICK_S / 1.0).min(1.0);
            }
        }
        match low_voltage {
            Some(v) if !self.warned_low_voltage => {
                self.warned_low_voltage = true;
                self.log(
                    &format!("The servos see only {v:.1} V: their power supply is sagging. Check that it is plugged into the board and is the one that came with the arm (5 V for 7.4 V servos, 12 V for 12 V ones)."),
                    true,
                );
            }
            // (Said once, and not again until the supply has been right for a while: a supply
            // that sinks on every stroke was otherwise said to be sagging on every stroke,
            // thousands of lines of it in an hour.)
            None if self.t - self.supply_low_at >= SUPPLY_SAID_AGAIN_S => {
                self.warned_low_voltage = false
            }
            _ => {}
        }
        if self.mode == Mode::Teleop || !self.leader_sweeping.is_empty() {
            // The leader is a sensor on its own cable: losing it must not count as losing the arm.
            if let Err(e) = self.read_leader() {
                self.lose_leader(&e.to_string());
            }
        }
        Ok(())
    }

    /// Advance every powered joint's setpoint by one step and send the goals, all in one write.
    pub(crate) fn stream(&mut self, dt: f32) -> Result<()> {
        if self.bus.is_none() {
            return Ok(());
        }
        let ids: Vec<u8> = self.joints.keys().copied().collect();
        // (A spray keeps its goals exactly where its strokes put them: nothing is added to make
        // up for a load, which would be the load of some other pose by the time it was used.)
        let quiet_program = !matches!(
            self.program,
            Program::AutoCal(_) | Program::Check(_) | Program::Spray(_)
        );
        let trimming = self.config.precise_hold && quiet_program && self.mode == Mode::Keyboard;
        let gliding = self.gliding.clone();
        let acceleration = self.stream_acceleration();
        // (Worked out before the joints are borrowed: what each servo takes for "as fast as it
        // can", and the speed a gliding goal carries, in its own units.)
        let no_limit: HashMap<u8, i32> = ids
            .iter()
            .map(|id| (*id, self.no_speed_limit(*id)))
            .collect();
        let glide_speed: HashMap<u8, i32> = ids
            .iter()
            .map(|id| {
                let vel = self.joints.get(id).map(|j| j.axis.vel.abs()).unwrap_or(0.0);
                let behind = match (self.joints.get(id), self.measured(*id)) {
                    (Some(joint), Some(here)) => ((joint.axis.pos + joint.trim - here).abs()
                        - counts(GLIDE_BEHIND_DEG))
                    .max(0.0),
                    _ => 0.0,
                };
                (
                    *id,
                    self.speed_units(
                        *id,
                        vel * GLIDE_SPARE + GLIDE_LEAST + behind * GLIDE_CATCH_UP,
                    ),
                )
            })
            .collect();
        let mut entries: Vec<(u8, Vec<u8>)> = Vec::new();
        let mut gave_up: Vec<(u8, f32)> = Vec::new();
        for id in ids {
            let Some(view) = self.view(id).cloned() else {
                continue;
            };
            let (lo, hi) = self.bounds(id);
            let lead = self
                .lead_override
                .get(&id)
                .copied()
                .unwrap_or(counts(LEAD_DEG));
            let still = self.still_for(id);
            let estop = self.estop;
            let t = self.t;
            let Some(joint) = self.joints.get_mut(&id) else {
                continue;
            };
            let measured = view.position as f32;
            if !estop {
                let step = joint.axis.step(dt, lo, hi, Some(measured), lead);
                joint.held_back = step.held_back;
            }
            if joint.axis.moving() {
                // (Asked to go somewhere: whatever was given up on is tried again.)
                joint.no_trim = false;
                joint.pushing_since = None;
            } else if trimming && still >= TRIM_AFTER_S && !joint.no_trim {
                let error = joint.axis.pos - measured;
                let most = counts(TRIM_MAX_DEG);
                if error.abs() > 1.5
                    && error.abs() <= counts(TRIM_REACH_DEG)
                    && load_percent(view.load) < 70
                {
                    joint.trim = (joint.trim + TRIM_GAIN * error * dt).clamp(-most, most);
                }
                // All the trim there is (or all its load lets it have), and still short: it is
                // not getting there (see `PUSH_SHORT_DEG`). Held where it is, without pushing.
                let spent = joint.trim.abs() >= 0.95 * most
                    || (load_percent(view.load) >= 70 && joint.trim.abs() >= counts(0.5));
                if spent && error.abs() > counts(PUSH_SHORT_DEG) {
                    let since = *joint.pushing_since.get_or_insert(t);
                    if t - since >= PUSH_GIVE_UP_S {
                        joint.axis.pos = measured;
                        joint.axis.vel = 0.0;
                        joint.trim = 0.0;
                        joint.no_trim = true;
                        joint.pushing_since = None;
                        gave_up.push((id, error.abs()));
                    }
                } else {
                    joint.pushing_since = None;
                }
            }
            // (What is given for the moment to set a joint going is spent as it is used: it
            // lasts only as long as it is given again, and a stop ends it at once.)
            if estop {
                joint.boost = 0.0;
            }
            let goal = ((joint.axis.pos + joint.trim + joint.boost).round() as i32)
                .clamp(lo as i32, hi as i32)
                .clamp(0, POSITION_MAX);
            joint.boost *= 0.7;
            if goal != joint.sent || t - joint.sent_t >= REFRESH_S {
                // A gliding joint's goal carries the speed its setpoint is going at, and a
                // quarter more so that it is there before the next one comes; the servo then
                // runs to it at that speed. Otherwise no speed: the servo goes at it as it can.
                let block = if gliding.contains(&id) && !estop && joint.axis.moving() {
                    goal_block(0, goal, glide_speed[&id])
                } else {
                    goal_block(acceleration, goal, no_limit[&id])
                };
                entries.push((id, block));
                joint.sent = goal;
                joint.sent_t = t;
            }
            let target = if joint.axis.moving() {
                Some(goal)
            } else {
                None
            };
            if let Some(v) = self.views.iter_mut().find(|v| v.id == id) {
                v.target = target;
            }
        }
        for (id, short) in gave_up {
            let name = self.name(id);
            self.log(
                &format!(
                    "{name} could not be brought the last {:.1}° to where it was asked to stand: it rests on something there, or the arm is too heavy for it there. It is held where it is, without pushing, so that it does not heat up; moving it again tries the whole way again.",
                    deg(short)
                ),
                false,
            );
        }
        if entries.is_empty() {
            return Ok(());
        }
        let bus = self.bus.as_mut().ok_or_else(|| anyhow!("not connected"))?;
        bus.sync_write(GOAL_BLOCK_START, GOAL_BLOCK_LEN, &entries)
    }

    /// Put one joint's next goal on the wire now, without waiting for the tick: a key is felt at once.
    fn kick(&mut self, id: u8) -> Result<()> {
        let Some(measured) = self.measured(id) else {
            return Ok(());
        };
        let (lo, hi) = self.bounds(id);
        let lead = counts(LEAD_DEG);
        let t = self.t;
        let Some(joint) = self.joints.get_mut(&id) else {
            return Ok(());
        };
        joint.axis.step(TICK_S, lo, hi, Some(measured), lead);
        let goal = ((joint.axis.pos + joint.trim).round() as i32)
            .clamp(lo as i32, hi as i32)
            .clamp(0, POSITION_MAX);
        joint.sent = goal;
        joint.sent_t = t;
        let (acceleration, speed) = (self.stream_acceleration(), self.no_speed_limit(id));
        let bus = self.bus.as_mut().ok_or_else(|| anyhow!("not connected"))?;
        bus.sync_write(
            GOAL_BLOCK_START,
            GOAL_BLOCK_LEN,
            &[(id, goal_block(acceleration, goal, speed))],
        )
    }

    /// A joint that is being asked to move and is standing still: say why, from what the servo reports.
    fn watch_stuck(&mut self) {
        if !matches!(self.program, Program::None | Program::Dance(_)) || self.estop {
            return;
        }
        let mut diagnoses = Vec::new();
        let ids: Vec<u8> = self.joints.keys().copied().collect();
        for id in ids {
            let still = self.still_for(id);
            let Some(view) = self.view(id).cloned() else {
                continue;
            };
            let Some(joint) = self.joints.get_mut(&id) else {
                continue;
            };
            let asked = matches!(joint.axis.drive, Drive::Jog(_) | Drive::Goto { .. });
            if !(asked && joint.held_back && still >= STUCK_AFTER_S) {
                if !joint.held_back {
                    joint.warned_stuck = false;
                }
                continue;
            }
            if joint.warned_stuck {
                continue;
            }
            joint.warned_stuck = true;
            let load = load_percent(view.load);
            let errors = describe_error(view.error);
            let cause = if view.error & 0x28 != 0 {
                "Its own protection has cut in (overload or overcurrent). Click Let go, then Hold, to reset it, and let it rest a moment."
            } else if view.voltage > 0.5 && view.voltage < LOW_VOLTAGE {
                "The servo supply is sagging. Check its plug on the board."
            } else if load >= 80 {
                "It is pushing with all it has and cannot move the load from here. Support the arm, or use a lighter pose."
            } else {
                "The servo reports nothing wrong, so look at the joint: is something in its way, or is its horn slipping on the shaft?"
            };
            diagnoses.push(format!(
                "{} is not moving: load {load}%, {:.1} V{}. {cause}",
                self.config
                    .find(id)
                    .map(|c| c.name.clone())
                    .unwrap_or_default(),
                view.voltage,
                if errors.is_empty() {
                    String::new()
                } else {
                    format!(", servo error: {errors}")
                }
            ));
        }
        for text in diagnoses {
            self.log(&text, true);
        }
    }

    /// Re-read every servo's torque register and correct our idea of who is holding; hold again what
    /// let go by itself, when that is allowed.
    fn resync_torque(&mut self) -> Result<()> {
        let ids: Vec<u8> = self
            .views
            .iter()
            .filter(|v| v.online)
            .map(|v| v.id)
            .collect();
        if ids.is_empty() {
            return Ok(());
        }
        let bus = self.bus.as_mut().ok_or_else(|| anyhow!("not connected"))?;
        let replies = bus.sync_read(&ids, REG_TORQUE_ENABLE, 1)?;
        let mut cut_out: Vec<u8> = Vec::new();
        for (id, status) in replies {
            let Some(on) = status.and_then(|s| s.params.first().map(|b| *b != 0)) else {
                continue;
            };
            if self.holding(id) && !on {
                // It let go by itself (a restart, its overload protection): stop driving it.
                self.jog_keys.remove(&id);
                self.joints.remove(&id);
                cut_out.push(id);
            }
            self.torque.insert(id, on);
            if let Some(v) = self.views.iter_mut().find(|v| v.id == id) {
                v.torque = on;
                if !on {
                    v.target = None;
                }
            }
        }
        // Still nominally on, with its overload or overcurrent protection tripped, twice running so a
        // blip is not acted on: it is pushing at a fraction of its strength until its power is cycled.
        let mut tripped: Vec<u8> = Vec::new();
        for v in &self.views {
            if v.online && self.holding(v.id) && v.error & 0x28 != 0 {
                if !self.fault_seen.insert(v.id) {
                    tripped.push(v.id);
                }
            } else {
                self.fault_seen.remove(&v.id);
            }
        }
        if matches!(self.program, Program::AutoCal(_) | Program::Check(_)) {
            return Ok(()); // they deal with faults themselves
        }
        if self.config.auto_recover {
            for id in tripped {
                if let Some(bus) = self.bus.as_mut() {
                    let _ = bus.write_u8(id, REG_TORQUE_ENABLE, 0);
                }
                self.torque.insert(id, false);
                self.jog_keys.remove(&id);
                self.joints.remove(&id);
                self.fault_seen.remove(&id);
                if !cut_out.contains(&id) {
                    cut_out.push(id);
                }
            }
        }
        let cooled: Vec<u8> = self
            .cooling
            .iter()
            .copied()
            .filter(|id| {
                self.views
                    .iter()
                    .find(|v| v.id == *id)
                    .map(|v| v.temperature < HOT_C - 5)
                    .unwrap_or(false)
            })
            .collect();
        for id in cooled {
            self.cooling.remove(&id);
            if !self.holding(id) && !cut_out.contains(&id) {
                cut_out.push(id);
            }
        }
        // Servos that had stopped answering while they were holding, and answer again. One that
        // lost its power meanwhile comes back letting go: it is held again like any that cut out.
        let back: Vec<u8> = self
            .owed_rest
            .iter()
            .copied()
            .filter(|id| self.view(*id).is_some())
            .collect();
        for id in &back {
            self.owed_rest.remove(id);
            if !self.holding(*id) && !cut_out.contains(id) {
                self.jog_keys.remove(id);
                self.joints.remove(id);
                cut_out.push(*id);
            }
        }
        let faulted: Vec<String> = cut_out.iter().map(|id| self.name(*id)).collect();
        for id in cut_out {
            self.auto_recover(id);
        }
        // Whatever went wrong with a motor, the arm ends at rest: the ones that cut out (held again
        // just now, if they could be), the ones that had stopped answering and are back, and the
        // whole arm when the board itself was gone.
        let board_back = self.rest_when_back && self.views.iter().any(|v| v.online);
        if board_back {
            self.rest_when_back = false;
        }
        if self.spray_when_back.is_some() && self.views.iter().any(|v| v.online) {
            if let Some(spray) = self.spray_when_back.take() {
                self.end_program("stopped");
                self.log(
                    &format!(
                        "The board is answering again: the spray goes on ({}).",
                        spray.figure()
                    ),
                    false,
                );
                self.program = Program::Spray(spray);
                return Ok(());
            }
        }
        if board_back && self.dance_when_back {
            self.dance_when_back = false;
            match self.start_dance() {
                Ok(()) => self.log("The board is answering again: the dance goes on.", false),
                Err(e) => {
                    self.dance_facing = None;
                    self.rest_after_fault(&format!(
                        "The board is answering again, but the dance could not go on ({e})"
                    ));
                }
            }
        } else if !faulted.is_empty() {
            self.rest_after_fault(&format!("A motor fault ({})", faulted.join(", ")));
        } else if board_back {
            self.rest_after_fault("The board is answering again");
        } else if !back.is_empty() {
            let names: Vec<String> = back.iter().map(|id| self.name(*id)).collect();
            self.rest_after_fault(&format!(
                "{} {} answering again",
                names.join(", "),
                if names.len() == 1 { "is" } else { "are" }
            ));
        }
        Ok(())
    }

    /// Servos that have stopped answering: nothing can be asked of them, so whatever the arm was
    /// doing is over and the rest of it goes to rest. They follow when they answer again.
    /// What the supply has read at its lowest over the last second or two.
    fn supply_just_now(&self) -> Option<f32> {
        let low = self.supply_lately.0.min(self.supply_lately.1);
        (low < f32::MAX).then_some(low)
    }

    /// Several motors went silent in the same tick. Why, as far as the servos' own readings
    /// of their supply just before can say: said once, with what there is to do about it.
    fn silent_together(&mut self, how_many: usize) {
        let rest = self.supply_rest;
        match self.supply_just_now() {
            Some(low) if rest > 0.5 && low < 0.87 * rest => {
                self.link.power_dips += 1;
                self.say_once(true, format!("{how_many} motors went silent in the same instant, and their supply had just read {low:.1} V (it reads {rest:.1} V with nothing asked of it). That is the servo power dipping under load, not the USB cable: the motors restart when their voltage falls too far. A long or thin lead from the supply to the board loses more volts the harder the arm works: keep the supply at the arm with a short thick lead, and let the long cable be the USB one."));
            }
            Some(low) => {
                self.link.silences += 1;
                self.say_once(true, format!("{how_many} motors went silent in the same instant with their supply steady at {low:.1} V. That points at the data, not the power: the USB cable (5 m is the most USB allows, and a plain extension lead at that length drops out; one with a repeater built in, an active cable, does not), or the lead from the board to the first motor."));
            }
            None => self.link.silences += 1,
        }
    }

    fn servos_lost(&mut self, ids: Vec<u8>) {
        if ids.len() >= 3 {
            self.silent_together(ids.len());
        }
        for id in &ids {
            if self.holding(*id) {
                self.owed_rest.insert(*id);
            }
            self.jog_keys.remove(id);
            if let Some(joint) = self.joints.get_mut(id) {
                // Its setpoint stands still while nothing is known of it.
                joint.axis.vel = 0.0;
                joint.axis.drive = Drive::Hold;
                joint.posing = false;
            }
        }
        if matches!(self.program, Program::AutoCal(_) | Program::Check(_)) {
            return; // they say so themselves
        }
        let names: Vec<String> = ids.iter().map(|id| self.name(*id)).collect();
        let what = format!(
            "{} stopped answering (its cable, or the servo power)",
            names.join(", ")
        );
        self.rest_after_fault(&what);
    }

    /// The standing rule: whatever goes wrong with a motor, the arm ends at rest. Whatever it was
    /// doing is over, and every joint that is being held and can still be driven goes to its rest
    /// pose, together and unhurried. A joint that cannot be driven (not answering, cut out and
    /// cooling) is left out and follows when it can; a joint that was free is left free. Only the
    /// stop overrides it: a stopped arm stays exactly where it is.
    pub(crate) fn rest_after_fault(&mut self, what: &str) {
        if self.bus.is_none() || matches!(self.program, Program::AutoCal(_) | Program::Check(_)) {
            return;
        }
        if matches!(self.program, Program::Spray(_)) {
            // So is the spraying: it waits for the motor, and takes up again at the pass it was on
            // (`drive_spray`).
            self.say_once(
                true,
                format!("{what}. The spray stays on: it waits, and takes up again where the pass it was on began."),
            );
            return;
        }
        if matches!(self.program, Program::Dance(_)) {
            // The dance is a latch: a fault does not switch it off. What failed is put right if
            // it can be and joins in again (`drive_dance`); the rest of the arm keeps dancing.
            self.say_once(
                true,
                format!("{what}. The dance stays on: it is put right and joins in again."),
            );
            return;
        }
        if self.estop {
            self.say_once(
                true,
                format!("{what}. The arm is stopped, so it stays where it is."),
            );
            return;
        }
        self.program = Program::None;
        let mut note = "";
        if self.mode == Mode::Teleop {
            self.mode = Mode::Keyboard;
            self.catching_up.clear();
            note = " Leader arm mode is off; press L to go back to it.";
        }
        self.jog_keys.clear();
        self.homing = false;
        self.later.clear();
        if !self.sweeping.is_empty() {
            self.stop_all();
            self.say_once(
                true,
                format!("{what}.{note} A joint is being measured by hand, so nothing moves."),
            );
            return;
        }
        let mut targets: Vec<(u8, i32)> = Vec::new();
        let mut left: Vec<String> = Vec::new();
        for (id, target) in self.rest_targets() {
            if !self.holding(id) {
                continue;
            }
            if self.view(id).is_none() || self.ensure_held(id).is_err() {
                left.push(self.name(id));
                continue;
            }
            targets.push((id, target));
        }
        // Anything held that has no rest pose to go to comes to a stand where it is.
        let going: HashSet<u8> = targets.iter().map(|t| t.0).collect();
        let others: Vec<u8> = self
            .joints
            .keys()
            .copied()
            .filter(|id| !going.contains(id))
            .collect();
        for id in others {
            let view = self.view(id).cloned();
            if let Some(joint) = self.joints.get_mut(&id) {
                if joint.axis.moving() {
                    joint.axis.release(
                        view.as_ref().map(|v| v.position as f32),
                        view.map(|v| v.speed).unwrap_or(0.0),
                    );
                }
                joint.posing = false;
            }
        }
        let waiting = match left.len() {
            0 => String::new(),
            1 => format!(" {} cannot be driven now and follows when it can.", left[0]),
            _ => format!(
                " {} cannot be driven now and follow when they can.",
                left.join(", ")
            ),
        };
        let n = targets.len();
        if n == 0 {
            self.resting = None;
            self.say_once(
                true,
                format!(
                "{what}.{note} Nothing that is being held can be driven, so nothing moves.{waiting}"
            ),
            );
            return;
        }
        match self.go_together(&targets, counts(FAULT_REST_DEG_S), true) {
            Ok(()) => {
                self.resting = Some(targets);
                self.say_once(true, format!(
                    "{what}.{note} Going back to rest: {n} joint{} together. Space stops it.{waiting}",
                    if n == 1 { "" } else { "s" }
                ));
            }
            Err(e) => {
                self.stop_all();
                self.say_once(true, format!(
                    "{what}.{note} It could not go back to rest ({e}); it is holding where it stopped."
                ));
            }
        }
    }

    /// Say something about a fault, once: a servo that comes and goes many times a minute is not
    /// said over and over.
    fn say_once(&mut self, problem: bool, text: String) {
        if self.last_fault.0 == text && self.t - self.last_fault.1 < 10.0 {
            return;
        }
        self.last_fault = (text.clone(), self.t);
        self.log(&text, problem);
    }

    fn auto_recover(&mut self, id: u8) {
        let name = self.name(id);
        if !self.config.auto_recover {
            self.log(
                &format!("{name} (servo {id}) let go by itself: a power dip or its overload protection. Hold it again when ready."),
                true,
            );
            return;
        }
        let temperature = self.view(id).map(|v| v.temperature).unwrap_or(0);
        if temperature >= HOT_C + 5 {
            if self.cooling.insert(id) {
                self.log(
                    &format!("{name} cut out and is at {temperature} °C. It is held again by itself once it is below {} °C. Support the arm meanwhile.", HOT_C - 5),
                    true,
                );
            }
            return;
        }
        let now = self.t;
        let recent = self.recoveries.entry(id).or_default();
        recent.retain(|t| now - *t < 60.0);
        if recent.len() >= RECOVERIES_PER_MINUTE {
            if self.gave_up.insert(id) {
                self.log(
                    &format!("{name} has cut out {RECOVERIES_PER_MINUTE} times in a minute: this pose asks more of it than it has. It is left free. Lighten the load or move the arm, then click Hold."),
                    true,
                );
            }
            return;
        }
        recent.push(now);
        let attempt = recent.len();
        match self.set_torque(id, true) {
            Ok(()) => self.log(
                &format!("{name} cut out (power dip or overload) and is holding again where it stopped. Fixed by itself, {attempt} of {RECOVERIES_PER_MINUTE} this minute."),
                true,
            ),
            Err(e) => self.log(&format!("{name} cut out and could not be held again: {e}"), true),
        }
    }

    /// Let go of held keys, a dance or a self-calibration when the window has stopped confirming them.
    pub(crate) fn run_watchdog(&mut self) {
        // A dance is not in this: it is a latch, and goes on with the window hidden or busy.
        let alone = matches!(self.program, Program::AutoCal(_));
        let held = alone || self.homing || self.jog_keys.values().any(|d| *d != 0);
        if held && self.t - self.keys_alive > self.watchdog_s() {
            // What the arm was doing by itself ends at rest, not half way; held keys are just let go.
            match self.program {
                Program::AutoCal(_) => {
                    self.end_program("stopped: the window went out of sight or stopped answering");
                    self.stop_all();
                    self.rest_after_fault("The arm is not left half way");
                }
                _ => {
                    self.end_program("stopped: the window went out of sight or stopped answering");
                    self.stop_all();
                    self.log("Keys let go: the window stopped answering or lost the keyboard. Nothing moves.", true);
                }
            }
        }
    }

    // -- holding, letting go, stopping -----------------------------------------------------

    pub(crate) fn set_torque(&mut self, id: u8, on: bool) -> Result<()> {
        let accel = self.accel();
        let t = self.t;
        let (acceleration, speed) = (self.stream_acceleration(), self.no_speed_limit(id));
        if on {
            // (A servo that is being held again may have lost power, and with it these.)
            self.apply_response(id);
        }
        let bus = self.bus.as_mut().ok_or_else(|| anyhow!("not connected"))?;
        if on {
            let present = decode_position(bus.read_u16(id, REG_PRESENT_POSITION)?);
            if !(0..=POSITION_MAX).contains(&present) {
                bail!("This joint reads {present}, off the servo's scale: the zero stored in it does not suit where it is. Calibrate it first (Calibrate tab), then it can be held.");
            }
            // Its goal is put where it is before it is powered, so it does not jump to an old one.
            bus.write(
                id,
                GOAL_BLOCK_START,
                &goal_block(acceleration, present, speed),
            )?;
            bus.write_u8(id, REG_TORQUE_ENABLE, 1)?;
            self.joints.insert(
                id,
                Joint {
                    axis: Axis::at(present as f32, accel),
                    trim: 0.0,
                    boost: 0.0,
                    sent: present,
                    sent_t: t,
                    held_back: false,
                    posing: false,
                    warned_stuck: false,
                    pushing_since: None,
                    no_trim: false,
                    born: t,
                },
            );
        } else {
            bus.write_u8(id, REG_TORQUE_ENABLE, 0)?;
            self.joints.remove(&id);
            self.owed_rest.remove(&id);
        }
        self.torque.insert(id, on);
        self.jog_keys.remove(&id);
        if let Some(v) = self.views.iter_mut().find(|v| v.id == id) {
            v.torque = on;
            v.target = None;
        }
        if !on && self.strength_pending.contains(&id) {
            self.apply_strength(id);
        }
        Ok(())
    }

    /// Everything that is moving slows to a stand, and nothing is asked to move again.
    pub(crate) fn stop_all(&mut self) {
        self.jog_keys.clear();
        self.homing = false;
        self.resting = None;
        self.later.clear();
        self.release_axes(|_| true);
    }

    fn release_axes(&mut self, which: impl Fn(&Joint) -> bool) {
        let ids: Vec<u8> = self.joints.keys().copied().collect();
        for id in ids {
            let view = self.view(id).cloned();
            if let Some(joint) = self.joints.get_mut(&id) {
                if which(joint) && joint.axis.moving() {
                    joint.axis.release(
                        view.as_ref().map(|v| v.position as f32),
                        view.map(|v| v.speed).unwrap_or(0.0),
                    );
                }
                if which(joint) {
                    joint.posing = false;
                }
            }
        }
    }

    /// Whatever has the arm to itself is ended, with a word about why.
    pub(crate) fn end_program(&mut self, why: &str) {
        match std::mem::take(&mut self.program) {
            Program::None => {}
            Program::Dance(_) => {}
            Program::Spray(_) => self.after_spray(),
            Program::Check(_) => {
                if let Some(report) = self.health.as_mut() {
                    report.running = false;
                    report.checking.clear();
                }
            }
            Program::AutoCal(cal) => self.abandon_autocal(cal, why),
        }
    }

    /// The emergency stop: every joint that is moving is told to be where it is, now, with no ramp.
    fn hard_stop(&mut self) -> Result<()> {
        // A spray is not ended by the stop. It is put on hold, and carries on from where it
        // was when the stop is cleared.
        let mut held = match std::mem::take(&mut self.program) {
            Program::Spray(spray) => Some(spray),
            other => {
                self.program = other;
                None
            }
        };
        let carrying: Vec<u8> = held
            .as_ref()
            .map(|spray| spray.tool_joints().to_vec())
            .unwrap_or_default();
        self.spray_stopped = None;
        self.gliding.clear();
        self.end_program("stopped");
        self.jog_keys.clear();
        self.homing = false;
        self.resting = None;
        self.later.clear();
        // Stopped means stopped: nothing is owed a move to rest afterwards.
        self.owed_rest.clear();
        self.rest_when_back = false;
        self.dance_when_back = false;
        self.spray_when_back = None;
        self.dance_facing = None;
        let ids: Vec<u8> = self.joints.keys().copied().collect();
        for id in ids {
            let measured = self.measured(id);
            if let (Some(joint), Some(measured)) = (self.joints.get_mut(&id), measured) {
                joint.posing = false;
                if joint.axis.moving() {
                    // (A controlled stop: the joint is held where it will have come to a
                    // stand, `COAST_S` of its speed on from where it was read and no further
                    // than it was being sent. Held at where it was read, a joint on the move
                    // runs past that and is pulled back: a jolt at every stop.)
                    let on = if self.coasting {
                        let ahead = joint.axis.pos - measured;
                        let run = joint.axis.vel * COAST_S;
                        if run > 0.0 {
                            run.min(ahead.max(0.0))
                        } else {
                            run.max(ahead.min(0.0))
                        }
                    } else {
                        0.0
                    };
                    joint.axis.freeze(measured + on);
                    // (What holds a spraying joint up against the weight of the arm stays: it
                    // is to stand where it is, not sink from there.)
                    if !carrying.contains(&id) {
                        joint.trim = 0.0;
                    }
                }
            }
        }
        // Not stepped while stopped, but the frozen goals go out at once.
        let was = self.estop;
        self.estop = true;
        let sent = self.stream(TICK_S);
        self.estop = was;
        if let Some(spray) = held.as_mut() {
            self.after_spray();
            spray.stopped();
        }
        self.spray_stopped = held;
        sent
    }

    fn release_everything(&mut self) {
        if let Some(bus) = self.bus.as_mut() {
            for (id, on) in self.torque.iter_mut() {
                if *on {
                    let _ = bus.write_u8(*id, REG_TORQUE_ENABLE, 0);
                    *on = false;
                }
            }
        }
        self.joints.clear();
        self.jog_keys.clear();
        self.owed_rest.clear();
        for v in &mut self.views {
            v.torque = false;
            v.target = None;
        }
    }

    /// Make sure a joint is powered before it is driven.
    fn ensure_held(&mut self, id: u8) -> Result<()> {
        if self.view(id).is_none() {
            bail!("{} is not answering.", self.name(id));
        }
        if !self.holding(id) || !self.joints.contains_key(&id) {
            self.set_torque(id, true)?;
        }
        Ok(())
    }

    /// Send joints to places so that they leave together and arrive together.
    pub(crate) fn go_together(
        &mut self,
        targets: &[(u8, i32)],
        top: f32,
        posing: bool,
    ) -> Result<()> {
        let mut plan: Vec<(u8, f32, f32)> = Vec::new();
        for (id, target) in targets {
            if self.view(*id).is_none() {
                continue;
            }
            self.ensure_held(*id)?;
            let from = self
                .joints
                .get(id)
                .map(|j| j.axis.pos)
                .unwrap_or(*target as f32);
            plan.push((*id, *target as f32, *target as f32 - from));
        }
        let distances: Vec<f32> = plan.iter().map(|p| p.2).collect();
        let top = self.tool_speed_ceiling(&plan, top);
        let speeds = together(&distances, top, counts(5.0));
        for ((id, target, _), speed) in plan.into_iter().zip(speeds) {
            if let Some(joint) = self.joints.get_mut(&id) {
                joint.axis.drive = Drive::Goto { target, speed };
                joint.posing = posing;
            }
        }
        Ok(())
    }

    /// The speed (counts a second) for the joint with furthest to go in a move of several joints
    /// together, no faster than `top`, at which the tip of the tool goes no faster than
    /// `AUTO_TOOL_M_S` anywhere on the way. Worked out from the arm's model, when the arm is
    /// calibrated enough to have one; otherwise `top` as it is.
    fn tool_speed_ceiling(&self, plan: &[(u8, f32, f32)], top: f32) -> f32 {
        let Ok((geometry, _)) = spray::geometry_of(&self.config) else {
            return top;
        };
        let ids = geometry.ids();
        if !plan
            .iter()
            .any(|(id, _, gone)| ids.contains(id) && gone.abs() > 0.5)
        {
            return top;
        }
        // Where the four joints are now, and where the move takes each.
        let mut from = [0.0f32; 4];
        let mut gone = [0.0f32; 4];
        for (k, id) in ids.iter().enumerate() {
            let Some(joint) = self.joints.get(id) else {
                return top;
            };
            from[k] = joint.axis.pos;
            if let Some((_, _, d)) = plan.iter().find(|p| p.0 == *id) {
                gone[k] = *d;
            }
        }
        let longest = plan.iter().fold(0.0f32, |a, p| a.max(p.2.abs()));
        if longest <= 0.0 {
            return top;
        }
        // How far the tip goes for each tenth of the move, at its worst.
        const SHARES: usize = 20;
        let tip = |s: f32| {
            let at: [f32; 4] = std::array::from_fn(|k| from[k] + gone[k] * s);
            spray::skeleton(geometry.angles(at))[4]
        };
        let mut most = 0.0f32;
        let mut before = tip(0.0);
        for n in 1..=SHARES {
            let here = tip(n as f32 / SHARES as f32);
            let d = ((here[0] - before[0]).powi(2)
                + (here[1] - before[1]).powi(2)
                + (here[2] - before[2]).powi(2))
            .sqrt();
            most = most.max(d * SHARES as f32);
            before = here;
        }
        if most <= 1e-6 {
            return top;
        }
        // The move takes longest/top seconds, and the tip goes `most` metres per whole move at
        // its fastest share of it. (A servo runs a little faster than its setpoint while it
        // catches up after the start: some margin is kept for that.)
        top.min(longest * AUTO_TOOL_M_S * 0.88 / most)
    }

    /// Where Rest takes each joint: its saved rest pose, or failing that its zero.
    pub(crate) fn rest_targets(&self) -> Vec<(u8, i32)> {
        self.config.rest_targets()
    }

    /// A Rest under way: notice when it is over, and say how it went. It holds nothing up meanwhile.
    fn watch_rest(&mut self) {
        let Some(targets) = self.resting.clone() else {
            return;
        };
        // A joint on its way that has come up against something is let be where it is.
        let ids: Vec<u8> = targets.iter().map(|t| t.0).collect();
        for id in &ids {
            let still = self.still_for(*id);
            let view = self.view(*id).cloned();
            if let Some(joint) = self.joints.get_mut(id) {
                if joint.posing && joint.held_back && still >= 1.0 {
                    joint.axis.release(view.map(|v| v.position as f32), 0.0);
                    joint.posing = false;
                }
            }
        }
        let under_way = ids.iter().any(|id| {
            self.joints
                .get(id)
                .map(|j| j.posing && matches!(j.axis.drive, Drive::Goto { .. }))
                .unwrap_or(false)
        });
        let settled = ids.iter().all(|id| self.still_for(*id) >= 0.2);
        if under_way || !settled {
            return;
        }
        self.resting = None;
        for id in &ids {
            if let Some(joint) = self.joints.get_mut(id) {
                joint.posing = false;
            }
        }
        let worst = targets
            .iter()
            .filter_map(|(id, target)| {
                self.measured(*id)
                    .map(|m| (*id, (m - *target as f32).abs()))
            })
            .fold(None, |a: Option<(u8, f32)>, b| match a {
                Some(a) if a.1 >= b.1 => Some(a),
                _ => Some(b),
            });
        match worst.filter(|w| w.1 > counts(5.0)) {
            Some((id, short)) => {
                let name = self.name(id);
                self.log(
                    &format!(
                        "Rest: {name} is {:.0}° short of its rest pose. The others are there.",
                        deg(short)
                    ),
                    true,
                );
            }
            None => self.log("At rest.", false),
        }
        // Whatever did not get to its rest pose is held where it stopped, not pushed on towards
        // it: at rest it may be held for hours, with the program closed and nothing watching.
        for (id, target) in &targets {
            if self
                .measured(*id)
                .is_some_and(|m| (m - *target as f32).abs() > counts(REST_GIVE_DEG))
            {
                self.hold_where_it_stands(*id);
            }
        }
    }

    /// Hold a standing joint where it is, not where it was asked to be, with no trim, until it
    /// is next moved (see `PUSH_SHORT_DEG`).
    pub(crate) fn hold_where_it_stands(&mut self, id: u8) {
        let Some(here) = self.measured(id) else {
            return;
        };
        if let Some(joint) = self.joints.get_mut(&id) {
            if joint.axis.moving() {
                return;
            }
            joint.axis.pos = here;
            joint.axis.vel = 0.0;
            joint.trim = 0.0;
            joint.boost = 0.0;
            joint.no_trim = true;
            joint.pushing_since = None;
        }
    }

    fn run_later(&mut self) {
        let due: Vec<Later> = {
            let now = self.t;
            let (due, keep): (Vec<Later>, Vec<Later>) = std::mem::take(&mut self.later)
                .into_iter()
                .partition(|l| l.at <= now);
            self.later = keep;
            due
        };
        for l in due {
            if l.release {
                let _ = self.set_torque(l.id, false);
            } else if let Some(joint) = self.joints.get_mut(&l.id) {
                joint.axis.drive = Drive::Goto {
                    target: l.target,
                    speed: counts(60.0),
                };
            }
        }
    }

    fn run_program(&mut self) -> Result<()> {
        match std::mem::take(&mut self.program) {
            Program::None => {}
            Program::Dance(mut dance) => {
                if self.drive_dance(&mut dance) {
                    self.program = Program::Dance(dance);
                }
            }
            Program::Spray(mut spray) => {
                if self.drive_spray(&mut spray) {
                    self.program = Program::Spray(spray);
                }
            }
            Program::Check(mut check) => {
                if self.drive_check(&mut check) {
                    self.program = Program::Check(check);
                }
            }
            Program::AutoCal(mut cal) => match self.drive_autocal(&mut cal) {
                Ok(true) => self.program = Program::AutoCal(cal),
                Ok(false) => {}
                Err(e) => {
                    // A step that failed (a write the servo refused, a board that hiccupped) ends it
                    // there, with whatever was moving brought to a stand.
                    self.abandon_autocal(cal, &format!("stopped: {e}"));
                    self.stop_all();
                    self.rest_after_fault("The arm is not left half way");
                }
            },
        }
        Ok(())
    }

    /// Where a dancing joint should be at the time `now`, in counts: the middle of its travel with
    /// the move that is playing on top of it, eased into from where the joint stood when it joined
    /// (at the start of the dance, or coming back into it after something went wrong).
    fn dance_target(frame: &DanceFrame, dancer: &Dancer, now: f64) -> f32 {
        let ease = |x: f32| {
            let x = x.clamp(0.0, 1.0);
            x * x * (3.0 - 2.0 * x)
        };
        let seconds = (now - frame.began) as f32;
        // The music starts half way through the walk in, quietly, and is at full swing 2 s later.
        let playing = (seconds - frame.walk_in * 0.5).max(0.0);
        let swell = ease(playing / 2.0);
        let (pose, _) = crate::dance::pose(crate::dance::genre(frame.genre), playing / frame.beat);
        let role = dancer.role;
        // Moves written about the stance are danced about `middle`; moves written in shares of
        // the travel, about the middle of the travel. One fades into the other with the moves.
        let centre = dancer.middle + (dancer.mid - dancer.middle) * pose.share[role];
        let full = centre
            + swell
                * frame.calm
                * dancer.sense
                * (dancer.scale * counts(pose.deg[role]) + dancer.room * pose.travel[role]);
        let full = full
            .max(dancer.limit.0)
            .min(dancer.limit.1.max(dancer.limit.0));
        let joined = ease((now - dancer.since) as f32 / dancer.walk);
        dancer.from + (full - dancer.from) * joined
    }

    /// May a joint that was given up on be held again yet? Not while it is too hot, and not more
    /// often than the recoveries allowed in a minute.
    fn may_recover(&self, id: u8) -> bool {
        let cool = self
            .view(id)
            .map(|v| v.temperature < HOT_C + 5)
            .unwrap_or(false);
        let recent = self
            .recoveries
            .get(&id)
            .map(|times| times.iter().filter(|t| self.t - **t < 60.0).count())
            .unwrap_or(0);
        cool && recent < RECOVERIES_PER_MINUTE
    }

    /// One tick of the dance: every dancing joint is told where the dance has it now and how fast it
    /// is going there. The dance is a latch: nothing that goes wrong switches it off. A joint that
    /// cuts out, stops answering or is let go drops out while the others carry on, is put right
    /// if it can be, and walks back in from wherever it stands; a hot servo makes the whole dance
    /// smaller until it has cooled; a joint that cannot get where it is sent is said so and the
    /// dance goes on. It always returns true: only being switched off ends it.
    fn drive_dance(&mut self, dance: &mut Dance) -> bool {
        let now = self.t;
        let seconds = (now - dance.began) as f32;
        // Heat: half the size is roughly half the speed and a quarter of the work.
        let hottest = dance
            .dancers
            .iter()
            .filter_map(|d| self.view(d.id).map(|v| (v.temperature, d.id)))
            .max();
        if let Some((temperature, id)) = hottest {
            if !dance.hot && temperature >= HOT_C {
                dance.hot = true;
                let name = self.name(id);
                self.log(
                    &format!("{name} is at {temperature} °C: the dance goes on at half size until it has cooled below {} °C.", HOT_C - 5),
                    true,
                );
            } else if dance.hot && temperature < HOT_C - 5 {
                dance.hot = false;
                self.log("Cooled down: the dance is back to full size.", false);
            }
        }
        let want = if dance.hot { 0.5 } else { 1.0 };
        dance.calm += (want - dance.calm).clamp(-0.25 * TICK_S, 0.25 * TICK_S);
        let frame = dance.frame();
        let playing = (seconds - dance.walk_in * 0.5).max(0.0);
        dance.figure = if seconds < dance.walk_in {
            "warming up"
        } else {
            crate::dance::pose(crate::dance::genre(dance.genre), playing / dance.beat).1
        };
        // Fast enough for anything in the show, with room to catch up; never faster.
        let limit = counts(280.0);
        let h = 0.004;
        for dancer in dance.dancers.iter_mut() {
            let id = dancer.id;
            let online = self.view(id).is_some();
            let born = if online && self.holding(id) {
                self.joints.get(&id).map(|j| (j.born, j.axis.pos))
            } else {
                None
            };
            let Some((born, standing)) = born else {
                if !dancer.out {
                    dancer.out = true;
                    let name = self.name(id);
                    let why = if !online {
                        "it stopped answering"
                    } else if self.cooling.contains(&id) {
                        "it cut out too hot and is cooling down"
                    } else if self.gave_up.contains(&id) {
                        "it cut out too often and is being given a minute"
                    } else {
                        "it is not being held"
                    };
                    self.log(
                        &format!("{name} has dropped out of the dance: {why}. The dance goes on, and it joins in again as soon as it can."),
                        true,
                    );
                }
                // One that was given up on is tried again as soon as it may be.
                if online && self.gave_up.contains(&id) && self.may_recover(id) {
                    self.gave_up.remove(&id);
                    self.auto_recover(id);
                }
                continue;
            };
            if dancer.out || born != dancer.born {
                // Back (or held again in between): it walks in from where it stands, at 90 °/s at
                // most, rather than being thrown at where the dance has got to.
                dancer.from = standing;
                dancer.since = now;
                dancer.walk = 0.01;
                let ahead = Self::dance_target(&frame, dancer, now + 1.0);
                dancer.walk = ((ahead - standing).abs() / counts(90.0)).max(1.0);
                dancer.born = born;
                if dancer.out {
                    dancer.out = false;
                    let name = self.name(id);
                    self.log(&format!("{name} is back in the dance."), false);
                }
            }
            let target = Self::dance_target(&frame, dancer, now);
            // Sent somewhere it cannot get (something in its way, or too heavy for it there): it
            // is not left pushing, and not sent into it again and again. It is kept three degrees
            // short of where it stopped, on that side, for as long as this dance is on, and the
            // dance goes on with the room it has. Switching the dance off and on (or choosing
            // another) gives it the whole of its travel to try again.
            // (A servo whose protection has tripped is not in something's way: it is put right.)
            let sound = self.view(id).map(|v| v.error & 0x28 == 0).unwrap_or(false);
            // (And once is enough: it is given a second to back away before it is judged again.)
            let blocked = sound
                && now - dancer.met > 1.0
                && self.joints.get(&id).map(|j| j.held_back).unwrap_or(false)
                && self.still_for(id) >= DANCE_STUCK_AFTER_S;
            if let (true, Some(here)) = (blocked, self.measured(id)) {
                dancer.met = now;
                let short = deg((target - here).abs());
                // The room it has only ever gets smaller. Held on both sides, it has none: it
                // stands where it is, pushing at nothing.
                if target >= here {
                    dancer.limit.1 = here - counts(3.0);
                } else {
                    dancer.limit.0 = here + counts(3.0);
                }
                if dancer.limit.0 > dancer.limit.1 {
                    dancer.limit = (here, here);
                }
                if now - dancer.nagged > 30.0 {
                    dancer.nagged = now;
                    let name = self.name(id);
                    self.log(
                        &format!("{name} stopped at {:.0}°, {short:.0}° short of where the dance was taking it: something is in its way, or it is too heavy for it there. It is kept short of that while this dance is on (switch Dance off and on to try the whole way again), and the dance goes on.", self.config.find(id).map(|c| c.degrees_of(here as i32)).unwrap_or(0.0)),
                        true,
                    );
                }
            }
            let target = Self::dance_target(&frame, dancer, now);
            let vel = (Self::dance_target(&frame, dancer, now + h)
                - Self::dance_target(&frame, dancer, now - h))
                / (2.0 * h as f32);
            if let Some(joint) = self.joints.get_mut(&id) {
                joint.posing = false;
                joint.axis.drive = Drive::Follow { target, vel, limit };
            }
        }
        true
    }

    /// Begin the chosen dance from wherever the arm is (another dance included).
    fn start_dance(&mut self) -> Result<()> {
        self.require_free_arm("dance with")?;
        // Only calibrated joints dance: the dance is written around the middle of each
        // joint's travel, and kept inside it.
        let order = self.config.ids();
        let genre = crate::dance::genre(self.config.dance_genre);
        let reach = crate::dance::reach(genre);
        // The way the arm is facing is the way it dances: the base dances around where it stands
        // when the dance begins, not around the middle of its travel. A dance taking over from
        // another keeps the facing that one had.
        let kept = self.dance_facing.take();
        let facing: Option<f32> = match &self.program {
            Program::Dance(d) => d.dancers.iter().find(|x| x.role == 0).map(|x| x.middle),
            _ if kept.is_some() => kept,
            _ => order.first().and_then(|id| {
                self.joints
                    .get(id)
                    .map(|j| j.axis.pos)
                    .or(self.measured(*id))
            }),
        };
        let mut turned_in = 0.0f32;
        #[allow(clippy::type_complexity)]
        let mut cast: Vec<(u8, usize, f32, f32, f32, (f32, f32))> = Vec::new();
        for (role, id) in order.iter().enumerate().take(reach.len()) {
            let Some(cal) = self.config.find(*id).cloned() else {
                continue;
            };
            if !cal.calibrated {
                continue;
            }
            let (lo, hi) = if cal.free_rotation {
                (0.0, POSITION_MAX as f32)
            } else {
                (cal.min_counts as f32, cal.max_counts as f32)
            };
            if (hi - lo) / 2.0 - counts(4.0) < counts(8.0) {
                continue;
            }
            let mut middle = (lo + hi) / 2.0;
            if let (0, Some(here)) = (role, facing) {
                // Facing an end of its travel, it is turned in just far enough to have room for
                // most of the dance (the rest is taken off the size of its moves, below).
                let keep = (counts(reach[0] * 0.6) + counts(4.0)).min((hi - lo) / 2.0);
                middle = here.clamp(lo + keep, hi - keep);
                turned_in = deg((middle - here).abs());
            }
            // Four degrees kept clear of each end.
            let room = (middle - lo).min(hi - middle) - counts(4.0);
            let scale = if reach[role] > 0.0 {
                (deg(room) / reach[role]).clamp(0.0, 1.0)
            } else {
                1.0
            };
            let sense = if cal.inverted { -1.0 } else { 1.0 };
            cast.push((*id, role, middle, scale, sense, (lo, hi)));
        }
        if cast.is_empty() {
            bail!("The dance is written around the middle of each joint's travel, so it needs a calibrated arm. Calibrate tab first.");
        }
        // Another dance already going is not stopped first: the new one takes over from it in mid-step.
        let taking_over = matches!(self.program, Program::Dance(_));
        if !taking_over {
            self.end_program("stopped");
            self.stop_all();
        }
        let mut dancers = Vec::new();
        let mut furthest = 0.0f32;
        let mut lowest = f32::MAX;
        for (id, role, middle, scale, sense, (lo, hi)) in cast {
            // A joint that cannot be held just now (not answering, off its scale) is cast all the
            // same, and joins in when it can.
            let held = self.view(id).is_some() && self.ensure_held(id).is_ok();
            let (from, born) = match self.joints.get(&id) {
                Some(joint) if held => (joint.axis.pos, joint.born),
                _ => (self.measured(id).unwrap_or(middle), -1.0),
            };
            if held {
                furthest = furthest.max((middle - from).abs());
            }
            let volts = self.view(id).map(|v| v.voltage).unwrap_or(0.0);
            if volts > 0.5 {
                lowest = lowest.min(volts);
            }
            dancers.push(Dancer {
                id,
                role,
                from,
                middle,
                scale,
                sense,
                since: self.t,
                walk: 2.0,
                born,
                out: !held,
                nagged: -1000.0,
                met: -1000.0,
                mid: (lo + hi) / 2.0,
                room: ((hi - lo) / 2.0 - counts(4.0)).max(0.0),
                limit: (lo + counts(4.0), hi - counts(4.0)),
            });
        }
        // Each dance has its own tempo, played a little slower where the servos are on 5 V.
        let beat = genre.beat
            * if lowest < 6.5 {
                crate::dance::SLOW_ON_FIVE_VOLTS
            } else {
                1.0
            };
        // An unhurried walk to the middle of the travel, at 60 °/s for the joint furthest away.
        let walk_in = (furthest / counts(60.0)).max(2.0);
        // The moves that take a joint from end to end are written for the whole of its travel,
        // whatever that is on this arm. A joint with so much of it that going all the way in time
        // would ask more speed than it may be asked for goes as far as that speed allows.
        let widest = crate::dance::travel_rate(genre);
        for dancer in dancers.iter_mut() {
            dancer.walk = walk_in;
            let rate = widest[dancer.role];
            if rate > 0.0 {
                let most = counts(crate::dance::BUDGET[dancer.role].0) * beat / rate;
                dancer.room = dancer.room.min(most);
            }
        }
        let n = dancers.iter().filter(|d| !d.out).count();
        if n == 0 && !taking_over {
            bail!("None of the arm's joints can be held just now, so there is nothing to dance with. Check the servo power and the cables.");
        }
        self.keys_alive = self.t;
        self.program = Program::Dance(Dance {
            dancers,
            genre: self.config.dance_genre,
            began: self.t,
            beat,
            walk_in,
            figure: "warming up",
            calm: 1.0,
            hot: false,
        });
        self.log(
            &if taking_over {
                format!("Dance: {}.", genre.name)
            } else {
                format!(
                    "Dancing {}, facing the way it stands{}: {n} joint{}, round and round until it is switched off; then it goes back to rest. Space stops it dead.",
                    genre.name,
                    if turned_in >= 1.0 {
                        format!(" (turned in {turned_in:.0}° from the end of its travel, for room to move)")
                    } else {
                        String::new()
                    },
                    if n == 1 { "" } else { "s" }
                )
            },
            false,
        );
        Ok(())
    }

    /// The dance is over: every joint goes from whatever it was doing straight to its rest pose,
    /// together, without stopping first.
    fn rest_after_dance(&mut self, why: &str, problem: bool) {
        if problem {
            // Something went wrong: the same way back as after any fault.
            self.program = Program::None;
            self.rest_after_fault(&format!("Dance {why}"));
            return;
        }
        self.jog_keys.clear();
        self.homing = false;
        self.later.clear();
        let targets = self.rest_targets();
        let top = self.jog_speed().max(counts(REST_MIN_DEG_S));
        match self.go_together(&targets, top, true) {
            Ok(()) => {
                self.resting = Some(targets);
                self.log(&format!("Dance {why}. Going back to rest."), problem);
            }
            Err(e) => {
                self.stop_all();
                self.log(&format!("Dance {why}. It could not go back to rest ({e}); it is holding where it stopped."), true);
            }
        }
    }

    /// The follower goes where the leader is.
    fn follow_leader(&mut self) -> Result<()> {
        let Some(leader) = self.config.leader.clone() else {
            return Ok(());
        };
        let fast = counts(400.0);
        let gentle = self.jog_speed().max(counts(REST_MIN_DEG_S));
        for (index, pair) in leader.pairs.iter().enumerate() {
            let Some(cal) = self.config.servos.get(index).cloned() else {
                continue;
            };
            if pair.leader.id == 0 || !pair.leader.calibrated || !cal.calibrated {
                continue;
            }
            let Some(lv) = self
                .leader_views
                .iter()
                .find(|v| v.id == pair.leader.id && v.online)
            else {
                continue;
            };
            let target = map_pair(&pair.leader, &cal, pair.mode, lv.position) as f32;
            if self.view(cal.id).is_none() {
                continue;
            }
            self.ensure_held(cal.id)?;
            let measured = self.measured(cal.id).unwrap_or(target);
            // After a stop or a mode change the follower walks to the leader; once there, it follows.
            if self.catching_up.contains(&cal.id) && (measured - target).abs() < counts(3.0) {
                self.catching_up.remove(&cal.id);
            }
            let speed = if self.catching_up.contains(&cal.id) {
                gentle
            } else {
                fast
            };
            if let Some(joint) = self.joints.get_mut(&cal.id) {
                joint.axis.drive = Drive::Goto { target, speed };
            }
        }
        Ok(())
    }

    // -- the check that repairs what it can ------------------------------------------------

    pub(crate) fn health_line(&mut self, id: u8, verdict: Verdict, text: String) {
        let name = self.name(id);
        let report = self.health.get_or_insert_with(HealthReport::default);
        report.lines.push(HealthLine {
            id,
            name,
            verdict,
            text,
        });
    }

    /// Begin checking one joint: repair what can be repaired, then ask it to move a little.
    fn start_exam(&mut self, id: u8) -> Option<Exam> {
        const SILENT: &str = "is not answering. Check that its cable is pushed in at both ends and that the servo power is on. Nothing can be repaired on a servo that cannot be reached.";
        let Some(view) = self.view(id).cloned() else {
            self.health_line(id, Verdict::NeedsYou, SILENT.into());
            return None;
        };
        let was_holding = self.holding(id);
        let mut fixed = match self.repair_settings(id, true) {
            Ok(fixed) => fixed,
            Err(e) => {
                self.health_line(
                    id,
                    Verdict::NeedsYou,
                    format!("stopped answering during the check ({e}). Check its cable."),
                );
                return None;
            }
        };
        // A protection that has cut in is reset by taking the servo's power off and on.
        if view.error & 0x2C != 0 {
            let _ = self.set_torque(id, false);
            fixed.push(format!(
                "its protection had cut in ({}); it has been reset",
                describe_error(view.error)
            ));
        }
        if self.strength_pending.contains(&id) {
            let _ = self.set_torque(id, false);
            fixed.push("its tuning was waiting to be written; it is written".into());
        }
        self.recoveries.remove(&id);
        self.gave_up.remove(&id);
        let prefix = |fixed: &[String]| {
            if fixed.is_empty() {
                String::new()
            } else {
                format!("Repaired: {}. But it ", fixed.join("; "))
            }
        };
        if view.temperature >= HOT_C + 5 {
            let text = format!(
                "{}is at {} °C, too hot to test. Let it cool for a few minutes and check again.",
                prefix(&fixed),
                view.temperature
            );
            self.health_line(id, Verdict::NeedsYou, text);
            return None;
        }
        if view.voltage > 0.5 && view.voltage < LOW_VOLTAGE {
            let text = format!("{}sees only {:.1} V: the servo power supply is sagging. Check that it is plugged into the board and is strong enough (the stock one is 5 V for 7.4 V servos, 12 V for 12 V ones).", prefix(&fixed), view.voltage);
            self.health_line(id, Verdict::NeedsYou, text);
            return None;
        }
        if !(0..=POSITION_MAX).contains(&view.position) {
            let text = format!("{}reads {}, off the servo's scale: the zero stored in it does not suit where it is. Calibrate it again (Calibrate tab).", prefix(&fixed), view.position);
            self.health_line(id, Verdict::NeedsYou, text);
            return None;
        }
        // The test: hold, then a few degrees towards the side with more room, and back.
        if let Err(e) = self.set_torque(id, true) {
            self.health_line(
                id,
                Verdict::NeedsYou,
                format!("{}could not be powered ({e}).", prefix(&fixed)),
            );
            return None;
        }
        let start = self
            .joints
            .get(&id)
            .map(|j| j.axis.pos)
            .unwrap_or(view.position as f32);
        let (lo, hi) = self.bounds(id);
        let swing = counts(EXAM_SWING_DEG);
        let target = if hi - start >= start - lo {
            (start + swing).min(hi)
        } else {
            (start - swing).max(lo)
        };
        if (target - start).abs() < swing / 2.0 {
            let (verdict, text) = if fixed.is_empty() {
                (
                    Verdict::Good,
                    "answers and reports no fault. It has no room to be moved for a test."
                        .to_string(),
                )
            } else {
                (Verdict::Fixed, format!("Repaired: {}.", fixed.join("; ")))
            };
            self.health_line(id, verdict, text);
            if !was_holding {
                let _ = self.set_torque(id, false);
            }
            return None;
        }
        if let Some(joint) = self.joints.get_mut(&id) {
            joint.axis.drive = Drive::Goto {
                target,
                speed: counts(60.0),
            };
        }
        Some(Exam {
            id,
            stage: ExamStage::Out,
            since: self.t,
            start,
            was_holding,
            fixed,
            moved: 0.0,
            load: 0,
        })
    }

    /// One tick of the check. False when it is over.
    fn drive_check(&mut self, check: &mut Check) -> bool {
        let Some(mut exam) = check.exam.take() else {
            return match check.queue.pop_front() {
                Some(id) => {
                    let name = self.name(id);
                    if let Some(report) = self.health.as_mut() {
                        report.checking = name;
                    }
                    check.exam = self.start_exam(id);
                    true
                }
                None => {
                    let (fixed, needs) = match self.health.as_mut() {
                        Some(report) => {
                            report.running = false;
                            report.checking.clear();
                            (
                                report
                                    .lines
                                    .iter()
                                    .filter(|l| l.verdict == Verdict::Fixed)
                                    .count(),
                                report
                                    .lines
                                    .iter()
                                    .filter(|l| l.verdict == Verdict::NeedsYou)
                                    .count(),
                            )
                        }
                        None => (0, 0),
                    };
                    self.log(
                        &match (fixed, needs) {
                            (0, 0) => "Arm checked: every joint works.".to_string(),
                            (f, 0) => format!("Arm checked: {f} joint{} repaired, all working now.", if f == 1 { "" } else { "s" }),
                            (f, n) => format!("Arm checked: {f} repaired, {n} need{} you. The list says what to do.", if n == 1 { "s" } else { "" }),
                        },
                        needs > 0,
                    );
                    false
                }
            };
        };
        let id = exam.id;
        let Some(view) = self.view(id).cloned() else {
            self.health_line(
                id,
                Verdict::NeedsYou,
                "stopped answering during the check. Check its cable.".into(),
            );
            return true;
        };
        let off = (view.position as f32 - exam.start).abs();
        exam.moved = exam.moved.max(off);
        exam.load = exam.load.max(load_percent(view.load));
        let waited = self.t - exam.since;
        match exam.stage {
            ExamStage::Out => {
                if off >= counts(EXAM_SWING_DEG) - 4.0 || waited >= 0.7 {
                    if let Some(joint) = self.joints.get_mut(&id) {
                        joint.axis.drive = Drive::Goto {
                            target: exam.start,
                            speed: counts(60.0),
                        };
                    }
                    exam.stage = ExamStage::Back;
                    exam.since = self.t;
                }
                check.exam = Some(exam);
            }
            ExamStage::Back => {
                if off > 2.0 && waited < 0.7 {
                    check.exam = Some(exam);
                    return true;
                }
                // Over. The joint is left as it was found: holding, or free.
                if !exam.was_holding {
                    let _ = self.set_torque(id, false);
                }
                let works = exam.moved >= counts(EXAM_SWING_DEG) / 2.0;
                let (verdict, text) = match (works, exam.fixed.is_empty()) {
                    (true, true) => (Verdict::Good, "works: it moved when asked.".to_string()),
                    (true, false) => (
                        Verdict::Fixed,
                        format!("works again. Repaired: {}.", exam.fixed.join("; ")),
                    ),
                    (false, _) => {
                        let errors = describe_error(view.error);
                        (
                            Verdict::NeedsYou,
                            format!(
                                "{}did not move when asked (it pushed with {}% of its strength{}). The servo is powered and answering, so this is not a setting: something is holding the joint, its horn is slipping on the shaft, or its gears or motor are worn out. Turn the joint by hand with the power off: if it turns freely, the servo needs replacing.",
                                if exam.fixed.is_empty() { String::new() } else { format!("Repaired: {}. But it ", exam.fixed.join("; ")) },
                                exam.load,
                                if errors.is_empty() { String::new() } else { format!("; it reports: {errors}") }
                            ),
                        )
                    }
                };
                self.health_line(id, verdict, text);
            }
        }
        true
    }

    // -- commands -------------------------------------------------------------------------

    fn require_free_arm(&self, what: &str) -> Result<()> {
        if self.estop {
            bail!("Stopped: clear the stop first.");
        }
        if self.mode != Mode::Keyboard {
            bail!("Switch to Keyboard first (press L).");
        }
        if self.bus.is_none() {
            bail!("No board is connected, so there is nothing to {what} yet. Plug the board in by USB and switch the servo power on.");
        }
        Ok(())
    }

    pub(crate) fn handle(&mut self, cmd: Command) -> Result<()> {
        if matches!(self.program, Program::AutoCal(_)) {
            // The arm is moving by itself and writing its own settings: the stop, and nothing else.
            match &cmd {
                Command::KeysAlive
                // (The window's own housekeeping: nobody asked for anything.)
                | Command::WindowPace(_)
                | Command::Note(..)
                | Command::Estop(_)
                | Command::Lidar(_)
                | Command::Disconnect
                | Command::Shutdown => {}
                Command::Jog { .. }
                | Command::SetSpeed(_)
                | Command::SetFine(_)
                | Command::Home(_)
                | Command::Dance(false)
                | Command::AutoCalibrateNow
                | Command::AutoCalibrateNotNow
                | Command::SelfCalibrate => return Ok(()),
                _ => bail!("The arm is calibrating itself. Press Space to stop it first."),
            }
        }
        if matches!(self.program, Program::Dance(_) | Program::Spray(_)) {
            // A latch: only being switched off (or Rest, or the stop) ends the dance. A key that
            // is brushed against, or held, does not. The same goes for the spraying.
            let ignored = match &cmd {
                Command::Jog { direction, .. } => *direction != 0,
                Command::Home(on) => *on,
                Command::SetMode(mode) => *mode != self.mode,
                _ => false,
            };
            if ignored {
                self.say_once(
                    false,
                    if matches!(self.program, Program::Spray(_)) {
                        "The arm is spraying, so the keys are not driving it. Switch Spray off first."
                    } else {
                        "The arm is dancing, so the keys are not driving it. Switch Dance off first."
                    }
                    .to_string(),
                );
                return Ok(());
            }
        }
        match cmd {
            Command::Connect { port } => {
                self.auto_connect = true;
                self.last_attempt = Instant::now();
                self.pinned_port = port.clone();
                // (Connected already, to that very port or to whichever was found: it is not
                // dropped and opened again. The window asks as it opens, and the board may
                // have been found by then.)
                let there = self.bus.as_ref().map(|b| b.name());
                if there.is_some() && (port.is_none() || port == there) {
                    return Ok(());
                }
                self.connect(port)
            }
            Command::WindowPace(seconds) => {
                self.window_pace = seconds.clamp(0.0, 2.0) as f64;
                Ok(())
            }
            Command::FixAccess => self.fix_access(),
            Command::Note(text, problem) => {
                self.log(&text, problem);
                Ok(())
            }
            Command::KeysAlive => {
                self.keys_alive = self.t;
                Ok(())
            }
            Command::Disconnect => {
                self.auto_connect = false;
                self.rest_when_back = false;
                self.dance_when_back = false;
                self.spray_when_back = None;
                self.spray_stopped = None;
                self.dance_facing = None;
                // Holding, not releasing: a released arm falls. "Let go of all" is the deliberate way.
                self.end_program("stopped: disconnected");
                self.stop_all();
                let _ = self.stream(TICK_S);
                self.forget_bus();
                self.shared.lock().unwrap_or_else(|e| e.into_inner()).ports = list_ports();
                self.log("Disconnected.", false);
                Ok(())
            }
            Command::Scan => {
                self.scan()?;
                for id in self.config.ids() {
                    self.refresh_registers(id);
                }
                self.settle_calibration();
                Ok(())
            }
            Command::SetConfig(config) => {
                // (A spray on hold was laid out for the arm as it was set up then.)
                self.spray_stopped = None;
                let strength_changed = config.strength != self.config.strength;
                let response_changed = config.fast_response != self.config.fast_response;
                let gripper_changed = config.protect_gripper != self.config.protect_gripper;
                // (What the arm was found to keep up with is the controller's to know: the
                // window's copy of the settings may be older.)
                let (kept, learnt) = (self.config.spray.kept, self.config.spray.learnt);
                self.config = config;
                self.config.spray.kept = kept;
                self.config.spray.learnt = learnt;
                self.config.save()?;
                self.views.retain(|v| self.config.find(v.id).is_some());
                if response_changed {
                    for id in self.config.ids() {
                        self.apply_response(id);
                    }
                    self.log(
                        if self.config.fast_response {
                            "Fast response on: the servos' own start-up delay and slew limit are turned off (registers 85 and 81), and goals go out with no ramp. Experimental: if a joint now shakes or overshoots, turn it off."
                        } else {
                            "Fast response off: the servos' response registers are back as LeRobot sets them."
                        },
                        false,
                    );
                }
                if gripper_changed && !strength_changed {
                    self.apply_strength_all();
                }
                if strength_changed {
                    self.log(
                        &format!("Servo tuning: {}.", self.config.strength.label()),
                        false,
                    );
                    self.apply_strength_all();
                }
                Ok(())
            }
            Command::Jog { id, direction } => self.jog(id, direction),
            Command::SetSpeed(i) => {
                self.speed_index = i.min(2);
                self.refresh_jogs();
                Ok(())
            }
            Command::SetFine(on) => {
                self.fine = on;
                self.refresh_jogs();
                Ok(())
            }
            Command::Home(on) => {
                if on && (self.estop || self.mode != Mode::Keyboard) {
                    return Ok(());
                }
                if self.homing == on {
                    return Ok(());
                }
                if !on {
                    // Let go: joints still on their way slow to a stand; ones that arrived stay.
                    self.homing = false;
                    self.release_axes(|j| j.posing);
                    return Ok(());
                }
                self.end_program("stopped");
                self.stop_all();
                // Every joint to its 0°: the middle of its travel once it is calibrated, where it
                // rests until then. A joint with neither stays put.
                let zeros: Vec<(u8, i32)> = self
                    .config
                    .servos
                    .iter()
                    .filter_map(|c| {
                        if c.calibrated {
                            Some((c.id, c.clamp_counts(c.zero_counts)))
                        } else {
                            c.rest_counts.map(|r| (c.id, r.clamp(0, POSITION_MAX)))
                        }
                    })
                    .collect();
                self.homing = true;
                self.keys_alive = self.t;
                let top = self.jog_speed();
                self.go_together(&zeros, top, true)
            }
            Command::GoRest => {
                self.require_free_arm("move")?;
                let mut targets = self.rest_targets();
                if targets.is_empty() {
                    bail!("Nothing to go to yet: calibrate the arm first (Calibrate tab), or pose it and click Setup → Rest pose → Use this pose.");
                }
                let saved = self.config.servos.iter().any(|c| c.rest_counts.is_some());
                if !matches!(self.program, Program::None) || self.homing {
                    self.end_program("stopped");
                    self.stop_all();
                }
                // A joint a key is holding right now stays with the key.
                targets.retain(|t| self.jog_keys.get(&t.0).copied().unwrap_or(0) == 0);
                let n = targets.len();
                let top = self.jog_speed().max(counts(REST_MIN_DEG_S));
                self.go_together(&targets, top, true)?;
                self.resting = Some(targets);
                self.log(
                    &format!(
                        "Going to {}: {n} joint{} together. Keys still work; Space stops it.",
                        if saved {
                            "rest"
                        } else {
                            "zero (no rest pose saved)"
                        },
                        if n == 1 { "" } else { "s" }
                    ),
                    false,
                );
                Ok(())
            }
            Command::SaveRestPose => {
                let positions: Vec<(u8, i32)> = self
                    .views
                    .iter()
                    .filter(|v| v.online)
                    .map(|v| (v.id, v.position))
                    .collect();
                let offsets: HashMap<u8, i32> = self
                    .views
                    .iter()
                    .filter_map(|v| v.register_offset.map(|o| (v.id, o)))
                    .collect();
                let mut saved = 0;
                for (id, p) in positions {
                    if let Some(cal) = self.config.find_mut(id) {
                        cal.rest_counts = Some(p);
                        // Until a joint is calibrated, where it rests is its 0°.
                        if !cal.calibrated {
                            cal.zero_counts = p;
                            cal.zero_offset = offsets.get(&id).copied().or(cal.zero_offset);
                        }
                        saved += 1;
                    }
                }
                if saved == 0 {
                    bail!("No joint is answering, so there is no pose to save.");
                }
                self.config.save()?;
                self.log(
                    &format!("Rest pose saved for {saved} joint{}. The Rest button brings the arm back here.", if saved == 1 { "" } else { "s" }),
                    false,
                );
                Ok(())
            }
            Command::Dance(on) => {
                // A switch: on, it dances until it is switched off; off, it goes back to rest from
                // wherever the dance had it.
                if !on {
                    if self.dance_held {
                        // Switched off while the LiDAR holds the arm: it is over, and nothing
                        // moves, because nothing does while the arm is held.
                        self.dance_held = false;
                        self.log("Dance switched off. The arm stays where the LiDAR holds it.", false);
                        return Ok(());
                    }
                    if self.dance_when_back {
                        // Switched off while the board is away: it will go to rest when it is back.
                        self.dance_when_back = false;
                        self.dance_facing = None;
                        self.log(
                            "Dance switched off. The arm goes to rest when the board is back.",
                            false,
                        );
                    } else if matches!(self.program, Program::Dance(_)) {
                        self.program = Program::None;
                        self.rest_after_dance("switched off", false);
                    }
                    return Ok(());
                }
                if matches!(self.program, Program::Dance(_)) {
                    return Ok(());
                }
                self.start_dance()
            }
            Command::Spray(on) => {
                if self.spray_stopped.is_some() {
                    // Switched off while it is on hold under the stop: it is over, and
                    // nothing moves, because nothing does while stopped.
                    if !on {
                        self.spray_stopped = None;
                        self.log(
                            "Spray switched off. The arm stays where it was stopped.",
                            false,
                        );
                    }
                    return Ok(());
                }
                if self.spray_when_back.is_some() {
                    // Switched off while the board is away: it goes to rest when it is back.
                    if !on {
                        self.spray_when_back = None;
                        self.log(
                            "Spray switched off. The arm goes to rest when the board is back.",
                            false,
                        );
                    }
                    return Ok(());
                }
                if !on {
                    if matches!(self.program, Program::Spray(_)) {
                        self.program = Program::None;
                        self.rest_after_spray("Spray switched off");
                    }
                    return Ok(());
                }
                if matches!(self.program, Program::Spray(_)) {
                    return Ok(());
                }
                self.start_spray()
            }
            Command::SprayCross(on) => {
                if matches!(self.program, Program::Spray(_)) {
                    bail!("Switch the spray off before changing its coats.");
                }
                if self.config.spray.cross != on {
                    self.config.spray.cross = on;
                    self.config.save()?;
                }
                Ok(())
            }
            Command::SprayForecast => {
                self.ask_the_twin();
                Ok(())
            }
            Command::Forecast(told) => {
                self.forecasting = false;
                let mut s = self.shared.lock().unwrap_or_else(|e| e.into_inner());
                s.forecast = Some(*told);
                Ok(())
            }
            Command::SprayForget => {
                self.forget_the_roads();
                Ok(())
            }
            Command::SprayTouchUp(on) => {
                if self.config.spray.touch_up != on {
                    self.config.spray.touch_up = on;
                    self.config.save()?;
                }
                Ok(())
            }
            Command::SprayTurntable(id) => {
                let ids = self.config.ids();
                if let Some(id) = id {
                    if ids.iter().position(|k| *k == id).is_none_or(|at| at < 6) {
                        bail!("The turntable's motor is a joint of its own, beyond the arm's six.");
                    }
                }
                if self.config.spray.turntable != id {
                    self.config.spray.turntable = id;
                    self.config.save()?;
                }
                Ok(())
            }
            Command::SprayLearn(on) => {
                if self.config.spray.learn != on {
                    self.config.spray.learn = on;
                    self.config.save()?;
                }
                Ok(())
            }
            Command::Record(on) => {
                // (Switched by hand, the recording is no longer the spray's own to end.)
                self.spray_recording = None;
                match (on, self.recorder.take()) {
                    (true, None) => {
                        let names: Vec<String> =
                            self.config.servos.iter().map(|c| c.name.clone()).collect();
                        let geometry = spray::geometry_of(&self.config).ok().map(|g| g.0);
                        // (The tests write theirs somewhere of their own, not beside a real arm's.)
                        let dir = if cfg!(test) {
                            std::env::temp_dir()
                                .join(format!("servoctl-test-sessions-{}", std::process::id()))
                        } else {
                            ArmConfig::path()
                                .parent()
                                .map(|p| p.join("sessions"))
                                .unwrap_or_else(|| std::path::PathBuf::from("sessions"))
                        };
                        let recorder = crate::record::Recorder::start(&dir, &names, geometry)?;
                        self.log(
                            &format!("Recording every tick to {}.", recorder.path.display()),
                            false,
                        );
                        self.recorder = Some(recorder);
                    }
                    (false, Some(recorder)) => {
                        let (rows, path) = (recorder.rows, recorder.path.clone());
                        drop(recorder);
                        self.log(
                            &format!("Recording stopped: {rows} rows in {}.", path.display()),
                            false,
                        );
                    }
                    (_, kept) => self.recorder = kept,
                }
                Ok(())
            }
            Command::ExportLeRobot => {
                let path = ArmConfig::path()
                    .parent()
                    .map(|p| p.join("lerobot").join("so101_follower.json"))
                    .unwrap_or_else(|| std::path::PathBuf::from("so101_follower.json"));
                let text = crate::record::lerobot_calibration(&self.config, &self.views)?;
                if let Some(dir) = path.parent() {
                    std::fs::create_dir_all(dir)?;
                }
                if !cfg!(test) {
                    std::fs::write(&path, text)?;
                }
                self.log(
                    &format!("Calibration written in LeRobot's format to {}. LeRobot looks for it in ~/.cache/huggingface/lerobot/calibration/robots/so101_follower/<your robot id>.json.", path.display()),
                    false,
                );
                Ok(())
            }
            Command::SprayGlide(on) => {
                // (Switched on by hand, it is tried afresh, whatever it did before.)
                self.glide_refused = false;
                if self.config.spray.glide != on || self.config.spray.glide_asked != on {
                    self.config.spray.glide = on;
                    self.config.spray.glide_asked = on;
                    self.config.save()?;
                }
                Ok(())
            }
            Command::SprayObject {
                wide_cm,
                tall_cm,
                thick_cm,
                turn_s,
                turn_by_hand,
                turn_clockwise,
                line_s,
            } => {
                if matches!(self.program, Program::Spray(_))
                    || self.spray_when_back.is_some()
                    || self.spray_stopped.is_some()
                {
                    bail!("The arm is spraying. Switch Spray off to change the object; the change is for the next time.");
                }
                let within = |value: f32, (least, most): (f32, f32), scale: f32| {
                    if value.is_finite() {
                        value.clamp(least * scale, most * scale)
                    } else {
                        least * scale
                    }
                };
                let area = &mut self.config.spray;
                area.wide_cm = within(wide_cm, spray::WIDE_M, 100.0);
                area.tall_cm = within(tall_cm, spray::TALL_M, 100.0);
                area.thick_cm = within(thick_cm, spray::THICK_M, 100.0);
                area.turn_s = within(turn_s, spray::TURN_S, 1.0);
                area.turn_by_hand = turn_by_hand;
                area.turn_clockwise = turn_clockwise;
                area.line_s = within(line_s, spray::LINE_S, 1.0);
                self.config.save()
            }
            Command::SprayTeach => self.teach_object(),
            Command::SprayPlaced(on) => {
                if matches!(self.program, Program::Spray(_))
                    || self.spray_when_back.is_some()
                    || self.spray_stopped.is_some()
                {
                    bail!("The arm is spraying. Switch Spray off to change where the object hangs; the change is for the next time.");
                }
                if self.config.spray.placed != on {
                    self.config.spray.placed = on;
                    self.config.save()?;
                }
                Ok(())
            }
            Command::SprayByHand(on) => {
                self.keys_alive = self.t;
                self.spray_by_hand(on)
            }
            Command::SprayHand { right, up, slow } => {
                self.keys_alive = self.t;
                if let Program::Spray(spray) = &mut self.program {
                    spray.hand_keys(right, up, slow);
                }
                Ok(())
            }
            Command::SprayPaint(on) => {
                if let Program::Spray(spray) = &mut self.program {
                    match spray.hand_paint(on) {
                        Some(_) => {}
                        None => bail!("The paint is opened and shut by hand only while the spray is by hand (M, or By hand on the Spray tab). The program does it by itself."),
                    }
                }
                Ok(())
            }
            Command::SprayHandTurn => {
                if let Program::Spray(spray) = &mut self.program {
                    if spray.hand_turn() {
                        self.log("Spray, by hand: the arm stands clear and the object is turned a quarter of the way round.", false);
                    }
                }
                Ok(())
            }
            Command::SprayTurned => {
                if let Program::Spray(spray) = &mut self.program {
                    if spray.object_turned() {
                        let doing = spray.figure();
                        self.log(
                            &format!(
                                "Spray: the object has been turned ({doing}). The arm goes on."
                            ),
                            false,
                        );
                    }
                }
                Ok(())
            }
            Command::SpraySettings {
                strokes,
                speed,
                coats,
                swap_sides,
                swap_updown,
                pan_from,
                pan_to,
                roll_left,
                roll_right,
                grip_open,
            } => {
                if matches!(self.program, Program::Spray(_))
                    || self.spray_when_back.is_some()
                    || self.spray_stopped.is_some()
                {
                    bail!("The arm is spraying. Switch Spray off to change how it sprays; the change is for the next time.");
                }
                self.config.spray.strokes = strokes.clamp(1, MOST_STROKES);
                self.config.spray.swap_sides = swap_sides;
                self.config.spray.swap_updown = swap_updown;
                self.config.spray.pan_from = pan_from.clamp(-180.0, 180.0);
                self.config.spray.pan_to = pan_to.clamp(-180.0, 180.0);
                self.config.spray.roll_left = roll_left.clamp(-180.0, 180.0);
                self.config.spray.roll_right = roll_right.clamp(-180.0, 180.0);
                self.config.spray.grip_open = grip_open.clamp(-180.0, 180.0);
                self.config.spray.speed = speed.min(2);
                self.config.spray.coats = coats.min(99);
                self.config.save()
            }
            Command::SetGenre(index) => {
                let index = index.min(crate::dance::GENRES.len() - 1);
                if self.config.dance_genre != index {
                    self.config.dance_genre = index;
                    self.config.save()?;
                }
                // Chosen while it is dancing, the new dance takes over from wherever the old one had it.
                if matches!(self.program, Program::Dance(_)) {
                    self.start_dance()?;
                } else {
                    self.log(
                        &format!("Dance: {}.", crate::dance::genre(index).name),
                        false,
                    );
                }
                Ok(())
            }
            Command::Doctor(only) => {
                self.require_free_arm("check")?;
                self.end_program("stopped");
                self.stop_all();
                let queue: VecDeque<u8> = match only {
                    Some(id) => [id].into_iter().collect(),
                    None => self.config.ids().into_iter().collect(),
                };
                if queue.is_empty() {
                    bail!("The arm has no joints yet. Setup tab: scan, and add the servos.");
                }
                self.health = Some(HealthReport {
                    running: true,
                    ..Default::default()
                });
                self.program = Program::Check(Check { queue, exam: None });
                self.log("Checking the arm: each joint moves a little.", false);
                Ok(())
            }
            Command::SelfCalibrate => self.start_autocal_of(None),
            Command::FreeIdOne => self.free_id_one(),
            Command::AutoCalibrateNow => {
                if !self.plug.waiting.is_empty() {
                    self.plug.at = self.t;
                }
                Ok(())
            }
            Command::AutoCalibrateNotNow => {
                let ids = self.plug.waiting.clone();
                if !ids.is_empty() {
                    let names: Vec<String> = ids.iter().map(|id| self.name(*id)).collect();
                    self.not_now(&ids);
                    self.log(
                        &format!("Not now: {} left as not calibrated. Calibrate (top of the window) measures {} when you are ready.", names.join(", "), if names.len() == 1 { "it" } else { "them" }),
                        false,
                    );
                }
                Ok(())
            }
            Command::SetAutoCalibrate(on) => {
                self.config.auto_calibrate = on;
                self.config.save()?;
                if on {
                    self.plug.declined.clear();
                    for id in self.config.ids() {
                        self.refresh_registers(id);
                    }
                    self.settle_calibration();
                } else {
                    self.plug.waiting.clear();
                }
                self.log(
                    if on {
                        "New motors are calibrated by the arm itself as they are found."
                    } else {
                        "New motors are not calibrated until Calibrate is clicked."
                    },
                    false,
                );
                Ok(())
            }
            Command::ZeroAll => self.begin_hand_calibration(false),
            Command::ZeroUncalibrated => self.begin_hand_calibration(true),
            Command::SaveAllLimits => self.save_hand_calibration(),
            Command::CancelArmCalibration => {
                if !self.sweeping.is_empty() {
                    self.sweeping.clear();
                    self.sweep_track.clear();
                    self.log(
                        "Calibration by hand cancelled. Joints that were let go for it still need measuring.",
                        true,
                    );
                }
                Ok(())
            }
            Command::HardwareReport { moving } => self.hardware_report(moving),
            Command::Lidar(ask) => {
                self.lidar_asked(ask);
                Ok(())
            }
            Command::Estop(on) => {
                let lidar_holds = self.lidar.as_ref().is_some_and(|l| l.guard.holds());
                if !on && self.estop && lidar_holds {
                    // Resume asked for while the LiDAR still sees something inside: the arm
                    // stays held, and goes on by itself once it is clear.
                    self.lidar_stopped = true;
                    self.log(
                        "LiDAR: something is still inside the danger zone. The arm stays held, and goes on by itself a second after it is clear.",
                        false,
                    );
                    return Ok(());
                }
                if on && self.estop && self.lidar_stopped {
                    // STOP pressed while the LiDAR holds the arm: it is the person's stop now,
                    // and it is not lifted by itself.
                    self.lidar_stopped = false;
                    // (A dance on hold under the LiDAR is over, as it is under any STOP.)
                    self.dance_held = false;
                    self.log(
                        "Stopped by hand. The arm stays stopped until you resume it, whatever the LiDAR sees.",
                        false,
                    );
                    return Ok(());
                }
                if on && !self.estop {
                    // Stopped first, whatever the bus then says about it.
                    self.estop = true;
                    let sent = self.hard_stop();
                    self.log(
                        if self.spray_stopped.is_some() {
                            "Stopped. Every servo is holding where it is, and the spray is on hold: press Enter, or click Resume, and it carries on from here. Its switch ends it instead."
                        } else {
                            "Stopped. Every servo is holding where it is. Press Enter, or click Resume, to continue."
                        },
                        false,
                    );
                    sent?;
                } else if !on && self.estop {
                    self.estop = false;
                    if self.mode == Mode::Teleop {
                        self.catching_up = self.config.ids().into_iter().collect();
                    }
                    match self.spray_stopped.take() {
                        Some(mut spray) => {
                            spray.carry_on();
                            let doing = spray.figure();
                            self.keys_alive = self.t;
                            self.program = Program::Spray(spray);
                            self.log(
                                &format!("Resumed. The spray carries on from where it was stopped: {doing}."),
                                false,
                            );
                        }
                        None => self.log("Resumed. Nothing moves until you ask it to.", false),
                    }
                }
                Ok(())
            }
            Command::Torque { id, on } => {
                // Asked for by hand: whatever it did before, it gets a fresh start.
                self.recoveries.remove(&id);
                self.gave_up.remove(&id);
                self.cooling.remove(&id);
                self.set_torque(id, on)
            }
            Command::ReleaseAll => {
                self.spray_stopped = None;
                self.end_program("stopped");
                self.stop_all();
                self.release_everything();
                self.log(
                    "Every servo let go: the arm is free to move by hand.",
                    false,
                );
                Ok(())
            }
            Command::HoldAll => {
                let ids: Vec<u8> = self
                    .views
                    .iter()
                    .filter(|v| v.online)
                    .map(|v| v.id)
                    .collect();
                let mut refused = Vec::new();
                for id in ids {
                    if !self.holding(id) || !self.joints.contains_key(&id) {
                        if let Err(e) = self.set_torque(id, true) {
                            refused.push(format!("{}: {e}", self.name(id)));
                        }
                    }
                }
                if !refused.is_empty() {
                    bail!("Not held: {}", refused.join("; "));
                }
                Ok(())
            }
            Command::SetMode(mode) => {
                if mode == Mode::Teleop {
                    let ready = self
                        .config
                        .leader
                        .as_ref()
                        .map(|l| {
                            l.pairs
                                .iter()
                                .any(|p| p.leader.id != 0 && p.leader.calibrated)
                        })
                        .unwrap_or(false);
                    if !ready {
                        bail!("Leader arm mode needs a leader: on the Leader tab, connect it, type each leader servo's ID, and set its zero and travel.");
                    }
                }
                if self.mode != mode {
                    self.end_program("stopped");
                    self.stop_all();
                    self.mode = mode;
                    if mode == Mode::Teleop {
                        self.catching_up = self.config.ids().into_iter().collect();
                    }
                    self.log(
                        &format!(
                            "Mode: {}",
                            if mode == Mode::Teleop {
                                "leader → follower"
                            } else {
                                "keyboard"
                            }
                        ),
                        false,
                    );
                }
                Ok(())
            }
            Command::SetZero(id) => self.set_zero_here(id),
            Command::Sweep { id, on } => {
                if on {
                    self.set_torque(id, false)?;
                    let p = self.measured(id).map(|m| m as i32).unwrap_or(CENTRE);
                    self.begin_sweep(id, p);
                } else {
                    self.sweeping.remove(&id);
                    self.sweep_track.remove(&id);
                }
                Ok(())
            }
            Command::SaveLimits {
                id,
                min_counts,
                max_counts,
                free_rotation,
            } => self.save_one_by_hand(id, min_counts, max_counts, free_rotation),
            Command::Nudge(id) => self.bounce(id, 5.0, 0.45, false),
            Command::Identify(id) => {
                let was_free = !self.holding(id);
                self.bounce(id, IDENTIFY_SWING_DEG, 0.5, was_free)
            }
            Command::ClearCalibration(id) => self.clear_calibration(id),
            Command::AssignId { from, to } => self.assign_id(from, to),
            Command::ConnectLeader { port } => self.connect_leader(port),
            Command::DisconnectLeader => {
                self.leader_bus = None;
                self.leader_views.clear();
                Ok(())
            }
            Command::LeaderScan => self.leader_scan(),
            Command::SetLeaderZero(index) => self.set_leader_zero(index),
            Command::LeaderSweep { index, on } => {
                if on {
                    let id = self.leader_id(index)?;
                    self.leader_write_u8(id, REG_TORQUE_ENABLE, 0)?;
                    let p = self
                        .leader_views
                        .iter()
                        .find(|v| v.id == id)
                        .map(|v| v.position)
                        .unwrap_or(CENTRE);
                    self.leader_sweeping.insert(index, (p, p));
                } else {
                    self.leader_sweeping.remove(&index);
                }
                Ok(())
            }
            Command::SaveLeaderLimits {
                index,
                min_counts,
                max_counts,
            } => self.save_leader_limits(index, min_counts, max_counts),
            Command::Shutdown => Ok(()),
        }
    }

    fn jog(&mut self, id: u8, direction: i8) -> Result<()> {
        if self.estop || self.mode != Mode::Keyboard || matches!(self.program, Program::Check(_)) {
            return Ok(());
        }
        let was = self.jog_keys.get(&id).copied().unwrap_or(0);
        if direction == was {
            return Ok(());
        }
        if direction == 0 {
            self.jog_keys.remove(&id);
            if self.homing {
                return Ok(());
            }
            // Letting go: the joint slows to a stand on its ramp and holds there.
            let view = self.view(id).cloned();
            if let Some(joint) = self.joints.get_mut(&id) {
                joint.axis.release(
                    view.as_ref().map(|v| v.position as f32),
                    view.map(|v| v.speed).unwrap_or(0.0),
                );
            }
            return self.kick(id);
        }
        if self.homing {
            // Home is hold-to-move and has the arm to itself.
            return Ok(());
        }
        self.ensure_held(id)?;
        let cal = self
            .config
            .find(id)
            .cloned()
            .unwrap_or(ServoCal::new(id, "?"));
        if !cal.calibrated && self.warned_uncalibrated.insert(id) {
            self.log(
                &format!("{} is not calibrated: it moves, but nothing stops it at its ends. Go gently, and calibrate it (Calibrate tab).", cal.name),
                true,
            );
        }
        self.jog_keys.insert(id, direction);
        self.keys_alive = self.t;
        // A joint on its way to rest that is given a key is no longer part of the Rest.
        if let Some(targets) = self.resting.as_mut() {
            targets.retain(|t| t.0 != id);
        }
        let sense = if cal.inverted { -1.0 } else { 1.0 };
        let speed = self.jog_speed() * direction as f32 * sense;
        let accel = self.accel();
        if let Some(joint) = self.joints.get_mut(&id) {
            // A joint on its way to rest that is given a key belongs to the key from here on.
            joint.posing = false;
            joint.axis.accel = accel;
            joint.axis.decel = accel * 2.5;
            joint.axis.drive = Drive::Jog(speed);
        }
        // On the wire now, not at the next tick.
        self.kick(id)
    }

    /// A speed change while keys are held takes effect on them at once.
    fn refresh_jogs(&mut self) {
        let speed = self.jog_speed();
        for (id, direction) in self.jog_keys.clone() {
            let sense = if self.config.find(id).map(|c| c.inverted).unwrap_or(false) {
                -1.0
            } else {
                1.0
            };
            if let Some(joint) = self.joints.get_mut(&id) {
                if matches!(joint.axis.drive, Drive::Jog(_)) {
                    joint.axis.drive = Drive::Jog(speed * direction as f32 * sense);
                }
            }
        }
    }

    /// A small move and back, so the operator can see which joint it is and which way is positive.
    fn bounce(&mut self, id: u8, degrees: f32, seconds: f64, release_after: bool) -> Result<()> {
        self.require_free_arm("move")?;
        if !matches!(self.program, Program::None) {
            bail!("Something else is moving the arm. Press Space to stop it first.");
        }
        self.ensure_held(id)?;
        let (lo, hi) = self.bounds(id);
        let Some(joint) = self.joints.get_mut(&id) else {
            return Ok(());
        };
        let start = joint.axis.pos;
        let swing = counts(degrees);
        // Towards the side with room; said so when that is the negative one.
        let up = hi - start >= swing;
        let target = if up {
            start + swing
        } else {
            (start - swing).max(lo)
        };
        joint.axis.drive = Drive::Goto {
            target,
            speed: counts(60.0),
        };
        self.later.retain(|l| l.id != id);
        self.later.push(Later {
            at: self.t + seconds,
            id,
            target: start,
            release: false,
        });
        if release_after {
            self.later.push(Later {
                at: self.t + seconds * 2.0 + 0.2,
                id,
                target: start,
                release: true,
            });
        }
        if !up {
            let name = self.name(id);
            self.log(
                &format!("{name} is at the top of its travel, so it moved {degrees:.0}° the negative way and back."),
                false,
            );
        }
        Ok(())
    }

    fn connect_inner(&mut self, port: Option<String>) -> Result<()> {
        self.shared.lock().unwrap_or_else(|e| e.into_inner()).ports = list_ports();
        self.forget_bus();
        if self.mock {
            let ids: Vec<u8> = if self.config.servos.is_empty() {
                vec![1, 2, 3, 4, 5, 6]
            } else {
                self.config.ids()
            };
            let mut all = ids.clone();
            if let Some(l) = &self.config.leader {
                if l.port.is_empty() {
                    all.extend(l.pairs.iter().map(|p| p.leader.id).filter(|id| *id != 0));
                }
            }
            // The arm on screen has ends to find and weight to carry; the one in the tests is set up
            // by each test.
            let bus = SimBus::new(&all);
            let like_the_settings = !cfg!(test) || self.twin;
            let mut bus = if like_the_settings {
                bus.demo_arm()
            } else {
                bus
            };
            // A real arm carries its calibration in its motors from one run of the program to
            // the next. So does the simulated one: it is the arm the settings describe, each
            // joint with the zero and the travel saved for it, its ends just beyond that
            // travel, lying where it rests.
            if like_the_settings {
                let margin = degrees_as_counts(LIMIT_MARGIN_DEG) as f32;
                for cal in self.config.servos.iter().filter(|c| c.calibrated) {
                    let (Some(offset), false) = (cal.zero_offset, cal.free_rotation) else {
                        continue;
                    };
                    let Ok(raw) = encode_offset(offset) else {
                        continue;
                    };
                    let servo = bus.servo(cal.id);
                    for (reg, value) in [
                        (REG_HOMING_OFFSET, raw),
                        (
                            REG_MIN_POSITION,
                            cal.min_counts.clamp(0, POSITION_MAX) as u16,
                        ),
                        (
                            REG_MAX_POSITION,
                            cal.max_counts.clamp(0, POSITION_MAX) as u16,
                        ),
                    ] {
                        servo.regs[reg as usize..reg as usize + 2]
                            .copy_from_slice(&word_bytes(value));
                    }
                    let offset = offset as f32;
                    servo.wraps = true;
                    servo.stops = Some((
                        cal.min_counts as f32 + offset - margin,
                        cal.max_counts as f32 + offset + margin,
                    ));
                    servo.shaft = cal.rest_counts.unwrap_or(cal.zero_counts) as f32 + offset;
                    servo.publish();
                }
            }
            self.bus = Some(Box::new(bus));
            self.log("Connected to the simulated arm.", false);
            self.after_connect();
            return Ok(());
        }
        let name = match port {
            Some(p) => p,
            None => self.find_board()?,
        };
        self.set_connecting(&format!("Opening {name}…"));
        let bus = SerialBus::open(&name, DEFAULT_BAUD)?;
        self.bus = Some(Box::new(bus));
        self.config.last_port = name.clone();
        let _ = self.config.save();
        self.log(
            &format!("Connected to {name} at {DEFAULT_BAUD} baud."),
            false,
        );
        self.after_connect();
        Ok(())
    }

    fn after_connect(&mut self) {
        self.set_connecting("");
        if let Err(e) = self.scan() {
            self.log(&e.to_string(), true);
        }
        if !self.mock {
            self.measure_adapter();
        }
        let ids = self.config.ids();
        for id in &ids {
            self.refresh_registers(*id);
            self.apply_response(*id);
        }
        if let Some(ms) = self
            .bus
            .as_ref()
            .and_then(|b| Self::latency_timer_ms(&b.name()))
        {
            if ms > 2 {
                self.log(
                    &format!("This USB adapter holds every reply back up to {ms} ms (its latency timer), longer than a tick of the control loop. Setup → Fix access sets it to 1 ms for good; or, as root: echo 1 > /sys/bus/usb-serial/devices/<port>/latency_timer."),
                    true,
                );
            }
        }
        // A servo that is already holding (the program was closed and opened again) is taken over
        // where it stands: its setpoint starts at its present position, so nothing moves.
        for id in &ids {
            if self.holding(*id) {
                if let Err(e) = self.set_torque(*id, true) {
                    self.log(&format!("{}: {e}", self.name(*id)), true);
                }
            }
        }
        // Settings that would stop a servo working are put right as it connects, while it is still
        // unpowered: only the unambiguous ones (the check does the rest when asked).
        for id in ids {
            if self.holding(id) || !self.views.iter().any(|v| v.id == id && v.online) {
                continue;
            }
            if let Ok(fixed) = self.repair_settings(id, false) {
                if !fixed.is_empty() {
                    let name = self.name(id);
                    self.log(
                        &format!("{name} repaired on connecting: {}.", fixed.join("; ")),
                        true,
                    );
                }
            }
        }
        self.apply_strength_all();
        // And what the motors themselves hold is taken up: an arm that was calibrated once, on any
        // computer, is ready as it is plugged in, and a motor with nothing in it is measured.
        self.plug.declined.clear();
        self.settle_calibration();
    }

    /// The leader's bus failed: drop it, come back to keyboard mode with the arm held, and say so once.
    fn lose_leader(&mut self, why: &str) {
        self.leader_bus = None;
        self.leader_views.clear();
        self.leader_sweeping.clear();
        if self.mode == Mode::Teleop {
            self.stop_all();
            self.rest_after_fault(&format!("Leader arm lost ({why}); reconnect it"));
        } else {
            self.log(&format!("Leader arm lost ({why})."), true);
        }
    }

    fn clear_calibration(&mut self, id: u8) -> Result<()> {
        let was_holding = self.holding(id);
        if was_holding {
            self.set_torque(id, false)?;
        }
        let bus = self.bus.as_mut().ok_or_else(|| anyhow!("not connected"))?;
        write_settings(
            bus.as_mut(),
            id,
            &[
                (REG_HOMING_OFFSET, word_bytes(0).to_vec()),
                (REG_MIN_POSITION, word_bytes(0).to_vec()),
                (REG_MAX_POSITION, word_bytes(POSITION_MAX as u16).to_vec()),
            ],
        )?;
        self.torque.insert(id, false);
        self.pause(0.02);
        if let Some(cal) = self.config.find_mut(id) {
            *cal = ServoCal::new(id, &cal.name.clone());
        }
        self.refresh_registers(id);
        self.refresh_position(id);
        self.default_zero(id);
        // (Cleared on purpose: it is not calibrated again behind the operator's back.)
        self.not_now(&[id]);
        self.config.save()?;
        if was_holding {
            self.set_torque(id, true)?;
        }
        self.log(
            &format!(
                "{} calibration cleared (offset 0, full turn). Where it is now reads 0° until it is calibrated.",
                self.name(id)
            ),
            false,
        );
        Ok(())
    }

    /// Start measuring a joint that is being moved by hand, from where it is now. On screen its dot
    /// starts in the middle of its bar.
    pub(crate) fn begin_sweep(&mut self, id: u8, here: i32) {
        self.sweeping.insert(id, (here, here));
        self.sweep_track.insert(id, (here, here));
        self.bars.insert(
            id,
            Bar {
                origin: here as f32,
                lo: 0.0,
                hi: 0.0,
            },
        );
    }

    /// The default zero of a joint that is not calibrated: where it rests. With no rest pose yet,
    /// the pose it is in becomes its rest. True when a rest pose was taken just now.
    pub(crate) fn default_zero(&mut self, id: u8) -> bool {
        let here = self
            .view(id)
            .map(|v| v.position)
            .filter(|p| (0..=POSITION_MAX).contains(p));
        let in_servo = self.view(id).and_then(|v| v.register_offset);
        let Some(cal) = self.config.find_mut(id) else {
            return false;
        };
        if cal.calibrated {
            return false;
        }
        let taken = cal.rest_counts.is_none() && here.is_some();
        if taken {
            cal.rest_counts = here;
            // The frame this rest pose was read in, so it is known later whether it still applies.
            cal.zero_offset = in_servo.or(cal.zero_offset);
        }
        if let Some(rest) = cal.rest_counts {
            cal.zero_counts = rest;
        }
        taken
    }

    /// Read one servo's position now, after something changed what it reads.
    pub(crate) fn refresh_position(&mut self, id: u8) {
        let Some(bus) = self.bus.as_mut() else { return };
        if let Ok(raw) = bus.read_u16(id, REG_PRESENT_POSITION) {
            let position = decode_position(raw);
            if let Some(v) = self.views.iter_mut().find(|v| v.id == id) {
                v.position = position;
                v.speed = 0.0;
            }
            self.seen.insert(id, Seen::new(self.t, position));
            if (0..=POSITION_MAX).contains(&position) {
                self.warned_frame.remove(&id);
            }
        }
    }

    fn publish(&mut self) {
        let elapsed = self.stats_since.elapsed();
        let mut s = self.shared.lock().unwrap_or_else(|e| e.into_inner());
        if elapsed >= Duration::from_millis(500) {
            s.loop_hz = self.stats_ticks as f32 / elapsed.as_secs_f32();
            s.bus_ms = if self.stats_ticks > 0 {
                self.bus_time.as_secs_f32() * 1000.0 / self.stats_ticks as f32
            } else {
                0.0
            };
            s.late_ms = self.worst_late.as_secs_f32() * 1000.0;
            self.worst_late = Duration::ZERO;
            self.stats_ticks = 0;
            self.bus_time = Duration::ZERO;
            self.stats_since = Instant::now();
        }
        s.port = self.bus.as_ref().map(|b| b.name()).unwrap_or_default();
        s.connected = self.bus.is_some();
        s.access_problem = self.access_problem.clone();
        s.watching = self.bus.is_none() && self.auto_connect && !self.mock;
        s.resting = self.resting.is_some();
        // (Still switched on with the board away, or on hold under the stop: it is shown as it
        // stands, and goes on from there.)
        let spray = match &self.program {
            Program::Spray(spray) => Some(spray),
            _ => self
                .spray_when_back
                .as_ref()
                .or(self.spray_stopped.as_ref()),
        };
        (s.spraying, s.spray_station, s.spray_at) = match spray {
            Some(spray) => (Some(spray.figure()), spray.station(), Some(spray.now())),
            None => (None, None, None),
        };
        s.stamp = Some(Instant::now());
        s.spray_stats = spray.map(|spray| spray.stats());
        s.production = self.production;
        self.link.retries = self
            .bus
            .as_ref()
            .map_or(self.link.retries, |b| b.retry_count());
        self.link.wait_over_ms = self.wait_runs_over.as_secs_f32() * 1000.0;
        self.link.supply_rest = self.supply_rest;
        s.link = self.link;
        s.spray_painted = spray.map(|spray| spray.coverage().painted());
        // (The grid itself only when it has changed: it is a few thousand squares.)
        match spray {
            Some(spray) => {
                let cover = spray.coverage();
                if s.spray_cover
                    .as_ref()
                    .is_none_or(|had| (had.object, had.changes) != (cover.object, cover.changes))
                {
                    s.spray_cover = Some(Arc::new(cover.clone()));
                }
            }
            None => s.spray_cover = None,
        }
        s.recording = self.recorder.as_ref().map(|r| r.path.display().to_string());
        s.dancing = match &self.program {
            Program::Dance(d) => Some(format!(
                "{}  ·  {}",
                crate::dance::genre(d.genre).name,
                d.figure
            )),
            // On hold under the LiDAR: it goes on when the danger zone is clear.
            _ if self.dance_held => Some(format!(
                "{}  ·  on hold",
                crate::dance::genre(self.config.dance_genre).name
            )),
            // Still switched on, with the board away: it goes on when the board is back.
            _ if self.dance_when_back => Some(format!(
                "{}  ·  waiting for the board",
                crate::dance::genre(self.config.dance_genre).name
            )),
            _ => None,
        };
        s.health = self.health.clone();
        s.calibrating = matches!(self.program, Program::AutoCal(_));
        s.auto_calibration = self.auto_calibration();
        s.hardware_report = self.hardware_report.clone();
        s.strength_pending = self.strength_pending.iter().copied().collect();
        s.leader_connected = self.leader_bus.is_some()
            || (self.bus.is_some()
                && self
                    .config
                    .leader
                    .as_ref()
                    .map(|l| l.port.is_empty())
                    .unwrap_or(false));
        s.leader_port = self
            .config
            .leader
            .as_ref()
            .map(|l| l.port.clone())
            .unwrap_or_default();
        // Keep the follower views in the arm's order.
        let mut ordered: Vec<ServoView> = Vec::with_capacity(self.config.servos.len());
        for cal in &self.config.servos {
            ordered.push(
                self.views
                    .iter()
                    .find(|v| v.id == cal.id)
                    .cloned()
                    .unwrap_or(ServoView {
                        id: cal.id,
                        ..Default::default()
                    }),
            );
        }
        s.servos = ordered;
        s.leader = self.leader_views.clone();
        s.config = self.config.clone();
        s.estop = self.estop;
        s.mode = Some(self.mode);
        s.speed_index = self.speed_index;
    }

    // -- what the calibration needs to reach ----------------------------------------------

    /// How long the window may be silent before a held key is let go: three tenths of a
    /// second, or three of its frames on a computer too slow to draw that often (a second and
    /// a half at the most).
    pub(crate) fn watchdog_s(&self) -> f64 {
        KEYS_WATCHDOG_S.max(3.0 * self.window_pace).min(1.5)
    }

    pub(crate) fn no_program(&self) -> bool {
        matches!(self.program, Program::None)
    }

    /// How long since a key was held or the arm was moved from the window (seconds).
    pub(crate) fn keys_idle_for(&self) -> f64 {
        self.t - self.keys_alive
    }

    /// A key is held, or a joint is on its way somewhere.
    pub(crate) fn driven(&self) -> bool {
        self.homing
            || self.jog_keys.values().any(|d| *d != 0)
            || self.joints.values().any(|j| j.axis.vel.abs() > 1.0)
    }

    pub(crate) fn bus_was_busy(&mut self) {
        self.late_excused = true;
    }

    pub(crate) fn set_resting(&mut self, targets: Vec<(u8, i32)>) {
        self.resting = Some(targets);
    }

    pub(crate) fn is_resting(&self) -> bool {
        self.resting.is_some()
    }

    pub(crate) fn touch_keys(&mut self) {
        self.keys_alive = self.t;
    }

    pub(crate) fn set_autocal(&mut self, cal: crate::calib::AutoCal) {
        self.program = Program::AutoCal(cal);
    }

    fn connect(&mut self, port: Option<String>) -> Result<()> {
        let result = self.connect_inner(port);
        self.set_connecting("");
        match result {
            Ok(()) => {
                self.access_problem = None;
                Ok(())
            }
            Err(e) => {
                let text = e.to_string();
                // Every attempt probes the refused port again, so any other outcome — it opened, it
                // went away, something else has it — means the access problem is over.
                self.access_problem = permission_denied_port(&text);
                Err(anyhow!("{}", friendly_open_error(&text)))
            }
        }
    }

    /// Quietly try to connect to whatever board is there; the same message is not repeated.
    fn try_auto_connect(&mut self) {
        let ports = list_ports();
        let any_usb = ports.iter().any(|p| p.is_usb);
        self.shared.lock().unwrap_or_else(|e| e.into_inner()).ports = ports;
        // A chosen port, or one the OS refused, is retried as itself, so a fix or a replug is picked up.
        let target = self
            .pinned_port
            .clone()
            .or_else(|| self.access_problem.clone());
        if target.is_none() && !any_usb {
            self.auto_message("Waiting for the servo board — plug it in by USB.");
            return;
        }
        match self.connect(target) {
            Ok(()) => self.last_auto_message.clear(),
            Err(e) => {
                let text = e.to_string();
                self.auto_message(&text);
            }
        }
    }

    fn auto_message(&mut self, text: &str) {
        if self.last_auto_message != text {
            self.last_auto_message = text.to_string();
            self.log(
                text,
                self.access_problem.is_some()
                    || text.contains("no servo")
                    || text.contains("in use"),
            );
        }
    }

    /// Time a few pings to the first servo. A reply that takes longer than the servo itself needs is the
    /// USB adapter buffering (FTDI's 16 ms latency timer, a slow hub): widen the reply timeout so reads
    /// do not fail, and tell the operator, because the loop rate will show it.
    fn measure_adapter(&mut self) {
        let first = self
            .shared
            .lock()
            .unwrap()
            .scan
            .as_ref()
            .and_then(|s| s.servos.first().map(|v| v.id));
        let Some(id) = first else { return };
        let Some(bus) = self.bus.as_mut() else { return };
        let mut worst = Duration::ZERO;
        for _ in 0..3 {
            let t = Instant::now();
            if let Ok(Some(_)) = bus.ping(id) {
                worst = worst.max(t.elapsed());
            }
        }
        if worst > Duration::from_millis(4) {
            let timeout = worst * 2 + Duration::from_millis(2);
            bus.set_reply_timeout(timeout);
            let ms = worst.as_secs_f32() * 1000.0;
            self.log(
                &format!(
                    "Slow USB adapter: a reply takes {ms:.0} ms. The loop will run under 100 Hz. FTDI adapters: set the latency timer to 1 ms (guide §9)."
                ),
                true,
            );
        }
    }

    /// One row of the session file: where every joint was asked to be and was, and the tool.
    fn record_tick(&mut self) {
        let spray = match &self.program {
            Program::Spray(spray) => Some(spray),
            _ => self.spray_stopped.as_ref(),
        };
        let (program, at, mark) = match spray {
            Some(spray) => (spray.figure(), Some(spray.now()), spray.mark()),
            None => (
                match &self.program {
                    Program::Dance(_) => "dance".to_string(),
                    _ if self.estop => "stopped".to_string(),
                    _ => String::new(),
                },
                None,
                None,
            ),
        };
        let joints: Vec<crate::record::JointRow> = self
            .config
            .servos
            .iter()
            .map(|cal| {
                let view = self.view(cal.id);
                let joint = self.joints.get(&cal.id);
                crate::record::JointRow {
                    id: cal.id,
                    set: joint.map(|j| j.axis.pos),
                    goal: joint.map(|j| j.sent),
                    read: view.filter(|v| v.online).map(|v| v.position),
                    load: view.map(|v| signed_load_percent(v.load)),
                    temperature: view.map(|v| v.temperature),
                    voltage: view.map(|v| v.voltage),
                }
            })
            .collect();
        let row = crate::record::Row {
            t: self.t,
            program,
            at,
            joints,
            mark,
        };
        if let Some(recorder) = self.recorder.as_mut() {
            recorder.write(row);
        }
    }

    /// The most torque a servo is allowed: all of it. (LeRobot also halves the gripper's. That
    /// halves how fast it can move as well, and the dance and the spray move it at full speed; what
    /// burns a gripper out is squeezing for long, which the protection below guards against.)
    pub(crate) fn torque_ceiling(&self, _id: u8) -> u16 {
        FULL_TORQUE
    }

    /// This is the gripper, and it is to be protected: it gives up a long squeeze sooner, and at
    /// a lower current, than the other joints.
    pub(crate) fn protected_gripper(&self, id: u8) -> bool {
        let order = self.config.ids();
        self.config.protect_gripper && order.len() >= 6 && order[5] == id
    }

    /// What registers 85 and 81 are to hold: the quickest answer; or else LeRobot's 254 in 85, as
    /// every version has written, and 81 as the servo had it before this program changed it (if it
    /// ever did), or untouched.
    fn wanted_response(&self, id: u8) -> Vec<(u8, u8)> {
        if self.config.fast_response {
            vec![(REG_MAX_ACCELERATION, 0), (REG_HIDDEN_RAMP, 1)]
        } else {
            let mut wanted = vec![(REG_MAX_ACCELERATION, 254)];
            if let Some(was) = self.found_81.get(&id) {
                wanted.push((REG_HIDDEN_RAMP, *was));
            }
            wanted
        }
    }

    /// The acceleration byte every streamed goal carries. With the quick response the servo's own
    /// profile is turned off, and it stays off only while this is 0.
    pub(crate) fn stream_acceleration(&self) -> u8 {
        if self.config.fast_response {
            0
        } else {
            STREAM_ACCELERATION
        }
    }

    /// Put registers 85 and 81 of one servo where they belong. They live in RAM, so a servo that
    /// lost power has its factory values back, and this is done again whenever it is held, and
    /// now and then besides. True if anything had to be written.
    pub(crate) fn apply_response(&mut self, id: u8) -> bool {
        // (What 81 held before this program first changed it, to put back when Fast response
        // is turned off again.)
        if self.config.fast_response && !self.found_81.contains_key(&id) {
            if let Some(was) = self
                .bus
                .as_mut()
                .and_then(|b| b.read_u8(id, REG_HIDDEN_RAMP).ok())
            {
                self.found_81.insert(id, was);
            }
        }
        let wanted = self.wanted_response(id);
        let Some(bus) = self.bus.as_mut() else {
            return false;
        };
        let mut wrote = false;
        for (reg, value) in wanted {
            // A firmware without the register does not answer, and is left alone.
            if let Ok(have) = bus.read_u8(id, reg) {
                if have != value && bus.write_u8(id, reg, value).is_ok() {
                    wrote = true;
                }
            }
        }
        wrote
    }

    /// Look at one servo's response registers (each in turn, one every few seconds), and put
    /// them right if it has lost them.
    fn keep_response(&mut self) {
        let ids: Vec<u8> = self
            .config
            .ids()
            .into_iter()
            .filter(|id| self.view(*id).is_some())
            .collect();
        if ids.is_empty() {
            return;
        }
        self.response_turn = (self.response_turn + 1) % ids.len();
        let id = ids[self.response_turn];
        if self.apply_response(id) {
            let name = self.name(id);
            self.log(
                &format!("{name} had its factory response settings back (it had lost power for a moment): they are set again."),
                false,
            );
        }
    }

    /// How fast to ask a servo to go: counts a second, as every STS3215 this program has driven
    /// takes it. (Version 1.0.0-beta.26 read meanings into the Phase byte from a secondary
    /// source, sent goal speeds in fifties to servos whose Phase has bits 2 and 3 set, which is how
    /// the SO-101 it was written for came, and the arm all but stood still. The Phase byte is now
    /// only read, and shown in the hardware report.)
    pub(crate) fn speed_units(&self, _id: u8, counts_per_s: f32) -> i32 {
        (counts_per_s.round() as i32).max(1)
    }

    /// The goal speed that means "as fast as it can": 0.
    pub(crate) fn no_speed_limit(&self, _id: u8) -> i32 {
        0
    }

    /// On Linux, an FTDI adapter holds every reply back for its latency timer (16 ms as it comes,
    /// longer than a tick). What it is set to, for the adapter of this port, if it has one.
    pub(crate) fn latency_timer_ms(port: &str) -> Option<u32> {
        let name = std::path::Path::new(port).file_name()?.to_str()?;
        let path = format!("/sys/bus/usb-serial/devices/{name}/latency_timer");
        std::fs::read_to_string(path).ok()?.trim().parse().ok()
    }

    pub(crate) fn refresh_registers(&mut self, id: u8) {
        if let Some(phase) = self
            .bus
            .as_mut()
            .and_then(|b| b.read_u8(id, REG_PHASE).ok())
        {
            self.phase.insert(id, phase);
        }
        let Some(bus) = self.bus.as_mut() else { return };
        let offset = bus.read_u16(id, REG_HOMING_OFFSET).ok().map(decode_offset);
        let lo = bus.read_u16(id, REG_MIN_POSITION).ok().map(|v| v as i32);
        let hi = bus.read_u16(id, REG_MAX_POSITION).ok().map(|v| v as i32);
        let torque = bus.read_u8(id, REG_TORQUE_ENABLE).ok().map(|v| v != 0);
        if let Some(t) = torque {
            self.torque.insert(id, t);
        }
        let view = match self.views.iter_mut().find(|v| v.id == id) {
            Some(v) => v,
            None => {
                self.views.push(ServoView {
                    id,
                    ..Default::default()
                });
                self.views.last_mut().unwrap()
            }
        };
        view.register_offset = offset;
        view.register_limits = lo.zip(hi);
        if let Some(t) = torque {
            view.torque = t;
        }
    }

    /// Probe every USB serial port with one broadcast ping; the one with servos wins. Ports from the
    /// chips the known boards use are tried first, and the port that worked last time before them.
    fn find_board(&mut self) -> Result<String> {
        let ports = list_ports();
        self.shared.lock().unwrap_or_else(|e| e.into_inner()).ports = ports.clone();
        let mut candidates: Vec<&PortInfo> = ports
            .iter()
            .filter(|p| p.is_usb || Some(&p.name) == self.access_problem.as_ref())
            .collect();
        candidates.sort_by_key(|p| (p.name != self.config.last_port, !p.looks_like_adapter));
        let mut denied: Vec<String> = Vec::new();
        let mut answering: Vec<String> = Vec::new();
        // Known adapter chips first, then any other USB serial device, and the first that answers wins:
        // an unrelated device (a printer, an Arduino, which a port open resets) is only touched when
        // no board was found on the likely ports.
        for p in &candidates {
            self.set_connecting(&format!("Probing {}…", p.name));
            match SerialBus::open(&p.name, DEFAULT_BAUD) {
                Ok(mut bus) => {
                    if let Ok((ids, garbled)) = bus.broadcast_ping() {
                        if !ids.is_empty() || garbled {
                            answering.push(p.name.clone());
                            break;
                        }
                    }
                }
                Err(e) => {
                    if permission_denied_port(&e.to_string()).is_some() {
                        denied.push(p.name.clone());
                    }
                }
            }
        }
        match answering.len() {
            1 => Ok(answering.remove(0)),
            0 if !denied.is_empty() => bail!("could not open {}: Permission denied", denied[0]),
            0 if candidates.is_empty() => bail!("No servo board found. Plug it in by USB."),
            _ => bail!("A board is there but no servo answered. Check servo power and the cable to the first servo."),
        }
    }

    /// Linux: one `pkexec` prompt installs a udev rule for the known adapter chips (so the port is usable
    /// at once, by the logged-in user) and adds the user to `dialout` (so it stays usable after a reboot).
    fn fix_access(&mut self) -> Result<()> {
        if !cfg!(target_os = "linux") {
            bail!("On Windows, close whatever program is using the port, then connect again.");
        }
        let user = std::env::var("SUDO_USER")
            .or_else(|_| std::env::var("USER"))
            .unwrap_or_default();
        // The known adapter chips, plus whatever chip the refused port actually has.
        let mut vids: Vec<u16> = ADAPTER_VIDS.to_vec();
        if let Some(port) = &self.access_problem {
            if let Some(vid) = list_ports()
                .iter()
                .find(|p| &p.name == port)
                .and_then(|p| p.vid)
            {
                if !vids.contains(&vid) {
                    vids.push(vid);
                }
            }
        }
        let rule: String = vids
            .iter()
            .map(|v| {
                format!(
                    "SUBSYSTEM==\"tty\", ATTRS{{idVendor}}==\"{v:04x}\", MODE=\"0666\", TAG+=\"uaccess\", ENV{{ID_MM_DEVICE_IGNORE}}=\"1\"\n"
                )
            })
            .collect();
        // FTDI adapters hold every reply back for up to 16 ms as they come: 1 ms instead.
        let rule = format!("{rule}ACTION==\"add\", SUBSYSTEM==\"usb-serial\", DRIVER==\"ftdi_sio\", ATTR{{latency_timer}}=\"1\"\n");
        let script = format!(
            "printf '%b' '{rule}' > /etc/udev/rules.d/60-servoctl.rules && udevadm control --reload-rules && udevadm trigger --subsystem-match=tty && udevadm trigger --action=add --subsystem-match=usb-serial{}",
            if user.is_empty() { String::new() } else { format!(" && usermod -aG dialout '{user}'") }
        );
        self.log(
            "Asking for permission to fix serial-port access (a password prompt opens)…",
            false,
        );
        let tx = self.self_tx.clone();
        std::thread::spawn(move || {
            let status = std::process::Command::new("pkexec")
                .arg("sh")
                .arg("-c")
                .arg(&script)
                .status();
            let manual = "Run:  sudo usermod -aG dialout $USER   then log out and in.";
            match status {
                Ok(st) if st.success() => {
                    let _ = tx.send(Command::Note("Access fixed. Connecting…".into(), false));
                    std::thread::sleep(Duration::from_millis(800));
                    let _ = tx.send(Command::Connect { port: None });
                }
                Ok(_) => {
                    let _ = tx.send(Command::Note(
                        format!("The password prompt was cancelled. {manual}"),
                        true,
                    ));
                }
                Err(_) => {
                    let _ = tx.send(Command::Note(
                        format!("Could not ask for permission (pkexec is not installed). {manual}"),
                        true,
                    ));
                }
            }
        });
        Ok(())
    }

    fn scan(&mut self) -> Result<()> {
        self.scan_with(false)
    }

    /// `quiet`: an automatic scan, which only speaks when something changed.
    pub(crate) fn scan_with(&mut self, quiet: bool) -> Result<()> {
        let bus = self.bus.as_mut().ok_or_else(|| anyhow!("not connected"))?;
        let result = scan_bus(bus.as_mut())?;
        let n = result.servos.len();
        let ids: Vec<String> = result.servos.iter().map(|s| s.id.to_string()).collect();
        let same_as_before = self
            .shared
            .lock()
            .unwrap()
            .scan
            .as_ref()
            .map(|prev| {
                prev.servos.iter().map(|s| s.id).collect::<Vec<_>>()
                    == result.servos.iter().map(|s| s.id).collect::<Vec<_>>()
                    && prev.garbled == result.garbled
            })
            .unwrap_or(false);
        self.last_scan = Instant::now();
        if quiet && same_as_before {
            self.shared.lock().unwrap_or_else(|e| e.into_inner()).scan = Some(result);
            return Ok(());
        }
        self.log(
            &format!(
                "Found {n} servo{}{}{}",
                if n == 1 { "" } else { "s" },
                if n > 0 {
                    format!(": {}", ids.join(", "))
                } else {
                    String::new()
                },
                if result.garbled {
                    " — some replies were garbled; two servos may share an ID"
                } else {
                    ""
                }
            ),
            false,
        );
        // Servo IDs 1..6 on a fresh arm with no config yet: adopt them in order.
        if self.config.servos.is_empty() && !result.servos.is_empty() {
            let adopted: Vec<u8> = result.servos.iter().map(|s| s.id).collect();
            for id in &adopted {
                self.config.add_servo(*id);
                self.plug.fresh.insert(*id);
            }
            let _ = self.config.save();
            for id in adopted {
                self.refresh_registers(id);
            }
            self.apply_strength_all();
        }
        self.shared.lock().unwrap_or_else(|e| e.into_inner()).scan = Some(result);
        Ok(())
    }

    pub(crate) fn assign_id(&mut self, from: u8, to: u8) -> Result<()> {
        let bus = self.bus.as_mut().ok_or_else(|| anyhow!("not connected"))?;
        assign_servo_id(bus.as_mut(), from, to)?;
        self.torque.remove(&from);
        self.torque.insert(to, false);
        // A servo the operator just numbered belongs to this arm.
        let added = self.config.find(to).is_none();
        if added {
            self.config.add_servo(to);
            let _ = self.config.save();
            self.refresh_registers(to);
            self.apply_strength(to);
        }
        self.log(
            &format!(
                "Servo ID {from} → {to}.{}",
                if added { " Added to the arm." } else { "" }
            ),
            false,
        );
        self.scan()
    }

    fn connect_leader(&mut self, port: String) -> Result<()> {
        self.leader_bus = None;
        self.leader_views.clear();
        if port.is_empty() {
            self.log("Leader shares the follower's bus.", false);
        } else if self.mock {
            let ids: Vec<u8> = self
                .config
                .leader
                .as_ref()
                .map(|l| {
                    l.pairs
                        .iter()
                        .map(|p| p.leader.id)
                        .filter(|i| *i != 0)
                        .collect()
                })
                .unwrap_or_default();
            self.leader_bus = Some(Box::new(SimBus::new(&ids)));
            self.log("Leader: simulated bus.", false);
        } else {
            self.leader_bus = Some(Box::new(SerialBus::open(&port, DEFAULT_BAUD)?));
            self.log(&format!("Leader connected on {port}."), false);
        }
        self.config.ensure_leader().port = port;
        self.config.save()?;
        Ok(())
    }

    fn leader_bus_mut(&mut self) -> Result<&mut dyn Bus> {
        let same = self
            .config
            .leader
            .as_ref()
            .map(|l| l.port.is_empty())
            .unwrap_or(true);
        let bus: Option<&mut Box<dyn Bus>> = if same {
            self.bus.as_mut()
        } else {
            self.leader_bus.as_mut()
        };
        match bus {
            Some(b) => Ok(&mut **b),
            None => Err(anyhow!("the leader is not connected")),
        }
    }

    fn leader_id(&self, index: usize) -> Result<u8> {
        self.config
            .leader
            .as_ref()
            .and_then(|l| l.pairs.get(index))
            .map(|p| p.leader.id)
            .filter(|id| *id != 0)
            .ok_or_else(|| anyhow!("leader joint {} has no servo ID set", index + 1))
    }

    fn leader_write_u8(&mut self, id: u8, reg: u8, value: u8) -> Result<()> {
        self.leader_bus_mut()?.write_u8(id, reg, value)
    }

    fn leader_scan(&mut self) -> Result<()> {
        let result = scan_bus(self.leader_bus_mut()?)?;
        let ids: Vec<String> = result.servos.iter().map(|s| s.id.to_string()).collect();
        self.log(
            &format!(
                "Leader scan: {} servo(s) [{}]",
                result.servos.len(),
                ids.join(", ")
            ),
            false,
        );
        self.shared
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .leader_scan = Some(result);
        Ok(())
    }

    fn read_leader(&mut self) -> Result<()> {
        let Some(leader) = self.config.leader.clone() else {
            return Ok(());
        };
        let ids: Vec<u8> = leader
            .pairs
            .iter()
            .map(|p| p.leader.id)
            .filter(|id| *id != 0)
            .collect();
        if ids.is_empty() {
            return Ok(());
        }
        let bus = match self.leader_bus.as_mut() {
            Some(b) => b,
            None if leader.port.is_empty() => {
                self.bus.as_mut().ok_or_else(|| anyhow!("not connected"))?
            }
            None => return Ok(()),
        };
        let replies = bus.sync_read(&ids, STATUS_BLOCK_START, STATUS_BLOCK_LEN)?;
        for (id, status) in replies {
            let view = match self.leader_views.iter_mut().find(|v| v.id == id) {
                Some(v) => v,
                None => {
                    self.leader_views.push(ServoView {
                        id,
                        ..Default::default()
                    });
                    self.leader_views.last_mut().unwrap()
                }
            };
            match status.and_then(|s| decode_status_block(&s.params)) {
                Some(block) => {
                    view.online = true;
                    view.position = block.position;
                    view.load = block.load;
                    view.voltage = block.voltage;
                    view.temperature = block.temperature;
                    view.sweep = None;
                    for (index, pair) in leader.pairs.iter().enumerate() {
                        if pair.leader.id == id {
                            if let Some(range) = self.leader_sweeping.get_mut(&index) {
                                range.0 = range.0.min(block.position);
                                range.1 = range.1.max(block.position);
                                view.sweep = Some(*range);
                            }
                        }
                    }
                }
                None => view.online = false,
            }
        }
        Ok(())
    }

    fn set_connecting(&mut self, text: &str) {
        self.shared
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .connecting = text.to_string();
    }

    /// Settings inside the servo that would stop it working, put right. Only what is unambiguous
    /// unless `restore_calibration` is set, in which case this program's saved zero and travel are
    /// written back too. Writing needs the servo unpowered, and this leaves it unpowered when it
    /// wrote anything. Returns what was changed, in plain words.
    pub(crate) fn repair_settings(
        &mut self,
        id: u8,
        restore_calibration: bool,
    ) -> Result<Vec<String>> {
        let cal = self.config.find(id).cloned();
        let bus = self.bus.as_mut().ok_or_else(|| anyhow!("not connected"))?;
        let mut writes: Vec<(u8, Vec<u8>)> = Vec::new();
        let mut fixed: Vec<String> = Vec::new();

        let mode = bus.read_u8(id, REG_OPERATING_MODE)?;
        if mode != 0 {
            writes.push((REG_OPERATING_MODE, vec![0]));
            fixed.push(format!(
                "it was in the wrong mode ({mode}) and could not go to a position; it is a position servo again"
            ));
        }
        let lo = bus.read_u16(id, REG_MIN_POSITION)? as i32;
        let hi = bus.read_u16(id, REG_MAX_POSITION)? as i32;
        let saved = cal
            .as_ref()
            .filter(|c| c.calibrated && restore_calibration)
            .map(|c| {
                if c.free_rotation {
                    (0, POSITION_MAX)
                } else {
                    (c.min_counts, c.max_counts)
                }
            });
        let nonsense = lo >= hi || hi > POSITION_MAX;
        let limits = match saved {
            Some(want) if want != (lo, hi) => {
                fixed.push(format!(
                    "the travel stored in it ({lo}..{hi}) did not match its calibration; the calibrated travel ({}..{}) is written back",
                    want.0, want.1
                ));
                Some(want)
            }
            None if nonsense => {
                fixed.push(format!(
                    "the travel stored in it made no sense ({lo}..{hi}), so it refused to move; it is reset to the full turn"
                ));
                Some((0, POSITION_MAX))
            }
            _ => None,
        };
        if let Some((lo, hi)) = limits {
            writes.push((REG_MIN_POSITION, word_bytes(lo as u16).to_vec()));
            writes.push((REG_MAX_POSITION, word_bytes(hi as u16).to_vec()));
        }
        if restore_calibration {
            let saved_zero = cal
                .as_ref()
                .filter(|c| c.calibrated)
                .and_then(|c| c.zero_offset);
            if let Some(zero) = saved_zero {
                let have = decode_offset(bus.read_u16(id, REG_HOMING_OFFSET)?);
                if have != zero {
                    if let Ok(raw) = encode_offset(zero) {
                        writes.push((REG_HOMING_OFFSET, word_bytes(raw).to_vec()));
                        fixed.push(format!(
                            "its zero had been changed by something else ({have}); the calibrated zero ({zero}) is written back"
                        ));
                    }
                }
            }
        }
        if !writes.is_empty() {
            write_eeprom(bus.as_mut(), id, &writes)?;
            self.torque.insert(id, false);
            self.joints.remove(&id);
            if let Some(v) = self.views.iter_mut().find(|v| v.id == id) {
                v.torque = false;
            }
        }
        let ceiling = self.torque_ceiling(id);
        let bus = self.bus.as_mut().ok_or_else(|| anyhow!("not connected"))?;
        if let Ok(limit) = bus.read_u16(id, REG_TORQUE_LIMIT) {
            if limit < ceiling {
                bus.write_u16(id, REG_TORQUE_LIMIT, ceiling)?;
                fixed.push(format!(
                    "its strength was turned down to {}%; it is back at 100%",
                    limit / 10
                ));
            }
        }
        // An open settings memory is not a fault (other software leaves it open on purpose), so it is
        // closed without a word.
        if let Ok(0) = bus.read_u8(id, REG_LOCK) {
            bus.write_u8(id, REG_LOCK, 1)?;
        }
        if !writes.is_empty() {
            self.refresh_registers(id);
        }
        Ok(fixed)
    }

    /// Every arm servo gets the chosen strength: the RAM torque limit at once, the EEPROM settings
    /// now if it is free, otherwise the next time it is let go (an EEPROM write needs torque off, and
    /// taking torque off a loaded joint would drop it).
    fn apply_strength_all(&mut self) {
        let ids = self.config.ids();
        let mut deferred = Vec::new();
        for id in ids {
            let ceiling = self.torque_ceiling(id);
            if let Some(bus) = self.bus.as_mut() {
                let _ = bus.write_u16(id, REG_TORQUE_LIMIT, ceiling);
            }
            if self.torque.get(&id).copied().unwrap_or(false) {
                self.strength_pending.insert(id);
                deferred.push(id);
            } else {
                self.apply_strength(id);
            }
        }
        if !deferred.is_empty() {
            let names: Vec<String> = deferred
                .iter()
                .map(|id| {
                    self.config
                        .find(*id)
                        .map(|c| c.name.clone())
                        .unwrap_or(id.to_string())
                })
                .collect();
            self.log(
                &format!(
                    "Tuning for {} waits until the joint is let go (the servo only takes it unpowered).",
                    names.join(", ")
                ),
                false,
            );
        }
    }

    /// Write the strength profile into one free servo, touching only registers that differ.
    pub(crate) fn apply_strength(&mut self, id: u8) {
        self.strength_pending.remove(&id);
        self.apply_response(id);
        let profile = self.config.strength.profile();
        let ceiling = self.torque_ceiling(id);
        let gripper = self.protected_gripper(id);
        let Some(bus) = self.bus.as_mut() else { return };
        let mut writes: Vec<(u8, Vec<u8>)> = Vec::new();
        for (reg, value) in profile.registers() {
            // The gripper, protected, gives up a squeeze sooner (LeRobot's setting).
            let value = if gripper && reg == REG_OVERLOAD_TORQUE {
                GRIPPER_OVERLOAD
            } else {
                value
            };
            match bus.read_u8(id, reg) {
                Ok(have) if have == value => {}
                Ok(_) => writes.push((reg, vec![value])),
                Err(_) => return, // not answering: next time
            }
        }
        match bus.read_u16(id, REG_MAX_TORQUE) {
            Ok(have) if have == ceiling => {}
            Ok(_) => writes.push((REG_MAX_TORQUE, word_bytes(ceiling).to_vec())),
            Err(_) => return,
        }
        if gripper {
            match bus.read_u16(id, REG_PROTECTION_CURRENT) {
                Ok(have) if have == GRIPPER_CURRENT => {}
                Ok(_) => {
                    writes.push((REG_PROTECTION_CURRENT, word_bytes(GRIPPER_CURRENT).to_vec()))
                }
                Err(_) => {} // a firmware without it is left alone
            }
        }
        let _ = bus.write_u16(id, REG_TORQUE_LIMIT, ceiling);
        if writes.is_empty() {
            return;
        }
        let n = writes.len();
        match write_eeprom(bus.as_mut(), id, &writes) {
            Ok(()) => {
                self.torque.insert(id, false);
                let name = self
                    .config
                    .find(id)
                    .map(|c| c.name.clone())
                    .unwrap_or_default();
                self.log(
                    &format!(
                        "{name} (servo {id}): {} tuning written ({n} setting{}).",
                        self.config.strength.label(),
                        if n == 1 { "" } else { "s" }
                    ),
                    false,
                );
            }
            Err(e) => self.log(&format!("servo {id}: tuning not written: {e}"), true),
        }
    }

    fn set_leader_zero(&mut self, index: usize) -> Result<()> {
        let id = self.leader_id(index)?;
        let result = zero_servo(self.leader_bus_mut()?, id)?;
        if let Some(pair) = self
            .config
            .leader
            .as_mut()
            .and_then(|l| l.pairs.get_mut(index))
        {
            pair.leader.zero_offset = Some(result.0);
            pair.leader.min_counts = 0;
            pair.leader.max_counts = POSITION_MAX;
            pair.leader.calibrated = false;
        }
        self.config.save()?;
        self.log(
            &format!("Leader servo {id} zeroed: now reads {}.", result.1),
            false,
        );
        Ok(())
    }

    fn save_leader_limits(&mut self, index: usize, min_counts: i32, max_counts: i32) -> Result<()> {
        self.leader_sweeping.remove(&index);
        let id = self.leader_id(index)?;
        if min_counts >= max_counts {
            bail!("the leader's sweep found no travel; move the joint from stop to stop");
        }
        // The leader is a sensor: its own registers are left at the full turn (it is never driven), and the
        // measured travel lives in the config for the range map.
        if let Some(pair) = self
            .config
            .leader
            .as_mut()
            .and_then(|l| l.pairs.get_mut(index))
        {
            pair.leader.min_counts = min_counts;
            pair.leader.max_counts = max_counts;
            pair.leader.calibrated = true;
        }
        self.config.save()?;
        self.log(
            &format!(
                "Leader servo {id} travel saved: {:.1}° .. {:.1}°.",
                counts_to_degrees(min_counts),
                counts_to_degrees(max_counts)
            ),
            false,
        );
        Ok(())
    }
}

/// The session log: everything the status line ever said, kept in a file beside the settings, so
/// that what happened on an arm can be read afterwards. Started afresh when it passes a megabyte.
fn open_logfile() -> Option<std::fs::File> {
    if crate::arm::quiet() {
        return None;
    }
    let path = ArmConfig::path().with_file_name("servoctl.log");
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    if std::fs::metadata(&path)
        .map(|m| m.len() > 1_000_000)
        .unwrap_or(false)
    {
        let _ = std::fs::rename(&path, path.with_file_name("servoctl.log.1"));
    }
    std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
        .ok()
}

/// Date and time, UTC, for the log and the report: `2026-11-24 09:15:02`.
pub fn clock_text() -> String {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let days = secs / 86_400;
    let (h, m, s) = ((secs % 86_400) / 3600, (secs % 3600) / 60, secs % 60);
    // Civil date from days since 1970 (Howard Hinnant's algorithm).
    let z = days as i64 + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + if month <= 2 { 1 } else { 0 };
    format!("{year:04}-{month:02}-{day:02} {h:02}:{m:02}:{s:02}")
}

/// Start the control thread. Returns the shared snapshot and the command channel.
pub fn start(mock: bool) -> (Arc<Mutex<Shared>>, Sender<Command>) {
    let (tx, rx) = std::sync::mpsc::channel();
    let config = ArmConfig::load();
    let shared = Arc::new(Mutex::new(Shared {
        config: config.clone(),
        speed_index: 1,
        ports: list_ports(),
        ..Default::default()
    }));
    let shared_for_thread = Arc::clone(&shared);
    let self_tx = tx.clone();
    std::thread::Builder::new()
        .name("servo-bus".into())
        .spawn(move || {
            crate::os::control_thread_first();
            // A bug in the loop must not take the window with it: the servos keep holding on their own,
            // and the operator is told to restart.
            let shared_for_panic = Arc::clone(&shared_for_thread);
            let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(move || {
                let mut c = Controller::new(shared_for_thread, rx, self_tx, config, mock);
                c.run();
            }));
            if let Err(payload) = result {
                let msg = payload
                    .downcast_ref::<String>()
                    .cloned()
                    .or_else(|| payload.downcast_ref::<&str>().map(|s| s.to_string()))
                    .unwrap_or_else(|| "unknown error".into());
                log::error!("control thread crashed: {msg}");
                let mut s = shared_for_panic.lock().unwrap_or_else(|e| e.into_inner());
                s.connected = false;
                s.watching = false;
                s.connecting.clear();
                s.log.push_back(LogLine {
                    at: Instant::now(),
                    text: format!("The control loop crashed ({msg}). The servos are holding where they are. Close and reopen the program."),
                    error: true,
                });
            }
        })
        .expect("spawn servo thread");
    (shared, tx)
}

/// The port named in an "operating system refused to open it" error, when that is what the error is.
///
/// Linux reports a missing group membership as `Permission denied`; Windows reports a port another program
/// holds as `Access is denied`. Both are "the OS, not the servos" and get the same treatment in the UI.
/// Operating-system wording turned into what to do about it.
pub fn friendly_open_error(text: &str) -> String {
    let lower = text.to_ascii_lowercase();
    let port = text
        .split("open ")
        .nth(1)
        .and_then(|a| a.split(':').next())
        .map(|p| p.trim().to_string());
    match port {
        Some(port) if lower.contains("resource busy") || lower.contains("in use") => format!(
            "{port} is in use by another program. Close it, or unplug and replug the board."
        ),
        Some(port) if lower.contains("no such file") || lower.contains("cannot find") => {
            format!("{port} is gone. Unplugged? It reconnects by itself when plugged in.")
        }
        _ => text.to_string(),
    }
}

pub fn permission_denied_port(text: &str) -> Option<String> {
    let lower = text.to_ascii_lowercase();
    if !(lower.contains("permission denied")
        || lower.contains("access is denied")
        || lower.contains("eacces"))
    {
        return None;
    }
    // "could not open /dev/ttyACM0: Permission denied"
    let after = text.split("open ").nth(1)?;
    Some(after.split(':').next()?.trim().to_string())
}

fn require_single(bus: &mut dyn Bus, id: u8) -> Result<()> {
    match bus.ping(id) {
        Ok(Some(_)) => {}
        Ok(None) => bail!("no servo answers on ID {id}"),
        Err(e) => {
            bail!("{e}: more than one servo seems to answer on ID {id}; give each its own ID first")
        }
    }
    for _ in 0..3 {
        if bus.read(id, REG_PRESENT_POSITION, 2).is_err() && bus.last_read_was_corrupt() {
            bail!("more than one servo seems to answer on ID {id}; give each its own ID before changing its settings");
        }
    }
    Ok(())
}

/// Make the servo's present pose read the centre. Returns (new offset, position read back, old offset).
/// The readback is the proof: if the servo does not read the centre, the old offset is put back.
fn zero_servo(bus: &mut dyn Bus, id: u8) -> Result<(i32, i32, i32)> {
    require_single(bus, id)?;
    let present = bus.read_u16(id, REG_PRESENT_POSITION)? as i32;
    let current = decode_offset(bus.read_u16(id, REG_HOMING_OFFSET)?);
    let offset = zero_offset_for(present, current);
    let encoded = encode_offset(offset).map_err(|e| anyhow!(e))?;
    write_eeprom(
        bus,
        id,
        &[
            (REG_HOMING_OFFSET, word_bytes(encoded).to_vec()),
            (REG_MIN_POSITION, word_bytes(0).to_vec()),
            (REG_MAX_POSITION, word_bytes(POSITION_MAX as u16).to_vec()),
        ],
    )?;
    std::thread::sleep(Duration::from_millis(20));
    let stored = decode_offset(bus.read_u16(id, REG_HOMING_OFFSET)?);
    let now = bus.read_u16(id, REG_PRESENT_POSITION)? as i32;
    if stored == offset && (now - CENTRE).abs() > ZERO_TOLERANCE {
        let old = encode_offset(current).map_err(|e| anyhow!(e))?;
        write_eeprom(bus, id, &[(REG_HOMING_OFFSET, word_bytes(old).to_vec())])?;
        bail!("servo {id} read {now} after zeroing, not {CENTRE}; its offset was put back to {current}. This firmware does not apply the offset the way the zero assumes.");
    }
    if stored != offset {
        bail!("servo {id} holds offset {stored} after {offset} was written");
    }
    Ok((stored, now, current))
}

fn assign_servo_id(bus: &mut dyn Bus, from: u8, to: u8) -> Result<()> {
    if to == 0 || to > MAX_SERVO_ID {
        bail!("ID {to} cannot be used; choose 1..{MAX_SERVO_ID}");
    }
    if from == to {
        bail!("the servo is already ID {to}");
    }
    require_single(bus, from)?;
    if bus.ping(to)?.is_some() {
        bail!("ID {to} is already used by another servo on this bus");
    }
    bus.write_u8(from, REG_TORQUE_ENABLE, 0)?;
    bus.write_u8(from, REG_LOCK, 0)?;
    // The reply to the ID write may come back on either ID; the pings afterwards are the proof.
    let _ = bus.write_u8(from, REG_ID, to);
    std::thread::sleep(Duration::from_millis(50));
    let _ = bus.write_u8(to, REG_LOCK, 1);
    if bus.ping(to)?.is_none() {
        bail!("the servo did not answer on ID {to} after the write");
    }
    if bus.ping(from)?.is_some() {
        bail!("a servo still answers on ID {from} after the write");
    }
    Ok(())
}

fn scan_bus(bus: &mut dyn Bus) -> Result<ScanResult> {
    let (mut ids, garbled) = bus.broadcast_ping()?;
    // Several new servos answering together on the factory ID garble each other; ask it directly.
    if !ids.contains(&FACTORY_ID) {
        match bus.ping(FACTORY_ID) {
            Ok(Some(_)) => ids.push(FACTORY_ID),
            Err(_) => ids.push(FACTORY_ID), // a corrupt answer is not silence
            Ok(None) => {}
        }
    }
    ids.sort_unstable();
    let mut servos = Vec::new();
    for id in ids {
        let model = bus.read_u16(id, REG_MODEL).unwrap_or(0);
        let fw = (
            bus.read_u8(id, REG_FIRMWARE_MAJOR),
            bus.read_u8(id, REG_FIRMWARE_MINOR),
        );
        let position = bus
            .read_u16(id, REG_PRESENT_POSITION)
            .map(|v| v as i32)
            .unwrap_or(-1);
        let offset = bus
            .read_u16(id, REG_HOMING_OFFSET)
            .map(decode_offset)
            .unwrap_or(0);
        let lo = bus
            .read_u16(id, REG_MIN_POSITION)
            .map(|v| v as i32)
            .unwrap_or(0);
        let hi = bus
            .read_u16(id, REG_MAX_POSITION)
            .map(|v| v as i32)
            .unwrap_or(POSITION_MAX);
        let voltage = bus
            .read_u8(id, REG_PRESENT_VOLTAGE)
            .map(|v| v as f32 / 10.0)
            .unwrap_or(0.0);
        let temperature = bus.read_u8(id, REG_PRESENT_TEMPERATURE).unwrap_or(0);
        let error = bus
            .ping(id)
            .ok()
            .flatten()
            .map(describe_error)
            .unwrap_or_default();
        let mut suspect = false;
        for _ in 0..3 {
            if bus.read(id, REG_PRESENT_POSITION, 2).is_err() && bus.last_read_was_corrupt() {
                suspect = true;
                break;
            }
        }
        servos.push(ScannedServo {
            id,
            model: model_name(model).to_string(),
            firmware: match fw {
                (Ok(a), Ok(b)) => format!("{a}.{b}"),
                _ => String::new(),
            },
            position,
            offset,
            limits: (lo, hi),
            voltage,
            temperature,
            error,
            suspect_duplicate: suspect,
        });
    }
    Ok(ScanResult { servos, garbled })
}

/// Kept under its old name for the procedures above: store settings and prove they are there.
fn write_eeprom(bus: &mut dyn Bus, id: u8, writes: &[(u8, Vec<u8>)]) -> Result<()> {
    crate::calib::write_settings(bus, id, writes)
}

#[path = "spray.rs"]
mod spray;
pub use spray::{forecast_stamp, reach_most, standoff_of, SPRAY_DEG};
pub use spray::{
    picture, skeleton, Board, Coverage, FaceCover, Geometry, Painted, Picture, PlaceStats, SprayAt,
    SprayStats, Stretch, ALL_OVER, BY_HAND, COVERS_M, LINE_S, MOST_STROKES, PLACES, ROUGH_SHAKING,
    ROUGH_STEADY, TALL_M, THICK_M, TURN_S, WIDE_M,
};
// (How many objects hang on the conveyor is the picture's to say: the spray only counts them.)

#[cfg(test)]
#[path = "controller_tests.rs"]
mod tests;

// -- the LiDAR ------------------------------------------------------------------------------

impl Controller {
    /// The fields round the arm as it is set up now: its reach, and the booth the object is
    /// painted in when the spray's layout can be worked out.
    fn lidar_fields(&self) -> (crate::lidar::Fields, (u32, u32, u32, u32, u32, u32), crate::lidar::Site) {
        let s = &self.config.spray;
        let key = (
            s.wide_cm.to_bits(),
            s.tall_cm.to_bits(),
            s.thick_cm.to_bits(),
            s.out_cm.to_bits(),
            s.foot_cm.to_bits(),
            self.config.lidar_zone_m.to_bits(),
        );
        let board = self
            .spray_geometry()
            .ok()
            .and_then(|(g, _)| spray::layout(&g, &self.config.spray).ok())
            .map(|laid| laid.board);
        // (The LiDAR's floor is a factory's, round an arm of a FANUC floor arm's size: the
        // SO-101's reach, the booth and the rest, that much bigger. See `scene::factory_site`.)
        let site = crate::scene::factory_site(board.as_ref());
        let fields = crate::lidar::Fields::around(
            spray::reach_most() * crate::scene::factory_scale(),
            site.booth,
        )
        .with_base(site.base_r);
        // (The danger zone set by hand in the LiDAR tab, for trying things in the simulation.)
        let fields = if self.config.lidar_zone_m > 0.0 {
            fields.with_protect(self.config.lidar_zone_m)
        } else {
            fields
        };
        (fields, key, site)
    }

    /// The LiDAR has let the arm go: a dance it put on hold goes on.
    fn dance_goes_on(&mut self) {
        if std::mem::take(&mut self.dance_held) && !self.estop {
            match self.start_dance() {
                Ok(()) => self.log("The dance goes on.", false),
                Err(why) => self.log(&format!("The dance does not go on: {why}"), true),
            }
        }
    }

    fn start_lidar(&mut self) {
        let (fields, made_for, site) = self.lidar_fields();
        let seed = 0x5eed ^ (self.t * 1000.0) as u64;
        // (The scanner is taught the empty floor: what stands fixed on it is no one.)
        let mut guard = crate::lidar::Guard::new(self.t);
        guard.learn(site.still());
        self.lidar = Some(LidarSim {
            world: crate::lidar::World::new(site, seed),
            guard,
            fields,
            next_scan: self.t,
            scans: 0,
            points: Arc::new(Vec::new()),
            made_for,
        });
    }

    fn lidar_asked(&mut self, ask: LidarAsk) {
        match ask {
            LidarAsk::On(on) => {
                if self.config.lidar != on {
                    self.config.lidar = on;
                    let _ = self.config.save();
                }
                if on {
                    if self.lidar.is_none() {
                        self.start_lidar();
                    }
                    if let Some(l) = &self.lidar {
                        let f = l.fields;
                        let how = format!(
                            "its reach of {:.2} m, plus the {:.2} m a person walking at {:.1} m/s covers in the {:.2} s it takes to see them in two scans and stop the arm, plus the LiDAR's own {:.0} mm",
                            f.reach,
                            crate::lidar::APPROACH_M_S * f.response_s,
                            crate::lidar::APPROACH_M_S,
                            f.response_s,
                            crate::lidar::ACCURACY_M * 1000.0,
                        );
                        let said = if (f.protect - f.advised).abs() < 0.005 {
                            format!(
                                "LiDAR (simulated) on. The arm is held whenever anything is within {:.2} m of its base: {how}. Anything within {:.2} m is shown as near.",
                                f.protect, f.warn
                            )
                        } else {
                            format!(
                                "LiDAR (simulated) on. The arm is held whenever anything is within {:.2} m of its base, as the danger zone is set by hand in the LiDAR tab (the standard's figure for this arm is {:.2} m: {how}). Anything within {:.2} m is shown as near.",
                                f.protect, f.advised, f.warn
                            )
                        };
                        self.log(&said, false);
                    }
                } else {
                    self.lidar = None;
                    self.shared.lock().unwrap_or_else(|e| e.into_inner()).lidar = None;
                    self.log("LiDAR (simulated) off.", false);
                    if self.lidar_stopped {
                        self.lidar_stopped = false;
                        let _ = self.handle(Command::Estop(false));
                        self.dance_goes_on();
                    }
                }
            }
            LidarAsk::Zone(metres, keep) => {
                use crate::lidar::{PROTECT_LEAST_M, PROTECT_MOST_M};
                let metres = if metres > 0.0 {
                    metres.clamp(PROTECT_LEAST_M, PROTECT_MOST_M)
                } else {
                    0.0
                };
                let changed = self.config.lidar_zone_m != metres;
                self.config.lidar_zone_m = metres;
                // (At once, not at the next look: the zone follows the slider as it is dragged.
                // Only the zone is worked out again, from the fields there are: the cell's
                // layout is not, which would be too much to do for every step of a slider.)
                let Some(l) = self.lidar.as_mut() else {
                    return;
                };
                let advised = crate::lidar::Fields::around(l.fields.reach, l.fields.booth).with_base(l.fields.own);
                l.fields = if metres > 0.0 {
                    advised.with_protect(metres)
                } else {
                    advised
                };
                l.made_for.5 = metres.to_bits();
                let fields = l.fields;
                if keep {
                    let _ = self.config.save();
                    let what = if metres > 0.0 {
                        format!(
                            "LiDAR: danger zone set by hand to {:.1} m from the arm (the standard's figure for this arm is {:.2} m{}).",
                            fields.protect,
                            fields.advised,
                            if fields.protect + 0.005 < fields.advised {
                                ": nearer than that is for the simulation only"
                            } else {
                                ""
                            }
                        )
                    } else {
                        format!(
                            "LiDAR: danger zone back to the standard's figure, {:.2} m from the arm.",
                            fields.advised
                        )
                    };
                    if changed || self.lidar_zone_said != metres {
                        self.lidar_zone_said = metres;
                        self.log(&what, false);
                    }
                }
            }
            other => {
                let Some(l) = self.lidar.as_mut() else {
                    return;
                };
                match other {
                    LidarAsk::Traffic(on) => l.world.traffic = on,
                    LidarAsk::Person => l.world.send_person(&l.fields),
                    LidarAsk::Object => l.world.drop_object(&l.fields),
                    LidarAsk::Clear => l.world.clear(),
                    LidarAsk::Fault(on) => l.world.fault = on,
                    LidarAsk::On(_) | LidarAsk::Zone(..) => {}
                }
            }
        }
    }

    /// Every tick: the cell moves on, a scan is taken when one is due, and the guard's verdict
    /// holds the arm or lets it go.
    pub(crate) fn watch_lidar(&mut self, dt: f32) {
        use crate::lidar::{Verdict, Why, PERSON_SIZED_M, SCAN_HZ};
        if !self.config.lidar {
            return;
        }
        if self.lidar.is_none() {
            self.start_lidar();
            self.log(
                "LiDAR (simulated) on, as it was left: the arm is held whenever anyone or anything is inside its reach (LiDAR tab).",
                false,
            );
        }
        // (The object or its place changed: the booth is somewhere else, and so are the fields.)
        if self.ticks % 200 == 0 {
            let (fields, made_for, site) = self.lidar_fields();
            if let Some(l) = self.lidar.as_mut() {
                if l.made_for != made_for {
                    l.fields = fields;
                    l.guard.learn(site.still());
                    l.world.site = site;
                    l.made_for = made_for;
                }
            }
        }
        let t = self.t;
        let Some(l) = self.lidar.as_mut() else {
            return;
        };
        l.world.step(dt, &l.fields);
        let mut scanned = false;
        if t + 1e-9 >= l.next_scan {
            l.next_scan = (l.next_scan + 1.0 / SCAN_HZ as f64).max(t);
            if let Some(scan) = l.world.scan(t) {
                l.guard.take(&scan, &l.fields);
                l.scans += 1;
            }
            scanned = true;
        }
        let before = l.guard.verdict.clone();
        l.guard.watch(t);
        let verdict = l.guard.verdict.clone();
        if scanned || verdict != before {
            l.points = Arc::new(l.guard.points.clone());
        }
        // The picture: after every scan; and, while anyone is walking, every other tick with
        // where they have got to, so that they walk across the window as smoothly as the arm
        // moves in it. (The scan's points are the last scan's until the next comes: ten a
        // second, as a real scanner gives them.)
        let walking = self.ticks % 2 == 0 && l.world.bodies.iter().any(|b| b.walking);
        if scanned || verdict != before || walking {
            let picture = crate::lidar::Picture {
                fields: l.fields,
                site: l.world.site.clone(),
                points: l.points.clone(),
                bodies: l.world.bodies.iter().map(|b| crate::lidar::BodyView::of(b, &l.fields)).collect(),
                verdict: verdict.clone(),
                traffic: l.world.traffic,
                fault: l.world.fault,
                scans: l.scans,
                holding: self.lidar_stopped,
            };
            self.shared.lock().unwrap_or_else(|e| e.into_inner()).lidar = Some(Arc::new(picture));
        }
        let protect = l.fields.protect;
        match verdict {
            Verdict::Stopped(why) if !self.estop => {
                self.lidar_stopped = true;
                self.estop = true;
                // (A dance is put on hold as a spray is: it goes on when the arm is let go.)
                let dancing = matches!(self.program, Program::Dance(_));
                // (A stop the LiDAR asks for is a controlled one: each joint is brought to a
                // stand a little way on along its way, not thrown back at where it was read.)
                self.coasting = true;
                let _ = self.hard_stop();
                self.coasting = false;
                self.dance_held = dancing;
                // (Someone in the field is the guard doing its work, not a fault; a LiDAR that
                // has gone quiet is one.)
                let fault = why == Why::Silent;
                let what = match why {
                    Why::Inside { size, distance } => format!(
                        "LiDAR: {} {distance:.2} m from the arm, inside its danger zone ({protect:.2} m).",
                        if size >= PERSON_SIZED_M {
                            "something person-sized"
                        } else {
                            "a small object"
                        }
                    ),
                    Why::Silent => "LiDAR: no scans are coming (it has failed or is unplugged): a guard that cannot see is no guard.".to_string(),
                };
                let held = if self.spray_stopped.is_some() {
                    "The arm is held where it is, and the spray is on hold"
                } else if self.dance_held {
                    "The arm is held where it is, and the dance is on hold"
                } else {
                    "The arm is held where it is"
                };
                self.log(
                    &format!("{what} {held}; it goes on by itself a second after the zone is clear."),
                    fault,
                );
            }
            Verdict::Clear | Verdict::Warning { .. } if self.lidar_stopped => {
                self.lidar_stopped = false;
                self.log("LiDAR: the danger zone has been clear for a second.", false);
                let _ = self.handle(Command::Estop(false));
                self.dance_goes_on();
            }
            _ => {}
        }
    }
}
