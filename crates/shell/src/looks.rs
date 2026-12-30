//! The bigger looks on the screen: the orb over everything while it listens or speaks, the weather card, the planet and
//! his photos. What may show and when is decided in `core::looks`.
//!
//! Each is a pair of windows of its own, made when it comes and destroyed when it goes. While none is on show nothing is
//! painted, nothing moves and nothing is kept. None of them ever takes the keyboard; one click on a look sends it away.
use crate::app::{App, Tick};
use crate::jobs::Msg;
use crate::state::*;
use crate::views::bar::{degrees, sky_glyph};
use crate::views::widgets::sky_name;
use crate::win::{self, Ev};
use smooth_compose::glass::fade;
use smooth_compose::parts::{disc_clip, draw_near, flat, round_clip, soft, spin, travel, Reel};
use smooth_compose::{Align, Bitmap, Gfx, Layer, Painter, TextStyle};
use smooth_core::color::{rgb, Color};
use smooth_core::date::Date;
use smooth_core::i18n::tr;
use smooth_core::looks::{self, Advice, Scene, Stage, Voice, HOURS};
use smooth_core::orb::{COLS, FRAMES, SIDE};
use smooth_core::{rect, Rect};
use smooth_platform::image::{self, Pixels};
use smooth_platform::util::{self, Monitor};
use std::rc::Rc;
use std::time::Duration;
use windows::core::{Interface, Result};
use windows::Win32::System::WinRT::Composition::ICompositorDesktopInterop;
use windows::UI::Composition::Desktop::DesktopWindowTarget;
use windows::UI::Composition::{ContainerVisual, Visual};
use windows_numerics::{Vector2, Vector3};

/// How long the orb stays after the last word, so that it does not come and go between a question and its answer.
const LINGER: u64 = 1500;
/// How long the cards stay.
const WEATHER: u64 = 15_000;
const PLANET: u64 = 12_000;
/// How long each photo is on show, in milliseconds, and when the slideshow ends by itself: nothing stays in the middle of
/// the screen for ever.
const SLIDE: u64 = 5000;
const ALBUM: u64 = 10 * 60_000;
const FADE: Duration = Duration::from_millis(240);
/// Room around a card, in units.
pub(crate) const EDGE: f32 = 24.0;
/// How far down from the top a card stands that has `above` units of cards over it.
pub(crate) fn down(above: f32) -> f32 {
    EDGE * 3.0 + above
}

/// A look that can be asked for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Card {
    Weather,
    Planet,
    Photos,
}

/// The two windows of one look, and what is in them.
pub(crate) struct Sheet {
    pub(crate) show: isize,
    pub(crate) input: isize,
    _target: DesktopWindowTarget,
    pub(crate) root: ContainerVisual,
    /// Pixels in one unit, and the size in units.
    pub(crate) scale: f32,
    pub(crate) w: f32,
    pub(crate) h: f32,
}
impl Sheet {
    /// `at`: left, top, width and height in pixels of the desktop. `corner`: how round the part is that takes the click.
    pub(crate) fn new(gfx: &Rc<Gfx>, at: (i32, i32, i32, i32), scale: f32, corner: f32) -> Result<Sheet> {
        let (x, y, w, h) = at;
        let (show, input) = win::pair(x, y, w, h)?;
        let made = (|| {
            let target = unsafe { gfx.compositor.cast::<ICompositorDesktopInterop>()?.CreateDesktopWindowTarget(util::hwnd(show), false)? };
            let root = gfx.compositor.CreateContainerVisual()?;
            root.SetSize(Vector2 { X: w as f32, Y: h as f32 })?;
            target.SetRoot(&root)?;
            Ok((target, root))
        })();
        let (target, root) = made.inspect_err(|_: &windows::core::Error| {
            win::destroy(input);
            win::destroy(show);
        })?;
        win::region(input, &[(0, 0, w, h, (corner * scale) as i32)]);
        win::visible(show, true);
        win::visible(input, true);
        Ok(Sheet { show, input, _target: target, root, scale, w: w as f32 / scale, h: h as f32 / scale })
    }
    /// Another size in pixels; the window itself is sized by the caller.
    pub(crate) fn size(&mut self, w: i32, h: i32, scale: f32) -> Result<()> {
        self.root.SetSize(Vector2 { X: w as f32, Y: h as f32 })?;
        (self.scale, self.w, self.h) = (scale, w as f32 / scale, h as f32 / scale);
        Ok(())
    }
    /// A painted piece of it, put into `into`. `r` is in units.
    pub(crate) fn layer(&self, gfx: &Rc<Gfx>, into: &ContainerVisual, r: Rect, draw: impl FnOnce(&mut Painter)) -> Result<Layer> {
        let l = gfx.layer()?;
        l.paint(r.w, r.h, self.scale, draw)?;
        l.visual.SetOffset(at(r.x * self.scale, r.y * self.scale))?;
        into.Children()?.InsertAtTop(&l.visual)?;
        Ok(l)
    }
    fn px(&self, r: Rect) -> Rect {
        let k = self.scale;
        rect(r.x * k, r.y * k, r.w * k, r.h * k)
    }
}
impl Drop for Sheet {
    fn drop(&mut self) {
        win::destroy(self.input);
        win::destroy(self.show);
    }
}
fn at(x: f32, y: f32) -> Vector3 {
    Vector3 { X: x, Y: y, Z: 0.0 }
}
fn group(gfx: &Gfx, into: &ContainerVisual) -> Result<ContainerVisual> {
    let v = gfx.compositor.CreateContainerVisual()?;
    into.Children()?.InsertAtTop(&v)?;
    Ok(v)
}

struct OrbLook {
    sheet: Sheet,
    words: Layer,
    said: (String, String),
    /// Holds the picture, drawn small and shown large: a sheet of pictures at the size of the screen would be a
    /// hundred megabytes.
    holder: ContainerVisual,
    reel: Option<(smooth_core::orb::Orb, Reel)>,
    calm: bool,
}

struct OnShow {
    kind: Card,
    sheet: Sheet,
    /// Where the photos go, under the caption.
    frame: Option<ContainerVisual>,
    caption: Option<Layer>,
    pictures: Vec<Visual>,
}

