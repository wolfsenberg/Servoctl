//! Where each servo is shown on the screen, frame by frame.
//!
//! The control loop reads the servos a hundred times a second; the window draws when it can,
//! thirty to sixty times a second, never in step with the readings. Shown as the last reading
//! that came in, a joint on the move jumps by one reading in one frame and by three in the next:
//! it judders, however smoothly the arm itself moves. So what is shown is the joint as it was
//! `SHOWN_LATE` before the frame, found between the two real readings either side of that
//! moment. Nothing is guessed (it is always between two readings the servo gave), nothing has to
//! be taken back, and it moves on the screen as evenly as the arm moves.
//!
//! The picture of the arm (`scene.rs`) is drawn at the same moment, so the cards and the picture
//! always show the same pose.

use std::collections::VecDeque;
use std::time::{Duration, Instant};

/// How far behind the moment of the frame the joints are shown: two of the control loop's ticks
/// and a half, so a frame always falls between two readings already in hand.
pub const SHOWN_LATE: Duration = Duration::from_millis(25);
/// How many readings are kept (an eighth of a second of them).
const KEPT: usize = 12;
/// A gap between two readings longer than this is a stall, not a motion: nothing slides over it.
const STALL_S: f32 = 0.1;
/// A reading this far from the one before is a servo read afresh (or off the end of its scale
/// and back), not one that moved: it is shown as it is.
const LEAP: f32 = 300.0;

struct Sample {
    when: Instant,
    positions: Vec<(u8, i32)>,
}

#[derive(Default)]
pub struct Glide {
    samples: VecDeque<Sample>,
}

impl Glide {
    /// The readings given out at `when` (the control loop's own stamp). The same stamp twice is
    /// one reading; no stamp at all (not connected) forgets everything.
    pub fn take_in(&mut self, when: Option<Instant>, positions: impl Iterator<Item = (u8, i32)>) {
        let Some(when) = when else {
            self.samples.clear();
            return;
        };
        match self.samples.back() {
            Some(last) if last.when == when => return,
            // (A stamp from before the last: the loop was started again. Start again with it.)
            Some(last) if last.when > when => self.samples.clear(),
            _ => {}
        }
        self.samples.push_back(Sample {
            when,
            positions: positions.collect(),
        });
        while self.samples.len() > KEPT {
            self.samples.pop_front();
        }
    }

