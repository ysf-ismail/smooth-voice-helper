//! Where the islands of one screen go.
use crate::look;
use crate::state::State;
use crate::ui::Ctx;
use crate::views::bar;
use smooth_compose::painter::Shared;
use smooth_core::config::{Edge, Island};
use smooth_core::layout::{fit_apps, grow, row, Item, Placed};
use smooth_core::{rect, Rect};
use std::cmp::Ordering;

pub const MARGIN: f32 = 8.0;
/// The strip kept free for the bar. A number of its own: it stays as high as it is, whatever the islands on it measure.
pub const STRIP: f32 = 58.0;
/// The row is in the middle of the strip: how far that is from the edge of the screen.
const LINE: f32 = STRIP / 2.0;
/// How far the bar reaches from the edge of the screen.
pub fn reach(st: &State) -> f32 {
    LINE + look::of(st).pill / 2.0
}

/// How far the pill that stands alone is from the top of the screen.
pub const TOP: f32 = 8.0;
/// The pill is the one for the top, with the orb in it.
pub fn high(st: &State) -> bool {
    st.cfg.bar.pill_top && st.cfg.bar.edge == Edge::Bottom
}
/// The pill stands alone at the top of this screen. It does so on the main one only, and with the bar at the top it is in
/// the row up there already.
pub fn pill_on_top(st: &State, monitor: isize) -> bool {
    high(st) && (st.main_screen == 0 || st.main_screen == monitor)
}

/// Places in units of the interface, on a screen of `w`×`h` such units. Fills in `ctx.apps`.
/// `grown`: an island that has turned into a panel of that size; the others make room for it.
pub fn islands(st: &State, sh: &Shared, ctx: &mut Ctx, grown: Option<(Island, (f32, f32))>) -> Vec<(Island, Rect)> {
    let top = pill_on_top(st, ctx.monitor);
    let order: &Vec<_> = &st.cfg.bar.order.iter().copied().filter(|i| *i != Island::Desktop).collect();
    // The corner on the right is kept free, and as much on the left, so that the row stays in the middle.
    let l = look::of(st);
    let side = MARGIN + bar::CORNER + l.gap;
    let mid = order.iter().position(|i| *i == Island::Pill).unwrap_or(0);
    let mut items: Vec<_> = order.iter().filter(|i| !(top && **i == Island::Pill)).map(|i| Item { kind: *i, w: if *i == Island::Apps { 0.0 } else { bar::size(st, sh, *ctx, *i).0 } }).collect();
    // The apps take what the others leave.
    let n = st.tasks.len();
    let mut keys = bar::KEYS;
    loop {
        let others: f32 = items.iter().filter(|i| i.kind != Island::Apps).map(|i| i.w + l.gap).sum();
        let (least, room) = (2.0 * bar::ENDS + l.slot, ctx.w - side * 2.0 - others);
        ctx.apps = fit_apps(n, l.slot, least, room);
        if ctx.apps >= n.min(4) && room >= least {
            break;
        }
        // Too tight: apps matter more than everything else. First the pill gives up buttons for the music.
        if keys > 1 {
            keys -= 1;
            items.iter_mut().filter(|i| i.kind == Island::Pill).for_each(|i| i.w = bar::pill_width(st, sh, keys));
            continue;
        }
        // Then the widgets go, and those furthest from the pill first.
        let far = |i: &Item<Island>| order.iter().position(|o| *o == i.kind).unwrap_or(mid).abs_diff(mid);
        let Some(out) = items.iter().filter(|i| !i.kind.fixed()).max_by_key(|i| far(i)).map(|i| i.kind) else { break };
        items.retain(|i| i.kind != out);
    }
    for i in items.iter_mut().filter(|i| i.kind == Island::Apps) {
        i.w = bar::size(st, sh, *ctx, Island::Apps).0;
    }
    let mut placed = row(&items, ctx.w, l.gap);
    if let Some((i, s)) = grown {
        // A panel stays over its island, and one from the side opens away from the pill.
        let at = order.iter().position(|o| *o == i).unwrap_or(mid);
        let hold = match at.cmp(&mid) {
            Ordering::Less => 1.0,
            Ordering::Equal => 0.5,
            Ordering::Greater => 0.0,
        };
        placed = grow(&placed, i, s.0, hold, ctx.w, l.gap, side);
    }
    let bottom = st.cfg.bar.edge == Edge::Bottom;
    let line = if bottom { ctx.h - LINE } else { LINE };
    let place = |p: Placed<Island>| {
        let rest = if p.kind == Island::Pill { l.pill } else { l.island };
        let h = match grown {
            Some((i, s)) if i == p.kind => s.1,
            _ => rest,
        };
        // Panels grow away from the edge.
        (p.kind, rect(p.x, if bottom { line + rest / 2.0 - h } else { line - rest / 2.0 }, p.w, h))
    };
    // It takes its width from the song or the message, and nobody makes room for it.
    let alone = (top && order.contains(&Island::Pill)).then(|| {
        let (w, h) = bar::size(st, sh, *ctx, Island::Pill);
        (Island::Pill, rect(((ctx.w - w) / 2.0).round(), TOP, w, h))
    });
    let corner = (Island::Desktop, rect(ctx.w - MARGIN - bar::CORNER, line - l.island / 2.0, bar::CORNER, l.island));
    placed.into_iter().map(place).chain(alone).chain([corner]).collect()
}

