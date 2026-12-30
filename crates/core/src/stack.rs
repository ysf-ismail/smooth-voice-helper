//! Alt+Tab in depth: where each window stands, how it gets there, and what is seen of it. No Windows code, so that
//! the compositor, the clicks and the test pictures all count with the same numbers.
use crate::{rect, Rect};

/// How far the two looks reach: so many windows at most are drawn, however many are open.
pub const SHOWN: usize = 7;
/// How long one step takes, in seconds.
pub const STEP: f32 = 0.22;
/// Beside the chosen one, at each side of the cover flow.
const SIDES: isize = 3;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Look {
    /// One behind the other, the chosen one in front.
    Stack,
    /// The chosen one in the middle, the others leaning at both sides.
    Flow,
}

/// The place where the cards stand, in any unit, and counted from its own upper left corner.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stage {
    pub w: f32,
    pub h: f32,
    /// How large the card in front may be.
    pub most: (f32, f32),
}
impl Stage {
    pub fn new(w: f32, h: f32, shape: f32) -> Stage {
        let wide = (w * 0.56).min(h * 0.76 * shape);
        Stage { w, h, most: (wide, wide / shape) }
    }
    /// The same stage in other units.
    pub fn times(self, k: f32) -> Stage {
        Stage { w: self.w * k, h: self.h * k, most: (self.most.0 * k, self.most.1 * k) }
    }
    /// The point all depth runs to, and how far away the eye is.
    pub fn eye(self) -> (f32, f32, f32) {
        (self.w * 0.5, self.h * 0.40, self.w * 2.2)
    }
    /// A window of this size in a card: fitted into the place of the one in front, never stretched, never made larger.
    pub fn card(self, (w, h): (f32, f32)) -> (f32, f32) {
        if w <= 0.0 || h <= 0.0 {
            return self.most;
        }
        let k = (self.most.0 / w).min(self.most.1 / h).min(1.0);
        // A very small window is still something that can be seen and clicked.
        let k = k.max((self.most.1 * 0.34 / h).min(self.most.0 / w));
        (w * k, h * k)
    }
}

/// Everything that can move of one card: its middle, how near it is, how far it is turned (degrees), how much of it is
/// seen, how dark it lies behind the others, and how much of the green rim it has.
pub const X: usize = 0;
pub const Y: usize = 1;
pub const Z: usize = 2;
pub const TURN: usize = 3;
pub const SEEN: usize = 4;
pub const SHADE: usize = 5;
pub const LIT: usize = 6;
pub const PARTS: usize = 7;
pub type Pose = [f32; PARTS];

