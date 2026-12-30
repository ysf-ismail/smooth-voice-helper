//! The bar: the islands and the pill at rest.
use crate::look::{self, Look};
use crate::state::*;
use crate::ui::*;
use smooth_compose::painter::Shared;
use smooth_compose::painter::TextStyle;
use smooth_compose::Align;
use smooth_core::agents::Phase;
use smooth_core::claude::Chat;
use smooth_core::color::{Color, Palette};
use smooth_core::config::{Ai, Count, Detail, Island};
use smooth_core::date::{countdown, minutes, span, Date};
use smooth_core::day;
use smooth_core::orb::Orb;
use smooth_core::feeds::Sky;
use smooth_core::i18n::{plural, tr, weekday_short};
use smooth_core::remind::{self, Reminder};
use smooth_core::{rect, who, Rect};
use smooth_platform::media::Cmd;
use std::rc::Rc;

/// The corner that shows the desktop.
pub const CORNER: f32 = 12.0;
/// Before the first program and behind the last one.
pub const ENDS: f32 = 7.0;
/// Around what can be clicked in the island with the signs, to its left and right.
const HALF: f32 = 5.4;
/// The picture at the beginning of the pill.
const FACE: f32 = 33.0;
/// The sprite of the mark, among those of the apps.
const START: &str = "start:";
/// The sprite of the one who works in the Claude island.
pub const MASCOT: &str = "claude:";
/// The picture of a screenshot in the pill.
const SHOT_H: f32 = 36.0;
const SHOT_GAP: f32 = 6.0;
/// The buttons for the music in the pill: how many there can be, and the place of each.
pub const KEYS: usize = 3;
const KEY: f32 = 26.0;
/// Their signs, lighter than those in the panel.
const BACK: char = '\u{E892}';
const PLAY: char = '\u{E768}';
const PAUSE: char = '\u{E769}';
const NEXT: char = '\u{E893}';
pub const SHOT_ROUND: f32 = 10.0;
/// The pill at the top while it is pointed at. It is never narrower than this, nor than it was before, and what it says has
/// a row of its own under the orb.
const WIDE: f32 = 340.0;
const ROW: f32 = 48.0;
/// The picture of the orb has a soft edge: this much of it may lie under the row, and so far is the row from the foot.
const SOFT: f32 = 14.0;
const FOOT: f32 = 10.0;
/// The corners of an island that is higher than the pill at rest.
pub const ROUND: f32 = 32.0;
pub const CODE_SIZE: (f32, f32) = (400.0, 196.0);

/// Lays things out from left to right. Without a painter it only measures.
struct Flow<'u, 'a, 'p> {
    ui: Option<&'u mut Ui<'a, 'p>>,
    sh: &'u Shared,
    c: Palette,
    l: &'static Look,
    /// How many buttons for the music there is room for.
    keys: usize,
    x: f32,
    y: f32,
    h: f32,
    /// The orb has been drawn already, so the pill does not begin with it.
    bare: bool,
}
impl<'a, 'p> Flow<'_, 'a, 'p> {
    /// The square of a picture or a sign in the pill: 33 where it is 48 high, smaller in a lower one.
    fn face(&self) -> f32 {
        (self.h * 0.69).round().min(FACE)
    }
    fn add(&mut self, w: f32, f: impl FnOnce(&mut Ui<'a, 'p>, Rect)) {
        let r = rect(self.x, self.y, w, self.h);
        if let Some(ui) = &mut self.ui {
            f(ui, r);
        }
        self.x += w;
    }
    fn gap(&mut self, w: f32) {
        self.x += w;
    }
    fn text(&mut self, s: &str, size: f32, weight: u16, col: Color) {
        self.sized(s, s, size, weight, col);
    }
    /// Text in the space `like` would take, so that the island does not twitch with every digit.
    fn sized(&mut self, s: &str, like: &str, size: f32, weight: u16, col: Color) {
        let w = self.sh.measure(s, size, weight, None).0.max(self.sh.measure(like, size, weight, None).0).ceil() + 1.0;
        self.add(w, |ui, r| ui.text(s, r, size, weight, col));
    }
    fn icon(&mut self, glyph: char, size: f32, col: Color) {
        self.add(size + 2.0, |ui, r| ui.p.icon(glyph, r, size, col));
    }
    /// How wide the pill has to be for two lines.
    fn wide(&self, title: &str, more: &str) -> f32 {
        self.sh.measure(title, self.l.title, 600, None).0.max(self.sh.measure(more, self.l.more, 400, None).0).ceil() + 2.0
    }
    /// Two lines, one above the other: what it is, and more about it.
    fn two(&mut self, w: f32, title: (&str, Color), more: (&str, Color)) {
        let l = self.l;
        self.add(w, |ui, r| {
            let [a, b] = lines(r);
            ui.text(title.0, a, l.title, 600, title.1);
            ui.text(more.0, b, l.more, 400, more.1);
        });
    }
}
fn lines(r: Rect) -> [Rect; 2] {
    [rect(r.x, r.cy() - 17.8, r.w, 20.0), rect(r.x, r.cy() + 0.1, r.w, 17.0)]
}

pub fn size(st: &State, sh: &Shared, ctx: Ctx, i: Island) -> (f32, f32) {
    if i == Island::Pill && card_open(st, ctx) {
        return super::card::size(st, ctx);
    }
    let rest = at_rest(st, sh, ctx, i);
    match swollen(st, ctx).filter(|_| i == Island::Pill) {
        // All of what was under the pointer stays under it.
        Some(orb) => (rest.0.max(WIDE), swollen_height(orb)),
        None => rest,
    }
}
/// How large an island is while nobody points at it.
pub fn at_rest(st: &State, sh: &Shared, ctx: Ctx, i: Island) -> (f32, f32) {
    let l = look::of(st);
    let h = crate::layout::rest(st, ctx.monitor, i);
    let mut f = Flow { ui: None, sh, c: look::palette(st, i), l, keys: KEYS, x: 0.0, y: 0.0, h, bare: false };
    island(&mut f, st, ctx, i);
    (f.x.ceil(), h)
}
/// How large the orb is in the pill of this screen, if that one has grown under the pointer.
pub fn swollen(st: &State, ctx: Ctx) -> Option<f32> {
    st.swollen.filter(|s| s.monitor == ctx.monitor && crate::layout::pill_on_top(st, ctx.monitor)).map(|s| s.orb)
}
/// The pill of this screen is open as a card.
pub fn card_open(st: &State, ctx: Ctx) -> bool {
    st.cfg.bar.island && swollen(st, ctx).is_some()
}
/// How high the pill of this screen is, if it has grown under the pointer.
pub fn grown_height(st: &State, ctx: Ctx) -> Option<f32> {
    swollen(st, ctx).map(|orb| if st.cfg.bar.island { super::card::HIGH } else { swollen_height(orb) })
}
/// With music, and nothing to say, the island is only the cover and a few bars that move with it.
pub fn tiny(st: &State) -> bool {
    st.cfg.bar.island && crate::layout::high(st) && st.pill() == Pill::Media && talk(st).is_none()
}
/// Whether the pill at the top has two lines to say now.
pub fn two_high(st: &State) -> bool {
    talk(st).is_none() && !tiny(st) && !matches!(st.pill(), Pill::Idle | Pill::Timer | Pill::Mic)
}
pub fn swollen_height(orb: f32) -> f32 {
    (orb - SOFT + ROW + FOOT).ceil()
}
/// How wide the pill is with no more than so many buttons for the music.
pub fn pill_width(st: &State, sh: &Shared, keys: usize) -> f32 {
    let l = look::of(st);
    let mut f = Flow { ui: None, sh, c: look::palette(st, Island::Pill), l, keys, x: 0.0, y: 0.0, h: l.pill, bare: false };
    pill(&mut f, st);
    f.x.ceil()
}
pub fn draw(ui: &mut Ui, i: Island) {
    ui.c = look::palette(ui.st, i);
    let (st, ctx, c, h) = (ui.st, ui.ctx, ui.c, ui.p.area().h);
    if i == Island::Pill && card_open(st, ctx) {
        return super::card::draw(ui, swollen(st, ctx).unwrap_or_default(), talk(st));
    }
    let sh = ui.p.shared();
    if let Some(whole) = whole(st, i) {
        let a = ui.p.area();
        let undo = matches!(&st.toast, Some(t) if i == Island::Pill && st.pill() == Pill::Toast && matches!(t.to, To::Undo(_)));
        let s = ui.spot(a, &whole.0, super::radius(&What::Island(i), a.h), whole.1);
        s.alt = if i == Island::Desktop { Act::DeskClear(!st.cfg.looks.clear) } else { Act::Open(What::Menu(Menu::Bar)) };
        s.detail = detail(st, i);
        s.take = st.shot.map(|s| s.id).filter(|_| i == Island::Pill && st.pill() == Pill::Shot);
        // Without words on it, it says them when pointed at.
        s.tip = match i {
            Island::Memory if !s.detail.is_empty() => Some(format!("{}: {}", whole.0, s.detail)),
            Island::Ai if st.cfg.ai.detail == Detail::Rings => Some(s.detail.clone()),
            Island::Desktop if st.cfg.looks.clear => Some(tr("Show desktop. Right-click brings the cards and the icons back").into()),
            Island::Desktop => Some(tr("Show desktop. Right-click hides the cards and the icons").into()),
            Island::Clock => Some(whole.0),
            // What is said below is what was understood, so there is no room for this.
            _ if undo => Some(tr("Click to undo").into()),
            _ => None,
        };
    }
    if let Some(orb) = swollen(st, ctx).filter(|_| i == Island::Pill) {
        return large(ui, orb);
    }
    // As many as the width it was given has room for.
    let room = ui.p.area().w + 0.5;
    let keys = if i == Island::Pill { (1..=KEYS).rev().find(|k| pill_width(st, sh, *k) <= room).unwrap_or(1) } else { KEYS };
    island(&mut Flow { ui: Some(ui), sh, c, l: look::of(st), keys, x: 0.0, y: 0.0, h, bare: false }, st, ctx, i);
}

