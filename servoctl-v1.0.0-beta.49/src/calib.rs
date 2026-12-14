//! Calibration: finding each joint's travel, and storing its zero and limits in the servo.
//!
//! Two ways of measuring, one way of storing.
//!
//! * **Automatic**: from rest, each joint in turn is run slowly and gently one way until something
//!   stops it, back to rest, the other way, and back to rest.
//! * **By hand**: the joints are let go and a person moves each one to both its ends.
//!
//! Either way the measuring is done in the servo's own frame (`Homing_Offset` 0), where a reading is
//! simply the encoder: no arithmetic is asked of the servo while its travel is unknown. When both
//! ends are known, one write stores an offset that puts the middle of the travel at 2048 together
//! with the limits, and it is read back. Because the offset is at most half a turn and the travel
//! lies inside the encoder's scale, every reading stays inside 0..4095 without the servo having to
//! wrap anything round. A servo that does not read what was expected gets its old offset back.

use crate::arm::*;
use crate::bus::Bus;
use crate::controller::*;
use crate::motion::Drive;
use crate::protocol::*;
use anyhow::{anyhow, bail, Result};
use std::collections::VecDeque;

/// How hard a joint may push while it feels for its ends on a 7.4 V supply, of 1000.
pub const CAL_TORQUE: u16 = 600;
/// How fast it feels for an end, and how fast it comes back, degrees/s.
pub const CAL_SWEEP_DEG_S: f32 = 45.0;
pub const CAL_RETURN_DEG_S: f32 = 90.0;
/// How far its setpoint may run ahead of it while it feels for an end.
pub const CAL_LEAD_DEG: f32 = 4.0;
/// The lowest and highest reading it is taken to: just inside the encoder's scale.
pub const CAL_EDGE_LO: f32 = 20.0;
pub const CAL_EDGE_HI: f32 = (POSITION_MAX - 20) as f32;
/// Not moving for this long while being pushed, a joint has met its end.
pub const CAL_STALL_S: f64 = 0.4;
/// A joint that measures less than this share of what its kind of joint has was stopped early.
pub const CAL_PLAUSIBLE: f32 = 0.6;
/// How far off a reading may be after its frame was moved: a degree, for a joint that settles a
/// little while it is unpowered for the write.
pub const FRAME_TOLERANCE: i32 = 12;

/// The torque limit for feeling for the ends, on the supply the servos are actually on. A servo's
/// push goes with its voltage, so the same gentle push is a bigger share of what it has on 5 V (the
/// stock SO-101 supply) and a smaller one on a 12 V servo.
pub fn cal_torque(voltage: f32) -> u16 {
    if voltage < 0.5 {
        CAL_TORQUE
    } else if voltage >= 9.5 {
        400
    } else {
        ((CAL_TORQUE as f32 * 7.4 / voltage).round() as u16).clamp(CAL_TORQUE, FULL_TORQUE)
    }
}

/// Store settings in a servo and prove they are there: unpowered, unlocked, written, locked again,
/// and every one read back. The whole thing is tried again if a readback disagrees.
pub(crate) fn write_settings(bus: &mut dyn Bus, id: u8, writes: &[(u8, Vec<u8>)]) -> Result<()> {
    let mut last = String::new();
    for _ in 0..3 {
        bus.write_u8(id, REG_TORQUE_ENABLE, 0)?;
        bus.write_u8(id, REG_LOCK, 0)?;
        let written = (|| {
            for (address, data) in writes {
                bus.write(id, *address, data)?;
            }
            Ok::<(), anyhow::Error>(())
        })();
        let locked = bus.write_u8(id, REG_LOCK, 1);
        written?;
        locked?;
        let mut good = true;
        for (address, data) in writes {
            // A new ID is answered for under the new ID; whoever changed it checks that.
            if *address == REG_ID {
                continue;
            }
            let have = bus.read(id, *address, data.len() as u8)?;
            if have != *data {
                good = false;
                last = format!(
                    "servo {id} holds {have:?} in register {address} after {data:?} was written"
                );
            }
        }
        if good {
            return Ok(());
        }
    }
    bail!("{last}. Its settings could not be stored")
}

/// What was found out about a joint's travel, as readings in the frame the servo is in now.
pub(crate) struct Measured {
    pub id: u8,
    pub lo: i32,
    pub hi: i32,
    /// Whether each end is something solid (kept clear of by a margin) or only as far as was looked.
    pub lo_is_stop: bool,
    pub hi_is_stop: bool,
    pub rest: Option<i32>,
    /// Leave the zero where it is, and store only the travel.
    pub keep_zero: bool,
    /// A joint declared to have no ends: the whole scale is its travel.
    pub whole_turn: bool,
}

pub(crate) struct Stored {
    pub lo: i32,
    pub hi: i32,
    pub rest: Option<i32>,
    /// The zero is in the servo (the usual case), not only in this program.
    pub in_servo: bool,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Stage {
    Down,
    BackToRest,
    Up,
    Home,
}

#[derive(Clone, Copy)]
struct AutoJoint {
    id: u8,
    stage: Stage,
    since: f64,
    rest: f32,
    lo: f32,
    lo_is_stop: bool,
    hi: f32,
    hi_is_stop: bool,
    /// Where and when it was last seen to get anywhere.
    progress_pos: f32,
    progress_at: f64,
}

/// The arm calibrating itself.
pub(crate) struct AutoCal {
    queue: VecDeque<u8>,
    joint: Option<AutoJoint>,
    going_to_rest: bool,
    next_at: f64,
}

impl Controller {
    // -- storing ----------------------------------------------------------------------------

