//! Parts of the screen, and what can be done with windows. Only arithmetic: `platform::wins` and `platform::shot` do it.

/// What is to be in a picture of the screen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Area {
    /// Windows asks for it: `ms-screenclip:`. The only one that `platform::shot::take` never gets.
    Choose,
    /// The whole monitor with the mouse.
    All,
    /// The window in front.
    Window,
    /// A corner is a third of the width and 40 % of the height.
    TopLeft,
    TopRight,
    BottomLeft,
    BottomRight,
    /// These four are halves.
    Left,
    Right,
    Top,
    Bottom,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Left,
    Right,
}
/// A name in it is, in a `Deed`, what was said: "chrome". The row (`search::step`) finds out which program is meant, and in
/// the `Act` that comes of it the name is the id of that app, as in `State::owner`.
#[derive(Clone, Debug, PartialEq)]
pub enum Move {
    Front(String),
    Minimize(String),
    MinimizeAll,
    Maximize(String),
    Half(String, Side),
    /// The first goes to the left, the second to the right, both on the monitor of the first.
    Beside(String, String),
    /// The desktop, as Win+D shows it.
    Desktop,
    /// What the last order moved goes back to where it was.
    Back,
}

/// A place on the desktop, in whole pixels. A monitor to the left of the main one, or above it, has negative ones.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Spot {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}
impl Spot {
    pub const fn new(x: i32, y: i32, w: i32, h: i32) -> Self {
        Spot { x, y, w, h }
    }
    /// From the corners, as Windows gives it.
    pub const fn corners(l: i32, t: i32, r: i32, b: i32) -> Self {
        Spot { x: l, y: t, w: r - l, h: b - t }
    }
    pub const fn right(self) -> i32 {
        self.x + self.w
    }
    pub const fn bottom(self) -> i32 {
        self.y + self.h
    }
    /// The same place, but for a pixel that was lost in rounding.
    pub fn near(self, o: Spot) -> bool {
        [self.x - o.x, self.y - o.y, self.w - o.w, self.h - o.h].iter().all(|d| d.abs() <= 1)
    }
}

/// The part of a monitor that belongs into the picture. `Choose` and `Window` are not decided here and give all of it.
pub fn part(a: Area, m: Spot) -> Spot {
    // Rounded up, so that two halves leave nothing out and nothing small becomes nothing.
    let up = |v: i32, n: i32, d: i32| (v * n + d - 1) / d;
    let (w, h) = match a {
        Area::Choose | Area::All | Area::Window => (m.w, m.h),
        Area::TopLeft | Area::TopRight | Area::BottomLeft | Area::BottomRight => (up(m.w, 1, 3), up(m.h, 2, 5)),
        Area::Left | Area::Right => (up(m.w, 1, 2), m.h),
        Area::Top | Area::Bottom => (m.w, up(m.h, 1, 2)),
    };
    let x = if matches!(a, Area::TopRight | Area::BottomRight | Area::Right) { m.right() - w } else { m.x };
    let y = if matches!(a, Area::BottomLeft | Area::BottomRight | Area::Bottom) { m.bottom() - h } else { m.y };
    Spot { x, y, w, h }
}
/// What of `s` lies in `m`: a window may reach over the edge of the screen, where there are no pixels.
pub fn clip(s: Spot, m: Spot) -> Option<Spot> {
    let c = Spot::corners(s.x.max(m.x), s.y.max(m.y), s.right().min(m.right()), s.bottom().min(m.bottom()));
    (c.w > 0 && c.h > 0).then_some(c)
}

