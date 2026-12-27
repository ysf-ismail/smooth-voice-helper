//! The messages of the pill stand in a row: one after the other, and none pushes another one out. The time of one runs only
//! while it can really be seen.
use std::collections::VecDeque;
use std::time::{Duration, Instant};

/// So many wait behind the first one.
const MOST: usize = 5;
/// So many that wait are a crowd. Then each is there for no longer than this.
const CROWD: usize = 3;
const SHORT: Duration = Duration::from_secs(4);
/// So long it stays after the pointer has left it, and so much longer in all, however often it is pointed at: a mouse that was
/// put down there must not stop the row.
const AFTER: Duration = Duration::from_millis(1500);
const HELD: Duration = Duration::from_secs(20);
/// An answer that nobody could see for so long is about something he has forgotten.
const OLD: Duration = Duration::from_secs(30);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// The answer to something he has just done. It comes at once.
    Mine,
    /// The same, and a click on it still does something: takes it back, shows the file.
    Offer,
    /// What he has to know whatever else goes on: a timer that has ended.
    Reminder,
    Other,
}
impl Kind {
    pub fn answers(self) -> bool {
        matches!(self, Kind::Mine | Kind::Offer)
    }
}

#[derive(Clone, Copy, Debug)]
enum Hand {
    Off,
    On,
    Left(Instant),
}

#[derive(Clone, Debug)]
pub struct Said<T> {
    /// Counts up, so of two the later one has the higher number.
    pub id: u64,
    pub kind: Kind,
    pub what: T,
    at: Instant,
    /// How long it is to be seen, and how long it was until `since`.
    time: Duration,
    seen: Duration,
    /// Since when it is on the screen, if it is.
    since: Option<Instant>,
    hand: Hand,
}
impl<T> Said<T> {
    fn rest(&self, crowd: bool) -> Duration {
        // Nobody is hurried with something he can still click on.
        let time = if crowd && !self.kind.answers() { self.time.min(SHORT) } else { self.time };
        time.saturating_sub(self.seen)
    }
    fn until(&self, crowd: bool) -> Option<Instant> {
        let end = self.since? + self.rest(crowd);
        let last = end + HELD;
        Some(match self.hand {
            Hand::Off => end,
            Hand::On => last,
            Hand::Left(at) => end.max(at + AFTER).min(last),
        })
    }
    fn stop(&mut self, now: Instant) {
        if let Some(t) = self.since.take() {
            self.seen += now.saturating_duration_since(t);
            self.hand = Hand::Off;
        }
    }
}

