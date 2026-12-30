//! One screen: its two windows, the islands and whatever is open above them.
use crate::clips::Flight;
use crate::layout;
use crate::look;
use crate::state::*;
use crate::surface::{px, Cx, Place, Surface};
use crate::ui::{Ctx, Spot};
use crate::views;
use crate::win;
use smooth_compose::parts::{flat, glide, Frame, Lens};
use smooth_compose::play::{Away, Carrier, Held, Touch};
use smooth_compose::{Aurora, Backdrop, Bitmap, Gfx, Glass, GlassStyle, Layer, Shape, Thumbs};
use smooth_core::aurora;
use smooth_core::color::Color;
use smooth_core::config::{Edge, Island};
use smooth_core::float;
use smooth_core::{rect, Rect};
use smooth_motion::Motion;
use smooth_platform::horizon;
use smooth_platform::taskbar::{At, Strip};
use smooth_platform::util::Monitor;
use smooth_platform::wins::Landing;
use std::rc::Rc;
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Win32::System::WinRT::Composition::ICompositorDesktopInterop;
use windows::UI::Composition::Desktop::DesktopWindowTarget;
use windows::UI::Composition::*;

/// Something open on a screen.
#[derive(Clone, Debug, PartialEq)]
pub struct Panel {
    pub what: What,
    pub monitor: isize,
    /// What it belongs to: an island, a button, the point of a click.
    pub from: Rect,
}

/// A window taken from the bar by its picture, on its way to another place.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cargo {
    pub win: isize,
    /// The pointer, on the desktop, and where on the picture it holds it, in units of the interface.
    pub at: (i32, i32),
    pub grip: (f32, f32),
    /// The part of the desktop where letting go puts it back.
    pub home: Rect,
    /// Where it goes when it is let go now, if anywhere.
    pub to: Option<Landing>,
}

/// Which island a panel grows out of, if it does.
pub fn grows_from(st: &State, monitor: isize, w: &What) -> Option<Island> {
    match belongs_to(w) {
        // Under the pill that stands at the top the panel opens, and the pill stays.
        Some(Island::Pill) if layout::pill_on_top(st, monitor) => None,
        Some(Island::Status) if layout::signs_on_top(st, monitor) => None,
        i => i,
    }
}
/// The island a panel is opened from.
pub fn belongs_to(w: &What) -> Option<Island> {
    match w {
        What::Home | What::Start | What::Ask | What::Code | What::Clips | What::Shot | What::Update => Some(Island::Pill),
        What::Quick(_) => Some(Island::Status),
        _ => None,
    }
}
/// Whether it hangs below what stands at the top, while the bar is at the bottom.
pub fn hangs(st: &State, monitor: isize, w: &What) -> bool {
    match belongs_to(w) {
        Some(Island::Pill) => layout::pill_on_top(st, monitor),
        Some(Island::Status) => layout::signs_on_top(st, monitor),
        _ => false,
    }
}
pub fn in_the_middle(w: &What) -> bool {
    matches!(w, What::Settings(_) | What::Welcome(_) | What::Switcher)
}

/// How much of the bar a screen shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Here,
    /// Only the pill, because it has something to say.
    Pill,
    /// Nothing of it, but there is a panel in the middle of the screen.
    Panel,
    /// Nothing at all, and the window is gone too.
    Gone,
}

/// The small capsule the pill at the top shrinks to, in units of the interface, and how far it is from the edge.
pub const LINE: (f32, f32) = (176.0, 15.0);
pub const LINE_TOP: f32 = 1.0;
/// What decides about whether it is one.
#[derive(Clone, Copy, Debug, Default)]
pub struct Crowd {
    /// A window lies where the pill would be.
    pub under: bool,
    /// The pointer has rested on the line.
    pub peeked: bool,
    /// Something has come in: a message, a code, a screenshot, a reminder, the volume.
    pub told: bool,
    /// The microphone is open, something is said or asked, or a panel or menu of it is open.
    pub used: bool,
}
/// It only gets out of the way of a window, and only while it has nothing to show and nobody wants it.
pub fn thin(c: Crowd) -> bool {
    c.under && !(c.peeked || c.told || c.used)
}

/// So long the pointer may be off the large pill before it shrinks again, and so often it is looked whether it still is there.
pub const LINGER: Duration = Duration::from_millis(280);
pub const WATCH: u64 = 300;
/// What decides about whether the pill at the top, once it has grown under the pointer, stays large.
#[derive(Clone, Copy, Debug, Default)]
pub struct Touching {
    /// The pointer is on it.
    pub over: bool,
    /// A button is held, or its menu is open: it waits for the end of that.
    pub held: bool,
    /// Something takes its place, or it has no business there: a panel, a screenshot, a game, a film.
    pub barred: bool,
    /// It is the card, which waits a little longer before it goes.
    pub card: bool,
}
pub fn linger(card: bool) -> Duration {
    if card {
        Duration::from_millis(350)
    } else {
        LINGER
    }
}
/// Whether it stays, and since when the pointer has been away. `left`: what this said the last time.
pub fn stays(t: Touching, left: Option<Instant>, now: Instant) -> (bool, Option<Instant>) {
    match left {
        _ if t.barred => (false, None),
        _ if t.over || t.held => (true, None),
        Some(since) if now.saturating_duration_since(since) >= linger(t.card) => (false, None),
        since => (true, since.or(Some(now))),
    }
}
/// Whether a point is on the pill, counted from the middle of the upper edge of the screen. What is between it and the edge
/// belongs to it, and a little around it too, because it moves under the pointer.
pub fn within(pill: Rect, (x, y): (f32, f32)) -> bool {
    const AROUND: f32 = 6.0;
    x.abs() <= pill.w / 2.0 + AROUND && y <= pill.bottom() + AROUND
}

/// The Snipping Tool lays a window over the whole screen while it takes a picture or a film. Nothing of it is seen, and
/// what is to be in the picture is the pill as it was.
pub fn films(exe: &str) -> bool {
    let name = exe.rsplit(['/', '\\']).next().unwrap_or(exe);
    ["SnippingTool.exe", "ScreenClippingHost.exe"].iter().any(|n| name.eq_ignore_ascii_case(n))
}

/// What decides about that.
#[derive(Clone, Copy, Debug, Default)]
pub struct Scene {
    /// The bar is not wanted right now.
    pub away: bool,
    /// The pointer called it back.
    pub revealed: bool,
    /// Something belonging to the bar is open.
    pub used: bool,
    pub middle: bool,
    pub news: bool,
}
impl Side {
    pub fn of(s: Scene) -> Side {
        match s {
            _ if !s.away || s.revealed || s.used => Side::Here,
            _ if s.news => Side::Pill,
            _ if s.middle => Side::Panel,
            _ => Side::Gone,
        }
    }
    pub fn shows(self, i: Island) -> bool {
        match self {
            Side::Here => true,
            Side::Pill => i == Island::Pill,
            Side::Panel | Side::Gone => false,
        }
    }
}

#[derive(Default, Clone)]
pub struct Shown {
    pub panel: Option<Panel>,
    pub menu: Option<Panel>,
    pub tip: Option<Panel>,
    /// The colour preview outlives hover and the bar itself.
    pub picker: Option<Panel>,
    /// An island under the pointer while it is being dragged, and the pointer's place.
    pub held: Option<(Island, f32)>,
    pub cargo: Option<Cargo>,
}

/// The rows that are looked at, from the bar on: above the shadows of the islands, still in the last line of a window.
const FOOT: (f32, f32) = (13.0, 21.0);
/// So far the colour of a window goes on over its own last rows, in pixels. Browsers end in a grey line there.
const OVER: i32 = 2;

/// The frame that counts, and the one seen last. It has to be seen twice in a row, for the colours of the window before may
/// still be there. Once they lie on it nothing can be seen of it: it counts until its sides are gone.
fn frame_now((counts, last): (Option<usize>, Option<usize>), sides: bool, seen: Option<usize>) -> (Option<usize>, Option<usize>) {
    match counts {
        Some(_) if sides => (counts, last),
        Some(_) => (None, None),
        None if seen.is_some() && seen == last => (seen, seen),
        None => (None, seen),
    }
}

/// The layers of a screen, from the top.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Slot {
    Menu,
    Sheet,
    Pop,
    Bar(Island),
}

/// The one piece of glass the row stands on, and the thin lines between its parts.
struct Dock {
    glass: Glass,
    carrier: Carrier,
    lines: Vec<SpriteVisual>,
    rect: Rect,
}
/// How high a line on the dock is.
const LINE_HIGH: f32 = 28.0;

