//! A simulated servo bus that behaves like hardware, not like a wish.
//!
//! Each servo is a small DC motor behind a position loop: its push is proportional to how far it is
//! from its goal, up to what its supply and torque limit allow; it has friction that must be overcome
//! before it starts, a top speed that depends on the voltage, a load pulling on it, and end stops it
//! cannot pass. It does *not* follow a goal perfectly, which is the whole point: the controller is
//! developed and tested against something that lags, sags, stalls and saturates as a real joint does.
//!
//! The frame is taken pessimistically. A reading is `shaft - Homing_Offset` and is **not** wrapped
//! round the turn: a frame shifted so that the travel leaves 0..4095 reads negative or past 4095.
//! Nothing in this program may rely on a servo doing that arithmetic for it.
//!
//! Time is whatever the caller says it is (`advance`), so tests run thousands of ticks in a moment
//! and get the same answer every time.

use crate::bus::{Bus, SyncReadReply};
use crate::protocol::*;
use anyhow::{bail, Result};

/// No-load speed of the 7.4 V STS3215 at 7.4 V, counts/s (about 45 rpm). It scales with the supply.
const NO_LOAD_SPEED: f32 = 3070.0;
/// (The speed by which what a creeping joint's gears take besides has fallen to a third of
/// it: counts a second.)
const CREEP_GONE_BY: f32 = 150.0;
const NOMINAL_VOLTS: f32 = 7.4;
/// How fast an unloaded joint picks up speed at full push, counts/s².
const STALL_ACCEL: f32 = 90_000.0;
/// Friction, as a share of the stall torque at 7.4 V: to keep moving, and to break away.
const FRICTION: f32 = 0.05;
const STICTION: f32 = 0.08;
/// The position error, in counts, at which a servo with P = 32 pushes with all it has.
const SATURATION_COUNTS: f32 = 28.0;
/// How strongly the D term (at its factory 32) opposes speed, as a share of full push at no-load speed.
const DAMPING: f32 = 1.8;

pub struct SimServo {
    pub id: u8,
    pub regs: [u8; 96],
    /// Where the shaft really is, in encoder counts.
    pub shaft: f32,
    pub speed: f32,
    torque: bool,
    /// The servo's own moving setpoint, when a goal speed is set.
    setpoint: f32,
    /// Mechanical end stops, in encoder counts.
    pub stops: Option<(f32, f32)>,
    /// A steady load (gravity), as a share of the stall torque at 7.4 V. Positive pulls towards lower counts.
    pub load: f32,
    pub jammed: bool,
    /// Error bits it reports until its power is cycled.
    pub fault: u8,
    pub volts: f32,
    /// A firmware that takes no notice of its offset register: what it reads is always the encoder.
    pub ignores_offset: bool,
    /// A firmware that does wrap a shifted reading round the turn, so it always lies in 0..4095.
    pub wraps: bool,
    overloaded_for: f32,
    derated: bool,
    push: f32,
    /// How much its push has changed, added up over every millisecond: how roughly it is
    /// being driven. (A goal that jumps makes the push jump; a goal that glides does not.)
    pub chatter: f32,
    /// How many counts a second this servo takes one unit of goal speed to be. One, as the
    /// program takes it; a firmware that took it otherwise would run to its goals too slowly.
    pub speed_unit: f32,
    /// How it answers, as a servo and a gearbox (as the simulator has always taken them unless
    /// set otherwise): the distance from its goal, in counts, at which it pushes with all it
    /// has at P = 32; what it takes to break it away from a stand and to keep it moving, as
    /// shares of its stall torque at 7.4 V; and how strongly its D term opposes speed.
    pub soft: f32,
    pub stiction: f32,
    pub friction: f32,
    pub damping: f32,
    /// How fast it turns with nothing on it, at its rated supply and all its push (counts a
    /// second).
    pub free: f32,
    /// What its gears take besides while it is barely turning, as a share of all it has: a
    /// joint that creeps is held up more than one that runs (the real elbow, lifting the arm,
    /// crept at six degrees a second under two thirds of its push and ran at thirty under
    /// half). It is gone by a few tens of degrees a second.
    pub creep: f32,
}

impl SimServo {
    /// (For the tests: how hard it is pushing, as a share of all it has.)
    #[cfg(test)]
    pub fn push_now(&self) -> f32 {
        self.push
    }

