//! The cards that stay on the desktop: what they say, where they stand, how they are drawn and how they stay there. From
//! the top: the planet, the to-do list (`todo`), the weather. They lie under every window.
//!
//! They must never be seen to go and come back. So a card keeps its window for as long as it is wanted: what changes is
//! painted into it in one step, and one that did not change is not touched.
use crate::app::{App, Tick};
use crate::looks::{self as cards, Card, Grows, Sheet};
use crate::state::{Menu, State, What};
use crate::todo::{self, Hit, Row, Which};
use crate::win::{self, Button, Ev};
use smooth_compose::{Gfx, Painter};
use smooth_core::color::Color;
use smooth_core::looks::{self, Fix, HOURS};
use smooth_platform::wins;
use std::rc::Rc;
use std::time::{Duration, Instant};

/// When a card could not be made, it is tried again after this long and not with every round.
const AGAIN: Duration = Duration::from_secs(10);
/// Between two cards, and from the right edge of the screen, in units.
const GAP: f32 = 12.0;
const EDGE: f32 = cards::EDGE;
pub(crate) const PLANET: (f32, f32) = (340.0, 250.0);
pub(crate) const WEATHER: (f32, f32) = (340.0, 228.0);
/// The middle of the planet on its small card, and its radius.
const GLOBE: (f32, f32, f32) = (170.0, 126.0, 70.0);

/// What a card on the desktop says. While that is the same, nothing is painted again.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Says {
    /// How far it has grown and with what, and whether a click opens the planner.
    Planet(Grows, bool),
    /// The lines that are shown, how many are not, done and all of the whole list, and whether a click opens the planner.
    Todo(Vec<Row>, usize, (usize, usize), bool),
    Weather(i64, i32, Vec<(u8, i32, smooth_core::feeds::Sky)>),
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Kind {
    Planet,
    Todo,
    Weather,
}
impl Says {
    fn kind(&self) -> Kind {
        match self {
            Says::Planet(..) => Kind::Planet,
            Says::Todo(..) => Kind::Todo,
            Says::Weather(..) => Kind::Weather,
        }
    }
}

impl State {
    /// Whether it is known what today holds.
    pub(crate) fn plan_known(&self) -> bool {
        let today = smooth_core::pulse::today(self.now).key();
        !self.day_blocks.is_empty() || self.plan.data.as_ref().is_some_and(|d| d.day == today)
    }
}

/// What belongs on the desktop now, from the top down, the to-do list with every line.
fn wanted(st: &State) -> Vec<Says> {
    let (l, mut v) = (&st.cfg.looks, vec![]);
    if l.clear {
        return v;
    }
    let planner = st.cfg.home.pulse;
    // It stays all day: a day with nothing to tick, or a plan that is not read yet, is said on it.
    if l.desktop && l.planet {
        v.push(Says::Planet(st.grows(), planner));
    }
    if l.todo && (planner || !st.day_blocks.is_empty() || !st.todos.is_empty()) {
        let rows = todo::rows(st);
        let count = (rows.iter().filter(|r| r.done).count(), rows.len());
        v.push(Says::Todo(rows, 0, count, planner));
    }
    if let Some(w) = st.weather.as_ref().filter(|w| l.desktop && l.weather && st.cfg.weather.town.is_some() && w.days.first().is_some_and(|d| looks::still_good(d.0, st.now))) {
        // The hour is part of it, so that hours that went by leave the card.
        let hour = (st.now.rem_euclid(86400) / 3600) as u8;
        let from = w.hours.iter().position(|h| h.0 == hour).unwrap_or(0);
        let hours = w.hours[from..].iter().take(HOURS).map(|h| (h.0, h.1.round() as i32, h.2)).collect();
        v.push(Says::Weather(st.now.div_euclid(86400), w.temp.round() as i32, hours));
    }
    v
}

