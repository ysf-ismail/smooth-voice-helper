//! Reminders: kept on disk, told when their time comes and nothing is in the way, and only then marked as told.
//!
//! The way of one: `Act::Remind` writes it to the disk and then says so. When its time comes, `alarm` puts it into the pill
//! (`State::due`). Once it was really on the screen it is `told`, and does not sound again. A click takes it away for good.
use crate::app::{file, App, Tick};
use crate::outside::Out;
use crate::state::*;
use crate::views::topic;
use smooth_core::date::{Date, DAY};
use smooth_core::i18n::{capital, long_date, tr};
use smooth_core::remind::{self, Reminder};
use smooth_core::store;
use smooth_core::when::When;

/// How long an alarm sounds if nobody ends it, in milliseconds.
const RINGS: u64 = 60_000;
/// Whoever was to be woken so long ago is not woken any more, only told.
const TOO_LATE: i64 = 3600;
/// One that was told, but that nobody has clicked, is shown again so long after a restart.
const AGAIN: i64 = 12 * 3600;

/// What the bar is doing with the sound of them.
#[derive(Default)]
pub struct Bell {
    /// Which of them were heard already.
    heard: Vec<u64>,
    ringing: bool,
}
/// What may be in the way of telling somebody something.
#[derive(Clone, Copy, Default)]
pub struct Way {
    pub locked: bool,
    /// A game has the screen.
    pub game: bool,
    /// Something is full screen on every screen there is.
    pub covered: bool,
    /// He asked not to be disturbed for a while.
    pub focus: bool,
}
/// A timer that ended where nobody could see it: when that was, until it is told.
#[derive(Default)]
pub struct Missed(Option<i64>);
impl Missed {
    /// What ended in front of his eyes is not told twice.
    pub fn ended(&mut self, at: i64, unseen: bool) {
        if unseen {
            self.0 = Some(at);
        }
    }
    /// To be told now, and then never again.
    fn told(&mut self, unseen: bool) -> Option<i64> {
        self.0.take_if(|_| !unseen)
    }
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Sound {
    None,
    /// The one of the timer.
    Once,
    /// Until somebody ends it.
    Alarm,
}

/// Keeps a new one, and gives its number. It is on the disk before anybody hears that it is kept.
fn remember(v: &mut Vec<Reminder>, new: Reminder, save: impl FnOnce(&Vec<Reminder>) -> bool) -> Result<u64, &'static str> {
    if v.len() >= remind::MOST {
        return Err(tr("There are already 100 reminders"));
    }
    let id = v.iter().map(|r| r.id).max().unwrap_or(0) + 1;
    v.push(Reminder { id, told: false, ..new });
    if save(v) {
        Ok(id)
    } else {
        v.pop();
        Err(tr("It could not be saved"))
    }
}