    /// Put an unpowered servo back in its own frame: offset 0, the whole scale as its travel.
    pub(crate) fn reset_frame(&mut self, id: u8) -> Result<()> {
        // Its rest pose, if it has one, is carried over into the new frame.
        let rest_before = self.config.find(id).and_then(|c| c.rest_counts);
        let bus = self.bus.as_mut().ok_or_else(|| anyhow!("not connected"))?;
        let offset = bus.read_u16(id, REG_HOMING_OFFSET)?;
        let rest_encoder = rest_before
            .map(|r| r + decode_offset(offset))
            .filter(|r| (0..=POSITION_MAX).contains(r));
        let limits = (
            bus.read_u16(id, REG_MIN_POSITION)?,
            bus.read_u16(id, REG_MAX_POSITION)?,
        );
        if offset != 0 || limits != (0, POSITION_MAX as u16) {
            write_settings(
                bus.as_mut(),
                id,
                &[
                    (REG_HOMING_OFFSET, word_bytes(0).to_vec()),
                    (REG_MIN_POSITION, word_bytes(0).to_vec()),
                    (REG_MAX_POSITION, word_bytes(POSITION_MAX as u16).to_vec()),
                ],
            )?;
        }
        self.torque.insert(id, false);
        self.joints.remove(&id);
        self.pause(0.02);
        self.refresh_registers(id);
        self.refresh_position(id);
        let reading = self.view(id).map(|v| v.position).unwrap_or(-1);
        if !(0..=POSITION_MAX).contains(&reading) {
            bail!("it reads {reading} with no offset, which no encoder can");
        }
        if let Some(cal) = self.config.find_mut(id) {
            cal.zero_offset = Some(0);
            cal.zero_counts = CENTRE;
            cal.min_counts = 0;
            cal.max_counts = POSITION_MAX;
            cal.calibrated = false;
            cal.free_rotation = false;
            // Until it is calibrated, where it rests is its 0°; with no rest pose, where it is now.
            let rest = rest_encoder.unwrap_or(reading);
            cal.rest_counts = Some(rest);
            cal.zero_counts = rest;
        }
        self.config.save()?;
        Ok(())
    }

    /// Store a joint's zero and travel in its servo and in the settings file, and prove it.
    pub(crate) fn store_calibration(&mut self, m: Measured) -> Result<Stored> {
        let id = m.id;
        let was_holding = self.holding(id);
        if was_holding {
            self.set_torque(id, false)?;
        }
        let (current, present) = {
            let bus = self.bus.as_mut().ok_or_else(|| anyhow!("not connected"))?;
            (
                decode_offset(bus.read_u16(id, REG_HOMING_OFFSET)?),
                decode_position(bus.read_u16(id, REG_PRESENT_POSITION)?),
            )
        };
        let margin = degrees_as_counts(LIMIT_MARGIN_DEG);
        // The plan, in the frame it will be stored in: (offset, low limit, high limit, how far the
        // frame moves, whether a reading has to be taken round the turn).
        let (offset, lo, hi, shift, round_the_turn) = if m.whole_turn {
            (current, 0, POSITION_MAX, current, false)
        } else {
            // In encoder counts, where nothing depends on the offset. A travel measured by hand may
            // run past either end of the encoder's scale: it is counted straight on.
            let lo = m.lo + current + if m.lo_is_stop { margin } else { 0 };
            let hi = m.hi + current - if m.hi_is_stop { margin } else { 0 };
            if hi - lo < degrees_as_counts(MIN_SWEEP_DEG) {
                bail!(
                    "the travel measured ({:.0}°) is too small to be a joint's travel",
                    (m.hi - m.lo) as f32 * DEG_PER_COUNT
                );
            }
            if m.hi - m.lo > POSITION_MAX - 40 {
                bail!("more than a full turn was measured, which no single-turn servo can be given as a travel");
            }
            let crosses = !(0..=POSITION_MAX).contains(&(m.lo + current))
                || !(0..=POSITION_MAX).contains(&(m.hi + current));
            let off_the_scale = "from the zero it has now, the joint's travel runs off the end of what the servo can measure. Calibrate the whole joint again (automatically or by hand): that picks a zero in the middle of its travel";
            if crosses && m.keep_zero {
                bail!(off_the_scale);
            }
            if crosses && !self.firmware_wraps(id)? {
                // The encoder starts again from nought inside this joint's travel, and this servo
                // does not carry a reading round the turn, so no zero can make its readings run
                // straight from one end to the other.
                bail!("its encoder passes through the end of its scale inside the joint's travel, and this servo's firmware does not carry a reading round the turn. The horn is mounted about half a turn off: take it off, turn the servo to the middle of its scale (it reads about 2048), and put it back with the joint in the middle of its travel");
            }
            // How far the frame moves: the middle of the travel goes to the middle of the scale.
            let shift = if m.keep_zero {
                current
            } else {
                (lo + hi) / 2 - CENTRE
            };
            // The same thing as an offset the register can hold; round the turn when it has to be.
            let mut offset = shift.rem_euclid(COUNTS_PER_TURN);
            if offset >= COUNTS_PER_TURN / 2 {
                offset -= COUNTS_PER_TURN;
            }
            let offset = offset.clamp(-OFFSET_MAX, OFFSET_MAX);
            let (lo, hi) = (lo - shift, hi - shift);
            if lo < 0 || hi > POSITION_MAX {
                bail!(off_the_scale);
            }
            (offset, lo, hi, shift, crosses)
        };
        let bus = self.bus.as_mut().ok_or_else(|| anyhow!("not connected"))?;
        let raw_offset = encode_offset(offset).map_err(|e| anyhow!(e))?;
        write_settings(
            bus.as_mut(),
            id,
            &[
                (REG_HOMING_OFFSET, word_bytes(raw_offset).to_vec()),
                (REG_MIN_POSITION, word_bytes(lo as u16).to_vec()),
                (REG_MAX_POSITION, word_bytes(hi as u16).to_vec()),
            ],
        )?;
        self.torque.insert(id, false);
        self.pause(0.02);
        let bus = self.bus.as_mut().ok_or_else(|| anyhow!("not connected"))?;
        let now = decode_position(bus.read_u16(id, REG_PRESENT_POSITION)?);
        let expected = if round_the_turn {
            (present + current - offset).rem_euclid(COUNTS_PER_TURN)
        } else {
            present + current - offset
        };
        let mut stored = Stored {
            lo,
            hi,
            rest: m.rest.map(|r| (r + current - shift).clamp(lo, hi)),
            in_servo: true,
        };
        let mut zero_counts = CENTRE;
        let mut kept_offset = offset;
        if (now - expected).abs() > FRAME_TOLERANCE {
            // This servo does not apply the offset as `reading = encoder - offset`. Its old offset
            // goes back, the travel is stored in the frame it has, and the zero is kept here instead.
            if round_the_turn {
                let raw = encode_offset(current).map_err(|e| anyhow!(e))?;
                write_settings(
                    bus.as_mut(),
                    id,
                    &[
                        (REG_HOMING_OFFSET, word_bytes(raw).to_vec()),
                        (REG_MIN_POSITION, word_bytes(0).to_vec()),
                        (REG_MAX_POSITION, word_bytes(POSITION_MAX as u16).to_vec()),
                    ],
                )?;
                self.refresh_registers(id);
                self.refresh_position(id);
                bail!("the servo read {now} after its zero was moved, not {expected}: it does not carry a reading round the turn as it seemed to. Its old settings were put back. Remount its horn in the middle of the joint's travel and calibrate it again");
            }
            let lo = lo + shift - current;
            let hi = hi + shift - current;
            let raw = encode_offset(current).map_err(|e| anyhow!(e))?;
            write_settings(
                bus.as_mut(),
                id,
                &[
                    (REG_HOMING_OFFSET, word_bytes(raw).to_vec()),
                    (
                        REG_MIN_POSITION,
                        word_bytes(lo.clamp(0, POSITION_MAX) as u16).to_vec(),
                    ),
                    (
                        REG_MAX_POSITION,
                        word_bytes(hi.clamp(0, POSITION_MAX) as u16).to_vec(),
                    ),
                ],
            )?;
            self.log(
                &format!("{}: the servo read {now} after its zero was moved, not {expected}, so it does not apply an offset the way this program expects. Its zero is kept in this program instead; its limits are stored in the servo as usual.", self.name(id)),
                true,
            );
            stored = Stored {
                lo: lo.clamp(0, POSITION_MAX),
                hi: hi.clamp(0, POSITION_MAX),
                rest: m.rest.map(|r| r.clamp(lo, hi)),
                in_servo: false,
            };
            zero_counts = (stored.lo + stored.hi) / 2;
            kept_offset = current;
        }
        if let Some(cal) = self.config.find_mut(id) {
            cal.zero_offset = Some(kept_offset);
            cal.zero_counts = zero_counts;
            cal.min_counts = stored.lo;
            cal.max_counts = stored.hi;
            cal.free_rotation = m.whole_turn;
            cal.calibrated = true;
            cal.rest_counts = stored.rest;
        }
        self.config.save()?;
        self.refresh_registers(id);
        self.refresh_position(id);
        if was_holding {
            self.set_torque(id, true)?;
        }
        Ok(stored)
    }

