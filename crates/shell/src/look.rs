//! The look of the bar. What tells the two looks apart, their sizes and their colours, is written down here and nowhere
//! else: the code that draws asks for one of them and does not know which. A unit is 0.88 pixels at the size Small.
use crate::state::{Pill, State, What};
use smooth_compose::Skin;
use smooth_core::color::{rgb, Color, Palette};
use smooth_core::config::{self, Behind, Hide, Island};

/// The accent beside which the colours below were chosen. With another accent they turn along with it.
const GREEN: Color = rgb(0x4ade80);

/// A colour and how opaque it is.
#[derive(Clone, Copy)]
struct Tone {
    hex: u32,
    a: f32,
    /// Does it go with the accent? If not, it is the same beside every other one.
    turns: bool,
}
const fn near(hex: u32, a: f32) -> Tone {
    Tone { hex, a, turns: true }
}
const fn fixed(hex: u32, a: f32) -> Tone {
    Tone { hex, a, turns: false }
}
const WHITE: u32 = 0xffffff;
const NONE: Tone = fixed(WHITE, 0.0);

impl Tone {
    fn beside(self, accent: Color) -> Color {
        let own = rgb(self.hex);
        if !self.turns {
            return own.alpha(self.a);
        }
        let ((h, s, l), green, now) = (own.hsl(), GREEN.hsl(), accent.hsl());
        // A grey accent makes grey glass.
        let turned = |l: f32| Color::from_hsl(h + now.0 - green.0, s * (now.1 / green.1).min(1.0), l).alpha(self.a);
        // Yellow is much brighter than a green that is as light, and text has to stand on it.
        let (mut l, mut c) = (l, turned(l));
        while c.luminance() > own.luminance() * 1.02 && l > 0.02 && own.luminance() < 0.2 {
            l *= 0.97;
            c = turned(l);
        }
        c
    }
}

/// What an island is made of: its body and its edge, at the top and at the bottom, and both while it is pointed at.
struct Dress {
    body: [Tone; 2],
    rim: [Tone; 2],
    lit: [Tone; 2],
    lit_rim: [Tone; 2],
    /// Is it glass? Then what lies behind it shines through, blurred, and the slider for the tint works on it.
    clear: bool,
    shade: Tone,
}
/// The colours of what stands on it. The rest comes from the palette.
struct Ink {
    dim: Tone,
    track: Tone,
    accent: Option<Tone>,
    warn: Option<Tone>,
    /// Back and next.
    keys: Tone,
}

pub struct Look {
    /// How high the islands are, and the pill.
    pub island: f32,
    pub pill: f32,
    /// Between two islands.
    pub gap: f32,
    /// The place of one program, and the icon in it.
    pub slot: f32,
    pub icon: f32,
    /// How far the icon stands above the middle, and the line under it above the lower edge.
    pub up: f32,
    pub foot: f32,
    /// Text in the pill: what it is, and more about it.
    pub title: f32,
    pub more: f32,
    /// Text in the islands: what counts, and what stands beside it.
    pub strong: f32,
    pub quiet: f32,
    pub clock: f32,
    /// By how much an island rises to meet the pointer.
    pub rise: f32,
    /// How long its colours take for that, in milliseconds.
    pub point: f32,
    /// One piece of glass below all of them. Then they have none of their own.
    dock: Option<Dress>,
    /// Made for the dark strip only, so it is dark beside light panels too.
    night: bool,
    mark: Tone,
    islands: Dress,
    apps: Dress,
    /// The islands where the ground may be bright, because the dark strip is not there.
    open: Dress,
    heart: Dress,
    /// The pill while something waits for him.
    asks: Dress,
    ink: Ink,
    heart_ink: Ink,
    asks_ink: Ink,
}

/// Over the dark strip this is what the picture shows: from #12331f to #0a1d12.
const GLASS: Dress = Dress {
    body: [near(0x154327, 0.70), near(0x092214, 0.76)],
    rim: [near(0xbbf7d0, 0.34), near(0xbbf7d0, 0.10)],
    lit: [near(0x154327, 0.70), near(0x092214, 0.76)],
    lit_rim: [near(0xbbf7d0, 0.56), near(0xbbf7d0, 0.18)],
    clear: true,
    shade: fixed(0x000000, 1.0),
};
/// The same colours for a ground that may be white. Thicker, or nobody could read what is on it.
const THICK: Dress = Dress { body: [near(0x12331f, 0.84), near(0x0a1d12, 0.86)], lit: [near(0x12331f, 0.84), near(0x0a1d12, 0.86)], ..GLASS };
const PLAIN: Ink = Ink { dim: fixed(WHITE, 0.72), track: fixed(WHITE, 0.14), accent: None, warn: None, keys: near(0xd9f5e3, 1.0) };