/// What makes the corners of a window that fills the screen round: the wallpaper over them, and a thin light along its edge.
struct Round {
    visual: ContainerVisual,
    corners: Vec<Layer>,
    ring: Frame,
    /// A window is there, and it fills the whole room.
    on: (bool, bool),
}

pub struct Overlay {
    pub m: Monitor,
    pub scale: f32,
    pub ctx: Ctx,
    pub show: isize,
    pub input: isize,
    gfx: Rc<Gfx>,
    _target: DesktopWindowTarget,
    /// The islands, and what opens above them.
    bars: ContainerVisual,
    panels: ContainerVisual,
    /// What lies behind the bar while a window stands on it: which one, and the colours it has lent.
    aurora: Aurora,
    backed: Option<isize>,
    floor: Vec<[f32; 3]>,
    /// The rows of the frame the window draws around itself, once it was seen twice. The colours run over it.
    frame: (Option<usize>, Option<usize>),
    /// What its light was painted for.
    lit: Option<(Color, (i32, i32), bool, u64)>,
    /// The dark strip is there instead, painted for this size.
    dark: Option<((i32, i32), bool, u64)>,
    /// Where something of ours is or was in front of the window's foot, and since when it has been closing.
    front: (Vec<(f32, f32)>, Option<Instant>),
    touch: Touch,
    style: GlassStyle,
    wall: Option<Layer>,
    lens: Lens,
    thumbs: Thumbs,
    thumbs_at: Option<Instant>,
    /// The cards of Alt+Tab in depth.
    deck: smooth_core::stack::Deck,
    strip: Option<Strip>,
    /// The other three edges, while windows float. Each needs a window of its own to hold it.
    sides: Vec<(isize, Strip)>,
    dock: Option<Dock>,
    round: Round,
    pub bar: Vec<(Island, Surface)>,
    /// What takes each of them over the edge and back.
    carriers: Vec<(Island, Carrier)>,
    pop: Option<Surface>,
    sheet: Option<Surface>,
    menu: Option<Surface>,
    tip: Option<Surface>,
    /// The picture under the pointer, and the outline and the shade of the place the window goes to.
    cargo: Option<Surface>,
    target: Option<[Frame; 2]>,
    leaving: Vec<(Surface, Option<Carrier>)>,
    /// Drag previews fading out after a drop, and when to remove them.
    fading_drags: Vec<(ContainerVisual, Instant)>,
    /// Only one screenshot can own the pill. Fading clipboard drags are independent.
    shot_flight: Option<ContainerVisual>,
    /// What is being dragged out of the stash.
    held: Option<Held>,
    region: Vec<(i32, i32, i32, i32, i32)>,
    pub side: Side,
    /// The pill at the top is only a line.
    pub thin: bool,
    /// The pill is out without the others, so it takes the middle of the screen.
    alone: bool,
    /// What was out of sight goes to its new place unseen.
    unseen: bool,
    /// Something is full screen here, and the edge belongs to it.
    kept_off: bool,
    hide_at: Option<Instant>,
}

impl Overlay {
    pub fn new(gfx: &Rc<Gfx>, st: &State, m: &Monitor) -> Result<Overlay> {
        let (show, input) = win::pair(m.x, m.y, m.w, m.h)?;
        Self::inside(gfx, st, m, show, input).inspect_err(|_| {
            win::destroy(input);
            win::destroy(show);
        })
    }
    fn inside(gfx: &Rc<Gfx>, st: &State, m: &Monitor, show: isize, input: isize) -> Result<Overlay> {
        let scale = m.scale * st.cfg.general.size.factor();
        let c = &gfx.compositor;
        // Not the topmost layer: live pictures of windows go above it.
        let target = unsafe { c.cast::<ICompositorDesktopInterop>()?.CreateDesktopWindowTarget(smooth_platform::util::hwnd(show), false)? };
        let root = c.CreateContainerVisual()?;
        target.SetRoot(&root)?;
        let (bars, panels) = (c.CreateContainerVisual()?, c.CreateContainerVisual()?);
        let glow = st.pal.accent;
        let touch = Touch::new(gfx, (620.0 * scale, 150.0 * scale), glow.alpha(0.55))?;
        let aurora = Aurora::new(gfx)?;
        let round = Round { visual: c.CreateContainerVisual()?, corners: vec![], ring: Frame::new(gfx, (m.w as f32, m.h as f32), 1.0, Color::WHITE.alpha(0.13))?, on: (false, false) };
        round.visual.Children()?.InsertAtTop(&round.ring.visual)?;
        root.Children()?.InsertAtTop(&round.visual)?;
        root.Children()?.InsertAtTop(&aurora.visual)?;
        root.Children()?.InsertAtTop(&touch.visual)?;
        root.Children()?.InsertAtTop(&bars)?;
        root.Children()?.InsertAtTop(&panels)?;
        let o = Overlay {
            ctx: Ctx { apps: 0, monitor: m.id, w: m.w as f32 / scale, h: m.h as f32 / scale },
            m: m.clone(),
            scale,
            show,
            input,
            gfx: gfx.clone(),
            _target: target,
            bars,
            panels,
            aurora,
            backed: None,
            floor: vec![],
            frame: (None, None),
            lit: None,
            dark: None,
            front: (vec![], None),
            touch,
            style: GlassStyle::new(gfx, Backdrop::Solid, scale, Self::shadow(st))?,
            wall: None,
            lens: Lens::new(gfx)?,
            thumbs: Thumbs::new(gfx, show),
            thumbs_at: None,
            deck: Default::default(),
            strip: None,
            sides: vec![],
            dock: None,
            round,
            bar: vec![],
            carriers: vec![],
            pop: None,
            sheet: None,
            menu: None,
            tip: None,
            cargo: None,
            target: None,
            leaving: vec![],
            fading_drags: vec![],
            shot_flight: None,
            held: None,
            region: vec![],
            side: Side::Here,
            thin: false,
            alone: false,
            unseen: false,
            kept_off: false,
            hide_at: None,
        };
        win::visible(show, true);
        win::visible(input, true);
        Ok(o)
    }
    fn shadow(st: &State) -> f32 {
        if st.pal.dark {
            0.85
        } else {
            0.55
        }
    }
    /// Pixels of the window as units of the interface.
    pub fn point(&self, x: i32, y: i32) -> (f32, f32) {
        (x as f32 / self.scale, y as f32 / self.scale)
    }

    /// Glass made of a blurred picture of the wallpaper; `None` for live blur or a plain colour.
    pub fn restyle(&mut self, st: &State, motion: Motion, solid: bool, wall: Option<&Rc<Bitmap>>) -> Result<()> {
        let backdrop = match wall {
            _ if solid => Backdrop::Solid,
            Some(b) => {
                let l = self.gfx.layer()?;
                l.paint(b.w as f32, b.h as f32, 1.0, |p| p.image(b, p.area(), 0.0, 1.0))?;
                l.stretch()?;
                let brush = l.brush().cast()?;
                self.wall = Some(l);
                Backdrop::Wallpaper(brush)
            }
            None => Backdrop::Live,
        };
        self.style = GlassStyle::new(&self.gfx, backdrop, self.scale, Self::shadow(st))?;
        let cx = Cx { gfx: &self.gfx, st, motion, ctx: self.ctx, scale: self.scale, lens: &self.lens };
        for s in self.bar.iter_mut().map(|b| &mut b.1).chain([&mut self.pop, &mut self.sheet, &mut self.menu, &mut self.tip, &mut self.cargo].into_iter().flatten()) {
            s.redo(&cx, &self.style)?;
        }
        if let (Some(d), Some(skin)) = (&self.dock, look::dock(st)) {
            d.glass.style(&self.style, &st.pal, &skin)?;
        }
        self.target = None;
        // The colours may be others now, or the graphics device.
        self.lit = None;
        self.floor.clear();
        Ok(())
    }