#[derive(Default)]
pub struct Looks {
    orb: Option<OrbLook>,
    /// The name was said and the orb was not sent away: what is heard and said may fill the screen.
    talk: bool,
    card: Option<OnShow>,
    pub(crate) pins: crate::desk::Pins,
    pub(crate) away: Option<crate::away::Away>,
    /// The minutes the count of the away screen was started with.
    pub(crate) away_set: u32,
    /// Fading away, to be destroyed a moment later.
    going: Vec<Sheet>,
    /// The day and how many of its blocks were ticked at the last look.
    ticked: Option<(i64, usize)>,
    files: Vec<String>,
    next: usize,
    /// Which slideshow is running. Pictures that come late, for an earlier one, are thrown away.
    turn: u32,
}

/// What the weather card says.
pub(crate) struct Forecast {
    pub(crate) title: String,
    pub(crate) temp: String,
    pub(crate) glyph: &'static str,
    sky: &'static str,
    say: String,
    /// The hour, its sign, the degrees as a number and as words.
    pub(crate) hours: Vec<(String, &'static str, f32, String)>,
    wet: bool,
    cloudy: bool,
}
/// Out of what was fetched today, or late last evening.
pub(crate) fn forecast(st: &State) -> Option<Forecast> {
    let w = st.weather.as_ref()?;
    let town = st.cfg.weather.town.as_ref()?;
    w.days.first().filter(|d| looks::still_good(d.0, st.now))?;
    // Hours that have gone by since the reading are left out.
    let hour_now = (st.now.rem_euclid(86400) / 3600) as u8;
    let next = &w.hours[w.hours.iter().position(|h| h.0 == hour_now).unwrap_or(0)..];
    let hour = |h: u8| st.clock(i64::from(h) * 60);
    let say = match looks::advice(w.sky, next) {
        Advice::RainNow => tr("Rain now. Take an umbrella.").to_string(),
        Advice::RainAt(h) => tr("Rain from {}. Take an umbrella.").replace("{}", &hour(h)),
        Advice::Snow => tr("Snow is on the way.").to_string(),
        Advice::Hot => tr("Very hot. Drink water.").to_string(),
        Advice::Cold => tr("Cool later. Take a jacket.").to_string(),
        Advice::Same => tr("No surprises in the next hours.").to_string(),
    };
    let hours: Vec<_> = next.iter().take(HOURS).map(|h| (hour(h.0), sky_glyph(h.2, w.day), h.1, degrees(st, h.1))).collect();
    let wet = matches!(w.sky, smooth_core::feeds::Sky::Rain | smooth_core::feeds::Sky::Storm) || next.iter().take(HOURS).any(|h| matches!(h.2, smooth_core::feeds::Sky::Rain | smooth_core::feeds::Sky::Storm));
    Some(Forecast {
        title: if w.day { tr("{}, now") } else { tr("{}, tonight") }.replace("{}", &town.name),
        temp: degrees(st, w.temp),
        glyph: sky_glyph(w.sky, w.day),
        sky: sky_name(w.sky),
        say,
        hours,
        wet,
        cloudy: wet || matches!(w.sky, smooth_core::feeds::Sky::Cloudy | smooth_core::feeds::Sky::Partly | smooth_core::feeds::Sky::Fog),
    })
}

fn style(size: f32, weight: u16, color: Color, align: Align) -> TextStyle {
    TextStyle { size, weight, align, color, wrap: false }
}
fn white(a: f32) -> Color {
    Color::WHITE.alpha(a)
}

pub(crate) const WEATHER_SIZE: (f32, f32) = (430.0, 320.0);
pub(crate) fn weather_ground(p: &mut Painter) {
    let a = p.area();
    p.fill_gradient(a, 24.0, &[(0.0, rgb(0x0e2b36).alpha(0.97)), (1.0, rgb(0x07150f).alpha(0.97))], false);
    p.stroke(a, 24.0, 1.0, white(0.10));
}
fn weather_words(p: &mut Painter, f: &Forecast, accent: Color) {
    let w = p.area().w;
    p.text(&f.title, rect(24.0, 16.0, w - 48.0, 22.0), style(14.0, 600, white(0.65), Align::Left));
    p.text(&f.temp, rect(22.0, 40.0, 220.0, 84.0), style(70.0, 300, white(1.0), Align::Left));
    p.text(f.glyph, rect(w - 134.0, 44.0, 110.0, 54.0), style(42.0, 400, white(1.0), Align::Right));
    p.text(f.sky, rect(w - 224.0, 100.0, 200.0, 20.0), style(13.0, 400, white(0.65), Align::Right));
    p.text(&f.say, rect(24.0, 128.0, w - 48.0, 26.0), style(16.0, 600, white(0.95), Align::Left));
    let n = f.hours.len();
    if n < 2 {
        return;
    }
    let step = (w - 48.0) / n as f32;
    let (low, high) = f.hours.iter().fold((f32::MAX, f32::MIN), |m, h| (m.0.min(h.2), m.1.max(h.2)));
    // A flat night is a flat line in the middle, not one that jumps between half degrees.
    let span = (high - low).max(4.0);
    let values: Vec<f32> = f.hours.iter().map(|h| 0.5 + (h.2 - (low + high) / 2.0) / span * 0.8).collect();
    p.chart(rect(24.0 + step / 2.0, 222.0, step * (n - 1) as f32, 44.0), &values, 2.0, accent, true);
    for (i, h) in f.hours.iter().enumerate() {
        let x = 24.0 + i as f32 * step;
        p.text(&h.0, rect(x, 168.0, step, 18.0), style(11.5, 400, white(0.6), Align::Center));
        p.text(h.1, rect(x, 190.0, step, 22.0), style(16.0, 400, white(1.0), Align::Center));
        p.text(&h.3, rect(x, 276.0, step, 20.0), style(13.0, 600, white(0.9), Align::Center));
    }
}
/// The same on the small card of the desktop.
pub(crate) fn weather_small(p: &mut Painter, f: &Forecast, accent: Color) {
    let w = p.area().w;
    p.text(&f.title, rect(20.0, 12.0, w - 40.0, 20.0), style(13.0, 600, white(0.65), Align::Left));
    p.text(&f.temp, rect(18.0, 30.0, 180.0, 62.0), style(50.0, 300, white(1.0), Align::Left));
    p.text(f.glyph, rect(w - 110.0, 30.0, 90.0, 40.0), style(30.0, 400, white(1.0), Align::Right));
    p.text(f.sky, rect(w - 200.0, 72.0, 180.0, 18.0), style(12.0, 400, white(0.65), Align::Right));
    p.text(&f.say, rect(20.0, 96.0, w - 40.0, 20.0), style(13.5, 600, white(0.95), Align::Left));
    let n = f.hours.len();
    if n < 2 {
        return;
    }
    let step = (w - 32.0) / n as f32;
    let (low, high) = f.hours.iter().fold((f32::MAX, f32::MIN), |m, h| (m.0.min(h.2), m.1.max(h.2)));
    let span = (high - low).max(4.0);
    let values: Vec<f32> = f.hours.iter().map(|h| 0.5 + (h.2 - (low + high) / 2.0) / span * 0.8).collect();
    p.chart(rect(16.0 + step / 2.0, 170.0, step * (n - 1) as f32, 28.0), &values, 2.0, accent, true);
    for (i, h) in f.hours.iter().enumerate() {
        let x = 16.0 + i as f32 * step;
        p.text(&h.0, rect(x, 126.0, step, 16.0), style(11.0, 400, white(0.6), Align::Center));
        p.text(h.1, rect(x, 144.0, step, 20.0), style(14.0, 400, white(1.0), Align::Center));
        p.text(&h.3, rect(x, 202.0, step, 18.0), style(12.0, 600, white(0.9), Align::Center));
    }
}
/// The card of the weather: its ground, clouds and rain that pass, and the words on top.
pub(crate) fn sky(s: &Sheet, gfx: &Rc<Gfx>, f: &Forecast, calm: bool, words: impl FnOnce(&mut Painter)) -> Result<()> {
    let all = rect(0.0, 0.0, s.w, s.h);
    let k = s.scale;
    s.layer(gfx, &s.root, all, weather_ground)?;
    let sky = group(gfx, &s.root)?;
    round_clip(&sky, s.px(all), 24.0 * k)?;
    if f.cloudy {
        for (x, y, w, t) in [(-40.0, -30.0, 260.0, 26.0), (150.0, -50.0, 320.0, 38.0)] {
            let r = s.px(rect(x, y, w, w * 0.55));
            let cloud = soft(&gfx.compositor, r, white(0.13))?;
            sky.Children()?.InsertAtTop(&cloud)?;
            if !calm {
                travel(&cloud, (r.x - 60.0 * k, r.y), (r.x + 120.0 * k, r.y), Duration::from_secs_f32(t))?;
            }
        }
    }
    if f.wet {
        let h = all.h * 2.0;
        let falling = s.layer(gfx, &sky, rect(0.0, -all.h, all.w, h), rain)?;
        if !calm {
            travel(&falling.visual, (0.0, -all.h * k), (-all.h * 0.3 * k, 0.0), Duration::from_millis(1600))?;
        }
    }
    s.layer(gfx, &s.root, all, words)?;
    Ok(())
}
/// The planet itself, turning, with its night side; `at`: its middle and radius on the card.
pub(crate) fn globe(s: &Sheet, gfx: &Rc<Gfx>, at: (f32, f32, f32), done: usize, total: usize, calm: bool) -> Result<()> {
    let k = s.scale;
    let grown = looks::grown(done, total);
    let (cx, cy, r) = at;
    let air = s.px(rect(cx - r * 1.5, cy - r * 1.5, r * 3.0, r * 3.0));
    s.root.Children()?.InsertAtTop(&soft(&gfx.compositor, air, rgb(0x5fb8ff).alpha(0.10 + 0.30 * grown))?)?;
    let maps = looks::planet(grown, AROUND, MAP);
    let wide = (AROUND + MAP) as u32;
    let (ground, lights) = (Bitmap::new(wide, MAP as u32, maps.ground), Bitmap::new(wide, MAP as u32, maps.lights));
    let globe = group(gfx, &s.root)?;
    disc_clip(&globe, cx * k, cy * k, r * k)?;
    let map = rect(cx - r, cy - r, r * 2.0 * wide as f32 / MAP as f32, r * 2.0);
    let turn = r * 2.0 * AROUND as f32 / MAP as f32;
    let turning = |v: &Visual| if calm { Ok(()) } else { travel(v, (map.x * k, map.y * k), ((map.x - turn) * k, map.y * k), Duration::from_secs(60)) };
    let land = s.layer(gfx, &globe, map, |p| p.image(&ground, p.area(), 0.0, 1.0))?;
    turning(&land.visual.cast()?)?;
    s.layer(gfx, &globe, rect(cx - r, cy - r, r * 2.0, r * 2.0), |p| shade(p, grown))?;
    // The lights of the towns only where it is night.
    let night = group(gfx, &globe)?;
    round_clip(&night, s.px(rect(cx + r * 0.2, cy - r, r, r * 2.0)), 0.0)?;
    let towns = s.layer(gfx, &night, map, |p| p.image(&lights, p.area(), 0.0, 1.0))?;
    turning(&towns.visual.cast()?)?;
    Ok(())
}
/// A still of it, for the pictures of the tests.
#[cfg(test)]
pub(crate) fn globe_still(p: &mut Painter, at: (f32, f32, f32), done: usize, total: usize, land: &Bitmap, lights: &Bitmap) {
    let (cx, cy, r) = at;
    let grown = looks::grown(done, total);
    let map = rect(0.0, 0.0, r * 2.0 * land.w as f32 / MAP as f32, r * 2.0);
    p.inner(rect(cx - r, cy - r, r * 2.0, r * 2.0), |p| {
        p.image_through(land, map, rect(0.0, 0.0, r * 2.0, r * 2.0), r, 1.0);
        shade(p, grown);
        p.image_through(lights, map, rect(r * 1.2, r * 0.4, r * 0.5, r * 1.2), 0.0, 1.0);
    });
}
/// Short slanted streaks, drawn twice as high as the card so that they can fall past it without a gap.
fn rain(p: &mut Painter) {
    let a = p.area();
    let half = a.h / 2.0;
    for i in 0..46u32 {
        // Spread by a fixed rule, so that the two halves are the same.
        let x = (i * 97 % 46) as f32 / 46.0 * a.w;
        let y = (i * 29 % 46) as f32 / 46.0 * half;
        for dy in [0.0, half] {
            for k in 0..6 {
                p.circle(x - k as f32 * 0.6, y + dy + k as f32 * 2.0, 0.7, rgb(0x9fd4ff).alpha(0.10 + 0.05 * k as f32));
            }
        }
    }
}

pub(crate) const PLANET_SIZE: (f32, f32) = (360.0, 420.0);
/// The middle of the planet on its card, and its radius.
const GLOBE: (f32, f32, f32) = (180.0, 204.0, 120.0);
/// The maps are this high in pixels and `AROUND` wide for one turn.
pub(crate) const MAP: usize = 200;
pub(crate) const AROUND: usize = MAP * 3;

pub(crate) fn space(p: &mut Painter) {
    let a = p.area();
    p.fill_gradient(a, 24.0, &[(0.0, rgb(0x0a1224).alpha(0.97)), (1.0, rgb(0x04070d).alpha(0.97))], false);
    p.stroke(a, 24.0, 1.0, white(0.10));
    for i in 0..60u32 {
        let x = 12.0 + (i * 211) as f32 % (a.w - 23.0);
        let y = 12.0 + (i * 131) as f32 % (a.h - 23.0);
        p.circle(x, y, if i % 7 == 0 { 1.2 } else { 0.7 }, white(0.12 + (i % 5) as f32 * 0.07));
    }
}
/// The night that lies on the right half, the dimming towards the edge and the thin blue of the air.
fn shade(p: &mut Painter, grown: f32) {
    let a = p.area();
    let r = a.w / 2.0;
    p.fill_gradient(a, r, &[(0.0, Color::BLACK.alpha(0.0)), (0.45, Color::BLACK.alpha(0.08)), (0.68, rgb(0x01030a).alpha(0.76)), (1.0, rgb(0x01030a).alpha(0.95))], true);
    for i in 0..14 {
        let k = i as f32;
        p.arc(r, r, r - 1.0 - k, 1.6, 0.0, 1.0, Color::BLACK.alpha(0.30 * (1.0 - k / 14.0)));
    }
    p.arc(r, r, r - 0.8, 1.6, 0.55, 1.0, rgb(0x8fd8ff).alpha(0.15 + 0.6 * grown));
}
/// What makes the planet grow.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Of {
    /// The study blocks of his planner.
    Blocks,
    /// The to-dos of the bar.
    Own,
    /// The planner has none for today, and neither has the bar.
    NoBlocks,
    /// The planner has not said anything of today yet.
    Waits,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Grows {
    pub done: usize,
    pub total: usize,
    pub of: Of,
}
impl crate::state::State {
    /// The blocks of the planner where there are any, and today's to-dos of the bar everywhere else.
    pub(crate) fn grows(&self) -> Grows {
        let (done, total) = self.done_today();
        let of = match (total, self.cfg.home.pulse) {
            _ if !self.day_blocks.is_empty() => {
                return Grows { done: self.day_blocks.iter().filter(|b| b.done).count(), total: self.day_blocks.len(), of: Of::Blocks };
            }
            (0, true) if self.plan_known() => Of::NoBlocks,
            (0, true) => Of::Waits,
            _ => Of::Own,
        };
        Grows { done, total, of }
    }
}
fn planet_words(p: &mut Painter, g: Grows) {
    planet_said(p, g, (20.0, 356.0));
}
/// `at`: how far down the number of blocks and the line below the planet stand.
pub(crate) fn planet_said(p: &mut Painter, Grows { done, total, of }: Grows, at: (f32, f32)) {
    let w = p.area().w;
    let count = |s: &str| s.replacen("{}", &done.to_string(), 1).replacen("{}", &total.to_string(), 1);
    let head = match of {
        Of::Blocks => count(tr("{} of {} blocks today")),
        Of::Own if total > 0 => count(tr("{} of {} to-dos done today")),
        Of::Own => tr("No to-dos for today").into(),
        Of::NoBlocks => tr("No study blocks today").into(),
        Of::Waits => tr("Waiting for today's plan").into(),
    };
    p.text(&head, rect(12.0, at.0, w - 24.0, 28.0), style(17.0, 600, white(0.95), Align::Center));
    let line = match looks::stage(done, total) {
        _ if of == Of::NoBlocks => tr("A free day. Enjoy it."),
        _ if of == Of::Waits => tr("It comes as soon as your planner answers."),
        Stage::Rock if of == Of::Own => tr("Bare rock. The first water comes with the first tick."),
        Stage::Rock => tr("Bare rock. The first water comes with the first block."),
        Stage::Seas => tr("The seas are filling."),
        Stage::Green => tr("Green on the land."),
        Stage::Clouds => tr("Clouds, and the first lights."),
        Stage::Alive => tr("Alive. The night side is lit."),
    };
    p.text(line, rect(16.0, at.1, w - 32.0, 36.0), TextStyle { wrap: true, ..style(13.5, 400, white(0.7), Align::Center) });
}

fn caption(p: &mut Painter, text: &str) {
    let w = p.measure(text, 13.0, 600) + 28.0;
    let a = rect(0.0, 0.0, w.min(p.area().w), p.area().h);
    p.fill(a, a.h / 2.0, Color::BLACK.alpha(0.55));
    p.text(text, a, style(13.0, 600, white(0.95), Align::Center));
}
/// One photo on the card. A wide one fills it; a tall one is shown whole, over itself blurred and dimmed, so that no head
/// is cut off.
fn photo(p: &mut Painter, picture: &Bitmap, behind: Option<&Bitmap>) {
    let a = p.area();
    match behind {
        None => p.image(picture, a, 0.0, 1.0),
        Some(b) => {
            p.fill(a, 0.0, rgb(0x05080a));
            p.image(b, a, 0.0, 0.55);
            p.image_fit(picture, a, 1.0);
        }
    }
}
fn fills(w: u32, h: u32) -> bool {
    (1.4..=2.1).contains(&(w as f32 / h.max(1) as f32))
}

/// The words over the whole screen.
fn orb_words(p: &mut Painter, said: &(String, String)) {
    let a = p.area();
    let wide = (a.w * 0.72).min(900.0);
    let x = (a.w - wide) / 2.0;
    p.text(&said.0, rect(x, 0.0, wide, 28.0), style(17.0, 400, white(0.55), Align::Center));
    p.text(&said.1, rect(x, 34.0, wide, a.h - 34.0 - 30.0), TextStyle { wrap: true, ..style(30.0, 300, white(0.96), Align::Center) });
    p.text(tr("Press Esc or click to close"), rect(x, a.h - 24.0, wide, 22.0), style(12.0, 400, white(0.35), Align::Center));
}
/// Fine grains around the orb. The picture of the orb is small and soft when it is this large; these stay sharp.
fn grains(p: &mut Painter, accent: Color) {
    let a = p.area();
    let (cx, cy, r) = (a.w / 2.0, a.h / 2.0, a.w / 2.0);
    for i in 0..260u32 {
        let turn = i as f32 * 2.399963;
        let out = r * (0.66 + 0.33 * ((i * 73 % 101) as f32 / 101.0));
        let (s, c) = turn.sin_cos();
        p.circle(cx + out * c, cy + out * s, 0.6 + (i % 4) as f32 * 0.25, accent.alpha(0.10 + (i % 6) as f32 * 0.06));
    }
}

impl App {
    fn looks_scene(&self) -> Scene {
        Scene {
            hidden: !self.visible,
            locked: self.locked,
            game: self.game || self.playing,
            full_screen: !self.covered.is_empty(),
            meeting: !self.nobody_talks() || !self.ears.in_use.camera.is_empty(),
            low_power: crate::orb::calm(&self.st, false),
        }
    }
    pub(crate) fn calm(&self) -> bool {
        crate::orb::calm(&self.st, self.motion.reduced)
    }