impl State {
    /// The day and the time of something, in few words.
    pub fn day_and_time(&self, at: i64) -> String {
        let (d, today) = (Date::of(at), self.today());
        let day = if d == today {
            tr("Today").to_string()
        } else if d == today.add(1) {
            tr("Tomorrow").to_string()
        } else {
            capital(&long_date(d))
        };
        format!("{day} {}", self.clock(at.rem_euclid(DAY) / 60))
    }
    /// The one the pill shows, and how many more there are.
    pub fn first_due(&self) -> Option<(&Reminder, usize)> {
        let r = self.reminders.iter().find(|r| self.due.first() == Some(&r.id))?;
        Some((r, self.due.len() - 1))
    }
    /// Those whose time has come go into the pill, if nothing is in the way. What is to be heard now.
    fn call(&mut self, bell: &mut Bell, now: i64, way: Way) -> Sound {
        let mut sound = Sound::None;
        for id in remind::due(&self.reminders, now) {
            let Some(r) = self.reminders.iter().find(|r| r.id == id) else { continue };
            let wakes = r.wake && now - r.at <= TOO_LATE;
            // An alarm is heard on a locked laptop too, and nobody has to look for the way to end it: the pill comes out for
            // it over a film.
            if wakes && !way.game && !bell.heard.contains(&id) {
                bell.heard.push(id);
                sound = Sound::Alarm;
            }
            let free = !way.locked && !way.game && (wakes || !way.covered && !way.focus);
            if free && !self.due.contains(&id) {
                self.due.push(id);
                if !bell.heard.contains(&id) {
                    bell.heard.push(id);
                    if sound == Sound::None {
                        sound = Sound::Once;
                    }
                }
            }
        }
        self.sort_due();
        sound
    }
    fn sort_due(&mut self) {
        let at = |id: &u64| self.reminders.iter().find(|r| r.id == *id).map(|r| (r.at, r.id));
        let mut v: Vec<_> = self.due.iter().filter_map(at).collect();
        v.sort_unstable();
        self.due = v.into_iter().map(|r| r.1).collect();
    }
    /// The bar has just started. What was told and never clicked is shown once more, without a sound.
    fn call_again(&mut self, now: i64) {
        self.due = self.reminders.iter().filter(|r| r.told && r.at > now - AGAIN && r.at <= now).map(|r| r.id).collect();
        self.sort_due();
    }
    /// It is on the screen now. Whether that is new, and has to be written down.
    fn was_shown(&mut self) -> bool {
        let Some(id) = self.due.first() else { return false };
        self.reminders.iter_mut().find(|r| r.id == *id).is_some_and(|r| !std::mem::replace(&mut r.told, true))
    }
    /// This one and no other goes. Whether it was there.
    fn forget(&mut self, bell: &mut Bell, id: u64) -> bool {
        let n = self.reminders.len();
        self.reminders.retain(|r| r.id != id);
        self.due.retain(|d| *d != id);
        // Its number may be given again.
        bell.heard.retain(|d| *d != id);
        self.reminders.len() < n
    }
}