/// The pill at the top while it is pointed at: the orb, large and in the middle, and under it what the pill says otherwise,
/// with the same buttons.
fn large(ui: &mut Ui, orb: f32) {
    let (st, c, l, a) = (ui.st, ui.c, look::of(ui.st), ui.p.area());
    ui.out.orb = Some((rect(a.cx() - orb / 2.0, 0.0, orb, orb), crate::orb::state(st), st.pal.accent));
    let row = rect(0.0, a.h - FOOT - ROW, a.w, ROW);
    let sh = ui.p.shared();
    if let Some((title, below)) = words(st) {
        let r = row.inset(24.0, 0.0);
        let size = l.title + 1.0;
        match below {
            Some(below) => {
                let [up, down] = lines(r);
                ui.center(&title, up, size, 600, c.text);
                ui.center(&below, down, l.more, 400, c.dim);
            }
            None if sh.measure(&title, size, 600, None).0 <= r.w => ui.center(&title, r, size, 600, c.text),
            None => ui.p.text(&two_lines(sh, &title, size, r.w), r, TextStyle { wrap: true, ..Ui::style(size, 600, c.text, Align::Center) }),
        }
        return;
    }
    let mut f = Flow { ui: None, sh, c, l, keys: KEYS, x: 0.0, y: row.y, h: row.h, bare: true };
    pill(&mut f, st);
    let x = ((a.w - f.x) / 2.0).max(0.0).round();
    pill(&mut Flow { ui: Some(ui), x, ..f }, st);
}
/// What the large pill says in words of its own; `None`: it shows what the small one shows, with its signs and buttons.
fn words(st: &State) -> Option<(String, Option<String>)> {
    if let Some(words) = talk(st) {
        return Some((words, None));
    }
    (st.pill() == Pill::Idle).then(|| (greeting(st), None))
}
/// As much of a text as two lines of this width hold.
pub fn two_lines(sh: &Shared, s: &str, size: f32, w: f32) -> String {
    let fits = |s: &str| sh.measure(s, size, 600, Some(w)).1 <= sh.measure("x\ny", size, 600, Some(w)).1 + 0.5;
    if fits(s) {
        return s.into();
    }
    let all: Vec<char> = s.chars().collect();
    let cut = |n: usize| format!("{}…", all[..n].iter().collect::<String>().trim_end());
    let (mut some, mut many) = (0, all.len());
    while many - some > 1 {
        let n = (some + many) / 2;
        if fits(&cut(n)) {
            some = n;
        } else {
            many = n;
        }
    }
    cut(some)
}

/// What is left of the pill while a window lies under it: the day as far as it has gone, bright, and the rest pale.
pub fn line(ui: &mut Ui) {
    let (a, c) = (ui.p.area(), ui.c);
    let gone = day::along(smooth_core::pulse::minute(ui.st.now));
    // At night none of the day has gone yet. It has to be seen then too.
    let a = a.center(a.w - 24.0, 5.0);
    ui.p.fill(a, a.h / 2.0, c.accent.alpha(0.55));
    if gone > 0.0 {
        ui.p.fill(rect(a.x, a.y, (a.w * gone).max(a.h), a.h), a.h / 2.0, c.accent);
    }
}

/// The pill shows what goes on between him and the helper instead of what it would show, unless that is something that
/// has just come in: a message, a code, a screenshot, a reminder, the volume. `None`: it shows what it always does.
pub fn talk(st: &State) -> Option<String> {
    if !crate::layout::high(st) {
        return None;
    }
    let free = match st.pill() {
        Pill::Idle | Pill::Media | Pill::Timer | Pill::Next(_) | Pill::Agents => true,
        Pill::Work => matches!(crate::orb::state(st), Orb::Yes | Orb::Hear | Orb::Speak),
        _ => false,
    };
    crate::orb::says(st).filter(|_| free)
}
/// What an island says, in words.
fn detail(st: &State, i: Island) -> String {
    let s = &st.stats;
    match i {
        Island::Memory if s.mem_total > 0 => format!("{}, {}", percent(s.mem_used as f32 / s.mem_total as f32), bytes(s.mem_used)),
        Island::Cpu => percent(s.cpu),
        Island::Disk => s.disks.first().map_or(String::new(), |d| format!("{}: {} {}", d.letter, bytes(d.free), tr("free"))),
        Island::Network => format!("{} {}, {} {}", tr("Download"), speed(s.down), tr("Upload"), speed(s.up)),
        Island::Ai => {
            let all: Vec<_> = on_bar(st).map(|(p, w)| format!("{} {}", p.name, percent(st.cfg.ai.shown(w.used / 100.0)))).collect();
            let what = if st.cfg.ai.count == Count::Left && !all.is_empty() { format!("{} ", tr("Left:")) } else { String::new() };
            what + &all.join(", ")
        }
        Island::ScreenTime => span(st.screen.total(Date::of(st.now))),
        Island::Claude => chats(st),
        _ => String::new(),
    }
}

/// Islands that are one big button: what they are called and what they open.
fn whole(st: &State, i: Island) -> Option<(String, Act)> {
    let w = |s: &'static str| Some((tr(s).to_string(), Act::Toggle(What::Widget(i))));
    if let Some(words) = talk(st).filter(|_| i == Island::Pill) {
        return Some((words, Act::Toggle(What::Ask)));
    }
    match i {
        Island::Pill => Some(match st.pill() {
            Pill::Toast => {
                let t = st.toast.as_ref()?;
                (
                    format!("{}: {}", t.note.app, smooth_core::i18n::sentences(&[&t.note.title, &t.note.body])),
                    match &t.to {
                        To::Sender => Act::NoteOpen(t.note.id),
                        To::Thread(id) => Act::Agent(id.clone()),
                        To::Update => Act::Open(What::Update),
                        To::Undo(id) => Act::ReminderGone(*id),
                        To::File(path) => Act::Reveal(path.clone()),
                        To::Work(_) => Act::Open(What::Ask),
                        To::Tell(chat, words) => Act::Tell(chat.clone(), words.clone()),
                        To::Chats(..) => Act::Claude,
                    },
                )
            }
            Pill::Agents => match st.busy_agents()[..] {
                [a] => (format!("{}: {}", a.title, doing(a.phase)), Act::Agent(a.id.clone())),
                _ => ("T3 Code".into(), st.t3().map_or(Act::Toggle(What::Home), |a| Act::App(a.id.clone()))),
            },
            Pill::Shot => (tr("Screenshot").into(), Act::Open(What::Shot)),
            Pill::Code => (format!("{}: {}", tr("Copy"), st.code.as_ref()?.digits), Act::CopyCode),
            Pill::Media => (st.track.as_ref().map(|t| format!("{} – {}", t.title, t.artist))?, Act::Toggle(What::Home)),
            Pill::Mic => (listening(st), Act::Talk),
            Pill::Download { name, share } => (format!("{name}: {}", super::card::left_of(share)), Act::Url("shell:Downloads".into())),
            Pill::Due => {
                let (r, more) = st.first_due()?;
                let below = below_due(st, r, more);
                (format!("{}: {}", tr("Reminder"), smooth_core::i18n::sentences(&[&due_text(r), &below])), Act::ReminderSeen(r.id))
            }
            Pill::Work if st.flight.is_some() => (format!("{}: {}", who::wake(), crate::pilot::step(st.flight.as_ref()?)), Act::Open(What::Ask)),
            Pill::Work => {
                let j = st.job()?;
                (format!("{}: {}", who::wake(), step(st, j)), Act::Open(What::Ask))
            }
            // "Good evening": what can I do?
            Pill::Idle => (tr("Ask").to_string(), Act::Toggle(What::Ask)),
            _ => (tr("Home").to_string(), Act::Toggle(What::Home)),
        }),
        Island::Memory => w("Memory"),
        Island::Cpu => w("Processor"),
        Island::Disk => w("Disks"),
        Island::Network => w("Network"),
        Island::Ai => w("AI limits"),
        Island::Github => w("GitHub"),
        Island::Claude => w("Claude"),
        Island::ScreenTime => w("Screen time"),
        Island::Wallpaper => w("Wallpaper"),
        Island::Desktop => Some((tr("Show desktop").into(), Act::Desktop)),
        Island::Clock => Some((smooth_core::i18n::long_date(Date::of(st.now)) + ", " + &st.clock(minutes(st.now)), Act::Toggle(What::Home))),
        Island::Status | Island::Signs | Island::Apps => None,
    }
}