    /// The strip kept free for the bar, on the desktop: `left, top, right, bottom`.
    pub fn kept(&self, st: &State) -> (i32, i32, i32, i32) {
        let (m, h) = (&self.m, (layout::strip(st) * self.scale).round() as i32);
        match st.cfg.bar.edge {
            Edge::Bottom => (m.x, m.y + m.h - h, m.x + m.w, m.y + m.h),
            Edge::Top => (m.x, m.y, m.x + m.w, m.y + h),
        }
    }
    /// The rows at the foot of the window that stands on the bar. The colours come from the far ones, just far enough up that
    /// no shadow of an island falls on them.
    pub fn foot(&self, st: &State) -> horizon::Ask {
        let (l, t, r, b) = self.kept(st);
        let k = |v: f32| (v * self.scale).round() as i32;
        let (h, far, top) = (k(FOOT.1).min(64), k(FOOT.1 - FOOT.0).clamp(4, 32), st.cfg.bar.edge == Edge::Top);
        horizon::Ask { monitor: self.m.id, rows: (l, if top { b } else { t - h }, r - l, h), far, top }
    }
    /// Where something of ours is in front of those rows, along the screen from 0 to 1. `near`: the pointer is at the bar,
    /// and apps grow under it.
    fn in_front(&self, st: &State, near: bool) -> Vec<(f32, f32)> {
        const SHADOW: f32 = 26.0;
        if self.held.is_some() || self.shot_flight.is_some() || !self.fading_drags.is_empty() {
            return vec![(0.0, 1.0)];
        }
        let (y0, y1) = match st.cfg.bar.edge {
            Edge::Bottom => (self.ctx.h - layout::strip(st) - FOOT.1, self.ctx.h - layout::strip(st) - FOOT.0),
            Edge::Top => (layout::strip(st) + FOOT.0, layout::strip(st) + FOOT.1),
        };
        // The one at the top grows far away from there.
        let up_there = |i: Island| layout::up_there(st, self.m.id, i);
        let grown = self.bar.iter().filter(|(i, s)| !up_there(*i) && (s.rect.h > look::of(st).pill + 0.5 || near && st.cfg.bar.magnify && *i == Island::Apps)).map(|b| &b.1);
        let above = [&self.pop, &self.sheet, &self.menu, &self.tip, &self.cargo].into_iter().flatten().chain(self.leaving.iter().map(|l| &l.0)).filter(|s| s.rect.y - SHADOW < y1 && s.rect.bottom() + SHADOW > y0);
        grown.chain(above).map(|s| ((s.rect.x - SHADOW) / self.ctx.w, (s.rect.right() + SHADOW) / self.ctx.w)).collect()
    }
    /// A window stands on the bar, or none does. `true` when it is another one than before.
    pub fn back(&mut self, st: &State, motion: Motion, window: Option<isize>) -> bool {
        if self.backed == window {
            return false;
        }
        let was = std::mem::replace(&mut self.backed, window);
        self.frame = (None, None);
        if window.is_none() {
            self.floor.clear();
            let _ = self.aurora.show(false, motion.popover());
            return false;
        }
        let _ = self.lay(st);
        if was.is_some() {
            let _ = self.aurora.flow(motion.drift());
        }
        true
    }
    /// One dark strip behind the bar, whatever stands above it.
    pub fn dark(&mut self, st: &State, motion: Motion, on: bool) -> Result<()> {
        if !on {
            if self.dark.take().is_some() {
                self.aurora.show(false, motion.popover())?;
            }
            return Ok(());
        }
        let (l, t, r, b) = self.kept(st);
        let (w, h, top) = (r - l, b - t, st.cfg.bar.edge == Edge::Top);
        let now = ((w, h), top, self.gfx.generation());
        if self.dark == Some(now) {
            return Ok(());
        }
        // What another setting has left there goes, and so does its light.
        (self.backed, self.lit) = (None, None);
        self.floor.clear();
        self.aurora.place((t - self.m.y) as f32, w as f32, h as f32)?;
        self.aurora.strength(0.0, Duration::ZERO)?;
        self.aurora.ground(&*Bitmap::new(16, h as u32, aurora::dark(16, h as usize, top)), motion.melt())?;
        self.aurora.show(true, motion.popover())?;
        self.dark = Some(now);
        Ok(())
    }
    pub fn backed(&self) -> bool {
        self.backed.is_some()
    }
    /// What the colours of a window cover: the strip, and the line it ends with.
    fn floor_at(&self, st: &State) -> (i32, i32, i32, i32) {
        let (l, t, r, b) = self.kept(st);
        let over = self.frame.0.map_or(OVER, |n| n as i32);
        match st.cfg.bar.edge {
            Edge::Bottom => (l, t - over, r, b),
            Edge::Top => (l, t, r, b + over),
        }
    }
    /// Paint the light, unless it is there already.
    fn lay(&mut self, st: &State) -> Result<()> {
        let (l, t, r, b) = self.floor_at(st);
        let (w, h, top) = (r - l, b - t, st.cfg.bar.edge == Edge::Top);
        let now = (st.pal.accent, (w, h), top, self.gfx.generation());
        if self.lit == Some(now) {
            return Ok(());
        }
        self.aurora.place((t - self.m.y) as f32, w as f32, h as f32)?;
        // A quarter of the width is plenty for something this soft.
        let small = (w as u32 / 4).max(64);
        let layers = [0, 1].map(|i| Bitmap::new(small, h as u32, aurora::light(st.pal.accent, i, small as usize, h as usize, top)));
        self.aurora.light([&layers[0], &layers[1]])?;
        self.lit = Some(now);
        Ok(())
    }
    /// The colours at the foot of the window have been looked up. Returns when to look again, if it is too early for others.
    pub fn colours(&mut self, st: &State, motion: Motion, seen: &horizon::Row, near: bool) -> Result<Option<Instant>> {
        let row = &seen.colours[..];
        if self.backed.is_none() || row.is_empty() {
            return Ok(None);
        }
        let before = self.frame.0;
        self.frame = frame_now(self.frame, seen.framed, seen.frame);
        if self.frame.0 != before {
            self.floor.clear();
        }
        let mut hidden = self.in_front(st, near);
        // What has just closed is still on its way out, and the picture is a little older than this moment.
        if self.front.1.is_none_or(|t| t.elapsed() < Duration::from_millis(700)) {
            hidden.extend(&self.front.0);
        }
        let Some(g) = aurora::ground(row, &hidden).map(aurora::settled) else { return Ok(None) };
        if self.aurora.shown() && aurora::apart(&g, &self.floor) < 2.5 {
            return Ok(None);
        }
        if let Some(t) = self.aurora.busy() {
            return Ok(Some(t));
        }
        self.lay(st)?;
        let (_, t, _, b) = self.floor_at(st);
        let (h, dead) = ((b - t) as usize, aurora::dead(&g));
        let p = aurora::floor(&g, h, st.cfg.bar.edge == Edge::Top);
        self.aurora.ground(&*Bitmap::new(g.len() as u32, h as u32, p), motion.melt())?;
        self.aurora.strength(aurora::strength(dead), motion.melt())?;
        self.floor = g;
        if !self.aurora.shown() {
            self.aurora.show(true, motion.popover())?;
            self.aurora.flow(motion.drift())?;
        }
        Ok(None)
    }

    /// Where the pill at the top stands when it is all there, on the desktop: `left, top, right, bottom`. `None`: it is not
    /// on this screen.
    pub fn crown(&self, st: &State) -> Option<(i32, i32, i32, i32)> {
        // In a strip of its own nothing lies under it.
        if !layout::pill_on_top(st, self.m.id) || layout::signs_on_top(st, self.m.id) {
            return None;
        }
        let (w, h) = views::bar::at_rest(st, &self.gfx.shared, self.ctx, Island::Pill);
        let k = |v: f32| (v * self.scale).round() as i32;
        let x = self.m.x + self.m.w / 2;
        Some((x - k(w) / 2, self.m.y + k(layout::TOP), x + k(w) / 2, self.m.y + k(layout::TOP + h)))
    }