    pub fn new(id: u8, shaft: f32) -> Self {
        let mut regs = [0u8; 96];
        regs[REG_RETURN_DELAY as usize] = 250;
        // Phase as the SO-101's servos come (bits 2 and 3 set), which says nothing this program
        // goes by about goal speed: they take it in counts a second, 0 for as fast as they can.
        regs[REG_PHASE as usize] = PHASE_SPEED_IN_FIFTIES | PHASE_ZERO_SPEED_STANDS;
        // As shipped (the factory values of the two registers that are not in the table).
        regs[REG_MAX_ACCELERATION as usize] = 50;
        regs[REG_HIDDEN_RAMP as usize] = 20;
        regs[REG_FIRMWARE_MAJOR as usize] = 3;
        regs[REG_FIRMWARE_MINOR as usize] = 10;
        regs[REG_MODEL as usize..REG_MODEL as usize + 2].copy_from_slice(&word_bytes(777));
        regs[REG_ID as usize] = id;
        regs[REG_MAX_POSITION as usize..REG_MAX_POSITION as usize + 2]
            .copy_from_slice(&word_bytes(POSITION_MAX as u16));
        regs[REG_MAX_TEMPERATURE as usize] = 70;
        regs[REG_MAX_VOLTAGE as usize] = 80;
        regs[REG_MIN_VOLTAGE as usize] = 40;
        regs[REG_UNLOAD_CONDITION as usize] = 44;
        regs[REG_PRESENT_TEMPERATURE as usize] = 31;
        regs[REG_LOCK as usize] = 1;
        regs[REG_MAX_TORQUE as usize..REG_MAX_TORQUE as usize + 2]
            .copy_from_slice(&word_bytes(FULL_TORQUE));
        regs[REG_TORQUE_LIMIT as usize..REG_TORQUE_LIMIT as usize + 2]
            .copy_from_slice(&word_bytes(FULL_TORQUE));
        regs[REG_P_GAIN as usize] = 32;
        regs[REG_D_GAIN as usize] = 32;
        regs[REG_MIN_START_TORQUE as usize] = 16;
        regs[REG_PROTECT_TORQUE as usize] = 20;
        regs[REG_PROTECT_TIME as usize] = 200;
        regs[REG_OVERLOAD_TORQUE as usize] = 80;
        let mut s = Self {
            id,
            regs,
            shaft,
            speed: 0.0,
            torque: false,
            setpoint: shaft,
            stops: None,
            load: 0.0,
            jammed: false,
            fault: 0,
            volts: NOMINAL_VOLTS,
            ignores_offset: false,
            wraps: false,
            overloaded_for: 0.0,
            derated: false,
            push: 0.0,
            chatter: 0.0,
            speed_unit: 1.0,
            soft: SATURATION_COUNTS,
            stiction: STICTION,
            friction: FRICTION,
            damping: DAMPING,
            free: NO_LOAD_SPEED,
            creep: 0.0,
        };
        s.publish();
        s
    }

    fn word(&self, reg: u8) -> u16 {
        word_from(&self.regs[reg as usize..])
    }

    pub fn offset(&self) -> i32 {
        if self.ignores_offset {
            0
        } else {
            decode_offset(self.word(REG_HOMING_OFFSET))
        }
    }

    /// What the servo reports: the encoder (the shaft, round the turn), less the offset. Whether
    /// that is then wrapped back into 0..4095 depends on the firmware; by default it is not.
    fn reading_f(&self) -> f32 {
        let reading = self.shaft.rem_euclid(COUNTS_PER_TURN as f32) - self.offset() as f32;
        if self.wraps {
            reading.rem_euclid(COUNTS_PER_TURN as f32)
        } else {
            reading
        }
    }

    pub fn reading(&self) -> i32 {
        self.reading_f().round() as i32
    }