    /// Ask an unpowered servo what its firmware does with a reading that an offset pushes past the
    /// end of the scale: carry it round the turn (so it stays in 0..4095), or let it leave. Its offset
    /// is put back. A joint whose travel crosses the end of its encoder's scale can only be given a
    /// zero on a servo that carries readings round.
    pub(crate) fn firmware_wraps(&mut self, id: u8) -> Result<bool> {
        let (current, reading) = {
            let bus = self.bus.as_mut().ok_or_else(|| anyhow!("not connected"))?;
            (
                decode_offset(bus.read_u16(id, REG_HOMING_OFFSET)?),
                decode_position(bus.read_u16(id, REG_PRESENT_POSITION)?),
            )
        };
        let encoder = reading + current;
        // An offset the register can hold that takes the present reading well off the scale.
        let trial = [
            encoder + 100,
            encoder - POSITION_MAX - 100,
            OFFSET_MAX,
            -OFFSET_MAX,
        ]
        .into_iter()
        .find(|o| o.abs() <= OFFSET_MAX && !(-3..=POSITION_MAX + 3).contains(&(encoder - o)));
        let Some(trial) = trial else {
            // Exactly in the middle of the scale: nothing can push it off. Not known, so not assumed.
            return Ok(false);
        };
        let set = |bus: &mut dyn Bus, offset: i32| -> Result<()> {
            let raw = encode_offset(offset).map_err(|e| anyhow!(e))?;
            write_settings(bus, id, &[(REG_HOMING_OFFSET, word_bytes(raw).to_vec())])
        };
        {
            let bus = self.bus.as_mut().ok_or_else(|| anyhow!("not connected"))?;
            set(bus.as_mut(), trial)?;
        }
        self.torque.insert(id, false);
        self.pause(0.03);
        let bus = self.bus.as_mut().ok_or_else(|| anyhow!("not connected"))?;
        let raw = bus.read_u16(id, REG_PRESENT_POSITION)? as i32;
        let wrapped = (encoder - trial).rem_euclid(COUNTS_PER_TURN);
        let wraps = (raw - wrapped).abs() <= 8;
        set(bus.as_mut(), current)?;
        self.pause(0.03);
        let name = self.name(id);
        self.log(
            &format!(
                "{name}: its travel runs past the end of the encoder's scale. Asked what it does with such a reading, the servo {} (raw {raw} for an offset of {trial}).",
                if wraps { "carries it round the turn, so it can be calibrated as it is" } else { "does not carry it round the turn" }
            ),
            !wraps,
        );
        Ok(wraps)
    }

    // -- by hand ------------------------------------------------------------------------------