/// The first one is the one in the pill.
pub struct Line<T> {
    v: VecDeque<Said<T>>,
    /// The number that was given last.
    count: u64,
}
impl<T> Default for Line<T> {
    fn default() -> Self {
        Line { v: VecDeque::new(), count: 0 }
    }
}
impl<T> Line<T> {
    pub fn is_empty(&self) -> bool {
        self.v.is_empty()
    }
    /// The number of the last one that was said, whether it is still there or not.
    pub fn last(&self) -> u64 {
        self.count
    }
    /// One more to be seen for that long. Its number.
    pub fn push(&mut self, kind: Kind, time: Duration, what: T, now: Instant) -> u64 {
        self.count += 1;
        let place = match kind {
            Kind::Mine | Kind::Offer => {
                // A newer answer takes the place of an older one. What a click still does something with goes on afterwards.
                self.v.retain(|s| s.kind != Kind::Mine);
                if let Some(s) = self.v.front_mut() {
                    s.stop(now);
                }
                0
            }
            Kind::Reminder => self.v.iter().position(|s| s.kind == Kind::Other && s.since.is_none()).unwrap_or(self.v.len()),
            Kind::Other => self.v.len(),
        };
        self.v.insert(place, Said { id: self.count, kind, what, at: now, time, seen: Duration::ZERO, since: None, hand: Hand::Off });
        while self.v.len() > MOST + 1 {
            let Some(i) = self.least() else { break };
            self.v.remove(i);
        }
        self.count
    }
    /// The one that falls out when there are too many: the oldest that nobody has seen. Never one he has to know of, nor the
    /// one he is reading.
    fn least(&self) -> Option<usize> {
        let oldest = |f: &dyn Fn(&Said<T>) -> bool| self.v.iter().enumerate().filter(|(_, s)| s.since.is_none() && f(s)).min_by_key(|(_, s)| s.id).map(|(i, _)| i);
        oldest(&|s| s.kind == Kind::Other && s.seen.is_zero()).or_else(|| oldest(&|s| s.kind == Kind::Other)).or_else(|| oldest(&|s| s.kind == Kind::Offer && s.id != self.count))
    }
    fn crowd(&self) -> bool {
        self.v.len() > CROWD
    }
    /// Whose turn it is, and when it goes if nothing comes in between. `quiet`: he does not want to be disturbed, so only what
    /// he has to know waits any longer.
    pub fn now(&mut self, now: Instant, quiet: bool) -> Option<(&Said<T>, Instant)> {
        while self.v.front().is_some_and(|s| s.until(self.crowd()).map_or(s.rest(self.crowd()).is_zero(), |t| t <= now)) {
            self.v.pop_front();
        }
        self.v.retain(|s| s.since.is_some() || !(quiet && s.kind == Kind::Other) && !(s.kind.answers() && now.saturating_duration_since(s.at) > OLD));
        let end = self.end(now)?;
        self.v.front().map(|s| (s, end))
    }
    fn end(&self, now: Instant) -> Option<Instant> {
        let s = self.v.front()?;
        Some(s.until(self.crowd()).unwrap_or(now + s.rest(self.crowd())))
    }
    /// When the first one has to go. `None` while its time stands still: nothing has to wake up for it then.
    pub fn until(&self) -> Option<Instant> {
        self.v.front()?.until(self.crowd())
    }
    /// The number of the first one, if it is an answer that stays longer than this.
    pub fn outlasts(&self, until: Instant, now: Instant) -> Option<u64> {
        let s = self.v.front()?;
        (s.kind.answers() && self.end(now)? > until).then_some(s.id)
    }
    /// Whether the first one is really on the screen, as it was painted just now.
    pub fn seen(&mut self, on: bool, now: Instant) {
        let Some(s) = self.v.front_mut() else { return };
        if !on {
            s.stop(now);
        } else if s.since.is_none() {
            s.since = Some(now);
        }
    }
    /// The pointer has come to the pill, or has left it.
    pub fn pointed(&mut self, on: bool, now: Instant) {
        let Some(s) = self.v.front_mut().filter(|s| s.since.is_some()) else { return };
        s.hand = match s.hand {
            _ if on => Hand::On,
            Hand::On => Hand::Left(now),
            h => h,
        };
    }
    /// This one and no other goes. Whether it was there.
    pub fn gone(&mut self, id: u64) -> bool {
        let n = self.v.len();
        self.v.retain(|s| s.id != id);
        self.v.len() < n
    }
    /// The first one like this.
    pub fn find(&self, f: impl Fn(&Said<T>) -> bool) -> Option<&Said<T>> {
        self.v.iter().find(|s| f(s))
    }
    /// All of these go, also the one he is reading.
    pub fn without(&mut self, f: impl Fn(&Said<T>) -> bool) {
        self.v.retain(|s| !f(s));
    }
    /// Only these go on waiting. The one he is reading stays for its time.
    pub fn only(&mut self, f: impl Fn(&Said<T>) -> bool) {
        self.v.retain(|s| s.since.is_some() || f(s));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use Kind::*;
    const SIX: Duration = Duration::from_secs(6);

    struct Pill {
        line: Line<&'static str>,
        zero: Instant,
    }
    impl Pill {
        fn new() -> Pill {
            Pill { line: Line::default(), zero: Instant::now() }
        }
        fn at(&self, ms: u64) -> Instant {
            self.zero + Duration::from_millis(ms)
        }
        fn say(&mut self, ms: u64, kind: Kind, what: &'static str) -> u64 {
            let now = self.at(ms);
            self.line.push(kind, SIX, what, now)
        }
        /// What is painted at that moment, where everything can be seen.
        fn shows(&mut self, ms: u64) -> &'static str {
            let now = self.at(ms);
            let what = self.line.now(now, false).map_or("", |s| s.0.what);
            self.line.seen(true, now);
            what
        }
        fn hidden(&mut self, ms: u64) {
            let now = self.at(ms);
            self.line.seen(false, now);
        }
        fn all(&self) -> Vec<&'static str> {
            self.line.v.iter().map(|s| s.what).collect()
        }
    }

    #[test]
    fn one_after_the_other() {
        let mut p = Pill::new();
        for (ms, what) in [(0, "a"), (100, "b"), (200, "c")] {
            p.say(ms, Other, what);
        }
        assert_eq!((p.shows(300), p.shows(6299), p.shows(6300)), ("a", "a", "b"));
        assert_eq!((p.shows(12_299), p.shows(12_300), p.shows(18_300)), ("b", "c", ""));
        assert!(p.line.is_empty() && p.line.until().is_none() && p.line.last() == 3);
        // The first one is awaited to the moment, so nobody has to look now and then.
        p.say(20_000, Other, "d");
        assert_eq!((p.line.until(), p.shows(20_010), p.line.until()), (None, "d", Some(p.at(26_010))));
    }
    #[test]
    fn an_answer_comes_at_once_and_the_other_goes_on() {
        let mut p = Pill::new();
        p.say(0, Other, "post");
        p.say(0, Other, "more post");
        assert_eq!(p.shows(0), "post");
        p.say(2000, Mine, "louder");
        assert_eq!((p.shows(2000), p.shows(7999), p.shows(8000)), ("louder", "louder", "post"));
        // It was there for two of its six seconds.
        assert_eq!((p.shows(11_999), p.shows(12_000)), ("post", "more post"));
        // A second answer takes the place of the first. One that can still be clicked waits for it.
        let mut p = Pill::new();
        p.say(0, Offer, "undo");
        assert_eq!(p.shows(0), "undo");
        p.say(1000, Mine, "40 %");
        assert_eq!(p.shows(1000), "40 %");
        p.say(2000, Mine, "50 %");
        assert_eq!((p.shows(2000), p.all()), ("50 %", vec!["50 %", "undo"]));
        assert_eq!((p.shows(8000), p.shows(12_999), p.shows(13_000)), ("undo", "undo", ""));
    }
    #[test]
    fn no_more_than_five_wait() {
        let mut p = Pill::new();
        p.say(0, Other, "a");
        p.shows(0);
        for what in ["b", "c", "d", "e", "f"] {
            p.say(10, Other, what);
        }
        assert_eq!(p.all().len(), 6);
        p.say(20, Other, "g");
        assert_eq!(p.all(), ["a", "c", "d", "e", "f", "g"], "the oldest that waits, and not the one he is reading");
        // Not the one that an answer has interrupted either.
        p.say(30, Mine, "mine");
        assert_eq!(p.all(), ["mine", "a", "d", "e", "f", "g"]);
        // A timer that has ended goes before the post and never falls out.
        for _ in 0..7 {
            p.say(40, Reminder, "timer");
            p.say(40, Other, "post");
        }
        assert_eq!(p.all(), ["mine", "timer", "timer", "timer", "timer", "timer", "timer", "timer"]);
        p.say(50, Mine, "yours");
        assert_eq!((p.all().len(), p.shows(50)), (8, "yours"));
    }
    #[test]
    fn a_reminder_is_never_lost_in_quiet_time() {
        let mut p = Pill::new();
        p.say(0, Other, "post");
        p.say(0, Reminder, "timer");
        p.say(0, Mine, "mine");
        let now = p.at(100);
        assert_eq!(p.line.now(now, true).map(|s| s.0.what), Some("mine"));
        assert_eq!(p.all(), ["mine", "timer"]);
        // Nor when it takes hours until it can be seen. The answer is about something long forgotten by then.
        let now = p.at(9_000_000);
        assert_eq!(p.line.now(now, true).map(|s| s.0.what), Some("timer"));
        // What he is reading when the quiet time begins stays.
        let mut p = Pill::new();
        p.say(0, Other, "post");
        p.shows(0);
        let now = p.at(100);
        assert_eq!(p.line.now(now, true).map(|s| s.0.what), Some("post"));
    }
    #[test]
    fn the_time_runs_only_while_it_is_seen() {
        let mut p = Pill::new();
        p.say(0, Other, "a");
        // A game, for two hours. Nothing has to wake up for it.
        p.hidden(0);
        assert_eq!((p.line.until(), p.shows(7_200_000), p.shows(7_202_000)), (None, "a", "a"));
        // Two seconds later a panel covers it.
        p.hidden(7_202_000);
        assert_eq!((p.shows(7_300_000), p.shows(7_303_999), p.shows(7_304_000)), ("a", "a", ""));
    }
    #[test]
    fn a_crowd_is_quicker() {
        let mut p = Pill::new();
        for what in ["a", "b", "c", "d"] {
            p.say(0, Other, what);
        }
        assert_eq!((p.shows(0), p.shows(3999), p.shows(4000)), ("a", "a", "b"));
        // Now only two wait.
        assert_eq!((p.shows(9999), p.shows(10_000)), ("b", "c"));
        // Nobody is hurried away from something he can click on.
        let mut p = Pill::new();
        p.say(0, Offer, "undo");
        for what in ["a", "b", "c"] {
            p.say(0, Other, what);
        }
        assert_eq!((p.shows(0), p.shows(5999), p.shows(6000)), ("undo", "undo", "a"));
    }
    #[test]
    fn with_the_pointer_on_it_it_stays() {
        let mut p = Pill::new();
        p.say(0, Other, "a");
        p.say(0, Other, "b");
        p.shows(0);
        let point = |p: &mut Pill, ms, on| {
            let now = p.at(ms);
            p.line.pointed(on, now)
        };
        point(&mut p, 5000, true);
        assert_eq!(p.shows(9000), "a");
        point(&mut p, 10_000, false);
        assert_eq!((p.shows(11_499), p.shows(11_500)), ("a", "b"));
        // A pointer that only passes by takes nothing away.
        point(&mut p, 11_600, true);
        point(&mut p, 11_700, false);
        assert_eq!((p.shows(17_499), p.shows(17_500)), ("b", ""));
        // However often it comes back, and also when the mouse was left there: this has an end.
        let mut p = Pill::new();
        p.say(0, Other, "a");
        p.shows(0);
        for i in 0..40 {
            point(&mut p, i * 1000, true);
            point(&mut p, i * 1000 + 900, false);
            assert_eq!(p.shows(i * 1000 + 950), if i < 26 { "a" } else { "" });
        }
        p.say(50_000, Other, "b");
        p.shows(50_000);
        point(&mut p, 50_100, true);
        assert_eq!((p.shows(75_999), p.shows(76_000)), ("b", ""));
    }
    #[test]
    fn what_is_over_leaves_the_row() {
        let mut p = Pill::new();
        for what in ["a", "b", "c", "b"] {
            p.say(0, Other, what);
        }
        p.shows(0);
        // It was dismissed in Windows. The one he is reading is not taken from under his eyes.
        p.line.only(|s| s.what == "c");
        assert_eq!(p.all(), ["a", "c"]);
        assert!(p.line.gone(1) && !p.line.gone(1) && !p.line.gone(2));
        assert_eq!(p.shows(100), "c");
        p.line.without(|s| s.what == "c");
        assert_eq!(p.shows(200), "");
    }
    #[test]
    fn an_answer_that_stays_longer_is_not_covered() {
        let mut p = Pill::new();
        let id = p.say(0, Offer, "file");
        assert_eq!((p.line.outlasts(p.at(5000), p.zero), p.line.outlasts(p.at(6000), p.zero)), (Some(id), None));
        let mut p = Pill::new();
        p.say(0, Other, "post");
        assert_eq!(p.line.outlasts(p.at(5000), p.zero), None);
    }
}