/// Whether it waits for its name, in words.
fn listening(st: &State) -> String {
    if st.cfg.search.wake {
        tr("Listening for {}").replace("{}", who::wake())
    } else {
        tr("Not listening. Click the middle to talk").into()
    }
}
/// What it is about. Nobody has to say that when he only wants to be woken.
pub fn due_text(r: &Reminder) -> &str {
    match r.text.as_str() {
        "" if r.wake => tr("Wake me"),
        "" => tr("Reminder"),
        t => t,
    }
}
/// When a reminder was meant to come, if it comes late.
pub fn was_for(st: &State, r: &Reminder) -> Option<String> {
    remind::late(r, st.now).then(|| tr("It was for {}").replace("{}", &st.day_and_time(r.at)))
}
fn below_due(st: &State, r: &Reminder, more: usize) -> String {
    let when = was_for(st, r).unwrap_or_else(|| st.clock(minutes(r.at)));
    if more > 0 {
        format!("{when} · {}", tr("and {} more").replace("{}", &more.to_string()))
    } else {
        when
    }
}
/// What the worker is at.
fn step(st: &State, j: &Job) -> String {
    if let Some(how) = st.went(j) {
        how
    } else if j.step.is_empty() {
        tr("Waiting for its turn").into()
    } else {
        j.step.clone()
    }
}

/// The AI accounts on the bar, each with the limit that stands for it.
fn on_bar(st: &State) -> impl Iterator<Item = (&smooth_core::usage::Plan, smooth_core::usage::Window)> {
    let seats = smooth_core::usage::seats(&st.cfg.ai, &st.accounts);
    st.accounts.iter().zip(seats).filter(|x| x.1 == smooth_core::config::Seat::Bar).filter_map(|(p, _)| Some((p, p.main(st.cfg.ai.number, utc(st))?)))
}

pub fn percent(v: f32) -> String {
    format!("{}%", (v.clamp(0.0, 1.0) * 100.0).round() as u32)
}
pub fn load_color(c: &Palette, v: f32) -> Color {
    if v > 0.92 {
        c.bad
    } else if v > 0.8 {
        c.warn
    } else {
        c.accent
    }
}
/// The empty part next to it. That is all there is to see of a limit with nothing left, so it has to say so.
pub fn load_track(c: &Palette, v: f32) -> Color {
    if v > 0.8 {
        load_color(c, v).alpha(0.3)
    } else {
        c.track
    }
}
/// How far a limit is used, in words.
pub fn limit(ai: &Ai, used: f32) -> String {
    let p = percent(ai.shown(used / 100.0));
    match ai.count {
        Count::Left => tr("{} left").replace("{}", &p),
        Count::Used => p,
    }
}
pub fn speed(v: f64) -> String {
    format!("{}/s", bytes(v as u64))
}

fn gauge(f: &mut Flow, v: f32, glyph: Option<char>) {
    let c = f.c;
    f.add(27.0, |ui, r| {
        ui.p.ring(r.cx(), r.cy(), 10.7, 2.9, v, load_color(&c, v), c.track);
        if let Some(glyph) = glyph {
            ui.p.icon(glyph, r, 11.0, c.dim);
        }
    });
}
/// The last thing that can be clicked says more when it is pointed at.
fn tip(f: &mut Flow, says: String) {
    if let Some(s) = f.ui.as_mut().and_then(|ui| ui.out.spots.last_mut()) {
        s.tip = Some(says);
    }
}
/// Can it listen for its name at all? In the tests it always can, so that the sign for it is seen there.
fn hears() -> bool {
    cfg!(test) || smooth_platform::voice::can_wake()
}
/// The time without AM and PM. They are in the tooltip, and nobody mistakes the one for the other.
fn short(clock: &str) -> &str {
    clock.split(' ').next().unwrap_or(clock)
}

pub fn sky_glyph(s: Sky, day: bool) -> &'static str {
    match s {
        Sky::Clear if day => "☀️",
        Sky::Clear => "🌙",
        Sky::Partly if day => "⛅",
        Sky::Partly | Sky::Cloudy => "☁️",
        Sky::Fog => "🌫️",
        Sky::Rain => "🌧️",
        Sky::Snow => "🌨️",
        Sky::Storm => "⛈️",
    }
}
pub fn degrees(st: &State, t: f32) -> String {
    format!("{}°", whole_degrees(st, t))
}
/// In the unit of the settings.
pub fn whole_degrees(st: &State, t: f32) -> i32 {
    let t = if st.cfg.weather.units == smooth_core::config::Units::Fahrenheit { t * 1.8 + 32.0 } else { t };
    t.round() as i32
}
pub fn net_glyph(st: &State) -> char {
    let n = &st.net;
    if n.name.is_empty() {
        g::OFFLINE
    } else if n.wireless {
        g::WIFI[n.bars.min(4) as usize]
    } else {
        g::ETHERNET
    }
}
pub fn volume_glyph(st: &State) -> char {
    let s = &st.sound;
    match (s.volume * 100.0) as u32 {
        _ if s.muted => g::MUTE,
        0 => g::VOLUME[0],
        1..=33 => g::VOLUME[1],
        34..=66 => g::VOLUME[2],
        _ => g::VOLUME[3],
    }
}
pub fn battery_glyph(b: &smooth_platform::power::Battery) -> char {
    let i = (b.percent as usize + 5) / 10;
    if b.plugged {
        g::CHARGING[i.min(10)]
    } else {
        g::BATTERY[i.min(10)]
    }
}

/// The same as an outline, for the bar.
fn battery_line(b: &smooth_platform::power::Battery) -> char {
    let i = (b.percent as u32 + 5) / 10;
    char::from_u32(if b.plugged { 0xEBAB } else { 0xEBA0 } + i.min(10)).unwrap_or(g::BATTERY[0])
}