    /// Let go of the joints and start measuring them as they are moved by hand.
    pub(crate) fn begin_hand_calibration(&mut self, only_uncalibrated: bool) -> Result<()> {
        self.spray_stopped = None;
        if self.bus.is_none() {
            bail!("Connect the arm first.");
        }
        self.end_program("stopped");
        self.stop_all();
        let ids: Vec<u8> = self
            .config
            .servos
            .iter()
            .filter(|c| !only_uncalibrated || !c.calibrated)
            .map(|c| c.id)
            .collect();
        if ids.is_empty() {
            bail!("Every joint is calibrated already.");
        }
        self.bars.clear();
        let mut ready = 0;
        let mut failed: Vec<String> = Vec::new();
        for id in ids {
            let name = self.name(id);
            if self.view(id).is_none() {
                failed.push(format!("{name}: not answering"));
                continue;
            }
            let prepared = self
                .set_torque(id, false)
                .and_then(|_| self.reset_frame(id));
            match prepared {
                Ok(()) => {
                    let p = self.view(id).map(|v| v.position).unwrap_or(CENTRE);
                    self.begin_sweep(id, p);
                    ready += 1;
                }
                Err(e) => failed.push(format!("{name}: {e}")),
            }
        }
        if failed.is_empty() {
            self.log(
                &format!("{ready} joint{} let go and being measured. Move each one from one end to the other, then Save.", if ready == 1 { "" } else { "s" }),
                false,
            );
        } else {
            self.log(
                &format!("{ready} being measured. Not {}", failed.join("; ")),
                true,
            );
        }
        Ok(())
    }

    /// What every joint was moved through by hand becomes its travel.
    pub(crate) fn save_hand_calibration(&mut self) -> Result<()> {
        let sweeps: Vec<(u8, (i32, i32))> = self.sweeping.iter().map(|(id, r)| (*id, *r)).collect();
        if sweeps.is_empty() {
            bail!("Nothing was measured. Start with Calibrate → By hand.");
        }
        let mut saved = 0;
        let mut skipped: Vec<String> = Vec::new();
        for (id, (lo, hi)) in sweeps {
            self.sweeping.remove(&id);
            let name = self.name(id);
            self.sweep_track.remove(&id);
            let limited = expected_travel_deg(&name).is_some();
            // Where it was when it was let go (or its rest pose from before) stays its rest pose.
            let rest = self.config.find(id).and_then(|c| c.rest_counts);
            let span = (hi - lo) as f32 * DEG_PER_COUNT;
            let measured = if hi - lo >= POSITION_MAX - 200 && !limited {
                // It was turned right round: a joint without ends. Nearly the whole scale is its travel.
                Measured {
                    id,
                    lo: CAL_EDGE_LO as i32,
                    hi: CAL_EDGE_HI as i32,
                    lo_is_stop: false,
                    hi_is_stop: false,
                    rest,
                    keep_zero: false,
                    whole_turn: false,
                }
            } else if span < MIN_SWEEP_DEG {
                skipped.push(format!("{name} (moved only {span:.0}°)"));
                continue;
            } else if expected_travel_deg(&name)
                .is_some_and(|expected| span > expected + WRAP_SLACK_DEG)
            {
                // A joint with ends cannot have travelled further than it has: its reading went
                // round the end of the scale (from 4095 to 0) while it was moved, and the two
                // ends found are the wrong two. That happens when its middle was set somewhere
                // near one end of its travel.
                skipped.push(format!("{name} (measured {span:.0}°, more than a joint like this has: its reading went round the end of the scale on the way. Put it in the middle of its travel, use 'Make this its zero', and move it again)"));
                continue;
            } else {
                Measured {
                    id,
                    lo,
                    hi,
                    lo_is_stop: true,
                    hi_is_stop: true,
                    rest,
                    keep_zero: false,
                    whole_turn: false,
                }
            };
            match self.store_calibration(measured) {
                Ok(s) => {
                    saved += 1;
                    let cal = self
                        .config
                        .find(id)
                        .cloned()
                        .unwrap_or(ServoCal::new(id, &name));
                    let (a, b) = (cal.degrees_of(s.lo), cal.degrees_of(s.hi));
                    self.log(
                        &format!(
                            "{name}: travel {:.0}°, from {:+.0}° to {:+.0}°.",
                            b.max(a) - a.min(b),
                            a.min(b),
                            a.max(b)
                        ),
                        false,
                    );
                }
                Err(e) => skipped.push(format!("{name} ({e})")),
            }
        }
        if skipped.is_empty() {
            self.log(
                &format!(
                    "Calibrated by hand: {saved} joint{}. 0° is now the dead centre of each joint's travel; Rest still goes to where the arm rested.",
                    if saved == 1 { "" } else { "s" }
                ),
                false,
            );
        } else {
            self.log(
                &format!(
                    "Calibrated {saved} joint{}. Not calibrated: {}.",
                    if saved == 1 { "" } else { "s" },
                    skipped.join(", ")
                ),
                true,
            );
        }
        Ok(())
    }

    /// One joint measured by hand on its own card: its travel is stored, its zero stays where it is.
    pub(crate) fn save_one_by_hand(
        &mut self,
        id: u8,
        min_counts: i32,
        max_counts: i32,
        free_rotation: bool,
    ) -> Result<()> {
        self.sweeping.remove(&id);
        self.sweep_track.remove(&id);
        let rest = self.config.find(id).and_then(|c| c.rest_counts);
        let stored = self.store_calibration(Measured {
            id,
            lo: min_counts,
            hi: max_counts,
            lo_is_stop: true,
            hi_is_stop: true,
            rest,
            keep_zero: true,
            whole_turn: free_rotation,
        })?;
        let name = self.name(id);
        self.log(
            &format!(
                "{name} travel saved: {:.1}° .. {:.1}° ({}..{} counts){}.",
                counts_to_degrees(stored.lo),
                counts_to_degrees(stored.hi),
                stored.lo,
                stored.hi,
                if free_rotation { ", free rotation" } else { "" }
            ),
            false,
        );
        Ok(())
    }

