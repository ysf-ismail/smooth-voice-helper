//! The pill at the top with the pointer on it: a wide, low card. On the left the music, or the orb when nothing plays,
//! on the right the week and what comes next today. The signs at the top change the left side without leaving the card.
use super::bar::{greeting, music_color, volume_glyph};
use crate::state::*;
use crate::ui::*;
use smooth_compose::{Align, TextStyle};
use smooth_core::color::Color;
use smooth_core::date::{countdown, minutes, Date};
use smooth_core::i18n::{long_date, month, tr, weekday_short};
use smooth_core::{rect, Rect};
use smooth_platform::media::Cmd;

pub const HIGH: f32 = 170.0;
const WIDE: f32 = 560.0;
/// Without the calendar the right side is not there.
const NARROW: f32 = 360.0;
const PAD: f32 = 14.0;
/// The right side, with the line that parts it from the left one.
const SIDE: f32 = 196.0;
/// The largest the orb is on the card.
const ORB: f32 = 108.0;
/// The top row, and where what is under it begins.
const SIGNS: f32 = 24.0;
const BODY: f32 = 44.0;

pub fn size(st: &State, ctx: Ctx) -> (f32, f32) {
    let w = if st.cfg.home.calendar { WIDE } else { NARROW };
    (w.min(ctx.w - 24.0), HIGH)
}

/// Whether the card may open while the pointer is on the pill. What has just come in stays as it is, under the pointer,
/// so that it can be clicked or put away.
pub fn may_open(st: &State, talking: bool) -> bool {
    match st.pill() {
        Pill::Toast | Pill::Shot | Pill::Code | Pill::Due | Pill::Volume | Pill::Mic => false,
        // It can be stopped there, or its answer opened.
        Pill::Work => talking,
        _ => true,
    }
}

fn signs(st: &State) -> Vec<(CardTab, char, &'static str)> {
    let h = &st.cfg.home;
    [
        (true, CardTab::Music, '\u{EC4F}', tr("Music")),
        (h.timer, CardTab::Timer, g::TIMER, tr("Timer")),
        (h.stash, CardTab::Stash, g::STASH, tr("Stash")),
        (h.todo, CardTab::Todo, g::TODO, tr("To do")),
        (h.notifications, CardTab::Notes, g::BELL, tr("Notifications")),
    ]
    .into_iter()
    .filter(|s| s.0)
    .map(|s| (s.1, s.2, s.3))
    .collect()
}
/// The one on show; the chosen one may have been switched off.
pub fn tab(st: &State) -> CardTab {
    if signs(st).iter().any(|s| s.0 == st.card) {
        st.card
    } else {
        CardTab::Music
    }
}

/// `said`: what goes on between him and the helper, which then takes the place of the music.
pub fn draw(ui: &mut Ui, orb: f32, said: Option<String>) {
    let (st, c, a) = (ui.st, ui.c, ui.p.area());
    // Beside everything on it the card is one button, as the pill is.
    let s = ui.spot(a, tr("Home"), 0.0, Act::Toggle(What::Home));
    s.glow = None;
    s.alt = Act::Open(What::Menu(Menu::Bar));

    let right = st.cfg.home.calendar && a.w > NARROW + 1.0;
    let left = rect(PAD, BODY, a.w - 2.0 * PAD - if right { SIDE } else { 0.0 }, a.h - BODY - PAD + 2.0);
    let on = tab(st);

    let mut top = rect(PAD - 4.0, 10.0, a.w - 2.0 * PAD + 8.0, SIGNS);
    let gear = top.cut_right(28.0);
    ui.icon_button(gear, g::SETTINGS, tr("Settings"), Act::Open(What::Settings(Page::General)));
    let mut x = top.x;
    for (t, glyph, name) in signs(st) {
        let r = rect(x, top.y, 30.0, SIGNS);
        x += 32.0;
        if t == on {
            ui.p.fill(r, SIGNS / 2.0, c.accent.alpha(0.20));
        }
        ui.p.icon(glyph, r, 14.0, if t == on { c.accent } else { c.dim });
        // Something waits behind the sign.
        let waits = match t {
            CardTab::Timer => st.timer.is_some(),
            CardTab::Notes => st.unread() > 0,
            _ => false,
        };
        if waits && t != on {
            ui.p.circle(r.right() - 7.0, r.y + 6.0, 2.6, c.accent);
        }
        let s = ui.spot(r, name, SIGNS / 2.0, Act::Card(t));
        s.role = Role::Radio(t == on);
        s.tip = Some(name.into());
    }
    if st.download().is_some() {
        download(ui, rect(x + 6.0, top.y, left.right() - x - 6.0, SIGNS));
    }

    match on {
        CardTab::Music => match (&st.track, said) {
            (Some(_), None) if st.cfg.home.media => music(ui, left),
            (_, said) => hello(ui, left, orb.min(ORB), said),
        },
        CardTab::Timer => timer(ui, left),
        CardTab::Stash => kept(ui, left),
        CardTab::Todo => todos(ui, left),
        CardTab::Notes => notes(ui, left),
    }
    if right {
        ui.p.fill(rect(left.right() + 10.0, BODY - 2.0, 1.0, a.h - BODY - PAD + 2.0), 0.5, Color::WHITE.alpha(if c.dark { 0.14 } else { 0.0 }));
        day(ui, rect(left.right() + 22.0, 10.0, a.right() - PAD - left.right() - 22.0, a.h - 16.0));
    }
}

