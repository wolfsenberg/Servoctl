//! The hardware report: what the servos and the bus actually say and do, written to a text file.
//!
//! Everything this program does rests on how a particular servo firmware, adapter and power supply
//! behave. The report asks them: every register of every servo, how long the bus takes to answer,
//! and (when allowed to move the arm a little) how the servo applies an offset, whether it wraps a
//! reading round the turn, and what a joint really does when it is given a three-degree step.

use crate::bus::list_ports;
use crate::calib::write_settings;
use crate::controller::*;
use crate::protocol::*;
use anyhow::{anyhow, bail, Result};
use std::fmt::Write as _;
use std::time::Instant;

fn stats(samples: &[f64]) -> String {
    if samples.is_empty() {
        return "no answer".into();
    }
    let min = samples.iter().cloned().fold(f64::MAX, f64::min);
    let max = samples.iter().cloned().fold(0.0, f64::max);
    let mean = samples.iter().sum::<f64>() / samples.len() as f64;
    format!(
        "min {min:.2} ms, mean {mean:.2} ms, max {max:.2} ms over {}",
        samples.len()
    )
}

impl Controller {
    /// Seconds on a clock that is real on an arm and simulated on the simulated one.
    fn stopwatch(&mut self, since: Instant) -> f64 {
        if self.bus.as_mut().and_then(|b| b.sim()).is_some() {
            self.t
        } else {
            since.elapsed().as_secs_f64()
        }
    }

    fn dump(&mut self, id: u8, from: u8, to: u8) -> String {
        let Some(bus) = self.bus.as_mut() else {
            return String::new();
        };
        let mut out = String::new();
        let mut at = from;
        while at <= to {
            let n = (to - at + 1).min(16);
            match bus.read(id, at, n) {
                Ok(bytes) => {
                    let hex: Vec<String> = bytes.iter().map(|b| format!("{b:3}")).collect();
                    let _ = writeln!(out, "    {at:3}: {}", hex.join(" "));
                }
                Err(e) => {
                    let _ = writeln!(out, "    {at:3}: not read ({e})");
                }
            }
            at += n;
        }
        out
    }

    fn word_at(&mut self, id: u8, reg: u8) -> Option<u16> {
        self.bus.as_mut().and_then(|b| b.read_u16(id, reg).ok())
    }

    fn byte_at(&mut self, id: u8, reg: u8) -> Option<u8> {
        self.bus.as_mut().and_then(|b| b.read_u8(id, reg).ok())
    }