    /// The name was said.
    pub fn looks_called(&mut self) {
        self.bigger.talk = true;
    }

    /// After every round: what should be on the screen now.
    pub fn looks_sync(&mut self) {
        self.planet_watch();
        self.pins_sync();
        self.away_sync();
        if self.bigger.orb.is_none() && self.bigger.card.is_none() && !self.bigger.talk {
            return;
        }
        if !self.looks_scene().free() {
            // At once: whatever begins now must not see it for another moment.
            self.orb_away(false);
            self.card_away(false);
            self.bigger.going.clear();
            return;
        }
        let voice = Voice {
            by_name: self.bigger.talk,
            panel: self.panel() == Some(&What::Ask),
            listens: self.ears.turn.is_some(),
            thinks: matches!(self.st.brain, Brain::Thinking(_)) || self.ears.chosen.is_some(),
            speaks: self.st.speaking.is_some(),
            asks: self.st.confirm.is_some(),
        };
        if self.st.cfg.looks.orb && voice.orb() {
            self.cancel(Tick::Orb);
            if self.bigger.orb.is_none() {
                self.orb_come();
            }
            self.orb_update();
        } else if self.bigger.orb.is_some() {
            if voice.asks || !voice.panel || !self.st.cfg.looks.orb {
                // He has to see what is under it.
                self.orb_away(false);
            } else {
                self.orb_update();
                if !self.waiting(Tick::Orb) {
                    self.after(Tick::Orb, LINGER);
                }
            }
        } else if !voice.listens && !voice.thinks && !voice.speaks {
            self.bigger.talk = false;
        }
    }