    fn step(&mut self, dt: f32) {
        let steps = (dt / 0.001).ceil().max(1.0) as usize;
        let h = dt / steps as f32;
        let supply = self.volts / NOMINAL_VOLTS;
        let limit = self.word(REG_TORQUE_LIMIT).min(FULL_TORQUE) as f32 / 1000.0;
        let overload = self.regs[REG_OVERLOAD_TORQUE as usize] as f32 / 100.0;
        let protect_after = self.regs[REG_PROTECT_TIME as usize] as f32 * 0.01;
        let protect_to = self.regs[REG_PROTECT_TORQUE as usize] as f32 / 100.0;
        let able = self.torque && self.regs[REG_OPERATING_MODE as usize] == 0 && self.fault == 0;
        let (lo, hi) = (
            self.word(REG_MIN_POSITION) as f32,
            self.word(REG_MAX_POSITION) as f32,
        );
        let goal_reading = decode_position(self.word(REG_GOAL_POSITION)) as f32;
        let goal_reading = if hi > lo {
            goal_reading.clamp(lo, hi)
        } else {
            goal_reading
        };
        let goal_speed = (self.word(REG_GOAL_VELOCITY) & 0x7FFF) as f32 * self.speed_unit;
        let p = self.regs[REG_P_GAIN as usize] as f32 / 32.0;
        let d = self.regs[REG_D_GAIN as usize] as f32 / 32.0;
        for _ in 0..steps {
            // The goal is a reading; the loop works on readings. Where that is for the shaft follows
            // from what it reads now (so a reading that jumps takes the goal with it, as on a servo).
            let goal = self.shaft + goal_reading - self.reading_f();
            // The servo's own setpoint: straight to the goal, or at its goal speed when one is set.
            if goal_speed > 0.0 {
                let step = goal_speed * h;
                self.setpoint += (goal - self.setpoint).clamp(-step, step);
            } else {
                self.setpoint = goal;
            }
            let mut push = 0.0;
            if able {
                let error = self.setpoint - self.shaft;
                if error.abs() > 1.0 {
                    push = p * error / self.soft;
                    // The minimum starting force: it never pushes with less than this.
                    let floor = self.regs[REG_MIN_START_TORQUE as usize] as f32 / 1000.0;
                    push = push.signum() * push.abs().max(floor);
                }
                push -= d * self.damping * self.speed / self.free;
                let cap = if self.derated {
                    limit.min(protect_to)
                } else {
                    limit
                };
                push = push.clamp(-cap, cap);
                if push.abs() >= overload {
                    self.overloaded_for += h;
                    if self.overloaded_for >= protect_after {
                        self.derated = true;
                    }
                } else {
                    self.overloaded_for = 0.0;
                }
            }
            self.chatter += (push - self.push).abs();
            self.push = push;
            if self.jammed {
                self.speed = 0.0;
                continue;
            }
            // A DC motor: its push falls off as it turns faster, and is nothing at its no-load speed.
            let motor = if able {
                supply * push - self.speed / self.free
            } else {
                // Unpowered, the gearbox still drags.
                -0.3 * self.speed / self.free
            };
            let net = motor - self.load;
            if self.speed.abs() < 2.0 && net.abs() <= self.stiction {
                self.speed = 0.0;
            } else {
                let direction = if self.speed.abs() >= 2.0 {
                    self.speed.signum()
                } else {
                    net.signum()
                };
                let before = self.speed;
                let friction =
                    self.friction + self.creep * (-self.speed.abs() / CREEP_GONE_BY).exp();
                self.speed += (net - friction * direction) * STALL_ACCEL * h;
                // Friction stops a joint; it does not push it backwards.
                if before != 0.0
                    && before.signum() != self.speed.signum()
                    && net.abs() <= self.stiction
                {
                    self.speed = 0.0;
                }
            }
            self.shaft += self.speed * h;
            if let Some((a, b)) = self.stops {
                if self.shaft < a || self.shaft > b {
                    self.shaft = self.shaft.clamp(a, b);
                    self.speed = 0.0;
                }
            } else {
                // No stops: the encoder goes round.
                let turned = self.shaft.rem_euclid(COUNTS_PER_TURN as f32);
                self.setpoint += turned - self.shaft;
                self.shaft = turned;
            }
        }
        self.publish();
    }

    pub fn publish(&mut self) {
        let reading = self.reading();
        let raw = if reading < 0 {
            0x8000 | ((-reading) as u16 & 0x7FFF)
        } else {
            reading as u16 & 0x7FFF
        };
        self.regs[REG_PRESENT_POSITION as usize..REG_PRESENT_POSITION as usize + 2]
            .copy_from_slice(&word_bytes(raw));
        let s = self.speed.round() as i32;
        let raw = (s.unsigned_abs() as u16 & 0x7FFF) | if s < 0 { 0x8000 } else { 0 };
        self.regs[REG_PRESENT_SPEED as usize..REG_PRESENT_SPEED as usize + 2]
            .copy_from_slice(&word_bytes(raw));
        let load =
            (self.push.abs() * 1000.0) as u16 & 0x3FF | if self.push < 0.0 { 0x400 } else { 0 };
        self.regs[REG_PRESENT_LOAD as usize..REG_PRESENT_LOAD as usize + 2]
            .copy_from_slice(&word_bytes(load));
        self.regs[REG_PRESENT_VOLTAGE as usize] = (self.volts * 10.0).round() as u8;
        self.regs[REG_MOVING as usize] = (self.speed.abs() > 5.0) as u8;
        self.regs[REG_TORQUE_ENABLE as usize] = self.torque as u8;
    }