/// Clear glass.
pub const CLEAR: Look = Look {
    island: 44.0,
    pill: 48.0,
    gap: 10.0,
    slot: 46.0,
    icon: 30.0,
    up: 0.0,
    foot: 2.8,
    title: 15.0,
    more: 13.0,
    strong: 14.2,
    quiet: 13.6,
    clock: 16.0,
    rise: 3.0,
    point: 300.0,
    dock: None,
    night: false,
    mark: near(0x86efac, 1.0),
    islands: GLASS,
    apps: GLASS,
    open: THICK,
    heart: GLASS,
    asks: GLASS,
    ink: PLAIN,
    heart_ink: PLAIN,
    asks_ink: PLAIN,
};

/// Green heart: the pill leads, the rest steps back.
pub const HEART: Look = Look {
    island: 40.0,
    gap: 12.0,
    // The line needs a little more room here, because the island is lower.
    up: 1.0,
    foot: 2.2,
    title: 15.5,
    strong: 14.0,
    quiet: 13.4,
    rise: 0.0,
    point: 180.0,
    night: true,
    islands: Dress { body: [fixed(WHITE, 0.055); 2], rim: [NONE; 2], lit: [fixed(WHITE, 0.10); 2], lit_rim: [NONE; 2], clear: false, shade: fixed(0x000000, 0.0) },
    apps: Dress { body: [NONE; 2], rim: [NONE; 2], lit: [NONE; 2], lit_rim: [NONE; 2], clear: false, shade: fixed(0x000000, 0.0) },
    heart: Dress {
        body: [near(0x17713a, 1.0), near(0x14532d, 1.0)],
        rim: [fixed(WHITE, 0.16), NONE],
        lit: [near(0x1d753e, 1.0), near(0x1f6038, 1.0)],
        lit_rim: [fixed(WHITE, 0.30), fixed(WHITE, 0.08)],
        clear: false,
        shade: near(0x22c55e, 0.16),
    },
    asks: Dress {
        body: [fixed(0x7c4a03, 1.0); 2],
        rim: [fixed(WHITE, 0.16), NONE],
        lit: [fixed(0x84550f, 1.0); 2],
        lit_rim: [fixed(WHITE, 0.30), fixed(WHITE, 0.08)],
        clear: false,
        shade: fixed(0xf59e0b, 0.14),
    },
    ink: Ink { dim: fixed(WHITE, 0.66), ..PLAIN },
    heart_ink: Ink { dim: near(0xbbf7d0, 1.0), track: fixed(WHITE, 0.20), accent: Some(fixed(WHITE, 1.0)), warn: Some(fixed(0xfde68a, 1.0)), keys: near(0xeafff1, 1.0) },
    asks_ink: Ink { dim: fixed(0xfde68a, 1.0), track: fixed(WHITE, 0.20), accent: Some(fixed(WHITE, 1.0)), warn: Some(fixed(0xfde68a, 1.0)), keys: fixed(0xfff7e0, 1.0) },
    ..CLEAR
};

/// Nothing of its own, and a breath of light under the pointer.
const BARE: Dress = Dress { body: [NONE; 2], rim: [NONE; 2], lit: [fixed(WHITE, 0.09); 2], lit_rim: [NONE; 2], clear: false, shade: fixed(0x000000, 0.0) };
/// The blurred wallpaper with a little milk in it, as in the picture.
const MILK: Dress = Dress {
    body: [fixed(WHITE, 0.18), fixed(WHITE, 0.13)],
    rim: [fixed(WHITE, 0.36), fixed(WHITE, 0.16)],
    lit: [fixed(WHITE, 0.24), fixed(WHITE, 0.18)],
    lit_rim: [fixed(WHITE, 0.50), fixed(WHITE, 0.24)],
    clear: true,
    shade: fixed(0x000000, 1.0),
};
/// One dock, like that of a Mac. The pill at the top stays as it was.
pub const DOCK: Look = Look { gap: 6.0, rise: 0.0, point: 180.0, dock: Some(MILK), islands: BARE, apps: BARE, heart: BARE, asks: BARE, ..CLEAR };
/// How high the dock is, and how far it goes beyond what stands on it.
pub const DOCK_HIGH: f32 = 58.0;
pub const DOCK_SIDE: f32 = 4.0;
pub const DOCK_ROUND: f32 = 20.0;

