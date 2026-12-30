//! The microphone of the Ask panel: when it is open, and what becomes of what was said.
//!
//! It is open only while the panel is on show, and closed by the first letter that is typed and by going to a row: what
//! somebody has chosen must not be exchanged by a cough. `demand` in `app` sees to the rest: the lock screen, another
//! panel, a game.
use crate::app::{App, Tick};
use crate::jobs::Msg;
use crate::outside::Out;
use crate::state::*;
use crate::views::topic;
use smooth_core::ask;
use smooth_core::brain::By;
use smooth_core::edit::TextBox;
use smooth_core::i18n::tr;
use smooth_core::speech::What as Aloud;
use smooth_core::who;
use smooth_platform::privacy::InUse;
use smooth_platform::voice::{self, Heard, Why};
use std::time::{Duration, Instant};

/// Long enough to press Esc when it has heard something else.
const SECOND_THOUGHT: u64 = 400;
/// The panel came by itself while somebody was typing: an Enter that comes this soon after its row was meant for his text.
/// Where the answer of Claude takes the place of "Thinking" it is the same: nobody has read it yet.
const HIS_OWN: Duration = Duration::from_millis(700);

/// What a listening without the wake word is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum For {
    Yes,
    FollowUp,
}

#[derive(Default)]
pub struct Ears {
    pub answering: Option<For>,
    /// The panel is opening by itself: no keyboard, and no listening.
    pub unasked: bool,
    /// Opened when nothing is said any more, so that it does not hear itself.
    pub then: Option<For>,
    /// Which listening is going on. What comes from an earlier one is ignored.
    pub turn: Option<u32>,
    /// What is about to open. Kept as it was decided: the rows may change until then.
    pub chosen: Option<Act>,
    /// As Windows tells it, this program included.
    pub in_use: InUse,
    /// Makes the bars differ from each other and from what they were.
    beat: u32,
    /// It may have been this instead, in the other language.
    other: Option<String>,
    /// Somebody said the wake word: the listening is going on already when the panel comes.
    pub(crate) woken: Option<u32>,
    /// The microphone is open for the wake word.
    pub(crate) watching: bool,
    /// This listening began with the wake word, and not with the hand.
    pub(crate) called: bool,
    /// The panel came by the wake word and nothing was said yet, so the keyboard still belongs to whatever had it.
    pub meek: bool,
    /// What was put on the line as if it had been typed.
    written: String,
    /// The panel that opens next listens, whoever else has the microphone.
    pub insist: bool,
    /// Since when the row is there that Enter would do, if it came by itself: with the wake word, or as the answer of Claude.
    pub since: Option<Instant>,
}
pub fn too_soon(since: Option<Instant>, now: Instant) -> bool {
    since.is_some_and(|t| now.saturating_duration_since(t) < HIS_OWN)
}
/// A question that waits for his yes may switch the laptop off: he gets this much longer to read it before Enter is his yes.
const TO_READ: Duration = Duration::from_millis(800);
fn seen_at(now: Instant, asks: bool) -> Instant {
    if asks { now.checked_sub(TO_READ).unwrap_or(now) } else { now }
}
/// The same after a key that has changed the line. What he types is his own, so Enter means it at once. Only where the panel came
/// by its name he may still be writing his text elsewhere, and all of that lands here: then Enter counts when he has paused.
fn typed(called: bool, since: Option<Instant>, now: Instant) -> Option<Instant> {
    (called && too_soon(since, now)).then_some(now)
}

/// The one gate for everything that is an answer to a question of ours: a yes, a "go on", what he chooses. By voice it counts only
/// if the voice was compared and is his, and if it was heard clearly, however the microphone was opened. All the rest waits for
/// Enter or a click, which do not come through here. An order that he gives by himself is another matter: see `his`.
pub(crate) fn answers(voice: Option<bool>, whole: bool) -> bool {
    whole && voice == Some(true)
}
fn his(by: By, voice: Option<bool>, learned: impl Fn() -> bool) -> bool {
    match (by, voice) {
        (_, Some(his)) => his,
        (By::Hand, None) => true,
        (By::Name, None) => !learned(),
    }
}
/// Whether the panel gets the keyboard for this. The first words come before anybody knows whose they are, and somebody may be
/// typing elsewhere. So where his voice was learned, a panel that came by its name waits for the whole sentence: that is only
/// told if it was his, or if he has called and it is not sure who went on (then the row waits for Enter or a click).
fn takes_keyboard(h: &Heard, called: bool, learned: impl Fn() -> bool) -> bool {
    match h {
        Heard::Said(..) => true,
        Heard::Words(_) | Heard::Missed => !called || !learned(),
        _ => false,
    }
}
/// Whether the panel goes when the listening is over: never one that a hand has opened or touched. One that came by its name
/// goes if somebody else was speaking and if nothing was said. And if it is still `meek`, for then no key would reach it, and
/// nobody has found out whose words are in it.
fn leaves(why: Why, called: bool, meek: bool, empty: bool) -> bool {
    called && (why == Why::Other || meek || empty && matches!(why, Why::Quiet | Why::Time))
}

