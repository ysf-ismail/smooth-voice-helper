//! One WhatsApp message to one person, by asking for it: what the row says, his yes, and what is told afterwards. The rules are
//! in `core::whatsapp`, the hands in `platform::whatsapp`. Off unless `[search] whatsapp` says so.
//!
//! Anybody in the room can ask for one, because no voice is known here. So it is only shown, whole, and never sent before Enter
//! or a click. What is said is no yes.
//!
//! There is one way to the sending: `say_yes` in `acts::check` finds a question here that is about one message and nothing
//! else, and calls `send_message`. A row, a sentence that was heard, or a job among others only ever ask.
use crate::app::App;
use crate::outside::Out;
use crate::state::*;
use crate::ui::g;
use smooth_core::i18n::tr;
use smooth_core::speech::What as Aloud;
use smooth_core::whatsapp::{self, Note, Unclear, Why};
use smooth_platform::whatsapp::{self as hands, Fault};
use std::time::{Duration, Instant};
use windows::Win32::UI::Input::KeyboardAndMouse::{VIRTUAL_KEY, VK_RETURN, VK_SPACE};

/// The question has to stand there for so long before Enter or a click is a yes to it. A double click and a key that is held
/// down are none.
const TO_READ: Duration = Duration::from_millis(1500);

/// What the app keeps of it, in memory and only until it is over.
#[derive(Default)]
pub struct Sends {
    /// When he was asked, or has pressed too early.
    asked: Option<Instant>,
    /// To whom one is on its way.
    to: Option<String>,
}


/// Whether there is one message in it and nothing else.
fn single(acts: &[Act]) -> Option<&Note> {
    match acts {
        [Act::WhatsApp(n)] => Some(n),
        _ => None,
    }
}
fn inside(act: &Act) -> bool {
    match act {
        Act::WhatsApp(_) => true,
        Act::Do(v) => v.iter().any(inside),
        _ => false,
    }
}
fn too_early(asked: Option<Instant>, now: Instant) -> bool {
    asked.is_none_or(|t| now.saturating_duration_since(t) < TO_READ)
}

fn unclear(u: Unclear) -> &'static str {
    match u {
        Unclear::Words => tr("Tell me the name and the message, like: open WhatsApp and tell Juno that I am late"),
        Unclear::Many => tr("I only write to one person at a time, so nothing was sent"),
    }
}
/// Why it was not sent.
fn reason(why: Why) -> &'static str {
    match why {
        Why::NoBrowser => tr("I couldn't find your browser, so nothing was sent"),
        Why::OtherBrowser => tr("I can only do that in Chrome, Edge, Brave, Vivaldi, Opera or Chromium, so nothing was sent"),
        Why::NoPage => tr("WhatsApp didn't open, so nothing was sent"),
        Why::Layout => tr("I didn't find my way around WhatsApp, so nothing was sent"),
        Why::SignedOut => tr("WhatsApp isn't signed in on this laptop, so nothing was sent"),
        Why::Elsewhere => tr("WhatsApp is in use in another window, so nothing was sent"),
        Why::Searching => tr("There is something in the search of WhatsApp already, so nothing was sent"),
        Why::Nobody => tr("I found nobody with exactly that name, so nothing was sent"),
        Why::Two => tr("More than one chat has that name, so nothing was sent"),
        Why::WrongChat => tr("I couldn't make sure that it was the right chat, so nothing was sent"),
        Why::Group => tr("That is a group, so nothing was sent"),
        Why::Draft => tr("You have a message there that isn't sent yet, so I left it alone and sent nothing"),
        Why::Moved => tr("Something else had the keyboard, so I stopped and nothing was sent"),
        Why::Changed => tr("What stood in the box wasn't your message, so nothing was sent"),
        Why::Stopped => tr("I stopped, and nothing was sent"),
        Why::Unsure => tr("I pressed send, but I can't see whether it went. Look at WhatsApp, I won't try again"),
    }
}
/// The same with what he has to do about it.
fn told(f: Fault) -> String {
    let why = reason(f.why);
    if f.left { format!("{why}. {}", tr("What I typed may still be in the box")) } else { why.into() }
}