    fn error_bits(&self) -> u8 {
        self.fault | if self.derated { 0x20 } else { 0 }
    }

    fn write(&mut self, address: u8, data: &[u8]) {
        let a = address as usize;
        if a + data.len() > self.regs.len() {
            return;
        }
        // Settings (below 40) are only taken unlocked and unpowered, as the real servo's are.
        if a < REG_TORQUE_ENABLE as usize && (self.regs[REG_LOCK as usize] != 0 || self.torque) {
            return;
        }
        self.regs[a..a + data.len()].copy_from_slice(data);
        let touches = |reg: u8| a <= reg as usize && (reg as usize) < a + data.len();
        if touches(REG_TORQUE_ENABLE) {
            let on = self.regs[REG_TORQUE_ENABLE as usize] != 0;
            if !on {
                // Taking its power off resets a tripped protection.
                self.fault = 0;
                self.derated = false;
                self.overloaded_for = 0.0;
            }
            if on && !self.torque {
                self.setpoint = self.shaft;
            }
            self.torque = on;
        }
        if touches(REG_ID) {
            self.id = self.regs[REG_ID as usize];
        }
        self.publish();
    }
}

pub struct SimBus {
    pub servos: Vec<SimServo>,
    corrupt: bool,
    /// A supply that sags to so many volts once the arm has been running so long (seconds):
    /// for trying the program as an arm with a weak supply sees it.
    sag: Option<(f32, f32)>,
    age: f32,
    /// A joint that is stuck from so long after the arm began running to so long after
    /// (the servo's place on the bus, seconds, seconds): for trying what the program does then.
    jam: Option<(usize, f32, f32)>,
    /// A supply that gives way under what the servos draw from it: so many volts with nothing
    /// drawn, and so many less for every servo's worth of full push (as measured on a real
    /// SO-101 on its own supply: 5.1 V, and 0.76 V less for each).
    pub droop: Option<(f32, f32)>,
}

impl SimBus {
    /// `ids` may repeat, as a fresh kit's do; duplicates answer together and garble each other.
    pub fn new(ids: &[u8]) -> Self {
        let servos = ids
            .iter()
            .enumerate()
            .map(|(i, id)| SimServo::new(*id, 2048.0 + 60.0 * i as f32 - 150.0))
            .collect();
        Self {
            servos,
            corrupt: false,
            sag: None,
            age: 0.0,
            jam: None,
            droop: None,
        }
    }

    /// An arm with something to find: end stops roughly where a small six-joint arm lying folded has
    /// them (two joints resting on a stop), a wrist that turns all the way round, a 5 V supply, and
    /// a little weight on the shoulder and the elbow.
    pub fn demo_arm(mut self) -> Self {
        const STOPS: [Option<(f32, f32)>; 6] = [
            Some((780.0, 3300.0)),
            Some((1920.0, 4040.0)),
            Some((160.0, 2080.0)),
            Some((950.0, 3160.0)),
            None,
            Some((2170.0, 3350.0)),
        ];
        const LOAD: [f32; 6] = [0.0, 0.12, -0.08, 0.03, 0.0, 0.0];
        // (To try it as an arm whose supply sags: SERVOCTL_MOCK_VOLTS=4.2 servoctl --mock;
        // with SERVOCTL_MOCK_VOLTS_AFTER=120 it sags two minutes in, when it has been
        // calibrated with its full supply.)
        let number = |name: &str| std::env::var(name).ok().and_then(|v| v.parse::<f32>().ok());
        self.sag = number("SERVOCTL_MOCK_VOLTS")
            .filter(|v| (3.0..=13.0).contains(v))
            .map(|v| {
                (
                    v,
                    number("SERVOCTL_MOCK_VOLTS_AFTER").unwrap_or(0.0).max(0.0),
                )
            });
        // (And as an arm one of whose joints sticks for a while: SERVOCTL_MOCK_JAM=3:140:150
        // is the third joint, from 140 s in to 150.)
        self.jam = std::env::var("SERVOCTL_MOCK_JAM").ok().and_then(|v| {
            let mut parts = v.split(':').map(|p| p.parse::<f32>().ok());
            match (parts.next()??, parts.next()??, parts.next()??) {
                (which, from, to) if which >= 1.0 => Some((which as usize - 1, from, to)),
                _ => None,
            }
        });
        for (i, s) in self.servos.iter_mut().enumerate().take(6) {
            s.stops = STOPS[i];
            s.load = LOAD[i];
            s.volts = 5.1;
            s.publish();
        }
        self
    }

