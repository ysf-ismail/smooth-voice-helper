//! The away screen: when nobody has touched the mouse or the keys for some minutes, what is on the screen softens behind
//! frosted glass, and in front of it come the day, the time, the month, the weather and how busy the laptop is.
//!
//! It is one window over each screen and nothing else: nothing on the desktop is moved or hidden for it. It is no lock,
//! says nothing private, and never keeps the screen or the laptop awake. The first move of the mouse or a key ends it,
//! and that one click or key reaches nothing.
use crate::app::{App, Tick};
use crate::looks::{self as cards, Forecast, Sheet};
use crate::state::State;
use crate::win::{self, Ev};
use smooth_compose::glass::fade;
use smooth_compose::parts::{flat, frosted};
use smooth_compose::{Align, Gfx, Layer, Painter, TextStyle};
use smooth_core::color::{rgb, Color};
use smooth_core::date::Date;
use smooth_core::i18n::{long_date, month, tr, weekday, weekday_short};
use smooth_core::looks::Rest;
use smooth_core::rtl;
use smooth_core::{rect, Rect};
use smooth_platform::{idle, keys, util};
use std::rc::Rc;
use std::time::Duration;
use windows::core::Interface;
use windows::UI::Composition::{ContainerVisual, Visual};
use windows_numerics::Vector3;

/// The size it is laid out for, in units; a smaller screen shows the same, smaller.
const WIDE: f32 = 1200.0;
const HIGH: f32 = 760.0;
/// While something stands in its way it is asked this often whether that is over.
const LATER: u64 = 30_000;
/// The pointer may tremble this far, in pixels, and it stays.
const STILL: i32 = 8;
/// Where the picture goes now and then, in units, so that nothing burns in.
const DRIFT: [(f32, f32); 8] = [(0.0, 0.0), (9.0, 4.0), (14.0, -5.0), (5.0, -11.0), (-8.0, -8.0), (-13.0, 2.0), (-7.0, 11.0), (4.0, 8.0)];

struct Shown {
    group: ContainerVisual,
    still: Layer,
    time: Layer,
    rings: Layer,
}
struct Cover {
    sheet: Sheet,
    /// Only the first screen says anything; the others are only softened.
    shown: Option<Shown>,
}
pub(crate) struct Away {
    covers: Vec<Cover>,
    /// Where the pointer was and when anything was last used, when it came.
    pointer: (i32, i32),
    used: u32,
    /// A button is held: the window stays until it is let go, so that the other half of the click reaches nothing either.
    held: bool,
    seconds: u32,
    /// The hook for the keys was put in for this alone.
    hooked: bool,
}

fn style(size: f32, weight: u16, color: Color, align: Align) -> TextStyle {
    TextStyle { size, weight, align, color, wrap: false }
}
fn white(a: f32) -> Color {
    Color::WHITE.alpha(a)
}

/// Letters set wide apart. Arabic is joined writing and stays as it is.
fn spaced(p: &mut Painter, s: &str, a: Rect, size: f32, weight: u16, color: Color, gap: f32) {
    if rtl(s) {
        return p.text(s, a, style(size, weight, color, Align::Center));
    }
    let letters: Vec<String> = s.chars().map(String::from).collect();
    let wide: Vec<f32> = letters.iter().map(|l| p.measure(l, size, weight)).collect();
    let mut x = a.cx() - (wide.iter().sum::<f32>() + gap * letters.len().saturating_sub(1) as f32) / 2.0;
    for (l, w) in letters.iter().zip(wide) {
        p.text(l, rect(x, a.y, w + 2.0, a.h), style(size, weight, color, Align::Left));
        x += w + gap;
    }
}