/// Share the height: what each card says and how large it is, so that all of them fit into `room` units. The list takes
/// the lines there is room for; if that is next to none, the weather is left out, and after it the planet.
fn share(mut want: Vec<Says>, room: f32) -> Vec<(Says, (f32, f32))> {
    loop {
        let fixed: f32 = want.iter().map(|s| match s { Says::Planet(..) => PLANET.1 + GAP, Says::Weather(..) => WEATHER.1 + GAP, Says::Todo(..) => 0.0 }).sum();
        let list = want.iter().find_map(|s| if let Says::Todo(rows, ..) = s { Some(rows.len()) } else { None });
        let lines = list.map(|n| (n, todo::fits(room - fixed, n)));
        let fine = match lines {
            Some((n, fit)) => fit >= n.min(3) && todo::high(fit, fit < n) <= room - fixed,
            None => fixed - GAP <= room,
        };
        let out = if fine { None } else { [Kind::Weather, Kind::Planet].into_iter().find(|k| want.iter().any(|s| s.kind() == *k)) };
        if let Some(k) = out {
            want.retain(|s| s.kind() != k);
            continue;
        }
        return want
            .into_iter()
            .filter_map(|s| match s {
                Says::Planet(..) => Some((s, PLANET)),
                Says::Weather(..) => Some((s, WEATHER)),
                Says::Todo(rows, _, count, planner) => {
                    let n = lines.map_or(0, |l| l.1);
                    if n == 0 && !rows.is_empty() {
                        return None;
                    }
                    let (shown, more) = todo::pick(rows, n);
                    let size = (PLANET.0, todo::high(shown.len(), more > 0));
                    Some((Says::Todo(shown, more, count, planner), size))
                }
            })
            .collect();
    }
}

/// Where a window is, in pixels of the desktop: left, top, width, height.
type At = (i32, i32, i32, i32);
/// Where each of them stands, at the right edge of a screen.
fn places(cards: Vec<(Says, (f32, f32))>, screen: At, scale: f32, top: f32) -> Vec<(Says, At)> {
    let mut y = top;
    cards
        .into_iter()
        .map(|(s, (w, h))| {
            let (pw, ph) = ((w * scale).round() as i32, (h * scale).round() as i32);
            let at = (screen.0 + screen.2 - pw - (EDGE * scale) as i32, screen.1 + (y * scale) as i32, pw, ph);
            y += h + GAP;
            (s, at)
        })
        .collect()
}

/// How far down they may go so that the last one still ends in `room`, and no further than he pulled them.
fn lower(cards: &[(Says, (f32, f32))], room: f32, down: f32) -> f32 {
    let high: f32 = cards.iter().map(|c| c.1 .1 + GAP).sum::<f32>() - GAP;
    down.clamp(0.0, (room - high).max(0.0))
}

/// He holds a card. All of them go with it, up and down.
struct Drag {
    /// Where the mouse was, and how far they have gone since, in pixels.
    from: i32,
    by: i32,
    /// It is a pull and no click any more.
    pulled: bool,
}
/// Less than this is a hand that is not quite still, in units.
const STILL: f32 = 6.0;

/// What has to be done for one card.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Step {
    Keep,
    Move,
    /// Paint into the window that is there, and move it if it has to.
    Paint,
    /// There is none yet.
    Make,
}
fn step(old: Option<(&Says, At)>, says: &Says, at: At, anew: bool) -> Step {
    match old {
        None => Step::Make,
        Some((s, a)) if !anew && s == says && (a.2, a.3) == (at.2, at.3) => {
            if a == at {
                Step::Keep
            } else {
                Step::Move
            }
        }
        Some(_) => Step::Paint,
    }
}

struct Pin {
    says: Says,
    at: At,
    sheet: Sheet,
}

#[derive(Default)]
pub(crate) struct Pins {
    on: Vec<Pin>,
    /// What all of them are painted with: the size, whether things move, the colour and the language.
    paint: (u32, bool, [u32; 4], bool),
    /// What is in the windows may be gone, or the screens are others.
    stale: bool,
    failed: Option<Instant>,
    /// The top of the screen they are on.
    screen: i32,
    drag: Option<Drag>,
    /// From where to where they may stand on it, in pixels.
    range: (i32, i32),
}
impl Pins {
    /// How far down the card of this look is, in pixels from the top of its screen.
    pub(crate) fn top(&self, look: Card) -> Option<i32> {
        let kind = match look {
            Card::Planet => Kind::Planet,
            Card::Weather => Kind::Weather,
            Card::Photos => return None,
        };
        self.on.iter().find(|p| p.says.kind() == kind).map(|p| p.at.1 - self.screen)
    }
}

// How they look.

fn planet_words(p: &mut Painter, g: Grows) {
    cards::planet_said(p, g, (12.0, 212.0));
}
fn todo_card(p: &mut Painter, rows: &[Row], more: usize, count: (usize, usize), accent: Color) {
    cards::weather_ground(p);
    todo::draw(p, rows, more, count, accent);
}