/// For checks: a sound file that is listened to in place of the microphone.
fn recording() -> Option<String> {
    std::env::var("SMOOTH_SAY").ok().filter(|f| !f.is_empty())
}

impl App {
    /// Whether it is this bar that has the microphone. Python belongs to others as well: it is ours only while our helper
    /// can be running.
    pub(crate) fn own(&self, path: &str) -> bool {
        let ours = self.ears.watching || self.ears.turn.is_some() || self.waiting(Tick::Mic);
        std::env::current_exe().is_ok_and(|e| e.to_string_lossy().eq_ignore_ascii_case(path)) || ours && voice::listener().is_some_and(|l| l.eq_ignore_ascii_case(path))
    }
    /// The panel has just come. While somebody is on the phone, it waits for the button.
    pub fn listen_at_once(&mut self) {
        self.st.ear = Ear::Off;
        self.ears.written.clear();
        self.ears.since = None;
        self.st.by = if self.ears.woken.is_some() { By::Name } else { By::Hand };
        let insist = std::mem::take(&mut self.ears.insist);
        if self.ears.unasked {
            return;
        }
        if let Some(turn) = self.ears.woken.take() {
            self.begins_by_name(turn);
        } else if insist || self.nobody_talks() && !self.st.unread_answer() {
            // Whoever comes to read an answer has not come to talk.
            self.listen();
        }
    }
    /// Whether Enter was meant for something else: see `HIS_OWN`.
    pub fn too_soon(&self) -> bool {
        too_soon(self.ears.since, seen_at(Instant::now(), self.st.confirm.is_some()))
    }
    /// A key has changed the line: see `typed`.
    pub fn types(&mut self) {
        self.ears.since = typed(self.ears.called, self.ears.since, Instant::now());
    }
    pub fn nobody_talks(&self) -> bool {
        self.ears.in_use.microphone.iter().all(|p| self.own(p))
    }
    /// The one place where a listening begins that was asked for with the wake word. `called` stays until a hand is in it.
    fn begins_by_name(&mut self, turn: u32) {
        self.listening_to(turn);
        self.quieter(true);
        self.ears.called = true;
        self.looks_called();
    }
    /// The one place where any listening is over, however it ended: he was understood or not, nobody spoke, a key, a click,
    /// the lock, a game, or the next one begins. Only `hush` calls it, once for each `listening_to`.
    fn ends_listening(&mut self) {
        // The greeting is the only thing that is said while somebody is listening.
        self.be_silent();
        voice::stop();
        self.quieter(false);
        // Windows calls it in use for a moment longer.
        self.later(Tick::Mic, 2000);
    }
    /// Whatever plays is turned down while he speaks, so that he is understood and need not shout. Our own sounds are not.
    pub fn quieter(&mut self, on: bool) {
        self.out(Out::Audio(smooth_platform::audio::Cmd::Lower(on)));
    }
    /// Every listening begins here, with and without the wake word.
    pub(crate) fn listening_to(&mut self, turn: u32) {
        self.be_silent();
        self.warm_early();
        if self.st.cfg.speech.on && self.st.cfg.speech.natural && !self.run.hands_off {
            smooth_platform::speak::warm();
        }
        self.cancel(Tick::Files);
        self.cancel(Tick::Mic);
        self.ears.turn = Some(turn);
        self.ears.answering = None;
        // Whose voice it was before says nothing about this one.
        self.st.voice = None;
        (self.ears.other, self.ears.called) = (None, false);
        self.st.free = voice::listener().is_some();
        self.st.ear = Ear::Starting;
        self.dirty |= topic::SEARCH;
        self.show_use();
    }
    /// Asked again where it counts: what was said in front of a locked laptop is not to be done, whoever said it.
    pub fn is_locked(&mut self) -> bool {
        self.locked = crate::win::locked().unwrap_or(self.locked);
        self.locked
    }
    /// Open the microphone for "Hey Claude", or close it: whatever is right now. Not while the screen is locked or
    /// a game runs, not during a call, and never without having been told to in the settings.
    pub fn wait_for_word(&mut self) {
        let on = self.st.cfg.search.wake && self.visible && !self.locked && !self.playing && self.ears.turn.is_none() && self.ears.woken.is_none() && !self.mouth.speaks() && self.nobody_talks() && (!self.run.hands_off || recording().is_some());
        if on == self.ears.watching {
            return;
        }
        self.ears.watching = on;
        if on {
            voice::stand_by(recording(), crate::search::names(&self.st), self.link.post(Msg::Voice));
        } else {
            voice::stand_down();
            // Windows calls it in use for a moment longer.
            self.later(Tick::Mic, 2000);
        }
        self.show_use();
    }
    /// The wake word was said, and the sentence behind it is on its way.
    fn wake(&mut self, turn: u32) {
        // The button was pressed a moment later, and that listening goes on.
        if !voice::current(turn) {
            return;
        }
        // One is enough, should another one have begun to wait in this very moment.
        self.ears.watching = false;
        voice::stand_down();
        if !self.st.cfg.search.wake || !self.visible || self.playing || self.locked || self.is_locked() {
            return voice::stop();
        }
        // What somebody is typing just now stays.
        let field = if self.panel() == Some(&What::Ask) { Some(Field::Search) } else { self.st.field.filter(|_| self.panel().is_some()) };
        let line = field.and_then(|f| self.st.drafts.get(&f)).map(|d| d.text.clone()).unwrap_or_default();
        if !line.is_empty() && line != self.ears.written {
            return voice::stop();
        }
        // He has opened it himself, or it shows what a long job has found. A film that says the name must not take it away from him.
        let reads = line.is_empty() && self.st.work.iter().any(|j| j.answer.is_some());
        let by_hand = self.panel() == Some(&What::Ask) && (!self.ears.called || reads);
        self.ears.woken = Some(turn);
        if self.panel() == Some(&What::Ask) {
            self.set_field(None);
            self.prepare(&What::Ask);
        } else {
            self.open(What::Ask, None, None);
        }
        if by_hand {
            self.ears.called = false;
        }
        if self.ears.woken.take().is_some() {
            voice::stop();
        }
    }
    /// Whether the panel that is about to open was called by its name, and not by a hand.
    pub fn called(&self, w: &What) -> bool {
        *w == What::Ask && self.ears.woken.is_some()
    }
    /// Somebody really says something, so the panel gets the keyboard as after a click.
    fn listen_up(&mut self) {
        if std::mem::take(&mut self.ears.meek) {
            if let Some(m) = self.shown.panel.as_ref().map(|p| p.monitor) {
                self.take_keyboard(m);
            }
        }
    }
    /// The hand is in the panel: now it is like one that was clicked open, and does not go away by itself.
    pub fn touched(&mut self) {
        self.stay();
        self.listen_up();
    }
    /// A hand has opened or moved something, so nothing goes away when it falls quiet.
    pub fn stay(&mut self) {
        self.ears.called = false;
        self.ears.since = None;
        self.mouth.by_hand();
    }
    /// There are other programs now. Whoever waits for the word was told the names when it began.
    pub fn new_names(&mut self) {
        // One takes over from the other, so that nobody finds the microphone in use by somebody else in between.
        if self.ears.watching {
            voice::stand_by(recording(), crate::search::names(&self.st), self.link.post(Msg::Voice));
        }
    }
    pub fn listen(&mut self) {
        self.hush();
        if self.is_locked() {
            return;
        }
        let (names, post) = (crate::search::names(&self.st), self.link.post(Msg::Voice));
        // Two of them must not be open at once.
        if std::mem::take(&mut self.ears.watching) {
            voice::stand_down();
        }
        let turn = match recording() {
            Some(f) => voice::listen_to(&f, names, post),
            None if self.run.hands_off => return,
            None => voice::listen(names, post),
        };
        self.listening_to(turn);
    }
    /// Close the microphone, and open nothing.
    pub fn hush(&mut self) {
        self.wait();
        if self.ears.turn.take().is_some() {
            self.ends_listening();
        }
        if !matches!(self.st.ear, Ear::Off | Ear::NoMic | Ear::NoSpeech) {
            self.st.ear = Ear::Off;
            self.dirty |= topic::SEARCH;
        }
    }
    /// The hand does something, so nothing opens by itself any more.
    pub fn wait(&mut self) {
        self.mind.by_hand();
        self.reads.cancel();
        self.ears.then = None;
        if self.ears.chosen.take().is_some() {
            self.cancel(Tick::Ask);
            self.st.ear = Ear::Off;
            self.dirty |= topic::SEARCH;
        }
    }