    pub fn looks_tick(&mut self, t: Tick) {
        match t {
            Tick::Orb => self.orb_away(true),
            Tick::Card => self.card_away(true),
            Tick::Gone => self.bigger.going.clear(),
            Tick::Slide => self.next_photo(),
            _ => {}
        }
    }

    /// What happened in a window of a look is for the looks alone. `true`: it was.
    pub fn looks_event(&mut self, e: &Ev) -> bool {
        if self.away_event(e) || self.desk_event(e) {
            return true;
        }
        let orb = self.bigger.orb.as_ref().map(|o| o.sheet.input);
        let card = self.bigger.card.as_ref().map(|c| c.sheet.input);
        let gone = self.bigger.going.iter().map(|s| s.input);
        let ours = |h: isize| orb == Some(h) || card == Some(h) || gone.clone().any(|g| g == h);
        match e {
            Ev::Escape => self.orb_away(true),
            // Whoever types wants to see what he types. The key still does what it does.
            Ev::Key(_) | Ev::Char(_) if orb.is_some() => {
                self.orb_away(false);
                return false;
            }
            // On letting go, so that no half of a click reaches what lies under it.
            Ev::Release(h, ..) if orb == Some(*h) => self.orb_away(true),
            Ev::Release(h, ..) if card == Some(*h) => self.card_away(true),
            Ev::Press(h, ..) | Ev::Release(h, ..) | Ev::Move(h, ..) | Ev::Leave(h) | Ev::Twice(h, ..) | Ev::Wheel(h, ..) | Ev::Active(h, _) if ours(*h) => {}
            _ => return false,
        }
        true
    }
    /// The bar was raised above everything, so what is on show goes above the bar again.
    pub fn looks_raise(&self) {
        for s in self.bigger.orb.iter().map(|o| &o.sheet).chain(self.bigger.card.iter().map(|c| &c.sheet)) {
            win::raise(s.show);
            win::raise(s.input);
        }
        self.away_raise();
    }
    /// Before the screens are made anew, and before the program ends.
    pub fn looks_close(&mut self) {
        self.away_close();
        self.orb_away(false);
        self.card_away(false);
        self.bigger.going.clear();
    }
    /// What was ticked is not news for the card that comes by itself.
    pub(crate) fn looks_quiet(&mut self) {
        self.bigger.ticked = None;
    }

