//! Plugged in and ready: what the program does by itself when it meets an arm, so that a person
//! does not have to.
//!
//! **An arm that was calibrated once is calibrated everywhere.** A calibration is stored in the
//! motors themselves (each one's zero, and the two ends of its travel) as well as in the settings
//! file. So on a computer that has never seen this arm, with no settings file at all, the
//! calibration is read out of the motors as the arm is plugged in, and the arm is ready: nothing
//! is measured again, and nothing moves. Where it lies at that moment is taken as its rest pose,
//! as self-calibration takes it.
//!
//! **The motors are believed over the file.** A joint whose motor holds another zero than the
//! one saved here was calibrated somewhere else since: what its motor says is taken. A joint
//! whose motor holds no travel and not the zero that is saved for it either is a new motor in an
//! old one's place: the saved numbers describe a motor that is gone, and are dropped before
//! they send the new one somewhere it cannot go. (A motor with the saved zero and no travel is
//! the motor that was measured: what is saved for it holds.)
//!
//! **A new motor is calibrated without being asked.** A motor with no calibration in it and none
//! saved for it (a new arm, a replaced motor, one more motor on the chain) is measured by the
//! arm itself: after a countdown the window shows, with a button to say *Not now*, the same
//! self-calibration that the Calibrate button runs is run for just those joints. It waits while
//! the arm is stopped, driven or busy, and a motor that was declined is not offered again until
//! the program is started again.
//!
//! **Any number of motors.** A motor that answers on an ID the arm does not have is added to it
//! as one more joint, on connecting, on a scan, and while the arm stands idle (the bus is asked
//! who is there every few seconds, when nothing else is going on). What cannot be done from
//! here: two motors that answer on one ID cannot be told apart by anything sent down the wire,
//! so a new motor that comes with the ID of one already on the arm (they are sold as ID 1) has
//! to be given its own, alone on the bus, on the Setup tab.

use crate::arm::*;
use crate::controller::*;
use crate::protocol::*;
use std::collections::HashSet;

/// How long the window counts down before a new motor is calibrated (seconds).
pub(crate) const AUTO_CAL_IN_S: f64 = 8.0;
/// How often an idle bus is asked who is on it, and how long nothing must have been going on.
const LOOK_EVERY_S: f64 = 4.0;
const IDLE_S: f64 = 2.0;
/// A motor's reading may lie this far outside the travel stored in it and still be believed
/// (it is stored two degrees inside each end, and an arm at rest leans on an end).
const OUTSIDE_COUNTS: i32 = 80;
/// A joint that rests this near an end of its travel (as a share of it) rests *at* that end.
const AT_AN_END: f32 = 0.15;

#[derive(Debug, Default)]
pub(crate) struct Plug {
    /// Motors waiting to be calibrated by the arm itself, and when (controller time).
    pub(crate) waiting: Vec<u8>,
    pub(crate) at: f64,
    /// Why the countdown is not running, when it is not.
    pub(crate) held: Option<&'static str>,
    /// Those the operator said "not now" to, or cleared on purpose: not offered again.
    pub(crate) declined: HashSet<u8>,
    /// Joints that came to this arm without a calibration of ours: which way each counts is
    /// set from where it rests, the first time it is calibrated.
    pub(crate) fresh: HashSet<u8>,
    /// Said once each.
    odd: HashSet<u8>,
    looked_at: f64,
    online: Vec<u8>,
    look: bool,
}

/// For the window: the motors about to be calibrated, and in how long.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct AutoCalibration {
    pub names: Vec<String>,
    pub seconds: f32,
    /// Why it is waiting, when it is.
    pub held: Option<String>,
}

/// What a motor holds, as far as calibration goes.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Holds {
    /// As it left the factory, or cleared: the whole turn as its travel (and the zero it has,
    /// which is none on a new motor).
    Nothing(i32),
    /// A zero and a travel (its offset, low and high limits).
    Calibration(i32, i32, i32),
    /// Limits that no calibration of a joint would leave.
    Nonsense,
}

pub(crate) fn holds(offset: i32, lo: i32, hi: i32) -> Holds {
    if lo == 0 && hi == POSITION_MAX {
        // (A zero with the whole turn as travel is what a wheel is given, and what a motor that
        // was only centred has: not a joint's calibration either way.)
        Holds::Nothing(offset)
    } else if lo < hi
        && hi - lo >= degrees_as_counts(MIN_SWEEP_DEG)
        && hi <= POSITION_MAX
        && lo >= 0
    {
        Holds::Calibration(offset, lo, hi)
    } else {
        Holds::Nonsense
    }
}