/// The download that goes on: its ring, how much is left, and the cross that only puts it away.
fn download(ui: &mut Ui, r: Rect) {
    let (st, c) = (ui.st, ui.c);
    let Some(Pill::Download { share, .. }) = st.download() else { return };
    let words = left_of(share);
    let w = (ui.p.measure(&words, 11.5, 600).ceil() + 52.0).min(r.w);
    let mut a = rect(r.right() - w - 4.0, r.y + 1.0, w, r.h - 2.0);
    ui.p.fill(a, a.h / 2.0, c.track);
    ui.spot(a, &format!("{}: {words}", tr("Download")), a.h / 2.0, Act::Url("shell:Downloads".into()));
    let ring = a.cut_left(24.0);
    ui.p.ring(ring.cx() + 1.0, ring.cy(), 6.5, 2.2, share.unwrap_or(0.3), c.accent, c.track);
    let cross = a.cut_right(22.0);
    ui.p.icon(g::CLOSE, cross, 9.0, c.dim);
    ui.spot(cross, tr("Dismiss"), a.h / 2.0, Act::DownloadHide);
    ui.text(&words, a.inset(2.0, 0.0), 11.5, 600, c.text);
}
/// What is left, only where the size is known. Nothing is made up.
pub fn left_of(share: Option<f32>) -> String {
    match share {
        Some(v) => tr("{} left").replace("{}", &super::bar::percent(1.0 - v)),
        None => tr("Downloading").into(),
    }
}