impl App {
    pub fn first_reminders(&mut self) {
        self.st.reminders = store::load(&file("reminders.json"));
        let now = smooth_platform::util::local_now();
        remind::tidy(&mut self.st.reminders, now);
        self.st.call_again(now);
        self.alarm();
    }
    /// On the disk, now. If that fails it is tried again with everything else.
    fn keep_reminders(&mut self) {
        if store::save(&file("reminders.json"), &self.st.reminders).is_err() {
            self.unsaved.reminders = true;
            self.after(Tick::Save, 30_000);
        }
    }
    pub fn remind(&mut self, text: String, when: When, wake: bool) {
        let now = smooth_platform::util::local_now();
        let Some(at) = when.at(now).filter(|t| *t > now) else { return self.say(tr("That time is over"), &text) };
        remind::tidy(&mut self.st.reminders, now);
        let new = Reminder { text: text.clone(), at, wake, ..Default::default() };
        match remember(&mut self.st.reminders, new, |v| store::save(&file("reminders.json"), v).is_ok()) {
            Ok(id) => {
                let mut below = self.st.day_and_time(at);
                if !text.is_empty() {
                    below = format!("{below} · {text}");
                }
                // Nobody wakes up from an alarm without a sound.
                if wake && (self.st.sound.muted || self.st.sound.volume <= 0.0) {
                    below = format!("{} · {below}", tr("The sound is off"));
                }
                self.say_and(if wake { tr("I will wake you") } else { tr("I will remind you") }, &below, To::Undo(id), 3);
                self.dirty |= topic::LISTS;
                self.alarm();
                self.speak(smooth_core::speech::What::Remind(when, wake));
            }
            Err(why) => self.say(why, &text),
        }
    }
    /// It was looked at, or it is not wanted any more.
    pub fn reminder_gone(&mut self, id: u64) {
        let undone = self.st.toast.as_ref().is_some_and(|t| t.to == To::Undo(id));
        self.end_ring();
        if self.st.forget(&mut self.bell, id) {
            self.keep_reminders();
            if undone {
                self.say(tr("Taken back"), "");
            }
        }
        self.dirty |= topic::LISTS | topic::PILL;
        self.alarm();
    }
    /// Has the time of one come? And when is the next one? Asked at its exact moment, once a minute, and whenever something
    /// is no longer in the way.
    pub fn alarm(&mut self) {
        self.cancel(Tick::Alarm);
        // First, because there may be a timer and no reminder at all.
        self.missed_timer();
        if self.st.reminders.is_empty() {
            return;
        }
        let now = smooth_platform::util::local_now();
        let way = Way {
            locked: self.locked,
            game: self.playing || self.game,
            covered: self.all_covered(),
            focus: self.st.timer.as_ref().is_some_and(|t| t.focus && t.paused.is_none()),
        };
        let before = self.st.due.clone();
        match self.st.call(&mut self.bell, now, way) {
            Sound::Alarm => {
                self.bell.ringing = true;
                self.out(Out::Ring(true));
                self.later(Tick::Ring, RINGS);
            }
            Sound::Once if !self.run.hands_off => crate::app::beep(),
            _ => {}
        }
        if self.st.due != before {
            self.dirty |= topic::PILL | topic::LISTS;
            if let Some((r, _)) = self.st.first_due() {
                let text = format!("{} {}", tr("Reminder"), r.text);
                crate::uia::announce(self, &text);
            }
        }
        // One that waits is looked for by whatever is in its way.
        if let Some(at) = self.st.reminders.iter().filter(|r| !r.told && r.at > now).map(|r| r.at).min() {
            self.later(Tick::Alarm, (at - now) as u64 * 1000 + 20);
        }
    }
    /// Something is full screen on every screen there is.
    fn all_covered(&self) -> bool {
        !self.screens.is_empty() && self.screens.iter().all(|s| self.covered.contains(&s.m.id))
    }
    /// Whether nobody could see a message now.
    pub fn unseen(&self) -> bool {
        self.locked || !self.visible || self.game || self.all_covered()
    }
    /// A timer ended where nobody could see it. It is told as soon as somebody can. When the laptop is unlocked the screen
    /// counts as dark for a moment longer, so this is asked again when it is on.
    pub fn missed_timer(&mut self) {
        let unseen = self.unseen();
        if let Some(at) = self.missed.told(unseen) {
            self.keep_timer();
            self.say_ended(at);
        }
    }
    /// The alarm falls silent. What it was about stays in the pill.
    pub fn end_ring(&mut self) {
        if std::mem::take(&mut self.bell.ringing) {
            self.cancel(Tick::Ring);
            self.out(Out::Ring(false));
            // The messages have waited for it.
            self.dirty |= topic::PILL;
        }
    }
    pub fn rings(&self) -> bool {
        self.bell.ringing
    }
    /// After every painting: if one of them really was on a screen that is on, it is told.
    pub fn reminder_painted(&mut self) {
        if self.st.pill() != Pill::Due || self.locked || !self.visible || self.game {
            return;
        }
        if self.pill_here() && self.st.was_shown() {
            self.keep_reminders();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use smooth_platform::util::SystemLook;
    const NOON: i64 = 20_000 * DAY + 12 * 3600;
    const FREE: Way = Way { locked: false, game: false, covered: false, focus: false };

    fn state(all: &[(u64, i64, bool)]) -> State {
        let mut st = State::new(Default::default(), SystemLook { dark: true, transparency: true, animations: true, h24: true, polish: false });
        st.now = NOON;
        st.reminders = all.iter().map(|(id, at, wake)| Reminder { id: *id, text: format!("Plant {id}"), at: *at, wake: *wake, told: false }).collect();
        st
    }
    fn new(at: i64) -> Reminder {
        Reminder { text: "Water the plants".into(), at, ..Default::default() }
    }

    #[test]
    fn a_reminder_is_on_disk_before_it_is_announced() {
        let path = std::env::temp_dir().join(format!("smooth-remind-{}.json", std::process::id()));
        let mut v = vec![];
        // The number is only there once it is written, and nothing can be announced without it.
        assert_eq!(remember(&mut v, new(NOON), |v| store::save(&path, v).is_ok()), Ok(1));
        assert_eq!(store::load::<Vec<Reminder>>(&path), v);
        assert_eq!(remember(&mut v, new(NOON + 60), |v| store::save(&path, v).is_ok()), Ok(2));
        assert_eq!(store::load::<Vec<Reminder>>(&path).len(), 2);
        // What cannot be saved is not kept, and nobody is told that it was.
        assert_eq!(remember(&mut v, new(NOON), |_| false), Err(tr("It could not be saved")));
        assert_eq!((v.len(), store::load::<Vec<Reminder>>(&path)), (2, v.clone()));
        while v.len() < remind::MOST {
            v.push(Reminder { id: v.len() as u64 + 1, ..new(NOON) });
        }
        assert_eq!(remember(&mut v, new(NOON), |_| panic!("nothing to save")), Err(tr("There are already 100 reminders")));
        let _ = std::fs::remove_file(&path);
        // And in the place where it is done: first the disk, then the word.
        let code = include_str!("remind.rs");
        let from = code.find("pub fn remind(").unwrap();
        let (save, said) = (code[from..].find("store::save(").unwrap(), code[from..].find("\"I will remind you\"").unwrap());
        assert!(save < said);
    }
    #[test]
    fn it_is_told_once_and_only_when_seen() {
        let (mut st, mut bell) = (state(&[(1, NOON, false), (2, NOON - 60, false)]), Bell::default());
        assert_eq!(st.call(&mut bell, NOON - 61, FREE), Sound::None);
        assert_eq!((st.call(&mut bell, NOON, FREE), &st.due), (Sound::Once, &vec![2, 1]));
        assert!(st.reminders.iter().all(|r| !r.told), "nobody has seen it");
        assert_eq!(st.call(&mut bell, NOON + 60, FREE), Sound::None, "once is enough");
        // Painted: the first is told, and that is new only once. The other one waits behind it.
        assert!(st.was_shown() && !st.was_shown());
        assert_eq!(st.reminders.iter().map(|r| r.told).collect::<Vec<_>>(), [false, true]);
        assert_eq!(st.first_due().map(|(r, more)| (r.id, more)), Some((2, 1)));
        // After a click the next one is there, without another sound.
        assert!(st.forget(&mut bell, 2));
        assert_eq!((st.call(&mut bell, NOON + 120, FREE), st.first_due().map(|r| r.0.id)), (Sound::None, Some(1)));
        assert!(st.was_shown());
        // The bar starts again: it was never clicked, so it is there again, in silence. Half a day later it is not.
        let mut bell = Bell::default();
        st.due.clear();
        st.call_again(NOON + 3600);
        assert_eq!((st.due.clone(), st.call(&mut bell, NOON + 3600, FREE)), (vec![1], Sound::None));
        assert!(!st.was_shown());
        st.call_again(NOON + AGAIN);
        assert!(st.due.is_empty());
        assert_eq!(st.reminders.len(), 1, "it is still in the list");
    }
    #[test]
    fn a_crash_before_it_was_seen_loses_nothing() {
        let (mut st, mut bell) = (state(&[(1, NOON, false)]), Bell::default());
        st.call(&mut bell, NOON, FREE);
        // It was in the pill, but on no screen. Two days later the bar starts.
        st.due.clear();
        st.call_again(NOON + 2 * DAY);
        assert!(st.due.is_empty());
        assert_eq!((st.call(&mut Bell::default(), NOON + 2 * DAY, FREE), st.due), (Sound::Once, vec![1]));
    }
    #[test]
    fn locked_or_in_a_game_it_waits() {
        for way in [Way { locked: true, ..FREE }, Way { game: true, ..FREE }, Way { covered: true, ..FREE }, Way { focus: true, ..FREE }] {
            let (mut st, mut bell) = (state(&[(1, NOON, false)]), Bell::default());
            assert_eq!((st.call(&mut bell, NOON, way), st.due.len()), (Sound::None, 0));
            assert!(!st.was_shown() && !st.reminders[0].told);
            // As soon as nothing is in the way it comes, with its sound.
            assert_eq!((st.call(&mut bell, NOON + 900, FREE), st.due.len()), (Sound::Once, 1));
        }
    }
    #[test]
    fn a_timer_that_ended_unseen_is_told_afterwards() {
        let mut m = Missed::default();
        // The laptop is locked, and stays so for a while. Then he is there: once, and with the time at which it ended.
        m.ended(NOON, true);
        assert_eq!((m.told(true), m.told(true), m.told(false), m.told(false)), (None, None, Some(NOON), None));
        // He saw it end.
        m.ended(NOON, false);
        assert_eq!((m.told(true), m.told(false)), (None, None));
        // It is written down when it ends, and asked for whenever something is no longer in the way: also without a
        // reminder, and when the screen is on again.
        let (own, app) = (include_str!("remind.rs"), include_str!("app.rs"));
        for way in ["self.locked", "!self.visible", "self.game", "self.all_covered()"] {
            assert!(crate::app::body(own, "pub fn unseen(&self)").contains(way), "{way}");
        }
        let alarm = crate::app::body(own, "pub fn alarm(&mut self)");
        assert!(alarm.find("self.missed_timer();").unwrap() < alarm.find("self.st.reminders.is_empty()").unwrap());
        let done = crate::app::body(app, "fn timer_done(&mut self)");
        assert!(done.contains("self.missed.ended(") && done.contains("if !unseen {\n            self.keep_timer();"));
        // Only then it goes from the disk.
        assert!(crate::app::body(own, "pub fn missed_timer(&mut self)").contains("self.keep_timer();"));
        assert!(crate::app::body(app, "fn look_around(&mut self)").contains("self.alarm();"));
        let on = &app[app.find("Ev::Visible(on) => {").unwrap()..app.find("Ev::Locked(on) => {").unwrap()];
        assert!(on.find("self.visible = on;").unwrap() < on.find("self.missed_timer();").unwrap());
    }
    #[test]
    fn an_alarm_rings_on_a_locked_laptop_and_never_in_a_game() {
        let (mut st, mut bell) = (state(&[(1, NOON, true)]), Bell::default());
        assert_eq!(st.call(&mut bell, NOON, Way { game: true, ..FREE }), Sound::None);
        assert_eq!((st.call(&mut bell, NOON, Way { locked: true, ..FREE }), st.due.len()), (Sound::Alarm, 0));
        assert_eq!((st.call(&mut bell, NOON + 60, FREE), st.due.len()), (Sound::None, 1), "it has rung already");
        // Over a film it is seen as well as heard.
        let (mut st, mut bell) = (state(&[(1, NOON, true)]), Bell::default());
        assert_eq!((st.call(&mut bell, NOON, Way { covered: true, focus: true, ..FREE }), st.due.len()), (Sound::Alarm, 1));
        // The laptop slept all morning.
        let (mut st, mut bell) = (state(&[(1, NOON, true)]), Bell::default());
        assert_eq!((st.call(&mut bell, NOON + 3 * 3600, FREE), st.due.len()), (Sound::Once, 1));
    }
    #[test]
    fn late_ones_say_when_it_was() {
        let mut st = state(&[(1, NOON - 86_400 - 1800, false)]);
        st.call(&mut Bell::default(), NOON, FREE);
        let r = st.first_due().unwrap().0;
        assert!(remind::late(r, NOON));
        let says = crate::views::bar::was_for(&st, r).unwrap();
        assert!(says.contains("11:30") && !says.contains(tr("Today")), "{says}");
        let r = Reminder { at: NOON - 600, ..r.clone() };
        assert!(crate::views::bar::was_for(&st, &r).unwrap().contains(&format!("{} 11:50", tr("Today"))));
        assert_eq!(crate::views::bar::was_for(&st, &Reminder { at: NOON - 60, ..r }), None, "that is on time");
        assert_eq!(st.day_and_time(NOON + DAY), format!("{} 12:00", tr("Tomorrow")));
    }
    #[test]
    fn undo_takes_exactly_one() {
        let (mut st, mut bell) = (state(&[(1, NOON, false), (2, NOON, false), (3, NOON, false)]), Bell::default());
        st.call(&mut bell, NOON, FREE);
        assert!(st.forget(&mut bell, 2) && !st.forget(&mut bell, 2) && !st.forget(&mut bell, 9));
        assert_eq!((st.reminders.iter().map(|r| r.id).collect::<Vec<_>>(), st.due), (vec![1, 3], vec![1, 3]));
        assert_eq!(bell.heard, [1, 3]);
    }
}