    /// Keep maximised windows off the bar.
    pub fn reserve(&mut self, st: &State, on: bool) {
        // The other edge, and with windows that float the two sides.
        let sides = if !on { 0 } else if look::floats(st) { 3 } else { layout::signs_on_top(st, self.m.id) as usize };
        if self.sides.len() > sides {
            self.free_sides();
        }
        if !on {
            self.strip = None;
            return;
        }
        let height = (layout::strip(st) * self.scale).round() as i32;
        let (own, other) = if st.cfg.bar.edge == Edge::Top { (At::Top, At::Bottom) } else { (At::Bottom, At::Top) };
        self.strip.get_or_insert_with(|| Strip::new(self.show, win::STRIP)).set(&self.m, own, height);
        while self.sides.len() < sides {
            let Ok(h) = win::holder() else { return };
            self.sides.push((h, Strip::new(h, win::STRIP)));
        }
        for ((_, s), (at, high)) in self.sides.iter().zip([(other, self.over(st)), (At::Left, self.gap()), (At::Right, self.gap())]) {
            s.set(&self.m, at, high);
        }
    }
    fn free_sides(&mut self) {
        for (h, s) in std::mem::take(&mut self.sides) {
            drop(s);
            win::destroy(h);
        }
    }
    fn gap(&self) -> i32 {
        (float::GAP * self.scale).round() as i32
    }
    /// What windows leave free at the edge where the bar is not.
    fn over(&self, st: &State) -> i32 {
        if layout::signs_on_top(st, self.m.id) { (layout::CROWN * self.scale).round() as i32 } else { self.gap() }
    }
    /// Where a window that fills the screen floats on it, in pixels, and how round it is.
    pub fn room(&self, st: &State) -> Option<crate::jobs::Room> {
        if !look::floats(st) {
            return None;
        }
        let (g, h) = (self.gap(), (layout::strip(st) * self.scale).round() as i32);
        let (t, b) = if st.cfg.bar.edge == Edge::Top { (h, self.m.h - g) } else { (self.over(st), self.m.h - h) };
        Some(((g, t, self.m.w - g, b), (float::ROUND * self.scale).round() as i32))
    }
    /// The wallpaper for the four corners.
    pub fn corners(&mut self, st: &State, pictures: Option<&[Rc<Bitmap>; 4]>) -> Result<()> {
        for l in std::mem::take(&mut self.round.corners) {
            self.round.visual.Children()?.Remove(&l.visual)?;
        }
        let (Some(((l, t, r, b), q)), Some(pictures)) = (self.room(st), pictures) else { return self.rounded(false, false) };
        if pictures.iter().any(|p| p.w as i32 != q) {
            return self.rounded(false, false);
        }
        for (p, (x, y)) in pictures.iter().zip([(l, t), (r - q, t), (l, b - q), (r - q, b - q)]) {
            let one = self.gfx.layer()?;
            one.paint(q as f32, q as f32, 1.0, |d| d.image(p, d.area(), 0.0, 1.0))?;
            one.visual.SetSize(windows_numerics::Vector2 { X: q as f32, Y: q as f32 })?;
            glide(&one.visual, x as f32, y as f32, None)?;
            self.round.visual.Children()?.InsertAtBottom(&one.visual)?;
            self.round.corners.push(one);
        }
        let on = std::mem::take(&mut self.round.on);
        self.round.ring.go(rect(l as f32, t as f32, (r - l) as f32, (b - t) as f32), q as f32, None, Duration::ZERO)?;
        self.round.visual.SetOpacity(0.0)?;
        self.rounded(on.0, on.1)
    }
    /// A window stands on the bar, and it fills all of the room.
    pub fn rounded(&mut self, on: bool, whole: bool) -> Result<()> {
        let on = on && !self.round.corners.is_empty();
        if std::mem::replace(&mut self.round.on, (on, whole)) != (on, whole) {
            self.round.visual.SetOpacity(if on { 1.0 } else { 0.0 })?;
            self.round.ring.visual.SetOpacity(if whole { 1.0 } else { 0.0 })?;
        }
        Ok(())
    }
    /// The dock follows the row.
    fn dock(&mut self, st: &State, motion: Motion, places: &[(Island, Rect)], on: Option<smooth_motion::Spring>, stow: bool) -> Result<()> {
        let (Some((r, lines)), Some(skin)) = (layout::dock(st, self.ctx, places), look::dock(st)) else {
            if let Some(d) = self.dock.take() {
                self.bars.Children()?.Remove(&d.carrier.visual)?;
            }
            return Ok(());
        };
        let shape = Shape { rect: px(r, self.scale), radius: look::DOCK_ROUND * self.scale };
        let on = on.filter(|_| self.dock.is_some());
        if self.dock.is_none() {
            let glass = Glass::new(&self.gfx, (self.m.w as f32, self.m.h as f32))?;
            glass.style(&self.style, &st.pal, &skin)?;
            glass.set_anchor(0.5, if st.cfg.bar.edge == Edge::Bottom { 1.0 } else { 0.0 })?;
            glass.move_to(shape, None)?;
            let carrier = Carrier::new(&self.gfx, &glass)?;
            self.bars.Children()?.InsertAtBottom(&carrier.visual)?;
            if stow {
                carrier.stow()?;
            }
            glass.show()?;
            self.dock = Some(Dock { glass, carrier, lines: vec![], rect: r });
        }
        let k = self.scale;
        let Some(d) = &mut self.dock else { return Ok(()) };
        d.glass.tone(&skin, motion.melt())?;
        d.glass.move_to(shape, on)?;
        d.rect = r;
        while d.lines.len() > lines.len() {
            if let Some(v) = d.lines.pop() {
                d.glass.content.Children()?.Remove(&v)?;
            }
        }
        for (n, x) in lines.into_iter().enumerate() {
            let (x, y) = ((x * k).round(), ((r.cy() - LINE_HIGH / 2.0) * k).round());
            match d.lines.get(n) {
                Some(v) => glide(v, x, y, on)?,
                None => {
                    let v = flat(&self.gfx.compositor, rect(x, y, 1.0, (LINE_HIGH * k).round()), Color::WHITE.alpha(0.20))?;
                    d.glass.content.Children()?.InsertAtTop(&v)?;
                    d.lines.push(v);
                }
            }
        }
        Ok(())
    }
    /// The part of the monitor the bar needs, down to the edge: `left, top, right, bottom`.
    pub fn area(&self, st: &State) -> (i32, i32, i32, i32) {
        let (m, h) = (&self.m, (layout::reach(st) * self.scale).round() as i32);
        match st.cfg.bar.edge {
            Edge::Bottom => (m.x, m.y + m.h - h, m.x + m.w, m.y + m.h),
            Edge::Top => (m.x, m.y, m.x + m.w, m.y + h),
        }
    }
    pub fn forget_strip(&mut self) {
        self.strip = None;
        self.free_sides();
    }

