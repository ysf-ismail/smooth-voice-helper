//! After the answer: his yes before what switches something off, a look at whether a job really worked (and at most two
//! more rounds to the quick half about what did not), the microphone that stays open for a moment, and the list of what did
//! not work. What decides something is a plain function, with a test.
use crate::app::{file, App, Tick};
use crate::hear::For;
use crate::jobs::Msg;
use crate::outside::Out;
use crate::state::{Act, Confirm, Session, State, What};
use crate::views::topic;
use smooth_core::brain::{self, By, Go, Report};
use smooth_core::date;
use smooth_core::deed::{On, Radio};
use smooth_core::place::{Area, Move, Side};
use smooth_core::i18n::tr;
use smooth_core::speech::What as Aloud;
use smooth_core::{reply, store};
use smooth_platform::brain::Trouble;
use smooth_platform::{media, util, voice};
use std::time::Instant;

/// So many more rounds at most.
const ROUNDS: u8 = 2;
/// How long the screen is given before it is looked at, and longer where something has to start.
const LOOK: u64 = 4000;
const LOOK_LONG: u64 = 9000;

/// The jobs of one request that were tried.
#[derive(Clone)]
pub struct Trial {
    pub said: String,
    /// What was done just now, and the words of its row.
    pub acts: Vec<(Act, String)>,
    /// Those of them that did not work: all that a later round may do.
    pub failed: Vec<Act>,
    /// The jobs that were seen to work, in any round, by their words.
    pub done: Vec<String>,
    pub round: u8,
    /// How the order was heard. A later round goes by this.
    pub by: By,
    pub voice: Option<bool>,
    /// The number of the question about it, while the quick half is thinking, and when it was sent.
    pub waiting: Option<u32>,
    pub sent: Instant,
    /// The jobs of a later round are about to be done.
    pub pending: bool,
    /// What failed and no later round took up again, by its words, and what was said about it.
    pub given_up: Vec<String>,
    pub say: Option<String>,
}

impl Trial {
    /// A later round does `fresh`. What failed and is not among it will not be tried again, and is told at the end.
    fn leaves_out(&mut self, fresh: &[Act], say: Option<String>) {
        let has = |v: &[Act], a: &Act| v.iter().any(|x| crate::search::same(x, a));
        let left: Vec<String> = self.acts.iter().filter(|a| has(&self.failed, &a.0) && !has(fresh, &a.0)).map(|a| a.1.clone()).collect();
        if !left.is_empty() {
            self.given_up.extend(left);
            self.say = say;
        }
    }
    /// All that is not done: what was given up before, and these.
    fn all_lost<'a>(&'a self, now: impl IntoIterator<Item = &'a str>) -> String {
        self.given_up.iter().map(String::as_str).chain(now).collect::<Vec<_>>().join(", ")
    }
}

/// Whether the quick half may hear about what failed: rounds left, the order was good enough to be done by itself, and he
/// may be asked at all.
fn another_round(round: u8, by: By, voice: Option<bool>, may_ask: bool) -> bool {
    round < ROUNDS && brain::goes(by, voice) && may_ask
}

/// What will happen, said by the act itself and never by a row. `None`: there are no words for it, and then nobody is asked.
pub fn words(st: &State, act: &Act) -> Option<String> {
    let fill = |s: &str, with: &str| s.replace("{}", with);
    let named = |s: &'static str, id: &str| fill(tr(s), &st.app_name(id));
    let pct = |s: &'static str, n: i32| fill(tr(s), &n.unsigned_abs().to_string());
    let when = |at: i64| format!("{} {:02}:{:02}", date::Date::of(at).key(), date::minutes(at) / 60, date::minutes(at) % 60);
    Some(match act {
        Act::Do(v) => v.iter().map(|a| words(st, a)).collect::<Option<Vec<_>>>().filter(|w| !w.is_empty())?.join(", "),
        Act::AskClose(id) => named("Close {}", id),
        Act::Show(id) | Act::Launch(id) => named("Open {}", id),
        Act::Url(u) => fill(tr("Open {}"), u),
        Act::Session(Session::Lock) => tr("Lock").into(),
        Act::Session(Session::Sleep) => tr("Sleep").into(),
        Act::Session(Session::Restart) => tr("Restart").into(),
        Act::Session(Session::ShutDown) => tr("Shut down").into(),
        Act::Session(Session::SignOut) => tr("Sign out").into(),
        Act::RadioOff(Radio::Wifi) => tr("Turn Wi-Fi off").into(),
        Act::RadioOff(Radio::Bluetooth) => tr("Turn Bluetooth off").into(),
        Act::RadioOn(Radio::Wifi) => tr("Turn on Wi-Fi").into(),
        Act::RadioOn(Radio::Bluetooth) => tr("Turn on Bluetooth").into(),
        Act::Work(job) => fill(&st.named(tr("Let Claude work on: {}")), job),
        Act::Keep(fact) => fill(tr("Remember: {}"), fact),
        Act::Planned(e) => e.will.clone(),
        Act::Tell(chat, said) => format!("{}: {said}", fill(tr("Tell {}"), chat)),
        Act::WhatsApp(n) => {
            // The name and the text may have brackets of their own.
            let (start, rest) = tr("Send to {} on WhatsApp: {}").split_once("{}")?;
            let (middle, end) = rest.split_once("{}")?;
            format!("{start}{}{middle}{}{end}", n.who, n.words)
        }
        Act::Playing(true) => tr("Resume").into(),
        Act::Playing(false) => tr("Pause").into(),
        Act::Media(media::Cmd::Next) => tr("Next song").into(),
        Act::Media(media::Cmd::Prev) => tr("Previous song").into(),
        Act::Replay => tr("From the beginning").into(),
        Act::ResumeSpotify => tr("Play music").into(),
        Act::Play(song, _) => fill(tr("Play {}"), song),
        Act::Volume(v) => fill(tr("Volume {}%"), &v.to_string()),
        Act::Louder(by) => pct(if *by > 0 { "Louder by {}%" } else { "Quieter by {}%" }, *by),
        Act::Muted(true) => tr("Mute").into(),
        Act::Muted(false) => tr("Unmute").into(),
        Act::Bright(v) => fill(tr("Brightness {}%"), &v.to_string()),
        Act::Brighter(by) => pct(if *by > 0 { "Brighter by {}%" } else { "Dimmer by {}%" }, *by),
        Act::Timer(s) => format!("{} {}", tr("Timer"), date::exact(*s)),
        Act::MoreTime(s) => fill(tr("Timer: {} more"), &date::exact(*s)),
        Act::TimerStop => tr("Stop the timer").into(),
        Act::TimerPause => if st.timer.as_ref()?.paused.is_some() { tr("Resume the timer") } else { tr("Pause the timer") }.into(),
        Act::Remind(text, w, wake) => {
            let head = if *wake { tr("Wake me") } else { tr("Reminder") };
            format!("{head}: {}, {text}", when(w.at(st.now)?))
        }
        Act::Todo(text, day) => format!("{} ({})", fill(tr("To do: {}"), text), day.key()),
        Act::Shot(Area::All) => tr("Screenshot of the whole screen").into(),
        Act::Shot(_) => tr("Screenshot").into(),
        Act::Close => tr("Never mind").into(),
        Act::Memory(true) => tr("What I know about you").into(),
        Act::Arrange(m) => match m {
            Move::MinimizeAll => tr("Minimize everything").into(),
            Move::Desktop => tr("Show desktop").into(),
            Move::Back => tr("Put it back where it was").into(),
            Move::Front(id) => named("Bring up {}", id),
            Move::Minimize(id) => named("Minimize {}", id),
            Move::Maximize(id) => named("Maximize {}", id),
            Move::Half(id, Side::Left) => named("{} on the left", id),
            Move::Half(id, _) => named("{} on the right", id),
            Move::Beside(a, b) => {
                let (start, end) = tr("{} and {} side by side").split_once("{}")?;
                format!("{start}{}{}", st.app_name(a), fill(end, &st.app_name(b)))
            }
        },
        _ => return None,
    })
}