/// Which way a joint is shown and driven, from where it rests: away from rest is up. A joint
/// that rests at the high end of its travel counts down as it leaves it, so it is reversed.
/// None when it rests at neither end.
pub(crate) fn sense_from_rest(cal: &ServoCal) -> Option<bool> {
    let rest = cal.rest_counts?;
    let span = (cal.max_counts - cal.min_counts).max(1) as f32;
    let share = (rest - cal.min_counts) as f32 / span;
    if share >= 1.0 - AT_AN_END {
        Some(true)
    } else if share <= AT_AN_END {
        Some(false)
    } else {
        None
    }
}

impl Controller {
    /// What a motor says it holds, asked twice: one reply in a few hundred comes back wrong, and
    /// nothing here is done on the strength of one.
    fn motor_holds(&mut self, id: u8) -> Option<Holds> {
        let mut ask = || -> Option<(i32, i32, i32)> {
            let bus = self.bus.as_mut()?;
            Some((
                decode_offset(bus.read_u16(id, REG_HOMING_OFFSET).ok()?),
                bus.read_u16(id, REG_MIN_POSITION).ok()? as i32,
                bus.read_u16(id, REG_MAX_POSITION).ok()? as i32,
            ))
        };
        let (first, second) = (ask()?, ask()?);
        (first == second).then(|| holds(first.0, first.1, first.2))
    }

    /// Where a motor reads now, asked of the motor itself (a joint that has only just been found
    /// has not been read yet).
    fn reads(&mut self, id: u8) -> Option<i32> {
        let raw = self.bus.as_mut()?.read_u16(id, REG_PRESENT_POSITION).ok()?;
        Some(decode_position(raw))
    }