pub fn of(st: &State) -> &'static Look {
    match st.cfg.bar.look {
        config::Dress::Clear => &CLEAR,
        config::Dress::Heart => &HEART,
        config::Dress::Dock => &DOCK,
    }
}

/// Does something wait for him: a reminder, a chat of Claude, or an agent in T3 Code?
fn asks(st: &State) -> bool {
    st.pill() == Pill::Due || smooth_core::claude::count(&st.chats).0 > 0 || st.busy_agents().iter().any(|a| a.phase.waits())
}
/// Is there surely the dark strip behind the bar?
fn strip(st: &State) -> bool {
    let c = &st.cfg;
    c.look.behind == Behind::Dark && c.bar.reserve_space && c.bar.hide == Hide::Never && c.general.replace_taskbar
}

fn base(st: &State) -> Palette {
    if of(st).night && !st.pal.dark {
        Palette::new(true, st.accent, st.cfg.look.tint)
    } else {
        st.pal
    }
}
fn ink(st: &State, i: Island) -> &'static Ink {
    let l = of(st);
    match i {
        Island::Pill if asks(st) => &l.asks_ink,
        Island::Pill => &l.heart_ink,
        _ => &l.ink,
    }
}

/// The colours of what is on an island. Light glass keeps the ones it has.
pub fn palette(st: &State, i: Island) -> Palette {
    let mut p = base(st);
    if p.dark {
        let (k, accent) = (ink(st, i), p.accent);
        let c = |t: Tone| t.beside(accent);
        (p.dim, p.track, p.warn, p.accent) = (c(k.dim), c(k.track), k.warn.map_or(p.warn, c), k.accent.map_or(accent, c));
        // A red or a blue is hard to see on the glass while a white window shines into it.
        while p.accent.luminance() < 0.3 {
            p.accent = p.accent.mix(Color::WHITE, 0.08);
        }
    }
    p
}
/// The mark of Start. On light glass its colour would be too pale.
pub fn mark(st: &State) -> Color {
    let p = base(st);
    if p.dark {
        of(st).mark.beside(p.accent)
    } else {
        p.accent
    }
}
/// The colour of back and next in the pill.
pub fn keys(st: &State) -> Color {
    let p = base(st);
    if p.dark {
        ink(st, Island::Pill).keys.beside(p.accent)
    } else {
        p.text
    }
}