/// The day, the date, the month and the weather: what changes rarely.
fn still_words(p: &mut Painter, today: Date, monday: bool, sky: Option<&Forecast>, accent: Color) {
    let day = weekday(today.weekday()).to_uppercase();
    spaced(p, &day, rect(0.0, 40.0, WIDE, 52.0), 36.0, 300, white(0.92), 20.0);
    let date = long_date(today);
    p.text(date.split_once(", ").map_or(date.as_str(), |d| d.1), rect(0.0, 304.0, WIDE, 30.0), style(22.0, 400, white(0.62), Align::Center));
    let (left, right) = if sky.is_some() { (80.0, 830.0) } else { (260.0, 650.0) };
    calendar(p, rect(left, 420.0, 290.0, 270.0), today, monday, accent);
    if let Some(f) = sky {
        sky_column(p, rect(430.0, 420.0, 340.0, 270.0), f, accent);
    }
    for (i, name) in [tr("Processor"), tr("Memory"), tr("Disk")].into_iter().enumerate() {
        p.text(name, rect(right + i as f32 * 100.0, 572.0, 90.0, 18.0), style(12.5, 400, white(0.66), Align::Center));
    }
}
fn calendar(p: &mut Painter, a: Rect, today: Date, monday: bool, accent: Color) {
    p.text(month(today.m), rect(a.x + 8.0, a.y, a.w - 16.0, 26.0), style(18.0, 600, accent, Align::Left));
    let step = a.w / 7.0;
    let first = Date::new(today.y, today.m, 1);
    let start = first.week_start(monday);
    for i in 0..7 {
        let name: String = weekday_short(start.add(i).weekday()).chars().take(2).collect();
        p.text(&name, rect(a.x + i as f32 * step, a.y + 42.0, step, 18.0), style(12.0, 400, white(0.55), Align::Center));
    }
    let skip = (first.days() - start.days()) as usize;
    for d in 1..=today.month_len() {
        let n = skip + usize::from(d) - 1;
        let cell = rect(a.x + (n % 7) as f32 * step, a.y + 68.0 + (n / 7) as f32 * 32.0, step, 30.0);
        let now = d == today.d;
        if now {
            p.fill(cell.center(30.0, 30.0), 15.0, accent);
        }
        let ink = if now { rgb(0x04140c) } else { white(if d < today.d { 0.50 } else { 0.90 }) };
        p.text(&d.to_string(), rect(cell.x, cell.y + 6.0, cell.w, 20.0), style(13.5, if now { 700 } else { 400 }, ink, Align::Center));
    }
}
fn sky_column(p: &mut Painter, a: Rect, f: &Forecast, accent: Color) {
    p.text(&f.temp, rect(a.x, a.y - 14.0, a.w / 2.0 + 20.0, 76.0), style(58.0, 200, white(0.96), Align::Right));
    p.text(f.glyph, rect(a.cx() + 40.0, a.y + 6.0, 60.0, 50.0), style(34.0, 400, white(1.0), Align::Left));
    p.text(&f.title, rect(a.x, a.y + 70.0, a.w, 22.0), style(14.0, 400, white(0.62), Align::Center));
    let n = f.hours.len().max(1);
    let step = a.w / n as f32;
    p.fill(rect(a.x + 20.0, a.y + 108.0, a.w - 40.0, 1.0), 0.0, white(0.12));
    for (i, h) in f.hours.iter().enumerate() {
        let x = a.x + i as f32 * step;
        p.text(&h.0, rect(x, a.y + 126.0, step, 18.0), style(12.0, 400, white(0.64), Align::Center));
        p.text(h.1, rect(x, a.y + 152.0, step, 26.0), style(18.0, 400, white(1.0), Align::Center));
        p.text(&h.3, rect(x, a.y + 186.0, step, 20.0), style(14.0, 600, if i == 0 { accent } else { white(0.88) }, Align::Center));
    }
}
/// The time large, the seconds small beside it.
fn time_words(p: &mut Painter, hours: &str, seconds: u32, accent: Color) {
    let wide = p.measure(hours, 168.0, 200);
    let x = (p.area().w - wide) / 2.0;
    p.text(hours, rect(x, 0.0, wide + 4.0, 206.0), style(168.0, 200, white(0.97), Align::Left));
    p.text(&format!("{seconds:02}"), rect(x + wide + 12.0, 132.0, 70.0, 40.0), style(30.0, 300, accent, Align::Left));
}
/// Processor, memory and disk, from 0 to 1.
fn ring_words(p: &mut Painter, full: [f32; 3], accent: Color) {
    for (i, v) in full.into_iter().enumerate() {
        let (cx, cy) = (45.0 + i as f32 * 100.0, 48.0);
        p.arc(cx, cy, 38.0, 6.0, 0.0, 1.0, white(0.12));
        p.arc(cx, cy, 38.0, 6.0, 0.0, v.clamp(0.0, 1.0), accent);
        p.text(&format!("{:.0}%", v.clamp(0.0, 1.0) * 100.0), rect(cx - 36.0, cy - 11.0, 72.0, 22.0), style(16.0, 600, white(0.95), Align::Center));
    }
}
fn full(st: &State) -> [f32; 3] {
    let s = &st.stats;
    let share = |part: u64, all: u64| if all > 0 { part as f32 / all as f32 } else { 0.0 };
    let disk = s.disks.iter().find(|d| d.letter.eq_ignore_ascii_case(&'C')).or(s.disks.first());
    [s.cpu, share(s.mem_used, s.mem_total), disk.map_or(0.0, |d| share(d.total.saturating_sub(d.free), d.total))]
}
/// Where the rings stand in the picture.
fn rings_at(weather: bool) -> Rect {
    rect(if weather { 830.0 } else { 650.0 }, 468.0, 290.0, 96.0)
}