    /// Put the arm's settings in step with the motors that are on the bus now: motors the arm
    /// does not have yet are added, a calibration a motor carries is taken up, and motors with
    /// none are set down to be calibrated. Called when a board is connected, after a scan, and
    /// when the idle bus shows something new. Nothing here moves anything.
    pub(crate) fn settle_calibration(&mut self) {
        if self.bus.is_none() || !self.no_program() || !self.sweeping.is_empty() {
            return;
        }
        let mut changed = false;
        // Motors the arm does not have yet. (Not when a leader arm shares this bus: its motors
        // are on it too, and they are not joints of this arm.)
        let scan = self
            .shared
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .scan
            .clone();
        let leader_here = self
            .config
            .leader
            .as_ref()
            .is_some_and(|l| l.port.is_empty());
        if let Some(scan) = scan.filter(|s| !s.garbled && !leader_here) {
            for found in &scan.servos {
                let id = found.id;
                if found.suspect_duplicate
                    || self.config.find(id).is_some()
                    || self.config.left_out.contains(&id)
                {
                    continue;
                }
                // A motor as it is sold answers on ID 1. On an arm that keeps that ID free it
                // is given the next free ID as it is found, so that the next new motor can
                // be told from it.
                if id == FACTORY_ID && found.offset == 0 && found.limits == (0, POSITION_MAX) {
                    let taken: Vec<u8> = scan
                        .servos
                        .iter()
                        .map(|s| s.id)
                        .chain(self.config.ids())
                        .chain(self.config.left_out.iter().copied())
                        .collect();
                    if let Some(to) = (2..=MAX_SERVO_ID).find(|k| !taken.contains(k)) {
                        match self.assign_id(FACTORY_ID, to) {
                            Ok(()) => {
                                self.plug.fresh.insert(to);
                                changed = true;
                                self.log(
                                    &format!("A new motor (ID 1, as they are sold) was given ID {to}, so that ID 1 is free for the next new one. It is added to the arm as {}.", self.name(to)),
                                    false,
                                );
                            }
                            Err(e) => self.log(
                                &format!("A new motor answers on ID 1 and could not be given an ID of its own: {e}"),
                                true,
                            ),
                        }
                        continue;
                    }
                }
                self.config.add_servo(id);
                self.plug.fresh.insert(id);
                self.refresh_registers(id);
                self.refresh_position(id);
                self.default_zero(id);
                self.apply_response(id);
                self.apply_strength(id);
                changed = true;
                let name = self.name(id);
                self.log(
                    &format!("A motor the arm did not have was found (ID {id}, {}): it is added to the arm as {name}.", found.model),
                    false,
                );
            }
        }
        // What each motor that answers holds, against what is saved for it.
        // (Every joint is asked: one that does not answer is passed over.)
        let online: Vec<u8> = self.config.ids();
        let mut taken: Vec<String> = Vec::new();
        let mut new: Vec<u8> = Vec::new();
        for id in online {
            let Some(cal) = self.config.find(id).cloned() else {
                continue;
            };
            let Some(says) = self.motor_holds(id) else {
                continue;
            };
            // (A joint that is held is let go before the frame it is read in is changed under
            // it: what it was told to hold means something else afterwards.)
            let differs = match says {
                Holds::Calibration(offset, ..) => cal.zero_offset != Some(offset),
                Holds::Nothing(offset) => cal.zero_offset.unwrap_or(0) != offset,
                Holds::Nonsense => false,
            };
            if differs && cal.calibrated && !cal.free_rotation && self.holding(id) {
                let _ = self.set_torque(id, false);
            }
            match (cal.calibrated, says) {
                (true, _) if cal.free_rotation => {}
                (true, Holds::Calibration(offset, lo, hi)) => {
                    if cal.zero_offset != Some(offset) {
                        // Calibrated somewhere else since: the motor's is the one that is true.
                        self.take_up(id, offset, lo, hi, cal.zero_offset);
                        taken.push(cal.name.clone());
                        changed = true;
                    }
                }
                (true, Holds::Nothing(offset)) => {
                    // (With the zero that is saved for it, the motor reads in the frame the
                    // saved travel was measured in, and what is saved still holds: an arm
                    // calibrated by a version that kept the travel only here. With another
                    // zero it is not the motor that was measured.)
                    if cal.zero_offset.unwrap_or(0) != offset {
                        // A new motor where the old one was.
                        if let Some(c) = self.config.find_mut(id) {
                            *c = ServoCal::new(id, &cal.name);
                            c.inverted = cal.inverted;
                        }
                        self.refresh_position(id);
                        self.default_zero(id);
                        changed = true;
                        self.log(
                            &format!("{}: the motor on this joint holds no calibration, where one is saved for it here. It is a new motor (or it was cleared somewhere else), so the saved one is dropped: it described a motor that is gone.", cal.name),
                            true,
                        );
                        new.push(id);
                    }
                }
                (false, Holds::Calibration(offset, lo, hi)) => {
                    let Some(here) = self.reads(id) else {
                        continue;
                    };
                    if here < lo - OUTSIDE_COUNTS || here > hi + OUTSIDE_COUNTS {
                        if self.plug.odd.insert(id) {
                            self.log(
                                &format!("{}: its motor holds a calibration ({lo} to {hi}), but it reads {here}, which is outside it: its horn was probably taken off and put back somewhere else. It is left as not calibrated; Calibrate measures it again.", cal.name),
                                true,
                            );
                        }
                        continue;
                    }
                    self.take_up(id, offset, lo, hi, None);
                    taken.push(cal.name.clone());
                    changed = true;
                }
                (false, Holds::Nothing(_)) => {
                    self.plug.fresh.insert(id);
                    new.push(id);
                }
                (_, Holds::Nonsense) => {
                    if self.plug.odd.insert(id) {
                        self.log(
                            &format!("{}: the travel stored in its motor makes no sense as a joint's. Calibrate measures it again.", cal.name),
                            true,
                        );
                    }
                    if !cal.calibrated {
                        new.push(id);
                    }
                }
            }
        }
        if !taken.is_empty() {
            self.log(
                &format!(
                    "Calibration read from the arm's own motors ({}): {} ready as {} without being measured again. Where the arm lies now is taken as its rest pose (Setup, Rest pose, changes that).",
                    taken.join(", "),
                    if taken.len() == 1 { "it is" } else { "they are" },
                    if taken.len() == 1 { "it is" } else { "they are" },
                ),
                false,
            );
        }
        if changed {
            let _ = self.config.save();
        }
        // The ones with no calibration anywhere are for the arm itself to measure.
        new.retain(|id| !self.plug.declined.contains(id));
        self.plug.waiting.retain(|id| new.contains(id));
        let more: Vec<u8> = new
            .iter()
            .copied()
            .filter(|id| !self.plug.waiting.contains(id))
            .collect();
        if !more.is_empty() && self.config.auto_calibrate {
            self.plug.waiting.extend(more.iter().copied());
            self.plug.waiting.sort_unstable();
            self.plug.at = self.t + AUTO_CAL_IN_S;
            let names: Vec<String> = self.plug.waiting.iter().map(|id| self.name(*id)).collect();
            self.log(
                &format!(
                    "{} not calibrated yet ({}). The arm measures {} by itself in {:.0} seconds, running each gently to both ends of its travel. Keep clear of the arm. Not now (or Space) puts it off.",
                    if names.len() == 1 { "One motor is" } else { "These motors are" },
                    names.join(", "),
                    if names.len() == 1 { "it" } else { "them" },
                    AUTO_CAL_IN_S
                ),
                false,
            );
        }
    }