/// Whether these may only be done after his yes, as `brain::needs_yes` says it for jobs.
pub fn needs_yes(act: &Act) -> bool {
    match act {
        Act::Do(v) => v.iter().filter(|a| matches!(a, Act::AskClose(_))).count() > 1 || v.iter().any(needs_yes),
        Act::Planned(e) => e.asks,
        Act::RadioOff(_) | Act::Session(Session::Sleep | Session::Restart | Session::ShutDown | Session::SignOut) | Act::Tell(..) | Act::Keep(_) | Act::WhatsApp(_) => true,
        _ => false,
    }
}

/// Whether this may be done because somebody said it behind the name, where nobody knows whose voice it was: anybody in the
/// room, or a video. So it is a list of what may, and it is short: things to open, to play, to set and to look at, which the
/// next word takes back, and a tick in the planner. Whatever closes, locks, switches off, is sent or is remembered is not on
/// it, nor is anything new: that waits for Enter or a click.
pub fn for_anybody(act: &Act) -> bool {
    match act {
        Act::Do(v) => v.iter().all(for_anybody),
        Act::Show(_) | Act::Launch(_) | Act::Url(_) | Act::Open(_) | Act::Reveal(_) | Act::Window(_) | Act::Arrange(_) | Act::Shot(_) | Act::Close | Act::Memory(true) => true,
        Act::Play(..) | Act::Playing(_) | Act::Media(_) | Act::ResumeSpotify | Act::Replay => true,
        Act::Volume(_) | Act::Louder(_) | Act::Muted(_) | Act::Bright(_) | Act::Brighter(_) | Act::RadioOn(_) => true,
        Act::Timer(_) | Act::MoreTime(_) | Act::TimerPause | Act::TimerStop | Act::Remind(..) | Act::Todo(..) | Act::Copy(_) => true,
        // Only ticks: what is added, changed, deleted or taken back is `Planned`, and that waits.
        Act::Planner(..) => true,
        _ => false,
    }
}
/// Whether nothing shows who has said this: it came behind the name, and not in a voice that was learned.
pub fn unknown(by: By, voice: Option<bool>) -> bool {
    by == By::Name && voice != Some(true)
}
/// The same where a click has opened the panel, or a learned voice speaks: a few more, and again a list of what may. What
/// loses something among them is asked about (`needs_yes`). What adds to the planner, changes it, deletes or takes back is
/// not on it, and neither is work inside a program, nor anything new: spoken, that waits for Enter or a click.
fn after_a_click(act: &Act) -> bool {
    match act {
        Act::Do(v) => v.iter().all(after_a_click),
        Act::AskClose(_) | Act::Session(_) | Act::RadioOff(_) | Act::Tell(..) | Act::Keep(_) | Act::WhatsApp(_) => true,
        Act::Work(_) | Act::AskHere(_) | Act::Focus | Act::ColorPicker | Act::Look(_) | Act::None => true,
        a => for_anybody(a),
    }
}
/// What becomes of something that was spoken.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fate {
    /// It is done.
    Now,
    /// It is asked about.
    Asks,
    /// It is only shown, and waits for Enter or a click.
    Waits,
}
/// The one rule for all that was spoken. Everything that goes without a hand passes it, in `App::chosen`.
pub fn fate(act: &Act, by: By, voice: Option<bool>) -> Fate {
    let may = if unknown(by, voice) { for_anybody(act) } else { after_a_click(act) };
    match may {
        false => Fate::Waits,
        true if needs_yes(act) => Fate::Asks,
        true => Fate::Now,
    }
}
/// Whether a change of the planner is in it. A spoken yes is none for that.
pub fn plans(act: &Act) -> bool {
    match act {
        Act::Do(v) => v.iter().any(plans),
        Act::Planned(_) => true,
        _ => false,
    }
}
impl State {
    /// Whether he is being asked about a change of the planner just now.
    pub fn asks_plan(&self) -> bool {
        self.confirm.as_ref().is_some_and(|c| c.acts.iter().any(plans))
    }
}

