//! Alt+Tab in depth on the screen: what `core::stack` says where the cards are, given to the compositor.
use crate::state::State;
use crate::ui::{letter, Ctx};
use crate::views::switcher::{self, Depth};
use smooth_compose::stage::{Move, Piece, Scene};
use smooth_compose::{Painter, Thumbs};
use smooth_core::color::Color;
use smooth_core::stack::{Card, Deck, Stage};
use smooth_core::Rect;
use std::hash::{Hash, Hasher};
use std::sync::OnceLock;
use std::time::Instant;

/// Round corners of a card, in units of the interface.
const RADIUS: f32 = 14.0;

fn now() -> f64 {
    static BEGAN: OnceLock<Instant> = OnceLock::new();
    BEGAN.get_or_init(Instant::now).elapsed().as_secs_f64() + 1.0
}

/// The stage in physical pixels of our window. `panel`: where the panel is, in units.
pub fn pixels(panel: Rect, at: Depth, ctx: Ctx, k: f32) -> ((f32, f32), Stage) {
    (((panel.x + at.at.x) * k, (panel.y + at.at.y) * k), switcher::stage(at.at.w, at.at.h, ctx).times(k))
}

/// The cards as they are to be now.
pub fn deal(deck: &mut Deck, st: &State, at: Depth, stage: Stage, now: f64) {
    deck.set(at.look, stage, &st.switch, st.selected.min(st.switch.len().saturating_sub(1)), now);
}

/// One card: the window it shows (0: none), its size and its icon.
pub fn face(st: &State, stage: Stage, c: &Card) -> (isize, (f32, f32), String) {
    let shape = st.shapes.get(&c.window).copied();
    let minimised = st.wins.iter().any(|w| w.hwnd == c.window && w.minimized);
    let window = if minimised || shape.is_none() { 0 } else { c.window };
    let size = stage.card(shape.unwrap_or_default());
    (window, (size.0.round(), size.1.round()), st.owner.get(&c.window).cloned().unwrap_or_default())
}

pub fn icon(st: &State, app: &str, p: &mut Painter, r: Rect) {
    match st.icon(app) {
        Some(b) => p.image_fit(&b, r, 1.0),
        None => letter(p, &st.pal, &st.app_name(app), r),
    }
}

/// The colours of a card: its ground, the thin light on its edge and the ring of the chosen one.
pub fn colours(st: &State) -> (Color, Color, Color) {
    let p = &st.pal;
    (p.solid, if p.dark { Color::WHITE.alpha(0.16) } else { Color::BLACK.alpha(0.14) }, p.accent)
}

/// Stand the cards in the panel, or take them away when there is no stage.
pub fn show(thumbs: &mut Thumbs, deck: &mut Deck, st: &State, ctx: Ctx, stage: Option<(Rect, Depth)>, k: f32) -> windows::core::Result<()> {
    let Some((panel, at)) = stage else {
        if thumbs.staged() || !deck.cards.is_empty() {
            thumbs.unstage();
            deck.clear();
        }
        return Ok(());
    };
    let (corner, stage) = pixels(panel, at, ctx, k);
    let now = now();
    deal(deck, st, at, stage, now);
    let faces: Vec<_> = deck.cards.iter().map(|c| face(st, stage, c)).collect();
    let paint: Vec<_> = faces.iter().map(|f| move |p: &mut Painter, r: Rect| icon(st, &f.2, p, r)).collect();
    let pieces: Vec<Piece> = deck
        .cards
        .iter()
        .zip(&faces)
        .zip(&paint)
        .map(|((c, f), paint)| {
            let mut key = std::collections::hash_map::DefaultHasher::new();
            (&f.2, st.icon(&f.2).is_some(), st.pal.dark).hash(&mut key);
            let moves = c.glide.map(|g| Move { to: g.to, since: g.since, time: g.time, k: g.k });
            Piece { serial: c.serial, window: f.0, size: f.1, moves, icon: (key.finish(), paint) }
        })
        .collect();
    let (face, edge, rim) = colours(st);
    let (ex, ey, far) = stage.eye();
    thumbs.stage(&Scene { at: corner, eye: (ex, ey, far), scale: k, radius: RADIUS * k, face, edge, rim, now }, &pieces)
}

#[cfg(test)]
#[path = "depth_pictures.rs"]
mod pictures;