/// Energy saver may be on all the time, also on the cable (his is). There is only something to save on the battery.
fn saves(saver: bool, battery: Option<smooth_platform::power::Battery>) -> bool {
    battery.is_some_and(|b| !b.plugged && (saver || b.saver))
}

/// Pixels in one unit on a screen of this many pixels.
fn scale_for(w: i32, h: i32, dpi: f32) -> f32 {
    dpi.min(w as f32 / WIDE).min(h as f32 / HIGH)
}

impl App {
    /// What stands in the way of it.
    fn rest_scene(&self) -> Rest {
        Rest {
            locked: self.locked,
            screen_off: !self.visible,
            full_screen: self.playing || self.game || !self.covered.is_empty() || util::presenting(),
            call: !self.nobody_talks() || !self.ears.in_use.camera.is_empty(),
            plays: self.st.track.as_ref().is_some_and(|t| t.playing),
            screen_held: false,
            helper: self.ears.turn.is_some() || self.ears.woken.is_some() || self.st.speaking.is_some() || matches!(self.st.brain, crate::state::Brain::Thinking(_)) || self.st.confirm.is_some(),
            panel: self.shown.panel.is_some() || self.shown.menu.is_some(),
            saver: saves(self.st.saver, self.st.battery),
        }
    }

    /// After every round: the count is running, and what is in the way takes it off the screen.
    pub(crate) fn away_sync(&mut self) {
        let minutes = self.st.cfg.looks.away;
        if self.bigger.away.is_some() {
            // A screen that was switched off keeps it, so that the key which wakes the screen is ours too.
            if minutes == 0 || !(Rest { screen_off: false, ..self.rest_scene() }).free() {
                self.away_close();
            }
            return;
        }
        // Where the program only tries itself it never comes.
        if minutes != self.bigger.away_set {
            self.bigger.away_set = minutes;
            self.cancel(Tick::Away);
        }
        if minutes > 0 && !self.run.hands_off && !self.waiting(Tick::Away) {
            self.after(Tick::Away, u64::from(minutes) * 60_000);
        }
    }
    /// The count has run out, unless something was used in between.
    pub(crate) fn away_due(&mut self) {
        let limit = u64::from(self.st.cfg.looks.away) * 60_000;
        if limit == 0 || self.run.hands_off || self.bigger.away.is_some() {
            return;
        }
        let idle = idle::idle_ms();
        if idle < limit {
            return self.later(Tick::Away, limit - idle + 200);
        }
        let scene = Rest { screen_held: idle::screen_held(), ..self.rest_scene() };
        if !scene.free() {
            eprintln!("the away screen waits: {scene:?}");
            return self.later(Tick::Away, LATER);
        }
        match self.away_made() {
            Ok(mut a) => {
                // The first key is ours. Without the hook for the keys it would reach the program in front.
                a.hooked = !keys::running();
                self.bigger.away = Some(a);
                keys::start(self.link.post(crate::jobs::Msg::Key));
                keys::AWAY.store(true, std::sync::atomic::Ordering::Relaxed);
                let _ = self.to.stats.send(None);
                self.after(Tick::AwaySecond, 1000);
            }
            Err(e) => {
                eprintln!("the away screen cannot be shown: {e}");
                self.later(Tick::Away, LATER);
            }
        }
    }
    fn away_made(&self) -> windows::core::Result<Away> {
        let gfx = self.gfx.clone();
        let calm = self.calm();
        let mut covers = vec![];
        for (n, s) in self.screens.iter().enumerate() {
            let m = &s.m;
            let sheet = Sheet::new(&gfx, (m.x, m.y, m.w, m.h), scale_for(m.w, m.h, m.scale), 0.0)?;
            let c = &gfx.compositor;
            let all = rect(0.0, 0.0, m.w as f32, m.h as f32);
            let kids = sheet.root.Children()?;
            // Without the blur of Windows nothing of what lies under it is to be read.
            let glass = self.st.look.transparency && frosted(c, all, 28.0).and_then(|v| kids.InsertAtTop(&v)).is_ok();
            kids.InsertAtTop(&flat(c, all, rgb(0x020806).alpha(if glass { 0.74 } else { 0.96 }))?)?;
            let shown = if n == 0 { Some(self.away_shown(&gfx, &sheet)?) } else { None };
            if !calm {
                let _ = fade(&sheet.root.cast::<Visual>()?, Some(0.0), 1.0, Duration::from_millis(900), Duration::ZERO);
            }
            covers.push(Cover { sheet, shown });
        }
        if covers.is_empty() {
            return Err(windows::core::Error::empty());
        }
        Ok(Away { covers, pointer: util::cursor(), used: idle::last_input(), held: false, seconds: 0, hooked: false })
    }
    fn away_shown(&self, gfx: &Rc<Gfx>, sheet: &Sheet) -> windows::core::Result<Shown> {
        let group = gfx.compositor.CreateContainerVisual()?;
        sheet.root.Children()?.InsertAtTop(&group)?;
        let at = away_from(sheet, (0.0, 0.0));
        group.SetOffset(at)?;
        let weather = cards::forecast(&self.st).is_some();
        let still = sheet.layer(gfx, &group, rect(0.0, 0.0, WIDE, HIGH), |_| {})?;
        let time = sheet.layer(gfx, &group, rect(0.0, 96.0, WIDE, 206.0), |_| {})?;
        let rings = sheet.layer(gfx, &group, rings_at(weather), |_| {})?;
        let shown = Shown { group, still, time, rings };
        self.away_paint(&shown, sheet.scale, true)?;
        Ok(shown)
    }
    fn away_paint(&self, s: &Shown, k: f32, everything: bool) -> windows::core::Result<()> {
        let now = util::local_now();
        let accent = self.st.pal.accent;
        let hours = self.st.clock(now.rem_euclid(86400) / 60);
        s.time.paint(WIDE, 206.0, k, |p| time_words(p, &hours, now.rem_euclid(60) as u32, accent))?;
        let weather = cards::forecast(&self.st);
        let r = rings_at(weather.is_some());
        s.rings.visual.SetOffset(Vector3 { X: r.x * k, Y: r.y * k, Z: 0.0 })?;
        s.rings.paint(r.w, r.h, k, |p| ring_words(p, full(&self.st), accent))?;
        if everything {
            let (today, monday) = (Date::of(now), self.st.cfg.general.week_starts_monday);
            s.still.paint(WIDE, HIGH, k, |p| still_words(p, today, monday, weather.as_ref(), accent))?;
        }
        Ok(())
    }