fn island(f: &mut Flow, st: &State, ctx: Ctx, i: Island) {
    let (c, l) = (f.c, f.l);
    let day = Date::of(st.now);
    match i {
        Island::Pill => return pill(f, st),
        Island::Apps => return apps(f, st, ctx),
        Island::Desktop => return f.add(CORNER, |ui, r| ui.p.fill(r.center(2.0, 14.0), 1.0, c.dim)),
        Island::Clock => {
            f.gap(14.0);
            f.sized(short(&st.clock(minutes(st.now))), short(&st.clock(20 * 60)), l.clock, 600, c.text);
            return f.gap(14.0);
        }
        Island::Status | Island::Signs => {
            f.gap(16.0 - HALF);
            let chunk = |f: &mut Flow, label: &str, detail: String, act: Act, draw: &mut dyn FnMut(&mut Flow)| {
                let from = f.x;
                // The clickable area goes under what is drawn, so reserve it first.
                f.gap(HALF);
                draw(f);
                f.gap(HALF);
                let r = rect(from, 4.0, f.x - from, f.h - 8.0);
                if let Some(ui) = &mut f.ui {
                    let s = ui.spot(r, label, r.h / 2.0, act);
                    s.alt = Act::Open(What::Menu(Menu::Bar));
                    s.detail = detail;
                }
            };
            // While its card is on the desktop it is not said twice, and at the top it has no place at all.
            let told = i == Island::Signs || st.cfg.looks.desktop && st.cfg.looks.weather;
            if let Some(w) = st.weather.as_ref().filter(|_| !told) {
                chunk(f, tr("Weather"), degrees(st, w.temp), Act::Toggle(What::Weather), &mut |f| {
                    f.text(sky_glyph(w.sky, w.day), 16.0, 400, c.text);
                    f.gap(5.0);
                    f.text(&degrees(st, w.temp), l.strong, 600, c.text);
                });
            }
            // One click ends the listening for the wake word, and one brings it back. Never crossed out: that looked as if
            // the microphone itself were off, and a click on the middle listens all the same.
            // One microphone at a time: while a program has it, the sign below says that, and nothing waits for the name then.
            if hears() && st.call.is_none() && st.in_use.microphone.is_empty() {
                let on = st.cfg.search.wake;
                let says = if on { tr("Listening for “{}”. Click to stop") } else { tr("Click to listen for “{}”") }.replace("{}", who::wake());
                chunk(f, who::wake(), says.clone(), Act::Set(Rc::new(|c| c.search.wake ^= true)), &mut |f| {
                    // The sign is as heavy as the word beside it while it listens.
                    f.add(18.0, |ui, r| {
                        for x in if on { [-0.3, 0.3].as_slice() } else { &[0.0] } {
                            ui.p.icon(g::MIC, r.offset(*x, 0.0), 16.0, if on { c.accent } else { c.dim });
                        }
                    });
                    if on {
                        f.gap(2.5);
                        f.text(tr("on"), l.more, 600, c.accent);
                    }
                });
                tip(f, says);
            }
            let now = format!("{}, {}", if st.net.name.is_empty() { tr("Not connected") } else { &st.net.name }, percent(st.sound.volume));
            if let Some(call) = &st.call {
                use smooth_platform::mic::Level;
                let says = match call.level {
                    Level::Talking => tr("You are talking"),
                    Level::Quiet => tr("Open, and quiet"),
                    Level::Muted => tr("Muted"),
                };
                chunk(f, tr("Microphone"), says.into(), Act::Open(What::Menu(Menu::Mic)), &mut |f| {
                    let muted = call.level == Level::Muted;
                    f.icon(if muted { g::MIC_OFF } else { g::MIC }, 15.0, if muted { c.bad } else { c.text });
                    // Muted, there is no light and no room kept for one.
                    if !muted {
                        f.gap(4.0);
                        let level = call.level;
                        f.add(9.0, |ui, r| mic_dot(ui, level, r.center(8.0, 8.0)));
                    }
                });
            }
            chunk(f, tr("Quick settings"), now, Act::Toggle(What::Quick(Quick::Main)), &mut |f| {
                if st.call.is_none() && !st.in_use.microphone.is_empty() {
                    f.icon(g::MIC, 15.0, c.warn);
                    f.gap(7.0);
                }
                if !st.in_use.camera.is_empty() {
                    f.icon(g::CAMERA, 15.0, c.good);
                    f.gap(7.0);
                }
                f.icon(net_glyph(st), 16.0, if st.net.online { c.text } else { c.dim });
                f.gap(10.0);
                let from = f.x - 5.0;
                f.icon(volume_glyph(st), 16.0, if st.sound.muted { c.dim } else { c.text });
                let to = f.x + 5.0;
                if let Some(ui) = &mut f.ui {
                    ui.out.sound = Some((from, to));
                }
                if let Some(b) = &st.battery {
                    f.gap(10.0);
                    f.icon(battery_line(b), 19.0, if b.percent <= 10 && !b.plugged { c.bad } else { c.text });
                    f.gap(3.0);
                    f.sized(&format!("{}%", b.percent), "88%", l.quiet, 400, c.dim);
                }
            });
            if st.keyboard != 0 {
                let k = smooth_platform::keys::letters(st.keyboard);
                chunk(f, tr("Keyboard language"), smooth_platform::keys::language_name(st.keyboard), Act::NextKeyboard, &mut |f| {
                    f.sized(&k, "EN", l.quiet, 600, c.text);
                });
            }
            let now = smooth_core::i18n::long_date(day) + ", " + &st.clock(minutes(st.now));
            chunk(f, tr("Home"), now.clone(), Act::Toggle(What::Home), &mut |f| {
                f.text(&format!("{} {}", weekday_short(day.weekday()), day.d), l.quiet, 400, c.dim);
                if i == Island::Signs {
                    return;
                }
                f.gap(5.8);
                f.sized(short(&st.clock(minutes(st.now))), short(&st.clock(20 * 60)), l.clock, 600, c.text);
            });
            tip(f, now);
            f.gap(16.0 - HALF);
            return;
        }
        _ => {}
    }
    // A ring stands closer to the round end than text does.
    let ring = matches!(i, Island::Memory | Island::Disk);
    f.gap(if ring { 8.0 } else { 12.5 });
    match i {
        Island::Memory => {
            let s = &st.stats;
            let v = if s.mem_total > 0 { s.mem_used as f32 / s.mem_total as f32 } else { 0.0 };
            gauge(f, v, None);
            f.gap(8.0);
            f.sized(&percent(v), "88%", l.strong, 600, c.text);
        }
        Island::Cpu => {
            let v = st.stats.cpu;
            f.icon(g::CPU, 17.0, c.dim);
            f.gap(7.0);
            f.sized(&percent(v), "88%", l.strong, 600, c.text);
            f.gap(8.0);
            f.add(52.0, |ui, r| {
                let mut h: Vec<f32> = st.cpu.iter().copied().collect();
                while h.len() < 30 {
                    h.insert(0, 0.0);
                }
                ui.p.chart(rect(r.x, 11.0, r.w, r.h - 22.0), &h[h.len() - 30..], 1.6, load_color(&c, v), true);
            });
        }
        Island::Disk => {
            let d = st.stats.disks.first().cloned().unwrap_or_default();
            let v = if d.total > 0 { 1.0 - d.free as f32 / d.total as f32 } else { 0.0 };
            gauge(f, v, Some(g::DISK));
            f.gap(8.0);
            f.text(&bytes(d.free), l.strong, 600, c.text);
            f.gap(5.0);
            f.text(tr("free"), l.quiet, 400, c.dim);
        }
        Island::Network => {
            for (glyph, v) in [('↓', st.stats.down), ('↑', st.stats.up)] {
                f.text(&glyph.to_string(), l.strong, 600, c.accent);
                f.gap(4.0);
                f.sized(&speed(v), "88.8 MB/s", l.quiet, 400, c.text);
                f.gap(if glyph == '↓' { 8.0 } else { 0.0 });
            }
        }
        Island::Ai => {
            let mut any = false;
            let cfg = &st.cfg.ai;
            if cfg.detail == Detail::Rings && on_bar(st).next().is_some() {
                // One small thing, quiet until a limit is nearly used up. The rest is a click away.
                f.x = (f.h - 27.0) / 2.0;
                f.add(27.0, |ui, r| {
                    for (i, (_, w)) in on_bar(st).take(3).enumerate() {
                        let v = w.used / 100.0;
                        ui.p.ring(r.cx(), r.cy(), 11.9 - 4.1 * i as f32, 2.6, cfg.shown(v), if v > 0.8 { load_color(&c, v) } else { c.dim }, load_track(&c, v));
                    }
                });
                f.x += (f.h - 27.0) / 2.0;
                return;
            }
            for (p, w) in on_bar(st) {
                let v = w.used / 100.0;
                let shown = cfg.shown(v);
                f.gap(if any { 12.0 } else { 0.0 });
                any = true;
                f.add(22.0, |ui, r| ui.p.ring(r.cx(), r.cy(), 9.4, 3.2, shown, load_color(&c, v), load_track(&c, v)));
                f.gap(7.0);
                if cfg.detail == Detail::Names {
                    f.text(&p.name, l.quiet, 400, c.dim);
                    f.gap(5.0);
                }
                f.sized(&percent(shown), "88%", l.strong, 600, c.text);
            }
            if !any {
                f.icon(g::BOLT, 16.0, c.dim);
                f.gap(7.0);
                f.text(tr("AI limits"), l.quiet, 400, c.dim);
            }
        }
        Island::Github => {
            let today = st.github.iter().find(|d| d.0 == day).map_or(0, |d| d.2);
            f.icon(g::CODE, 16.0, c.dim);
            f.gap(8.0);
            f.text(&today.to_string(), l.strong, 600, c.text);
            f.gap(5.0);
            f.text(tr("today"), l.quiet, 400, c.dim);
            f.gap(9.0);
            for i in (0..7).rev() {
                let level = st.github.iter().find(|d| d.0 == day.add(-i)).map_or(0, |d| d.1);
                f.add(10.0, |ui, r| ui.p.fill(r.center(10.0, 10.0), 3.0, level_color(&c, level)));
                f.gap(if i > 0 { 3.0 } else { 0.0 });
            }
        }
        Island::ScreenTime => {
            for (id, _) in st.screen.top(day, 3) {
                f.add(22.0, |ui, r| ui.picture(&IconRef::App(id), r.center(22.0, 22.0)));
                f.gap(3.0);
            }
            f.gap(5.0);
            f.text(&span(st.screen.total(day)), l.strong, 600, c.text);
        }
        Island::Claude => {
            let (waits, works) = smooth_core::claude::count(&st.chats);
            let awake = waits + works > 0;
            f.add(24.0, |ui, r| ui.out.sprites.push(Sprite { key: MASCOT.into(), r: r.center(24.0, 14.0), draw: Drawn::Claude(awake), magnify: false }));
            // The number alone, so that it is as small as the ring of the limits. In the colour of a
            // warning it counts those that wait for him. The words are in its name for screen readers, and in the panel.
            if awake {
                f.gap(7.0);
                let (n, color) = if waits > 0 { (waits, c.warn) } else { (works, c.text) };
                f.text(&n.to_string(), l.strong, 600, color);
            }
        }
        Island::Wallpaper => {
            f.x = 5.0;
            f.add(74.0, |ui, r| {
                let r = r.inset(0.0, 5.0);
                match &st.wallpaper {
                    Some(b) => ui.p.image(b, r, r.h / 2.0, 1.0),
                    None => ui.p.fill(r, r.h / 2.0, c.track),
                }
            });
            f.gap(5.0);
            return;
        }
        _ => {}
    }
    f.gap(if ring { 14.0 } else { 16.0 });
}

