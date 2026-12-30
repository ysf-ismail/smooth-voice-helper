//! The messages in the pill: whose turn it is, whether it can be seen, and which one a click was meant for.
//!
//! The way of one: `App::say` and `App::toast` put it into the row (`smooth_core::line`). Before every painting
//! `next_message` makes the first one the message of the pill (`State::toast`), and after it `message_painted` finds out
//! whether it can really be seen. Only then its time runs. A click on it takes it out of the row.
use crate::app::App;
use crate::hear::too_soon;
use crate::overlay::{Overlay, Slot};
use crate::state::*;
use crate::views::topic;
use smooth_core::config::Island;
use smooth_core::line::{Kind, Line};
use std::time::{Duration, Instant};

/// What a click on the pill would answer: the message of that number, or that reminder.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Told {
    Said(u64),
    Due(u64),
}

#[derive(Default)]
pub struct Row {
    pub line: Line<Message>,
    /// What a click would answer, as it is on the screen, and since when.
    painted: Option<Told>,
    since: Option<Instant>,
    /// The last message that was there before the screenshot on offer.
    before: u64,
}
impl Row {
    fn paint(&mut self, told: Option<Told>, now: Instant) {
        if self.painted != told {
            (self.painted, self.since) = (told, Some(now));
        }
    }
    /// Whether a click was meant for what is there: not if it has only just come, and not if it is another one by now that
    /// nobody has painted yet.
    fn meant(&self, told: Option<Told>, now: Instant) -> bool {
        self.painted == told && !too_soon(self.since, now)
    }
    /// A screenshot is on offer until then. It goes before the messages there are, but not before an answer that stays longer.
    pub fn shot(&mut self, until: Instant) {
        self.before = self.line.outlasts(until, Instant::now()).map_or(self.line.last(), |id| id - 1);
    }
}
/// How long the pill has a message, at least. `shot`: until when a screenshot is there, and which message was the last one
/// before it. Everything waits for that, except the answer to something he has done since.
fn turn(kind: Kind, id: u64, end: Instant, shot: Option<(Instant, u64)>) -> Option<Instant> {
    match shot {
        None => Some(end),
        // Of the two the pill shows what stays longer.
        Some((until, before)) if kind.answers() && id > before => Some(end.max(until + Duration::from_millis(1))),
        Some(_) => None,
    }
}

impl State {
    pub fn told(&self) -> Option<Told> {
        // The card lies over the pill: what comes in then waits, and its time does not run.
        if self.cfg.bar.island && self.swollen.is_some() {
            return None;
        }
        match self.pill() {
            Pill::Toast => self.toast.as_ref().map(|t| Told::Said(t.no)),
            Pill::Due => self.due.first().map(|id| Told::Due(*id)),
            _ => None,
        }
    }
    /// What it was about is over, so nobody has to hear of it any more.
    fn settled(&self, to: &To) -> bool {
        match to {
            To::Undo(id) => !self.reminders.iter().any(|r| r.id == *id),
            To::Work(id) => !self.work.iter().any(|j| j.id == *id && !j.seen),
            // He is there, or none of them is as it was said.
            To::Chats(ids, done) => self.in_claude() || !self.chats.iter().any(|c| ids.contains(&c.id) && smooth_core::claude::still(c, *done)),
            _ => false,
        }
    }
}