    /// Bring everything on this screen in line with the state.
    pub fn refresh(&mut self, st: &State, motion: Motion, shown: &Shown, dirty: u32) -> Result<()> {
        let sh = self.gfx.shared.clone();
        let mine = |p: &Option<Panel>| p.clone().filter(|p| p.monitor == self.m.id);
        let (panel, menu, tip) = (mine(&shown.panel), mine(&shown.menu), mine(&shown.picker).or_else(|| mine(&shown.tip)));
        let grown = panel.as_ref().and_then(|p| Some((grows_from(st, self.m.id, &p.what)?, views::size(st, &sh, self.ctx, &p.what))));
        let mut places = layout::islands(st, &sh, &mut self.ctx, grown);
        if self.alone {
            if let Some(p) = places.iter_mut().find(|p| p.0 == Island::Pill) {
                p.1.x = ((self.ctx.w - p.1.w) / 2.0).round();
            }
        }
        let thin = self.thin && layout::pill_on_top(st, self.m.id);
        if let Some(p) = places.iter_mut().find(|p| thin && p.0 == Island::Pill) {
            p.1 = rect(((self.ctx.w - LINE.0) / 2.0).round(), LINE_TOP, LINE.0, LINE.1);
        }
        if let Some((i, x)) = shown.held {
            if let Some(p) = places.iter_mut().find(|p| p.0 == i) {
                p.1.x = x - p.1.w / 2.0;
            }
        }
        let bottom = st.cfg.bar.edge == Edge::Bottom;
        let edge = if bottom { (0.5, 1.0) } else { (0.5, 0.0) };
        let cx = Cx { gfx: &self.gfx, st, motion, ctx: self.ctx, scale: self.scale, lens: &self.lens };
        let size = (self.m.w as f32, self.m.h as f32);
        let first = self.bar.is_empty();
        let unseen = std::mem::take(&mut self.unseen);

        let under = places.clone();
        let mut old = std::mem::take(&mut self.bar);
        // No panel is open or on its way back: only the pill changes its width, and the others make room in the same time.
        let row = panel.is_none() && old.iter().all(|b| matches!(b.1.what, What::Island(_)));
        // What goes wrong on one island must not take the others along: Start is one of them.
        let mut trouble = None;
        for (i, r) in &places {
            let what = panel.as_ref().map(|p| &p.what).filter(|w| grows_from(st, self.m.id, w) == Some(*i)).cloned().unwrap_or(if thin && *i == Island::Pill { What::Line } else { What::Island(*i) });
            match old.iter().position(|b| b.0 == *i) {
                Some(k) => {
                    let (_, mut s) = old.remove(k);
                    let held = shown.held.is_some_and(|h| h.0 == *i);
                    let opens = matches!(s.what, What::Island(_)) && !matches!(what, What::Island(_));
                    // The pill under the pointer.
                    let swells = s.swells(&cx, &what, *r);
                    // Growing swings a little, going back does not.
                    let spring = match panel {
                        _ if held || unseen => None,
                        _ if swells => s.swell(motion, *r, st.cfg.bar.island),
                        _ if matches!(what, What::Island(Island::Pill)) && crate::turns::still(st, motion.style) => None,
                        None if row => motion.stretch(),
                        None if r.w <= s.rect.w && r.h <= s.rect.h => motion.retreat(),
                        _ => motion.panel(),
                    };
                    if let Err(e) = s.update(&cx, &what, *r, dirty, spring) {
                        trouble.get_or_insert(e);
                    }
                    if opens || held {
                        s.glass.lift(0.0, motion.feedback())?;
                        // Panels lie above the other islands.
                        if let Some((_, c)) = self.carriers.iter().find(|c| c.0 == *i) {
                            self.bars.Children()?.Remove(&c.visual)?;
                            self.bars.Children()?.InsertAtTop(&c.visual)?;
                        }
                    }
                    if *i == Island::Apps {
                        s.page.turn(&cx, panel.as_ref().is_some_and(|p| p.what == What::Start))?;
                    }
                    self.bar.push((*i, s));
                }
                None => {
                    // The one at the top hangs from its upper edge.
                    let edge = if layout::up_there(st, self.m.id, *i) { (0.5, 0.0) } else { edge };
                    let s = match Surface::new(&cx, &self.style, size, &what, *r, edge) {
                        Ok(s) => s,
                        Err(e) => {
                            trouble.get_or_insert(e);
                            continue;
                        }
                    };
                    let c = Carrier::new(&self.gfx, &s.glass)?;
                    self.bars.Children()?.InsertAtTop(&c.visual)?;
                    if first || !self.side.shows(*i) {
                        c.stow()?;
                        s.glass.show()?;
                    } else {
                        s.glass.pop_in(px(*r, self.scale).center_point(), motion.popover())?;
                    }
                    self.carriers.push((*i, c));
                    self.bar.push((*i, s));
                }
            }
        }
        for (i, s) in old {
            s.glass.pop_out(motion.popover())?;
            let c = self.carriers.iter().position(|c| c.0 == i).map(|k| self.carriers.remove(k).1);
            self.leaving.push((s, c));
        }

        let on = match panel {
            _ if unseen => None,
            None if row => motion.stretch(),
            None => motion.retreat(),
            Some(_) => motion.panel(),
        };
        if let Err(e) = self.dock(st, motion, &under, on, first || !self.side.shows(Island::Apps)) {
            trouble.get_or_insert(e);
        }
        if first {
            self.carry(st, motion, None, |i| self.side.shows(i).then_some(true));
        }
        let cx = Cx { gfx: &self.gfx, st, motion, ctx: self.ctx, scale: self.scale, lens: &self.lens };

        // What floats: at most one popover, one sheet, one menu, one tooltip.
        let floating = |p: &Option<Panel>, sheet: bool| p.clone().filter(|p| grows_from(st, self.m.id, &p.what).is_none() && in_the_middle(&p.what) == sheet);
        let apps = places.iter().find(|i| i.0 == Island::Apps && st.cfg.bar.magnify).map(|i| i.1);
        let rect_of = |p: &Panel| {
            let s = views::size(st, &sh, cx.ctx, &p.what);
            match &p.what {
                w if in_the_middle(w) => layout::middle(cx.ctx, s),
                What::Menu(_) => layout::at(st, cx.ctx, p.from.x, p.from.y, s),
                // Magnified apps reach above the bar.
                What::Tip(_) => layout::above(st, cx.ctx, p.from, s, if apps.is_some_and(|a| a.contains(p.from.cx(), p.from.cy())) { 19.0 } else { 9.0 }),
                _ => layout::above(st, cx.ctx, p.from, s, 10.0),
            }
        };
        let slots = [(&mut self.pop, floating(&panel, false), edge), (&mut self.sheet, floating(&panel, true), (0.5, 0.5)), (&mut self.menu, menu, (0.0, 0.0)), (&mut self.tip, tip, edge)];
        for (slot, want, anchor) in slots {
            match (slot.as_mut(), want) {
                (Some(s), Some(p)) => {
                    let r = rect_of(&p);
                    let jump = matches!(p.what, What::Menu(_)) && s.what != p.what;
                    s.update(&cx, &p.what, r, dirty, if jump { None } else { motion.follow().filter(|_| s.what == p.what).or(motion.panel()) })?;
                }
                (None, Some(p)) => {
                    let r = rect_of(&p);
                    // What hangs under the pill grows out of its own top edge.
                    let hangs = hangs(st, self.m.id, &p.what);
                    let (anchor, bottom) = if hangs && anchor == edge { ((0.5, 0.0), false) } else { (anchor, bottom) };
                    let s = Surface::new(&cx, &self.style, size, &p.what, r, anchor)?;
                    self.panels.Children()?.InsertAtTop(&s.glass.root)?;
                    let at = match &p.what {
                        What::Menu(_) => (p.from.x, p.from.y),
                        _ if anchor == (0.5, 0.5) => (r.cx(), r.cy()),
                        _ => (p.from.cx(), if bottom { r.bottom() } else { r.y }),
                    };
                    let time = if p.what == What::Switcher { motion.popover().mul_f32(0.6) } else { motion.popover() };
                    s.glass.pop_in((at.0 * self.scale, at.1 * self.scale), time)?;
                    *slot = Some(s);
                }
                (Some(_), None) => {
                    let s = slot.take().unwrap();
                    s.glass.pop_out(motion.popover().mul_f32(0.8))?;
                    self.leaving.push((s, None));
                }
                (None, None) => {}
            }
        }
        self.haul(st, motion, shown.cargo.as_ref(), dirty)?;
        if self.cargo.is_none() {
            self.pictures(motion);
        }
        // Not after a while like the pictures of the grid: a held Tab would never let them appear.
        let stage = self.sheet.as_ref().and_then(|s| Some((s.rect, s.page.out.stage?)));
        // Where it cannot be done the icons, the name and the keys are still all there.
        let _ = crate::depth::show(&mut self.thumbs, &mut self.deck, st, self.ctx, stage, self.scale);
        self.mask(st);
        let front = self.in_front(st, false);
        if !front.is_empty() {
            self.front = (front, None);
        } else if self.front.1.is_none() && !self.front.0.is_empty() {
            self.front.1 = Some(Instant::now());
        }
        trouble.map_or(Ok(()), Err)
    }