/// The half of what a monitor has left for windows. The left one gets the odd pixel.
pub fn half(work: Spot, side: Side) -> Spot {
    beside(work, 0, 0)[side as usize]
}
/// Two windows side by side. `l` and `r` are how wide they are after they were asked for a half: one that cannot be that
/// narrow keeps what it needs and the other one gets the rest. If neither can, both keep to their own edge and overlap.
pub fn beside(work: Spot, l: i32, r: i32) -> [Spot; 2] {
    let w = (work.w + 1) / 2;
    // The rounding of borders is no smallest size.
    let (wide_l, wide_r) = (l > w + 1, r > work.w - w + 1);
    let at = match (wide_l, wide_r) {
        (true, false) => l.min(work.w * 3 / 4),
        (false, true) => work.w - r.min(work.w * 3 / 4),
        _ => w,
    };
    [Spot { w: at, ..work }, Spot { x: work.x + at, w: work.w - at, ..work }]
}
/// Where a window goes that did not become as small as `want`: it keeps to its own side of the screen, and its title bar
/// and its left edge stay on it.
pub fn held(want: Spot, got: (i32, i32), work: Spot, side: Side) -> Spot {
    let (w, h) = (got.0.max(want.w), got.1.max(want.h));
    let x = if side == Side::Right && w > want.w { want.right() - w } else { want.x };
    Spot { x: x.min(work.right() - w).max(work.x), y: want.y.min(work.bottom() - h).max(work.y), w, h }
}
/// The middle of a half, for a window whose size cannot be changed.
pub fn amid(part: Spot, size: (i32, i32), work: Spot) -> Spot {
    let (w, h) = size;
    let x = (part.x + (part.w - w) / 2).min(work.right() - w).max(work.x);
    let y = (part.y + (part.h - h) / 2).min(work.bottom() - h).max(work.y);
    Spot { x, y, w, h }
}

/// The invisible edges of a window, which are there to be grabbed: left, top, right, bottom.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Edges(pub [i32; 4]);
impl Edges {
    /// `outer` is the place Windows gives a window, `seen` is what is seen of it.
    pub fn between(outer: Spot, seen: Spot) -> Self {
        let e = [seen.x - outer.x, seen.y - outer.y, outer.right() - seen.right(), outer.bottom() - seen.bottom()];
        // While a window is on its way the two may be from different moments, and then the difference means nothing.
        Edges(if e.iter().all(|v| (-2..=40).contains(v)) { e.map(|v| v.max(0)) } else { [0; 4] })
    }
    /// What they are for almost every window, for as long as it is maximised or minimised and has none to be measured.
    pub fn usual(scale: f32) -> Self {
        let e = (7.0 * scale).round() as i32;
        Edges([e, 0, e, e])
    }
    /// The place to give to Windows, so that this is what will be seen.
    pub fn around(self, seen: Spot) -> Spot {
        let [l, t, r, b] = self.0;
        Spot { x: seen.x - l, y: seen.y - t, w: seen.w + l + r, h: seen.h + t + b }
    }
}
/// The place a window will have when it is no longer maximised is counted from where the strip of the taskbar ends, and not
/// from the corner of the monitor.
pub fn unstripped(s: Spot, monitor: Spot, work: Spot) -> Spot {
    Spot { x: s.x - (work.x - monitor.x), y: s.y - (work.y - monitor.y), ..s }
}