fn music(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    let Some(t) = &st.track else { return };
    let tint = music_color(st);
    let cover = a.cut_left(a.h);
    match &st.cover {
        Some(k) => ui.p.image(&k.1, cover, 14.0, 1.0),
        None => {
            ui.p.fill(cover, 14.0, c.track);
            ui.picture(&IconRef::App(t.app.clone()), cover.center(48.0, 48.0));
        }
    }
    a.cut_left(14.0);
    let mut title = rect(a.x, a.y - 1.0, a.w, 20.0);
    if t.sources > 1 {
        let b = title.cut_right(24.0);
        ui.icon_button(b, g::CAST, tr("Another player"), Act::Media(Cmd::Other));
    }
    ui.text(&t.title, title, 15.0, 600, c.text);
    ui.text(if t.artist.is_empty() { tr("Unknown artist") } else { &t.artist }, rect(a.x, a.y + 19.0, a.w, 17.0), 12.5, 400, c.dim);

    // The place in the song.
    let row = rect(a.x, a.y + 40.0, a.w, 16.0);
    let now = t.now();
    if t.duration > 0.0 {
        let mut line = row;
        let w = ui.p.measure(&countdown(t.duration as i64), 10.5, 400).ceil().max(26.0) + 2.0;
        ui.text(&countdown(now as i64), line.cut_left(w), 10.5, 400, c.dim);
        ui.right(&countdown(t.duration as i64), line.cut_right(w), 10.5, 400, c.dim);
        let line = line.inset(7.0, 0.0);
        let bar = rect(line.x, line.cy() - 2.0, line.w, 4.0);
        let v = (now / t.duration) as f32;
        ui.p.fill(bar, 2.0, c.track);
        ui.p.fill(rect(bar.x, bar.y, (bar.w * v).max(4.0), 4.0), 2.0, tint);
        if t.can_seek {
            ui.p.circle(bar.x + bar.w * v, bar.cy(), 5.0, tint.mix(c.text, 0.3));
            let s = ui.spot(line, tr("Position"), 0.0, Act::Slide(Slide::Seek));
            (s.role, s.glow, s.value) = (Role::Slider, None, v);
        }
    }

    let keys = rect(a.x, a.y + 58.0, a.w, 32.0).center(128.0, 32.0);
    let [p, k, n] = [0.0, 48.0, 96.0].map(|x| rect(keys.x + x, keys.y, 32.0, 32.0));
    if t.can_prev {
        ui.icon_button(p, g::PREV, tr("Previous"), Act::Media(Cmd::Prev));
    }
    ui.p.circle(k.cx(), k.cy(), 15.0, c.text);
    let ink = if c.dark { smooth_core::color::rgb(0x111114) } else { Color::WHITE };
    ui.p.icon(if t.playing { g::PAUSE } else { g::PLAY }, k, 13.0, ink);
    ui.spot(k, if t.playing { tr("Pause") } else { tr("Play") }, 15.0, Act::Media(Cmd::Toggle));
    if t.can_next {
        ui.icon_button(n, g::NEXT, tr("Next"), Act::Media(Cmd::Next));
    }

    // The volume of the laptop.
    let mut row = rect(a.x, a.bottom() - 17.0, a.w, 17.0);
    let v = if st.sound.muted { 0.0 } else { st.sound.volume };
    let sign = row.cut_left(20.0);
    ui.p.icon(volume_glyph(st), sign, 13.0, c.dim);
    ui.spot(sign.center(22.0, 20.0), tr("Mute"), 8.0, Act::Mute).role = Role::Toggle(st.sound.muted);
    row.cut_left(9.0);
    row.cut_right(7.0);
    let bar = rect(row.x, row.cy() - 2.0, row.w, 4.0);
    ui.p.fill(bar, 2.0, c.track);
    ui.p.fill(rect(bar.x, bar.y, (bar.w * v).max(if v > 0.0 { 4.0 } else { 0.0 }), 4.0), 2.0, c.accent);
    ui.p.circle(bar.x + bar.w * v, bar.cy(), 5.0, c.text);
    let s = ui.spot(row, tr("Volume"), 0.0, Act::Slide(Slide::Volume));
    (s.role, s.glow, s.value) = (Role::Slider, None, v);
}

/// Nothing plays, or the helper listens: the orb, large, and what to do with it.
fn hello(ui: &mut Ui, mut a: Rect, orb: f32, said: Option<String>) {
    let (st, c) = (ui.st, ui.c);
    let o = a.cut_left(a.h.max(orb));
    ui.out.orb = Some((o.center(orb, orb), crate::orb::state(st), st.pal.accent));
    a.cut_left(14.0);
    if let Some(words) = said {
        let sh = ui.p.shared();
        let lines = super::bar::two_lines(&sh, &words, 15.0, a.w);
        ui.p.text(&lines, a.center(a.w, 44.0), TextStyle { wrap: true, ..Ui::style(15.0, 600, c.text, Align::Left) });
        return;
    }
    let hello = greeting(st);
    if ui.p.measure(&hello, 18.0, 600) <= a.w {
        ui.text(&hello, rect(a.x, a.y + 24.0, a.w, 26.0), 18.0, 600, c.text);
    } else {
        // A long name goes under the greeting, whole.
        let sh = ui.p.shared();
        let lines = super::bar::two_lines(&sh, &hello, 15.0, a.w);
        ui.p.text(&lines, rect(a.x, a.y + 8.0, a.w, 44.0), TextStyle { wrap: true, ..Ui::style(15.0, 600, c.text, Align::Left) });
    }
    let words = tr("Ask me anything");
    let w = (ui.p.measure(words, 12.5, 600).ceil() + 46.0).min(a.w);
    let b = rect(a.x, a.y + 60.0, w, 30.0);
    ui.p.fill(b, 15.0, c.accent.alpha(0.18));
    ui.p.icon(g::MIC, rect(b.x + 6.0, b.y, 24.0, b.h), 13.0, c.accent);
    ui.text(words, rect(b.x + 32.0, b.y, b.w - 40.0, b.h), 12.5, 600, c.text);
    ui.spot(b, words, 15.0, Act::Toggle(What::Ask));
}