    /// One joint: the pose it is in now becomes its 0°. Its travel, if it has one, moves with it.
    pub(crate) fn set_zero_here(&mut self, id: u8) -> Result<()> {
        let was_holding = self.holding(id);
        if was_holding {
            self.set_torque(id, false)?;
        }
        let cal = self
            .config
            .find(id)
            .cloned()
            .unwrap_or(ServoCal::new(id, "?"));
        let bus = self.bus.as_mut().ok_or_else(|| anyhow!("not connected"))?;
        let current = decode_offset(bus.read_u16(id, REG_HOMING_OFFSET)?);
        let present = decode_position(bus.read_u16(id, REG_PRESENT_POSITION)?);
        let offset = present + current - CENTRE;
        let refuse = "From this pose the joint's travel would run off the end of what the servo can measure, so this pose cannot be its zero. Calibrate the joint (automatically or by hand) instead: that puts 0° in the middle of its travel.";
        if offset.abs() > OFFSET_MAX {
            if was_holding {
                self.set_torque(id, true)?;
            }
            bail!(refuse);
        }
        let shift = current - offset;
        let limits = if cal.calibrated && !cal.free_rotation {
            (cal.min_counts + shift, cal.max_counts + shift)
        } else {
            (0, POSITION_MAX)
        };
        if limits.0 < 0 || limits.1 > POSITION_MAX {
            if was_holding {
                self.set_torque(id, true)?;
            }
            bail!(refuse);
        }
        let raw = encode_offset(offset).map_err(|e| anyhow!(e))?;
        write_settings(
            bus.as_mut(),
            id,
            &[
                (REG_HOMING_OFFSET, word_bytes(raw).to_vec()),
                (REG_MIN_POSITION, word_bytes(limits.0 as u16).to_vec()),
                (REG_MAX_POSITION, word_bytes(limits.1 as u16).to_vec()),
            ],
        )?;
        self.torque.insert(id, false);
        self.pause(0.02);
        let bus = self.bus.as_mut().ok_or_else(|| anyhow!("not connected"))?;
        let now = decode_position(bus.read_u16(id, REG_PRESENT_POSITION)?);
        if (now - CENTRE).abs() > FRAME_TOLERANCE {
            let old = encode_offset(current).map_err(|e| anyhow!(e))?;
            write_settings(
                bus.as_mut(),
                id,
                &[
                    (REG_HOMING_OFFSET, word_bytes(old).to_vec()),
                    (
                        REG_MIN_POSITION,
                        word_bytes(cal.min_counts.clamp(0, POSITION_MAX) as u16).to_vec(),
                    ),
                    (
                        REG_MAX_POSITION,
                        word_bytes(cal.max_counts.clamp(0, POSITION_MAX) as u16).to_vec(),
                    ),
                ],
            )?;
            self.refresh_registers(id);
            self.refresh_position(id);
            bail!("{} read {now} after zeroing, not {CENTRE}; its offset was put back to {current}. This servo does not apply an offset the way this program expects.", cal.name);
        }
        if let Some(c) = self.config.find_mut(id) {
            c.zero_offset = Some(offset);
            c.zero_counts = CENTRE;
            if c.calibrated && !c.free_rotation {
                c.min_counts = limits.0;
                c.max_counts = limits.1;
                c.rest_counts = c.rest_counts.map(|r| (r + shift).clamp(limits.0, limits.1));
            } else {
                c.rest_counts = None;
            }
        }
        self.config.save()?;
        self.refresh_registers(id);
        self.refresh_position(id);
        if was_holding {
            self.set_torque(id, true)?;
        }
        self.log(
            &format!(
                "{} zeroed: offset {current} → {offset}, now reads {now}.",
                cal.name
            ),
            false,
        );
        Ok(())
    }

    // -- automatic ------------------------------------------------------------------------------

    /// `only`: just these joints (new motors on an arm that is otherwise calibrated); None for
    /// the whole arm.
    pub(crate) fn start_autocal_of(&mut self, only: Option<Vec<u8>>) -> Result<()> {
        self.spray_stopped = None;
        if self.estop {
            bail!("Stopped: clear the stop first.");
        }
        if self.mode != Mode::Keyboard {
            bail!("Switch to Keyboard first (press L).");
        }
        if self.bus.is_none() {
            bail!("No board is connected, so there is nothing to calibrate yet. Plug the board in by USB and switch the servo power on.");
        }
        let queue: VecDeque<u8> = self
            .config
            .ids()
            .into_iter()
            .filter(|id| only.as_ref().is_none_or(|only| only.contains(id)))
            .collect();
        // (Asked for by hand, it is no longer something waiting to be done by itself.)
        self.plug.waiting.clear();
        if queue.is_empty() {
            bail!("The arm has no joints yet. Setup tab: scan, and add the servos.");
        }
        self.end_program("stopped");
        self.stop_all();
        self.sweeping.clear();
        // Every joint that can be held is held: one moves at a time and the rest keep the pose.
        let online: Vec<u8> = self
            .views
            .iter()
            .filter(|v| v.online)
            .map(|v| v.id)
            .collect();
        for id in &online {
            if !self.holding(*id) || !self.joints.contains_key(id) {
                let _ = self.set_torque(*id, true);
            }
        }
        self.health = Some(HealthReport {
            kind: ReportKind::SelfCalibration,
            running: true,
            ..Default::default()
        });
        // Every joint's bar starts with its dot dead centre: where it is now, or where it rests.
        self.bars.clear();
        for id in &online {
            let origin = self
                .config
                .find(*id)
                .and_then(|c| c.rest_counts)
                .map(|r| r as f32)
                .or(self.measured(*id));
            if let Some(origin) = origin {
                self.bars.insert(
                    *id,
                    Bar {
                        origin,
                        lo: 0.0,
                        hi: 0.0,
                    },
                );
            }
        }
        // A rest pose saved against a zero the servo no longer holds points nowhere: that joint's
        // rest is simply where it is now.
        let mut stale: Vec<String> = Vec::new();
        for id in &online {
            let held = self.view(*id).and_then(|v| v.register_offset);
            if let (Some(held), Some(cal)) = (held, self.config.find_mut(*id)) {
                if cal.rest_counts.is_some() && cal.zero_offset != Some(held) {
                    cal.rest_counts = None;
                    cal.calibrated = false;
                    stale.push(cal.name.clone());
                }
            }
        }
        if !stale.is_empty() {
            self.config.save()?;
            self.log(
                &format!("{}: the zero in the servo is not the one saved here, so the saved rest pose does not apply. Where it is now is taken as its rest.", stale.join(", ")),
                true,
            );
        }
        // From rest: a saved rest pose is gone to first. With none saved, the pose the arm is in now
        // is its rest.
        let saved_rest = self.config.servos.iter().any(|c| c.rest_counts.is_some());
        if saved_rest {
            let targets = self.rest_targets();
            self.go_together(&targets, counts(REST_MIN_DEG_S), true)?;
            self.set_resting(targets);
            if let Some(report) = self.health.as_mut() {
                report.checking = "Going to rest first.".into();
            }
        }
        self.touch_keys();
        self.set_autocal(AutoCal {
            queue,
            joint: None,
            going_to_rest: saved_rest,
            next_at: self.t,
        });
        self.log(
            if saved_rest {
                "Self-calibration: the arm goes to rest, then each joint is run to both its ends in turn. Space stops it."
            } else {
                "Self-calibration: the pose the arm is in is taken as rest; each joint is run to both its ends in turn. Space stops it."
            },
            false,
        );
        Ok(())
    }

