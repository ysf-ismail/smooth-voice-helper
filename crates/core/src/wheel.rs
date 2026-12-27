//! What turning the wheel over the bar comes to: how much louder, and how many windows further.
use std::collections::VecDeque;
use std::time::{Duration, Instant};

/// One notch, as Windows counts. A touchpad and a fine wheel send many smaller parts instead.
const NOTCH: i32 = 120;
/// Half a notch is one step of the volume.
const STEP: i32 = NOTCH / 2;
/// Whole notches that follow each other so closely are turned quickly, and from this one on they count for more.
const QUICK: Duration = Duration::from_millis(120);
const THIRD: i32 = 3;
/// So many steps more for each of them. Louder goes slower than quieter, because of the ears.
const UP: i32 = 2;
const DOWN: i32 = 4;
/// Whole notches never change more than this within that time.
const MOST: i32 = 20;
const HALF: Duration = Duration::from_millis(500);
/// A touchpad can send exactly one notch too. So long after a smaller part it is still a touchpad.
const FINE: Duration = Duration::from_secs(1);

/// The wheel over the sound.
#[derive(Default)]
pub struct Loud {
    /// Parts of a step not used yet.
    part: i32,
    /// Whole notches in a row, quickly and in one direction. Below zero they go down.
    run: i32,
    last: Option<Instant>,
    /// When a part of a notch came last.
    fine: Option<Instant>,
    /// What whole notches have changed lately.
    lately: VecDeque<(Instant, i32)>,
}
impl Loud {
    /// By how many steps the volume changes now.
    pub fn turn(&mut self, delta: i32, now: Instant) -> i32 {
        self.part += delta;
        let plain = self.part / STEP;
        self.part -= plain * STEP;
        let since = |t: Option<Instant>| t.map(|t| now.saturating_duration_since(t));
        if delta % NOTCH != 0 || since(self.fine).is_some_and(|t| t < FINE) {
            (self.fine, self.run) = (Some(now), 0);
            return plain;
        }
        let way = delta.signum();
        if self.run.signum() != way || since(self.last).is_none_or(|t| t > QUICK) {
            self.run = 0;
        }
        // Several notches can come as one.
        let n = delta.abs() / NOTCH;
        (self.run, self.last) = (self.run + way * n, Some(now));
        let quick = (self.run.abs() - THIRD + 1).clamp(0, n);
        let step = plain.abs() + quick * if way > 0 { UP } else { DOWN };
        self.lately.retain(|l| now.saturating_duration_since(l.0) < HALF);
        let done: i32 = self.lately.iter().map(|l| l.1).sum();
        let step = way * step.min((MOST - way * done).max(0));
        if step != 0 {
            self.lately.push_back((now, step));
        }
        step
    }
}

/// Between two windows there is at least so much time, or one that is slow to come is passed over unseen.
const APART: Duration = Duration::from_millis(180);
/// What is left of an earlier movement is forgotten after this.
const PAUSE: Duration = Duration::from_millis(400);