    /// The picture of a carried window, if any of it is on this screen.
    fn card(&self, c: &Cargo) -> Option<Rect> {
        let (x, y) = self.point(c.at.0 - self.m.x, c.at.1 - self.m.y);
        let (w, h) = views::widgets::PREVIEW;
        let r = rect(x - c.grip.0, y - c.grip.1, w, h);
        (r.right() > 0.0 && r.x < self.ctx.w && r.bottom() > 0.0 && r.y < self.ctx.h).then_some(r)
    }
    pub fn concerns(&self, c: &Cargo) -> bool {
        c.to.is_some_and(|l| l.monitor == self.m.id) || self.card(c).is_some()
    }
    /// The pointer moves with a window, or without one again. Screens next to each other each show
    /// their part of the picture.
    pub fn haul(&mut self, st: &State, motion: Motion, cargo: Option<&Cargo>, dirty: u32) -> Result<()> {
        if cargo.is_none() && self.cargo.is_none() && self.target.is_none() {
            return Ok(());
        }
        let cx = Cx { gfx: &self.gfx, st, motion, ctx: self.ctx, scale: self.scale, lens: &self.lens };
        let size = (self.m.w as f32, self.m.h as f32);
        let card = cargo.and_then(|c| Some((What::Carried(c.win), self.card(c)?)));
        match (self.cargo.as_mut(), &card) {
            (Some(s), Some((what, r))) => s.update(&cx, what, *r, dirty, None)?,
            (None, Some((what, r))) => {
                // At once: it takes the place of what the pointer was on.
                let s = Surface::new(&cx, &self.style, size, what, *r, (0.0, 0.0))?;
                self.panels.Children()?.InsertAtTop(&s.glass.root)?;
                s.glass.show()?;
                self.cargo = Some(s);
            }
            (Some(_), None) => {
                let s = self.cargo.take().unwrap();
                s.glass.pop_out(motion.popover())?;
                self.leaving.push((s, None));
                self.thumbs.clear();
            }
            (None, None) => {}
        }
        if self.cargo.is_some() {
            self.thumbs_at = None;
            let list = self.wanted_pictures();
            self.thumbs.show(&list, 9.0 * self.scale);
        }

        let k = self.scale;
        let to = cargo.and_then(|c| c.to).filter(|l| l.monitor == self.m.id).map(|l| l.seen.offset(-self.m.x as f32, -self.m.y as f32).inset(3.0 * k, 3.0 * k));
        match (to, &self.target) {
            (Some(to), t) => {
                if t.is_none() {
                    let accent = st.pal.accent;
                    let f = [Frame::new(&self.gfx, size, (2.0 * k).round(), accent)?, Frame::new(&self.gfx, size, 0.0, accent.alpha(0.12))?];
                    for f in &f {
                        self.panels.Children()?.InsertAtBottom(&f.visual)?;
                    }
                    self.target = Some(f);
                }
                for f in self.target.iter().flatten() {
                    // It opens out of the picture.
                    if let (None, Some((_, r))) = (f.at(), &card) {
                        f.go(px(*r, k), 15.0 * k, None, motion.popover())?;
                    }
                    f.go(to, 11.0 * k, motion.follow(), motion.popover())?;
                }
            }
            (None, Some(t)) => {
                for f in t {
                    f.hide(motion.popover())?;
                }
            }
            (None, None) => {}
        }
        Ok(())
    }
    /// The open popover and what is between it and the edge, on the desktop.
    pub fn nest(&self, st: &State) -> Option<Rect> {
        let r = self.pop.as_ref()?.rect;
        let up = st.cfg.bar.edge == Edge::Bottom && !(layout::pill_on_top(st, self.m.id) && r.y < self.ctx.h / 2.0);
        let r = if up { rect(r.x, r.y, r.w, self.ctx.h - r.y) } else { rect(r.x, 0.0, r.w, r.bottom()) };
        Some(px(r, self.scale).offset(self.m.x as f32, self.m.y as f32))
    }
    /// Live pictures of windows belong to the compositor, not to our glass, so they are placed by hand.
    fn pictures(&mut self, motion: Motion) {
        if self.sheet.as_ref().is_some_and(|s| s.page.out.stage.is_some()) {
            self.thumbs_at = None;
            return;
        }
        let list = self.wanted_pictures();
        if list.is_empty() {
            self.thumbs.clear();
            self.thumbs_at = None;
        } else {
            self.thumbs_at = Some(Instant::now() + if self.sheet.is_some() { motion.content_out() / 2 } else { motion.popover() });
        }
    }
    fn wanted_pictures(&self) -> Vec<(isize, Rect)> {
        let k = self.scale;
        [&self.sheet, &self.pop, &self.cargo].into_iter().flatten().flat_map(|s| s.page.out.thumbs.iter().map(move |(h, r)| (*h, px(r.offset(s.rect.x, s.rect.y), k)))).collect()
    }

    /// Take clicks exactly where there is glass.
    fn mask(&mut self, st: &State) {
        let k = self.scale;
        let mut v: Vec<_> = vec![];
        if self.side != Side::Here && !self.kept_off {
            // A thread at the edge brings the bar back.
            let strip = (2.0 * k).round().max(2.0) as i32;
            let y = if st.cfg.bar.edge == Edge::Bottom { self.m.h - strip } else { 0 };
            v.push((0, y, self.m.w, y + strip, 0));
        }
        if let Some(d) = self.dock.as_ref().filter(|_| self.side.shows(Island::Apps)) {
            let r = px(d.rect, k);
            v.push((r.x as i32, r.y as i32, r.right() as i32, r.bottom() as i32, (look::DOCK_ROUND * k) as i32));
        }
        let resting: Vec<_> = self.bar.iter().filter(|b| self.side.shows(b.0) && matches!(b.1.what, What::Island(_))).map(|b| (b.0, b.1.rect)).collect();
        for (i, r) in resting {
            let r = px(self.to_the_edge(st, i, r), k);
            v.push((r.x as i32, r.y as i32, r.right() as i32, r.bottom() as i32, 0));
        }
        for s in self.bar.iter().filter(|b| self.side.shows(b.0)).map(|b| &b.1).chain([&self.pop, &self.sheet, &self.menu].into_iter().flatten()) {
            let r = px(s.rect, k);
            v.push((r.x as i32, r.y as i32, r.right() as i32, r.bottom() as i32, (look::corner(st, self.ctx.monitor, &s.what, s.rect.h) * k) as i32));
        }
        if v != self.region {
            win::region(self.input, &v);
            self.region = v;
        }
    }

    /// The part between the middle of an island and the edge of the screen. It belongs to the island
    /// too: the edge is easy to hit, and the pointer is there when it has called the bar.
    fn to_the_edge(&self, st: &State, i: Island, r: Rect) -> Rect {
        if i == Island::Desktop {
            // Thrown into the corner without looking, the pointer has to land on it.
            let (x, w) = (r.x - 4.0, self.ctx.w - r.x + 4.0);
            return match st.cfg.bar.edge {
                Edge::Bottom => rect(x, r.y, w, self.ctx.h - r.y),
                Edge::Top => rect(x, 0.0, w, r.bottom()),
            };
        }
        if i == Island::Signs {
            return rect(r.x, 0.0, self.ctx.w - r.x, r.cy());
        }
        if layout::up_there(st, self.m.id, i) {
            return rect(r.x, 0.0, r.w, r.cy());
        }
        match st.cfg.bar.edge {
            Edge::Bottom => rect(r.x, r.cy(), r.w, self.ctx.h - r.cy()),
            Edge::Top => rect(r.x, 0.0, r.w, r.cy()),
        }
    }

    /// The places whose list changed under its chrome since anyone asked.
    pub fn swapped(&mut self) -> Vec<Slot> {
        let mut out = vec![];
        for (i, s) in &mut self.bar {
            if std::mem::take(&mut s.swapped) {
                out.push(Slot::Bar(*i));
            }
        }
        for (slot, s) in [(Slot::Pop, &mut self.pop), (Slot::Sheet, &mut self.sheet), (Slot::Menu, &mut self.menu)] {
            if let Some(s) = s {
                if std::mem::take(&mut s.swapped) {
                    out.push(slot);
                }
            }
        }
        for s in [&mut self.tip, &mut self.cargo].into_iter().flatten() {
            s.swapped = false;
        }
        out
    }
    pub fn surface(&self, s: Slot) -> Option<&Surface> {
        match s {
            Slot::Menu => self.menu.as_ref(),
            Slot::Sheet => self.sheet.as_ref(),
            Slot::Pop => self.pop.as_ref(),
            Slot::Bar(i) => self.bar.iter().find(|b| b.0 == i).map(|b| &b.1),
        }
    }
    /// Do something to a surface that may paint.
    pub fn with<R>(&mut self, st: &State, motion: Motion, s: Slot, f: impl FnOnce(&Cx, &mut Surface) -> R) -> Option<R> {
        let cx = Cx { gfx: &self.gfx, st, motion, ctx: self.ctx, scale: self.scale, lens: &self.lens };
        let surface = match s {
            Slot::Menu => self.menu.as_mut(),
            Slot::Sheet => self.sheet.as_mut(),
            Slot::Pop => self.pop.as_mut(),
            Slot::Bar(i) => self.bar.iter_mut().find(|b| b.0 == i).map(|b| &mut b.1),
        }?;
        Some(f(&cx, surface))
    }
    /// What is at a point, from the top layer down.
    pub fn hit(&self, st: &State, x: f32, y: f32) -> Option<(Slot, Option<Place>)> {
        let mut slots = vec![Slot::Menu, Slot::Sheet, Slot::Pop];
        // An open panel covers its neighbours.
        let (open, rest): (Vec<_>, Vec<_>) = self.bar.iter().filter(|b| self.side.shows(b.0)).partition(|b| !matches!(b.1.what, What::Island(_)));
        slots.extend(open.into_iter().chain(rest).map(|b| Slot::Bar(b.0)));
        slots.into_iter().find_map(|s| {
            let f = self.surface(s)?;
            let below = || {
                let What::Island(i) = f.what else { return None };
                self.to_the_edge(st, i, f.rect).contains(x, y).then(|| ((x - f.rect.x).clamp(1.0, (f.rect.w - 1.0).max(1.0)), f.rect.h / 2.0))
            };
            let (lx, ly) = f.local(x, y).or_else(below)?;
            Some((s, f.page.hit(lx, ly)))
        })
    }
    pub fn spot(&self, s: Slot, p: Place) -> Option<(&Spot, Rect)> {
        let f = self.surface(s)?;
        Some((f.page.spot(p)?, f.page.place(p)?.offset(f.rect.x, f.rect.y)))
    }
    pub fn island(&self, i: Island) -> Option<Rect> {
        self.bar.iter().find(|b| b.0 == i).map(|b| b.1.rect)
    }