    /// A joint takes the calibration its motor carries. `before`: the zero its saved rest pose
    /// was read against, when it has one that still means something.
    fn take_up(&mut self, id: u8, offset: i32, lo: i32, hi: i32, before: Option<i32>) {
        self.refresh_position(id);
        let here = self.reads(id);
        let fresh = self.plug.fresh.contains(&id);
        let Some(cal) = self.config.find_mut(id) else {
            return;
        };
        // Where it rests: the place it rested before, read in the frame it has now; with none,
        // where it lies.
        let rest = match (cal.rest_counts, before) {
            (Some(rest), Some(before)) => Some(rest + before - offset),
            _ => here,
        }
        .filter(|r| (lo - OUTSIDE_COUNTS..=hi + OUTSIDE_COUNTS).contains(r))
        .or(here)
        .map(|r| r.clamp(lo, hi));
        let new_to_us = !cal.calibrated;
        cal.zero_offset = Some(offset);
        cal.zero_counts = CENTRE;
        cal.min_counts = lo;
        cal.max_counts = hi;
        cal.free_rotation = false;
        cal.calibrated = true;
        cal.rest_counts = rest;
        if new_to_us || fresh {
            if let Some(reversed) = sense_from_rest(cal) {
                cal.inverted = reversed;
            }
        }
        self.plug.fresh.remove(&id);
        self.plug.declined.remove(&id);
    }

    /// A joint the arm has just measured for the first time: which way it counts is set from the
    /// end it rests at. (One that was calibrated before keeps what its operator chose.)
    pub(crate) fn first_calibrated(&mut self, id: u8) {
        if !self.plug.fresh.remove(&id) {
            return;
        }
        if let Some(cal) = self.config.find_mut(id) {
            if let Some(reversed) = sense_from_rest(cal) {
                cal.inverted = reversed;
                let _ = self.config.save();
            }
        }
    }

    /// The arm's own joint that has ID 1 is given another ID, so that ID 1 is free: every new
    /// motor answers on it, and two motors on one ID cannot be told apart. The joint keeps
    /// its name, its place in the arm and its calibration (which is in the motor).
    pub(crate) fn free_id_one(&mut self) -> anyhow::Result<()> {
        if self.config.find(FACTORY_ID).is_none() {
            anyhow::bail!("No joint of this arm has ID 1: it is free already.");
        }
        if self.estop || !self.no_program() || self.is_resting() {
            anyhow::bail!("Not while the arm is stopped or doing something: when it stands idle.");
        }
        if self.view(FACTORY_ID).is_none() {
            anyhow::bail!("The joint with ID 1 is not answering.");
        }
        let scanned: Vec<u8> = self
            .shared
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .scan
            .as_ref()
            .map(|s| s.servos.iter().map(|s| s.id).collect())
            .unwrap_or_default();
        let taken: Vec<u8> = scanned
            .into_iter()
            .chain(self.config.ids())
            .chain(self.config.left_out.iter().copied())
            .collect();
        let Some(to) = (2..=MAX_SERVO_ID).find(|k| !taken.contains(k)) else {
            anyhow::bail!("There is no free ID to give it.");
        };
        if self.holding(FACTORY_ID) {
            self.set_torque(FACTORY_ID, false)?;
        }
        let name = self.name(FACTORY_ID);
        if let Some(cal) = self.config.find_mut(FACTORY_ID) {
            cal.id = to;
        }
        if let Err(e) = self.assign_id(FACTORY_ID, to) {
            if let Some(cal) = self.config.find_mut(to) {
                cal.id = FACTORY_ID;
            }
            return Err(e);
        }
        if self.config.spray.turntable == Some(FACTORY_ID) {
            self.config.spray.turntable = Some(to);
        }
        self.views.retain(|v| v.id != FACTORY_ID);
        self.joints.remove(&FACTORY_ID);
        self.config.save()?;
        self.log(
            &format!("{name} now has ID {to}; ID 1 is free. From here a new motor that is plugged in is numbered, added and measured by the arm itself."),
            false,
        );
        Ok(())
    }