    /// How this servo's frame works: does an offset shift the reading one for one, and what does a
    /// reading do when the offset pushes it past the end of the scale? Unpowered throughout, and
    /// everything is put back.
    fn probe_frame(&mut self, id: u8, out: &mut String) -> Result<()> {
        let bus = self.bus.as_mut().ok_or_else(|| anyhow!("not connected"))?;
        let offset0 = decode_offset(bus.read_u16(id, REG_HOMING_OFFSET)?);
        let raw0 = bus.read_u16(id, REG_PRESENT_POSITION)?;
        let reading0 = decode_position(raw0);
        let lo0 = bus.read_u16(id, REG_MIN_POSITION)?;
        let hi0 = bus.read_u16(id, REG_MAX_POSITION)?;
        let _ = writeln!(
            out,
            "  frame: offset {offset0}, reading {reading0} (raw {raw0}), limits {lo0}..{hi0}"
        );
        let restore = |bus: &mut dyn crate::bus::Bus| {
            write_settings(
                bus,
                id,
                &[(
                    REG_HOMING_OFFSET,
                    word_bytes(encode_offset(offset0).unwrap_or(0)).to_vec(),
                )],
            )
        };
        // 1. A small shift.
        let by = if offset0 + 64 <= OFFSET_MAX { 64 } else { -64 };
        let shifted = encode_offset(offset0 + by).map_err(|e| anyhow!(e))?;
        write_settings(
            bus.as_mut(),
            id,
            &[(REG_HOMING_OFFSET, word_bytes(shifted).to_vec())],
        )?;
        self.pause(0.03);
        let bus = self.bus.as_mut().ok_or_else(|| anyhow!("not connected"))?;
        let reading1 = decode_position(bus.read_u16(id, REG_PRESENT_POSITION)?);
        let _ = writeln!(
            out,
            "  offset {:+}: reading went from {reading0} to {reading1}, a change of {:+} (this program expects {:+}) -> {}",
            by,
            reading1 - reading0,
            -by,
            if ((reading1 - reading0) + by).abs() <= 6 { "AS EXPECTED" } else { "NOT AS EXPECTED" }
        );
        // 2. Past the end of the scale: is the reading wrapped round the turn, or does it leave it?
        let encoder = reading0 + offset0;
        let beyond = if encoder + 100 <= OFFSET_MAX {
            Some((encoder + 100, -100))
        } else if encoder - POSITION_MAX - 100 >= -OFFSET_MAX {
            Some((encoder - POSITION_MAX - 100, POSITION_MAX + 100))
        } else {
            None
        };
        match beyond {
            Some((offset, unwrapped)) => {
                let raw = encode_offset(offset).map_err(|e| anyhow!(e))?;
                write_settings(
                    bus.as_mut(),
                    id,
                    &[(REG_HOMING_OFFSET, word_bytes(raw).to_vec())],
                )?;
                self.pause(0.03);
                let bus = self.bus.as_mut().ok_or_else(|| anyhow!("not connected"))?;
                let raw_reading = bus.read_u16(id, REG_PRESENT_POSITION)?;
                let wrapped = unwrapped.rem_euclid(COUNTS_PER_TURN);
                let verdict = if (decode_position(raw_reading) - unwrapped).abs() <= 6 {
                    "NOT WRAPPED (the reading leaves 0..4095)"
                } else if (raw_reading as i32 - wrapped).abs() <= 6 {
                    "WRAPPED round the turn (stays in 0..4095)"
                } else {
                    "NEITHER of the two expected values"
                };
                let _ = writeln!(
                    out,
                    "  offset {offset}: raw reading {raw_reading} (0x{raw_reading:04X}); unwrapped would be {unwrapped}, wrapped {wrapped} -> {verdict}"
                );
            }
            None => {
                let _ = writeln!(out, "  wrap test skipped: the encoder is at {encoder}, too near the middle to push a reading off the scale");
            }
        }
        let bus = self.bus.as_mut().ok_or_else(|| anyhow!("not connected"))?;
        restore(bus.as_mut())?;
        self.pause(0.03);
        let bus = self.bus.as_mut().ok_or_else(|| anyhow!("not connected"))?;
        let back = decode_position(bus.read_u16(id, REG_PRESENT_POSITION)?);
        let _ = writeln!(out, "  offset restored to {offset0}: reads {back}");
        Ok(())
    }

    /// What the joint does when its goal is moved three degrees, and back.
    fn probe_step(&mut self, id: u8, out: &mut String) -> Result<()> {
        self.set_torque(id, true)?;
        let bus = self.bus.as_mut().ok_or_else(|| anyhow!("not connected"))?;
        let start = decode_position(bus.read_u16(id, REG_PRESENT_POSITION)?);
        let lo = bus.read_u16(id, REG_MIN_POSITION)? as i32;
        let hi = bus.read_u16(id, REG_MAX_POSITION)? as i32;
        let step = 34;
        let goal = if start + step <= hi.min(POSITION_MAX) || start - step < lo {
            start + step
        } else {
            start - step
        };
        for (label, target, from) in [("step", goal, start), ("back", start, goal)] {
            let clock = Instant::now();
            let t0 = self.stopwatch(clock);
            let bus = self.bus.as_mut().ok_or_else(|| anyhow!("not connected"))?;
            bus.write(
                id,
                GOAL_BLOCK_START,
                &goal_block(STREAM_ACCELERATION, target, 0),
            )?;
            let mut samples: Vec<(f64, i32)> = Vec::new();
            let mut peak_load = 0;
            let mut low_volts = f32::MAX;
            loop {
                self.pause(0.002);
                let t = (self.stopwatch(clock) - t0) * 1000.0;
                let bus = self.bus.as_mut().ok_or_else(|| anyhow!("not connected"))?;
                if let Ok(block) = bus.read(id, STATUS_BLOCK_START, STATUS_BLOCK_LEN) {
                    if let Some(b) = decode_status_block(&block) {
                        samples.push((t, b.position));
                        peak_load = peak_load.max(load_percent(b.load));
                        low_volts = low_volts.min(b.voltage);
                    }
                }
                if t >= 500.0 {
                    break;
                }
            }
            let sign = (target - from).signum();
            let travelled = |p: i32| (p - from) * sign;
            let size = (target - from).abs();
            let first = samples.iter().find(|s| travelled(s.1) >= 2).map(|s| s.0);
            let most = samples
                .iter()
                .find(|s| travelled(s.1) * 10 >= size * 9)
                .map(|s| s.0);
            let peak = samples.iter().map(|s| travelled(s.1)).max().unwrap_or(0);
            let tail: Vec<i32> = samples.iter().rev().take(5).map(|s| s.1).collect();
            let end = if tail.is_empty() {
                from
            } else {
                tail.iter().sum::<i32>() / tail.len() as i32
            };
            let ms = |v: Option<f64>| v.map(|v| format!("{v:.0} ms")).unwrap_or("never".into());
            let _ = writeln!(
                out,
                "  {label} {from} -> {target}: first movement after {}, 90% after {}, overshoot {} counts, ends {} counts short, peak load {peak_load}%, lowest {low_volts:.1} V, {} samples",
                ms(first),
                ms(most),
                (peak - size).max(0),
                (target - end) * sign,
                samples.len()
            );
            let trace: Vec<String> = samples
                .iter()
                .step_by((samples.len() / 40).max(1))
                .map(|s| format!("{:.0}:{}", s.0, s.1))
                .collect();
            let _ = writeln!(out, "    ms:position  {}", trace.join(" "));
        }
        Ok(())
    }