impl App {
    /// The first of the row is the message in the pill, unless something goes before it.
    pub fn next_message(&mut self) {
        if self.row.line.is_empty() && self.st.toast.is_none() {
            return;
        }
        let (now, quiet, rings) = (Instant::now(), self.quiet(), self.rings());
        let (st, row) = (&self.st, &mut self.row);
        row.line.without(|s| st.settled(&s.what.to));
        let shot = st.shot.map(|s| (s.until, row.before)).filter(|s| s.0 > now);
        // While an alarm rings the pill is where it is ended.
        let next = row.line.now(now, quiet).filter(|_| !rings).and_then(|(s, end)| {
            let until = turn(s.kind, s.id, end, shot)?;
            Some(Toast { no: s.id, note: s.what.note.clone(), until, to: s.what.to.clone() })
        });
        if next.as_ref().map(|t| t.no) != self.st.toast.as_ref().map(|t| t.no) {
            self.dirty |= topic::PILL | topic::NOTES;
            // "Click to undo" was about the one before.
            if matches!(self.hover, Some((_, Slot::Bar(Island::Pill), _))) && self.shown.tip.take().is_some() {
                self.dirty |= topic::VIEW;
            }
        }
        self.st.toast = next;
    }
    /// The pill is on a screen, and no panel has grown out of it.
    pub fn pill_here(&self) -> bool {
        let here = |s: &Overlay| s.side.shows(Island::Pill) && s.surface(Slot::Bar(Island::Pill)).is_some_and(|p| p.what == What::Island(Island::Pill));
        self.screens.iter().any(here)
    }
    /// After every painting: which message is on the screen now, and whether somebody could read it.
    pub fn message_painted(&mut self) {
        let (now, told) = (Instant::now(), self.st.told().filter(|_| self.pill_here()));
        self.row.paint(told, now);
        self.row.line.seen(matches!(told, Some(Told::Said(_))) && !self.locked && self.visible && !self.game, now);
    }
    /// The pointer has come to the pill, or has left it. A message stays while it is pointed at.
    pub fn pill_pointed(&mut self, on: bool) {
        self.row.line.pointed(on, Instant::now());
        if let (Some(t), Some(until)) = (&mut self.st.toast, self.row.line.until()) {
            t.until = t.until.max(until);
        }
        self.runs_out();
    }