    /// Where servo `id` is shown at the moment `now` (counts): as it was `SHOWN_LATE` before,
    /// between the readings either side; the last reading when the readings have stopped.
    pub fn at(&self, id: u8, now: Instant) -> Option<f32> {
        let of = |s: &Sample| s.positions.iter().find(|p| p.0 == id).map(|p| p.1 as f32);
        let last = self.samples.back()?;
        let Some(shown) = now.checked_sub(SHOWN_LATE) else {
            return of(last);
        };
        if shown >= last.when || self.samples.len() < 2 {
            return of(last);
        }
        let first = self.samples.front()?;
        if shown <= first.when {
            return of(first);
        }
        let k = self
            .samples
            .iter()
            .position(|s| s.when > shown)
            .unwrap_or(self.samples.len() - 1)
            .max(1);
        let (a, b) = (&self.samples[k - 1], &self.samples[k]);
        let step = b.when.duration_since(a.when).as_secs_f32();
        let f = if step > 1e-6 {
            (shown.duration_since(a.when).as_secs_f32() / step).clamp(0.0, 1.0)
        } else {
            1.0
        };
        let (was, is) = (of(a), of(b));
        match (was, is) {
            (Some(was), Some(is)) if step <= STALL_S && (is - was).abs() < LEAP => {
                Some(was + (is - was) * f)
            }
            (Some(was), Some(is)) => Some(if f < 0.5 { was } else { is }),
            (None, is) => is,
            (was, None) => was,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A joint turning at an even speed, read by a loop that does not keep perfect time (its
    /// ticks come 6 to 14 ms apart), and drawn by a window that draws every 16.7 ms: how far the
    /// joint moves on the screen from one frame to the next, shown as its last reading and as
    /// `Glide` shows it.
    fn frames(glided: bool) -> Vec<f32> {
        let start = Instant::now();
        let speed = 600.0; // counts a second: about 53 °/s
        let mut glide = Glide::default();
        let mut readings: Vec<(Duration, i32)> = Vec::new();
        let mut t = Duration::ZERO;
        let mut seed = 7u32;
        while t < Duration::from_secs(3) {
            readings.push((t, (speed * t.as_secs_f32()).round() as i32));
            seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12_345);
            t += Duration::from_micros(6_000 + (seed >> 8) as u64 % 8_000);
        }
        let mut shown = Vec::new();
        let mut next = 0;
        let frame = Duration::from_micros(16_667);
        let mut now = frame * 6;
        while now < Duration::from_millis(2_900) {
            while next < readings.len() && readings[next].0 <= now {
                glide.take_in(Some(start + readings[next].0), [(1u8, readings[next].1)].into_iter());
                next += 1;
            }
            shown.push(if glided {
                glide.at(1, start + now).unwrap()
            } else {
                readings[next - 1].1 as f32
            });
            now += frame;
        }
        shown.windows(2).map(|w| w[1] - w[0]).collect()
    }

    fn spread(steps: &[f32]) -> f32 {
        let mean = steps.iter().sum::<f32>() / steps.len() as f32;
        (steps.iter().map(|s| (s - mean).powi(2)).sum::<f32>() / steps.len() as f32).sqrt()
    }

    #[test]
    fn a_joint_turning_evenly_moves_evenly_on_the_screen() {
        let raw = frames(false);
        let glided = frames(true);
        let even = 600.0 / 60.0;
        // As read: some frames a step of 4 counts, some of 16 (the arm judders on the screen).
        let raw_spread = spread(&raw);
        let glided_spread = spread(&glided);
        assert!(raw_spread > 2.0, "{raw_spread}");
        // As shown: every frame within a count of the even step, and never backwards.
        assert!(glided_spread < 0.6, "{glided_spread} (as read: {raw_spread})");
        assert!(glided.iter().all(|s| *s > 0.0 && (s - even).abs() < 1.5), "{glided:?}");
    }

    #[test]
    fn what_is_shown_is_always_between_two_real_readings() {
        let start = Instant::now();
        let mut glide = Glide::default();
        let readings = [(0u64, 100), (10, 140), (20, 120), (31, 180), (40, 175)];
        for (ms, at) in readings {
            glide.take_in(Some(start + Duration::from_millis(ms)), [(3u8, at)].into_iter());
        }
        for ms in 0..80 {
            let shown = glide.at(3, start + Duration::from_millis(ms)).unwrap();
            assert!((100.0..=180.0).contains(&shown), "{ms} ms: {shown}");
            let late = ms.saturating_sub(25);
            let around = readings.windows(2).find(|w| w[0].0 <= late && late <= w[1].0);
            if let Some(w) = around {
                let (lo, hi) = (w[0].1.min(w[1].1) as f32, w[0].1.max(w[1].1) as f32);
                assert!((lo..=hi).contains(&shown), "{ms} ms: {shown} not in {lo}..{hi}");
            }
        }
        // Once the readings stop, the last is shown as it is.
        assert_eq!(glide.at(3, start + Duration::from_secs(2)), Some(175.0));
    }

    #[test]
    fn a_stall_or_a_leap_is_not_slid_over() {
        let start = Instant::now();
        let mut glide = Glide::default();
        glide.take_in(Some(start), [(1u8, 100)].into_iter());
        glide.take_in(Some(start + Duration::from_millis(400)), [(1u8, 900)].into_iter());
        let mid = glide.at(1, start + Duration::from_millis(200 + 25)).unwrap();
        assert!(mid == 100.0 || mid == 900.0, "{mid}");
        let mut glide = Glide::default();
        glide.take_in(Some(start), [(1u8, 10)].into_iter());
        glide.take_in(Some(start + Duration::from_millis(10)), [(1u8, 4000)].into_iter());
        let mid = glide.at(1, start + Duration::from_millis(5 + 25)).unwrap();
        assert!(mid == 10.0 || mid == 4000.0, "{mid}");
        // Not connected: nothing to show.
        glide.take_in(None, std::iter::empty());
        assert_eq!(glide.at(1, start), None);
    }
}