/// Seconds since 1970 in UTC; the state keeps local time.
pub fn utc(_: &State) -> i64 {
    smooth_platform::util::now()
}
pub fn level_color(c: &Palette, level: u8) -> Color {
    match level {
        0 => c.track,
        n => c.accent.alpha([0.35, 0.55, 0.78, 1.0][(n as usize - 1).min(3)]),
    }
}

/// Full while he talks, a ring while the line is open and quiet; muted, the crossed microphone says it alone.
fn mic_dot(ui: &mut Ui, level: smooth_platform::mic::Level, r: Rect) {
    use smooth_platform::mic::Level;
    let green = ui.c.good;
    match level {
        Level::Talking => {
            ui.p.circle(r.cx(), r.cy(), r.w * 0.8, green.alpha(0.22));
            ui.p.circle(r.cx(), r.cy(), r.w / 2.0, green);
        }
        Level::Quiet => ui.p.stroke(r.inset(0.75, 0.75), r.h / 2.0, 1.5, green),
        Level::Muted => {}
    }
}

/// Around the icon of the browser: a green ring that fills, one that turns where nobody knows how far it is, and a tick.
fn download_ring(ui: &mut Ui, ring: crate::downloads::Ring, icon: Rect, cell: Rect) {
    use crate::downloads::Ring;
    let green = ui.c.good;
    // As large as the island lets it.
    let side = (icon.w * 1.3).min(2.0 * (icon.cy() - cell.y)).min(2.0 * (cell.bottom() - icon.cy()));
    let around = icon.center(side, side);
    let (x, y, radius, width) = (around.cx(), around.cy(), around.h * 0.41, around.h * 0.09);
    match ring {
        Ring::Turning => ui.out.sprites.push(Sprite { key: "download".into(), r: around, draw: Drawn::Turn(green, green.alpha(0.22)), magnify: false }),
        Ring::Share(v) => {
            // A soft light under it.
            ui.p.circle(x, y, radius + width, green.alpha(0.10));
            ui.p.ring(x, y, radius, width, v, green, green.alpha(0.22));
        }
        Ring::Done => ui.out.sprites.push(Sprite { key: "arrived".into(), r: icon, draw: Drawn::Arrived(green), magnify: false }),
    }
}

fn apps(f: &mut Flow, st: &State, ctx: Ctx) {
    let (c, l) = (f.c, f.l);
    f.gap(ENDS);
    f.add(l.slot, |ui, r| {
        let a = r.center(l.slot - 6.0, r.h - 8.0);
        ui.out.sprites.push(Sprite { key: START.into(), r: a.center(l.icon, l.icon), draw: Drawn::Mark(look::mark(st)), magnify: true });
        let s = ui.spot(a, tr("Start"), 12.0, Act::Toggle(What::Start));
        s.alt = Act::Open(What::Menu(Menu::Power));
        s.pic = Some(START.into());
    });
    let n = st.tasks.len().min(ctx.apps);
    for t in &st.tasks[..n] {
        f.add(l.slot, |ui, r| {
            let name = st.app_name(&t.id);
            let on = t.windows.contains(&st.active);
            let alert = st.alert(t);
            let open = if t.windows.is_empty() { String::new() } else { format!(", {}", plural(t.windows.len() as u64, "window", "windows", ["okno", "okna", "okien"])) };
            let s = ui.spot(r.center(l.slot - 4.0, r.h - 6.0), &format!("{name}{open}"), 12.0, Act::App(t.id.clone()));
            s.alt = Act::Open(What::Menu(Menu::App(t.id.clone())));
            s.tip = st.cfg.bar.labels.then(|| name.clone());
            s.drag = Some(t.id.clone());
            s.pic = s.drag.clone();
            let icon = r.center(l.icon, l.icon).offset(0.0, -l.up);
            let key = st.cfg.bar.icons.get(&t.id).unwrap_or(&t.id);
            let name_again = name.clone();
            let draw = match ui.st.icon(key) {
                Some(b) => Drawn::Icon(b, 1.0),
                None => Drawn::Letter(name),
            };
            ui.out.sprites.push(Sprite { key: t.id.clone(), r: icon, draw, magnify: true });
            if let Some((_, ring, besides)) = st.ring.as_ref().filter(|r| r.0 == t.id) {
                if !besides.is_empty() {
                    if let Some(s) = ui.out.spots.last_mut() {
                        s.label = format!("{}, {besides}", s.label);
                        s.tip = Some(format!("{name_again}, {besides}"));
                    }
                }
                download_ring(ui, *ring, icon, r);
            }
            if st.starts(t) {
                ui.out.pulses.push((t.id.clone(), rect(r.x, r.bottom() - 26.0, r.w, 26.0), c.accent));
            }
            if !t.windows.is_empty() {
                // A line for the one in front, a dot for one that is open, a longer one if it has several windows.
                let (w, h) = if on {
                    (18.0, 3.5)
                } else if t.windows.len() > 1 {
                    (10.0, 5.0)
                } else {
                    (5.0, 5.0)
                };
                let col = if alert {
                    c.warn
                } else if on {
                    c.accent
                } else {
                    c.faint
                };
                ui.out.sprites.push(Sprite { key: format!("dot:{}", t.id), r: rect(r.cx() - w / 2.0, r.bottom() - l.foot - h, w, h), draw: Drawn::Dot(col), magnify: false });
            }
        });
    }
    if n < st.tasks.len() {
        f.add(l.slot, |ui, r| {
            let alert = st.tasks[n..].iter().any(|t| st.alert(t));
            ui.p.icon(g::MORE, r, 18.0, if alert { c.warn } else { c.dim });
            ui.spot(r.center(l.slot - 6.0, r.h - 8.0), tr("More apps"), 12.0, Act::Toggle(What::Widget(Island::Apps)));
        });
    }
    f.gap(ENDS);
}