    /// The pointer is over the apps, at `x` in units of the interface, or no longer there.
    pub fn magnify(&self, x: Option<f32>, motion: Motion) {
        let _ = match x {
            Some(x) => {
                let left = self.island(Island::Apps).map_or(0.0, |r| r.x);
                self.lens.follow((x - left) * self.scale)
            }
            None => Ok(()),
        }
        .and_then(|_| self.lens.strength(x.is_some() as u8 as f32, motion.popover()));
    }
    pub fn lens_to(&self, x: f32) {
        let left = self.island(Island::Apps).map_or(0.0, |r| r.x);
        let _ = self.lens.follow((x - left) * self.scale);
    }

    pub fn levels(&self, v: &[f32; 5], time: Duration) {
        for (_, s) in &self.bar {
            s.page.levels(v, time);
        }
    }
    /// The voice moves only the bars of the panel that listens.
    pub fn voice(&self, v: &[f32; 5], time: Duration) {
        for s in self.bar.iter().map(|b| &b.1).chain(&self.pop).filter(|s| s.what == What::Ask) {
            s.page.levels(v, time);
        }
        for s in self.bar.iter().map(|b| &b.1).chain(&self.pop) {
            s.page.voice(v);
        }
    }
    pub fn has_wave(&self) -> bool {
        self.bar.iter().any(|b| self.side.shows(b.0) && b.1.page.has_wave())
    }

    /// Send islands over the edge (`false`) or bring them back (`true`), in a wave that starts at
    /// `from`, a place along the bar, or ends there. Returns how long the last one is on its way.
    fn carry(&self, st: &State, motion: Motion, from: Option<f32>, which: impl Fn(Island) -> Option<bool>) -> Duration {
        let cx = Cx { gfx: &self.gfx, st, motion, ctx: self.ctx, scale: self.scale, lens: &self.lens };
        let x = from.unwrap_or(self.ctx.w / 2.0);
        let dy = if st.cfg.bar.edge == Edge::Bottom { 76.0 } else { -76.0 } * self.scale;
        // The pill at the top goes over the other edge.
        let toward = |i: Island, dy: f32| if layout::up_there(st, self.m.id, i) { -dy } else { dy };
        // The pill alone comes out from below itself.
        let far = |r: Rect| if self.alone { 0.0 } else { (r.x - x).max(x - r.right()).max(0.0) };
        let list: Vec<_> = self.bar.iter().filter_map(|(i, s)| Some((*i, s, &self.carriers.iter().find(|c| c.0 == *i)?.1, which(*i)?))).collect();
        let (first, last) = list.iter().map(|l| far(l.1.rect)).fold((f32::MAX, 0.0f32), |a, f| (a.0.min(f), a.1.max(f)));
        let mut longest = Duration::ZERO;
        for (i, s, c, on) in list {
            let f = far(s.rect);
            // Gathered under the pointer, from where they spread out.
            let pull = if self.alone { 0.0 } else { ((x - s.rect.cx()) * 0.24).clamp(-150.0, 150.0) * self.scale };
            let _ = if on {
                let after = motion.wave(f - first);
                if i == Island::Apps {
                    let _ = s.page.emerge(&cx, x - s.rect.x, after);
                }
                // What grows from less swings further, so the place of the pointer stands out.
                let near = (1.0 - f / 600.0).max(0.0);
                c.enter(Away { x: pull, y: toward(i, dy), scale: 0.66 - 0.36 * near }, motion.emerge(near), after, motion.content_out())
            } else {
                // The furthest go first, the last one is where the pointer was.
                let after = motion.wave((last - f) * 0.4);
                longest = longest.max(after);
                c.leave(Away { x: pull * 0.6, y: toward(i, dy), scale: 0.72 }, motion.sink(), after, motion.popover())
            };
        }
        if let (Some(d), Some(on)) = (&self.dock, which(Island::Apps)) {
            let away = Away { x: 0.0, y: dy, scale: 0.94 };
            let _ = if on { d.carrier.enter(away, motion.emerge(0.0), Duration::ZERO, motion.content_out()) } else { d.carrier.leave(away, motion.sink(), longest, motion.popover()) };
        }
        longest + motion.popover()
    }

    /// Step aside, or come back. `from`: where along the bar the pointer is, if it is on this screen.
    pub fn step_aside(&mut self, st: &State, motion: Motion, side: Side, from: Option<f32>) {
        let was = std::mem::replace(&mut self.side, side);
        if was == side {
            return;
        }
        if side.shows(Island::Pill) {
            let alone = side == Side::Pill;
            self.unseen |= !was.shows(Island::Pill) && self.alone != alone;
            self.alone = alone;
        }
        let time = self.carry(st, motion, from, |i| Some(side.shows(i)).filter(|on| *on != was.shows(i)));
        if side == Side::Gone {
            // Gone from the screen altogether, so the system can hand it to the video or the game.
            self.hide_at = Some(Instant::now() + time + Duration::from_millis(60));
            if !self.kept_off {
                win::raise(self.input);
            }
        } else if was == Side::Gone {
            self.wake();
        }
        self.mask(st);
    }
    fn wake(&mut self) {
        self.hide_at = None;
        win::visible(self.show, true);
        win::raise(self.show);
        win::raise(self.input);
    }
    /// Leave the edge to what is full screen: neither the pointer nor clicks end up with us there.
    pub fn keep_off(&mut self, st: &State, on: bool) {
        if std::mem::replace(&mut self.kept_off, on) != on {
            self.mask(st);
        }
    }
    /// The pointer touches the edge where the bar is hidden: answer at once.
    pub fn touched(&mut self, st: &State, motion: Motion, x: f32) {
        let time = motion.bloom();
        if time.is_zero() || self.side == Side::Here {
            return;
        }
        if self.side == Side::Gone {
            self.wake();
            self.hide_at = Some(Instant::now() + time);
        }
        let _ = self.touch.at(x * self.scale, if st.cfg.bar.edge == Edge::Bottom { self.m.h as f32 } else { 0.0 }, time);
    }
    /// An island rises to meet the pointer, and its edge gets brighter. Without movement only the edge does.
    pub fn lift(&self, st: &State, i: Island, up: bool, motion: Motion) {
        let Some(s) = self.surface(Slot::Bar(i)).filter(|s| !up || matches!(s.what, What::Island(_))) else { return };
        let l = look::of(st);
        let _ = s.light(st, up, motion.point(l.point));
        // Among the programs it is the icon under the pointer that comes up.
        if i != Island::Apps {
            let up_there = layout::up_there(st, self.m.id, i);
            let dy = if st.cfg.bar.edge == Edge::Bottom && !up_there { -l.rise } else { l.rise } * self.scale;
            let _ = s.glass.lift(if up && !motion.reduced { dy.round() } else { 0.0 }, motion.rise());
        }
    }
    /// Would something of this size show here, with the pointer there on the desktop?
    pub fn touches(&self, (w, h): (f32, f32), at: (i32, i32)) -> bool {
        // As it leans, it takes a little more.
        let (x, y, r) = (at.0 - self.m.x, at.1 - self.m.y, (w.max(h) * self.scale) as i32 + 40);
        x > -r && x < self.m.w + r && y > -r && y < self.m.h + r
    }
    /// Something of the stash hangs on the pointer. Screens next to each other show their part of it.
    pub fn hold(&mut self, motion: Motion, b: &Bitmap, size: (f32, f32), at: (i32, i32), lean: f32) -> Result<()> {
        let k = self.scale;
        if self.held.is_none() {
            if !self.touches(size, at) {
                return Ok(());
            }
            let (w, h) = ((size.0 * k).round(), (size.1 * k).round());
            // By its lower part, so that the place it goes to can be seen.
            let v = Held::new(&self.gfx, b, (w, h), (w / 2.0, h * 0.86), k, motion.follow())?;
            self.panels.Children()?.InsertAtTop(&v.root)?;
            self.held = Some(v);
            // Over windows that stay on top as well.
            self.raise();
        }
        let v = self.held.as_ref().unwrap();
        v.at((at.0 - self.m.x) as f32, (at.1 - self.m.y) as f32)?;
        v.lean(lean, motion.swing())
    }
    /// The button is up. What was held goes into the program below, or is gone at once.
    pub fn let_go(&mut self, motion: Motion, gently: bool) {
        let Some(v) = self.held.take() else { return };
        let time = if gently { motion.popover() } else { Duration::ZERO };
        if !time.is_zero() {
            let _ = v.leave(motion.retreat(), time);
        }
        self.fading_drags.push((v.root, Instant::now() + time));
    }
    pub fn end_flight(&mut self) -> bool {
        let Some(v) = self.shot_flight.take() else { return false };
        let _ = self.panels.Children().and_then(|c| c.Remove(&v));
        true
    }
    /// The picture of a screenshot flies from the pointer into the pill. Says when it is there; `None`
    /// if it cannot go.
    pub fn fly(&mut self, st: &State, motion: Motion, f: &Flight) -> Option<Duration> {
        if st.pill() != Pill::Shot {
            return None;
        }
        let (b, at) = (&f.picture, f.at);
        let time = motion.flight();
        let k = self.scale;
        let pill = self.surface(Slot::Bar(Island::Pill)).filter(|s| !time.is_zero() && self.side.shows(Island::Pill) && matches!(s.what, What::Island(_)))?.rect;
        let to = px(views::bar::shot_place(st, pill.h)?.offset(pill.x, pill.y), k);
        // As large as the pointer can hold, and all of it on the screen.
        let w = (f.width * k).min(self.m.w as f32 / 3.0);
        let h = w * to.h / to.w;
        let on = |at: i32, size: f32, all: i32| (at as f32 - size / 2.0).clamp(12.0 * k, (all as f32 - size - 12.0 * k).max(12.0 * k));
        let from = rect(on(at.0 - self.m.x, w, self.m.w), on(at.1 - self.m.y, h, self.m.h), w, h);
        let v = smooth_compose::play::fly(&self.gfx, b, k, from, to, views::bar::SHOT_ROUND * k, f.fresh, time).ok()?;
        self.panels.Children().and_then(|c| c.InsertAtTop(&v)).ok()?;
        self.shot_flight = Some(v);
        Some(time)
    }
    /// Something has landed in an island: it gives way for a moment.
    pub fn land(&self, i: Island, motion: Motion) {
        if let Some(s) = self.surface(Slot::Bar(i)).filter(|_| !motion.reduced && self.side.shows(i)) {
            let _ = s.glass.press(true, None).and_then(|_| s.glass.press(false, motion.bounce()));
        }
    }
    /// For games: not even the thread at the edge stays.
    pub fn vanish(&self, gone: bool) {
        win::visible(self.input, !gone);
    }