    // The orb.

    fn orb_come(&mut self) {
        let Some(id) = self.shown.panel.as_ref().map(|p| p.monitor) else { return };
        let Some(m) = self.screen(id).map(|s| s.m.clone()) else { return };
        if util::presenting() {
            return;
        }
        match self.orb_made(&m) {
            Ok(o) => {
                if !self.calm() {
                    let _ = fade(&o.sheet.root, Some(0.0), 1.0, FADE, Duration::ZERO);
                }
                self.bigger.orb = Some(o);
                if !self.run.hands_off {
                    win::escape(self.link_host(), true);
                }
            }
            Err(e) => {
                // Not tried again until the name is said again.
                self.bigger.talk = false;
                eprintln!("the orb cannot be shown: {e}");
            }
        }
    }
    fn orb_made(&self, m: &Monitor) -> Result<OrbLook> {
        let gfx = self.gfx.clone();
        let scale = m.scale * self.st.cfg.general.size.factor();
        let sheet = Sheet::new(&gfx, (m.x, m.y, m.w, m.h), scale, 0.0)?;
        let c = &gfx.compositor;
        let accent = self.st.pal.accent;
        let calm = self.calm();
        let side = (sheet.h * 0.56).min(sheet.w * 0.6);
        let (cx, cy) = (sheet.w / 2.0, sheet.h * 0.36);
        let around = |k: f32| sheet.px(rect(cx - side * k / 2.0, cy - side * k / 2.0, side * k, side * k));
        let kids = sheet.root.Children()?;
        kids.InsertAtTop(&flat(c, rect(0.0, 0.0, m.w as f32, m.h as f32), rgb(0x030705).alpha(0.97))?)?;
        kids.InsertAtTop(&soft(c, around(1.5), accent.alpha(0.16))?)?;
        let dust = sheet.layer(&gfx, &sheet.root, rect(cx - side * 0.6, cy - side * 0.6, side * 1.2, side * 1.2), |p| grains(p, accent))?;
        if !calm {
            let half = side * 0.6 * scale;
            spin(&dust.visual, (half, half), Duration::from_secs(80))?;
        }
        let holder = group(&gfx, &sheet.root)?;
        let px = side * scale;
        let half = SIDE as f32 / 2.0;
        holder.SetSize(Vector2 { X: SIDE as f32, Y: SIDE as f32 })?;
        holder.SetCenterPoint(at(half, half))?;
        holder.SetScale(Vector3 { X: px / SIDE as f32, Y: px / SIDE as f32, Z: 1.0 })?;
        holder.SetOffset(at(cx * scale - half, cy * scale - half))?;
        let said = (String::new(), String::new());
        let words = sheet.layer(&gfx, &sheet.root, rect(0.0, sheet.h * 0.66, sheet.w, sheet.h * 0.32), |p| orb_words(p, &said))?;
        Ok(OrbLook { sheet, words, said, holder, reel: None, calm })
    }
    fn orb_update(&mut self) {
        let calm = self.calm();
        let state = crate::orb::state(&self.st);
        let headline = crate::orb::says(&self.st);
        let asked = self.st.draft(Field::Search).trim().to_string();
        let gfx = self.gfx.clone();
        let accent = self.st.pal.accent;
        let Some(o) = &mut self.bigger.orb else { return };
        // Between two states there may be nothing to say: then what was said last stays.
        let said = (asked, headline.unwrap_or_else(|| o.said.1.clone()));
        if said != o.said {
            let (w, h, k) = (o.sheet.w, o.sheet.h * 0.32, o.sheet.scale);
            if o.words.paint(w, h, k, |p| orb_words(p, &said)).is_ok() {
                o.said = said;
            }
        }
        if o.reel.as_ref().is_some_and(|r| r.0 == state) && o.calm == calm {
            return;
        }
        let Some(sheet) = crate::orb::pictures(state, accent) else { return };
        let made = (|| -> Result<Reel> {
            let play = smooth_core::orb::moves(state, calm).map(|p| (p.fps, p.times));
            let reel = Reel::new(&gfx, rect(0.0, 0.0, SIDE as f32, SIDE as f32), &sheet, FRAMES, COLS, smooth_core::orb::still(state), play)?;
            let kids = o.holder.Children()?;
            kids.RemoveAll()?;
            kids.InsertAtTop(&reel.visual)?;
            Ok(reel)
        })();
        if let Ok(reel) = made {
            (o.reel, o.calm) = (Some((state, reel)), calm);
        }
    }
    /// `gently`: it fades. It stays away until the name is said again.
    fn orb_away(&mut self, gently: bool) {
        self.cancel(Tick::Orb);
        self.bigger.talk = false;
        let Some(o) = self.bigger.orb.take() else { return };
        win::escape(self.link_host(), false);
        self.sheet_away(o.sheet, gently);
    }
    fn sheet_away(&mut self, sheet: Sheet, gently: bool) {
        if !gently || self.calm() {
            return;
        }
        // It takes no more clicks while it fades.
        win::region(sheet.input, &[]);
        if fade(&sheet.root, None, 0.0, FADE, Duration::ZERO).is_ok() {
            self.bigger.going.push(sheet);
            self.later(Tick::Gone, FADE.as_millis() as u64 + 40);
        }
    }