    pub fn heard(&mut self, (turn, h): (u32, Heard)) {
        if h == Heard::Wake {
            return self.wake(turn);
        }
        if self.ears.turn != Some(turn) {
            return;
        }
        // Twenty times a second: for this nothing is painted.
        if let Heard::Level(v) = h {
            return self.loud(v);
        }
        self.dirty |= topic::SEARCH;
        if takes_keyboard(&h, self.ears.called, voice::knows_him) {
            if self.ears.meek {
                // The row may be there since the first words, but what he types comes here only from now on.
                self.ears.since = Some(Instant::now());
            }
            // A yes is spoken or clicked: an Enter that was typed for another program must not get here.
            if self.ears.answering != Some(For::Yes) {
                self.listen_up();
            }
        }

        if self.ears.answering == Some(For::Yes) {
            return self.heard_yes(h);
        }
        // After a reply only he counts: without the wake word nothing shows that it was meant.
        if self.ears.answering == Some(For::FollowUp) && matches!(h, Heard::Said(..)) && self.st.voice != Some(true) {
            return self.hush();
        }
        let h = match h {
            Heard::Names => {
                // Nobody listens until the other one says so.
                (self.st.free, self.st.ear) = (false, Ear::Starting);
                return;
            }
            Heard::Said(t, whole) if self.st.free => return self.any_sentence(&t, whole),
            Heard::Said(t, sure) => match ask::claude_for_clock(&t).filter(|_| self.st.apps.iter().any(|a| ask::tight(&a.name) == "claude")) {
                Some(t) => Heard::Said(t, false),
                None => Heard::Said(t, sure),
            },
            h => h,
        };
        match h {
            Heard::Level(_) | Heard::Wake | Heard::Names => {}
            Heard::Alone => self.greet(turn),
            Heard::Over => self.be_silent(),
            Heard::On => self.st.ear = Ear::On,
            Heard::Wait => self.st.ear = Ear::Starting,
            Heard::Else(t) => self.ears.other = Some(t),
            Heard::His => self.st.voice = Some(true),
            Heard::Words(t) => {
                self.write(&t);
                self.st.ear = Ear::On;
            }
            Heard::Missed => {
                let tall = crate::views::ask::tall(&self.st);
                // Half a word that was understood wrongly must not be what Enter opens.
                self.write("");
                self.st.ear = Ear::Missed(tall);
            }
            Heard::Said(t, false) => {
                self.write(&t);
                // It is for the hand to answer, and nothing that is said now may change the row under it.
                self.hush();
                self.st.ear = Ear::Unsure;
            }
            Heard::Said(t, true) => {
                let sure = self.write(&t);
                self.hush();
                self.go_on(sure);
            }
            Heard::End(why) => {
                let (called, meek) = (self.ears.called, self.ears.meek);
                self.hush();
                if why == Why::Other {
                    // It was not his, so it does not stay where his next Enter would do it. What stood there before comes back.
                    self.write("");
                    // Perhaps it was him after all, with a cold or from far away: he has to know why nothing happens.
                    self.say(tr("That did not sound like you"), tr("Click the middle to talk"));
                }
                // Somebody on television said it, or thought better of it: nothing stays in the way.
                if leaves(why, called, meek, self.st.draft(Field::Search).is_empty()) {
                    self.close(true);
                    // The panel would have said it.
                    match why {
                        Why::Microphone => self.say(who::wake(), tr("Windows does not give me the microphone. Typing works")),
                        Why::Engine => self.say(who::wake(), tr("Speech is not available on this laptop. Typing works")),
                        Why::Quiet | Why::Time | Why::Other => {}
                    }
                    return;
                }
                self.st.ear = match why {
                    Why::Quiet | Why::Time | Why::Other => Ear::Off,
                    Why::Microphone => Ear::NoMic,
                    Why::Engine => Ear::NoSpeech,
                };
            }
        }
    }
    /// While something waits for a yes, what is heard is not written anywhere. The whole sentence is the yes, in his own
    /// voice. Anything else, and silence: nothing happens.
    fn heard_yes(&mut self, h: Heard) {
        match h {
            Heard::His => self.st.voice = Some(true),
            Heard::On => self.st.ear = Ear::On,
            Heard::Wait => self.st.ear = Ear::Starting,
            Heard::Else(t) => self.ears.other = Some(t),
            Heard::Said(t, whole) => {
                let other = self.ears.other.take();
                let yes = smooth_core::brain::says_yes(&t, other.as_deref());
                self.hush();
                match yes {
                    // A message, a step inside a program and a change of the plan wait for a hand, whoever has said it.
                    true if self.st.asks_to_send() || self.st.asks_pilot() || self.st.asks_plan() => {}
                    true if answers(self.st.voice, whole) => self.say_yes(),
                    // Not clear enough: the question stays for Enter or a click.
                    true => {}
                    false => self.drop_yes(),
                }
            }
            Heard::End(_) | Heard::Missed | Heard::Names => {
                self.hush();
                self.drop_yes();
            }
            _ => {}
        }
    }
    /// Whether what was heard may be done without a hand. Where his voice was learned, somebody who only says the name has
    /// to be him, and where that could not be found out, it is not: then the row waits for Enter or a click.
    pub(crate) fn may_do(&self) -> bool {
        his(self.st.by, self.st.voice, voice::knows_him)
    }
    /// What is clear is done after a moment. The rest is for the hand.
    fn go_on(&mut self, clear: bool) {
        if let Some(h) = self.st.results.first().filter(|_| clear && self.may_do()) {
            self.chosen(h.act.clone(), h.title.clone());
        }
    }
    /// This is done in a moment, and that is what the line says until then.
    pub fn chosen(&mut self, act: Act, title: String) {
        use crate::acts::check::{fate, plans, Fate};
        // One place for all that goes without a hand, and one rule for it.
        match fate(&act, self.st.by, self.st.voice) {
            Fate::Waits => {
                self.st.ear = Ear::Unsure;
                self.dirty |= topic::SEARCH;
                // What would become of the plan is said, so nobody has to look for it.
                return self.speak(if plans(&act) { Aloud::Press(title, None) } else { Aloud::Waits });
            }
            Fate::Asks => {
                let acts = match act {
                    Act::Do(v) => v,
                    a => vec![a],
                };
                return self.ask_yes(acts);
            }
            Fate::Now => {}
        }
        self.ears.chosen = Some(act);
        self.st.ear = Ear::Got(title);
        self.later(Tick::Ask, SECOND_THOUGHT);
        self.dirty |= topic::SEARCH;
    }
    /// The free ears write down whatever was said, also what was said to somebody else. So only an order is carried out:
    /// something to do, or "open" and a name there is. A question, a name alone and small talk wait for Enter, and so does
    /// what has no end.
    fn any_sentence(&mut self, t: &str, whole: bool) {
        let other = self.ears.other.take();
        if self.pilot_heard(t, whole) || self.message_heard(t, whole) {
            return;
        }
        let names = crate::search::names(&self.st);
        let names: Vec<&str> = names.iter().map(|n| n.as_str()).filter(|n| n.is_ascii()).collect();
        let clean = |t: &str| crate::search::spelled(&self.st, &names, t);
        let said = clean(t);
        let other = other.map(|t| clean(&t));
        let order = |t: &String| crate::search::ordered(&self.st, t);
        let found = [Some(&said), other.as_ref()].into_iter().flatten().find(|t| order(t)).cloned();
        let clear = whole && found.as_ref().is_some_and(|t| !smooth_core::deed::unfinished(t));
        let order_there = found.is_some();
        let t = found.unwrap_or(said);
        let sure = self.write(&t);
        self.hush();
        if let Some(smooth_core::question::Question::Weather(day)) = smooth_core::question::read(&t).filter(|_| whole && self.st.cfg.looks.weather) {
            self.weather_asked(day.date(self.st.today()));
        }
        self.st.ear = Ear::Unsure;
        self.mouth.was_told(&t);
        // A tick in the planner is no order the bar knows by itself, but one row says exactly what it does. "Undo that" is
        // one of ours too, and `chosen` only shows it.
        let tick = whole && self.st.results.first().is_some_and(|h| matches!(h.act, Act::Planner(..) | Act::Planned(_)) && !crate::search::helps(h));
        self.go_on(clear && sure || tick);
        // It is one of ours, and waits for a hand. That was said, and it goes nowhere.
        if (clear && sure || tick) && self.may_do() && self.st.confirm.is_none() && self.ears.chosen.is_none() {
            return;
        }
        // Not one of ours. Perhaps Claude knows what is meant, unless there is more to come.
        if whole && self.ears.chosen.is_none() && self.st.confirm.is_none() && !smooth_core::deed::unfinished(&t) {
            self.consult(&t);
        }
        if self.planner_heard(&t, whole) {
            return;
        }
        // What is being done answers for itself, and what Claude is asked is answered when he is ready.
        if self.ears.chosen.is_none() && self.st.confirm.is_none() && !matches!(self.st.brain, Brain::Thinking(_)) && self.may_do() {
            let what = match crate::search::fact(&self.st, &t) {
                Some(f) => Aloud::Answer(f),
                None if order_there => Aloud::Waits,
                None if self.st.offered(voice::knows_him) => Aloud::Offer,
                None => Aloud::Unclear,
            };
            self.speak(what);
        }
    }
    /// Put what was heard on the line, as if it had been typed. Whether one row is clearly meant.
    pub(crate) fn write(&mut self, t: &str) -> bool {
        let (rows, sure) = crate::search::asked(&self.st, t);
        self.st.drafts.insert(Field::Search, TextBox::new(t));
        self.ears.written = t.into();
        // Also in a panel that was open already when somebody said the name.
        if self.st.by == By::Name && rows.first().map(|h| &h.title) != self.st.results.first().map(|h| &h.title) {
            self.ears.since = Some(Instant::now());
        }
        (self.st.results, self.st.selected) = (rows, 0);
        self.line_changed();
        if self.st.sends(t, voice::knows_him).is_some() {
            self.warm();
        }
        self.dirty |= topic::SEARCH | topic::EDIT;
        sure
    }