fn timer(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    if let Some(t) = &st.timer {
        let left = t.left().as_secs_f32();
        let r = a.cut_left(a.h);
        ui.p.ring(r.cx(), r.cy(), r.h / 2.0 - 5.0, 6.0, left / t.total.max(1) as f32, c.accent, c.track);
        let time = countdown(left.ceil() as i64);
        let size = if time.len() > 5 { 17.0 } else { 23.0 };
        ui.center(&time, r, size, 600, c.text);
        a.cut_left(16.0);
        let words = if t.paused.is_some() {
            tr("Paused")
        } else if t.focus {
            tr("Focus: alerts are quiet")
        } else {
            tr("Timer")
        };
        ui.text(words, rect(a.x, a.y + 22.0, a.w, 20.0), 13.5, 600, c.text);
        let row = rect(a.x, a.y + 56.0, a.w.min(190.0), 32.0).columns(2, 8.0);
        let (gl, l) = if t.paused.is_some() { (g::PLAY, tr("Resume")) } else { (g::PAUSE, tr("Pause")) };
        ui.button(row[0], Some(gl), l, Kind::Normal, Act::TimerPause);
        ui.button(row[1], Some(g::CLOSE), tr("End"), Kind::Normal, Act::TimerStop);
        return;
    }
    ui.text(tr("Set a timer"), rect(a.x, a.y + 16.0, a.w, 22.0), 15.0, 600, c.text);
    let row = rect(a.x, a.y + 52.0, a.w, 34.0).columns(3, 8.0);
    for (r, n) in row.iter().zip([5, 15]) {
        ui.button(*r, None, &format!("{n} min"), Kind::Normal, Act::Timer(n * 60)).label = format!("{} {n} min", tr("Timer"));
    }
    let m = st.cfg.home.focus_minutes;
    ui.button(row[2], Some(g::FOCUS), &format!("{} {m}", tr("Focus")), Kind::Primary, Act::Focus);
}

fn kept(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    if st.stash.items.is_empty() {
        return ui.empty(a, g::STASH, tr("Nothing here yet"), tr("What you copy waits here for you"));
    }
    a.y += 2.0;
    for i in st.stash.items.iter().take(3) {
        let mut r = a.cut_top(36.0);
        let title = super::clips::title(i);
        let s = ui.spot(r.inset(0.0, 1.0), &format!("{}: {title}", tr("Copy")), 10.0, Act::StashCopy(i.id));
        (s.alt, s.take) = (Act::Open(What::Menu(Menu::Stash(i.id))), Some(i.id));
        r.cut_left(4.0);
        super::clips::tile(ui, i, r.cut_left(28.0).center(28.0, 28.0), 8.0);
        r.cut_left(10.0);
        if i.pinned {
            ui.p.icon(g::PIN, r.cut_right(20.0), 11.0, c.dim);
        }
        ui.text(&title.replace('\n', " "), r, 12.5, 400, c.text);
    }
}

/// How many lines the list has room for.
const ROWS: usize = 4;
fn todos(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    // What is still to do first, what is done last.
    let mut list: Vec<(Option<usize>, &str, bool)> = vec![];
    list.extend(st.todos.iter().enumerate().filter(|t| !t.1.done).map(|(i, t)| (Some(i), t.text.as_str(), false)));
    list.extend(st.reminders.iter().map(|r| (None, super::bar::due_text(r), false)));
    list.extend(st.todos.iter().enumerate().filter(|t| t.1.done).map(|(i, t)| (Some(i), t.text.as_str(), true)));
    if list.is_empty() {
        return ui.empty(a, g::TODO, tr("All done"), tr("Write down what you must not forget"));
    }
    let show = if list.len() > ROWS { ROWS - 1 } else { ROWS };
    for &(i, text, done) in list.iter().take(show) {
        let mut r = a.cut_top(28.0);
        r.cut_left(4.0);
        let b = r.cut_left(20.0).center(17.0, 17.0);
        match i {
            Some(i) => {
                let hit = rect(a.x, r.y + 1.0, a.w, r.h - 2.0);
                ui.spot(hit, text, 9.0, Act::TodoDone(i)).role = Role::Toggle(done);
                if done {
                    ui.p.fill(b, 8.5, c.accent);
                    ui.p.icon(g::CHECK, b, 10.0, c.on_accent);
                } else {
                    ui.p.stroke(b, 8.5, 1.6, c.dim);
                }
            }
            None => ui.p.icon(g::BELL, b, 13.0, c.dim),
        }
        r.cut_left(10.0);
        ui.text(&text.replace('\n', " "), r, 13.0, 400, if done { c.faint } else { c.text });
    }
    if list.len() > show {
        let more = tr("and {} more").replace("{}", &(list.len() - show).to_string());
        ui.text(&more, rect(a.x + 34.0, a.y, a.w - 34.0, 24.0), 12.0, 400, c.dim);
    }
}