    fn say(&mut self, text: String) {
        if let Some(report) = self.health.as_mut() {
            report.checking = text;
        }
    }

    /// Begin measuring one joint where it rests. Nothing when it cannot be measured (the report says why).
    fn begin_auto_joint(&mut self, id: u8) -> Option<AutoJoint> {
        let Some(view) = self.view(id).cloned() else {
            self.health_line(id, Verdict::NeedsYou, "is not answering, so it cannot be measured. Check that its cable is pushed in at both ends and that the servo power is on.".into());
            return None;
        };
        if view.temperature >= HOT_C + 5 {
            self.health_line(
                id,
                Verdict::NeedsYou,
                format!("is at {} °C, too hot to be measured. Let it cool for a few minutes and run it again.", view.temperature),
            );
            return None;
        }
        if view.voltage > 0.5 && view.voltage < LOW_VOLTAGE {
            self.health_line(id, Verdict::NeedsYou, format!("sees only {:.1} V: the servo power supply is sagging, so it cannot be measured. Check that it is plugged into the board and is strong enough (the stock one is 5 V for 7.4 V servos, 12 V for 12 V ones).", view.voltage));
            return None;
        }
        let prepared = (|| -> Result<f32> {
            self.repair_settings(id, false)?;
            if self.holding(id) {
                self.set_torque(id, false)?;
            }
            // Into the servo's own frame, where a reading is the encoder and nothing else.
            self.reset_frame(id)?;
            let rest = self.measured(id).ok_or_else(|| anyhow!("no reading"))?;
            if let Some(cal) = self.config.find_mut(id) {
                // It is at rest now: this is its rest pose, and its 0° until it is measured.
                cal.rest_counts = Some(rest as i32);
                cal.zero_counts = rest as i32;
            }
            self.config.save()?;
            let bus = self.bus.as_mut().ok_or_else(|| anyhow!("not connected"))?;
            bus.write_u16(id, REG_TORQUE_LIMIT, cal_torque(view.voltage))?;
            self.set_torque(id, true)?;
            Ok(rest)
        })();
        let rest = match prepared {
            Ok(rest) => rest,
            Err(e) => {
                let ceiling = self.torque_ceiling(id);
                if let Some(bus) = self.bus.as_mut() {
                    let _ = bus.write_u16(id, REG_TORQUE_LIMIT, ceiling);
                }
                let _ = self.set_torque(id, true);
                self.health_line(
                    id,
                    Verdict::NeedsYou,
                    format!("could not be prepared for measuring ({e}). Calibrate this joint by hand instead."),
                );
                return None;
            }
        };
        self.bounds_override.insert(id, (CAL_EDGE_LO, CAL_EDGE_HI));
        self.lead_override.insert(id, counts(CAL_LEAD_DEG));
        // On screen it starts in the middle of its bar, and the bar grows either way from there.
        self.bars.insert(
            id,
            Bar {
                origin: rest,
                lo: 0.0,
                hi: 0.0,
            },
        );
        if let Some(report) = self.health.as_mut() {
            report.active = Some(id);
        }
        if let Some(joint) = self.joints.get_mut(&id) {
            joint.axis.accel = counts(600.0);
            joint.axis.decel = counts(1500.0);
            joint.axis.drive = Drive::Jog(-counts(CAL_SWEEP_DEG_S));
        }
        let name = self.name(id);
        self.say(format!("{name}: feeling for its first end."));
        Some(AutoJoint {
            id,
            stage: Stage::Down,
            since: self.t,
            rest,
            lo: rest,
            lo_is_stop: false,
            hi: rest,
            hi_is_stop: false,
            progress_pos: rest,
            progress_at: self.t,
        })
    }