    /// The bars move with the voice.
    fn loud(&mut self, v: f32) {
        if self.motion.reduced {
            return;
        }
        self.ears.beat = self.ears.beat.wrapping_add(1);
        let beat = self.ears.beat as f32;
        let bars = [0.7, 0.9, 1.0, 0.85, 0.65].map(|tall: f32| tall * v.sqrt() * (0.6 + 0.4 * (beat * 1.3 + tall * 20.0).sin()));
        for s in &self.screens {
            s.voice(&bars, Duration::from_millis(90));
        }
    }
    /// The half second for second thoughts is over.
    pub fn open_chosen(&mut self) {
        if let Some(a) = self.ears.chosen.take() {
            // Taken before the act: closing the panel forgets it.
            let prior = self.mind.trial.take().filter(|t| t.pending);
            if self.is_locked() {
                self.st.ear = Ear::Off;
                return;
            }
            self.note_heard();
            let said = self.st.draft(Field::Search).trim().to_string();
            let title = self.st.results.iter().find(|h| crate::search::same(&h.act, &a)).map_or_else(|| said.clone(), |h| h.title.clone());
            let acts = crate::acts::check::to_try(&a, &title);
            // Taken before the act as well: it closes the panel, and the answer goes with it.
            let left = self.st.left_out();
            let acts = prior.as_ref().map_or(acts, |t| t.acts.clone());
            let order = (self.st.by, self.st.voice);
            self.act(a, self.keyboard());
            if !acts.is_empty() {
                self.try_out(prior, said, acts, order);
            }
            if let Some(left) = left {
                self.say(&left, "");
            }
        }
    }

