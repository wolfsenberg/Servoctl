//! Where each joint is told to be, a hundred times a second.
//!
//! The path is planned here, in the program, and the servo is only asked to follow it: every tick it
//! gets a goal a small step on from the last one. Nothing is left to the servo's own speed and
//! acceleration planner, whose behaviour between a goal and the next differs from firmware to
//! firmware and cannot be seen from outside.
//!
//! An `Axis` is the setpoint of one joint: a position and a speed that change smoothly. It is driven
//! in one of three ways (hold, jog at a speed, go to a place) and always obeys three rules:
//!
//! * its speed changes no faster than `accel`, so nothing starts or stops with a jerk;
//! * it never leaves `[lo, hi]`, and it slows down in time to stop exactly on a limit;
//! * it never gets more than `lead` ahead of where the joint really is. A joint that cannot keep up
//!   (too heavy, too slow on this supply, or against something) is not left with a setpoint that has
//!   run off into the distance; so when the key is let go there is nothing for it to catch up with.
//!
//! Everything is in counts and seconds. Nothing here touches a bus or a clock.

/// How a joint's setpoint is being driven.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Drive {
    /// Come to a stand and stay.
    Hold,
    /// Move at this speed (signed, counts/s) until told otherwise or a limit is reached.
    Jog(f32),
    /// Go to this place at no more than this speed, and stop there.
    Goto { target: f32, speed: f32 },
    /// Keep up with something that is itself moving smoothly: be at `target`, which is moving at
    /// `vel`, without ever going faster than `limit`.
    Follow { target: f32, vel: f32, limit: f32 },
}

#[derive(Debug, Clone, Copy)]
pub struct Axis {
    pub pos: f32,
    pub vel: f32,
    pub drive: Drive,
    /// How fast it picks up speed, counts/s².
    pub accel: f32,
    /// How fast it loses it: a stop is wanted sooner than a start.
    pub decel: f32,
}

/// What one step did.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Step {
    /// A `Goto` reached its target on this step (or was already there).
    pub arrived: bool,
    /// The setpoint was held back because the joint is not keeping up.
    pub held_back: bool,
}

impl Axis {
    pub fn at(pos: f32, accel: f32) -> Self {
        Self {
            pos,
            vel: 0.0,
            drive: Drive::Hold,
            accel,
            decel: accel * 2.5,
        }
    }

    pub fn moving(&self) -> bool {
        self.vel != 0.0 || !matches!(self.drive, Drive::Hold)
    }

    /// The fastest the setpoint may be going `room` counts short of somewhere it must stop.
    fn stoppable(&self, room: f32) -> f32 {
        (2.0 * self.decel * room.max(0.0)).sqrt()
    }