    /// A joint is back at rest with both directions tried: store what was found, or say why not.
    fn finish_auto_joint(&mut self, j: AutoJoint) -> Result<()> {
        let id = j.id;
        self.bounds_override.remove(&id);
        self.lead_override.remove(&id);
        let ceiling = self.torque_ceiling(id);
        let bus = self.bus.as_mut().ok_or_else(|| anyhow!("not connected"))?;
        bus.write_u16(id, REG_TORQUE_LIMIT, ceiling)?;
        let accel = counts(ACCEL_DEG_S2);
        if let Some(joint) = self.joints.get_mut(&id) {
            joint.axis.accel = accel;
            joint.axis.decel = accel * 2.5;
        }
        let name = self.name(id);
        let span = deg(j.hi - j.lo);
        if let Some(report) = self.health.as_mut() {
            report.active = None;
        }
        let by_hand = "Calibrate this joint by hand: on the Calibrate tab click By hand, and move just this joint from one end to the other.";
        if span < MIN_SWEEP_DEG {
            self.health_line(
                id,
                Verdict::NeedsYou,
                format!("moved only {span:.0}° before something stopped it both ways. Either it is blocked where the arm rests (another part of the arm, the table, a cable), or its motor is not turning it. {by_hand}"),
            );
            return Ok(());
        }
        if let Some(expected) = expected_travel_deg(&name) {
            if !(j.lo_is_stop && j.hi_is_stop) {
                // A joint of a kind that has two ends, and one was not found: it ran to the end of
                // the encoder's scale first. Its travel goes on past there, where it cannot be driven
                // until it has a zero; by hand it can be measured straight through.
                self.health_line(
                    id,
                    Verdict::NeedsYou,
                    format!("ran to the end of what its encoder can count ({span:.0}° measured) without meeting its own end on that side: its travel goes on past there. Nothing was stored. {by_hand}"),
                );
                return Ok(());
            }
            if span < expected * CAL_PLAUSIBLE {
                self.health_line(
                    id,
                    Verdict::NeedsYou,
                    format!("moved {span:.0}°, where a joint of this kind has about {expected:.0}°. Something stopped it early: the table, another part of the arm, or the arm's own weight. Nothing was stored, because a travel that short would be wrong. {by_hand}"),
                );
                return Ok(());
            }
        }
        let before = self.measured(id).unwrap_or(j.rest);
        let stored = self.store_calibration(Measured {
            id,
            lo: j.lo.round() as i32,
            hi: j.hi.round() as i32,
            lo_is_stop: j.lo_is_stop,
            hi_is_stop: j.hi_is_stop,
            rest: Some(j.rest.round() as i32),
            keep_zero: false,
            whole_turn: false,
        })?;
        self.first_calibrated(id);
        // Its bar stays centred on where it rests, in the frame it has now.
        let after = self.measured(id).unwrap_or(before);
        if let Some(bar) = self.bars.get_mut(&id) {
            bar.origin = after - (before - j.rest);
        }
        // It holds at rest, a hair inside its travel when it rests right on an end.
        if let (Some(rest), Some(joint)) = (stored.rest, self.joints.get_mut(&id)) {
            joint.axis.drive = Drive::Goto {
                target: rest as f32,
                speed: counts(CAL_RETURN_DEG_S),
            };
        }
        let cal = self
            .config
            .find(id)
            .cloned()
            .unwrap_or(ServoCal::new(id, &name));
        let signed = |d: f32| {
            if d.round() == 0.0 {
                "0°".to_string()
            } else {
                format!("{d:+.0}°")
            }
        };
        let (a, b) = (cal.degrees_of(stored.lo), cal.degrees_of(stored.hi));
        let rest = stored.rest.map(|r| cal.degrees_of(r)).unwrap_or(0.0);
        let ends = match (j.lo_is_stop, j.hi_is_stop) {
            (true, true) => "",
            (false, false) => " Nothing stopped it either way: it turns all the way round, and may use nearly the whole turn.",
            _ => " Only one end was felt; the other side is as far as the servo can measure.",
        };
        let kept_here = if stored.in_servo {
            ""
        } else {
            " This servo does not apply a zero offset, so its zero is kept in this program."
        };
        let text = format!(
            "travels {:.0}°, from {} to {}, and rests at {}.{ends}{kept_here}",
            (stored.hi - stored.lo) as f32 * DEG_PER_COUNT,
            signed(a.min(b)),
            signed(a.max(b)),
            signed(rest)
        );
        self.log(&format!("{name}: {text}"), false);
        self.health_line(id, Verdict::Good, text);
        Ok(())
    }

    /// A self-calibration cut short: the joint under way is put back to full strength and reported.
    pub(crate) fn abandon_autocal(&mut self, cal: AutoCal, why: &str) {
        if let Some(j) = cal.joint {
            self.bounds_override.remove(&j.id);
            self.lead_override.remove(&j.id);
            let ceiling = self.torque_ceiling(j.id);
            if let Some(bus) = self.bus.as_mut() {
                let _ = bus.write_u16(j.id, REG_TORQUE_LIMIT, ceiling);
            }
            self.health_line(
                j.id,
                Verdict::NeedsYou,
                "was being measured when the calibration stopped, so its travel is not stored. Bring the arm back to rest and run it again.".into(),
            );
        }
        if let Some(report) = self.health.as_mut() {
            report.running = false;
            report.checking.clear();
        }
        self.log(
            &format!("Self-calibration {why}. Joints already measured keep their calibration."),
            true,
        );
    }

    fn fail_autocal(&mut self, cal: &mut AutoCal, id: u8, text: String) {
        self.bounds_override.remove(&id);
        self.lead_override.remove(&id);
        let ceiling = self.torque_ceiling(id);
        if let Some(bus) = self.bus.as_mut() {
            let _ = bus.write_u16(id, REG_TORQUE_LIMIT, ceiling);
        }
        cal.joint = None;
        self.health_line(id, Verdict::NeedsYou, text);
        if let Some(report) = self.health.as_mut() {
            report.running = false;
            report.checking.clear();
        }
        let name = self.name(id);
        self.stop_all();
        self.log(
            &format!("Self-calibration stopped at {name}. Joints already measured keep their calibration."),
            true,
        );
    }