impl App {
    /// The cards on the desktop say what is so now. Nothing is done for them while that stays.
    pub(crate) fn pins_sync(&mut self) {
        if !self.run.trial && !self.run.hands_off {
            wins::desktop_icons(!self.st.cfg.looks.clear, false);
        }
        // They are in his hand.
        if self.bigger.pins.drag.is_some() {
            return;
        }
        let want = wanted(&self.st);
        if want.is_empty() {
            if !self.bigger.pins.on.is_empty() {
                self.bigger.pins = Pins::default();
            }
            return;
        }
        let Some(s) = self.screens.first() else { return };
        let (m, id) = (s.m.clone(), s.m.id);
        if self.bigger.pins.failed.is_some_and(|t| t.elapsed() < AGAIN) {
            return;
        }
        let scale = m.scale * self.st.cfg.general.size.factor();
        let (top, bottom) = crate::layout::desk(&self.st, id, m.h as f32 / scale);
        let a = self.st.pal.accent;
        let paint = (scale.to_bits(), self.calm(), [a.r, a.g, a.b, a.a].map(f32::to_bits), smooth_core::i18n::polish());
        let want = share(want, bottom - top);
        let down = lower(&want, bottom - top, self.st.cfg.looks.down as f32);
        let want = places(want, (m.x, m.y, m.w, m.h), scale, top + down);
        let p = &self.bigger.pins;
        let anew = p.stale || p.paint != paint;
        if !anew && p.on.len() == want.len() && p.on.iter().zip(&want).all(|(p, w)| p.says == w.0 && p.at == w.1) {
            return;
        }
        let mut old = std::mem::take(&mut self.bigger.pins.on);
        let (mut on, mut failed) = (vec![], None);
        for (says, at) in want {
            let had = old.iter().position(|p| p.says.kind() == says.kind()).map(|i| old.remove(i));
            let what = step(had.as_ref().map(|p| (&p.says, p.at)), &says, at, anew);
            let made = match had {
                Some(p) => Ok(p.sheet),
                None => Sheet::new(&self.gfx, at, scale, 24.0).inspect(|s| {
                    win::region(s.input, &[]);
                    win::lower(s.show);
                    win::lower(s.input);
                }),
            };
            let done = made.and_then(|mut sheet| {
                if what == Step::Move || what == Step::Paint {
                    for h in [sheet.show, sheet.input] {
                        win::place(h, at.0, at.1, at.2, at.3);
                    }
                }
                if what == Step::Paint || what == Step::Make {
                    sheet.size(at.2, at.3, scale)?;
                    self.desk_paint(&sheet, &says)?;
                }
                Ok(sheet)
            });
            match done {
                Ok(sheet) => on.push(Pin { says, at, sheet }),
                Err(e) => {
                    failed = Some(Instant::now());
                    eprintln!("a card on the desktop cannot be shown: {e}");
                }
            }
        }
        // Those that are left in `old` are not wanted any more.
        drop(old);
        self.bigger.pins = Pins { on, paint, stale: false, failed, screen: m.y, drag: None, range: (m.y + (top * scale) as i32, m.y + (bottom * scale) as i32) };
        self.pins_order();
    }

    /// Paint a card into its window. All of it reaches the screen in one step, so nothing blinks.
    fn desk_paint(&self, s: &Sheet, says: &Says) -> windows::core::Result<()> {
        let gfx: Rc<Gfx> = self.gfx.clone();
        let accent = self.st.pal.accent;
        let all = smooth_core::rect(0.0, 0.0, s.w, s.h);
        s.root.Children()?.RemoveAll()?;
        match says {
            Says::Planet(g, _) => {
                s.layer(&gfx, &s.root, all, cards::space)?;
                cards::globe(s, &gfx, GLOBE, g.done, g.total, self.calm())?;
                s.layer(&gfx, &s.root, all, |p| planet_words(p, *g))?;
            }
            Says::Todo(rows, more, count, _) => {
                s.layer(&gfx, &s.root, all, |p| todo_card(p, rows, *more, *count, accent))?;
            }
            Says::Weather(..) => {
                let Some(f) = cards::forecast(&self.st) else { return Err(windows::core::Error::empty()) };
                cards::sky(s, &gfx, &f, self.calm(), |p| cards::weather_small(p, &f, accent))?;
            }
        }
        // All of a card can be taken hold of, whatever a click on that part does.
        let k = s.scale;
        win::region(s.input, &[(0, 0, (all.w * k) as i32, (all.h * k) as i32, (24.0 * k) as i32)]);
        Ok(())
    }

