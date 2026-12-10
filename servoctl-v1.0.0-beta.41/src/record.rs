//! Writing things out: a session, tick by tick, to a CSV file; and the calibration in LeRobot's
//! format.
//!
//! **A session.** While recording is on, every tick of the control loop becomes one row: the
//! time, what the program is doing, where on its road the spray is, and for every joint where its
//! setpoint is, the goal that went to the servo, where the servo read, its load, temperature and
//! voltage; then where the tool's tip is by the arm's model and where it was asked to be. The
//! control loop only hands the row over; a thread of its own formats it and writes it, so a slow
//! disk can never make a tick late. Rows that cannot be handed over (the writer has fallen far
//! behind) are counted and dropped, never waited for.

use crate::arm::ArmConfig;
use crate::controller::{skeleton, ServoView, SprayAt};
use crate::protocol::{CENTRE, POSITION_MAX};
use anyhow::{bail, Context, Result};
use std::fmt::Write as _;
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{sync_channel, SyncSender, TrySendError};

/// One joint in one row.
pub struct JointRow {
    pub id: u8,
    pub set: Option<f32>,
    pub goal: Option<i32>,
    pub read: Option<i32>,
    pub load: Option<i32>,
    pub temperature: Option<u8>,
    pub voltage: Option<f32>,
}

/// One tick.
pub struct Row {
    pub t: f64,
    pub program: String,
    pub at: Option<SprayAt>,
    pub joints: Vec<JointRow>,
    /// Where the tool's tip is asked to be, while the spray is on a road.
    pub mark: Option<[f32; 3]>,
}

pub struct Recorder {
    tx: Option<SyncSender<Row>>,
    writer: Option<std::thread::JoinHandle<()>>,
    pub path: PathBuf,
    pub rows: u64,
    pub dropped: u64,
}

/// How many rows may wait for the writer: ten seconds of them.
const QUEUE: usize = 1000;

impl Recorder {
    /// Open a new file in `dir`, named by the date and time, and start its writer.
    pub fn start(
        dir: &Path,
        names: &[String],
        geometry: Option<crate::controller::Geometry>,
    ) -> Result<Recorder> {
        Self::start_named(dir, "servoctl", names, geometry)
    }

    /// The same, in a file whose name begins with `prefix`.
    pub fn start_named(
        dir: &Path,
        prefix: &str,
        names: &[String],
        geometry: Option<crate::controller::Geometry>,
    ) -> Result<Recorder> {
        std::fs::create_dir_all(dir).with_context(|| format!("creating {}", dir.display()))?;
        let stamp: String = crate::controller::clock_text()
            .chars()
            .map(|c| match c {
                ' ' => '_',
                ':' => '-',
                c => c,
            })
            .collect();
        let path = dir.join(format!("{prefix}-{stamp}.csv"));
        let file =
            std::fs::File::create(&path).with_context(|| format!("creating {}", path.display()))?;
        let mut out = std::io::BufWriter::new(file);
        let mut header = String::from("time_s,program,place,road,along_m");
        for name in names {
            for what in ["set", "goal", "read", "load_pct", "temp_c", "volts"] {
                let _ = write!(header, ",{name}_{what}");
            }
        }
        header.push_str(",tool_x_m,tool_y_m,tool_z_m,mark_x_m,mark_y_m,mark_z_m,off_mm");
        writeln!(out, "{header}")?;
        let (tx, rx) = sync_channel::<Row>(QUEUE);
        let writer = std::thread::Builder::new()
            .name("servoctl-record".into())
            .spawn(move || {
                let mut written = 0u64;
                while let Ok(row) = rx.recv() {
                    let line = format_row(&row, geometry.as_ref());
                    if writeln!(out, "{line}").is_err() {
                        break;
                    }
                    written += 1;
                    if written % 100 == 0 {
                        let _ = out.flush();
                    }
                }
                let _ = out.flush();
            })?;
        Ok(Recorder {
            tx: Some(tx),
            writer: Some(writer),
            path,
            rows: 0,
            dropped: 0,
        })
    }

    /// Hand a row to the writer. Never waits.
    pub fn write(&mut self, row: Row) {
        let Some(tx) = &self.tx else { return };
        match tx.try_send(row) {
            Ok(()) => self.rows += 1,
            Err(TrySendError::Full(_)) => self.dropped += 1,
            Err(TrySendError::Disconnected(_)) => self.tx = None,
        }
    }
}

impl Drop for Recorder {
    /// The rows still waiting are written, and the file closed.
    fn drop(&mut self) {
        self.tx = None;
        if let Some(writer) = self.writer.take() {
            let _ = writer.join();
        }
    }
}