    /// Question the servos and the bus, write down what they say, and keep the text for the window.
    pub(crate) fn hardware_report(&mut self, moving: bool) -> Result<()> {
        if self.bus.is_none() {
            bail!("No board is connected, so there is nothing to report on yet.");
        }
        if moving && self.estop {
            bail!("Stopped: clear the stop first.");
        }
        self.end_program("stopped");
        self.stop_all();
        let _ = self.stream(TICK_S);
        self.shared
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .reporting = true;
        let made = self.write_report(moving);
        self.shared
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .reporting = false;
        made
    }

    fn write_report(&mut self, moving: bool) -> Result<()> {
        let mut out = String::new();
        let simulated = self.bus.as_mut().and_then(|b| b.sim()).is_some();
        let _ = writeln!(out, "servoctl hardware report");
        let _ = writeln!(out, "version   {}", env!("CARGO_PKG_VERSION"));
        let _ = writeln!(out, "written   {} UTC", clock_text());
        let _ = writeln!(
            out,
            "system    {} {}",
            std::env::consts::OS,
            std::env::consts::ARCH
        );
        let port = self.bus.as_ref().map(|b| b.name()).unwrap_or_default();
        let _ = writeln!(
            out,
            "port      {port}{}",
            if simulated {
                "  (SIMULATED ARM, not hardware)"
            } else {
                ""
            }
        );
        {
            let s = self.shared.lock().unwrap_or_else(|e| e.into_inner());
            let _ = writeln!(
                out,
                "loop      {:.0} Hz, {:.2} ms on the bus per tick, worst lateness {:.1} ms",
                s.loop_hz, s.bus_ms, s.late_ms
            );
        }
        let _ = writeln!(
            out,
            "usb       latency timer {}",
            match Self::latency_timer_ms(&port) {
                Some(ms) if ms > 2 =>
                    format!("{ms} ms: replies are held back longer than a tick; set it to 1"),
                Some(ms) => format!("{ms} ms"),
                None => "none to read (not an FTDI adapter, or not Linux)".into(),
            }
        );
        let _ = writeln!(
            out,
            "response  {}",
            if self.config.fast_response {
                "fast (registers 85 = 0 and 81 = 1, goals streamed with acceleration 0)"
            } else {
                "standard (register 85 = 254, 81 = 20, goals streamed with acceleration 254)"
            }
        );
        let retries = self.bus.as_ref().map(|b| b.retry_count()).unwrap_or(0);
        let _ = writeln!(
            out,
            "retries   {retries} transactions had to be asked again since connecting"
        );
        let _ = writeln!(
            out,
            "tuning    {}, hold trim {}, auto recover {}",
            self.config.strength.label(),
            self.config.precise_hold,
            self.config.auto_recover
        );
        let _ = writeln!(out, "\nserial ports");
        for p in list_ports() {
            let _ = writeln!(
                out,
                "  {}  {}  vid {}",
                p.name,
                p.description,
                p.vid.map(|v| format!("{v:04X}")).unwrap_or("-".into())
            );
        }

        let ids = self.config.ids();
        let online: Vec<u8> = ids
            .iter()
            .copied()
            .filter(|id| self.view(*id).is_some())
            .collect();
        let _ = writeln!(out, "\nbus timing");
        if let Some(first) = online.first().copied() {
            let mut pings = Vec::new();
            let mut reads = Vec::new();
            let mut sync = Vec::new();
            let mut missing = 0;
            for _ in 0..30 {
                let bus = self.bus.as_mut().ok_or_else(|| anyhow!("not connected"))?;
                let t = Instant::now();
                if matches!(bus.ping(first), Ok(Some(_))) {
                    pings.push(t.elapsed().as_secs_f64() * 1000.0);
                }
                let t = Instant::now();
                if bus
                    .read(first, STATUS_BLOCK_START, STATUS_BLOCK_LEN)
                    .is_ok()
                {
                    reads.push(t.elapsed().as_secs_f64() * 1000.0);
                }
                let t = Instant::now();
                if let Ok(replies) = bus.sync_read(&online, STATUS_BLOCK_START, STATUS_BLOCK_LEN) {
                    sync.push(t.elapsed().as_secs_f64() * 1000.0);
                    missing += replies.iter().filter(|r| r.1.is_none()).count();
                }
            }
            let _ = writeln!(out, "  ping servo {first}:            {}", stats(&pings));
            let _ = writeln!(out, "  read 11 bytes, servo {first}:  {}", stats(&reads));
            let _ = writeln!(
                out,
                "  sync read, {} servos:     {}; {missing} replies missing",
                online.len(),
                stats(&sync)
            );
        } else {
            let _ = writeln!(out, "  no servo is answering");
        }

        for id in &ids {
            let id = *id;
            let cal = self.config.find(id).cloned().unwrap_or_default();
            let _ = writeln!(out, "\n== {} (ID {id}) ==", cal.name);
            let _ = writeln!(
                out,
                "  saved here: calibrated {}, offset {:?}, travel {}..{}, zero at {}, rest {:?}, reversed {}, free rotation {}",
                cal.calibrated, cal.zero_offset, cal.min_counts, cal.max_counts, cal.zero_counts, cal.rest_counts, cal.inverted, cal.free_rotation
            );
            if self.view(id).is_none() {
                let _ = writeln!(out, "  NOT ANSWERING");
                continue;
            }
            let fw = (
                self.byte_at(id, REG_FIRMWARE_MAJOR),
                self.byte_at(id, REG_FIRMWARE_MINOR),
            );
            let model = self.word_at(id, REG_MODEL).unwrap_or(0);
            let _ = writeln!(
                out,
                "  model {model} ({}), firmware {:?}.{:?}",
                model_name(model),
                fw.0.unwrap_or(0),
                fw.1.unwrap_or(0)
            );
            let b = |s: &mut Self, r: u8| {
                s.byte_at(id, r)
                    .map(|v| v.to_string())
                    .unwrap_or("?".into())
            };
            let w = |s: &mut Self, r: u8| {
                s.word_at(id, r)
                    .map(|v| v.to_string())
                    .unwrap_or("?".into())
            };
            let _ = writeln!(out, "  return delay {}, limits {}..{}, max temp {}, volts {}..{} (x0.1), max torque {}, unload on {}", b(self, REG_RETURN_DELAY), w(self, REG_MIN_POSITION), w(self, REG_MAX_POSITION), b(self, REG_MAX_TEMPERATURE), b(self, REG_MIN_VOLTAGE), b(self, REG_MAX_VOLTAGE), w(self, REG_MAX_TORQUE), b(self, REG_UNLOAD_CONDITION));
            let _ = writeln!(
                out,
                "  P {} D {} I {}, min start force {}, dead zones {}/{}, protection current {}",
                b(self, REG_P_GAIN),
                b(self, REG_D_GAIN),
                b(self, REG_I_GAIN),
                w(self, REG_MIN_START_TORQUE),
                b(self, 26),
                b(self, 27),
                w(self, 28)
            );
            let _ = writeln!(
                out,
                "  phase {}, hidden response registers 81 {} 82 {} 83 {} 85 {}",
                b(self, REG_PHASE),
                b(self, REG_HIDDEN_RAMP),
                b(self, 82),
                b(self, 83),
                b(self, REG_MAX_ACCELERATION)
            );
            let offset = self.word_at(id, REG_HOMING_OFFSET).map(decode_offset);
            let _ = writeln!(out, "  offset {offset:?}, mode {}, protective torque {}, protection time {}, overload torque {}", b(self, REG_OPERATING_MODE), b(self, REG_PROTECT_TORQUE), b(self, REG_PROTECT_TIME), b(self, REG_OVERLOAD_TORQUE));
            let _ = writeln!(
                out,
                "  torque {}, acceleration {}, goal {}, goal speed {}, torque limit {}, lock {}",
                b(self, REG_TORQUE_ENABLE),
                b(self, REG_ACCELERATION),
                w(self, REG_GOAL_POSITION),
                w(self, REG_GOAL_VELOCITY),
                w(self, REG_TORQUE_LIMIT),
                b(self, REG_LOCK)
            );
            let position = self.word_at(id, REG_PRESENT_POSITION);
            let view = self.view(id).cloned().unwrap_or_default();
            let _ = writeln!(out, "  position raw {:?} = {:?}, load {}%, {:.1} V, {} C, status {}, current raw {}, error bits {:#04x} ({})", position, position.map(decode_position), load_percent(view.load), view.voltage, view.temperature, b(self, REG_STATUS), w(self, REG_PRESENT_CURRENT), view.error, describe_error(view.error));
            let _ = writeln!(out, "  registers 0..47 (settings):");
            out.push_str(&self.dump(id, 0, 47));
            let _ = writeln!(out, "  registers 48..70 (live):");
            out.push_str(&self.dump(id, 48, 70));
            let _ = writeln!(out, "  registers 80..86 (factory):");
            out.push_str(&self.dump(id, 80, 86));

            if moving {
                let was_holding = self.holding(id);
                let _ = writeln!(
                    out,
                    "  -- behaviour (was {}) --",
                    if was_holding { "holding" } else { "free" }
                );
                let reading = self.view(id).map(|v| v.position).unwrap_or(-1);
                let tested = (|| -> Result<()> {
                    self.set_torque(id, false)?;
                    self.probe_frame(id, &mut out)?;
                    if (0..=POSITION_MAX).contains(&reading) {
                        self.probe_step(id, &mut out)?;
                    } else {
                        let _ = writeln!(
                            out,
                            "  step test skipped: it reads {reading}, off the scale"
                        );
                    }
                    Ok(())
                })();
                if let Err(e) = tested {
                    let _ = writeln!(out, "  TEST FAILED: {e}");
                }
                // As it was found: holding where it is, or free.
                let _ = self.set_torque(id, false);
                self.refresh_registers(id);
                self.refresh_position(id);
                if was_holding {
                    if let Err(e) = self.set_torque(id, true) {
                        let _ = writeln!(out, "  could not be held again: {e}");
                    }
                }
            }
        }

        let _ = writeln!(out, "\nlast messages");
        {
            let s = self.shared.lock().unwrap_or_else(|e| e.into_inner());
            for line in s
                .log
                .iter()
                .rev()
                .take(40)
                .collect::<Vec<_>>()
                .into_iter()
                .rev()
            {
                let _ = writeln!(
                    out,
                    "  {}{}",
                    if line.error { "! " } else { "  " },
                    line.text
                );
            }
        }

        let name = format!(
            "servoctl-report-{}.txt",
            clock_text().replace([':', ' '], "-")
        );
        let beside = std::env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(|d| d.join(&name)));
        let fallback = crate::arm::ArmConfig::path().with_file_name(&name);
        let mut path = String::new();
        if !cfg!(test) {
            for candidate in beside.into_iter().chain([fallback]) {
                if std::fs::write(&candidate, &out).is_ok() {
                    path = candidate.display().to_string();
                    break;
                }
            }
        }
        self.hardware_report = Some(HardwareReport {
            path: path.clone(),
            text: out,
        });
        self.log(
            &if path.is_empty() {
                "Hardware report made (it could not be saved to a file; copy it from the window)."
                    .to_string()
            } else {
                format!("Hardware report saved: {path}")
            },
            false,
        );
        Ok(())
    }
}