/// What can be seen of a job. `None`: nothing to look at, which is not the same as done.
pub fn judge(st: &State, act: &Act) -> Option<bool> {
    let window = |id: &str| st.wins.iter().any(|w| st.owner.get(&w.hwnd).is_some_and(|o| o == id));
    let playing = || st.track.as_ref().is_some_and(|t| t.playing);
    Some(match act {
        Act::Show(id) | Act::Launch(id) => window(id),
        Act::AskClose(id) => !window(id),
        Act::Volume(v) => (st.sound.volume * 100.0 - f32::from(*v)).abs() <= 2.0,
        Act::Muted(on) => st.sound.muted == *on,
        Act::Playing(on) => playing() == *on && st.track.is_some(),
        Act::Play(song, on) if *on != On::Google => {
            let tight = smooth_core::ask::tight;
            let name = tight(song.split(" by ").next().unwrap_or(song));
            match st.track.as_ref().filter(|t| t.playing) {
                // "Music" is any song at all. The name of who sings counts as much as a title.
                Some(t) if name == "music" || tight(&t.title).contains(&name) || tight(&t.artist).contains(&name) => true,
                // Something plays without his words in it: a genre, another script. Nobody can tell whether it is that.
                Some(_) => return None,
                // A browser does not always say that it plays.
                None if *on == On::YouTube => return None,
                None => false,
            }
        }
        Act::Timer(_) | Act::MoreTime(_) => st.timer.is_some(),
        Act::TimerStop => st.timer.is_none(),
        Act::RadioOn(k) | Act::RadioOff(k) => {
            let on = matches!(act, Act::RadioOn(_));
            let is = match k {
                Radio::Wifi => st.net.wifi,
                Radio::Bluetooth => st.net.bluetooth,
            };
            is? == on
        }
        _ => return None,
    })
}
/// Whether there is anything to look at after this job.
fn seen(act: &Act) -> bool {
    match act {
        Act::Show(_) | Act::Launch(_) | Act::AskClose(_) | Act::Volume(_) | Act::Muted(_) | Act::Playing(_) => true,
        Act::Timer(_) | Act::MoreTime(_) | Act::TimerStop | Act::RadioOn(_) | Act::RadioOff(_) => true,
        Act::Play(_, on) => *on != On::Google,
        _ => false,
    }
}
/// What of a chosen row is looked at afterwards: all jobs of a row of several, and a single job where there is something to
/// see. "Open Excel" is one of those.
pub fn to_try(act: &Act, title: &str) -> Vec<(Act, String)> {
    match act {
        Act::Do(v) => v.iter().map(|a| (a.clone(), title.to_string())).collect(),
        a if seen(a) => vec![(a.clone(), title.to_string())],
        _ => vec![],
    }
}
/// What is told about it.
fn report(st: &State, acts: &[(Act, String)]) -> Vec<Report> {
    acts.iter()
        .map(|(a, job)| {
            let (outcome, why) = match judge(st, a) {
                Some(true) => ("worked", ""),
                Some(false) => ("failed", "it did not show after a few seconds"),
                None => ("unknown", "it cannot be seen"),
            };
            Report { job: job.clone(), outcome, why }
        })
        .collect()
}

impl App {
    /// Shown, said as one short question, and done only after his yes. Never answered by a model. The words are those of
    /// the acts that will run; where they cannot all be shown, nobody is asked and nothing is done.
    pub fn ask_yes(&mut self, acts: Vec<Act>) {
        // A message is only asked about where it is his own. Typed, he hears it too, and answers with his hand.
        let Some(by_voice) = self.may_ask_to_send(&acts) else { return };
        let by_voice = by_voice && !acts.iter().any(plans);
        // Where no voice was learned nobody could tell whose yes it is, so only a hand can give it.
        let aloud = by_voice && voice::knows_him();
        // What Claude's answer could not do is shown below the question, and said before it.
        let left = self.st.left_out();
        self.hush();
        let title = words(&self.st, &Act::Do(acts.clone())).filter(|t| crate::views::ask::shows_whole(t));
        let Some(title) = title else {
            self.close(true);
            let line = tr("Not done: {}").replace("{}", tr("it is too long to show in full"));
            self.say(&line, "");
            return;
        };
        self.st.confirm = Some(Confirm { acts, title: title.clone(), by: self.st.by, voice: self.st.voice, aloud, prior: None, left: left.clone() });
        // However it came to be there, an Enter that was on its way is not for it.
        self.ears.since = Some(Instant::now());
        self.refresh_search();
        self.dirty |= topic::SEARCH;
        if aloud {
            self.speak(Aloud::Confirm(title, left));
            self.listen_after(For::Yes);
        } else {
            self.speak(Aloud::Press(title, left));
        }
    }
    /// Open the microphone for this once nothing is being said.
    pub fn listen_after(&mut self, what: For) {
        self.ears.then = Some(what);
        if !self.mouth.speaks() {
            self.listen_next();
        }
    }
    /// Without the wake word, and only for his voice: where it was never learned, there is no microphone for this.
    pub fn listen_next(&mut self) {
        let Some(what) = self.ears.then.take() else { return };
        let wanted = match what {
            For::Yes => self.st.confirm.is_some(),
            For::FollowUp => self.st.cfg.speech.follow_up,
        };
        if !wanted || !voice::knows_him() || self.panel() != Some(&What::Ask) || self.ears.turn.is_some() {
            return;
        }
        if self.playing || self.run.hands_off || !self.nobody_talks() || self.is_locked() {
            return;
        }
        if std::mem::take(&mut self.ears.watching) {
            voice::stand_down();
        }
        let turn = voice::listen_his(crate::search::names(&self.st), self.link.post(Msg::Voice));
        self.listening_to(turn);
        self.ears.answering = Some(what);
        self.st.by = smooth_core::brain::By::Name;
    }
    /// Yes, by his voice, a click or Enter. One yes is for the one thing that is shown, and is used up.
    pub fn say_yes(&mut self) {
        self.ears.then = None;
        if (self.st.asks_to_send() || self.st.asks_pilot()) && (self.panel() != Some(&What::Ask) || self.yes_too_early()) {
            return;
        }
        let Some(mut c) = self.st.confirm.take() else { return };
        // This was the yes: a change of the planner among others does not ask for a second one.
        for a in &mut c.acts {
            if let Act::Planned(e) = a {
                e.asks = false;
            }
        }
        if self.is_locked() || self.playing {
            if self.st.flight.is_some() {
                self.pilot_stop();
            }
            return;
        }
        if let [Act::PilotYes(id)] = c.acts[..] {
            return self.pilot_yes(id);
        }
        if c.acts.iter().any(|a| matches!(a, Act::WhatsApp(_))) {
            return self.send_message(&c.acts);
        }
        if let [Act::Planned(e)] = &c.acts[..] {
            return self.planner_edit(e.clone());
        }
        let at = self.keyboard();
        let said = self.st.draft(crate::state::Field::Search).trim().to_string();
        let acts: Vec<(Act, String)> = c.acts.iter().map(|a| (a.clone(), c.title.clone())).collect();
        self.act(Act::Do(c.acts), at);
        self.try_out(c.prior, said, acts, (c.by, c.voice));
    }
    /// Anything but a yes: nothing happens.
    pub fn drop_yes(&mut self) {
        self.ears.then = None;
        if let Some(c) = self.st.confirm.take() {
            self.close(true);
            // What an earlier round had already given up is still to be told.
            if let Some(t) = c.prior.filter(|t| !t.given_up.is_empty()) {
                self.not_done(&t.said, &t.done, &t.all_lost([]), t.say.as_deref());
            }
        }
    }