/// The files in `dir` whose names begin with `prefix-` and end in `.csv`, all but the newest
/// `keep` of them (by name, which is by date): the ones a new one makes room for.
pub fn older_than_the_newest(dir: &Path, prefix: &str, keep: usize) -> Vec<PathBuf> {
    let mut found: Vec<PathBuf> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| {
            path.extension().is_some_and(|e| e == "csv")
                && path
                    .file_name()
                    .and_then(|n| n.to_str())
                    .is_some_and(|n| n.starts_with(&format!("{prefix}-")))
        })
        .collect();
    found.sort();
    let n = found.len().saturating_sub(keep);
    found.truncate(n);
    found
}

fn opt<T: std::fmt::Display>(v: Option<T>) -> String {
    v.map(|v| v.to_string()).unwrap_or_default()
}

fn format_row(row: &Row, geometry: Option<&crate::controller::Geometry>) -> String {
    let mut line = format!("{:.3},\"{}\"", row.t, row.program.replace('"', "'"));
    match row.at.and_then(|a| a.place.map(|p| (p, a.along))) {
        Some((place, along)) => {
            let _ = write!(
                line,
                ",{place},{},{}",
                opt(along.map(|a| a.0)),
                opt(along.map(|a| format!("{:.4}", a.1)))
            );
        }
        None => line.push_str(",,,"),
    }
    for j in &row.joints {
        let _ = write!(
            line,
            ",{},{},{},{},{},{}",
            opt(j.set.map(|v| format!("{v:.1}"))),
            opt(j.goal),
            opt(j.read),
            opt(j.load),
            opt(j.temperature),
            opt(j.voltage.map(|v| format!("{v:.1}")))
        );
    }
    // The tool, by the arm's model, from where the four servos that carry it read.
    let tool = geometry.and_then(|g| {
        let ids = g.ids();
        let mut at = [0.0f32; 4];
        for (k, id) in ids.iter().enumerate() {
            at[k] = row.joints.iter().find(|j| j.id == *id)?.read? as f32;
        }
        Some(skeleton(g.angles(at))[4])
    });
    let three = |p: Option<[f32; 3]>| match p {
        Some(p) => format!("{:.4},{:.4},{:.4}", p[0], p[1], p[2]),
        None => ",,".to_string(),
    };
    let _ = write!(line, ",{},{}", three(tool), three(row.mark));
    match (tool, row.mark) {
        (Some(a), Some(b)) => {
            let off =
                ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt();
            let _ = write!(line, ",{:.2}", off * 1000.0);
        }
        _ => line.push(','),
    }
    line
}

// -- LeRobot's calibration ---------------------------------------------------------------------

/// The calibration of this arm as LeRobot writes it for an SO-101 follower: for each joint by
/// name, its id, `drive_mode`, `homing_offset`, `range_min` and `range_max`.
///
/// LeRobot reads a servo as its raw position less the homing offset, and chooses the offset so
/// that the middle of the joint's travel reads 2047; its range is then in those readings. This
/// program also puts the middle of the travel at the middle of the scale, and keeps the offset it
/// wrote: so LeRobot's offset is that one moved by the difference between the two middles, and its
/// range is this program's range moved by the same. A joint that turns all the way round has the
/// whole scale. Directions are left as LeRobot has them (`drive_mode` 0).
pub fn lerobot_calibration(config: &ArmConfig, views: &[ServoView]) -> Result<String> {
    let calibrated: Vec<_> = config.servos.iter().filter(|c| c.calibrated).collect();
    if calibrated.is_empty() {
        bail!("No joint is calibrated yet: calibrate the arm first (Calibrate tab).");
    }
    let mut out = String::from("{\n");
    for (k, cal) in calibrated.iter().enumerate() {
        let written = cal.zero_offset.or_else(|| {
            views
                .iter()
                .find(|v| v.id == cal.id)
                .and_then(|v| v.register_offset)
        });
        let offset = written.unwrap_or(0);
        let middle = CENTRE - 1;
        let shift = cal.zero_counts - middle;
        let (range_min, range_max) = if cal.free_rotation {
            (0, POSITION_MAX)
        } else {
            (
                (cal.min_counts - shift).clamp(0, POSITION_MAX),
                (cal.max_counts - shift).clamp(0, POSITION_MAX),
            )
        };
        let _ = write!(
            out,
            "    \"{}\": {{\n        \"id\": {},\n        \"drive_mode\": 0,\n        \"homing_offset\": {},\n        \"range_min\": {},\n        \"range_max\": {}\n    }}{}\n",
            cal.name,
            cal.id,
            offset + shift,
            range_min,
            range_max,
            if k + 1 < calibrated.len() { "," } else { "" }
        );
    }
    out.push_str("}\n");
    Ok(out)
}