    /// Advance the setpoint by `dt` seconds. `measured` is where the joint really is, when known.
    pub fn step(&mut self, dt: f32, lo: f32, hi: f32, measured: Option<f32>, lead: f32) -> Step {
        let mut out = Step::default();
        let wanted = match self.drive {
            Drive::Hold => 0.0,
            Drive::Jog(v) => {
                let room = if v > 0.0 {
                    hi - self.pos
                } else {
                    self.pos - lo
                };
                v.signum() * v.abs().min(self.stoppable(room))
            }
            Drive::Goto { target, speed } => {
                let target = target.clamp(lo, hi);
                let gap = target - self.pos;
                // Close enough to land on it within this step, and slow enough to stop there.
                if gap.abs() <= (self.vel.abs() * dt).max(0.5)
                    && self.vel.abs() <= self.decel * dt * 2.0
                {
                    self.pos = target;
                    self.vel = 0.0;
                    self.drive = Drive::Hold;
                    out.arrived = true;
                    return out;
                }
                gap.signum() * speed.abs().min(self.stoppable(gap.abs()))
            }
            Drive::Follow { target, vel, limit } => {
                // Its own speed, plus whatever closes the gap: all of it at once when the gap is
                // small, and no faster than can be stopped in the distance when it is not.
                let gap = target.clamp(lo, hi) - self.pos;
                let closing = gap.signum() * (gap.abs() / dt).min(self.stoppable(gap.abs()));
                (vel + closing).clamp(-limit.abs(), limit.abs())
            }
        };
        // Slowing down, or turning round, is done on the brisker ramp; so is keeping up with a path
        // that is smooth already.
        let slowing = wanted.abs() < self.vel.abs() || wanted * self.vel < 0.0;
        let following = matches!(self.drive, Drive::Follow { .. });
        let rate = if slowing || following {
            self.decel
        } else {
            self.accel
        };
        let change = (wanted - self.vel).clamp(-rate * dt, rate * dt);
        self.vel += change;
        let before = self.pos;
        self.pos += self.vel * dt;
        if let Drive::Goto { target, .. } = self.drive {
            // Stepped over it: it is there.
            let target = target.clamp(lo, hi);
            if (before - target) * (self.pos - target) < 0.0 {
                self.pos = target;
                self.vel = 0.0;
                self.drive = Drive::Hold;
                out.arrived = true;
                return out;
            }
        }
        if self.pos <= lo || self.pos >= hi {
            self.pos = self.pos.clamp(lo, hi);
            self.vel = 0.0;
        }
        if let Some(measured) = measured {
            if self.pos > measured + lead {
                self.pos = measured + lead;
                out.held_back = true;
            } else if self.pos < measured - lead {
                self.pos = measured - lead;
                out.held_back = true;
            }
        }
        out
    }

    /// Stop here and now: the setpoint is put where the joint is, with no ramp. For the emergency stop.
    pub fn freeze(&mut self, measured: f32) {
        self.pos = measured;
        self.vel = 0.0;
        self.drive = Drive::Hold;
    }

    /// Let go of a jog or a move: the setpoint slows to a stand on its ramp. If it had got ahead of the
    /// joint, the surplus is dropped first, so the joint stops where its own momentum takes it and
    /// does not go on to somewhere it was being sent.
    pub fn release(&mut self, measured: Option<f32>, measured_speed: f32) {
        self.drive = Drive::Hold;
        if let Some(measured) = measured {
            // As far ahead as a joint moving this fast is entitled to be, and no further; and no
            // faster than the joint is really going, so a joint that was held up stops where it is.
            let allowance = measured_speed.abs() * 0.01 + 4.0;
            self.pos = self.pos.clamp(measured - allowance, measured + allowance);
            let real = measured_speed.abs() * 1.1 + 40.0;
            self.vel = self.vel.clamp(-real, real);
        }
    }
}