    // The cards.

    fn planet_watch(&mut self) {
        let g = self.st.grows();
        let day = if g.of == Of::Own { self.st.today() } else { smooth_core::pulse::today(self.st.now) };
        // Blocks and to-dos are counted each for itself: going from one to the other is no tick.
        let now = (day.at(0) + g.of as i64, g.done);
        let grew = looks::ticked(self.bigger.ticked, now);
        self.bigger.ticked = Some(now);
        if grew && self.st.cfg.looks.planet {
            self.looks_show(Card::Planet);
        }
    }
    /// Put a card on the screen, in the place of any other. Nothing happens where nothing may cover the screen.
    pub fn looks_show(&mut self, kind: Card) {
        let on = match kind {
            Card::Weather => self.st.cfg.looks.weather,
            Card::Planet => self.st.cfg.looks.planet,
            Card::Photos => self.st.cfg.looks.slideshow,
        };
        if !on || !self.looks_scene().free() || util::presenting() {
            return;
        }
        if kind == Card::Photos && self.st.cfg.looks.photos.is_empty() {
            return;
        }
        if kind == Card::Weather && forecast(&self.st).is_none() {
            return;
        }
        let here = self.here();
        let Some(m) = self.screen(here).or_else(|| self.screens.first()).map(|s| s.m.clone()) else { return };
        let scale = m.scale * self.st.cfg.general.size.factor();
        let (w, h) = match kind {
            Card::Weather => WEATHER_SIZE,
            Card::Planet => PLANET_SIZE,
            Card::Photos => {
                let w = (m.w as f32 / scale * 0.6).min(820.0);
                (w, w * 9.0 / 16.0)
            }
        };
        let (pw, ph) = ((w * scale).round() as i32, (h * scale).round() as i32);
        let edge = (EDGE * scale) as i32;
        // The cards stand in the upper right corner, clear of the pill; the photos in the middle.
        let (x, y) = match kind {
            Card::Photos => (m.x + (m.w - pw) / 2, m.y + (m.h - ph) / 2),
            // The one that is on the desktop comes forward from there.
            _ => {
                let y = self.bigger.pins.top(kind).unwrap_or((down(0.0) * scale) as i32);
                (m.x + m.w - pw - edge, m.y + y.min(m.h - ph - edge))
            }
        };
        self.card_away(false);
        let made = (|| -> Result<OnShow> {
            let sheet = Sheet::new(&self.gfx, (x, y, pw, ph), scale, 24.0)?;
            self.card_made(kind, sheet)
        })();
        let card = match made {
            Ok(c) => c,
            Err(e) => return eprintln!("the card cannot be shown: {e}"),
        };
        if !self.calm() {
            let _ = fade(&card.sheet.root, Some(0.0), 1.0, FADE, Duration::ZERO);
        }
        let width = (w * scale * 1.15) as u32;
        self.bigger.card = Some(card);
        match kind {
            Card::Weather => self.later(Tick::Card, WEATHER),
            Card::Planet => self.later(Tick::Card, PLANET),
            Card::Photos => {
                self.later(Tick::Card, ALBUM);
                self.album(width);
            }
        }
    }
    fn card_made(&self, kind: Card, sheet: Sheet) -> Result<OnShow> {
        let gfx = self.gfx.clone();
        let calm = self.calm();
        let accent = self.st.pal.accent;
        let all = rect(0.0, 0.0, sheet.w, sheet.h);
        let k = sheet.scale;
        let mut card = OnShow { kind, sheet, frame: None, caption: None, pictures: vec![] };
        let s = &card.sheet;
        match kind {
            Card::Weather => {
                let Some(f) = forecast(&self.st) else { return Err(windows::core::Error::empty()) };
                sky(s, &gfx, &f, calm, |p| weather_words(p, &f, accent))?;
            }
            Card::Planet => {
                let g = self.st.grows();
                s.layer(&gfx, &s.root, all, space)?;
                globe(s, &gfx, GLOBE, g.done, g.total, calm)?;
                s.layer(&gfx, &s.root, all, |p| planet_words(p, g))?;
            }
            Card::Photos => {
                s.layer(&gfx, &s.root, all, |p| p.fill(p.area(), 24.0, rgb(0x05080a)))?;
                let frame = group(&gfx, &s.root)?;
                round_clip(&frame, s.px(all), 24.0 * k)?;
                let label = s.layer(&gfx, &s.root, rect(18.0, all.h - 44.0, all.w - 36.0, 28.0), |_| {})?;
                (card.frame, card.caption) = (Some(frame), Some(label));
            }
        }
        Ok(card)
    }
    fn card_away(&mut self, gently: bool) {
        self.cancel(Tick::Card);
        self.cancel(Tick::Slide);
        let Some(c) = self.bigger.card.take() else { return };
        self.bigger.turn = self.bigger.turn.wrapping_add(1);
        self.bigger.files = vec![];
        self.sheet_away(c.sheet, gently);
    }