/// What a surface is made of: the islands of the bar as the look says, everything else like the panels. `lit`: the pointer
/// is on it.
pub fn skin(st: &State, w: &What, lit: bool) -> Skin {
    let (p, l) = (base(st), of(st));
    // The line is thinner than its shadow would be: all that could be seen of it is a dark spot below.
    if matches!(w, What::Line) {
        // Dark whatever is below, with a green edge: he could not see it over the tabs of Brave.
        let green = |a: f32| p.accent.alpha(a);
        return Skin { body: [rgb(0x0b120e).alpha(0.90); 2], rim: [green(0.60), green(0.32)], clear: true, shade: Color::BLACK.alpha(0.0) };
    }
    let What::Island(i) = w else { return Skin::panel(&st.pal) };
    if !p.dark {
        let panel = Skin::panel(&p);
        return if lit { Skin { rim: panel.rim.map(|c| c.alpha((c.a * 1.4).min(1.0))), ..panel } } else { panel };
    }
    let d = match i {
        Island::Pill if asks(st) => &l.asks,
        Island::Pill => &l.heart,
        Island::Apps => &l.apps,
        _ => &l.islands,
    };
    // Only what is solid can do without the strip.
    // The pill at the top has no strip behind it, and has to be read over a white window.
    let high = *i == Island::Pill && crate::layout::high(st);
    // The island and the signs beside it are made of what the dock is made of, where the glass shows the wallpaper and no window can shine through.
    if (high || *i == Island::Signs) && l.dock.is_some() && island_is_dock(st) {
        // No shadow: it fell on the tabs of the browser below.
        return Skin { shade: Color::BLACK.alpha(0.0), ..island(st, p.accent, lit) };
    }
    let d = match &l.dock {
        // What does not stand on the dock has glass of its own: the pill at the top, and the corner.
        Some(milk) if *i == Island::Desktop => return milky(milk, p.accent, lit),
        Some(_) if high || *i == Island::Signs => &l.open,
        Some(_) => d,
        None if d.body[0].a < 1.0 && (high || !strip(st)) => &l.open,
        None => d,
    };
    // The slider for the tint works here too. In the middle, where it is to begin with, the glass is as it was drawn.
    let k = (1.0 - p.tint.0.a) / (1.0 - TINT);
    let edge = |t: Tone| t.beside(p.accent);
    let glass = |t: Tone| {
        let c = edge(t);
        if d.clear {
            c.alpha((1.0 - (1.0 - c.a) * k).clamp(0.0, 0.97))
        } else {
            c
        }
    };
    let (body, rim) = if lit { (d.lit, d.lit_rim) } else { (d.body, d.rim) };
    Skin { body: body.map(glass), rim: rim.map(edge), clear: d.clear, shade: edge(d.shade) }
}
/// The dock is as clear as he saw it, wherever the slider for the tint stands.
fn milky(d: &Dress, accent: Color, lit: bool) -> Skin {
    let (body, rim) = if lit { (d.lit, d.lit_rim) } else { (d.body, d.rim) };
    let c = |t: Tone| t.beside(accent);
    Skin { body: body.map(c), rim: rim.map(c), clear: d.clear, shade: c(d.shade) }
}
fn island_is_dock(st: &State) -> bool {
    st.cfg.bar.island && st.cfg.look.glass == config::Glass::Wallpaper && st.look.transparency
}
/// The milk of the dock, dimmed by what the wallpaper up there is like, as the dock is by what is down where it stands.
fn island(st: &State, accent: Color, lit: bool) -> Skin {
    let Some(milk) = of(st).dock.as_ref().filter(|_| base(st).dark) else { return Skin::panel(&base(st)) };
    let mut s = milky(milk, accent, lit);
    let less = 1.0 - 0.6 * bright(st, true);
    s.body = s.body.map(|c| c.alpha(c.a * less));
    s
}
/// How round the glass is: the island at the top has the corners of the dock.
pub fn corner(st: &State, monitor: isize, w: &What, h: f32) -> f32 {
    let r = crate::views::radius(w, h);
    let island = matches!(w, What::Island(Island::Pill)) && st.cfg.bar.island && docks(st) && crate::layout::pill_on_top(st, monitor);
    // A lower pill is less round: 16 where it is 40 high.
    if island { r.min(DOCK_ROUND).min(h * 0.4) } else { r }
}
/// The glass of the dock, if this look has one.
pub fn dock(st: &State) -> Option<Skin> {
    let (p, d) = (base(st), of(st).dock.as_ref()?);
    if !p.dark {
        return Some(Skin::panel(&p));
    }
    let mut s = milky(d, p.accent, false);
    let less = 1.0 - 0.6 * bright(st, st.cfg.bar.edge == config::Edge::Top);
    s.body = s.body.map(|c| c.alpha(c.a * less));
    Some(s)
}
/// How bright the wallpaper is along its top or its foot, from 0 to 1. White letters have to stand on it.
fn bright(st: &State, top: bool) -> f32 {
    let Some(b) = st.wallpaper.as_ref().filter(|b| b.w > 0 && b.h > 0) else { return 0.0 };
    let rows = (b.h / 8).max(1) as usize * b.w as usize * 4;
    let part = if top { &b.bgra[..rows] } else { &b.bgra[b.bgra.len() - rows..] };
    let sum: f32 = part.chunks_exact(4).step_by(3).map(|p| 0.114 * p[0] as f32 + 0.587 * p[1] as f32 + 0.299 * p[2] as f32).sum();
    sum / (part.len() / 4).div_ceil(3) as f32 / 255.0
}
pub fn docks(st: &State) -> bool {
    of(st).dock.is_some()
}
/// Do windows that fill the screen float over the wallpaper?
pub fn floats(st: &State) -> bool {
    let b = &st.cfg.bar;
    of(st).dock.is_some() && b.float && b.reserve_space && b.hide == Hide::Never && st.cfg.general.replace_taskbar
}
/// The tint of a new installation.
const TINT: f32 = 0.48;