/// A panel of size `s` that floats next to `from`, away from the edge.
pub fn above(st: &State, ctx: Ctx, from: Rect, s: (f32, f32), gap: f32) -> Rect {
    let x = (from.cx() - s.0 / 2.0).clamp(MARGIN, (ctx.w - s.0 - MARGIN).max(MARGIN));
    let y = if st.cfg.bar.edge == Edge::Bottom { from.y.min(ctx.h - reach(st) + 3.0) - gap - s.1 } else { from.bottom().max(reach(st) - 3.0) + gap };
    // What belongs to the pill up there opens below it, also while it is only a line.
    let y = if pill_on_top(st, ctx.monitor) && from.cy() < ctx.h / 2.0 { TOP + bar::swollen(st, ctx).map_or(look::of(st).pill, bar::swollen_height) + gap.min(8.0) } else { y };
    rect(x, y.clamp(MARGIN, (ctx.h - s.1 - MARGIN).max(MARGIN)), s.0, s.1)
}
/// A menu at a point: beside the pointer, or next to the bar, never off the screen.
pub fn at(st: &State, ctx: Ctx, x: f32, y: f32, s: (f32, f32)) -> Rect {
    let bottom = st.cfg.bar.edge == Edge::Bottom;
    if if bottom { y > ctx.h - STRIP } else { y < STRIP } {
        return above(st, ctx, rect(x, if bottom { ctx.h - STRIP } else { STRIP }, 0.0, 0.0), s, 4.0);
    }
    let top = if y + s.1 > ctx.h - MARGIN { y - s.1 } else { y };
    rect(x.clamp(MARGIN, (ctx.w - s.0 - MARGIN).max(MARGIN)), top.clamp(MARGIN, (ctx.h - s.1 - MARGIN).max(MARGIN)), s.0, s.1)
}
pub fn middle(ctx: Ctx, s: (f32, f32)) -> Rect {
    rect(((ctx.w - s.0) / 2.0).round(), ((ctx.h - s.1) / 2.0 - 12.0).max(MARGIN).round(), s.0, s.1)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::{Pill, To, Toast};
    use smooth_compose::Gfx;
    fn screen(w: f32, h: f32) -> (Ctx, State) {
        let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, polish: false };
        (Ctx { apps: 0, monitor: 0, w, h }, State::new(Default::default(), look))
    }
    fn shared() -> Shared {
        Gfx::fonts().unwrap()
    }
    #[test]
    fn neighbours_make_room_for_an_open_panel() {
        let sh = shared();
        for (w, h) in [(1920.0, 1080.0), (2560.0, 1440.0), (1366.0, 768.0), (1080.0, 1920.0)] {
            for grown in [None, Some((Island::Pill, (456.0, 700.0))), Some((Island::Status, (384.0, 500.0)))] {
                let (mut ctx, st) = screen(w, h);
                let v = islands(&st, &sh, &mut ctx, grown);
                assert!(v.iter().any(|i| i.0 == Island::Pill));
                if let Some((i, s)) = grown {
                    let r = v.iter().find(|x| x.0 == i).unwrap().1;
                    assert_eq!((r.w, r.h), s);
                }
                for (i, r) in &v {
                    assert!(r.x >= 0.0 && r.right() <= w && r.y >= 0.0 && r.bottom() <= h, "{i:?} {r:?} on {w}x{h}");
                }
            }
        }
    }
    /// The strip once grew with the pill. So its height is written down, and the islands have to fit into it, not the other
    /// way round.
    #[test]
    fn the_strip_stays_as_high_as_it_is() {
        use smooth_core::config::{Dress, Size};
        assert_eq!((STRIP, (STRIP * Size::Small.factor()).round()), (58.0, 51.0));
        assert_eq!((Size::ExtraSmall.factor(), (STRIP * Size::ExtraSmall.factor()).round()), (0.76, 44.0));
        let sh = shared();
        for (edge, message, look) in [(Edge::Bottom, false, Dress::Clear), (Edge::Bottom, true, Dress::Clear), (Edge::Top, false, Dress::Clear), (Edge::Bottom, true, Dress::Heart)] {
            let (mut ctx, mut st) = screen(1920.0, 1080.0);
            (st.cfg.bar.edge, st.cfg.bar.look) = (edge, look);
            st.toast = message.then(|| {
                let note = smooth_platform::notify::Note { id: 1, app: "Post".into(), aumid: String::new(), title: "Tea".into(), body: "At four".into(), at: 0, face: None, link: None };
                Toast { no: 1, note, until: std::time::Instant::now() + std::time::Duration::from_secs(60), to: To::Sender }
            });
            assert_eq!(st.pill() == Pill::Toast, message);
            let (top, bottom) = if edge == Edge::Bottom { (ctx.h - STRIP, ctx.h) } else { (0.0, STRIP) };
            for (i, r) in islands(&st, &sh, &mut ctx, None) {
                // What an island rises by under the pointer has to fit as well.
                assert!(r.y - 3.0 >= top && r.bottom() + 3.0 <= bottom, "{i:?} {r:?}");
                assert_eq!(r.cy(), (top + bottom) / 2.0, "{i:?}");
            }
        }
    }
    /// A full bar: the chats, the programs, the pill with a song in it, the signs and the clock, the memory. Six pins, ten
    /// more programs that are open, and the size Small.
    #[test]
    fn a_full_bar_fits() {
        use smooth_core::config::{Dress, Size};
        use smooth_core::tasks::Task;
        let sh = shared();
        let mut st = screen(0.0, 0.0).1;
        st.cfg.bar.order = vec![Island::Claude, Island::Apps, Island::Pill, Island::Status, Island::Memory];
        st.tasks = (0..16).map(|i| Task { id: format!("app{i}"), windows: if i < 6 { vec![] } else { vec![i] }, pinned: i < 6 }).collect();
        st.battery = Some(smooth_platform::power::Battery { percent: 100, charging: true, plugged: true, saver: false, minutes: None });
        st.keyboard = 0x0409;
        st.track = Some(bar::tests::song());
        assert_eq!(st.pill(), Pill::Media);
        let cases = [(1920.0, 16, Dress::Clear), (1366.0, 4, Dress::Clear), (1920.0, 16, Dress::Heart), (1366.0, 4, Dress::Heart)];
        for (size, (px, most, look)) in [Size::Small, Size::ExtraSmall].into_iter().flat_map(|s| cases.map(|c| (s, c))) {
            (st.cfg.bar.look, st.cfg.general.size) = (look, size);
            let mut ctx = screen(px / size.factor(), 900.0).0;
            let v = islands(&st, &sh, &mut ctx, None);
            assert!(ctx.apps >= most, "{} programs on {px}", ctx.apps);
            assert_eq!(v.len(), 6, "all islands are there on {px}, and the corner");
            assert!(v.windows(2).all(|w| w[1].1.x >= w[0].1.right()), "{v:?}");
            assert!(v[0].1.x >= MARGIN && v[4].1.right() <= v[5].1.x, "{v:?}");
        }
    }
    #[test]
    fn a_full_bar_gives_up_widgets_before_apps() {
        let sh = shared();
        let mut st = screen(0.0, 0.0).1;
        st.cfg.bar.order = Island::ALL.to_vec();
        for w in [1920.0, 1366.0, 1080.0, 800.0] {
            let mut ctx = screen(w, 900.0).0;
            let v = islands(&st, &sh, &mut ctx, None);
            for must in [Island::Pill, Island::Status, Island::Apps] {
                assert!(v.iter().any(|i| i.0 == must), "{must:?} on {w}");
            }
            let (corner, row) = v.split_last().unwrap();
            let (first, last) = (row[0].1, row[row.len() - 1].1);
            assert!(first.x >= MARGIN && (first.x - (w - last.right())).abs() <= 1.0, "{first:?} {last:?} on {w}");
            // The corner is there once, and nothing lies over it.
            assert!(corner.0 == Island::Desktop && !row.iter().any(|i| i.0 == Island::Desktop));
            assert!(last.right() <= corner.1.x, "{last:?} {corner:?} on {w}");
        }
    }
    #[test]
    fn the_buttons_for_the_music_give_way_before_a_widget_does() {
        use smooth_core::tasks::Task;
        let sh = shared();
        let mut st = screen(0.0, 0.0).1;
        st.cfg.bar.order = vec![Island::Claude, Island::Apps, Island::Pill, Island::Status, Island::Memory];
        st.tasks = (0..8).map(|i| Task { id: format!("app{i}"), windows: vec![i], pinned: true }).collect();
        st.track = Some(bar::tests::song());
        let all = [3, 2, 1].map(|n| bar::pill_width(&st, &sh, n));
        assert!(all[0] > all[1] && all[1] > all[2], "{all:?}");
        let mut seen = vec![];
        for w in (700..1600).rev().step_by(10) {
            let v = islands(&st, &sh, &mut screen(w as f32, 900.0).0, None);
            let pill = v.iter().find(|i| i.0 == Island::Pill).unwrap().1.w;
            seen.push((all.iter().position(|a| *a == pill).unwrap(), 6 - v.len()));
        }
        seen.dedup();
        // First back goes, then next, and only then the islands.
        assert_eq!(seen[..4], [(0, 0), (1, 0), (2, 0), (2, 1)], "{seen:?}");
    }
    #[test]
    fn the_pill_can_stand_alone_at_the_top() {
        let sh = shared();
        let (mut ctx, mut st) = screen(1920.0, 1080.0);
        let before = islands(&st, &sh, &mut ctx, None);
        st.cfg.bar.pill_top = true;
        let v = islands(&st, &sh, &mut ctx, None);
        let pill = v.iter().find(|i| i.0 == Island::Pill).unwrap().1;
        assert_eq!((pill.y, pill.h), (TOP, look::of(&st).pill));
        assert!((pill.cx() - 960.0).abs() <= 1.0, "{pill:?}");
        assert_eq!(v.len(), before.len());
        // The others stay at the bottom, in the middle without it.
        let row: Vec<_> = v.iter().filter(|i| !matches!(i.0, Island::Pill | Island::Desktop)).map(|i| i.1).collect();
        assert!(row.iter().all(|r| r.cy() == 1080.0 - STRIP / 2.0), "{row:?}");
        assert!((row[0].x - (1920.0 - row[row.len() - 1].right())).abs() <= 1.0, "{row:?}");
        // What belongs to it opens downwards.
        let r = above(&st, ctx, pill, (456.0, 500.0), 10.0);
        assert!(r.y >= pill.bottom() && r.bottom() < 1080.0, "{r:?}");
        // With the bar at the top the pill is in that row, and another screen keeps its bar as it is.
        st.cfg.bar.edge = Edge::Top;
        assert!(!pill_on_top(&st, 0));
        (st.cfg.bar.edge, st.main_screen) = (Edge::Bottom, 7);
        assert!(pill_on_top(&st, 7) && !pill_on_top(&st, 8));
    }
    /// Or it would lose the pointer by growing, shrink, get it back, and flicker.
    #[test]
    fn the_large_pill_covers_the_small_one() {
        let sh = shared();
        let (mut ctx, mut st) = screen(1920.0, 1080.0);
        st.cfg.bar.pill_top = true;
        let pill = |st: &State, ctx: &mut Ctx| islands(st, &sh, ctx, None).into_iter().find(|i| i.0 == Island::Pill).unwrap().1;
        for (n, scale) in (0..3).flat_map(|n| [0.88_f32, 1.1, 1.32, 2.0].map(|s| (n, s))) {
            (st.speaking, st.track) = (None, None);
            match n {
                1 => st.track = Some(bar::tests::song()),
                2 => st.speaking = Some("A sentence that is a good deal longer than the pill is ever wide, so it takes a second line and ends there".into()),
                _ => {}
            }
            st.swollen = None;
            let small = pill(&st, &mut ctx);
            st.swollen = Some(crate::state::Swollen { monitor: 0, orb: smooth_core::orb::large(scale) });
            let large = pill(&st, &mut ctx);
            assert!(large.x <= small.x && large.right() >= small.right() && large.y == small.y, "{small:?} {large:?}");
            assert!(large.bottom() > small.bottom() + 70.0 && large.bottom() < 300.0, "{large:?}");
            assert!((large.cx() - 960.0).abs() <= 1.0, "{large:?}");
            // A window that lies under the small one only is what counts, and what opens goes below.
            assert_eq!(bar::at_rest(&st, &sh, ctx, Island::Pill), (small.w, small.h));
            assert!(above(&st, ctx, large, (456.0, 500.0), 10.0).y >= large.bottom());
            // The orb of another screen, or of a pill that is in the row, is as it was.
            st.swollen = Some(crate::state::Swollen { monitor: 9, orb: 145.0 });
            assert_eq!(pill(&st, &mut ctx), small);
        }
        st.cfg.bar.pill_top = false;
        st.swollen = Some(crate::state::Swollen { monitor: 0, orb: 145.0 });
        assert_eq!(pill(&st, &mut ctx).h, look::of(&st).pill);
    }
    #[test]
    fn panels_and_menus_stay_on_the_screen() {
        let (ctx, st) = screen(1366.0, 768.0);
        for x in [0.0, 700.0, 1366.0] {
            let r = above(&st, ctx, rect(x, 720.0, 40.0, 40.0), (400.0, 600.0), 10.0);
            assert!(r.x >= MARGIN && r.right() <= ctx.w - MARGIN && r.y >= MARGIN && r.bottom() < 720.0);
            let r = at(&st, ctx, x, 767.0, (200.0, 300.0));
            assert!(r.x >= MARGIN && r.right() <= ctx.w - MARGIN && r.bottom() <= ctx.h);
        }
    }
}