/// The chats of Claude in a few words.
pub fn chats(st: &State) -> String {
    let (waits, works) = smooth_core::claude::count(&st.chats);
    let say = |n: usize, t: &str| (n > 0).then(|| t.replace("{}", &n.to_string()));
    [say(waits, tr("{} waiting")), say(works, tr("{} at work"))].into_iter().flatten().collect::<Vec<_>>().join(", ")
}

/// What the pill says of chats that wait, or that have finished, and what stands below it.
pub fn chat_news(chats: &[&Chat], done: bool) -> (String, String) {
    let title = match (chats.len() as u64, done) {
        (1, false) => tr("Claude waits").into(),
        (1, true) => tr("Finished").into(),
        (n, false) => plural(n, "chat waits", "chats wait", ["czat czeka", "czaty czekają", "czatów czeka"]),
        (n, true) => plural(n, "chat has finished", "chats have finished", ["czat gotowy", "czaty gotowe", "czatów gotowych"]),
    };
    (title, chats.iter().map(|c| c.name()).collect::<Vec<_>>().join(", "))
}

/// What an agent is up to.
pub fn doing(p: Phase) -> &'static str {
    match p {
        Phase::Question => tr("Waiting for your answer"),
        Phase::Approval => tr("Waiting for your permission"),
        Phase::Failed => tr("Stopped by an error"),
        Phase::Done => tr("Finished"),
        Phase::Working | Phase::Idle => tr("At work"),
    }
}
pub fn greeting(st: &State) -> String {
    let hello = match minutes(st.now) / 60 {
        5..=11 => tr("Good morning"),
        12..=17 => tr("Good afternoon"),
        _ => tr("Good evening"),
    };
    let name = if st.cfg.general.name.is_empty() { st.user.split(' ').next().unwrap_or("") } else { &st.cfg.general.name };
    if name.is_empty() {
        hello.into()
    } else {
        format!("{hello}, {name}")
    }
}
/// The colour of the album cover, if that is wanted and there is one; else that of the bar.
pub fn music_color(st: &State) -> Color {
    st.cover.as_ref().and_then(|c| c.2).filter(|_| st.cfg.look.album_colour).unwrap_or(st.pal.accent)
}

/// The buttons for the music, from left to right: the sign, the name and what it does. They are those of the panel, and
/// there is none for what the player cannot do. In a tight place back goes first, then next.
fn keys(t: &smooth_platform::media::Track, room: usize) -> Vec<(char, &'static str, Cmd)> {
    let play = if t.playing { (PAUSE, tr("Pause"), Cmd::Toggle) } else { (PLAY, tr("Play"), Cmd::Toggle) };
    let back = (t.can_prev && room > 2).then_some((BACK, tr("Previous"), Cmd::Prev));
    let next = (t.can_next && room > 1).then_some((NEXT, tr("Next"), Cmd::Next));
    back.into_iter().chain([play]).chain(next).collect()
}

/// Where the picture of a screenshot sits in the pill.
pub fn shot_place(st: &State, high: f32) -> Option<Rect> {
    let p = st.stash.get(st.shot?.id)?.picture?;
    let tall = SHOT_H.min(high - 10.0);
    let w = (tall * p.w as f32 / p.h.max(1) as f32).clamp(tall, 64.0).round();
    Some(rect(SHOT_GAP, (high - tall) / 2.0, w, tall))
}