    /// Once a second while it is on the screen, and only then.
    pub(crate) fn away_second(&mut self) {
        let used = idle::last_input();
        let pointer = util::cursor();
        let Some(a) = &mut self.bigger.away else { return };
        // A key that went to a program with more rights than ours was not heard by us. Windows still counts it.
        if used != a.used && !a.held && pointer == a.pointer {
            return self.away_close();
        }
        a.used = used;
        a.seconds += 1;
        let seconds = a.seconds;
        if !self.visible {
            // The screen is off: nothing is painted.
            return self.after(Tick::AwaySecond, 1000);
        }
        if seconds % 2 == 0 {
            let _ = self.to.stats.send(None);
        }
        let Some(a) = &self.bigger.away else { return };
        for c in &a.covers {
            if let Some(s) = &c.shown {
                if seconds % 60 == 0 {
                    let _ = s.group.SetOffset(away_from(&c.sheet, DRIFT[(seconds / 60) as usize % DRIFT.len()]));
                }
                let _ = self.away_paint(s, c.sheet.scale, seconds % 60 == 0);
            }
        }
        self.after(Tick::AwaySecond, 1000);
    }

    /// `true`: it was for the away screen, and reaches nothing else.
    pub(crate) fn away_event(&mut self, e: &Ev) -> bool {
        let Some(a) = &mut self.bigger.away else { return false };
        let ours = |h: &isize| a.covers.iter().any(|c| c.sheet.input == *h);
        match e {
            Ev::Press(h, ..) if ours(h) => a.held = true,
            // On letting go, so that no half of a click reaches what lies under it.
            Ev::Release(h, ..) if ours(h) => self.away_close(),
            Ev::Wheel(h, ..) if ours(h) => self.away_close(),
            // Windows says "moved" too when a window comes under a pointer that rests.
            Ev::Move(h, ..) if ours(h) => {
                let now = util::cursor();
                if !a.held && (now.0 - a.pointer.0).abs() + (now.1 - a.pointer.1).abs() > STILL {
                    self.away_close();
                }
            }
            Ev::Leave(h) | Ev::Twice(h, ..) | Ev::Active(h, _) if ours(h) => {}
            Ev::Key(_) | Ev::Char(_) | Ev::Escape => self.away_close(),
            _ => return false,
        }
        true
    }
    /// Everything is back at once.
    pub(crate) fn away_close(&mut self) {
        let Some(a) = self.bigger.away.take() else { return };
        // Nothing after what ended it is ours.
        keys::AWAY.store(false, std::sync::atomic::Ordering::Relaxed);
        self.cancel(Tick::AwaySecond);
        self.cancel(Tick::Away);
        if a.hooked {
            keys::stop();
        }
    }
    /// The bar was raised above everything, so this goes above the bar again.
    pub(crate) fn away_raise(&self) {
        for c in self.bigger.away.iter().flat_map(|a| &a.covers) {
            win::raise(c.sheet.show);
            win::raise(c.sheet.input);
        }
    }
}
/// Where the picture stands on its screen, in pixels: in the middle, and a little off now and then.
fn away_from(sheet: &Sheet, drift: (f32, f32)) -> Vector3 {
    let k = sheet.scale;
    Vector3 { X: (((sheet.w - WIDE) / 2.0 + drift.0) * k).round(), Y: (((sheet.h - HIGH) / 2.0 + drift.1) * k).round(), Z: 0.0 }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::looks::tests::rainy;

    #[test]
    fn energy_saver_counts_only_on_the_battery() {
        let on = |plugged| Some(smooth_platform::power::Battery { percent: 80, charging: plugged, plugged, saver: true, minutes: None });
        assert!(!saves(true, None) && !saves(true, on(true)) && saves(true, on(false)));
    }

    #[test]
    fn it_fits_every_screen() {
        for (w, h, dpi) in [(1920, 1080, 1.0), (1920, 1080, 1.5), (1366, 768, 1.0), (2560, 1440, 1.5), (1280, 800, 1.25)] {
            let k = scale_for(w, h, dpi);
            assert!(k * WIDE <= w as f32 + 0.5 && k * HIGH <= h as f32 + 0.5 && k <= dpi);
        }
    }

    #[test]
    fn it_takes_nothing_private_and_changes_nothing_on_the_desktop() {
        let own = include_str!("away.rs");
        let code = &own[..own.find("#[cfg(test)]").unwrap()];
        for word in ["day_blocks", "todos", "notes", "plan.data", "title_of", "SetThreadExecutionState", "PowerSetRequest"] {
            assert!(!code.contains(word), "{word}");
        }
    }

    /// Over a dark, a light and a busy picture, softened as the glass does it. With SMOOTH_PICTURES set it is saved.
    #[test]
    fn the_away_screen_can_be_looked_at() {
        crate::render::tests::drawing(|gfx| {
            let out = std::env::var("SMOOTH_PICTURES").ok().filter(|v| !v.is_empty());
            let paper = |colour: &dyn Fn(u32, u32) -> [u8; 3]| {
                let (w, h) = (240u32, 135u32);
                let bgra: Vec<u8> = (0..w * h).flat_map(|n| { let [r, g, b] = colour(n % w, n / w); [b, g, r, 255] }).collect();
                smooth_platform::image::Pixels { w, h, bgra }
            };
            let dark = paper(&|x, y| [6, (20 + (x * 3 + y * 5) % 60) as u8, 18]);
            let light = paper(&|x, y| [236 - (x % 40) as u8, 240, 244 - (y % 30) as u8]);
            // Windows with text on them and a bright photo.
            let busy = paper(&|x, y| match (x / 30 + y / 25) % 4 {
                0 => [250, 250, 250],
                1 => [230, 80, 60],
                2 => [40, 120, 220],
                _ => [(x * 7 % 255) as u8, (y * 11 % 255) as u8, 90],
            });
            let mut st = rainy();
            st.cfg.general.week_starts_monday = false;
            let accent = rgb(0x4ade80);
            for (name, mut picture) in [("dark", dark), ("light", light), ("busy", busy)] {
                picture.blur(6);
                let behind = smooth_compose::Bitmap::new(picture.w, picture.h, picture.bgra);
                for (w, h, dpi) in [(1920, 1080, 1.0), (1920, 1080, 1.5), (1366, 768, 1.0)] {
                    let k = scale_for(w, h, dpi);
                    let f = cards::forecast(&st);
                    for sky in [f.as_ref(), None] {
                        let shot = gfx
                            .offscreen(w as u32, h as u32, k, |p| {
                                let a = p.area();
                                p.image(&behind, a, 0.0, 1.0);
                                p.fill(a, 0.0, rgb(0x020806).alpha(0.74));
                                let at = rect((a.w - WIDE) / 2.0, (a.h - HIGH) / 2.0, WIDE, HIGH);
                                p.inner(at, |p| {
                                    still_words(p, st.today(), false, sky, accent);
                                    p.inner(rect(0.0, 96.0, WIDE, 206.0), |p| time_words(p, "20:41", 7, accent));
                                    p.inner(rings_at(sky.is_some()), |p| ring_words(p, [0.12, 0.64, 0.81], accent));
                                });
                            })
                            .unwrap();
                        assert!(shot.chunks(4).any(|c| c[1] > 200));
                        if let Some(out) = &out {
                            let file = format!("{out}/away {w}x{h} at {}, {name}{}.png", (dpi * 100.0) as u32, if sky.is_some() { "" } else { ", no town" });
                            smooth_platform::image::save_png(file.as_ref(), &smooth_platform::image::Pixels { w: w as u32, h: h as u32, bgra: shot }).unwrap();
                        }
                    }
                }
            }
        });
    }
}