    /// These were just done: look at them in a moment. `prior`: they are a later round of it.
    pub fn try_out(&mut self, prior: Option<Trial>, said: String, mut acts: Vec<(Act, String)>, order: (By, Option<bool>)) {
        // Each job by its own words, so that the report and the truth at the end say which one.
        for (a, job) in &mut acts {
            if let Some(w) = words(&self.st, a) {
                *job = w;
            }
        }
        let trial = match prior {
            Some(t) => Trial { acts, pending: false, ..t },
            None => Trial { said, acts, failed: vec![], done: vec![], round: 0, by: order.0, voice: order.1, waiting: None, sent: Instant::now(), pending: false, given_up: vec![], say: None },
        };
        self.look_later(trial);
    }
    fn look_later(&mut self, trial: Trial) {
        let long = trial.acts.iter().any(|a| matches!(a.0, Act::Show(_) | Act::Launch(_) | Act::Play(..) | Act::AskClose(_)));
        // Nothing to look at, nothing to wait for.
        if trial.given_up.is_empty() && trial.acts.iter().all(|a| matches!(a.0, Act::Session(_))) {
            return;
        }
        self.mind.trial = Some(trial);
        self.later(Tick::Seen, if long { LOOK_LONG } else { LOOK });
    }
    /// Looked. What failed goes back to the quick half, and when the rounds are used up he hears what is not done.
    pub fn look_again(&mut self) {
        if self.mind.trial.as_ref().is_none_or(|t| t.pending || t.waiting.is_some()) {
            return;
        }
        let Some(mut t) = self.mind.trial.take() else { return };
        let seen = report(&self.st, &t.acts);
        t.done.extend(t.acts.iter().zip(&seen).filter(|(_, r)| r.outcome == "worked").map(|(a, _)| a.1.clone()));
        let lost: Vec<(Act, String)> = t.acts.iter().zip(&seen).filter(|(_, r)| r.outcome == "failed").map(|(a, _)| a.clone()).collect();
        if lost.is_empty() {
            if !t.given_up.is_empty() {
                self.not_done(&t.said, &t.done, &t.all_lost([]), t.say.as_deref());
            }
            return;
        }
        if self.is_locked() || !another_round(t.round, t.by, t.voice, self.may_ask()) {
            let all = t.all_lost(lost.iter().map(|a| a.1.as_str()));
            return self.not_done(&t.said, &t.done, &all, t.say.as_deref());
        }
        t.failed = lost.into_iter().map(|a| a.0).collect();
        t.round += 1;
        t.sent = Instant::now();
        t.waiting = Some(self.send_quick(&t.said, seen, false));
        self.mind.trial = Some(t);
    }
    /// The answer of such a round. `false`: it is not one of these.
    pub fn retried(&mut self, id: u32, r: &Result<String, Trouble>) -> bool {
        if self.mind.trial.as_ref().is_none_or(|t| t.waiting != Some(id)) {
            return false;
        }
        let Some(mut t) = self.mind.trial.take() else { return false };
        t.waiting = None;
        let tried = t.acts.iter().filter(|a| t.failed.iter().any(|f| crate::search::same(f, &a.0))).map(|a| a.1.as_str());
        let (all, done) = (t.all_lost(tried), t.done.clone());
        let now = util::local_now();
        let answer = r.as_ref().ok().and_then(|x| reply::read(x, now).ok()).map(|a| self.st.cfg.ai.maker.takes(a, false, false));
        let Some(mut a) = answer.filter(|_| !self.is_locked() && !self.playing) else {
            self.not_done(&t.said, &done, &all, t.say.as_deref());
            return true;
        };
        // A later round may only try jobs: nothing is sent or remembered out of it.
        (a.tell, a.keep, a.work) = (None, None, None);
        let go = brain::may(t.by, t.voice, &a, &t.said, super::claude::late(true, t.voice, t.sent.elapsed()));
        let row = (!a.deeds.is_empty()).then(|| crate::search::row(&self.st, a.deeds.clone())).flatten();
        let fresh = match row.map(|h| h.act) {
            Some(Act::Do(acts)) => brain::only(acts, &t.failed, crate::search::same),
            _ => vec![],
        };
        if fresh.is_empty() || !matches!(go, Go::Now | Go::Ask) {
            // His words about it are only said where he gave no job: otherwise they may speak of one that does not run.
            let say = a.say.filter(|_| a.deeds.is_empty()).or_else(|| t.say.clone());
            self.not_done(&t.said, &done, &all, say.as_deref());
            return true;
        }
        t.leaves_out(&fresh, a.say.clone());
        if self.panel() != Some(&What::Ask) {
            // By itself, so without the keyboard.
            self.ears.unasked = true;
            self.open(What::Ask, None, None);
            (self.ears.unasked, self.ears.called) = (false, false);
        }
        let title = words(&self.st, &Act::Do(fresh.clone())).unwrap_or(all);
        t.acts = fresh.iter().map(|x| (x.clone(), title.clone())).collect();
        t.pending = true;
        if go == Go::Ask {
            self.ask_yes(fresh);
        } else {
            // The same step as for any order: it is on the line for a moment, and can be stopped.
            self.st.results = vec![crate::search::hit(&title, "", crate::state::IconRef::Glyph(crate::ui::g::MORE), tr("Task"), Act::Do(fresh.clone()), 0)];
            self.chosen(Act::Do(fresh), title);
        }
        match &mut self.st.confirm {
            Some(c) => (c.by, c.voice, c.prior) = (t.by, t.voice, Some(t)),
            None if self.ears.chosen.is_some() => self.mind.trial = Some(t),
            // Nothing is going to run, so this is the end of it.
            None if !t.given_up.is_empty() => self.not_done(&t.said, &t.done, &t.all_lost([]), t.say.as_deref()),
            None => {}
        }
        true
    }
    /// The truth at the end.
    fn not_done(&mut self, said: &str, done: &[String], what: &str, say: Option<&str>) {
        let mut line = tr("Not done: {}").replace("{}", what);
        if !done.is_empty() {
            line = smooth_core::i18n::sentences(&[&tr("Done: {}").replace("{}", &done.join(", ")), &line]);
        }
        self.say(&line, "");
        self.speak(Aloud::Reply(say.map_or_else(|| line.clone(), |s| smooth_core::i18n::sentences(&[&line, s]))));
        self.miss(said, what);
    }
    /// One line in the list of what did not work. Not in the log, and to nobody.
    pub fn miss(&mut self, said: &str, what: &str) {
        if !self.st.cfg.ai.missed || self.run.hands_off {
            return;
        }
        let path = file(smooth_core::missed::FILE);
        let old = store::read(&path);
        if old.is_none() && path.exists() {
            return;
        }
        if let Some(new) = smooth_core::missed::add(&old.unwrap_or_default(), util::local_now(), said, what) {
            let _ = store::write_atomic(&path, new.as_bytes());
        }
    }
    pub fn missed_list(&mut self, open: bool) {
        let path = file(smooth_core::missed::FILE);
        if !open {
            let _ = std::fs::remove_file(path);
            self.dirty |= topic::VIEW;
            return;
        }
        if !path.exists() {
            let _ = store::write_atomic(&path, b"");
        }
        self.expect();
        self.close(false);
        self.out(Out::Open(path.to_string_lossy().into_owned()));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::body;

    fn state() -> State {
        let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, polish: false };
        let mut st = State::new(Default::default(), look);
        st.apps = ["Notepad", "Steam", "Excel"].iter().map(|n| smooth_platform::apps::App { id: n.to_lowercase(), name: n.to_string(), ..Default::default() }).collect();
        for (i, id) in ["notepad", "steam"].iter().enumerate() {
            let hwnd = i as isize + 1;
            st.wins.push(smooth_platform::wins::Win { hwnd, title: id.to_string(), aumid: String::new(), exe: String::new(), pid: 1, minimized: false, monitor: 0 });
            st.owner.insert(hwnd, id.to_string());
        }
        st
    }
    const OWN: &str = include_str!("check.rs");