    /// One tick of the self-calibration. `Ok(false)` when it is over.
    pub(crate) fn drive_autocal(&mut self, cal: &mut AutoCal) -> Result<bool> {
        let now = self.t;
        if cal.going_to_rest {
            if self.is_resting() {
                return Ok(true);
            }
            cal.going_to_rest = false;
            cal.next_at = now + 0.3;
            // From rest means from rest: a joint that could not get there stops the whole thing.
            let short = self.rest_targets().into_iter().find_map(|(id, target)| {
                self.measured(id)
                    .map(|m| (id, (m - target as f32).abs()))
                    .filter(|(_, off)| *off > counts(5.0))
            });
            if let Some((id, off)) = short {
                self.fail_autocal(
                    cal,
                    id,
                    format!("could not get to its rest pose: it stopped {:.0}° short, so nothing was measured. Clear what is in its way; or put the arm at rest by hand, click Setup, Rest pose, Use this pose, and run it again.", deg(off)),
                );
                return Ok(false);
            }
            return Ok(true);
        }
        let Some(mut j) = cal.joint else {
            if now < cal.next_at {
                return Ok(true);
            }
            return Ok(match cal.queue.pop_front() {
                Some(id) => {
                    let total = self.config.servos.len();
                    let left = cal.queue.len();
                    if let Some(report) = self.health.as_mut() {
                        report.total = total;
                        report.done = total.saturating_sub(left + 1);
                    }
                    cal.joint = self.begin_auto_joint(id);
                    true
                }
                None => {
                    let (good, needs) = match self.health.as_mut() {
                        Some(report) => {
                            report.running = false;
                            report.checking.clear();
                            report.done = report.total;
                            let needs = report
                                .lines
                                .iter()
                                .filter(|l| l.verdict == Verdict::NeedsYou)
                                .count();
                            (report.lines.len() - needs, needs)
                        }
                        None => (0, 0),
                    };
                    self.log(
                        &match needs {
                            0 => format!("Self-calibration done: {good} joint{} measured and stored. The arm is at rest.", if good == 1 { "" } else { "s" }),
                            n => format!("Self-calibration done: {good} stored, {n} need{} you. The list says what to do.", if n == 1 { "s" } else { "" }),
                        },
                        needs > 0,
                    );
                    false
                }
            });
        };
        let id = j.id;
        let Some(view) = self.view(id).cloned() else {
            self.fail_autocal(cal, id, "stopped answering while it was being measured. Check its cable, bring the arm back to rest, and run it again.".into());
            return Ok(false);
        };
        if !self.holding(id) || view.error & 0x28 != 0 {
            let errors = describe_error(view.error);
            self.fail_autocal(
                cal,
                id,
                format!(
                    "let go while it was being measured{}: its own protection cut in, or its power dipped. Check the servo supply, bring the arm back to rest, and run it again.",
                    if errors.is_empty() { String::new() } else { format!(" ({errors})") }
                ),
            );
            return Ok(false);
        }
        let measured = view.position as f32;
        if let Some(bar) = self.bars.get_mut(&id) {
            bar.lo = bar.lo.min(measured - j.rest);
            bar.hi = bar.hi.max(measured - j.rest);
        }
        let still = self.still_for(id);
        let (setpoint, held_back, arrived) = match self.joints.get(&id) {
            Some(joint) => (
                joint.axis.pos,
                joint.held_back,
                matches!(joint.axis.drive, Drive::Hold),
            ),
            None => (measured, false, true),
        };
        let age = now - j.since;
        let name = self.name(id);
        match j.stage {
            Stage::Down | Stage::Up => {
                let down = j.stage == Stage::Down;
                let edge = if down { CAL_EDGE_LO } else { CAL_EDGE_HI };
                if (measured - j.progress_pos).abs() > 3.0 {
                    j.progress_pos = measured;
                    j.progress_at = now;
                }
                // Asked on and getting nowhere: the setpoint is as far ahead as it may go, or has
                // reached the end of the scale and the joint has caught up with it.
                let pushing = held_back || (setpoint - edge).abs() < 1.0;
                let stopped = age >= 0.5 && pushing && now - j.progress_at >= CAL_STALL_S;
                if stopped || age > 25.0 {
                    let at_edge = (measured - edge).abs() <= 14.0;
                    if down {
                        j.lo = measured.min(j.rest);
                        j.lo_is_stop = !at_edge;
                    } else {
                        j.hi = measured.max(j.rest);
                        j.hi_is_stop = !at_edge;
                    }
                    if let Some(joint) = self.joints.get_mut(&id) {
                        joint.axis.pos = measured;
                        joint.axis.vel = 0.0;
                        joint.axis.drive = Drive::Goto {
                            target: j.rest,
                            speed: counts(CAL_RETURN_DEG_S),
                        };
                    }
                    j.stage = if down { Stage::BackToRest } else { Stage::Home };
                    j.since = now;
                    self.say(format!("{name}: back to rest."));
                }
            }
            Stage::BackToRest | Stage::Home => {
                let off = (measured - j.rest).abs();
                let there = arrived && ((off <= counts(1.5) && still >= 0.15) || still >= 0.5);
                if there || age > 15.0 {
                    if off > counts(6.0) {
                        self.fail_autocal(
                            cal,
                            id,
                            format!("could not get back to where it rests: it stopped {:.0}° short. Something is in its way. Clear it, bring the arm back to rest, and run it again.", deg(off)),
                        );
                        return Ok(false);
                    }
                    if j.stage == Stage::BackToRest {
                        if let Some(joint) = self.joints.get_mut(&id) {
                            joint.axis.drive = Drive::Jog(counts(CAL_SWEEP_DEG_S));
                        }
                        j.stage = Stage::Up;
                        j.since = now;
                        j.progress_pos = measured;
                        j.progress_at = now;
                        self.say(format!("{name}: feeling for its other end."));
                    } else {
                        self.finish_auto_joint(j)?;
                        cal.joint = None;
                        cal.next_at = self.t + 0.5;
                        if let Some(report) = self.health.as_mut() {
                            report.done = report.lines.len().min(report.total);
                            report.checking = "Next joint.".into();
                        }
                        return Ok(true);
                    }
                }
            }
        }
        cal.joint = Some(j);
        Ok(true)
    }
}