/// The wheel over a program.
#[derive(Default)]
pub struct Leaf {
    part: i32,
    heard: Option<Instant>,
    last: Option<Instant>,
}
impl Leaf {
    /// One window further (1), one back (-1), or none. A notch towards the hand goes further, as in a list.
    pub fn turn(&mut self, delta: i32, now: Instant) -> i32 {
        let within = |t: Option<Instant>, d: Duration| t.is_some_and(|t| now.saturating_duration_since(t) < d);
        if !within(self.heard, PAUSE) || self.part.signum() == -delta.signum() {
            self.part = 0;
        }
        (self.heard, self.part) = (Some(now), self.part + delta);
        if self.part.abs() < NOTCH {
            return 0;
        }
        let way = -self.part.signum();
        self.part = 0;
        // Those that come too soon are lost. A wheel that has stopped must not go on changing windows.
        if within(self.last, APART) {
            return 0;
        }
        self.last = Some(now);
        way
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn at(ms: u64) -> Duration {
        Duration::from_millis(ms)
    }
    /// What each of these comes to. The first number is the time in milliseconds.
    fn loud(all: &[(u64, i32)]) -> Vec<i32> {
        let (mut l, t) = (Loud::default(), Instant::now());
        all.iter().map(|(ms, d)| l.turn(*d, t + at(*ms))).collect()
    }
    fn every(gap: u64, n: u64, delta: i32) -> Vec<(u64, i32)> {
        (0..n).map(|i| (i * gap, delta)).collect()
    }
    /// How it was before there were bigger steps.
    fn plain(all: &[(u64, i32)]) -> Vec<i32> {
        let mut part = 0;
        all.iter()
            .map(|(_, d)| {
                part += d;
                let n = part / 60;
                part -= n * 60;
                n
            })
            .collect()
    }
    /// Two fingers on a touchpad: slowly, then a push that runs out by itself, then back. Some parts are as big as a notch.
    const FINGERS: [(u64, i32); 44] = [
        (0, 1), (9, 3), (17, 4), (25, 8), (34, 11), (42, 15), (50, 14), (59, 9), (67, 4), (75, 1),
        (620, 6), (628, 22), (637, 51), (645, 88), (653, 120), (662, 120), (670, 120), (678, 120), (687, 131), (695, 120), (703, 240), (712, 120), (720, 97), (728, 81),
        (737, 66), (745, 53), (753, 40), (762, 29), (770, 18), (778, 9), (787, 4), (795, 2), (803, 1),
        (1400, -5), (1408, -31), (1417, -77), (1425, -120), (1433, -120), (1442, -120), (1450, -120), (1458, -120), (1467, -64), (1475, -20), (1483, -3),
    ];
    #[test]
    fn a_touchpad_stays_exactly_as_it_was() {
        assert_eq!(loud(&FINGERS), plain(&FINGERS));
        // Any mixture of parts, as long as the first one is not a whole notch.
        let mut dice = 7u32;
        let mut roll = |n: u32| {
            dice = dice.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (dice >> 8) % n
        };
        for _ in 0..300 {
            let mut ms = 0;
            let mut all = vec![(0, 7)];
            for _ in 0..80 {
                ms += u64::from(roll(900));
                all.push((ms, if roll(2) == 0 { 120 } else { roll(400) as i32 } * if roll(2) == 0 { 1 } else { -1 }));
            }
            assert_eq!(loud(&all), plain(&all), "{all:?}");
        }
    }
    #[test]
    fn a_wheel_that_is_turned_slowly_stays_as_it_was() {
        for d in [120, -120] {
            let all = every(150, 12, d);
            assert_eq!(loud(&all), plain(&all));
        }
        // Two quick ones are nothing special yet, nor is one there and one back.
        assert_eq!(loud(&every(30, 2, 120)), [2, 2]);
        assert_eq!(loud(&[(0, 120), (30, 120), (60, -120), (90, -120), (120, 120), (150, 120)]), [2, 2, -2, -2, 2, 2]);
    }
    #[test]
    fn from_the_third_notch_on_it_goes_faster_and_faster_down_than_up() {
        assert_eq!(loud(&every(100, 4, 120)), [2, 2, 4, 4]);
        assert_eq!(loud(&every(100, 4, -120)), [-2, -2, -6, -6]);
        // Two notches in one message are two notches.
        assert_eq!(loud(&every(100, 2, 240)), [4, 8]);
        // A rest begins it anew.
        assert_eq!(loud(&[(0, 120), (100, 120), (200, 120), (900, 120), (1000, 120), (1100, 120)]), [2, 2, 4, 2, 2, 4]);
    }
    #[test]
    fn never_more_than_twenty_in_half_a_second() {
        for (gap, d) in [(5, 120), (5, -120), (40, 120), (40, -120), (90, -120), (30, 360), (1, -1200)] {
            let all = every(gap, 400, d);
            let steps = loud(&all);
            for (i, a) in all.iter().enumerate() {
                let sum: i32 = all[i..].iter().zip(&steps[i..]).take_while(|b| b.0 .0 < a.0 + 500).map(|b| b.1).sum();
                assert!(sum.abs() <= 20, "{gap} {d}: {sum}");
            }
            assert!(steps.iter().all(|s| s * d >= 0));
        }
        assert_eq!(loud(&every(40, 6, 120)).iter().sum::<i32>(), 20);
        // Too loud: the way back is open at once.
        let mut all = every(20, 20, 120);
        all.push((400, -120));
        assert_eq!(loud(&all).pop(), Some(-2));
    }

    fn leaf(all: &[(u64, i32)]) -> Vec<i32> {
        let (mut l, t) = (Leaf::default(), Instant::now());
        all.iter().map(|(ms, d)| l.turn(*d, t + at(*ms))).collect()
    }
    #[test]
    fn one_window_for_each_notch_and_not_too_soon() {
        assert_eq!(leaf(&[(0, -120), (300, -120), (600, 120)]), [1, 1, -1]);
        // At 90 and 270 it was too soon. What was too soon does not come later.
        assert_eq!(leaf(&[(0, -120), (90, -120), (180, -120), (270, -120), (360, -120), (2000, 0)]), [1, 0, 1, 0, 1, 0]);
        assert_eq!(leaf(&[(0, -360)]), [1], "one message, one window");
    }
    #[test]
    fn small_parts_make_a_notch_together() {
        assert_eq!(leaf(&[(0, -50), (10, -50), (20, -50), (30, -50)]), [0, 0, 1, 0]);
        // The rest of an earlier movement, and one the other way, do not count.
        assert_eq!(leaf(&[(0, -100), (500, -100)]), [0, 0]);
        assert_eq!(leaf(&[(0, -100), (10, 100), (20, 20)]), [0, 0, -1]);
        // A long swipe goes through the windows no faster than a wheel.
        let all: Vec<_> = every(10, 100, -40);
        assert_eq!(leaf(&all).iter().sum::<i32>(), 6);
    }
}