fn mix(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

/// Where a card belongs that is `d` steps from the chosen one. In the stack 0 is in front and more is further back;
/// below 0 it leaves past the eye. In the cover flow the sign is the side.
pub fn pose(look: Look, d: f32, s: Stage) -> Pose {
    let far = s.eye().2;
    let lit = (1.0 - d.abs()).max(0.0);
    match look {
        Look::Stack => {
            let (x, y) = (s.w * 0.63, s.h * 0.565);
            if d < 0.0 {
                let t = (-d).min(1.0);
                return [x + t * s.w * 0.16, y + t * s.h * 0.07, t * far * 0.08, -4.0, 1.0 - t, 0.0, lit];
            }
            let turn = -mix(4.0, 26.0, d.min(1.0));
            let seen = (SHOWN as f32 - d).clamp(0.0, 1.0);
            [x - d * s.w * 0.074, y - d * s.h * 0.049, -(d.min(1.0) * 0.07 + d * 0.085) * far, turn, seen, (d * 0.11).min(0.55), lit]
        }
        Look::Flow => {
            let (a, side) = (d.abs(), d.signum());
            let t = a.min(1.0);
            let off = t * s.most.0 * 0.46 + (a - 1.0).max(0.0) * s.w * 0.045;
            let z = -(t * 0.30 + (a - 1.0).max(0.0) * 0.08) * far;
            let seen = (SIDES as f32 + 1.0 - a).clamp(0.0, 1.0);
            [s.w * 0.5 + side * off, s.h * 0.52, z, -side * t * 52.0, seen, t * 0.14 + (a - 1.0).max(0.0) * 0.09, lit]
        }
    }
}

/// Which windows are drawn and how far each is from the chosen one, in the order of the list.
pub fn visible(look: Look, n: usize, chosen: usize) -> Vec<(usize, isize)> {
    let n = n as isize;
    (0..n)
        .filter_map(|i| {
            let d = match look {
                Look::Stack => Some((i - chosen as isize).rem_euclid(n)).filter(|d| *d < SHOWN as isize),
                // Around the chosen one in both directions, as if the ends of the list met.
                Look::Flow => Some((i - chosen as isize + (n - 1) / 2).rem_euclid(n) - (n - 1) / 2).filter(|d| d.abs() <= SIDES),
            };
            d.map(|d| (i as usize, d))
        })
        .collect()
}

/// A movement from where something is, at the speed it has, to where it is to be. It never goes beyond.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Glide {
    pub to: f32,
    pub since: f64,
    pub time: f32,
    /// The cubic of the seconds since then: at rest all but the first are zero.
    pub k: [f32; 4],
}
impl Glide {
    pub fn still(v: f32) -> Glide {
        Glide { to: v, since: 0.0, time: 0.0, k: [v, 0.0, 0.0, 0.0] }
    }
    fn spent(&self, now: f64) -> f32 {
        ((now - self.since).max(0.0) as f32).min(self.time)
    }
    pub fn at(&self, now: f64) -> f32 {
        if self.spent(now) >= self.time {
            return self.to;
        }
        let t = self.spent(now);
        self.k[0] + t * (self.k[1] + t * (self.k[2] + t * self.k[3]))
    }
    pub fn speed(&self, now: f64) -> f32 {
        let t = self.spent(now);
        if t >= self.time {
            return 0.0;
        }
        self.k[1] + t * (2.0 * self.k[2] + 3.0 * t * self.k[3])
    }
    pub fn moving(&self, now: f64) -> bool {
        self.spent(now) < self.time
    }
    /// Turn to another place, without a jump in place or speed. `time` 0: there at once.
    pub fn toward(&self, to: f32, now: f64, time: f32) -> Glide {
        let from = self.at(now);
        let d = to - from;
        if time <= 0.0 || d.abs() < 1e-4 {
            return Glide { since: now, ..Glide::still(to) };
        }
        // From rest it sets off briskly; on the way it keeps its speed, as far as that cannot carry it too far.
        let v = if self.moving(now) { self.speed(now) * d.signum() } else { 1.6 * d.abs() / time };
        let v = v.clamp(0.0, 3.0 * d.abs() / time) * d.signum();
        let k = [from, v, 3.0 * d / (time * time) - 2.0 * v / time, -2.0 * d / (time * time * time) + v / (time * time)];
        Glide { to, since: now, time, k }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Card {
    /// Its own number: a window can be there twice for a moment, leaving at one end and coming in at the other.
    pub serial: u64,
    pub window: isize,
    /// How many steps from the chosen one it is going to be.
    pub depth: f32,
    /// Only on its way out.
    pub going: bool,
    pub glide: [Glide; PARTS],
}
impl Card {
    pub fn pose(&self, now: f64) -> Pose {
        std::array::from_fn(|i| self.glide[i].at(now))
    }
    fn toward(&mut self, p: Pose, now: f64, time: f32) {
        self.glide = std::array::from_fn(|i| if self.glide[i].to == p[i] { self.glide[i] } else { self.glide[i].toward(p[i], now, time) });
    }
    fn over(&self, now: f64) -> bool {
        self.going && self.glide.iter().all(|g| !g.moving(now))
    }
}

/// The cards of one Alt+Tab, from its first picture to its last.
#[derive(Clone, Debug, Default)]
pub struct Deck {
    pub cards: Vec<Card>,
    order: Vec<isize>,
    chosen: usize,
    look: Option<(Look, Stage)>,
    serial: u64,
}

impl Deck {
    /// The list and the chosen one of it, as they are now.
    pub fn set(&mut self, look: Look, stage: Stage, order: &[isize], chosen: usize, now: f64) {
        if self.look != Some((look, stage)) {
            self.cards.clear();
            self.order.clear();
        }
        let first = self.cards.is_empty();
        let n = order.len() as isize;
        // How many steps were made, the short way round. A list that changed made none.
        let step = if self.order == order && n > 0 {
            let s = (chosen as isize - self.chosen as isize).rem_euclid(n);
            if s * 2 > n {
                s - n
            } else {
                s
            }
        } else {
            0
        };
        (self.look, self.order, self.chosen) = (Some((look, stage)), order.to_vec(), chosen);
        self.cards.retain(|c| !c.over(now));
        let wanted = visible(look, order.len(), chosen);
        let mut kept = vec![false; self.cards.len()];
        let mut new = vec![];
        for (i, d) in wanted {
            let (window, d) = (order[i], d as f32);
            let found = self.cards.iter().position(|c| !c.going && c.window == window);
            // One that would have to cross to the other end leaves where it is and comes in there.
            let stays = found.filter(|at| (d - (self.cards[*at].depth - step as f32)).abs() < 0.5 || step == 0);
            match stays {
                Some(at) => {
                    kept[at] = true;
                    let c = &mut self.cards[at];
                    c.depth = d;
                    c.toward(pose(look, d, stage), now, STEP);
                }
                None => {
                    self.serial += 1;
                    // At first they close up into their places; later they come from where the step brings them.
                    let from = if first { d + d.signum() * 0.6 + if d == 0.0 { 0.35 } else { 0.0 } } else { d + step as f32 };
                    let mut p = pose(look, from, stage);
                    p[SEEN] = 0.0;
                    let mut c = Card { serial: self.serial, window, depth: d, going: false, glide: std::array::from_fn(|i| Glide::still(p[i])) };
                    c.toward(pose(look, d, stage), now, STEP);
                    new.push(c);
                }
            }
        }
        for (at, c) in self.cards.iter_mut().enumerate() {
            if !kept[at] && !c.going {
                c.going = true;
                c.depth -= step as f32;
                let mut p = pose(look, c.depth, stage);
                p[SEEN] = 0.0;
                p[LIT] = 0.0;
                c.toward(p, now, STEP);
            }
        }
        self.cards.extend(new);
        // Keys held down do not pile them up.
        let gone = self.cards.iter().filter(|c| c.going).count().saturating_sub(4);
        let mut left = gone;
        self.cards.retain(|c| !(c.going && left > 0 && { left -= 1; true }));
        self.order_them();
    }
    /// The one that is drawn first is the furthest away.
    fn order_them(&mut self) {
        let flow = self.look.is_some_and(|l| l.0 == Look::Flow);
        let near = |c: &Card| if flow { c.depth.abs() } else { c.depth };
        self.cards.sort_by(|a, b| near(b).total_cmp(&near(a)).then(b.going.cmp(&a.going)));
    }
    pub fn clear(&mut self) {
        *self = Deck { serial: self.serial, ..Default::default() };
    }
}

/// Four rows of four, as Direct2D and the compositor count: a point is a row on the left.
pub type Matrix = [[f32; 4]; 4];

fn times(a: Matrix, b: Matrix) -> Matrix {
    std::array::from_fn(|r| std::array::from_fn(|c| (0..4).map(|i| a[r][i] * b[i][c]).sum()))
}

/// What brings a card of this size from its own corner (0, 0) to where the pose has it on the stage.
pub fn matrix(s: Stage, card: (f32, f32), p: &Pose) -> Matrix {
    let (ex, ey, far) = s.eye();
    let one = |x: f32, y: f32, z: f32| -> Matrix { [[1.0, 0.0, 0.0, 0.0], [0.0, 1.0, 0.0, 0.0], [0.0, 0.0, 1.0, 0.0], [x, y, z, 1.0]] };
    let (sin, cos) = p[TURN].to_radians().sin_cos();
    let turn = [[cos, 0.0, -sin, 0.0], [0.0, 1.0, 0.0, 0.0], [sin, 0.0, cos, 0.0], [0.0, 0.0, 0.0, 1.0]];
    let m = times(times(one(-card.0 / 2.0, -card.1 / 2.0, 0.0), turn), one(p[X] - ex, p[Y] - ey, p[Z]));
    times(m, lens(ex, ey, far))
}

/// What is near looks large: the last step, seen from `far` away towards the point (x, y).
pub fn lens(x: f32, y: f32, far: f32) -> Matrix {
    let near = [[1.0, 0.0, 0.0, 0.0], [0.0, 1.0, 0.0, 0.0], [0.0, 0.0, 0.0, -1.0 / far], [0.0, 0.0, 0.0, 1.0]];
    times(near, [[1.0, 0.0, 0.0, 0.0], [0.0, 1.0, 0.0, 0.0], [0.0, 0.0, 1.0, 0.0], [x, y, 0.0, 1.0]])
}

/// Where a point of the card is seen.
pub fn project(m: &Matrix, x: f32, y: f32) -> (f32, f32) {
    let v = |c: usize| x * m[0][c] + y * m[1][c] + m[3][c];
    (v(0) / v(3), v(1) / v(3))
}

/// The smallest rectangle around what is seen of a card: what takes a click on it.
pub fn seen_at(s: Stage, card: (f32, f32), p: &Pose) -> Rect {
    let m = matrix(s, card, p);
    let at = [(0.0, 0.0), (card.0, 0.0), (0.0, card.1), card].map(|c| project(&m, c.0, c.1));
    let (x0, x1) = at.iter().fold((f32::MAX, f32::MIN), |a, p| (a.0.min(p.0), a.1.max(p.0)));
    let (y0, y1) = at.iter().fold((f32::MAX, f32::MIN), |a, p| (a.0.min(p.1), a.1.max(p.1)));
    rect(x0, y0, x1 - x0, y1 - y0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stage(w: f32, h: f32) -> Stage {
        Stage::new(w, h, 16.0 / 9.0)
    }
    fn windows(n: usize) -> Vec<isize> {
        (1..=n as isize).collect()
    }
    fn settled(look: Look, n: usize, chosen: usize) -> Deck {
        let mut d = Deck::default();
        d.set(look, stage(1400.0, 700.0), &windows(n), chosen, 0.0);
        d.set(look, stage(1400.0, 700.0), &windows(n), chosen, 10.0);
        d
    }

    #[test]
    fn only_the_nearest_are_drawn() {
        for look in [Look::Stack, Look::Flow] {
            for n in 1..=60 {
                for chosen in [0, n / 2, n - 1] {
                    let v = visible(look, n, chosen);
                    assert_eq!(v.len(), n.min(SHOWN), "{look:?}, {chosen} of {n}");
                    assert!(v.contains(&(chosen, 0)), "{look:?}, {chosen} of {n}: {v:?}");
                }
            }
        }
        // Behind the chosen one the next, and the list goes round.
        assert_eq!(visible(Look::Stack, 4, 2), [(0, 2), (1, 3), (2, 0), (3, 1)]);
        assert_eq!(visible(Look::Flow, 5, 0), [(0, 0), (1, 1), (2, 2), (3, -2), (4, -1)]);
        assert!(visible(Look::Stack, 0, 0).is_empty());
    }

    #[test]
    fn whatever_is_drawn_stays_on_the_stage() {
        for look in [Look::Stack, Look::Flow] {
            for (w, h) in [(1500.0, 780.0), (1134.0, 500.0), (860.0, 1300.0), (2100.0, 1000.0)] {
                let s = stage(w, h);
                for shape in [(1920.0, 1080.0), (900.0, 1000.0), (2400.0, 600.0), (300.0, 200.0)] {
                    for d in -(SIDES)..SHOWN as isize {
                        if (look == Look::Stack && d < 0) || (look == Look::Flow && d > SIDES) {
                            continue;
                        }
                        let r = seen_at(s, s.card(shape), &pose(look, d as f32, s));
                        assert!(r.x >= -0.5 && r.y >= -0.5 && r.right() <= s.w + 0.5 && r.bottom() <= s.h + 0.5, "{look:?} {d} {shape:?} on {w}x{h}: {r:?}");
                    }
                }
            }
        }
    }

    #[test]
    fn the_chosen_one_is_in_front_large_and_nearly_straight() {
        let s = stage(1400.0, 700.0);
        for look in [Look::Stack, Look::Flow] {
            let card = s.card((1920.0, 1080.0));
            let front = seen_at(s, card, &pose(look, 0.0, s));
            assert!(front.w > s.w * 0.45 && pose(look, 0.0, s)[TURN].abs() <= 5.0 && pose(look, 0.0, s)[SHADE] == 0.0);
            for d in 1..=3 {
                let behind = seen_at(s, card, &pose(look, d as f32, s));
                assert!(behind.h < front.h * 0.95 && pose(look, d as f32, s)[TURN].abs() > 20.0, "{look:?} {d}");
            }
        }
    }

    #[test]
    fn a_window_keeps_its_shape_and_is_not_made_larger_without_need() {
        let s = stage(1400.0, 700.0);
        for shape in [(1920.0, 1080.0), (900.0, 1000.0), (2400.0, 600.0), (40.0, 30.0)] {
            let c = s.card(shape);
            assert!((c.0 / c.1 - shape.0 / shape.1).abs() < 0.01 && c.0 <= s.most.0 + 0.1 && c.1 <= s.most.1 + 0.1, "{shape:?}: {c:?}");
        }
        assert_eq!(s.card((300.0, 200.0)), (300.0, 200.0));
        assert_eq!(s.card((0.0, 0.0)), s.most);
    }

    #[test]
    fn a_tab_brings_the_next_one_forward_and_the_front_one_leaves() {
        let mut d = settled(Look::Stack, 4, 0);
        let s = stage(1400.0, 700.0);
        d.set(Look::Stack, s, &windows(4), 1, 20.0);
        let of = |d: &Deck, w: isize| d.cards.iter().filter(|c| c.window == w).map(|c| (c.depth, c.going)).collect::<Vec<_>>();
        assert_eq!(of(&d, 2), [(0.0, false)]);
        assert_eq!(of(&d, 3), [(1.0, false)]);
        // The old front goes on past the eye, and comes in again at the back.
        assert_eq!(of(&d, 1), [(3.0, false), (-1.0, true)]);
        assert_eq!(d.cards.last().map(|c| (c.window, c.going)), Some((1, true)), "it is drawn over the others");
        let back = d.cards.iter().find(|c| c.window == 1 && !c.going).unwrap();
        assert_eq!(back.pose(20.0)[SEEN], 0.0);
        // Shift+Tab: the other way round, and the last one comes in from the front.
        let mut d = settled(Look::Stack, 4, 0);
        d.set(Look::Stack, s, &windows(4), 3, 20.0);
        assert_eq!(of(&d, 4), [(4.0, true), (0.0, false)]);
        assert_eq!(of(&d, 1), [(1.0, false)]);
    }

    #[test]
    fn a_held_key_stays_smooth_and_does_not_pile_up_cards() {
        for look in [Look::Stack, Look::Flow] {
            let s = stage(1400.0, 700.0);
            let mut d = settled(look, 30, 0);
            for i in 1..200 {
                let now = 20.0 + i as f64 * 0.033;
                let before: Vec<_> = d.cards.iter().filter(|c| !c.going).map(|c| (c.serial, c.pose(now))).collect();
                d.set(look, s, &windows(30), i % 30, now);
                assert!(d.cards.len() <= SHOWN + 4, "{look:?}: {} cards", d.cards.len());
                for (serial, was) in before {
                    if let Some(c) = d.cards.iter().find(|c| c.serial == serial) {
                        for (a, b) in was.iter().zip(c.pose(now)) {
                            assert!((a - b).abs() < 0.05, "a jump: {a} to {b}");
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn a_movement_arrives_on_time_and_never_beyond() {
        let g = Glide::still(0.0).toward(100.0, 1.0, STEP);
        assert_eq!((g.at(1.0), g.at(1.0 + STEP as f64), g.at(5.0)), (0.0, 100.0, 100.0));
        let mut last = 0.0;
        for i in 0..=22 {
            let v = g.at(1.0 + i as f64 * 0.01);
            assert!(v >= last - 0.001 && v <= 100.001, "{v}");
            last = v;
        }
        // Turned back in the middle: from where it is.
        let back = g.toward(0.0, 1.1, STEP);
        assert!((back.at(1.1) - g.at(1.1)).abs() < 0.01 && back.at(2.0) == 0.0);
        // Sent on in the middle: with the speed it has.
        let on = g.toward(200.0, 1.05, STEP);
        assert!((on.speed(1.05) - g.speed(1.05)).abs() < 1.0);
        assert_eq!(Glide::still(3.0).toward(9.0, 2.0, 0.0).at(2.0), 9.0);
    }

    #[test]
    fn typing_changes_the_list_without_a_step() {
        let s = stage(1400.0, 700.0);
        let mut d = settled(Look::Stack, 5, 2);
        d.set(Look::Stack, s, &[2, 5], 0, 20.0);
        let live: Vec<_> = d.cards.iter().filter(|c| !c.going).map(|c| (c.window, c.depth)).collect();
        assert_eq!(live, [(5, 1.0), (2, 0.0)]);
        d.set(Look::Stack, s, &[], 0, 30.0);
        assert!(d.cards.iter().all(|c| c.going));
        d.set(Look::Stack, s, &[], 0, 31.0);
        assert!(d.cards.is_empty());
    }
}