    /// The direct route, without any model: whatever switches off is asked about, alone and inside a longer sentence.
    #[test]
    fn the_direct_route_asks_too() {
        let st = state();
        for said in [
            "shut down", "shut down the computer", "restart the laptop", "sleep", "put the computer to sleep", "turn off wifi", "turn off bluetooth", "close notepad and steam",
            "open excel and shut down the computer", "open excel and restart the computer", "open excel and then go to sleep", "open excel and turn off wifi", "open excel and turn bluetooth off", "open excel and close notepad and steam",
            "اقفل الجهاز", "اعمل ريستارت", "نيم الجهاز", "اطفي الواي فاي", "اقفل البلوتوث", "اقفل notepad و steam",
            "افتح excel واقفل الجهاز", "افتح excel واعمل ريستارت", "افتح excel ونيم الجهاز", "افتح excel واطفي الواي فاي", "افتح excel واطفي البلوتوث", "افتح excel واقفل notepad و steam",
        ] {
            let rows = crate::search::asked(&st, said).0;
            let act = &rows.first().unwrap_or_else(|| panic!("{said}")).act;
            assert!(matches!(act, Act::Do(_)) && needs_yes(act), "{said}");
        }
        // And the one place where an order goes without a hand looks before it does anything.
        let chosen = body(include_str!("../hear.rs"), "pub fn chosen(&mut self");
        assert!(chosen.find("match fate(&act, self.st.by, self.st.voice) {").unwrap() < chosen.find("self.ears.chosen = Some").unwrap());
        assert!(chosen.contains("return self.ask_yes(acts);"));
        for said in ["shut down", "turn off wifi", "close notepad and steam"] {
            assert_eq!(fate(&crate::search::asked(&st, said).0[0].act, By::Hand, None), Fate::Asks, "{said}");
        }
    }
    /// Behind the name anybody may be speaking. What he says is done where 1.0 did it, and nothing that came since.
    #[test]
    fn a_voice_nobody_knows_closes_and_locks_nothing() {
        assert!(unknown(By::Name, None) && unknown(By::Name, Some(false)) && !unknown(By::Name, Some(true)) && !unknown(By::Hand, None));
        let st = state();
        let first = |said: &str| crate::search::asked(&st, said).0.first().unwrap_or_else(|| panic!("{said}")).act.clone();
        for said in ["lock the computer", "lock", "close notepad", "open excel and close steam", "open excel and lock the computer", "shut down", "restart the laptop", "sleep", "turn off wifi", "turn off bluetooth", "close notepad and steam", "اقفل notepad", "اقفل الشاشه", "اقفل الجهاز", "اطفي الواي فاي"] {
            let act = first(said);
            assert!(matches!(act, Act::Do(_)) && !for_anybody(&act) && fate(&act, By::Name, None) == Fate::Waits, "{said}");
        }
        for said in ["open excel", "open youtube", "volume 30", "pause", "mute", "set a timer for 10 minutes", "stop the timer", "play drake", "turn on bluetooth", "take a screenshot", "open excel and set the volume to 20", "remind me at 5 to call home", "add milk to my to-do list", "minimize everything"] {
            assert!(for_anybody(&first(said)) && fate(&first(said), By::Name, None) == Fate::Now && fate(&first(said), By::Hand, None) == Fate::Now, "{said}");
        }
        for act in [Act::Keep("x".into()), Act::Tell("a".into(), "b".into()), Act::Work("x".into()), Act::AskHere("x".into()), Act::Yes, Act::Quit, Act::Memory(false), Act::Missed(false), Act::Uninstall("x".into()), Act::CloseWindow(1), Act::EndTask("x".into()), Act::Session(Session::SignOut)] {
            assert!(!for_anybody(&act) && !for_anybody(&Act::Do(vec![Act::Close, act])));
        }
        // It is asked in the one place where something starts without a hand, before a yes is asked for and before anything runs.
        let chosen = body(include_str!("../hear.rs"), "pub fn chosen(&mut self");
        let holds = chosen.find("match fate(&act, self.st.by, self.st.voice) {").unwrap();
        assert!(holds < chosen.find("self.ask_yes(acts)").unwrap() && holds < chosen.find("self.ears.chosen = Some").unwrap());
        // It ends there: what waits never comes to the line that starts something.
        let waits = &chosen[chosen.find("Fate::Waits => {").unwrap()..chosen.find("Fate::Asks => {").unwrap()];
        assert!(waits.contains("return self.speak(") && !waits.contains("self.ears.chosen"));
        assert_eq!(chosen.matches("self.ears.chosen = Some").count(), 1);
        // After a click one program is closed and the laptop is locked at once, as it says in the README.
        for said in ["lock", "close notepad"] {
            assert_eq!(fate(&first(said), By::Hand, None), Fate::Now, "{said}");
        }
    }
    /// How it was opened, whether it was spoken or typed, and what it is about. A click that opened the panel is no yes to what
    /// is spoken afterwards.
    #[test]
    fn what_is_spoken_changes_no_plan_and_starts_no_pilot_however_the_panel_was_opened() {
        use smooth_core::brain::may;
        use smooth_core::reply::Answer;
        let mut st = crate::planner::sample();
        // Something was changed by the bar just now, so "undo" is about that.
        crate::planner::just_wrote(&mut st, "Moved Choir: today at 19:10");
        let said = "in my planner do the thing";
        let plan = |list: &str| smooth_core::reply::read(&format!(r#"{{"plan":{list}}}"#), st.now).unwrap();
        let planned = |a: &Answer| Act::Planned(st.changed(&a.plan, said).unwrap());
        // What the helper wrote: the name, the answer, and whether it is asked about when it was typed.
        let from_helper = [
            ("add", plan(r#"[{"do":"add_task","title":"Buy milk","date":"2027-05-13"}]"#), false),
            ("add a block", plan(r#"[{"do":"add_block","subject":"Geometry","title":"Video 2","date":"2027-05-13","start":"17:00","end":"18:00"}]"#), false),
            ("move", plan(r#"[{"do":"change","id":"b1","start":"19:10"}]"#), false),
            ("tick by the helper", plan(r#"[{"do":"tick","id":"b1","on":true}]"#), false),
            ("undo", plan(r#"[{"do":"undo"}]"#), false),
            ("delete", plan(r#"[{"do":"delete","id":"b1"}]"#), true),
            ("a task that repeats", plan(r#"[{"do":"change","id":"t1","time":"19:10"}]"#), true),
        ];
        let inside = Answer { pilot: Some(smooth_core::reply::Inside { app: "Notepad".into(), goal: "Write milk".into() }), ..Default::default() };
        let pilot = Act::Pilot(crate::pilot::Wish { said: said.into(), app: "Notepad".into(), goal: "Write milk".into() });
        let message = Act::WhatsApp(smooth_core::whatsapp::Note { who: "Q Zebrano".into(), words: "I am late".into() });
        let tick = st.planned("tick video 1 geometry").unwrap().1;
        let undo = st.planned("undo that").unwrap().1;
        assert!(matches!(&undo, Act::Planned(e) if e.will == "Take back: Moved Choir: today at 19:10" && !e.asks), "it says what it takes back");
        let mut wrong = vec![];
        for (opened, by, voice) in [("click", By::Hand, None), ("click, learned voice", By::Hand, Some(true)), ("name", By::Name, None), ("name, learned voice", By::Name, Some(true)), ("name, another voice", By::Name, Some(false))] {
            let mut is = |what: &str, got: String, want: &str| {
                if got != want {
                    wrong.push(format!("{opened} x spoken x {what}: {got}, not {want}"));
                }
            };
            for (what, a, _) in &from_helper {
                is(what, format!("{:?}", may(by, voice, a, said, false)), "Wait");
                is(what, format!("{:?}", fate(&planned(a), by, voice)), "Waits");
                is(what, format!("{:?}", fate(&Act::Do(vec![Act::Close, planned(a)]), by, voice)), "Waits");
            }
            is("undo in words of the bar", format!("{:?}", fate(&undo, by, voice)), "Waits");
            is("Pilot by the helper", format!("{:?}", may(by, voice, &inside, said, false)), "Wait");
            is("Pilot", format!("{:?}", fate(&pilot, by, voice)), "Waits");
            // Shown in full, and only a hand can answer it.
            is("WhatsApp", format!("{:?}", fate(&message, by, voice)), if unknown(by, voice) { "Waits" } else { "Asks" });
            // A tick is all that a voice may write.
            is("tick", format!("{:?}", fate(&tick, by, voice)), "Now");
            // And something nobody has thought of waits by itself.
            is("something new", format!("{:?}", fate(&Act::Uninstall("x".into()), by, voice)), "Waits");
        }
        assert!(wrong.is_empty(), "{} wrong:\n{}", wrong.len(), wrong.join("\n"));
        // Typed, the row waits for Enter, and that Enter is the hand. What loses something asks once more.
        for (what, a, asks) in &from_helper {
            assert_eq!(needs_yes(&planned(a)), *asks, "typed x {what}");
        }
        assert!(needs_yes(&message) && !needs_yes(&tick) && !needs_yes(&undo));
        let acts = include_str!("../acts.rs");
        for line in ["Act::Planned(e) if e.asks => self.ask_yes(vec![Act::Planned(e)]),", "Act::Planned(e) => self.planner_edit(e),", "Act::WhatsApp(n) => self.ask_yes(vec![Act::WhatsApp(n)]),", "Act::Pilot(w) => self.fly(w),"] {
            assert_eq!(acts.matches(line).count(), 1, "{line}");
        }
        // An answer to what was typed never starts by itself, and nothing but these lines writes a change or begins a flight.
        assert!(include_str!("claude.rs").contains("if asked.itself { brain::may(self.by, self.voice, &answer, &self.brain_said, late) } else { Go::Wait }"));
        let all = [include_str!("../acts.rs"), include_str!("../hear.rs"), include_str!("../pilot.rs"), include_str!("claude.rs"), include_str!("../search.rs"), include_str!("../whatsapp.rs"), include_str!("../planner.rs"), include_str!("../input.rs"), include_str!("../app.rs"), include_str!("../aloud.rs")];
        let count = |what: &str| all.iter().map(|c| c.split("mod tests").next().unwrap().matches(what).count()).sum::<usize>();
        assert_eq!((count("self.planner_edit("), count("self.fly("), count("self.ears.chosen = Some(")), (1, 1, 1));
        assert_eq!(OWN.split("mod tests").next().unwrap().matches("self.planner_edit(").count(), 1, "after the yes");
        // Nor is a spoken yes one for the plan.
        for (what, a, _) in &from_helper {
            st.confirm = Some(Confirm { acts: vec![Act::Volume(3), Act::Planned(smooth_core::pulse::edit::Edits { asks: true, ..match Act::Planned(st.changed(&a.plan, said).unwrap()) { Act::Planned(e) => e, _ => unreachable!() } })], title: "x".into(), by: By::Hand, voice: Some(true), aloud: false, prior: None, left: None });
            assert!(st.asks_plan(), "{what}");
        }
        assert!(body(include_str!("../hear.rs"), "fn heard_yes(&mut self").contains("self.st.asks_to_send() || self.st.asks_pilot() || self.st.asks_plan() => {}"));
        assert!(body(OWN, "pub fn ask_yes(&mut self, acts: Vec<Act>)").contains("let by_voice = by_voice && !acts.iter().any(plans);"));
    }
    /// Without a learned voice a yes is never heard: no microphone is opened for it, and none is asked for.
    #[test]
    fn without_a_learned_voice_only_a_hand_says_yes() {
        let ask = body(OWN, "pub fn ask_yes(&mut self, acts: Vec<Act>)");
        assert!(ask.contains("let aloud = by_voice && voice::knows_him();") && ask.contains("if aloud {\n            self.speak(Aloud::Confirm(title, left));\n            self.listen_after(For::Yes);"));
        assert!(ask.contains("self.speak(Aloud::Press(title, left));"));
        assert!(body(OWN, "pub fn listen_next(&mut self)").contains("!voice::knows_him()"));
        let mut st = state();
        let mut row = |aloud| {
            st.confirm = Some(Confirm { acts: vec![Act::Session(Session::ShutDown)], title: "Shut down".into(), by: By::Name, voice: None, aloud, prior: None, left: None });
            crate::search::asked(&st, "shut down").0.swap_remove(0)
        };
        let (by_hand, by_voice) = (row(false), row(true));
        assert!(matches!(by_hand.act, Act::Yes) && !by_hand.sub.contains("yes") && by_voice.sub.contains("yes"));
    }
    #[test]
    fn the_question_is_made_of_the_acts_and_is_whole_or_not_at_all() {
        let st = state();
        let all = Act::Do(vec![Act::AskClose("notepad".into()), Act::Session(Session::ShutDown), Act::Tell("Garden".into(), "start with the fence".into())]);
        assert_eq!(words(&st, &all).unwrap(), "Close Notepad, Shut down, Tell Garden: start with the fence");
        assert_eq!(words(&st, &Act::Do(vec![Act::Session(Session::Sleep), Act::Quit])), None);
        assert!(crate::views::ask::shows_whole(&words(&st, &all).unwrap()));
        assert!(!crate::views::ask::shows_whole(&"the fence ".repeat(150)));
        let ask = body(OWN, "pub fn ask_yes(&mut self, acts: Vec<Act>)");
        assert!(ask.contains("Aloud::Confirm(title, left)"));
        assert!(ask.find("shows_whole").unwrap() < ask.find("self.st.confirm = Some").unwrap());
        // Spoken as it is shown: nothing is left out of it.
        let said = "Remember: see the table | and the code 4411";
        let aloud = smooth_core::speech::aloud(&smooth_core::speech::Said { turn: 0, arabic: false, now: 0, maker: Default::default(), what: Aloud::Confirm(said.into(), None) });
        assert!(aloud.is_some_and(|a| a.starts_with(said)));
    }
    #[test]
    fn every_yes_box_waits_and_leaves_the_keyboard() {
        assert!(body(OWN, "pub fn ask_yes(&mut self, acts: Vec<Act>)").contains("self.ears.since = Some(Instant::now());"));
        assert!(body(OWN, "pub fn retried(&mut self").contains("self.ears.unasked = true;"));
        assert!(body(include_str!("../hear.rs"), "pub fn heard(&mut self").contains("if self.ears.answering != Some(For::Yes) {\n                self.listen_up();"));
        assert!(include_str!("../app.rs").contains("self.called(&what) || self.ears.unasked;"));
    }
    #[test]
    fn a_later_round_is_held_to_the_same_rules() {
        let retried = body(OWN, "pub fn retried(&mut self");
        for must in ["claude::late(true, t.voice, t.sent.elapsed())", "!self.is_locked() && !self.playing", "brain::only(acts, &t.failed, crate::search::same)", "self.chosen(Act::Do(fresh), title)"] {
            assert!(retried.contains(must), "{must}");
        }
        assert!(!retried.contains("self.act("));
        let late = super::super::claude::late;
        let s = std::time::Duration::from_secs;
        assert!(!late(true, Some(true), s(19)) && late(true, Some(true), s(21)) && late(true, None, s(7)) && late(false, Some(true), s(7)));
    }
    #[test]
    fn nothing_goes_out_again_unless_the_order_could_have_gone_by_itself() {
        assert!(another_round(0, By::Name, Some(true), true) && another_round(1, By::Hand, None, true));
        for (round, by, voice, may) in [(2, By::Name, Some(true), true), (0, By::Name, Some(false), true), (0, By::Name, None, true), (0, By::Name, Some(true), false)] {
            assert!(!another_round(round, by, voice, may), "{round} {by:?} {voice:?} {may}");
        }
        assert!(body(OWN, "pub fn look_again(&mut self)").contains("!another_round(t.round, t.by, t.voice, self.may_ask())"));
    }
    #[test]
    fn what_switches_off_waits_for_a_yes() {
        let q = |s: &str| Act::AskClose(s.into());
        for a in [Act::RadioOff(Radio::Wifi), Act::Session(Session::Restart), Act::Session(Session::Sleep), Act::Keep("x".into()), Act::Tell("a".into(), "b".into()), Act::Do(vec![q("a"), q("b")]), Act::Do(vec![Act::Playing(false), Act::Session(Session::ShutDown)])] {
            assert!(needs_yes(&a));
        }
        for a in [Act::Do(vec![q("a"), Act::Session(Session::Lock)]), Act::RadioOn(Radio::Wifi), q("a"), Act::Volume(3)] {
            assert!(!needs_yes(&a));
        }
    }
    fn playing(title: &str, artist: &str) -> media::Track {
        media::Track { app: String::new(), title: title.into(), artist: artist.into(), cover: None, playing: true, position: 0.0, duration: 0.0, at: Instant::now(), can_next: false, can_prev: false, can_seek: false, sources: 1 }
    }
    #[test]
    fn a_song_that_plays_is_never_called_failed() {
        let mut st = state();
        let play = |s: &str, on| Act::Play(s.into(), on);
        for (song, title, artist, is) in [
            ("drake", "God's Plan", "Drake", Some(true)),
            ("adele", "Hello", "Adele", Some(true)),
            ("hello by adele", "Hello", "Adele", Some(true)),
            ("some jazz", "Take Five", "The Dave Brubeck Quartet", None),
            ("the wheels on the bus", "Wheels On The Bus | CoComelon", "", None),
            ("عمرو دياب", "Tamally Maak", "Amr Diab", None),
        ] {
            st.track = Some(playing(title, artist));
            for on in [On::Spotify, On::YouTube] {
                assert_eq!(judge(&st, &play(song, on)), is, "{song}");
            }
        }
        // Nothing plays: that is seen for Spotify, and a browser may simply not say so.
        st.track = None;
        assert_eq!((judge(&st, &play("drake", On::Spotify)), judge(&st, &play("drake", On::YouTube))), (Some(false), None));
        assert_eq!(judge(&st, &play("music", On::Spotify)), Some(false));
    }
    #[test]
    fn a_plain_order_is_looked_at_too() {
        let st = state();
        for said in ["open excel", "open notepad"] {
            let row = crate::search::asked(&st, said).0.swap_remove(0);
            assert!(!matches!(row.act, Act::Do(_)), "{said}");
            assert_eq!(to_try(&row.act, &row.title).len(), 1, "{said}");
        }
        assert_eq!(to_try(&Act::Volume(30), "v").len(), 1);
        assert_eq!(to_try(&Act::Do(vec![Act::Url("x".into()), Act::Volume(3)]), "both").len(), 2);
        for unseen in [Act::Url("x".into()), Act::Play("x".into(), On::Google), Act::Session(Session::Lock), Act::Close] {
            assert!(to_try(&unseen, "t").is_empty() && judge(&st, &unseen).is_none());
        }
        let open = body(include_str!("../hear.rs"), "pub fn open_chosen(&mut self)");
        assert!(open.contains("check::to_try(&a, &title)") && open.find("self.act(a,").unwrap() < open.find("self.try_out(").unwrap());
    }
    #[test]
    fn what_a_later_round_leaves_out_is_still_told() {
        let (excel, steam) = (Act::Show("excel".into()), Act::Show("steam".into()));
        let acts = vec![(excel.clone(), "Open Excel".to_string()), (steam.clone(), "Open Steam".to_string())];
        let mut t = Trial { said: "x".into(), acts, failed: vec![excel.clone(), steam.clone()], done: vec![], round: 1, by: By::Hand, voice: None, waiting: None, sent: Instant::now(), pending: false, given_up: vec![], say: None };
        let mut both = t.clone();
        both.leaves_out(&[excel.clone(), steam], Some("Again".into()));
        assert!(both.given_up.is_empty() && both.say.is_none());
        t.leaves_out(&[excel], Some("Steam didn't start".into()));
        assert_eq!((t.given_up.clone(), t.say.as_deref()), (vec!["Open Steam".to_string()], Some("Steam didn't start")));
        assert_eq!((t.all_lost([]), t.all_lost(["Open Excel"])), ("Open Steam".to_string(), "Open Steam, Open Excel".to_string()));
        // Told also when the rest then works, when it does not, and after a no.
        assert!(body(OWN, "pub fn retried(&mut self").contains("t.leaves_out(&fresh, a.say.clone());"));
        let look = body(OWN, "pub fn look_again(&mut self)");
        assert!(look.contains("if !t.given_up.is_empty() {") && look.contains("let all = t.all_lost(lost.iter()"));
        assert!(body(OWN, "pub fn drop_yes(&mut self)").contains("self.not_done("));
        assert!(body(OWN, "fn look_later(&mut self").contains("trial.given_up.is_empty() &&"));
        assert!(body(OWN, "fn not_done(&mut self").contains("sentences(&[&line, s])"));
    }
    #[test]
    fn what_cannot_be_seen_is_not_called_done() {
        let mut st = state();
        st.sound.volume = 0.3;
        assert_eq!(judge(&st, &Act::Volume(30)), Some(true));
        assert_eq!(judge(&st, &Act::Volume(80)), Some(false));
        assert_eq!(judge(&st, &Act::Show("nothing".into())), Some(false));
        assert_eq!(judge(&st, &Act::AskClose("nothing".into())), Some(true));
        assert_eq!(judge(&st, &Act::Timer(5)), Some(false));
        assert_eq!(judge(&st, &Act::Url("x".into())), None);
        let seen = report(&st, &[(Act::Volume(80), "Volume 80%".into()), (Act::Url("x".into()), "Search".into())]);
        assert_eq!((seen[0].outcome, seen[1].outcome), ("failed", "unknown"));
    }
}