fn pill(f: &mut Flow, st: &State) {
    let (c, l) = (f.c, f.l);
    let face = f.face();
    // The orb of the pill at the top: 38 where the pill is 48 high.
    let ball = (f.h * 38.0 / 48.0).round().min(38.0);
    if tiny(st) {
        let Some(t) = &st.track else { return };
        if st.turn == Turn::Greeting {
            let o = crate::orb::state(st);
            f.gap(6.0);
            f.add(ball - 10.0, |ui, r| ui.out.orb = Some((r.center(ball, ball), o, st.pal.accent)));
            f.gap(9.0);
            f.text(&greeting(st), l.title, 600, c.text);
            f.gap(18.0);
            return;
        }
        f.gap((f.h - face) / 2.0);
        f.add(face, |ui, r| {
            let r = r.center(face, face);
            match &st.cover {
                Some(k) => ui.p.image(&k.1, r, (face / 3.0).round(), 1.0),
                None => ui.picture(&IconRef::App(t.app.clone()), r),
            }
        });
        if st.turn == Turn::Title {
            f.gap(10.0);
            // The strip with the signs has the height of one line.
            let one = f.h <= crate::layout::CROWN_HIGH;
            let line = if t.artist.is_empty() { t.title.clone() } else { format!("{} · {}", t.title, t.artist) };
            let w = if one { f.sh.measure(&line, l.title, 600, None).0.ceil() + 2.0 } else { f.wide(&t.title, &t.artist) }.clamp(60.0, 240.0);
            f.add(w, |ui, r| {
                let [up, down] = lines(r);
                if one {
                    ui.text(&line, r, l.title, 600, c.text);
                } else if t.artist.is_empty() {
                    ui.text(&t.title, r, l.title, 600, c.text);
                } else {
                    ui.text(&t.title, up, l.title, 600, c.text);
                    ui.text(&t.artist, down, l.more, 400, c.dim);
                }
            });
        }
        f.gap(15.0);
        f.add(24.0, |ui, r| ui.out.wave = Some((r.center(24.0, 18.0), music_color(st))));
        f.gap(17.0);
        return;
    }
    // The pill at the top begins with the orb.
    let high = crate::layout::high(st);
    if high && !f.bare {
        let o = crate::orb::state(st);
        f.gap(6.0);
        f.add(ball - 10.0, |ui, r| ui.out.orb = Some((r.center(ball, ball), o, st.pal.accent)));
        if let Some(words) = talk(st) {
            f.gap(9.0);
            let w = f.sh.measure(&words, l.title, 600, None).0.ceil().min(300.0) + 2.0;
            f.add(w, |ui, r| ui.text(&words, r, l.title, 600, c.text));
            f.gap(18.0);
            return;
        }
        if st.pill() == Pill::Idle {
            f.gap(9.0);
            f.text(&greeting(st), l.title, 600, c.text);
            f.gap(18.0);
            return;
        }
    }
    match st.pill() {
        Pill::Idle => {
            f.gap(18.0);
            f.add(8.0, |ui, r| ui.p.circle(r.cx(), r.cy(), 3.5, c.accent));
            f.gap(9.0);
            f.text(&greeting(st), l.title, 600, c.text);
            f.gap(20.0);
        }
        Pill::Agents => {
            let list = st.busy_agents();
            let Some(a) = list.first() else { return };
            let waits = a.phase.waits();
            f.gap(11.0);
            f.add(28.0, |ui, r| match st.t3() {
                Some(a) => ui.picture(&IconRef::App(a.id.clone()), r.center(28.0, 28.0)),
                None => ui.p.icon(g::CODE, r, 18.0, c.dim),
            });
            f.gap(10.0);
            let n = list.len() as u64;
            let title = match n {
                1 => a.title.clone(),
                _ if waits => plural(n, "agent waits for you", "agents wait for you", ["agent czeka na Ciebie", "agenci czekają na Ciebie", "agentów czeka na Ciebie"]),
                _ => plural(n, "agent at work", "agents at work", ["agent pracuje", "agenci pracują", "agentów pracuje"]),
            };
            let w = f.sh.measure(&title, l.title, 600, None).0.ceil().clamp(60.0, 250.0) + 2.0;
            let how = if waits { c.warn } else { c.dim };
            if n > 1 {
                f.add(w, |ui, r| ui.text(&title, r, l.title, 600, if waits { c.warn } else { c.text }));
            } else {
                f.two(w, (&title, c.text), (doing(a.phase), how));
            }
            f.gap(18.0);
        }
        Pill::Media => {
            let Some(t) = &st.track else { return };
            f.gap(7.0);
            f.add(face, |ui, r| {
                let r = r.center(face, face);
                match &st.cover {
                    Some(k) => ui.p.image(&k.1, r, 10.0, 1.0),
                    None => ui.picture(&IconRef::App(t.app.clone()), r),
                }
            });
            f.gap(10.0);
            let shown = f.wide(&t.title, &t.artist).clamp(60.0, 240.0);
            f.add(shown, |ui, r| {
                let full = ui.p.measure(&t.title, l.title, 600);
                let [up, down] = lines(r);
                let (title, artist) = if t.artist.is_empty() { (r, None) } else { (up, Some(down)) };
                let style = Ui::style(l.title, 600, c.text, Align::Left);
                if full > r.w && st.cfg.look.marquee && st.look.animations {
                    ui.out.marquee = Some((title, t.title.clone(), style));
                } else {
                    ui.p.text(&t.title, title, style);
                }
                if let Some(a) = artist {
                    ui.text(&t.artist, a, l.more, 400, c.dim);
                }
            });
            f.gap(14.0);
            for (glyph, name, cmd) in keys(t, f.keys) {
                f.add(KEY, |ui, r| {
                    let r = r.center(KEY, 30.0);
                    let (size, col) = if cmd == Cmd::Toggle { (16.0, c.accent) } else { (13.6, look::keys(st)) };
                    ui.p.icon(glyph, r, size, col);
                    ui.spot(r, name, 9.0, Act::Media(cmd)).alt = Act::Open(What::Menu(Menu::Bar));
                });
                f.gap(1.0);
            }
            f.gap(10.0);
        }
        Pill::Timer => {
            let Some(t) = &st.timer else { return };
            let left = t.left().as_secs_f32();
            f.gap(7.0);
            f.add(face, |ui, r| {
                ui.p.ring(r.cx(), r.cy(), face * 0.41, 3.5, left / t.total.max(1) as f32, c.accent, c.track);
                ui.p.icon(if t.focus { g::FOCUS } else { g::TIMER }, r, 12.0, c.dim);
            });
            f.gap(10.0);
            f.sized(&countdown(left.ceil() as i64), &countdown(t.total), 17.0, 600, c.text);
            f.gap(8.0);
            f.text(
                if t.paused.is_some() {
                    tr("Paused")
                } else if t.focus {
                    tr("Focus")
                } else {
                    tr("Timer")
                },
                l.more,
                400,
                c.dim,
            );
            f.gap(10.0);
            f.add(30.0, |ui, r| {
                let r = r.center(30.0, 30.0);
                let (gl, l) = if t.paused.is_some() { (g::PLAY, tr("Resume")) } else { (g::PAUSE, tr("Pause")) };
                ui.icon_button(r, gl, l, Act::TimerPause);
            });
            f.gap(8.0);
        }
        Pill::Toast => {
            let Some(Toast { note: n, .. }) = &st.toast else { return };
            f.gap(9.0);
            f.add(face, |ui, r| match smooth_core::color::Color::parse(&n.body) {
                _ if !n.aumid.is_empty() || n.face.is_some() => ui.sender(n, r.center(face, face)),
                Some(picked) => ui.p.fill(r.center(face, face), 10.0, picked),
                None if n.app == smooth_core::APP => super::welcome::mark(ui, r.center(26.0, 26.0)),
                None => ui.p.icon(g::BELL, r, 20.0, c.dim),
            });
            f.gap(11.0);
            // As high as anything else in the pill, so that it stays on its strip.
            let body = n.body.replace('\n', " · ");
            let w = f.wide(&n.title, &body).clamp(150.0, 350.0);
            f.two(w, (if n.title.is_empty() { &n.app } else { &n.title }, c.text), (if body.is_empty() { &n.app } else { &body }, c.dim));
            f.gap(10.0);
            f.add(30.0, |ui, r| {
                ui.icon_button(r.center(30.0, 30.0), g::CLOSE, tr("Dismiss"), Act::NoteDismiss(n.id));
            });
            f.gap(9.0);
        }
        Pill::Shot => {
            let Some((shot, item, place)) = st.shot.and_then(|s| Some((s, st.stash.get(s.id)?, shot_place(st, f.h)?))) else { return };
            f.gap(SHOT_GAP);
            f.add(place.w, |ui, r| {
                let r = r.center(place.w, place.h);
                match item.face().and_then(|p| st.icon(&format!("{}{p}", crate::icons::BIG))) {
                    Some(b) if !shot.away => {
                        ui.p.image(&b, r, SHOT_ROUND, 1.0);
                        ui.p.stroke(r, SHOT_ROUND, 1.0, c.line);
                    }
                    // Its place, until it is there.
                    _ => ui.p.fill(r, SHOT_ROUND, c.track),
                }
            });
            f.gap(11.0);
            let (title, sub) = (tr("Screenshot"), tr("Drag it anywhere"));
            f.two(f.wide(title, sub), (title, c.text), (sub, c.dim));
            f.gap(20.0);
        }
        Pill::Code => {
            let Some(k) = &st.code else { return };
            f.gap(18.0);
            f.icon(g::KEY, 16.0, c.dim);
            f.gap(9.0);
            f.text(&spaced(&k.digits), 17.5, 600, c.text);
            f.gap(10.0);
            f.icon(if k.copied { g::CHECK } else { g::COPY }, 16.0, if k.copied { c.good } else { c.dim });
            f.gap(18.0);
        }
        Pill::Mic => {
            f.gap(18.0);
            f.icon(g::MIC, 17.0, if st.cfg.search.wake { c.accent } else { c.dim });
            f.gap(10.0);
            f.text(&listening(st), l.title, 600, c.text);
            f.gap(20.0);
        }
        Pill::Due => {
            let Some((r, more)) = st.first_due() else { return };
            f.gap(7.0);
            f.add(face, |ui, r| ui.p.icon(g::BELL, r, 19.0, c.warn));
            f.gap(8.0);
            let (title, below) = (due_text(r).replace('\n', " "), below_due(st, r, more));
            f.two(f.wide(&title, &below).clamp(60.0, 260.0), (&title, c.text), (&below, c.dim));
            f.gap(20.0);
        }
        Pill::Work => {
            // Work inside a program looks like any other job.
            let flight = st.flight.as_ref();
            let job = st.job().filter(|_| flight.is_none());
            let (works, answer, since) = match (flight, job) {
                (Some(f), _) => (f.phase == crate::pilot::Phase::Works, &None, f.since),
                (None, Some(j)) => (j.answer.is_none() && !j.step.is_empty(), &j.answer, j.since),
                (None, None) => return,
            };
            f.gap(7.0);
            // With the orb there, it is the one that turns.
            f.add(if high { 0.0 } else { face }, |ui, r| {
                if high {
                    return;
                }
                let (sign, colour) = match answer {
                    Some(Ok(_)) => (g::CHECK, c.good),
                    Some(Err(_)) => (g::CLOSE, c.warn),
                    None => (g::CLOCK, c.dim),
                };
                if works {
                    ui.out.sprites.push(Sprite { key: "turn".into(), r: r.center(face, face), draw: Drawn::Turn(c.accent, c.track), magnify: false });
                } else {
                    ui.p.icon(sign, r, 18.0, colour);
                }
            });
            f.gap(10.0);
            let name = who::wake();
            let title = flight.map(crate::pilot::step).or(job.map(|j| step(st, j))).unwrap_or_default().replace('\n', " ");
            let below = if works { format!("{name}, {}", countdown(since.elapsed().as_secs() as i64)) } else { name.into() };
            f.two(f.wide(&title, &below).clamp(60.0, 260.0), (&title, c.text), (&below, c.dim));
            f.gap(20.0);
            if answer.is_none() {
                let stop = job.map_or(Act::PilotStop, |j| Act::WorkStop(j.id));
                f.add(27.0, |ui, r| {
                    let r = r.center(27.0, 27.0);
                    ui.p.fill(r, 9.0, c.track);
                    ui.p.fill(r.center(10.0, 10.0), 2.0, c.text);
                    ui.spot(r, tr("Stop"), 9.0, stop).alt = Act::Open(What::Menu(Menu::Bar));
                });
                f.gap(10.0);
            }
        }
        Pill::Download { name, share } => {
            f.gap(7.0);
            f.add(face, |ui, r| {
                match share {
                    Some(v) => ui.p.ring(r.cx(), r.cy(), face * 0.39, 3.2, v, c.accent, c.track),
                    // Nobody knows how far it is, so it only turns.
                    None => ui.out.sprites.push(Sprite { key: "turn".into(), r: r.center(face, face), draw: Drawn::Turn(c.accent, c.track), magnify: false }),
                }
                ui.p.icon(g::DOWNLOAD, r, 12.0, c.dim);
            });
            f.gap(10.0);
            let below = super::card::left_of(share);
            let w = f.wide(&name, &below).clamp(110.0, 260.0);
            f.two(w, (&name, c.text), (&below, c.dim));
            f.gap(10.0);
            f.add(30.0, |ui, r| {
                ui.icon_button(r.center(30.0, 30.0), g::CLOSE, tr("Dismiss"), Act::DownloadHide);
            });
            f.gap(9.0);
        }
        Pill::Volume => {
            let v = if st.sound.muted { 0.0 } else { st.sound.volume };
            f.gap(16.0);
            f.icon(volume_glyph(st), 18.0, c.text);
            f.gap(12.0);
            f.add(130.0, |ui, r| {
                let b = rect(r.x, r.cy() - 3.0, r.w, 6.0);
                ui.p.fill(b, 3.0, c.track);
                ui.p.fill(rect(b.x, b.y, (b.w * v).max(if v > 0.0 { 6.0 } else { 0.0 }), b.h), 3.0, c.accent);
            });
            f.gap(12.0);
            f.sized(&percent(v), "100%", l.title, 600, c.text);
            f.gap(18.0);
        }
        Pill::Next(i) => {
            let e = &st.events[i];
            let min = (e.start - st.now + 59) / 60;
            f.gap(16.0);
            f.icon(g::CALENDAR, 17.0, c.accent);
            f.gap(10.0);
            let w = f.sh.measure(&e.title, l.title, 600, None).0.min(240.0).ceil() + 1.0;
            f.add(w, |ui, r| ui.text(&e.title, r, l.title, 600, c.text));
            f.gap(8.0);
            f.text(&if min > 0 { format!("{} {min} min", tr("in")) } else { tr("now").to_string() }, l.more, 400, c.dim);
            f.gap(18.0);
        }
    }
}