    // His photos.

    /// Read the names in the folder, and the first picture, away from the interface.
    fn album(&mut self, width: u32) {
        let folder = self.st.cfg.looks.photos.clone();
        self.bigger.turn = self.bigger.turn.wrapping_add(1);
        let (turn, link) = (self.bigger.turn, self.link.clone());
        util::thread("photos", move || {
            let mut files: Vec<String> = std::fs::read_dir(&folder)
                .into_iter()
                .flatten()
                .filter_map(|e| e.ok())
                .filter(|e| e.file_type().is_ok_and(|t| t.is_file()) && looks::is_photo(&e.file_name().to_string_lossy()))
                .map(|e| e.path().to_string_lossy().into_owned())
                .take(5000)
                .collect();
            files.sort();
            link.send(Msg::Album(turn, files, width));
        });
    }
    pub fn album_read(&mut self, turn: u32, files: Vec<String>, width: u32) {
        if turn != self.bigger.turn || self.bigger.card.as_ref().is_none_or(|c| c.kind != Card::Photos) {
            return;
        }
        if files.is_empty() {
            self.card_away(false);
            let folder = self.st.cfg.looks.photos.clone();
            return self.say(tr("No photos in that folder"), &folder);
        }
        (self.bigger.files, self.bigger.next) = (files, 0);
        self.load_photo(width);
    }
    /// The next one that can be read, away from the interface.
    fn load_photo(&mut self, width: u32) {
        let n = self.bigger.files.len();
        if n == 0 {
            return;
        }
        // A few in a row may be broken; more than that and it waits for the next turn.
        let picks: Vec<(usize, String)> = (0..n.min(5)).map(|i| (self.bigger.next + i) % n).map(|i| (i, self.bigger.files[i].clone())).collect();
        let (turn, link) = (self.bigger.turn, self.link.clone());
        util::thread("photo", move || {
            let found = picks.iter().find_map(|(i, f)| image::photo(f, width).ok().map(|p| (*i, p)));
            link.send(Msg::Photo(turn, found));
        });
    }
    fn next_photo(&mut self) {
        let Some(c) = self.bigger.card.as_ref().filter(|c| c.kind == Card::Photos) else { return };
        let width = (c.sheet.w * c.sheet.scale * 1.15) as u32;
        self.load_photo(width);
    }
    pub fn photo_read(&mut self, turn: u32, found: Option<(usize, Pixels)>) {
        if turn != self.bigger.turn {
            return;
        }
        let calm = self.calm();
        let gfx = self.gfx.clone();
        let total = self.bigger.files.len();
        let folder = std::path::Path::new(&self.st.cfg.looks.photos).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let Some(c) = self.bigger.card.as_mut().filter(|c| c.kind == Card::Photos) else { return };
        let Some((i, pixels)) = found else {
            self.bigger.next += 5;
            return self.later(Tick::Slide, SLIDE);
        };
        self.bigger.next = i + 1;
        let all = rect(0.0, 0.0, c.sheet.w, c.sheet.h);
        let shown = (|| -> Result<()> {
            let Some(frame) = &c.frame else { return Ok(()) };
            let behind = (!fills(pixels.w, pixels.h)).then(|| {
                let mut small = pixels.shrink((pixels.w / 12).max(1), (pixels.h / 12).max(1));
                small.blur(2);
                Bitmap::new(small.w, small.h, small.bgra)
            });
            let picture = Bitmap::new(pixels.w, pixels.h, pixels.bgra);
            let layer = c.sheet.layer(&gfx, frame, all, |p| photo(p, &picture, behind.as_deref()))?;
            picture.rest();
            let v: Visual = layer.visual.cast()?;
            if !calm {
                fade(&v, Some(0.0), 1.0, Duration::from_millis(900), Duration::ZERO)?;
                let k = c.sheet.scale;
                draw_near(&v, (all.w * k * 0.5, all.h * k * 0.45), 1.02, 1.10, Duration::from_millis(SLIDE + 1200))?;
            }
            c.pictures.push(v);
            // The one before stays under the new one while that comes; older ones are let go.
            while c.pictures.len() > 2 {
                frame.Children()?.Remove(&c.pictures.remove(0))?;
            }
            if let Some(l) = &c.caption {
                let text = format!("{folder}  {} / {total}", i + 1);
                l.paint(all.w - 36.0, 28.0, c.sheet.scale, |p| caption(p, &text))?;
            }
            Ok(())
        })();
        if let Err(e) = shown {
            eprintln!("a photo cannot be shown: {e}");
        }
        // One photo alone stays where it is.
        if total > 1 {
            self.later(Tick::Slide, SLIDE);
        }
    }