fn notes(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    if st.notes.is_empty() {
        let sub = if st.notes_denied { tr("Allow access in Windows settings") } else { tr("Enjoy the quiet") };
        return ui.empty(a, g::BELL, tr("No notifications"), sub);
    }
    a.y += 2.0;
    for n in st.notes.iter().take(2) {
        let mut r = a.cut_top(54.0);
        ui.spot(r.inset(0.0, 2.0), &format!("{}: {}. {}", n.app, n.title, n.body), 11.0, Act::NoteOpen(n.id));
        r.cut_left(5.0);
        ui.sender(n, r.cut_left(30.0).center(30.0, 30.0));
        r.cut_left(10.0);
        ui.icon_button(r.cut_right(28.0).center(26.0, 26.0), g::CLOSE, tr("Dismiss"), Act::NoteDismiss(n.id));
        let mid = r.cy();
        ui.text(if n.title.is_empty() { &n.app } else { &n.title }, rect(r.x, mid - 18.0, r.w, 19.0), 13.0, 600, c.text);
        let body = if n.body.is_empty() { n.app.clone() } else { n.body.replace('\n', " ") };
        ui.text(&body, rect(r.x, mid + 1.0, r.w, 17.0), 12.0, 400, c.dim);
    }
}

/// The blocks of study and the events that are still to come today, the next one first: when, what, and whether it is on.
pub fn next_today(st: &State) -> Vec<(u16, String, bool)> {
    // The day of the planner lasts until six in the morning: one at night is hour 25 there, for what is in the calendar too.
    let now = smooth_core::pulse::minute(st.now);
    let late = now - minutes(st.now) as u16;
    let mut v: Vec<(u16, String, bool)> = st.day_blocks.iter().filter(|b| !b.done && b.end > now).map(|b| (b.start, b.title.clone(), b.start <= now)).collect();
    let today = st.today();
    let timed = st.agenda(today).into_iter().filter(|e| (e.1 - e.0) < 86400 && e.1.max(e.0) >= st.now);
    v.extend(timed.map(|e| (minutes(e.0) as u16 + late, e.2, e.0 <= st.now)));
    v.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.cmp(&b.1)));
    v.truncate(2);
    v
}