    #[cfg_attr(not(test), allow(dead_code))]
    pub fn servo(&mut self, id: u8) -> &mut SimServo {
        self.servos
            .iter_mut()
            .find(|s| s.id == id)
            .expect("no such simulated servo")
    }

    /// A hand moving an unpowered joint.
    #[cfg_attr(not(test), allow(dead_code))]
    pub fn move_by_hand(&mut self, id: u8, shaft: f32) {
        let s = self.servo(id);
        s.shaft = match s.stops {
            Some((a, b)) => shaft.clamp(a, b),
            None => shaft.rem_euclid(COUNTS_PER_TURN as f32),
        };
        s.speed = 0.0;
        s.setpoint = s.shaft;
        s.publish();
    }

    fn on(&self, id: u8) -> Vec<usize> {
        self.servos
            .iter()
            .enumerate()
            .filter(|(_, s)| s.id == id)
            .map(|(i, _)| i)
            .collect()
    }
}

impl Bus for SimBus {
    fn name(&self) -> String {
        "simulated arm".into()
    }

    fn ping(&mut self, id: u8) -> Result<Option<u8>> {
        let n = self.on(id).len();
        self.corrupt = n > 1;
        Ok(if n >= 1 { Some(0) } else { None })
    }

    fn broadcast_ping(&mut self) -> Result<(Vec<u8>, bool)> {
        let mut ids: Vec<u8> = self.servos.iter().map(|s| s.id).collect();
        ids.sort_unstable();
        ids.dedup();
        let garbled = ids.len() != self.servos.len();
        Ok((ids, garbled))
    }

    fn read(&mut self, id: u8, address: u8, length: u8) -> Result<Vec<u8>> {
        let on = self.on(id);
        self.corrupt = on.len() > 1;
        if on.len() > 1 {
            bail!("corrupt reply (two servos on one ID?)");
        }
        let Some(&i) = on.first() else {
            bail!("servo {id} did not answer a read of register {address}")
        };
        let a = address as usize;
        if a + length as usize > self.servos[i].regs.len() {
            bail!("servo {id} did not answer a read of register {address}");
        }
        Ok(self.servos[i].regs[a..a + length as usize].to_vec())
    }

    fn write(&mut self, id: u8, address: u8, data: &[u8]) -> Result<()> {
        let on = self.on(id);
        if on.is_empty() && id != BROADCAST_ID {
            bail!("servo {id} did not acknowledge a write to register {address}");
        }
        for i in on {
            self.servos[i].write(address, data);
        }
        Ok(())
    }

    fn sync_read(&mut self, ids: &[u8], address: u8, length: u8) -> Result<SyncReadReply> {
        Ok(ids
            .iter()
            .map(|id| {
                let on = self.on(*id);
                let status = on.first().filter(|_| on.len() == 1).map(|&i| {
                    let a = address as usize;
                    Status {
                        id: *id,
                        error: self.servos[i].error_bits(),
                        params: self.servos[i].regs[a..a + length as usize].to_vec(),
                    }
                });
                (*id, status)
            })
            .collect())
    }

    fn sync_write(&mut self, address: u8, _length: u8, entries: &[(u8, Vec<u8>)]) -> Result<()> {
        for (id, data) in entries {
            for i in self.on(*id) {
                self.servos[i].write(address, data);
            }
        }
        Ok(())
    }

    fn last_read_was_corrupt(&self) -> bool {
        self.corrupt
    }