    /// Who is using the microphone. That this panel does is plain to see, and an icon more would push it aside.
    pub fn show_use(&mut self) {
        let mut now = self.ears.in_use.clone();
        if self.ears.turn.is_some() || self.ears.watching || self.waiting(Tick::Mic) {
            now.microphone.retain(|p| !self.own(p));
        }
        if now != self.st.in_use {
            self.st.in_use = now;
            self.dirty |= topic::PRIVACY;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::body;
    /// Whatever hangs on the beginning and the end of a listening has to find every one of them.
    #[test]
    fn one_way_in_and_one_way_out() {
        let code = include_str!("hear.rs").split("mod tests").next().unwrap();
        for once in ["ears.turn = Some(", "ears.turn.take()", "self.ends_listening()", "self.begins_by_name(", "ears.called = true"] {
            assert_eq!(code.matches(once).count(), 1, "{once}");
        }
        assert!(!code.contains("ears.turn = None"));
    }
    #[test]
    fn the_second_reading_cannot_turn_a_no_into_a_yes() {
        assert!(body(include_str!("hear.rs"), "fn heard_yes(&mut self").contains("true if answers(self.st.voice, whole) => self.say_yes(),"));
    }
    #[test]
    fn every_spoken_answer_goes_through_one_gate() {
        assert!(answers(Some(true), true));
        for (voice, whole) in [(None, true), (Some(false), true), (Some(true), false), (None, false)] {
            assert!(!answers(voice, whole), "{voice:?} {whole}");
        }
        // Whoever gives an answer on is either the hand, in `acts.rs`, or stands behind the gate. A new one has to come here first.
        let all = [
            ("acts.rs", include_str!("acts.rs")), ("hear.rs", include_str!("hear.rs")), ("pilot.rs", include_str!("pilot.rs")), ("check.rs", include_str!("acts/check.rs")), ("claude.rs", include_str!("acts/claude.rs")), ("search.rs", include_str!("search.rs")),
            ("whatsapp.rs", include_str!("whatsapp.rs")), ("planner.rs", include_str!("planner.rs")), ("input.rs", include_str!("input.rs")), ("app.rs", include_str!("app.rs")), ("aloud.rs", include_str!("aloud.rs")),
        ];
        let who = |what: &str| -> Vec<&str> { all.iter().flat_map(|(n, c)| vec![*n; c.split("mod tests").next().unwrap().matches(what).count()]).collect() };
        assert_eq!(who("self.say_yes()"), ["acts.rs", "hear.rs"]);
        for answer in ["self.pilot_go()", "self.pilot_says("] {
            assert_eq!(who(answer), ["acts.rs"], "{answer}");
        }
        // The gate is asked in the one place that hears an answer, and a message or a step in a program is never answered there.
        assert_eq!(who("answers(self.st.voice, whole)"), ["hear.rs"]);
        assert!(who("answers(voice, whole)").is_empty());
        let yes = body(include_str!("hear.rs"), "fn heard_yes(&mut self");
        assert!(yes.find("self.st.asks_to_send() || self.st.asks_pilot() || self.st.asks_plan()").unwrap() < yes.find("self.say_yes()").unwrap());
        // Nothing that was heard ever chooses one of these by itself.
        assert_eq!(who("self.chosen(Act::Yes"), Vec::<&str>::new());
    }
    #[test]
    fn who_calls_has_to_be_him() {
        for learned in [true, false] {
            // The panel was opened by a hand: he is there.
            assert!(his(By::Hand, None, || learned));
            assert!(his(By::Name, Some(true), || learned) && !his(By::Name, Some(false), || learned) && !his(By::Hand, Some(false), || learned));
        }
        // The check itself has failed, or the engine of Windows has stepped in: nobody knows who it was.
        assert!(!his(By::Name, None, || true) && his(By::Name, None, || false));
    }
    #[test]
    fn enter_right_after_the_row_is_ignored() {
        let t = Instant::now();
        let at = |ms| t + Duration::from_millis(ms);
        assert!(too_soon(Some(t), t) && too_soon(Some(t), at(699)));
        assert!(too_soon(Some(t), seen_at(at(1499), true)) && !too_soon(Some(t), seen_at(at(1500), true)) && !too_soon(Some(t), seen_at(at(700), false)));
        assert!(!too_soon(Some(t), at(700)) && !too_soon(None, t), "a panel that a hand has opened is not in anybody's way");
        // Asked before anything else is done with the key, and only about Enter: every other key still stops what is about
        // to open.
        let code = include_str!("input.rs");
        let from = code.find("fn key_down(").unwrap();
        let (asks, stops) = (code[from..].find("k == VK_RETURN && self.focus.is_none()").unwrap(), code[from..].find("self.wait();").unwrap());
        assert!(asks < stops && code[from + asks..from + stops].contains("self.too_soon()"));
    }
    #[test]
    fn a_row_that_came_by_itself_is_read_first() {
        // Whoever has opened the panel: the answer of Claude comes by itself in any of them. (`came_under` in `search` knows
        // which rows it is about.)
        let own = include_str!("hear.rs");
        assert!(!body(own, "pub fn too_soon(&self)").contains("called"));
        assert!(body(include_str!("acts/claude.rs"), "fn brain_changed(&mut self)").contains("self.rows_anew();"));
        let answer = body(include_str!("acts/claude.rs"), "pub(crate) fn rows_anew(&mut self)");
        assert!(answer.contains("came_under(") && answer.contains("self.ears.since = Some(Instant::now());"));
        // What he has typed or clicked himself is not held up.
        for (code, head, does) in [
            (own, "pub fn stay(&mut self)", "self.ears.since = None;"),
            (own, "pub fn types(&mut self)", "typed(self.ears.called, self.ears.since,"),
            (include_str!("input.rs"), "pub fn edited(&mut self, f: Field)", "self.types();"),
        ] {
            assert!(body(code, head).contains(does), "{head}");
        }
    }
    #[test]
    fn whoever_is_typing_elsewhere_does_not_carry_it_out() {
        let t = Instant::now();
        let at = |ms| t + Duration::from_millis(ms);
        // The panel takes the keyboard in the middle of his sentence. He goes on for two seconds, and the Enter at its end is his.
        let mut since = Some(t);
        for ms in (0..2000).step_by(180) {
            since = typed(true, since, at(ms));
        }
        assert!(too_soon(since, at(2100)));
        // He has stopped and looked: from now on Enter means the row, also after more letters.
        assert!(!too_soon(since, at(3000)));
        assert_eq!(typed(true, since, at(3000)), None);
        // His own panel, or nothing that came by itself: never held up.
        assert_eq!((typed(false, Some(t), at(10)), typed(true, None, t)), (None, None));
    }
    #[test]
    fn words_of_a_stranger_get_no_keyboard() {
        let (words, said) = (Heard::Words("open the garden".into()), Heard::Said("open the garden".into(), true));
        // It came by its name, and his voice was learned: only the whole sentence gets it, for then at least the name was his.
        assert!(!takes_keyboard(&words, true, || true) && !takes_keyboard(&Heard::Missed, true, || true));
        assert!(takes_keyboard(&said, true, || true) && takes_keyboard(&Heard::Said("open".into(), false), true, || true));
        // Then the sentence turns out not to be his, and the panel goes with whatever is on its line.
        assert!(leaves(Why::Other, true, true, false) && leaves(Why::Other, true, true, true));
        // Where his voice was not learned, or a hand has opened the panel, all of it is as ever.
        for (called, learned) in [(true, false), (false, true), (false, false)] {
            assert!([&words, &said, &Heard::Missed].into_iter().all(|h| takes_keyboard(h, called, || learned)));
        }
        for h in [Heard::On, Heard::Alone, Heard::Over, Heard::Wait, Heard::Names, Heard::His, Heard::Else("x".into()), Heard::End(Why::Other)] {
            assert!(!takes_keyboard(&h, false, || false), "{h:?}");
        }
        // And this is what is asked, in the place where it counts. The words of somebody else are gone before anything else.
        let code = body(include_str!("hear.rs"), "pub fn heard(&mut self");
        assert!(code.contains("if takes_keyboard(&h, self.ears.called, voice::knows_him) {") && code.matches("self.listen_up()").count() == 1);
        // The row is older than that by then, so the time in which Enter does nothing begins with the keyboard.
        let gets = &code[code.find("if takes_keyboard(").unwrap()..code.find("self.listen_up()").unwrap()];
        assert!(gets.contains("if self.ears.meek {") && gets.contains("self.ears.since = Some(Instant::now());"));
        let end = &code[code.find("Heard::End(why) => {").unwrap()..];
        let (other, wiped, asks) = (end.find("if why == Why::Other {").unwrap(), end.find("self.write(\"\");").unwrap(), end.find("if leaves(why, called, meek,").unwrap());
        assert!(other < wiped && wiped < asks);
    }
    #[test]
    fn a_panel_that_a_hand_has_opened_stays() {
        const ALL: [Why; 5] = [Why::Quiet, Why::Time, Why::Other, Why::Microphone, Why::Engine];
        for why in ALL {
            assert!(!leaves(why, false, false, true) && !leaves(why, false, false, false), "{why:?}");
            // It never got the keyboard, so nobody could close it.
            assert!(leaves(why, true, true, true) && leaves(why, true, true, false), "{why:?}");
        }
        // It has the keyboard: the fault is said in it, and a sentence that is there waits for Enter.
        for why in [Why::Microphone, Why::Engine] {
            assert!(!leaves(why, true, false, true) && !leaves(why, true, false, false));
        }
        for why in [Why::Quiet, Why::Time] {
            assert!(leaves(why, true, false, true) && !leaves(why, true, false, false));
        }
        // Somebody says the name while it is open: it is asked before the panel is made ready for that, and counts after it.
        let wake = body(include_str!("hear.rs"), "fn wake(&mut self, turn: u32)");
        let at = |t: &str| wake.find(t).unwrap_or_else(|| panic!("{t}"));
        assert!(at("let by_hand = self.panel() == Some(&What::Ask) && (!self.ears.called || reads);") < at("self.prepare("));
        assert!(at("self.prepare(") < at("if by_hand {") && wake[at("if by_hand {")..].contains("self.ears.called = false;"));
    }
}