    /// What a click on the pill would answer, as it is on the screen.
    pub fn on_show(&self) -> Option<Told> {
        self.row.painted
    }
    /// Whether a click on the pill was meant for what is there now.
    pub fn meant(&self) -> bool {
        self.row.meant(self.st.told(), Instant::now())
    }
    /// The message in the pill was clicked, so it leaves the row. What the click does is still to come.
    pub fn answered(&mut self) {
        if let Some(Told::Said(id)) = self.row.painted {
            self.row.line.gone(id);
            self.dirty |= topic::PILL | topic::NOTES;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::body;
    use smooth_core::claude::Chat;
    use smooth_core::remind::Reminder;
    use smooth_platform::notify::Note;
    use smooth_platform::util::SystemLook;
    const SIX: Duration = Duration::from_secs(6);

    fn state() -> State {
        State::new(Default::default(), SystemLook { dark: true, transparency: true, animations: true, h24: true, polish: false })
    }
    fn message(title: &str, to: To) -> Message {
        Message { note: Note { id: 0, app: String::new(), aumid: String::new(), title: title.into(), body: String::new(), at: 0, face: None, link: None }, to }
    }
    /// Before a painting: what `next_message` does, where nothing else is going on.
    fn first(st: &mut State, row: &mut Row, now: Instant) {
        st.toast = row.line.now(now, false).map(|(s, until)| Toast { no: s.id, note: s.what.note.clone(), until, to: s.what.to.clone() });
    }

    #[test]
    fn a_click_hits_the_message_that_is_on_the_screen() {
        let (mut st, mut row, zero) = (state(), Row::default(), Instant::now());
        let at = |ms| zero + Duration::from_millis(ms);
        let tell = |chat: &str| To::Tell(chat.into(), "the ferry leaves at nine".into());
        row.line.push(Kind::Offer, SIX, message("Nothing was sent", tell("Harbour")), zero);
        first(&mut st, &mut row, zero);
        row.paint(st.told(), zero);
        // It has only just come: whoever clicks now has not read it.
        assert!(!row.meant(st.told(), at(699)) && row.meant(st.told(), at(700)));
        // Another message comes, and nobody has painted it. The click is not for the old one any more, nor yet for the new one.
        row.line.push(Kind::Offer, SIX, message("Nothing was sent", tell("Kitchen")), at(2000));
        first(&mut st, &mut row, at(2000));
        assert!(!row.meant(st.told(), at(2000)));
        row.paint(st.told(), at(2010));
        assert!(!row.meant(st.told(), at(2700)) && row.meant(st.told(), at(2710)));
        assert_eq!((row.painted, st.toast.as_ref().map(|t| t.to.clone())), (Some(Told::Said(2)), Some(tell("Kitchen"))));
        // The same one painted again is no news.
        row.paint(st.told(), at(3000));
        assert!(row.meant(st.told(), at(3000)));
        // It is clicked, and the other one is back: a double click must not send that as well.
        row.line.gone(2);
        first(&mut st, &mut row, at(3000));
        row.paint(st.told(), at(3010));
        assert!(row.painted == Some(Told::Said(1)) && !row.meant(st.told(), at(3200)));
        // Nothing left, or something else in front of it: that is a change too.
        st.volume_until = Some(Instant::now() + SIX);
        assert!(st.told().is_none() && !row.meant(None, at(9000)));
    }
    #[test]
    fn a_reminder_is_guarded_as_well() {
        let (mut st, mut row, zero) = (state(), Row::default(), Instant::now());
        st.due = vec![4, 7];
        row.paint(st.told(), zero);
        assert_eq!(row.painted, Some(Told::Due(4)));
        assert!(row.meant(st.told(), zero + SIX));
        // The first one was clicked away: a click takes a reminder away for good, so the next one is not hit with it.
        st.due = vec![7];
        assert!(!row.meant(st.told(), zero + SIX));
    }
    /// Every way there is to press what is in the pill asks first, and only then something happens.
    #[test]
    fn every_way_to_click_asks_first() {
        let code = include_str!("input.rs");
        for head in ["fn release(&mut self", "fn press_focus(&mut self", "pub fn asked(&mut self"] {
            let way = body(code, head);
            let (asks, does) = (way.find("self.meant()").unwrap(), way.find("self.act(").unwrap());
            assert!(asks < does && way.contains("self.answered();"), "{head}");
        }
        let press = body(code, "fn press(&mut self");
        assert!(press.find("!self.meant()").unwrap() < press.find("self.grab = match").unwrap());
        // What was pressed is what has to be there when the button is let go.
        assert!(press.contains("said: self.on_show()") && body(code, "fn release(&mut self").contains("said != self.on_show()"));
    }
    #[test]
    fn a_screenshot_goes_first_and_the_answer_to_what_came_after_it() {
        let zero = Instant::now();
        let at = |s| zero + Duration::from_secs(s);
        assert_eq!(turn(Kind::Other, 3, at(6), None), Some(at(6)));
        for (kind, id) in [(Kind::Other, 3), (Kind::Other, 5), (Kind::Reminder, 5), (Kind::Mine, 3), (Kind::Offer, 4)] {
            assert_eq!(turn(kind, id, at(6), Some((at(7), 4))), None);
        }
        // It has to be there longer than the screenshot, or the pill would show that.
        assert!(turn(Kind::Mine, 5, at(6), Some((at(7), 4))).unwrap() > at(7));
        assert_eq!(turn(Kind::Offer, 5, at(9), Some((at(7), 4))), Some(at(9)));
        // "Screenshot saved" stays longer than the picture itself, and is not covered by it.
        let mut row = Row::default();
        row.line.push(Kind::Mine, SIX, message("Copied", To::Sender), Instant::now());
        row.shot(Instant::now() + SIX + SIX);
        assert_eq!(row.before, 1);
        row.line.push(Kind::Offer, SIX, message("Screenshot saved", To::File("a.png".into())), Instant::now());
        row.shot(Instant::now() + Duration::from_secs(1));
        assert_eq!(row.before, 1);
    }
    #[test]
    fn what_is_settled_is_not_told_any_more() {
        let mut st = state();
        st.reminders = vec![Reminder { id: 2, text: "Tea".into(), at: 0, ..Default::default() }];
        st.work = [(1, false), (2, true)].map(|(id, seen)| Job { id, said: String::new(), since: Instant::now(), step: String::new(), answer: Some(Ok(String::new())), seen }).into();
        for (to, over) in [(To::Undo(2), false), (To::Undo(3), true), (To::Work(1), false), (To::Work(2), true), (To::Work(3), true), (To::Sender, false), (To::Update, false)] {
            assert_eq!(st.settled(&to), over, "{to:?}");
        }
    }
    #[test]
    fn a_chat_that_waits_is_told_until_he_is_there() {
        let chat = |id: &str, state: &str| smooth_core::claude::read(&format!(r#"{{"id":"{id}","state":"{state}","title":"Trip {id}","updated":5}}"#)).unwrap();
        let (mut st, ids) = (state(), |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>());
        st.chats = vec![chat("a", "approval"), chat("b", "running"), chat("c", "done")];
        for (who, done, over) in [(&["a", "b"][..], false, false), (&["b"], false, true), (&["c"], false, true), (&["c"], true, false), (&["a"], true, true), (&["gone"], false, true)] {
            assert_eq!(st.settled(&To::Chats(ids(who), done)), over, "{who:?} {done}");
        }
        let win = |hwnd, exe: &str| smooth_platform::wins::Win { hwnd, title: "Claude".into(), aumid: String::new(), exe: exe.into(), pid: 1, minimized: false, monitor: 1 };
        st.wins = vec![win(7, r"C:\Apps\Claude.exe"), win(8, r"C:\Apps\notes.exe")];
        let waits = To::Chats(ids(&["a"]), false);
        for (active, over) in [(0, false), (8, false), (7, true)] {
            st.active = active;
            assert_eq!(st.settled(&waits), over, "{active}");
        }
        // One has its name below, several are a number and their names. A click leads to Claude.
        use crate::views::bar::chat_news;
        let words = |v: &[&Chat], done| chat_news(v, done);
        let (a, b) = (&st.chats[0], &st.chats[1]);
        assert_eq!(words(&[a], false), ("Claude waits".into(), "Trip a".into()));
        assert_eq!(words(&[a, b], false), ("2 chats wait".into(), "Trip a, Trip b".into()));
        assert_eq!((words(&[a], true).0, words(&[a, b], true).0), ("Finished".into(), "2 chats have finished".into()));
    }
    #[test]
    fn new_headphones_are_called_by_their_name() {
        use smooth_platform::audio::{Device, Sound};
        let sound = |device: &str, ids: &[&str]| {
            let one = |id: &&str| Device { id: id.to_string(), name: format!("The {id}"), headphones: id.starts_with("head") };
            Sound { device: device.into(), devices: ids.iter().map(one).collect(), ..Default::default() }
        };
        let mut st = state();
        assert_eq!(st.plugged_in(&sound("speakers", &["speakers", "headset"])), None, "the first look");
        st.sound = sound("speakers", &["speakers"]);
        assert_eq!(st.plugged_in(&sound("headset", &["headset", "speakers"])), Some("The headset"));
        // Another volume or another choice is not a new device.
        assert_eq!(st.plugged_in(&Sound { volume: 0.7, ..sound("", &["speakers"]) }), None);
        // One plug, two names for Windows: the one that is heard, else the headphones.
        assert_eq!(st.plugged_in(&sound("tv", &["headset", "tv", "speakers"])), Some("The tv"));
        assert_eq!(st.plugged_in(&sound("speakers", &["headset", "tv", "speakers"])), Some("The headset"));
    }
    /// It is over with the plug, and it is only told where it can be seen: not at the start, before there is a bar, either.
    #[test]
    fn a_low_battery_waits_until_he_can_see_it() {
        let power = body(include_str!("app.rs"), "fn power(&mut self)");
        let asks = power.find("plug::low(").unwrap();
        for way in ["if b.plugged {", "self.low.take()", "!self.visible", "self.locked", "self.game", "self.screens.iter().all("] {
            assert!(power.find(way).unwrap() < asks, "{way}");
        }
        assert!(asks < power.find("self.low = Some(").unwrap());
    }
    /// Before the first look nobody knows who was waiting already, and he is not told what he is looking at.
    #[test]
    fn claude_is_quiet_at_the_start_and_while_he_is_there() {
        let app = include_str!("app.rs");
        assert!(app.contains("let first = self.chats.replace(v).is_none();") && body(app, "fn chats(&mut self, first: bool)").contains("if !first {"));
        let says = body(app, "fn chat_news(&mut self");
        let asks = says.find("return;").unwrap();
        for way in ["self.quiet()", "st.in_claude()", "alerts.in_pill", "alerts.muted"] {
            assert!(says.find(way).unwrap() < asks, "{way}");
        }
        // The message of Windows about it is only left out while the chats are really looked at.
        assert!(body(app, "pub fn toast(&mut self").contains("claude && self.waiting(Tick::Claude) &&"));
    }
    /// The time of a message begins on the screen, and it stops wherever nobody can read it.
    #[test]
    fn it_is_asked_after_every_painting() {
        let (own, app) = (include_str!("row.rs"), include_str!("app.rs"));
        for way in ["!self.locked", "self.visible", "!self.game", "self.pill_here()"] {
            assert!(body(own, "pub fn message_painted(&mut self)").contains(way), "{way}");
        }
        let paint = body(app, "fn refresh(&mut self, dirty: u32)");
        assert!(paint.find("s.refresh(").unwrap() < paint.find("self.message_painted();").unwrap());
        // And only then it is known when somebody has to wake up for it.
        assert!(paint.find("self.message_painted();").unwrap() < paint.find("self.demand();").unwrap());
        assert!(body(app, "pub fn aside(&mut self)").contains("self.next_message();"));
        assert!(body(app, "pub fn runs_out(&mut self)").contains("self.row.line.until()"));
    }
}