    /// The operator cleared a joint's calibration on purpose, or said not now.
    pub(crate) fn not_now(&mut self, ids: &[u8]) {
        self.plug.declined.extend(ids.iter().copied());
        self.plug.waiting.retain(|id| !ids.contains(id));
    }

    fn why_held(&self) -> Option<&'static str> {
        if self.estop {
            Some("Stopped: press Enter to carry on")
        } else if self.mode != Mode::Keyboard {
            Some("waiting for Keyboard mode")
        } else if !self.no_program() || self.is_resting() {
            Some("waiting for the arm to finish what it is doing")
        } else if self.keys_idle_for() < 1.0 || self.driven() {
            Some("waiting for the keys to be let go")
        } else if self.health.as_ref().is_some_and(|h| h.running) || !self.sweeping.is_empty() {
            Some("waiting for the check or the calibration by hand to finish")
        } else if self
            .plug
            .waiting
            .iter()
            .any(|id| !self.views.iter().any(|v| v.id == *id && v.online))
        {
            Some("waiting for the motor to answer")
        } else {
            None
        }
    }

    /// Every tick: the countdown to a calibration nobody asked for, and a look at an idle bus.
    pub(crate) fn plug_tick(&mut self) {
        if self.bus.is_none() {
            self.plug.online.clear();
            return;
        }
        // A motor that has come back (its power, its cable) may not be the one that went.
        let online: Vec<u8> = self
            .views
            .iter()
            .filter(|v| v.online)
            .map(|v| v.id)
            .collect();
        if online.iter().any(|id| !self.plug.online.contains(id)) {
            self.plug.look = true;
        }
        self.plug.online = online;
        let idle = self.no_program()
            && !self.is_resting()
            && self.mode == Mode::Keyboard
            && self.sweeping.is_empty()
            && self.keys_idle_for() >= IDLE_S
            && !self.driven()
            && !self.health.as_ref().is_some_and(|h| h.running);
        if idle && self.t - self.plug.looked_at >= LOOK_EVERY_S {
            self.plug.looked_at = self.t;
            // Who is on the bus: one broadcast, and nothing more unless it shows something new.
            // (Not with a leader arm on this bus: its motors are on it too, and nothing on it
            // is added to this arm by itself.)
            let leader_here = self
                .config
                .leader
                .as_ref()
                .is_some_and(|l| l.port.is_empty());
            let known: Vec<u8> = self.config.ids();
            let there = if leader_here {
                None
            } else {
                self.bus.as_mut().and_then(|b| b.broadcast_ping().ok())
            };
            let unknown = there.as_ref().is_some_and(|(ids, garbled)| {
                !garbled
                    && ids
                        .iter()
                        .any(|id| !known.contains(id) && !self.config.left_out.contains(id))
            });
            if unknown {
                if let Err(e) = self.scan_with(true) {
                    self.log(&e.to_string(), true);
                }
                self.plug.look = true;
            }
            if self.plug.look {
                self.plug.look = false;
                for id in self.config.ids() {
                    self.refresh_registers(id);
                }
                self.settle_calibration();
            }
            self.bus_was_busy();
        }
        // The countdown.
        self.plug
            .waiting
            .retain(|id| self.config.find(*id).is_some_and(|cal| !cal.calibrated));
        if self.plug.waiting.is_empty() {
            self.plug.held = None;
            return;
        }
        if !self.config.auto_calibrate {
            self.plug.waiting.clear();
            return;
        }
        self.plug.held = self.why_held();
        if self.plug.held.is_some() {
            self.plug.at = self.t + AUTO_CAL_IN_S;
        } else if self.t >= self.plug.at {
            let ids = std::mem::take(&mut self.plug.waiting);
            if let Err(e) = self.start_autocal_of(Some(ids.clone())) {
                self.log(&format!("The new motors were not calibrated: {e}"), true);
                self.not_now(&ids);
            }
        }
    }

    /// What the window shows of the countdown.
    pub(crate) fn auto_calibration(&self) -> Option<AutoCalibration> {
        if self.plug.waiting.is_empty() || self.bus.is_none() {
            return None;
        }
        Some(AutoCalibration {
            names: self.plug.waiting.iter().map(|id| self.name(*id)).collect(),
            seconds: (self.plug.at - self.t).max(0.0) as f32,
            held: self.plug.held.map(|s| s.to_string()),
        })
    }
}