    /// What happened in a window of a card on the desktop is for that card alone. `true`: it was.
    pub(crate) fn desk_event(&mut self, e: &Ev) -> bool {
        let h = match e {
            Ev::Press(h, ..) | Ev::Release(h, ..) | Ev::Move(h, ..) | Ev::Leave(h) | Ev::Twice(h, ..) | Ev::Wheel(h, ..) | Ev::Active(h, _) => *h,
            _ => return false,
        };
        let pins = &mut self.bigger.pins;
        let Some(p) = pins.on.iter().find(|p| p.sheet.input == h) else { return false };
        let scale = p.sheet.scale;
        let mouse = smooth_platform::util::cursor();
        match e {
            Ev::Press(_, Button::Left, ..) => {
                pins.drag = Some(Drag { from: mouse.1, by: 0, pulled: false });
                win::capture(Some(h));
                return true;
            }
            Ev::Move(..) if pins.drag.is_some() => {
                // Let go where nobody told us: a lock screen, or another program that took the mouse.
                if !win::held(windows::Win32::UI::Input::KeyboardAndMouse::VK_LBUTTON) {
                    self.desk_dropped();
                    return true;
                }
                let (first, last) = (pins.on.first().map_or(0, |p| p.at.1), pins.on.last().map_or(0, |p| p.at.1 + p.at.3));
                let range = pins.range;
                let Some(d) = pins.drag.as_mut() else { return true };
                let by = mouse.1 - d.from;
                d.pulled |= by.abs() as f32 > STILL * scale;
                if d.pulled {
                    d.by = by.clamp((range.0 - first).min(0), (range.1 - last).max(0));
                    let by = d.by;
                    for p in &pins.on {
                        for w in [p.sheet.show, p.sheet.input] {
                            win::place(w, p.at.0, p.at.1 + by, p.at.2, p.at.3);
                        }
                    }
                }
                return true;
            }
            Ev::Release(_, Button::Right, ..) => {
                if let Some(s) = self.screens.first() {
                    let (x, y) = s.point(mouse.0 - s.m.x, mouse.1 - s.m.y);
                    self.open_menu(What::Menu(Menu::Desk), s.m.id, x, y);
                }
                return true;
            }
            _ => {}
        }
        let Ev::Release(_, Button::Left, x, y) = e else { return true };
        win::capture(None);
        if self.desk_dropped() {
            return true;
        }
        let Some(p) = self.bigger.pins.on.iter().find(|p| p.sheet.input == h) else { return true };
        let (x, y) = (*x as f32 / p.sheet.scale, *y as f32 / p.sheet.scale);
        match &p.says {
            Says::Planet(.., true) => self.planner_open(crate::planner::Page::Today),
            Says::Todo(rows, .., planner) => {
                let hit = todo::parts(rows, p.sheet.w, *planner).into_iter().find(|h| h.0.contains(x, y)).map(|h| h.1);
                match hit {
                    Some(Hit::Tick(i)) => {
                        let row = rows[i].clone();
                        self.desk_tick(row);
                    }
                    Some(Hit::Open(i)) => {
                        let go = match i.map(|i| &rows[i].which) {
                            Some(Which::Block(id)) => crate::planner::Page::Block(id.clone()),
                            _ => crate::planner::Page::Today,
                        };
                        self.planner_open(go);
                    }
                    None => {}
                }
            }
            _ => {}
        }
        true
    }
    /// He let go. `true`: he had pulled them somewhere, and there they stay.
    fn desk_dropped(&mut self) -> bool {
        let pins = &mut self.bigger.pins;
        let Some(d) = pins.drag.take().filter(|d| d.pulled) else { return false };
        for p in &mut pins.on {
            p.at.1 += d.by;
        }
        if let Some(p) = pins.on.first() {
            let down = ((p.at.1 - pins.range.0) as f32 / p.sheet.scale).round().max(0.0) as u32;
            self.set(|c| c.looks.down = down);
        }
        true
    }
    fn desk_tick(&mut self, row: Row) {
        match row.which {
            Which::Block(id) => self.planner_tick(id, row.title, !row.done),
            Which::Own(i) => {
                // The list may have changed since it was painted.
                if let Some(t) = self.st.todos.get_mut(i).filter(|t| t.text == row.title && t.done == row.done) {
                    t.done ^= true;
                    self.todos_changed();
                }
            }
            Which::Plain => {}
        }
    }