#[cfg(test)]
mod tests {
    use super::*;
    use smooth_core::agents::Phase;
    use smooth_core::claude::Chat;
    use smooth_core::color::vivid;
    use smooth_core::config::Dress as Kind;

    const PILL: What = What::Island(Island::Pill);
    const CLAUDE: What = What::Island(Island::Claude);

    #[test]
    fn the_line_throws_no_shadow() {
        let st = state(GREEN, Kind::Clear);
        let line = skin(&st, &What::Line, false);
        assert_eq!(line.shade.a, 0.0);
        // Its green can be seen over a white page and over a black one, in light and dark, however pale the glass is set.
        for ground in [Color::WHITE, Color::BLACK] {
            assert!(st.pal.accent.contrast(over(line.body[0], ground)) > 4.5);
        }
        assert!(skin(&st, &PILL, false).shade.a > 0.0);
    }

    fn state(accent: Color, look: Kind) -> State {
        let os = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, polish: false };
        let mut st = State::new(Default::default(), os);
        (st.accent, st.cfg.bar.look) = (accent, look);
        st.pal = Palette::new(true, accent, st.cfg.look.tint);
        st
    }
    fn waiting(st: &mut State) {
        let t = smooth_platform::util::now();
        st.chats = vec![Chat { id: "1".into(), title: "Notes".into(), folder: "Notes".into(), phase: Phase::Approval, since: t, updated: t }];
    }
    fn over(c: Color, ground: Color) -> Color {
        ground.mix(c.alpha(1.0), c.a)
    }
    /// The strip, as it is painted for the screen.
    fn ground() -> Color {
        let own = smooth_core::aurora::dark(1, 51, false);
        let [b, g, r] = [0, 1, 2].map(|i| own[25 * 4 + i] as f32 / 255.0);
        Color { r, g, b, a: 1.0 }
    }
    /// Is it the colour of the picture? One step more or less is not to be seen.
    fn like(c: Color, hex: u32) -> bool {
        let o = rgb(hex);
        [c.r - o.r, c.g - o.g, c.b - o.b].iter().all(|d| d.abs() * 255.0 <= 1.5)
    }
    /// A colour the way the compositor gets it.
    fn seen(c: Color) -> (String, u32) {
        (c.hex(), (c.a * 100.0).round() as u32)
    }
    fn is(hex: &str, a: u32) -> (String, u32) {
        (hex.into(), a)
    }

    #[test]
    fn his_green_makes_the_glass_he_picked() {
        let st = state(GREEN, Kind::Clear);
        let s = skin(&st, &CLAUDE, false);
        assert_eq!(s.body.map(seen), [is("#154327", 70), is("#092214", 76)]);
        let there = s.body.map(|c| over(c, ground()));
        assert!(like(there[0], 0x12331f) && like(there[1], 0x0a1d12), "{there:?}");
        assert_eq!(s.rim.map(seen), [is("#bbf7d0", 34), is("#bbf7d0", 10)]);
        let lit = skin(&st, &CLAUDE, true);
        assert_eq!((lit.body, seen(lit.rim[0])), (s.body, is("#bbf7d0", 56)));
        let p = palette(&st, Island::Pill);
        assert_eq!((seen(p.text), seen(p.dim)), (is("#f6f6f8", 100), is("#ffffff", 72)));
        assert_eq!((seen(p.accent), seen(p.faint), seen(p.warn)), (is("#4ade80", 100), is("#ffffff", 42), is("#fbbf24", 100)));
        assert_eq!((mark(&st).hex(), keys(&st).hex()), ("#86efac".into(), "#d9f5e3".into()));
        // The panels stay as they were.
        assert_eq!(skin(&st, &What::Home, false), Skin::panel(&st.pal));
    }
    #[test]
    fn his_green_makes_the_heart_he_picked() {
        let mut st = state(GREEN, Kind::Heart);
        let s = skin(&st, &PILL, false);
        assert_eq!((s.body.map(seen), s.clear), ([is("#17713a", 100), is("#14532d", 100)], false));
        let p = palette(&st, Island::Pill);
        assert_eq!((seen(p.text), seen(p.dim)), (is("#f6f6f8", 100), is("#bbf7d0", 100)));
        let [at_rest, lit] = [false, true].map(|on| skin(&st, &CLAUDE, on));
        assert!(like(over(at_rest.body[0], ground()), 0x191b19) && at_rest.body[0] == at_rest.body[1]);
        assert_eq!(lit.body.map(seen), [is("#ffffff", 10), is("#ffffff", 10)]);
        assert!(at_rest.rim.iter().chain(&[at_rest.shade]).all(|c| c.a == 0.0));
        // Something waits for him.
        waiting(&mut st);
        assert_eq!(skin(&st, &PILL, false).body.map(seen), [is("#7c4a03", 100), is("#7c4a03", 100)]);
        assert_eq!(skin(&st, &CLAUDE, false), at_rest);
        assert_eq!(skin(&st, &What::Home, false), Skin::panel(&st.pal));
    }
    /// White letters on the dock, over the brightest and the darkest wallpaper: `behind_glass` keeps what is below from
    /// getting brighter than this.
    #[test]
    fn the_dock_is_one_piece_and_can_be_read() {
        let mut st = state(GREEN, Kind::Dock);
        for i in [Island::Claude, Island::Apps, Island::Status, Island::Memory] {
            let s = skin(&st, &What::Island(i), false);
            assert!(s.body.iter().chain(&s.rim).chain([&s.shade]).all(|c| c.a == 0.0), "{i:?}");
            assert!(skin(&st, &What::Island(i), true).body[0].a > 0.0, "{i:?} answers the pointer");
        }
        let mut wall = smooth_platform::image::Pixels { w: 8, h: 8, bgra: vec![255; 8 * 8 * 4] };
        wall.behind_glass(true);
        let [b, g, r] = [0, 1, 2].map(|i| wall.bgra[i] as f32 / 255.0);
        let glass = dock(&st).unwrap();
        for (ground, picture) in [(Color { r, g, b, a: 1.0 }, 255u8), (Color::BLACK, 0)] {
            st.wallpaper = Some(smooth_compose::Bitmap::new(32, 18, [picture, picture, picture, 255].repeat(32 * 18)));
            for body in dock(&st).unwrap().body {
                let there = over(body, ground);
                assert!(palette(&st, Island::Status).text.contrast(there) >= 4.5, "{there:?}");
            }
        }
        // The slider changes the panels and not the dock.
        st.pal = Palette::new(true, GREEN, 0.9);
        st.wallpaper = None;
        assert_eq!(dock(&st), Some(glass));
        (st.cfg.bar.pill_top, st.cfg.bar.island) = (true, false);
        assert!(skin(&st, &PILL, false).body[0].a > 0.7, "without the island the pill at the top keeps its own glass");
        // The island is of the dock's glass, and can be read over the brightest and the darkest wallpaper too.
        st.cfg.bar.island = true;
        for (ground, picture) in [(Color { r, g, b, a: 1.0 }, 255u8), (Color::BLACK, 0)] {
            st.wallpaper = Some(smooth_compose::Bitmap::new(32, 18, [picture, picture, picture, 255].repeat(32 * 18)));
            let island = skin(&st, &PILL, false);
            assert!(island.shade.a == 0.0 && dock(&st).unwrap().shade.a > 0.0, "the tabs of a browser are right below it");
            for body in island.body {
                let there = over(body, ground);
                assert!(palette(&st, Island::Pill).text.contrast(there) >= 4.5, "{there:?}");
            }
        }
        assert!(dock(&state(GREEN, Kind::Clear)).is_none() && dock(&state(GREEN, Kind::Heart)).is_none());
    }
    #[test]
    fn windows_float_only_where_the_bar_keeps_its_place() {
        let mut st = state(GREEN, Kind::Dock);
        assert!(floats(&st));
        let changes: [fn(&mut State); 5] = [|st| st.cfg.bar.look = Kind::Clear, |st| st.cfg.bar.float = false, |st| st.cfg.bar.hide = Hide::Always, |st| st.cfg.bar.reserve_space = false, |st| st.cfg.general.replace_taskbar = false];
        for (i, f) in changes.into_iter().enumerate() {
            let mut other = state(GREEN, Kind::Dock);
            f(&mut other);
            assert!(!floats(&other), "{i}");
        }
        st.cfg.look.behind = Behind::Wallpaper;
        assert!(floats(&st));
    }
    #[test]
    fn other_accents_make_colours_of_their_own() {
        for h in (0..360).step_by(15) {
            let accent = vivid(Color::from_hsl(h as f32, 0.8, 0.5));
            for look in [Kind::Clear, Kind::Heart] {
                let st = state(accent, look);
                for c in skin(&st, &PILL, false).body {
                    let apart = (c.hsl().0 - h as f32).rem_euclid(360.0);
                    assert!(apart.min(360.0 - apart) < 14.0, "{look:?} {h}: {c:?}");
                }
            }
        }
        let grey = skin(&state(rgb(0x9a9a9a), Kind::Clear), &PILL, false);
        assert!(grey.body.iter().all(|c| c.hsl().1 < 0.01), "{grey:?}");
    }
    /// On the strip a window that stands on it shines into the glass from above, and may be white or black. Without the strip
    /// there is the wallpaper, or that window itself.
    #[test]
    fn text_is_readable_whatever_is_behind_the_bar() {
        for h in (0..360).step_by(15).map(|h| vivid(Color::from_hsl(h as f32, 0.8, 0.5))).chain([GREEN, rgb(0x9a9a9a)]) {
            for n in 0..8 {
                let look = if n % 2 == 0 { Kind::Clear } else { Kind::Heart };
                let (behind, asks) = (if n < 4 { Behind::Dark } else { Behind::Wallpaper }, n % 4 > 1);
                let mut st = state(h, look);
                st.cfg.look.behind = behind;
                if asks {
                    waiting(&mut st);
                }
                let grounds = [Color::BLACK, Color::WHITE].map(|c| if behind == Behind::Dark { ground().mix(c, 0.45) } else { c });
                for (what, i) in [(PILL, Island::Pill), (CLAUDE, Island::Claude)] {
                    let (p, s, lit) = (palette(&st, i), skin(&st, &what, false), skin(&st, &what, true));
                    for c in s.body.into_iter().chain(lit.body) {
                        // What is not glass lets nothing through but the strip.
                        for back in if s.clear { grounds.to_vec() } else { vec![ground()] } {
                            let c = over(c, back);
                            for t in [p.text, over(p.dim, c), p.warn] {
                                assert!(t.contrast(c) >= 4.5, "{look:?} {behind:?} {asks} {i:?}, {} on {}: {}", t.hex(), c.hex(), t.contrast(c));
                            }
                            // For a sign, not for text.
                            assert!(keys(&st).contrast(c) >= 3.0 && p.accent.contrast(c) >= 3.0, "{look:?} {behind:?} {i:?} {}", c.hex());
                        }
                    }
                }
            }
        }
    }
    /// White at five percent is nothing to read on when a white page may lie under it.
    #[test]
    fn without_the_dark_strip_the_islands_are_glass_again() {
        let mut st = state(GREEN, Kind::Heart);
        let changes: [fn(&mut State); 3] = [|st| st.cfg.look.behind = Behind::Apps, |st| st.cfg.bar.hide = Hide::Always, |st| st.cfg.bar.reserve_space = false];
        for change in changes {
            let was = st.cfg.clone();
            change(&mut st);
            let glass = skin(&st, &CLAUDE, false);
            assert!(glass.clear && glass.body[0].a > 0.8);
            st.cfg.bar.look = Kind::Clear;
            assert_eq!(skin(&st, &PILL, false), glass);
            st.cfg = was;
        }
        // Beside light panels it stays dark, and so do its texts.
        st.pal = Palette::new(false, GREEN, st.cfg.look.tint);
        assert!(palette(&st, Island::Pill).dark && palette(&st, Island::Status).text.luminance() > 0.8);
        st.cfg.bar.look = Kind::Clear;
        assert_eq!(skin(&st, &PILL, false), Skin::panel(&st.pal));
        assert_eq!(palette(&st, Island::Pill).text, st.pal.text);
    }
    #[test]
    fn the_slider_for_the_tint_goes_on_working() {
        let mut st = state(GREEN, Kind::Clear);
        let mut at = |tint: f32| {
            st.pal = Palette::new(true, GREEN, tint);
            skin(&st, &PILL, false).body.map(|c| c.a)
        };
        let (clear, usual, full) = (at(0.3), at(TINT), at(0.95));
        assert!(clear[0] < usual[0] - 0.05 && usual[1] + 0.1 < full[1] && full[0] <= 0.97, "{clear:?} {usual:?} {full:?}");
    }
}