/// The month, this week with today marked, and what comes next.
fn day(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    let today = st.today();
    let mut head = a.cut_top(SIGNS);
    // The gear stands at its right end.
    head.cut_right(30.0);
    let words = format!("{} {}", month(today.m), today.y);
    ui.text(&words, head.inset(5.0, 0.0), 13.5, 600, c.text);
    a.cut_top(BODY - 10.0 - SIGNS - 4.0);
    let first = today.week_start(st.cfg.general.week_starts_monday);
    let names = a.cut_top(15.0).columns(7, 0.0);
    for (i, r) in names.into_iter().enumerate() {
        ui.center(weekday_short(first.add(i as i64).weekday()).trim_end_matches('.'), r, 10.0, 400, c.dim);
    }
    a.cut_top(2.0);
    for (i, r) in a.cut_top(24.0).columns(7, 0.0).into_iter().enumerate() {
        let d: Date = first.add(i as i64);
        let q = r.center(23.0, 23.0);
        if d == today {
            ui.p.circle(q.cx(), q.cy(), 11.5, c.accent);
        }
        let col = if d == today { c.on_accent } else if d < today { c.faint } else { c.text };
        ui.center(&d.d.to_string(), q, 12.0, if d == today { 600 } else { 400 }, col);
        ui.spot(q, &long_date(d), 11.5, Act::Toggle(What::Home));
    }
    a.cut_top(9.0);
    let next = next_today(st);
    if next.is_empty() {
        ui.text(tr("Nothing planned"), a.cut_top(30.0).inset(5.0, 0.0), 12.5, 400, c.dim);
    }
    for (start, title, on) in next {
        let mut r = a.cut_top(30.0).inset(0.0, 2.0);
        r.cut_left(4.0);
        ui.p.fill(rect(r.x, r.y + 3.0, 3.0, r.h - 6.0), 1.5, if on { c.accent } else { c.faint });
        r.cut_left(9.0);
        let when = st.clock(start as i64);
        let w = ui.p.measure(&when, 11.5, 600).ceil() + 8.0;
        ui.text(&when, r.cut_left(w), 11.5, 600, if on { c.accent } else { c.dim });
        ui.text(&title.replace('\n', " "), r, 12.5, 400, c.text);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::views::bar;
    use smooth_core::config::{Config, Dress, Island};
    use smooth_core::day::Block;
    use std::time::{Duration, Instant};

    fn state() -> State {
        let mut st = State::new(Config::default(), smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, polish: false });
        (st.cfg.bar.pill_top, st.cfg.bar.island) = (true, true);
        st
    }
    fn soon() -> Instant {
        Instant::now() + Duration::from_secs(60)
    }
    const CTX: Ctx = Ctx { apps: 0, monitor: 1, w: 1920.0, h: 1080.0 };
    fn swell(st: &mut State) {
        st.swollen = Some(Swollen { monitor: 1, orb: 160.0 });
    }

    #[test]
    fn what_has_just_come_is_not_covered_by_the_card() {
        let mut st = state();
        assert!(may_open(&st, false));
        st.timer = Some(Timer { total: 60, ends: soon(), paused: None, focus: false });
        assert!(may_open(&st, false));
        st.work = vec![Job { id: 1, said: String::new(), since: Instant::now(), step: "x".into(), answer: None, seen: false }];
        st.timer = None;
        // Its button to stop stays there; while he speaks with it the card comes.
        assert!(!may_open(&st, false) && may_open(&st, true));
        st.work.clear();
        st.downloads = vec![Download { name: "a.zip".into(), share: None }];
        assert!(may_open(&st, false), "a download is long, and the card shows it with its cross");
        for set in [(|s: &mut State| s.due = vec![1]) as fn(&mut State), |s| s.volume_until = Some(soon()), |s| s.mic_until = Some(soon())] {
            let mut st = state();
            set(&mut st);
            assert!(!may_open(&st, false));
        }
    }
    #[test]
    fn a_message_waits_while_the_card_is_open() {
        let mut st = state();
        st.due = vec![4];
        assert!(st.told().is_some());
        swell(&mut st);
        assert!(st.told().is_none());
        st.cfg.bar.island = false;
        assert!(st.told().is_some(), "switched off, all is as it was");
    }
    #[test]
    fn the_card_has_its_own_size_and_switched_off_there_is_none() {
        let mut st = state();
        assert!(!bar::card_open(&st, CTX));
        swell(&mut st);
        assert!(bar::card_open(&st, CTX));
        assert_eq!((size(&st, CTX), bar::grown_height(&st, CTX)), ((WIDE, HIGH), Some(HIGH)));
        st.cfg.home.calendar = false;
        assert_eq!(size(&st, CTX).0, NARROW);
        st.cfg.bar.island = false;
        assert!(!bar::card_open(&st, CTX));
        assert_eq!(bar::grown_height(&st, CTX), Some(bar::swollen_height(160.0)));
        // Another screen than the one he points at.
        st.cfg.bar.island = true;
        assert!(!bar::card_open(&st, Ctx { monitor: 2, ..CTX }));
    }
    #[test]
    fn tiny_only_with_music_at_the_top() {
        let mut st = state();
        assert!(!bar::tiny(&st));
        st.track = Some(crate::views::bar::tests::song());
        assert!(bar::tiny(&st));
        st.track.as_mut().unwrap().playing = false;
        assert!(bar::tiny(&st), "paused it stays small");
        st.ear = Ear::On;
        assert!(!bar::tiny(&st), "while it listens the orb is there");
        st.ear = Ear::Off;
        st.volume_until = Some(soon());
        assert!(!bar::tiny(&st));
        st.volume_until = None;
        for off in [(|s: &mut State| s.cfg.bar.island = false) as fn(&mut State), |s| s.cfg.bar.pill_top = false] {
            off(&mut st);
            assert!(!bar::tiny(&st));
            (st.cfg.bar.island, st.cfg.bar.pill_top) = (true, true);
        }
    }
    #[test]
    fn a_download_is_told_put_away_and_never_given_a_made_up_share() {
        let mut st = state();
        let file = |name: &str, share| Download { name: name.into(), share };
        st.downloads = vec![file("a.zip", Some(0.42))];
        assert_eq!(st.pill(), Pill::Download { name: "a.zip".into(), share: Some(0.42) });
        assert_eq!((left_of(Some(0.42)), left_of(None)), ("58% left".to_string(), "Downloading".to_string()));
        st.downloads.push(file("b.zip", Some(0.9)));
        assert!(matches!(st.pill(), Pill::Download { share: None, .. }));
        st.put_away = vec!["a.zip".into(), "b.zip".into()];
        assert_eq!(st.pill(), Pill::Idle);
        // Another one comes: it is told.
        st.downloads.push(file("c.zip", None));
        assert!(matches!(st.pill(), Pill::Download { .. }));
    }
    #[test]
    fn what_comes_next_today_is_two_at_most_the_earliest_first() {
        let mut st = state();
        let day = Date::new(2026, 12, 30);
        (st.now, st.day) = (day.at(15 * 60), day);
        let block = |start, end, done, title: &str| Block { start, end, done, title: title.into() };
        st.day_blocks = vec![block(600, 660, false, "over"), block(890, 960, false, "now"), block(1000, 1060, true, "done"), block(1200, 1260, false, "late")];
        st.events = vec![smooth_core::ics::Event { title: "Tea".into(), place: String::new(), start: day.at(17 * 60), end: day.at(18 * 60), all_day: false }];
        assert_eq!(next_today(&st), vec![(890, "now".to_string(), true), (1020, "Tea".to_string(), false)]);
    }
    #[test]
    fn a_block_that_goes_on_after_midnight_is_still_of_today() {
        let mut st = state();
        let day = Date::new(2026, 12, 31);
        (st.now, st.day) = (day.at(30), day);
        st.day_blocks = vec![Block { start: 1380, end: 1500, done: false, title: "History".into() }];
        st.events = vec![smooth_core::ics::Event { title: "Bus".into(), place: String::new(), start: day.at(90), end: day.at(120), all_day: false }];
        assert_eq!(next_today(&st), vec![(1380, "History".to_string(), true), (1530, "Bus".to_string(), false)]);
        assert_eq!((st.clock(1530), st.clock(1380)), ("1:30".to_string(), "23:00".to_string()));
    }
    #[test]
    fn the_card_waits_longer_before_it_goes() {
        use crate::overlay::{stays, Touching};
        let now = Instant::now();
        let left = Some(now - Duration::from_millis(300));
        assert!(!stays(Touching::default(), left, now).0);
        assert!(stays(Touching { card: true, ..Default::default() }, left, now).0);
        assert!(!stays(Touching { card: true, ..Default::default() }, Some(now - Duration::from_millis(350)), now).0);
        // Never while something is held.
        assert!(stays(Touching { card: true, held: true, ..Default::default() }, left, now).0);
    }
    #[test]
    fn a_sign_that_was_switched_off_gives_way_to_the_music() {
        let mut st = state();
        st.card = CardTab::Timer;
        assert_eq!(tab(&st), CardTab::Timer);
        st.cfg.home.timer = false;
        assert_eq!(tab(&st), CardTab::Music);
    }
    #[test]
    fn the_island_has_the_corners_of_the_dock() {
        let mut st = state();
        st.cfg.bar.look = Dress::Dock;
        let pill = What::Island(Island::Pill);
        assert_eq!(crate::look::corner(&st, 1, &pill, HIGH), crate::look::DOCK_ROUND);
        assert_eq!(crate::look::corner(&st, 1, &What::Line, 15.0), 7.5);
        st.cfg.bar.island = false;
        assert_eq!(crate::look::corner(&st, 1, &pill, 170.0), crate::views::radius(&pill, 170.0));
    }
}
