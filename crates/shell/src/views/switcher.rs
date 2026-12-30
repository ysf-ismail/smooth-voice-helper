//! Alt+Tab: live pictures of every window, numbered, filtered by typing. In a grid, or standing in depth.
use crate::state::*;
use crate::ui::*;
use smooth_core::config::SwitcherLook;
use smooth_core::i18n::tr;
use smooth_core::stack::{self, Look, Stage};
use smooth_core::{rect, Rect};

const PAD: f32 = 16.0;
const HEAD: f32 = 32.0;

/// Columns and tile size for `n` windows on this screen.
fn grid(n: usize, ctx: Ctx) -> (usize, f32, f32) {
    let n = n.max(1);
    let room = (ctx.w * 0.86 - 2.0 * PAD, ctx.h * 0.74 - 2.0 * PAD);
    let tile = |cols: usize| (room.0 / cols as f32).min(330.0).min((room.1 / n.div_ceil(cols) as f32 - HEAD) * 1.6);
    // As big as possible while everything fits. Several ways to do that: rather wide than tall, and full rows.
    let most = (1..=n.min(9)).map(tile).fold(0.0, f32::max);
    let shape = |cols: usize| {
        let rows = n.div_ceil(cols);
        let wide = cols as f32 * most / (rows as f32 * (most / 1.6 + HEAD));
        (wide / 2.2).ln().abs() + 0.3 * (cols * rows - n) as f32
    };
    let cols = (1..=n.min(9)).filter(|c| tile(*c) > most - 0.5).min_by(|a, b| shape(*a).total_cmp(&shape(*b))).unwrap_or(1);
    (cols, most, most / 1.6 + HEAD)
}

/// Where the cards of Alt+Tab in depth stand in the panel.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Depth {
    pub at: Rect,
    pub look: Look,
}

/// The look in depth, if it is wanted: never with Windows' animations off. Calm motion only takes the bounce out of it.
pub fn depth(st: &State) -> Option<Look> {
    if !st.look.animations {
        return None;
    }
    match st.cfg.look.alt_tab {
        SwitcherLook::Stack => Some(Look::Stack),
        SwitcherLook::Flow => Some(Look::Flow),
        SwitcherLook::Grid => None,
    }
}

/// The stage in a place of this size: its cards have the shape of the screen.
pub fn stage(w: f32, h: f32, ctx: Ctx) -> Stage {
    Stage::new(w, h, ctx.w / ctx.h.max(1.0))
}

pub fn size(st: &State, ctx: Ctx) -> (f32, f32) {
    // In depth the panel is always the same, whatever is typed, so that nothing starts again.
    if depth(st).is_some() {
        return ((ctx.w * 0.86).min(1500.0), (ctx.h * 0.80).min(880.0));
    }
    let n = st.switch.len();
    let filter = if st.draft(Field::Filter).is_empty() { 0.0 } else { 40.0 };
    if n == 0 {
        return (380.0, 130.0 + filter);
    }
    let (cols, w, h) = grid(n, ctx);
    ((cols as f32 * w + 2.0 * PAD).max(260.0), n.div_ceil(cols) as f32 * h + 2.0 * PAD + filter)
}

/// The cards themselves are the compositor's (`depth`); here is all that is painted: what is typed, the name of the
/// chosen one, an icon for every window, and where a click on a card counts.
fn draw_depth(ui: &mut Ui, look: Look) {
    let (st, c) = (ui.st, ui.c);
    let mut a = ui.p.area().inset(PAD, PAD);
    let mut f = a.cut_top(34.0);
    if !st.draft(Field::Filter).is_empty() {
        ui.p.icon(g::SEARCH, f.cut_left(28.0), 14.0, c.dim);
        ui.edit(f, Field::Filter, "", 14.0);
    }
    let n = st.switch.len();
    if n == 0 {
        return ui.empty(a, g::WINDOW, tr("No windows"), if st.draft(Field::Filter).is_empty() { "" } else { tr("Nothing matches") });
    }
    let strip = rect(a.x, a.bottom() - 46.0, a.w, 46.0);
    let cap = rect(a.x, strip.y - 34.0, a.w, 28.0);
    a.h = cap.y - 4.0 - a.y;
    let title = |h: &isize| st.wins.iter().find(|w| w.hwnd == *h).map_or("", |w| w.title.as_str());
    let app = |h: &isize| IconRef::App(st.owner.get(h).cloned().unwrap_or_default());

    // The icons first: their place among the spots is the place of the window in the list.
    let slot = (strip.w / n as f32).min(44.0);
    let left = strip.cx() - slot * n as f32 / 2.0;
    for (i, h) in st.switch.iter().enumerate() {
        let r = rect(left + i as f32 * slot, strip.y, slot, strip.h).inset(1.0, 1.0);
        let on = i == st.selected;
        if on {
            ui.out.ring = Some((r, 12.0));
        }
        let s = ui.spot(r, title(h), 12.0, Act::Window(*h));
        s.role = Role::Radio(on);
        s.glow = None;
        let side = (slot - 8.0).clamp(8.0, 26.0);
        ui.picture(&app(h), rect(r.cx() - side / 2.0, r.y + 4.0 + (26.0 - side) / 2.0, side, side));
        if i < 9 && slot >= 18.0 {
            ui.center(&(i + 1).to_string(), rect(r.x, r.bottom() - 14.0, r.w, 12.0), 10.0, 600, if on { c.text } else { c.faint });
        }
    }

    let chosen = st.selected.min(n - 1);
    let name = title(&st.switch[chosen]);
    let wide = ui.p.shared().measure(name, 15.0, 600, None).0.min(cap.w * 0.7);
    let x = cap.cx() - (wide + 30.0) / 2.0;
    ui.picture(&app(&st.switch[chosen]), rect(x, cap.cy() - 11.0, 22.0, 22.0));
    ui.text(name, rect(x + 30.0, cap.y, wide + 2.0, cap.h), 15.0, 600, c.text);

    // A click on a card counts where the card is going to stand; the one in front is asked last and so wins.
    let s = stage(a.w, a.h, ui.ctx);
    let mut cards = stack::visible(look, n, chosen);
    cards.sort_by_key(|c| -(if look == Look::Flow { c.1.abs() } else { c.1 }));
    for (i, d) in cards {
        let h = st.switch[i];
        let shape = st.shapes.get(&h).map_or((0.0, 0.0), |q| (q.0 / ui.p.scale, q.1 / ui.p.scale));
        let r = stack::seen_at(s, s.card(shape), &stack::pose(look, d as f32, s)).offset(a.x, a.y);
        ui.spot(r, title(&h), 14.0, Act::Window(h)).glow = None;
    }
    ui.out.stage = Some(Depth { at: a, look });
}