/// `482913` → `482 913`.
pub fn spaced(d: &str) -> String {
    let n = d.chars().count();
    if n < 5 || d.contains(['-', ' ']) {
        return d.into();
    }
    d.chars().take(n / 2).chain([' ']).chain(d.chars().skip(n / 2)).collect()
}

/// A one-time code from a notification.
pub fn code(ui: &mut Ui) {
    let Some(k) = &ui.st.code else { return };
    let c = ui.c;
    let mut a = ui.p.area().inset(22.0, 20.0);
    let mut head = a.cut_top(22.0);
    ui.icon_button(head.cut_right(24.0), g::CLOSE, tr("Close"), Act::Close);
    ui.p.icon(g::KEY, head.cut_left(18.0), 14.0, c.dim);
    head.cut_left(8.0);
    ui.text(&format!("{} {}", tr("Code from"), k.from), head, 13.0, 400, c.dim);
    a.cut_top(16.0);
    let row = a.cut_top(60.0);
    let n = k.digits.chars().count();
    let half = if n >= 5 { n / 2 } else { n };
    let (w, gap, mid) = (((row.w - 16.0) / n as f32 - 6.0).min(48.0), 6.0, 14.0);
    let total = n as f32 * w + (n as f32 - 1.0) * gap + if half < n { mid - gap } else { 0.0 };
    let mut x = row.cx() - total / 2.0;
    for (i, ch) in k.digits.chars().enumerate() {
        let r = rect(x, row.y, w, row.h);
        ui.p.fill(r, 13.0, if k.copied { c.good.alpha(0.22) } else { c.card });
        ui.center(&ch.to_string(), r, 28.0, 600, if k.copied { c.good } else { c.text });
        x += w + if i + 1 == half { mid } else { gap };
    }
    let b = a.cut_bottom(38.0);
    let (gl, l) = if k.copied { (g::CHECK, tr("Copied")) } else { (g::COPY, tr("Copy")) };
    ui.button(b, Some(gl), l, if k.copied { Kind::Normal } else { Kind::Primary }, Act::CopyCode);
}

#[cfg(test)]
pub mod tests {
    #[test]
    fn the_clock_on_the_bar_is_short() {
        assert_eq!((super::short("3:05 PM"), super::short("15:05")), ("3:05", "15:05"));
    }
    /// Only while there is no window, and not for ever.
    #[test]
    fn a_light_shines_until_the_window_is_there() {
        use smooth_core::tasks::Task;
        use std::time::{Duration, Instant};
        let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, polish: false };
        let mut st = crate::state::State::new(Default::default(), look);
        let mut t = Task { id: "app".into(), windows: vec![], pinned: true };
        assert!(!st.starts(&t));
        st.starting = vec![("app".into(), Instant::now() + Duration::from_secs(8))];
        assert!(st.starts(&t));
        t.windows.push(1);
        assert!(!st.starts(&t));
        t.windows.clear();
        st.starting[0].1 = Instant::now();
        assert!(!st.starts(&t));
    }
    #[test]
    fn back_gives_way_first_and_next_after_it() {
        use super::*;
        let mut t = song();
        let cmds = |t: &smooth_platform::media::Track, room| keys(t, room).into_iter().map(|k| k.2).collect::<Vec<_>>();
        assert_eq!([3, 2, 1].map(|n| cmds(&t, n)), [vec![Cmd::Prev, Cmd::Toggle, Cmd::Next], vec![Cmd::Toggle, Cmd::Next], vec![Cmd::Toggle]]);
        assert_eq!(keys(&t, 1)[0].1, "Pause");
        (t.playing, t.can_prev) = (false, false);
        assert_eq!((keys(&t, 3)[0].1, cmds(&t, 3)), ("Play", vec![Cmd::Toggle, Cmd::Next]));
    }
    pub fn song() -> smooth_platform::media::Track {
        smooth_platform::media::Track {
            app: "Radio".into(),
            title: "A song with a name that is long enough for the pill to be as wide as it gets".into(),
            artist: "Somebody".into(),
            cover: None,
            playing: true,
            position: 0.0,
            duration: 200.0,
            at: std::time::Instant::now(),
            can_next: true,
            can_prev: true,
            can_seek: true,
            sources: 1,
        }
    }
    #[test]
    fn codes_are_split_in_half() {
        assert_eq!(super::spaced("482913"), "482 913");
        assert_eq!(super::spaced("1234"), "1234");
        assert_eq!(super::spaced("AB-12-CD"), "AB-12-CD");
    }
    #[test]
    fn the_greeting_opens_ask_and_the_rest_opens_home() {
        use super::*;
        let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, polish: false };
        let mut st = State::new(Default::default(), look);
        let opens = |st: &State| match whole(st, Island::Pill) {
            Some((_, Act::Toggle(w))) => w,
            _ => panic!("the pill opens nothing"),
        };
        assert_eq!((st.pill(), opens(&st)), (Pill::Idle, What::Ask));
        let soon = std::time::Instant::now() + std::time::Duration::from_secs(60);
        st.volume_until = Some(soon);
        assert_eq!(opens(&st), What::Home);
        st.volume_until = None;
        st.events = vec![smooth_core::ics::Event { title: "Tea".into(), place: String::new(), start: st.now + 600, end: st.now + 900, all_day: false }];
        assert_eq!((st.pill(), opens(&st)), (Pill::Next(0), What::Home));
        st.timer = Some(Timer { total: 60, ends: soon, paused: None, focus: false });
        assert_eq!((st.pill(), opens(&st)), (Pill::Timer, What::Home));
    }
    #[test]
    fn the_pill_says_what_a_click_on_it_does() {
        use super::*;
        let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, polish: false };
        let mut st = State::new(Default::default(), look);
        st.work = vec![Job { id: 7, said: "compare the ferries".into(), since: std::time::Instant::now(), step: String::new(), answer: None, seen: false }];
        assert!(matches!(whole(&st, Island::Pill), Some((t, Act::Open(What::Ask))) if t.ends_with(tr("Waiting for its turn"))));
        let r = Reminder { id: 3, text: "Call the plumber".into(), at: st.now - 30, wake: false, told: false };
        st.reminders = vec![r.clone(), Reminder { id: 4, ..r.clone() }];
        st.due = vec![3, 4];
        let more = tr("and {} more").replace("{}", "1");
        assert!(matches!(whole(&st, Island::Pill), Some((t, Act::ReminderSeen(3))) if t.contains("Call the plumber") && t.ends_with(&more)));
        assert_eq!(was_for(&st, &r), None);
        assert!(was_for(&st, &Reminder { at: st.now - 7200, ..r }).is_some(), "one that is late says so");
        st.mic_until = Some(std::time::Instant::now() + std::time::Duration::from_secs(4));
        for on in [true, false] {
            st.cfg.search.wake = on;
            assert!(matches!(whole(&st, Island::Pill), Some((t, Act::Talk)) if t.contains(who::wake()) == on));
        }
    }
}