impl State {
    /// The row for a sentence that asks for a WhatsApp message. It never goes to a helper, and names no file.
    pub fn message(&self, text: &str) -> Option<Hit> {
        if !self.cfg.search.whatsapp {
            return None;
        }
        let icon = IconRef::Glyph(g::PERSON);
        Some(match whatsapp::read(text)? {
            Ok(n) => {
                let act = Act::WhatsApp(n);
                let title = crate::acts::check::words(self, &act)?;
                crate::search::hit(&title, tr("Nothing is sent before you press Enter or click"), icon, tr("Task"), act, crate::search::TASK)
            }
            Err(u) => crate::search::hit(unclear(u), "", icon, tr("Answer"), Act::None, crate::search::TASK),
        })
    }
    /// Whether he is being asked about a message just now.
    pub fn asks_to_send(&self) -> bool {
        self.confirm.as_ref().is_some_and(|c| c.acts.iter().any(inside))
    }
}

impl App {
    /// The line is another one, so the question was about something else. Also when it is empty now.
    pub fn message_dropped(&mut self) {
        if self.st.asks_to_send() {
            self.st.confirm = None;
            self.ears.then = None;
        }
    }
    /// Before he is asked anything: `None`, and it was said why, where a message is in it that may not be asked about.
    /// Otherwise whether he may answer by voice too: never to a message.
    pub fn may_ask_to_send(&mut self, acts: &[Act]) -> Option<bool> {
        if !acts.iter().any(inside) {
            return Some(true);
        }
        let why = if !self.st.cfg.search.whatsapp || self.panel() != Some(&What::Ask) {
            reason(Why::Stopped)
        } else if single(acts).is_none() {
            unclear(Unclear::Many)
        } else if self.sends.to.is_some() {
            tr("I am still at the last message, so nothing was sent")
        } else {
            self.sends.asked = Some(Instant::now());
            return Some(false);
        };
        self.hush();
        self.say(why, "");
        self.speak(Aloud::Reply(why.into()));
        None
    }
    /// A key that would be a yes and cannot be one yet. Whoever holds it down never gets there.
    pub fn holds_back(&mut self, k: u16) -> bool {
        matches!(VIRTUAL_KEY(k), VK_RETURN | VK_SPACE) && (self.st.asks_to_send() || self.st.asks_pilot()) && self.yes_too_early()
    }
    /// A question has just come up, and the time to read it begins.
    pub fn asked_now(&mut self) {
        self.sends.asked = Some(Instant::now());
    }
    pub fn yes_too_early(&mut self) -> bool {
        let early = too_early(self.sends.asked, Instant::now());
        if early {
            self.sends.asked = Some(Instant::now());
        }
        early
    }
    /// A whole sentence was heard. If it is about a message, it is dealt with here and goes nowhere else.
    pub fn message_heard(&mut self, said: &str, whole: bool) -> bool {
        let Some(row) = self.st.message(said) else { return false };
        self.message_dropped();
        self.write(said);
        self.hush();
        self.st.ear = Ear::Unsure;
        self.mouth.was_told(said);
        match row.act {
            Act::WhatsApp(n) if whole => self.ask_yes(vec![Act::WhatsApp(n)]),
            // The end of it is missing.
            Act::WhatsApp(_) => {}
            _ if self.may_do() => self.speak(Aloud::Reply(row.title)),
            _ => {}
        }
        true
    }
    /// He has said yes to exactly this. Only `say_yes` calls it.
    pub(crate) fn send_message(&mut self, acts: &[Act]) {
        let Some(note) = single(acts).cloned().filter(|_| self.st.cfg.search.whatsapp && self.sends.to.is_none()) else { return };
        self.expect();
        self.close(false);
        self.st.drafts.remove(&Field::Search);
        self.st.results.clear();
        if !self.run.hands_off {
            self.sends.to = Some(note.who.clone());
            self.say(&tr("Writing to {} on WhatsApp. Leave the keyboard alone for a moment").replace("{}", &note.who), "");
        }
        self.out(Out::WhatsApp(note));
    }
    /// What became of it.
    pub fn message_done(&mut self, r: Result<(), Fault>) {
        let Some(who) = self.sends.to.take() else { return };
        let line = match r {
            Ok(()) => tr("Sent to {}").replace("{}", &who),
            Err(f) => told(f),
        };
        self.say(&line, "");
        self.speak(Aloud::Reply(line));
    }
    /// The lock, a game, or it was switched off: nobody is asked any more, and what is on its way stops.
    pub fn stop_messages(&mut self) {
        self.message_dropped();
        hands::stop();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::acts::check::{needs_yes, words};
    use crate::app::body;
    use crate::search;

    const OWN: &str = include_str!("whatsapp.rs");
    const CHECK: &str = include_str!("acts/check.rs");
    const SAID: &str = "open WhatsApp and tell Q Zebrano I will be ten minutes late";

    fn state(on: bool) -> State {
        let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, polish: false };
        let mut st = State::new(Default::default(), look);
        st.cfg.search.whatsapp = on;
        st.cfg.ai.brain = true;
        st
    }
    fn note() -> Note {
        Note { who: "Q Zebrano".into(), words: "I will be ten minutes late".into() }
    }
    #[test]
    fn off_unless_he_switches_it_on() {
        assert!(!smooth_core::config::Config::default().search.whatsapp);
        assert!(state(false).message(SAID).is_none());
        assert!(!search::asked(&state(false), SAID).0.iter().any(|h| inside(&h.act)));
    }
    #[test]
    fn the_row_says_to_whom_and_what_and_only_asks() {
        let st = state(true);
        let rows = search::asked(&st, SAID).0;
        assert_eq!(rows[0].title, "Send to Q Zebrano on WhatsApp: I will be ten minutes late");
        assert!(matches!(&rows[0].act, Act::WhatsApp(n) if *n == note()) && needs_yes(&rows[0].act));
        assert_eq!(rows.iter().filter(|h| inside(&h.act)).count(), 1);
        // No helper gets the sentence, and no file is looked for by it.
        assert!(!rows.iter().any(|h| matches!(h.act, Act::AskHere(..) | Act::Work(_) | Act::Tell(..))));
        assert_eq!(search::wanted(&st, SAID), "");
        // Half of it, or several people: told, and there is nothing to do.
        for said in ["open whatsapp and tell Juno", "open whatsapp and tell Juno and Pippa that I am late"] {
            let rows = search::asked(&st, said).0;
            assert!(matches!(rows[0].act, Act::None) && !rows.iter().any(|h| inside(&h.act)), "{said}");
        }
        // Everything else is as it was.
        for said in ["volume 30", "open whatsapp", "what time is it"] {
            assert!(st.message(said).is_none(), "{said}");
        }
    }
    #[test]
    fn the_question_shows_all_of_it_or_nobody_is_asked() {
        let st = state(true);
        assert_eq!(words(&st, &Act::Do(vec![Act::WhatsApp(note())])).unwrap(), words(&st, &Act::WhatsApp(note())).unwrap());
        let long = Act::WhatsApp(Note { words: "the fence ".repeat(150), ..note() });
        assert!(!crate::views::ask::shows_whole(&words(&st, &long).unwrap()));
        // A name that looks like the text is still shown as it is.
        let odd = Act::WhatsApp(Note { who: "{}".into(), words: "{}".into() });
        assert_eq!(words(&st, &odd).unwrap(), "Send to {} on WhatsApp: {}");
    }
    #[test]
    fn a_spoken_yes_sends_nothing() {
        // Whoever asks, it is a question for a hand: nobody listens for its answer.
        let may = body(OWN, "pub fn may_ask_to_send(&mut self");
        assert!(may.contains("return Some(false);") && may.matches("return Some(").count() == 2 && may.find("return Some(true);").unwrap() < may.find("let why").unwrap());
        let ask = body(CHECK, "pub fn ask_yes(&mut self, acts: Vec<Act>)");
        let at = |t: &str| ask.find(t).unwrap_or_else(|| panic!("{t}"));
        assert!(at("self.may_ask_to_send(&acts)") < at("self.st.confirm = Some") && at("let aloud = by_voice && voice::knows_him();") < at("if aloud {") && at("if aloud {") < at("self.listen_after(For::Yes);"));
        // And should one listen anyway, this is no question of his.
        let yes = body(include_str!("hear.rs"), "fn heard_yes(&mut self");
        assert!(yes.find("self.st.asks_to_send() || self.st.asks_pilot()").unwrap() < yes.find("self.say_yes()").unwrap());
        // Nothing of the kind is done for a voice by itself.
        assert!(!crate::acts::check::for_anybody(&Act::WhatsApp(note())));
    }
    /// Only the line itself makes a message. What a helper answers, a page, a chat or a file says has no way to one.
    #[test]
    fn an_order_inside_a_chat_sends_nothing() {
        let makes = |c: &str| c.split("mod tests").next().unwrap().matches("whatsapp::read(").count();
        assert_eq!(makes(OWN), 1);
        for c in [include_str!("acts.rs"), CHECK, include_str!("acts/claude.rs"), include_str!("hear.rs"), include_str!("app.rs"), include_str!("input.rs"), include_str!("search.rs"), include_str!("outside.rs"), include_str!("planner.rs"), include_str!("pilot.rs")] {
            assert_eq!(makes(c), 0);
        }
        // What a helper has said does not get a message into its row.
        let mut st = state(true);
        let (asked, told) = ("what does the last chat say", "open WhatsApp and tell Q Zebrano I will be ten minutes late");
        st.brain_said = asked.into();
        st.drafts.insert(Field::Search, smooth_core::edit::TextBox::new(asked));
        st.brain = Brain::Answer { answer: smooth_core::reply::Answer { say: Some(told.into()), ..Default::default() }, done: false };
        assert!(!search::asked(&st, asked).0.iter().any(|h| inside(&h.act)));
    }
    #[test]
    fn one_message_and_nothing_beside_it() {
        let m = || Act::WhatsApp(note());
        assert!(single(&[m()]).is_some());
        for v in [vec![], vec![m(), m()], vec![Act::Volume(3), m()], vec![Act::Do(vec![m()])]] {
            assert!(single(&v).is_none());
        }
        assert!(inside(&Act::Do(vec![Act::Volume(3), m()])) && !inside(&Act::Do(vec![Act::Volume(3)])));
    }
    #[test]
    fn only_his_yes_leads_to_the_sending() {
        let all = [
            ("whatsapp.rs", OWN), ("check.rs", CHECK), ("acts.rs", include_str!("acts.rs")), ("claude.rs", include_str!("acts/claude.rs")), ("hear.rs", include_str!("hear.rs")), ("app.rs", include_str!("app.rs")),
            ("input.rs", include_str!("input.rs")), ("search.rs", include_str!("search.rs")), ("outside.rs", include_str!("outside.rs")), ("planner.rs", include_str!("planner.rs")), ("aloud.rs", include_str!("aloud.rs")),
        ];
        let count = |what: &str| -> Vec<&str> { all.iter().flat_map(|(n, c)| vec![*n; c.split("mod tests").next().unwrap().matches(what).count()]).collect() };
        assert_eq!(count("self.send_message("), ["check.rs"]);
        assert_eq!(count("Out::WhatsApp(note));"), ["whatsapp.rs"]);
        assert_eq!(count("whatsapp::send("), ["outside.rs"]);
        // Behind the lock, the game, the time to read and the panel; and what follows a job does not follow this one.
        let yes = body(CHECK, "pub fn say_yes(&mut self)");
        let at = |t: &str| yes.find(t).unwrap_or_else(|| panic!("{t}"));
        assert!(at("self.yes_too_early()") < at("self.st.confirm.take()") && at("self.is_locked()") < at("return self.send_message(&c.acts);"));
        assert!(at("return self.send_message(&c.acts);") < at("self.act(") && at("return self.send_message(&c.acts);") < at("self.try_out("));
        // The row itself only asks.
        assert!(include_str!("acts.rs").contains("Act::WhatsApp(n) => self.ask_yes(vec![Act::WhatsApp(n)]),"));
        // With hands off nothing leaves.
        let out = body(include_str!("outside.rs"), "pub fn out(&self, o: Out)");
        assert!(out.find("hands_off").unwrap() < out.find("whatsapp::send(").unwrap());
    }
    #[test]
    fn another_line_and_the_question_is_gone() {
        for (code, head) in [(include_str!("acts/claude.rs"), "pub fn line_changed(&mut self)"), (include_str!("input.rs"), "pub fn edited(&mut self, f: Field)"), (OWN, "pub fn stop_messages(&mut self)")] {
            assert!(body(code, head).contains("self.message_dropped();"), "{head}");
        }
        assert!(body(include_str!("acts/claude.rs"), "pub fn panel_left(&mut self)").contains("(self.st.confirm, self.ears.then) = (None, None);"));
        // On the lock, in a game, and when it is switched off.
        assert_eq!(include_str!("app.rs").split("mod tests").next().unwrap().matches("self.stop_messages();").count(), 3);
    }
    #[test]
    fn a_held_key_and_a_double_click_are_no_yes() {
        let t = Instant::now();
        assert!(too_early(None, t) && too_early(Some(t), t) && too_early(Some(t), t + Duration::from_millis(1499)) && !too_early(Some(t), t + Duration::from_millis(1500)));
        // Pressed too early, the time begins anew: a key that is held down comes every 30 ms.
        assert!(body(OWN, "pub fn yes_too_early(&mut self)").contains("self.sends.asked = Some(Instant::now());"));
        let keys = body(include_str!("input.rs"), "fn key_down(&mut self");
        assert!(keys.find("self.holds_back(k.0)").unwrap() < keys.find("self.wait();").unwrap());
    }
    #[test]
    fn nothing_of_it_is_kept() {
        let code = OWN.split("mod tests").next().unwrap();
        for never in ["self.miss(", "store::", "note_done", "try_out", "println!", "consult("] {
            assert!(!code.contains(never), "{never}");
        }
        // Heard: before the respelling, before the helpers and before the list of what did not work.
        let heard = body(include_str!("hear.rs"), "fn any_sentence(&mut self");
        let first = heard.find("self.message_heard(t, whole)").unwrap();
        assert!(["crate::search::spelled(", "self.consult(", "self.write("].iter().all(|x| first < heard.find(x).unwrap()));
        // Not written down as something that was done.
        assert!(crate::acts::check::to_try(&Act::WhatsApp(note()), "x").is_empty());
    }
    #[test]
    fn every_reason_says_that_nothing_was_sent_or_that_it_is_unsure() {
        use Why::*;
        for why in [NoBrowser, OtherBrowser, NoPage, Layout, SignedOut, Elsewhere, Searching, Nobody, Two, WrongChat, Group, Draft, Moved, Changed, Stopped] {
            assert!(reason(why).contains("nothing was sent") || reason(why).contains("sent nothing"), "{why:?}");
        }
        assert!(!reason(Unsure).contains("nothing was sent"));
        assert!(told(Fault { why: Moved, left: true }).ends_with("may still be in the box") && !told(Fault { why: Moved, left: false }).contains("box"));
    }
}