pub fn draw(ui: &mut Ui) {
    if let Some(look) = depth(ui.st) {
        return draw_depth(ui, look);
    }
    let (st, c) = (ui.st, ui.c);
    let mut a = ui.p.area().inset(PAD, PAD);
    if !st.draft(Field::Filter).is_empty() {
        let mut f = a.cut_top(34.0);
        a.cut_top(6.0);
        ui.p.icon(g::SEARCH, f.cut_left(28.0), 14.0, c.dim);
        ui.edit(f, Field::Filter, "", 14.0);
    }
    if st.switch.is_empty() {
        return ui.empty(a, g::WINDOW, tr("No windows"), if st.draft(Field::Filter).is_empty() { "" } else { tr("Nothing matches") });
    }
    let (cols, w, h) = grid(st.switch.len(), ui.ctx);
    let left = a.cx() - cols as f32 * w / 2.0;
    for (i, hwnd) in st.switch.iter().enumerate() {
        let Some(win) = st.wins.iter().find(|x| x.hwnd == *hwnd) else { continue };
        let id = st.owner.get(hwnd).cloned().unwrap_or_default();
        let r = rect(left + (i % cols) as f32 * w, a.y + (i / cols) as f32 * h, w, h).inset(4.0, 4.0);
        let on = i == st.selected;
        if on {
            ui.out.ring = Some((r, 16.0));
        }
        let s = ui.spot(r, &win.title, 16.0, Act::Window(*hwnd));
        s.role = Role::Radio(on);
        s.glow = None;
        let mut t = rect(r.x + 10.0, r.y + 5.0, r.w - 14.0, 22.0);
        ui.picture(&IconRef::App(id.clone()), t.cut_left(18.0).center(17.0, 17.0));
        t.cut_left(7.0);
        if i < 9 {
            ui.center(&(i + 1).to_string(), t.cut_right(18.0), 11.0, 600, c.faint);
        }
        ui.text(&win.title, t, 12.0, if on { 600 } else { 400 }, if on { c.text } else { c.dim });
        let shot = rect(r.x + 7.0, r.y + 30.0, r.w - 14.0, r.h - 37.0);
        ui.p.fill(shot, 11.0, c.card);
        if win.minimized {
            ui.picture(&IconRef::App(id), shot.center(48.0, 48.0));
        } else {
            ui.out.thumbs.push((*hwnd, shot));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn any_number_of_windows_fits_the_screen() {
        for (w, h) in [(1920.0, 1080.0), (1366.0, 768.0), (1080.0, 1920.0), (2560.0, 1440.0)] {
            let ctx = Ctx { apps: 0, monitor: 0, w, h };
            for n in 1..60 {
                let (cols, tw, th) = grid(n, ctx);
                assert!(cols as f32 * tw + 2.0 * PAD <= w && n.div_ceil(cols) as f32 * th + 2.0 * PAD <= h * 0.8, "{n} on {w}x{h}");
                assert!(tw > 40.0, "{n} on {w}x{h}: {tw}");
            }
        }
    }

    #[test]
    fn wide_rather_than_tall() {
        let ctx = Ctx { apps: 10, monitor: 1, w: 1920.0, h: 1080.0 };
        let cols = |n| grid(n, ctx).0;
        assert_eq!((cols(1), cols(2), cols(3), cols(4)), (1, 2, 3, 2));
        assert_eq!((cols(5), cols(6), cols(7), cols(8), cols(9)), (3, 3, 4, 4, 3));
    }
}