#[cfg(test)]
mod tests {
    use super::*;
    const fn s(x: i32, y: i32, w: i32, h: i32) -> Spot {
        Spot::new(x, y, w, h)
    }
    /// A full HD screen, and what is left of it with the bar at the bottom or at the top.
    const FULL: Spot = s(0, 0, 1920, 1080);
    const BOTTOM: Spot = s(0, 0, 1920, 1022);
    const TOP: Spot = s(0, 58, 1920, 1022);
    /// A second one to the left, a little lower.
    const LEFT: Spot = s(-2560, 200, 2560, 1440);
    #[test]
    fn parts_of_the_screen() {
        assert_eq!(part(Area::All, FULL), FULL);
        assert_eq!(part(Area::TopLeft, FULL), s(0, 0, 640, 432));
        assert_eq!(part(Area::TopRight, FULL), s(1280, 0, 640, 432));
        assert_eq!(part(Area::BottomLeft, FULL), s(0, 648, 640, 432));
        assert_eq!(part(Area::BottomRight, FULL), s(1280, 648, 640, 432));
        assert_eq!(part(Area::Left, FULL), s(0, 0, 960, 1080));
        assert_eq!(part(Area::Right, FULL), s(960, 0, 960, 1080));
        assert_eq!(part(Area::Top, FULL), s(0, 0, 1920, 540));
        assert_eq!(part(Area::Bottom, FULL), s(0, 540, 1920, 540));
        assert_eq!(part(Area::TopRight, LEFT), s(-854, 200, 854, 576), "on the second screen");
        assert_eq!(part(Area::BottomLeft, LEFT), s(-2560, 1064, 854, 576));
    }
    #[test]
    fn every_part_lies_inside_and_halves_leave_nothing_out() {
        let all = [Area::Choose, Area::All, Area::Window, Area::TopLeft, Area::TopRight, Area::BottomLeft, Area::BottomRight, Area::Left, Area::Right, Area::Top, Area::Bottom];
        for m in [FULL, LEFT, s(-1367, -769, 1367, 769), s(5, 5, 1, 1)] {
            for a in all {
                assert_eq!(clip(part(a, m), m), Some(part(a, m)), "{a:?} of {m:?}");
            }
            assert!(part(Area::Left, m).right() >= part(Area::Right, m).x);
            assert!(part(Area::Top, m).bottom() >= part(Area::Bottom, m).y);
        }
    }
    #[test]
    fn a_window_over_the_edge_is_cut_off() {
        assert_eq!(clip(s(-8, -8, 1936, 1038), FULL), Some(s(0, 0, 1920, 1030)), "maximised, with a frame that hangs over");
        assert_eq!(clip(s(1800, 900, 600, 600), FULL), Some(s(1800, 900, 120, 180)));
        assert_eq!(clip(s(1920, 0, 600, 600), FULL), None, "beside it");
        assert_eq!(clip(s(-32000, -32000, 160, 28), FULL), None, "minimised");
    }
    #[test]
    fn halves_leave_the_strip_free() {
        assert_eq!(half(BOTTOM, Side::Left), s(0, 0, 960, 1022));
        assert_eq!(half(BOTTOM, Side::Right), s(960, 0, 960, 1022));
        assert_eq!(half(TOP, Side::Left), s(0, 58, 960, 1022));
        assert_eq!(half(TOP, Side::Right), s(960, 58, 960, 1022));
        let work = Spot { h: 1382, ..LEFT };
        assert_eq!(half(work, Side::Left), s(-2560, 200, 1280, 1382));
        assert_eq!(half(work, Side::Right), s(-1280, 200, 1280, 1382));
        let odd = s(-1367, 0, 1367, 700);
        let (l, r) = (half(odd, Side::Left), half(odd, Side::Right));
        assert_eq!((l.x, l.right(), r.right(), l.w + r.w), (-1367, r.x, 0, 1367), "no gap and no overlap");
    }
    #[test]
    fn one_that_needs_more_room_gets_it() {
        // 1536 wide, as a full HD screen at 125 % looks to its programs, but in real pixels.
        let work = s(0, 0, 1536, 816);
        assert_eq!(beside(work, 768, 768), [s(0, 0, 768, 816), s(768, 0, 768, 816)]);
        assert_eq!(beside(work, 769, 768), beside(work, 0, 0), "a border that was rounded");
        assert_eq!(beside(work, 940, 768), [s(0, 0, 940, 816), s(940, 0, 596, 816)]);
        assert_eq!(beside(work, 940, 596), beside(work, 940, 768), "and it stays so");
        assert_eq!(beside(work, 768, 940), [s(0, 0, 596, 816), s(596, 0, 940, 816)]);
        assert_eq!(beside(work, 900, 900), beside(work, 0, 0), "neither can: they overlap");
        assert_eq!(beside(work, 1536, 768)[1].w, 384, "the other one is never squeezed to nothing");
    }
    #[test]
    fn a_smallest_size_does_not_push_it_off_the_screen() {
        let (l, r) = (half(BOTTOM, Side::Left), half(BOTTOM, Side::Right));
        assert_eq!(held(l, (960, 1022), BOTTOM, Side::Left), l);
        assert_eq!(held(r, (960, 1022), BOTTOM, Side::Right), r);
        assert_eq!(held(l, (1200, 1022), BOTTOM, Side::Left), s(0, 0, 1200, 1022));
        assert_eq!(held(r, (1200, 1022), BOTTOM, Side::Right), s(720, 0, 1200, 1022));
        assert_eq!(held(r, (2000, 1100), BOTTOM, Side::Right), s(0, 0, 2000, 1100), "too large for the screen: its title bar stays on it");
        assert_eq!(held(r, (2000, 1100), TOP, Side::Right).y, 58);
        assert_eq!(held(r, (950, 1000), BOTTOM, Side::Right), r, "a terminal counts in letters and is a little smaller");
        let far = Spot { h: 1382, ..LEFT };
        assert_eq!(held(half(far, Side::Right), (1500, 1382), far, Side::Right), s(-1500, 200, 1500, 1382));
        // The right one of two: it got what the left one left over, and needs more.
        assert_eq!(held(s(940, 0, 596, 816), (768, 816), s(0, 0, 1536, 816), Side::Right), s(768, 0, 768, 816));
    }
    #[test]
    fn one_of_a_fixed_size_stands_in_the_middle_of_its_half() {
        let (l, r) = (half(TOP, Side::Left), half(TOP, Side::Right));
        assert_eq!(amid(l, (400, 600), TOP), s(280, 269, 400, 600));
        assert_eq!(amid(r, (400, 600), TOP), s(1240, 269, 400, 600));
        assert_eq!(amid(r, (1100, 600), TOP), s(820, 269, 1100, 600), "wider than the half, and still on the screen");
        assert_eq!(amid(r, (2500, 1200), TOP), s(0, 58, 2500, 1200));
    }
    #[test]
    fn invisible_edges_are_counted_and_given_back() {
        let (outer, seen) = (s(93, 100, 814, 607), s(100, 100, 800, 600));
        let e = Edges::between(outer, seen);
        assert_eq!(e, Edges([7, 0, 7, 7]));
        assert_eq!(e, Edges::usual(1.0));
        assert_eq!(e.around(seen), outer);
        assert_eq!(e.around(half(BOTTOM, Side::Right)), s(953, 0, 974, 1029));
        assert_eq!(Edges::usual(1.25), Edges([9, 0, 9, 9]));
        assert_eq!(Edges::between(seen, seen), Edges::default(), "a window without a frame");
        // One from before it moved, one from after.
        assert_eq!(Edges::between(s(0, 0, 800, 600), s(960, 0, 960, 1022)), Edges::default());
        assert_eq!(Edges::between(s(-32000, -32000, 160, 28), seen), Edges::default(), "minimised");
        assert_eq!(e.around(half(Spot { h: 1382, ..LEFT }, Side::Left)), s(-2567, 200, 1294, 1389));
    }
    #[test]
    fn a_place_for_later_is_counted_from_the_strip() {
        assert_eq!(unstripped(s(0, 58, 960, 1022), FULL, TOP), s(0, 0, 960, 1022));
        assert_eq!(unstripped(s(960, 0, 960, 1022), FULL, BOTTOM), s(960, 0, 960, 1022));
        let work = Spot { y: LEFT.y + 58, h: LEFT.h - 58, ..LEFT };
        assert_eq!(unstripped(half(work, Side::Right), LEFT, work), s(-1280, 200, 1280, 1382));
    }
    #[test]
    fn a_lost_pixel_is_no_difference() {
        assert!(s(0, 0, 100, 100).near(s(1, -1, 99, 101)));
        assert!(!s(0, 0, 100, 100).near(s(0, 0, 100, 102)));
    }
}