    /// Each card right on the desktop: over it when "show desktop" or a new Explorer has put the desktop over the card,
    /// and under every window of a program. A card that is where it belongs is left alone.
    pub(crate) fn pins_order(&mut self) {
        for p in &self.bigger.pins.on {
            for h in [p.sheet.input, p.sheet.show] {
                match wins::desk_fix(h) {
                    Fix::OverDesktop => {
                        if let Some(d) = wins::desktop_over(h) {
                            win::over(h, d);
                        }
                    }
                    Fix::Lower => win::lower(h),
                    Fix::Stay => {}
                }
            }
        }
    }
    /// Something came to the front. The desktop may be raised a moment after Windows says so, so it is looked at now and
    /// twice more; no timer runs while nothing happens.
    pub(crate) fn desk_looks(&mut self) {
        // A new Explorer comes with its icons.
        if self.st.cfg.looks.clear && !self.run.trial && !self.run.hands_off {
            wins::desktop_icons(false, true);
        }
        if self.bigger.pins.on.is_empty() {
            return;
        }
        self.pins_order();
        self.after(Tick::Desk, 120);
        self.after(Tick::DeskLate, 400);
    }
    /// Painted anew at the next round, in the windows that are there.
    pub(crate) fn pins_stale(&mut self) {
        self.bigger.pins.stale = true;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::looks::{tests::rainy, Of};
    use smooth_compose::Bitmap;
    use smooth_core::date::Date;
    use smooth_core::day::Block;
    use smooth_core::rect;

    fn planet(done: usize, total: usize, of: Of, planner: bool) -> Says {
        Says::Planet(Grows { done, total, of }, planner)
    }
    fn asked() -> State {
        let mut st = rainy();
        (st.cfg.looks.planet, st.cfg.looks.weather, st.cfg.looks.todo) = (true, true, false);
        st.day_blocks = [600, 700].map(|start| Block { start, end: start + 60, done: false, title: String::new() }).into();
        st
    }
    /// His evening: blocks of the planner and to-dos of his own, one of them Arabic.
    fn busy(todos: usize) -> State {
        let mut st = asked();
        (st.cfg.looks.desktop, st.cfg.looks.todo, st.cfg.home.pulse) = (true, true, true);
        // The dock takes 76 units at the bottom.
        st.cfg.bar.look = smooth_core::config::Dress::Dock;
        st.cfg.bar.edge = smooth_core::config::Edge::Bottom;
        let day = st.today();
        let line = format!(
            r#"{{"ok":true,"day":"{d}","blocks":[
            {{"id":"b1","date":"{d}","start":"15:20","end":"16:10","name":"Geometry","title":"Video 4","done":true}},
            {{"id":"b2","date":"{d}","start":"18:50","end":"20:20","name":"Drawing","title":"Hands and faces and the whole of last week"}},
            {{"id":"b3","date":"{d}","start":"20:50","end":"21:40","name":"History","title":"The Romans"}},
            {{"id":"b4","date":"{d}","start":"22:45","end":"23:30","name":"مراجعة الرياضيات","title":"الوحدة التانية كلها مع حل الامتحان"}}]}}"#,
            d = day.key()
        );
        st.plan.data = Some(smooth_core::pulse::parse(&line.replace('\n', " ")).unwrap());
        st.planner_day();
        let all = ["Send the invoice", "Call the plumber about the tap in the kitchen before he closes", "اشتري لبن وعيش بكرة الصبح", "Water the plants", "Book train tickets", "Charge the camera", "Buy milk", "Reply to Juno", "Back up the laptop"];
        st.todos = all.iter().cycle().take(todos).enumerate().map(|(i, t)| smooth_core::store::Todo { text: (*t).into(), done: i == 3, day }).collect();
        st
    }

    #[test]
    fn the_desktop_shows_what_is_so_and_only_when_asked() {
        let mut st = asked();
        assert!(wanted(&st).is_empty(), "he did not ask for it");
        st.cfg.looks.desktop = true;
        let v = wanted(&st);
        assert_eq!((v.len(), &v[0]), (2, &planet(0, 2, Of::Blocks, false)));
        st.day_blocks[1].done = true;
        assert_eq!((&wanted(&st)[0], &wanted(&st)[1]), (&planet(1, 2, Of::Blocks, false), &v[1]));
        // A tenth of a degree is no news.
        st.weather.as_mut().unwrap().temp += 0.1;
        assert_eq!(wanted(&st)[1], v[1]);
        st.weather.as_mut().unwrap().temp += 1.0;
        assert_ne!(wanted(&st)[1], v[1]);
        st.now += 86400;
        assert_eq!(wanted(&st).len(), 1, "yesterday's forecast, in the evening");
    }

    #[test]
    fn the_planet_stays_when_there_is_nothing_on_it() {
        let mut st = asked();
        st.cfg.looks.desktop = true;
        st.cfg.looks.weather = false;
        // Without the planner it grows with the to-dos of the bar, and a click opens nothing.
        st.day_blocks.clear();
        st.todos.clear();
        assert_eq!(wanted(&st), vec![planet(0, 0, Of::Own, false)]);
        let todo = |text: &str, done, day| smooth_core::store::Todo { text: text.into(), done, day };
        let day = st.today();
        st.todos = vec![todo("Water the plants", true, day), todo("Buy milk", false, day), todo("Old", true, day.add(-1))];
        assert_eq!(wanted(&st), vec![planet(1, 2, Of::Own, false)], "only those of today");
        // The planner is on and does not run: his own to-dos still count, and nothing is said of a plan.
        st.cfg.home.pulse = true;
        assert_eq!(wanted(&st), vec![planet(1, 2, Of::Own, true)]);
        st.todos.clear();
        assert_eq!(wanted(&st), vec![planet(0, 0, Of::Waits, true)], "not read yet: it does not call the day free");
        let plan = |day: Date| smooth_core::pulse::parse(&format!(r#"{{"ok":true,"day":"{}","blocks":[]}}"#, day.key())).unwrap();
        st.now = st.today().at(12 * 60);
        st.plan.data = Some(plan(st.today().add(-1)));
        assert_eq!(wanted(&st), vec![planet(0, 0, Of::Waits, true)], "yesterday's plan says nothing of today");
        st.plan.data = Some(plan(st.today()));
        assert_eq!(wanted(&st), vec![planet(0, 0, Of::NoBlocks, true)]);
        let of = st.today();
        st.now = of.add(1).at(5 * 60 + 59);
        assert_eq!(wanted(&st), vec![planet(0, 0, Of::NoBlocks, true)], "the day of the planner lasts until six");
        st.now = of.add(1).at(6 * 60);
        assert_eq!(wanted(&st), vec![planet(0, 0, Of::Waits, true)]);
    }

    #[test]
    fn the_weather_stays_for_some_hours_after_midnight() {
        let mut st = asked();
        st.cfg.looks.desktop = true;
        st.cfg.looks.planet = false;
        let evening = wanted(&st);
        st.now = st.today().add(1).at(30);
        let night = wanted(&st);
        assert_eq!((evening.len(), night.len()), (1, 1));
        assert!(matches!(&night[0], Says::Weather(_, _, h) if h[0].0 == 0), "the hours that went by are left out");
        st.now = st.today().at(6 * 60);
        assert!(wanted(&st).is_empty(), "by the morning that reading is too old");
    }

    #[test]
    fn the_list_has_his_blocks_and_his_own_to_dos_and_shows_a_tick_at_once() {
        let mut st = busy(2);
        let rows = todo::rows(&st);
        assert_eq!(rows.len(), 6);
        assert_eq!(rows.iter().map(|r| r.which.clone()).collect::<Vec<_>>(), [Which::Block("b1".into()), Which::Block("b2".into()), Which::Block("b3".into()), Which::Block("b4".into()), Which::Own(0), Which::Own(1)]);
        assert!(rows[0].done && rows[1].now && !rows[2].now, "it is eight in the evening");
        st.plan.ticking = Some(("b2".into(), true));
        let rows = todo::rows(&st);
        assert!(rows[1].done && !rows[1].now, "what was just clicked");
        st.plan.ticking = None;
        assert!(todo::rows(&st)[1].now, "and it comes back when Pulse says no");
        // It is shown by itself, and goes with its own switch.
        st.cfg.looks.desktop = false;
        assert_eq!(wanted(&st).iter().map(Says::kind).collect::<Vec<_>>(), [Kind::Todo]);
        st.cfg.looks.todo = false;
        assert!(wanted(&st).is_empty());
        assert!(!smooth_core::config::Config::default().looks.todo, "an update puts nothing on the desktop by itself");
    }

    /// The screens it has to fit on: width, height and scale of Windows; his size is Small.
    const SCREENS: [(i32, i32, f32); 3] = [(1920, 1080, 1.0), (1920, 1080, 1.5), (1366, 768, 1.0)];
    fn laid(st: &State, (w, h, dpi): (i32, i32, f32)) -> (Vec<(Says, At)>, f32) {
        let scale = dpi * smooth_core::config::Size::Small.factor();
        let (top, bottom) = crate::layout::desk(st, 1, h as f32 / scale);
        (places(share(wanted(st), bottom - top), (0, 0, w, h), scale, top), scale)
    }

    #[test]
    fn all_three_fit_between_the_pill_and_the_dock() {
        for screen in SCREENS {
            for todos in [0, 3, 40] {
                let mut st = busy(todos);
                st.cfg.bar.pill_top = true;
                let (v, scale) = laid(&st, screen);
                assert_eq!(v.iter().map(|c| c.0.kind()).collect::<Vec<_>>(), [Kind::Planet, Kind::Todo, Kind::Weather], "{screen:?} {todos}");
                let units = screen.1 as f32 / scale;
                let mut end = 0;
                for (_, at) in &v {
                    assert!(at.1 >= end && at.1 as f32 >= crate::layout::CROWN * scale - 1.0, "{screen:?} {todos}");
                    end = at.1 + at.3;
                }
                assert!(end as f32 <= (units - 76.0) * scale + 1.0, "{screen:?} {todos}: {end}");
                if let Says::Todo(rows, more, ..) = &v[1].0 {
                    assert!(rows.len() <= todo::MOST);
                    assert_eq!(rows.len() + more, 4 + todos);
                    assert_eq!(rows.len(), if screen == SCREENS[0] { (4 + todos).min(8) } else { rows.len() });
                }
            }
        }
    }

    #[test]
    fn he_can_pull_them_down_but_never_off_the_screen() {
        let v = share(wanted(&busy(0)), 1000.0);
        let high: f32 = v.iter().map(|c| c.1 .1 + GAP).sum::<f32>() - GAP;
        assert!(high < 1000.0);
        assert_eq!((lower(&v, 1000.0, 0.0), lower(&v, 1000.0, 40.0)), (0.0, 40.0));
        assert_eq!(lower(&v, 1000.0, 5000.0), 1000.0 - high, "a longer list or a lower screen brings them up again");
        assert_eq!(lower(&v, 100.0, 40.0), 0.0);
        assert_eq!(lower(&[], 100.0, 0.0), 0.0);
    }
    #[test]
    fn an_empty_desktop_has_no_card_and_all_come_back() {
        let mut st = busy(2);
        let before = wanted(&st);
        st.cfg.looks.clear = true;
        assert!(wanted(&st).is_empty());
        st.cfg.looks.clear = false;
        assert_eq!(wanted(&st), before);
        // The icons of Windows come back when the bar goes.
        assert!(crate::app::body(include_str!("app.rs"), "fn leave(").contains("desktop_icons(true, false)"));
    }

    #[test]
    fn on_a_screen_too_low_the_last_ones_are_left_out() {
        let v = share(wanted(&busy(9)), 400.0);
        assert_eq!(v.iter().map(|c| c.0.kind()).collect::<Vec<_>>(), [Kind::Todo]);
        let v = share(wanted(&busy(9)), 480.0);
        assert_eq!(v.iter().map(|c| c.0.kind()).collect::<Vec<_>>(), [Kind::Planet, Kind::Todo]);
        assert!(share(wanted(&busy(9)), 60.0).is_empty());
    }

    #[test]
    fn what_did_not_change_is_not_touched_and_no_window_is_made_twice() {
        let says = planet(1, 2, Of::Blocks, true);
        let at = (100, 50, 340, 250);
        assert_eq!(step(None, &says, at, false), Step::Make);
        assert_eq!(step(Some((&says, at)), &says, at, false), Step::Keep);
        assert_eq!(step(Some((&says, at)), &says, (100, 80, 340, 250), false), Step::Move);
        assert_eq!(step(Some((&says, at)), &planet(2, 2, Of::Blocks, true), at, false), Step::Paint);
        assert_eq!(step(Some((&says, at)), &says, (100, 50, 340, 300), false), Step::Paint);
        assert_eq!(step(Some((&says, at)), &says, at, true), Step::Paint, "another colour or size, or the graphics card was lost");
    }

    #[test]
    fn they_are_looked_at_whenever_the_desktop_may_have_been_raised() {
        let app = include_str!("app.rs");
        for arm in ["Msg::Windows(wins::Change::List) => {", "Msg::Windows(wins::Change::Foreground) => {", "Ev::Explorer => {"] {
            let from = app.find(arm).unwrap();
            assert!(app[from..].lines().take(12).any(|l| l.contains("self.desk_looks();")), "{arm}");
        }
        assert!(app.contains("Tick::Desk | Tick::DeskLate => self.pins_order(),"));
        // New screens do not throw the windows away: they are painted again where they belong.
        assert!(!crate::app::body(include_str!("looks.rs"), "pub fn looks_close(").contains("pins = "));
        assert!(crate::app::body(app, "pub fn start_over(").contains("self.pins_stale();"));
    }

    /// The whole right side over a dark, a light and a busy desktop. With SMOOTH_PICTURES set it is saved.
    #[test]
    fn the_desktop_can_be_looked_at() {
        crate::render::tests::drawing(|gfx| {
            let out = std::env::var("SMOOTH_PICTURES").ok().filter(|v| !v.is_empty());
            for screen in SCREENS {
                let (w, h, dpi) = screen;
                for (ground, todos) in [("dark", 3), ("light", 9), ("busy", 1)] {
                    let mut st = busy(todos);
                    st.cfg.bar.pill_top = true;
                    let (v, scale) = laid(&st, screen);
                    let f = cards::forecast(&st).unwrap();
                    let accent = st.pal.accent;
                    let maps = looks::planet(looks::grown(1, 4), cards::AROUND, cards::MAP);
                    let wide = (cards::AROUND + cards::MAP) as u32;
                    let (land, lights) = (Bitmap::new(wide, cards::MAP as u32, maps.ground), Bitmap::new(wide, cards::MAP as u32, maps.lights));
                    let shot = gfx
                        .offscreen(w as u32, h as u32, scale, |p| {
                            let a = p.area();
                            backdrop(p, ground);
                            for (says, at) in &v {
                                let r = rect(at.0 as f32 / scale, at.1 as f32 / scale, at.2 as f32 / scale, at.3 as f32 / scale);
                                p.inner(r, |p| match says {
                                    Says::Planet(g, _) => {
                                        cards::space(p);
                                        cards::globe_still(p, GLOBE, g.done, g.total, &land, &lights);
                                        planet_words(p, *g);
                                    }
                                    Says::Todo(rows, more, count, _) => todo_card(p, rows, *more, *count, accent),
                                    Says::Weather(..) => {
                                        cards::weather_ground(p);
                                        cards::weather_small(p, &f, accent);
                                    }
                                });
                            }
                            // Where the pill and the dock are.
                            p.fill(rect(a.w / 2.0 - 130.0, 8.0, 260.0, 48.0), 24.0, Color::BLACK.alpha(0.75));
                            p.fill(rect(a.w * 0.18, a.h - 64.0, a.w * 0.64, 56.0), 20.0, Color::BLACK.alpha(0.75));
                        })
                        .unwrap();
                    assert!(shot.chunks(4).any(|c| c[1] > 0));
                    if let Some(out) = &out {
                        let file = format!("{out}/desk {w}x{h} at {}, {ground}.png", (dpi * 100.0) as u32);
                        smooth_platform::image::save_png(file.as_ref(), &smooth_platform::image::Pixels { w: w as u32, h: h as u32, bgra: shot }).unwrap();
                    }
                }
            }
        });
    }
    fn backdrop(p: &mut Painter, ground: &str) {
        use smooth_core::color::rgb;
        let a = p.area();
        match ground {
            "dark" => p.fill_gradient(a, 0.0, &[(0.0, rgb(0x06231a)), (1.0, rgb(0x020807))], false),
            "light" => p.fill_gradient(a, 0.0, &[(0.0, rgb(0xf2f4f6)), (1.0, rgb(0xc9d3dc))], false),
            _ => {
                p.fill(a, 0.0, rgb(0x35507a));
                for i in 0..240u32 {
                    let (x, y) = ((i * 197 % 1000) as f32 / 1000.0 * a.w, (i * 389 % 997) as f32 / 997.0 * a.h);
                    p.circle(x, y, 12.0 + (i % 7) as f32 * 9.0, rgb([0xe8a13c, 0xd8486b, 0x3fb38a, 0xf4e7c5][(i % 4) as usize]).alpha(0.75));
                }
            }
        }
    }
}