    /// Whether the day is one the card can speak of.
    pub fn weather_asked(&mut self, day: Date) {
        if day == self.st.today() {
            self.looks_show(Card::Weather);
        }
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::render::tests::drawing;

    fn state_of() -> State {
        let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, polish: false };
        let mut st = State::new(Default::default(), look);
        st.now = Date { y: 2026, m: 12, d: 29 }.at(20 * 60);
        st
    }
    pub(crate) fn rainy() -> State {
        use smooth_core::feeds::{Sky, Town, Weather};
        let mut st = state_of();
        st.cfg.weather.town = Some(Town { name: "Lisbon".into(), region: String::new(), lat: 38.7, lon: -9.1 });
        st.weather = Some(Weather { sun: vec![],
            temp: 14.2,
            feels: 13.0,
            wind: 9.0,
            humidity: 70.0,
            sky: Sky::Cloudy,
            day: false,
            hours: (20..28).map(|h| ((h % 24) as u8, 14.0 - (h - 20) as f32 * 0.5, if h >= 21 { Sky::Rain } else { Sky::Cloudy }, if h >= 21 { 70.0 } else { 10.0 })).collect(),
            days: vec![(st.today(), 10.0, 19.0, Sky::Rain)],
        });
        st
    }
    /// With `SMOOTH_LOOKS_OUT` set to a folder, what is drawn is written there as raw BGRA, to be looked at.
    fn keep(name: &str, w: u32, h: u32, bgra: &[u8]) {
        if let Ok(dir) = std::env::var("SMOOTH_LOOKS_OUT") {
            let _ = std::fs::write(format!("{dir}/{name}-{w}x{h}.bgra"), bgra);
        }
    }
    fn painted(gfx: &Rc<Gfx>, name: &str, (w, h): (f32, f32), draw: impl FnOnce(&mut Painter)) -> Vec<u8> {
        let (w, h) = (w as u32, h as u32);
        let v = gfx.offscreen(w, h, 1.0, draw).unwrap();
        keep(name, w, h, &v);
        assert!(v.as_chunks::<4>().0.iter().filter(|p| p[3] > 0).count() > (w * h / 1000) as usize, "{name} is empty");
        v
    }

    #[test]
    fn the_weather_card_speaks_only_of_today() {
        let mut st = rainy();
        let f = forecast(&st).unwrap();
        assert_eq!((f.title.as_str(), f.temp.as_str(), f.say.as_str()), ("Lisbon, tonight", "14°", "Rain from 21:00. Take an umbrella."));
        assert!(f.wet && f.cloudy && f.hours.len() == HOURS);
        st.now += 86400;
        assert!(forecast(&st).is_none(), "yesterday's forecast");
        // Just after midnight the evening's reading is still there, without the hours that went by.
        st.now = Date { y: 2026, m: 12, d: 30 }.at(60);
        assert_eq!(forecast(&st).unwrap().hours.first().unwrap().0, "1:00");
        st.now = Date { y: 2026, m: 12, d: 30 }.at(6 * 60);
        assert!(forecast(&st).is_none(), "by the morning it is too old");
        st.now = Date { y: 2026, m: 12, d: 29 }.at(20 * 60);
        st.cfg.weather.town = None;
        assert!(forecast(&st).is_none(), "without a town nothing is shown");
    }
    #[test]
    fn every_look_paints() {
        drawing(|gfx| {
            let st = rainy();
            let f = forecast(&st).unwrap();
            let accent = rgb(0x4ade80);
            painted(&gfx, "weather", WEATHER_SIZE, |p| {
                weather_ground(p);
                weather_words(p, &f, accent);
            });
            painted(&gfx, "rain", (430.0, 640.0), rain);
            for (n, (done, total)) in [(0, 5), (2, 5), (5, 5)].into_iter().enumerate() {
                let maps = looks::planet(looks::grown(done, total), AROUND, MAP);
                let wide = (AROUND + MAP) as u32;
                let ground = Bitmap::new(wide, MAP as u32, maps.ground);
                let lights = Bitmap::new(wide, MAP as u32, maps.lights);
                let (cx, cy, r) = GLOBE;
                painted(&gfx, &format!("planet{n}"), PLANET_SIZE, |p| {
                    space(p);
                    let map = rect(0.0, 0.0, r * 2.0 * wide as f32 / MAP as f32, r * 2.0);
                    p.inner(rect(cx - r, cy - r, r * 2.0, r * 2.0), |p| {
                        p.image_through(&ground, map, rect(0.0, 0.0, r * 2.0, r * 2.0), r, 1.0);
                        shade(p, looks::grown(done, total));
                        p.image_through(&lights, map, rect(r * 1.2, r * 0.4, r * 0.5, r * 1.2), 0.0, 1.0);
                    });
                    planet_words(p, Grows { done, total, of: Of::Own });
                });
            }
            painted(&gfx, "orb-words", (1280.0, 230.0), |p| orb_words(p, &("What do I have left today?".into(), "Two things: call the dentist and water the plants.".into())));
            painted(&gfx, "grains", (600.0, 600.0), |p| grains(p, accent));
            let tall = Bitmap::new(60, 90, [40, 120, 200, 255].repeat(60 * 90));
            painted(&gfx, "photo", (320.0, 180.0), |p| photo(p, &tall, Some(&tall)));
            assert!(!fills(60, 90) && fills(160, 90) && fills(300, 200) && !fills(400, 100));
        });
    }
}