    fn advance(&mut self, dt: f32) {
        self.age += dt;
        if let Some((volts, _)) = self.sag.filter(|(_, after)| self.age >= *after) {
            for s in &mut self.servos {
                s.volts = volts;
            }
            self.sag = None;
        }
        if let Some((which, from, to)) = self.jam {
            if let Some(s) = self.servos.get_mut(which) {
                s.jammed = self.age >= from && self.age < to;
            }
        }
        if let Some((open, each)) = self.droop {
            let drawn: f32 = self.servos.iter().map(|s| s.push.abs()).sum();
            let volts = (open - each * drawn).max(3.4);
            for s in &mut self.servos {
                s.volts = volts;
            }
        }
        for s in &mut self.servos {
            s.step(dt);
        }
    }

    fn sim(&mut self) -> Option<&mut SimBus> {
        Some(self)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(bus: &mut SimBus, seconds: f32) {
        for _ in 0..(seconds / 0.001) as usize {
            bus.advance(0.001);
        }
    }

    fn hold(bus: &mut SimBus, id: u8, goal: i32) {
        bus.write(id, REG_GOAL_POSITION, &word_bytes(goal as u16))
            .unwrap();
        bus.write(id, REG_TORQUE_ENABLE, &[1]).unwrap();
    }

    #[test]
    fn a_step_is_followed_without_running_far_past() {
        let mut bus = SimBus::new(&[1]);
        let start = bus.servo(1).reading();
        hold(&mut bus, 1, start + 300);
        let mut furthest = start;
        for _ in 0..600 {
            bus.advance(0.001);
            furthest = furthest.max(bus.servo(1).reading());
        }
        let end = bus.servo(1).reading();
        assert!((end - (start + 300)).abs() <= 6, "arrives: {end}");
        assert!(
            furthest - (start + 300) <= 12,
            "overshoot {}",
            furthest - start - 300
        );
    }

    #[test]
    fn it_is_slower_and_weaker_on_five_volts() {
        let mut speeds = Vec::new();
        for volts in [7.4, 5.1] {
            let mut bus = SimBus::new(&[1]);
            bus.servo(1).volts = volts;
            let start = bus.servo(1).reading();
            hold(&mut bus, 1, start + 1500);
            run(&mut bus, 0.3);
            speeds.push(bus.servo(1).speed);
        }
        assert!(
            speeds[0] > 2500.0,
            "near its no-load speed at 7.4 V: {}",
            speeds[0]
        );
        assert!(
            speeds[1] < speeds[0] * 0.75,
            "and well under it at 5.1 V: {}",
            speeds[1]
        );
    }

    #[test]
    fn a_load_makes_it_stand_short_of_its_goal() {
        let mut bus = SimBus::new(&[1]);
        bus.servo(1).load = 0.25;
        let start = bus.servo(1).reading();
        hold(&mut bus, 1, start + 200);
        run(&mut bus, 1.0);
        let short = start + 200 - bus.servo(1).reading();
        assert!(
            (3..=14).contains(&short),
            "sags a little under load: {short}"
        );
    }

    #[test]
    fn a_stop_is_a_stop_and_a_low_torque_limit_is_a_gentle_push() {
        let mut bus = SimBus::new(&[1]);
        let start = bus.servo(1).shaft;
        bus.servo(1).stops = Some((start - 50.0, start + 120.0));
        bus.write(1, REG_TORQUE_LIMIT, &word_bytes(400)).unwrap();
        hold(&mut bus, 1, start as i32 + 900);
        run(&mut bus, 1.0);
        assert!((bus.servo(1).shaft - (start + 120.0)).abs() < 0.5);
        assert!(bus.servo(1).push <= 0.401);
    }

    #[test]
    fn a_shifted_frame_is_not_wrapped_round_the_turn() {
        let mut bus = SimBus::new(&[1]);
        bus.move_by_hand(1, 300.0);
        bus.write(1, REG_LOCK, &[0]).unwrap();
        bus.write(
            1,
            REG_HOMING_OFFSET,
            &word_bytes(encode_offset(1000).unwrap()),
        )
        .unwrap();
        let raw = word_from(&bus.read(1, REG_PRESENT_POSITION, 2).unwrap());
        assert_eq!(
            decode_position(raw),
            -700,
            "reads below zero, with the sign bit"
        );
    }

    #[test]
    fn duplicates_garble() {
        let mut bus = SimBus::new(&[1, 1, 2]);
        let (ids, garbled) = bus.broadcast_ping().unwrap();
        assert_eq!(ids, vec![1, 2]);
        assert!(garbled);
        assert!(bus.read(1, REG_PRESENT_POSITION, 2).is_err());
        assert!(bus.last_read_was_corrupt());
    }
}