    /// Finish what was scheduled. Returns when to look again.
    pub fn tick(&mut self, now: Instant) -> Option<Instant> {
        let mut next: Option<Instant> = None;
        let mut soon = |t: Option<Instant>| {
            if let Some(t) = t {
                next = Some(next.map_or(t, |n| n.min(t)));
            }
        };
        for s in self.bar.iter_mut().map(|b| &mut b.1).chain([&mut self.pop, &mut self.sheet, &mut self.menu, &mut self.tip, &mut self.cargo].into_iter().flatten()) {
            soon(s.tick(now));
        }
        self.leaving.retain_mut(|(s, c)| {
            let t = s.tick(now);
            soon(t);
            // A surface on its way out lives until its glass is hidden.
            let keep = s.glass.leaving();
            if !keep {
                let _ = match c {
                    Some(c) => self.bars.Children().and_then(|k| k.Remove(&c.visual)),
                    None => self.panels.Children().and_then(|k| k.Remove(&s.glass.root)),
                };
            }
            keep
        });
        if self.thumbs_at.is_some_and(|t| now >= t) {
            self.thumbs_at = None;
            let list = self.wanted_pictures();
            self.thumbs.show(&list, 9.0 * self.scale);
        }
        soon(self.thumbs_at);
        let panels = &self.panels;
        self.fading_drags.retain(|(v, t)| {
            if now >= *t {
                let _ = panels.Children().and_then(|c| c.Remove(v));
            }
            now < *t
        });
        soon(self.fading_drags.iter().map(|f| f.1).min());
        if self.hide_at.is_some_and(|t| now >= t) {
            self.hide_at = None;
            win::visible(self.show, false);
        }
        soon(self.hide_at);
        next
    }
    pub fn raise(&self) {
        if self.side != Side::Gone {
            win::raise(self.show);
            win::raise(self.input);
        } else if !self.kept_off {
            win::raise(self.input);
        }
    }
}

impl Drop for Overlay {
    fn drop(&mut self) {
        self.thumbs.clear();
        self.strip = None;
        self.free_sides();
        crate::uia::forget(self.input);
        crate::drop::refuse(self.input);
        win::destroy(self.input);
        win::destroy(self.show);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn taking_a_picture_of_the_screen_does_not_shrink_the_pill() {
        assert!(films(r"C:\Program Files\WindowsApps\Microsoft.ScreenSketch_11\SnippingTool\SnippingTool.exe"));
        assert!(films("screenclippinghost.EXE"));
        for other in ["", r"C:\x\brave.exe", r"C:\SnippingTool.exe\game.exe", "NotSnippingTool.exe"] {
            assert!(!films(other), "{other}");
        }
    }
    #[test]
    fn a_frame_counts_when_it_was_seen_twice_and_until_its_sides_are_gone() {
        let mut f = (None, None);
        for (sides, seen, counts) in [(true, Some(7), None), (true, Some(7), Some(7)), (true, None, Some(7)), (false, None, None), (true, Some(3), None), (true, Some(5), None), (true, Some(5), Some(5))] {
            f = frame_now(f, sides, seen);
            assert_eq!(f.0, counts, "{sides} {seen:?}");
        }
    }
    #[test]
    fn a_line_only_while_a_window_is_under_it_and_nothing_wants_it() {
        let under = Crowd { under: true, ..Default::default() };
        assert!(thin(under));
        assert!(!thin(Crowd { under: false, ..under }));
        for c in [Crowd { peeked: true, ..under }, Crowd { told: true, ..under }, Crowd { used: true, ..under }] {
            assert!(!thin(c), "{c:?}");
        }
    }
    #[test]
    fn the_large_pill_waits_a_moment_before_it_shrinks() {
        let zero = Instant::now();
        let at = |ms| zero + Duration::from_millis(ms);
        let (over, off) = (Touching { over: true, ..Default::default() }, Touching::default());
        assert_eq!(stays(over, None, zero), (true, None));
        // Off it: not at once, and the moment does not start again with every look.
        assert_eq!(stays(off, None, zero), (true, Some(zero)));
        assert_eq!(stays(off, Some(zero), at(279)), (true, Some(zero)));
        assert_eq!(stays(off, Some(zero), at(280)), (false, None));
        // Back in time, all is forgotten.
        assert_eq!(stays(over, Some(zero), at(270)), (true, None));
        assert_eq!(stays(over, Some(zero), at(900)), (true, None));
        // A menu of it, or a button that is held.
        assert_eq!(stays(Touching { held: true, ..off }, Some(zero), at(900)), (true, None));
        // What comes in its place does not wait.
        assert_eq!(stays(Touching { barred: true, held: true, ..over }, None, zero), (false, None));
    }
    #[test]
    fn the_strip_above_the_pill_belongs_to_it() {
        let pill = rect(860.0, 8.0, 200.0, 48.0);
        for (at, on) in [((0.0, 0.0), true), ((-100.0, 0.0), true), ((104.0, 55.0), true), ((0.0, 58.0), true), ((110.0, 20.0), false), ((0.0, 70.0), false)] {
            assert_eq!(within(pill, at), on, "{at:?}");
        }
    }
    #[test]
    fn the_bar_leaves_only_when_nobody_needs_it() {
        let away = Scene { away: true, ..Default::default() };
        assert_eq!(Side::of(Scene { news: true, middle: true, ..Default::default() }), Side::Here);
        assert_eq!(Side::of(away), Side::Gone);
        assert_eq!(Side::of(Scene { revealed: true, ..away }), Side::Here);
        assert_eq!(Side::of(Scene { used: true, news: true, ..away }), Side::Here);
        assert_eq!(Side::of(Scene { news: true, middle: true, ..away }), Side::Pill);
        assert_eq!(Side::of(Scene { middle: true, ..away }), Side::Panel);
        assert!(Side::Pill.shows(Island::Pill) && !Side::Pill.shows(Island::Apps));
    }
}