/// Speeds that make several joints leave together and arrive together: the one with furthest to go
/// travels at `top`, and each of the others at the speed that covers its own distance in the same time.
/// Returns one speed per distance, never slower than `floor`.
pub fn together(distances: &[f32], top: f32, floor: f32) -> Vec<f32> {
    let longest = distances.iter().fold(0.0f32, |a, d| a.max(d.abs()));
    if longest <= 0.0 || top <= 0.0 {
        return distances.iter().map(|_| floor).collect();
    }
    let seconds = longest / top;
    distances
        .iter()
        .map(|d| (d.abs() / seconds).max(floor))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const DT: f32 = 0.01;

    #[test]
    fn a_jog_ramps_up_cruises_and_ramps_down() {
        let mut a = Axis::at(1000.0, 20_000.0);
        a.drive = Drive::Jog(1365.0);
        let mut speeds = Vec::new();
        for _ in 0..30 {
            a.step(DT, 0.0, 4095.0, None, 90.0);
            speeds.push(a.vel);
        }
        assert!(
            speeds[0] > 0.0 && speeds[0] <= 200.0 + 0.1,
            "starts at once, gently"
        );
        assert!(
            (speeds[29] - 1365.0).abs() < 0.1,
            "then cruises at the asked speed"
        );
        assert!(
            speeds.windows(2).all(|w| w[1] - w[0] <= 200.1),
            "never jerks"
        );
        a.release(None, 0.0);
        let before = a.pos;
        for _ in 0..30 {
            a.step(DT, 0.0, 4095.0, None, 90.0);
        }
        assert_eq!(a.vel, 0.0);
        let run_on = a.pos - before;
        assert!(
            run_on > 0.0 && run_on < 30.0,
            "stops within a couple of degrees: {run_on}"
        );
    }

    #[test]
    fn it_stops_on_a_limit_without_hitting_it() {
        let mut a = Axis::at(3900.0, 20_000.0);
        a.drive = Drive::Jog(2700.0);
        let mut top = 0.0f32;
        for _ in 0..100 {
            a.step(DT, 0.0, 4000.0, None, 90.0);
            top = top.max(a.vel);
            assert!(a.pos <= 4000.0);
        }
        assert!((a.pos - 4000.0).abs() < 1.0, "ends on the limit: {}", a.pos);
        assert!(
            top < 2700.0,
            "and never got up to full speed in so little room"
        );
    }

    #[test]
    fn a_goto_lands_on_its_target_and_says_so() {
        for (from, to) in [(500.0, 3000.0), (3000.0, 500.0), (2000.0, 2003.0)] {
            let mut a = Axis::at(from, 20_000.0);
            a.drive = Drive::Goto {
                target: to,
                speed: 1500.0,
            };
            let mut arrived = false;
            for _ in 0..600 {
                let s = a.step(DT, 0.0, 4095.0, None, 90.0);
                assert!(
                    a.pos >= from.min(to) - 0.01 && a.pos <= from.max(to) + 0.01,
                    "no overshoot"
                );
                if s.arrived {
                    arrived = true;
                    break;
                }
            }
            assert!(arrived, "{from} to {to}");
            assert_eq!(a.pos, to);
            assert_eq!(a.drive, Drive::Hold);
        }
    }

    #[test]
    fn the_setpoint_never_runs_away_from_a_joint_that_cannot_follow() {
        let mut a = Axis::at(1000.0, 20_000.0);
        a.drive = Drive::Jog(1365.0);
        let mut held = false;
        for _ in 0..100 {
            // The joint is against something at 1010.
            held |= a.step(DT, 0.0, 4095.0, Some(1010.0), 60.0).held_back;
        }
        assert!(held);
        assert!(
            (a.pos - 1070.0).abs() < 0.01,
            "no further ahead than allowed: {}",
            a.pos
        );
        a.release(Some(1010.0), 0.0);
        assert!(
            a.pos <= 1014.0 && a.vel <= 40.0,
            "and let go, it asks for nothing more: {}",
            a.pos
        );
    }

    #[test]
    fn a_smooth_path_is_followed_closely_and_joined_without_a_jump() {
        // The path is a swing of 300 counts either side of 2000, once a second; the setpoint starts
        // 400 counts away from where the path is.
        let mut a = Axis::at(1600.0, 20_000.0);
        let path = |t: f32| 2000.0 + 300.0 * (std::f32::consts::TAU * t).sin();
        let speed = |t: f32| 300.0 * std::f32::consts::TAU * (std::f32::consts::TAU * t).cos();
        let mut biggest_step = 0.0f32;
        let mut worst_late = 0.0f32;
        for k in 0..300 {
            let t = k as f32 * DT;
            a.drive = Drive::Follow {
                target: path(t),
                vel: speed(t),
                limit: 2500.0,
            };
            let before = a.vel;
            a.step(DT, 0.0, 4095.0, None, 90.0);
            biggest_step = biggest_step.max((a.vel - before).abs());
            if k > 60 {
                worst_late = worst_late.max((a.pos - path(t)).abs());
            }
        }
        assert!(
            biggest_step <= 500.1,
            "it joins the path on a ramp, not with a jump: {biggest_step}"
        );
        assert!(worst_late < 25.0, "and then stays on it: {worst_late}");
        assert!(a.moving());
    }

    #[test]
    fn joints_leave_and_arrive_together() {
        let v = together(&[1000.0, -500.0, 0.0], 1000.0, 50.0);
        assert_eq!(v, vec![1000.0, 500.0, 50.0]);
    }
}
