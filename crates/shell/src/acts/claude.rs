//! Claude as a helper: what is asked, what becomes of the answer, and the jobs of the worker.
//!
//! The processes are in `platform::brain`, the rules in `core::brain`, the rows in `search`. Here is only what happens in
//! between: which answer still belongs to what is on the line, and what is done with it. Everything that decides something
//! is a function of `State`, so that it can be tried without a window.
use crate::app::{file, App, Tick};
use crate::jobs::Msg;
use crate::outside::Out;
use crate::state::*;
use crate::views::topic;
use smooth_core::brain::{self, Before, By, Go};
use smooth_core::config::Config;
use smooth_core::i18n::tr;
use smooth_core::reply::{self, Answer};
use smooth_core::speech::What as Aloud;
use smooth_core::config::Maker;
use smooth_core::store;
use smooth_platform::brain::{self as claude, News, Setup, Trouble, Work};
use smooth_platform::{speak, util, voice};
use std::time::{Duration, Instant};

/// An answer that comes later than this is not carried out by itself: by then he may be doing something else.
/// And so long for a sentence of his own voice that he is still waiting for.
const LATE_FOR_HIM: Duration = Duration::from_secs(20);
const LATE: Duration = Duration::from_secs(6);
/// Whether an answer that took so long is too late to be carried out by itself.
pub(super) fn late(itself: bool, voice: Option<bool>, waited: Duration) -> bool {
    waited > if itself && voice == Some(true) { LATE_FOR_HIM } else { LATE }
}
/// After two failures in a row it is left alone for so long.
const RESTS: Duration = Duration::from_secs(600);
/// What was said longer ago than this does not go out with a question.
const RECENT: Duration = Duration::from_secs(300);

/// A question that is on its way.
struct Asked {
    id: u32,
    since: Instant,
    /// Nobody pressed anything for it, and what comes back may be started like an order. Not so where it went for
    /// `ai.anyone`: then it waits, like the answer to a typed sentence.
    itself: bool,
    /// Facts of the planner went along: they are for this question and no later one.
    plan: bool,
    /// It went for `ai.anyone`: nobody knows who asked. It is not remembered for the next question either.
    anyone: bool,
}
#[derive(Default)]
pub struct Mind {
    asked: Option<Asked>,
    failures: u32,
    before: Vec<(Instant, Before)>,
    /// The process that answers remembers what it was told, and the last thing it was told had facts of the planner.
    told_plan: bool,
    /// The number of the last job of the worker.
    last: u32,
    /// The jobs that are being looked at.
    pub trial: Option<super::check::Trial>,
}
impl Mind {
    /// What was said and done just now, for questions like "and louder?".
    fn note(&mut self, said: &str, done: &str, now: Instant) {
        self.before.retain(|b| now.saturating_duration_since(b.0) < RECENT);
        self.before.push((now, Before { said: said.into(), done: done.into() }));
        let old = self.before.len().saturating_sub(3);
        self.before.drain(..old);
    }
    /// This row was chosen for that sentence. It counts if something was done. What was only read and copied does not: an
    /// answer of the bar is his next appointment, or the name of his network. Nor does what was opened from the disk.
    fn did(&mut self, said: &str, h: &Hit, now: Instant) {
        let done = matches!(h.act, Act::Do(_) | Act::Show(_) | Act::Launch(_) | Act::App(_));
        if done && !said.is_empty() && !matches!(h.icon, IconRef::File(_)) {
            self.note(said, &h.title, now);
        }
    }
    /// Another one answers from now on, or the planner is switched off: what was said before does not go out again.
    pub fn settings_changed(&mut self, was: &Config, now: &Config) {
        if was.ai.maker != now.ai.maker || was.home.pulse && !now.home.pulse {
            self.before.clear();
        }
    }
    /// Whether it went for `ai.anyone`.
    fn asked_by(&mut self, anyone: bool) {
        if let Some(a) = &mut self.asked {
            a.anyone = anyone;
        }
    }
    /// A question goes out, with facts of the planner or without. Whether the process has to be a new one for it.
    fn fresh_for(&mut self, facts: bool) -> bool {
        std::mem::replace(&mut self.told_plan, facts)
    }
    /// The hand has done something since he was asked, so what comes back is not done by itself any more.
    pub fn by_hand(&mut self) {
        if let Some(a) = &mut self.asked {
            a.itself = false;
        }
        self.trial = None;
    }
    fn recent(&self, now: Instant) -> Vec<Before> {
        self.before.iter().filter(|b| now.saturating_duration_since(b.0) < RECENT).map(|b| b.1.clone()).collect()
    }
}

impl State {
    /// This sentence is on its way.
    fn asks(&mut self, m: &mut Mind, id: u32, said: &str, itself: bool, now: Instant) {
        let plan = !self.planner_facts(said).is_empty();
        m.asked = Some(Asked { id, since: now, itself, plan, anyone: false });
        m.trial = None;
        (self.brain, self.brain_said) = (Brain::Thinking(now), said.into());
    }
    /// The line says something else now, or the panel is gone: what comes back for the old one is nobody's business.
    fn forget_question(&mut self, m: &mut Mind) {
        m.asked = None;
        self.brain = Brain::Rest;
        self.brain_said.clear();
    }
    /// Something came back. `None` if it was not for what is on the line now.
    fn comes_back(&mut self, m: &mut Mind, id: u32, r: Result<Answer, Trouble>, now: Instant) -> Option<Go> {
        let asked = m.asked.take_if(|a| a.id == id)?;
        match r {
            Ok(answer) => {
                m.failures = 0;
                // In his own voice, with the panel still open and nothing done by hand, he is still waiting for it.
                let late = late(asked.itself, self.voice, now.saturating_duration_since(asked.since));
                let go = if asked.itself { brain::may(self.by, self.voice, &answer, &self.brain_said, late) } else { Go::Wait };
                // Where there is nothing to do, he may say at once what he has to say.
                let done = answer.deeds.is_empty() && answer.pilot.is_none() && answer.plan.is_empty();
                self.confirm = None;
                if let Some(say) = answer.say.as_ref().filter(|_| done && !asked.plan && !asked.anyone) {
                    m.note(&self.brain_said, say, now);
                }
                self.brain = Brain::Answer { answer, done };
                Some(go)
            }
            Err(Trouble::Stopped) => {
                self.brain = Brain::Rest;
                Some(Go::Never)
            }
            Err(t) => {
                m.failures += 1;
                if m.failures >= 2 {
                    (m.failures, self.brain_rests) = (0, Some(now + RESTS));
                }
                self.brain = Brain::Trouble(t);
                Some(Go::Never)
            }
        }
    }
    /// Whether the rows offer to ask him: then the line is neither an order nor something the bar can answer.
    fn offers(&self) -> bool {
        self.results.iter().any(|h| matches!(h.act, Act::AskHere(..)))
    }
    /// Whether this sentence, heard as a whole, goes out without a hand. `Some(true)`: and what comes back may be started
    /// like an order, as far as `brain::may` lets it. `Some(false)`: it went for `ai.anyone`, so whatever it wants done waits.
    pub fn sends(&self, said: &str, learned: impl Fn() -> bool) -> Option<bool> {
        if !self.offers() {
            return None;
        }
        if brain::goes(self.by, self.voice) {
            return Some(true);
        }
        brain::anyone(self.by, self.voice, learned(), self.cfg.ai.maker, self.cfg.ai.anyone, said).then_some(false)
    }
    /// A question that was heard and offered to Gemini, and only Enter sends it: then that is what is said. Where Enter would
    /// do something else (another row is first), it is not. With Claude, or a learned voice, all is as it was.
    pub fn offered(&self, learned: impl Fn() -> bool) -> bool {
        let first = self.results.first().is_some_and(|h| matches!(h.act, Act::AskHere(..)));
        first && self.cfg.ai.maker == Maker::Gemini && self.by == By::Name && !learned()
    }
    /// What is said when an answer, or the lack of one, has come.
    fn says_of(&self, go: Go) -> Option<Aloud> {
        match &self.brain {
            Brain::Trouble(t) => Some(Aloud::Failed(speak::fault(*t))),
            Brain::Answer { answer, done } if !answer.missed.is_empty() && (*done || go == Go::Now) => {
                let part = tr("Not done: {}").replace("{}", &answer.missed.join(", "));
                Some(Aloud::Reply(answer.say.iter().filter(|_| *done).chain([&part]).cloned().collect::<Vec<_>>().join(" ")))
            }
            Brain::Answer { answer, done: true } => answer.say.clone().map(Aloud::Reply),
            // What cannot be done in the planner is said, and not that it waits.
            Brain::Answer { answer, .. } if !answer.plan.is_empty() && self.changed(&answer.plan, &self.brain_said).is_err() => self.changed(&answer.plan, &self.brain_said).err().map(Aloud::Reply),
            Brain::Answer { .. } if go != Go::Now => Some(Aloud::Waits),
            _ => None,
        }
    }
    /// What of his last answer was left out, as he is told it.
    pub(crate) fn left_out(&self) -> Option<String> {
        match &self.brain {
            Brain::Answer { answer, .. } if !answer.missed.is_empty() => Some(tr("Not done: {}").replace("{}", &answer.missed.join(", "))),
            _ => None,
        }
    }
    /// What Claude wanted is being done right now. What he has to say about it, if anything.
    fn does_it(&mut self) -> Option<String> {
        // Another row that does something may be there as well, and then nobody can say that it was his.
        if self.results.iter().any(|h| matches!(h.act, Act::Do(_)) && !crate::search::helps(h)) {
            return None;
        }
        match &mut self.brain {
            Brain::Answer { answer, done } if !*done => {
                *done = true;
                answer.say.clone()
            }
            _ => None,
        }
    }

    fn new_job(&mut self, m: &mut Mind, said: &str, now: Instant) -> u32 {
        m.last += 1;
        self.work.push(Job { id: m.last, said: said.into(), since: now, step: String::new(), answer: None, seen: false });
        m.last
    }
    /// News of the worker. The job that is ready now, if it is one that is still wanted.
    fn work_news(&mut self, w: Work, now: Instant) -> Option<u32> {
        let (Work::Waits(id) | Work::Began(id) | Work::Step(id, _) | Work::Done(id, _)) = &w;
        // One that was stopped is not in the row any more.
        let j = self.work.iter_mut().find(|j| j.id == *id && j.answer.is_none())?;
        match w {
            Work::Waits(_) => j.step = tr("Waiting for free memory").into(),
            Work::Began(_) => (j.step, j.since) = (tr("Thinking").into(), now),
            Work::Step(_, s) => j.step = s,
            Work::Done(id, r) => {
                j.answer = Some(r);
                return Some(id);
            }
        }
        None
    }
    fn stop_job(&mut self, id: u32) {
        self.work.retain(|j| j.id != id);
    }
    /// The answer that the panel shows with nothing on its line was really there to be read. Whether that is new.
    fn answer_seen(&mut self) -> bool {
        self.work.iter_mut().find(|j| j.answer.is_some()).is_some_and(|j| !std::mem::replace(&mut j.seen, true))
    }
    /// The panel is gone, and with it what was read in it.
    pub fn drop_read(&mut self) {
        self.work.retain(|j| j.answer.is_none() || !j.seen);
    }
    /// An answer of the worker that nobody has looked at.
    pub fn unread_answer(&self) -> bool {
        self.work.iter().any(|j| j.answer.is_some() && !j.seen)
    }
}


/// How many of the sentences before go along with the next question, once the helper has answered this one. For the tests elsewhere.
#[cfg(test)]
pub(crate) fn tried(st: &mut State, said: &str, say: &str) -> usize {
    let (mut m, now) = (Mind::default(), Instant::now());
    st.asks(&mut m, 1, said, true, now);
    st.comes_back(&mut m, 1, Ok(Answer { say: Some(say.into()), ..Default::default() }), now);
    m.recent(now).len()
}
/// The same after this row was chosen.
#[cfg(test)]
pub(crate) fn chose(said: &str, row: &Hit) -> usize {
    let (mut m, now) = (Mind::default(), Instant::now());
    m.did(said, row, now);
    m.recent(now).len()
}

/// How a job of the worker went, for the pill and the message: that it is done, or why it is not. `None` while it is at it.
fn went(j: &Job) -> Option<String> {
    Some(match j.answer.as_ref()? {
        Ok(_) => tr("Done: {}").replace("{}", &first_words(&j.said)),
        // Slow is said of a question; a job had a quarter of an hour.
        Err(Trouble::Slow) => tr("It took longer than 15 minutes, so it was ended").into(),
        Err(t) => trouble(*t).into(),
    })
}
impl State {
    /// The same with the name of whoever helps, but for the words of the job, which are his.
    pub fn went(&self, j: &Job) -> Option<String> {
        let how = went(j)?;
        Some(if matches!(j.answer, Some(Err(_))) { self.named(&how) } else { how })
    }
}
/// The first words of a job, for a line that is short.
fn first_words(said: &str) -> String {
    const MOST: usize = 40;
    let line = said.split_whitespace().collect::<Vec<_>>().join(" ");
    if line.chars().count() <= MOST {
        return line;
    }
    let cut: String = line.chars().take(MOST).collect();
    let whole = cut.rsplit_once(' ').map_or(cut.as_str(), |c| c.0);
    format!("{whole}…")
}

impl App {
    pub(crate) fn claude(&self) -> Setup {
        Setup::of(&self.st.cfg.ai, self.st.may_change_plan())
    }
    /// Whether he may be asked at all. Automatic checks never start him.
    pub(crate) fn may_ask(&self) -> bool {
        self.st.cfg.ai.brain && !self.run.hands_off && !self.locked && !self.playing && self.st.brain_rests.is_none_or(|t| t <= Instant::now())
    }
    /// What goes to the quick half. `report`: what came of the round before.
    /// `anyone`: nobody knows who asks.
    fn question_line(&mut self, said: &str, report: Vec<brain::Report>, anyone: bool) -> String {
        let now = Instant::now();
        let mut open: Vec<String> = vec![];
        for w in self.st.wins.iter().filter(|w| !w.minimized).chain(self.st.wins.iter().filter(|w| w.minimized)) {
            if let Some(name) = self.st.owner.get(&w.hwnd).map(|id| self.st.app_name(id)).filter(|n| !open.contains(n)) {
                open.push(name);
            }
        }
        let ask = brain::Ask {
            said: said.into(),
            now: util::local_now(),
            open,
            programs: self.st.apps.iter().map(|a| a.name.clone()).collect(),
            before: self.mind.recent(now),
            know: [store::read(&file(brain::MEMORY)), crate::replies::outside_now(&self.st).filter(|_| smooth_core::question::about_outside(said))].into_iter().flatten().collect::<Vec<_>>().join("\n"),
            report,
            planner: self.st.planner_facts(said),
            items: self.st.planner_items(said),
        };
        brain::question(&if anyone { ask.for_anyone() } else { ask })
    }
    /// The question goes to the quick half.
    pub(super) fn send_quick(&mut self, said: &str, report: Vec<brain::Report>, anyone: bool) -> u32 {
        // Somebody whose voice nobody knows gets no facts, see `for_anyone`.
        if self.mind.fresh_for(!anyone && !self.st.planner_facts(said).is_empty()) {
            claude::forget();
        }
        let line = self.question_line(said, report, anyone);
        claude::ask(&Setup { anyone, ..self.claude() }, line, self.link.post(Msg::Brain))
    }
    /// Send this sentence out. `itself`: it was heard, and nobody pressed anything for it.
    pub fn ask_here(&mut self, said: &str, itself: bool) {
        self.ask_for(said, itself, false);
    }
    /// `anyone`: it goes for `ai.anyone`, so nobody knows who has said it.
    fn ask_for(&mut self, said: &str, itself: bool, anyone: bool) {
        let said = said.trim();
        let already = matches!(self.st.brain, Brain::Thinking(_)) && self.st.brain_said == said;
        if said.is_empty() || already || !self.may_ask() {
            return;
        }
        // What is on the line stays there until the answer comes.
        self.hush();
        let now = Instant::now();
        let turn = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
        if let Some(say) = smooth_core::small::talk(said, turn) {
            // The numbers of real questions count up from 0.
            let id = u32::MAX - (turn % 1000) as u32;
            self.st.asks(&mut self.mind, id, said, itself, now);
            self.mind.asked_by(anyone);
            return self.brain_news(News::Quick(id, Ok(format!("{{\"say\":\"{say}\"}}"))));
        }
        let id = self.send_quick(said, vec![], anyone);
        self.st.asks(&mut self.mind, id, said, itself, now);
        self.mind.asked_by(anyone);
        self.brain_changed();
    }
    fn brain_changed(&mut self) {
        self.rows_anew();
        self.dirty |= topic::SEARCH | topic::PILL;
    }
    /// The rows are made again though he did nothing.
    pub(crate) fn rows_anew(&mut self) {
        let marked = |st: &State| st.results.get(st.selected).map(|h| h.act.clone());
        let was = marked(&self.st);
        self.refresh_search();
        if crate::search::came_under(was.as_ref(), marked(&self.st).as_ref()) {
            // An Enter that is on its way already was not meant for it.
            self.ears.since = Some(Instant::now());
        }
    }
    /// The line in Ask is a different one. What was asked about the old one does not matter any more.
    pub fn line_changed(&mut self) {
        self.planner_line();
        self.message_dropped();
        // A question about something in a program stays until it is answered: what is typed is the answer.
        if self.st.brain_said != self.st.draft(Field::Search).trim() && !self.st.asks_pilot() {
            self.st.confirm = None;
            self.ears.then = None;
        }
        if self.st.brain_said != self.st.draft(Field::Search).trim() && (self.mind.asked.is_some() || self.st.brain != Brain::Rest) {
            self.st.forget_question(&mut self.mind);
        }
    }
    /// Words that he may be needed for: he takes a moment to start, and that moment is now.
    pub fn warm(&mut self) {
        let said = self.st.draft(Field::Search).trim();
        let wanted = self.st.brain == Brain::Rest && self.st.offers() && brain::worth(said);
        if wanted && self.may_ask() {
            claude::warm(&self.claude());
        }
    }
    /// Somebody is about to say something: the program that answers is started now. Nothing is sent to it. Not where only Enter
    /// would send it: the name is sometimes heard where nobody has said it.
    pub(crate) fn warm_early(&mut self) {
        if self.may_ask() && (self.st.by == By::Hand || self.st.cfg.ai.anyone || voice::knows_him()) {
            claude::warm(&self.claude());
        }
    }
    /// A whole sentence was heard, and it is no order. It goes out by itself if `State::sends` says so.
    pub fn consult(&mut self, said: &str) {
        if let Some(itself) = self.st.sends(said, voice::knows_him) {
            self.ask_for(said, itself, !itself);
        }
    }
    /// Something else is on the panel now, so nobody waits for that answer.
    pub fn forget_asked(&mut self) {
        self.st.forget_question(&mut self.mind);
        self.mind.trial = None;
    }
    /// End the quick half: a game, the lock, or it is not wanted any more. The worker goes on.
    pub fn forget_claude(&mut self) {
        claude::forget();
        self.st.forget_question(&mut self.mind);
        (self.st.confirm, self.ears.then, self.mind.trial) = (None, None, None);
        self.brain_changed();
    }
    /// The panel is gone.
    pub fn panel_left(&mut self) {
        self.st.forget_question(&mut self.mind);
        (self.st.confirm, self.ears.then) = (None, None);
        self.st.drop_read();
    }
    /// For the next question: what is on the line, and what is done about it.
    pub fn note_done(&mut self, h: &Hit) {
        if self.st.cfg.ai.brain && self.panel() == Some(&What::Ask) {
            self.mind.did(self.st.draft(Field::Search).trim(), h, Instant::now());
        }
    }
    /// The same for what was heard and opens by itself.
    pub fn note_heard(&mut self) {
        let Ear::Got(name) = &self.st.ear else { return };
        if let Some(h) = self.st.results.iter().find(|h| h.title == *name).cloned() {
            self.note_done(&h);
        }
    }
    /// Called when a task begins: whether it is the one that Claude has given back, and what he has to say about it. That is
    /// not said before.
    pub fn claude_says(&mut self) -> Option<String> {
        if self.panel() != Some(&What::Ask) {
            return None;
        }
        self.st.does_it()
    }

    pub fn brain_news(&mut self, n: News) {
        let now = Instant::now();
        match n {
            News::Quick(id, r) => {
                if self.retried(id, &r) {
                    return;
                }
                let r = r.and_then(|t| {
                    reply::read(&t, util::local_now()).map_err(|why| {
                        // Why, and never what was in it.
                        eprintln!("an answer was dropped: {why}");
                        Trouble::Nonsense
                    })
                });
                let r = r.map(|a| self.st.cfg.ai.maker.takes(a, self.st.cfg.ai.pilot, self.st.may_change_plan()));
                let Some(go) = self.st.comes_back(&mut self.mind, id, r, now) else { return };
                let said = self.st.brain_said.clone();
                let missed = match &self.st.brain {
                    Brain::Answer { answer, .. } => answer.missed.join(", "),
                    Brain::Trouble(Trouble::Nonsense) => "the answer made no sense".into(),
                    _ => String::new(),
                };
                if !missed.is_empty() {
                    self.miss(&said, &missed);
                }
                let aloud = self.st.says_of(go);
                self.brain_changed();
                if go == Go::Now && !self.is_locked() {
                    self.do_answer();
                }
                if go == Go::Ask && !self.is_locked() && self.ask_about_answer() {
                    return;
                }
                let replied = matches!(aloud, Some(Aloud::Reply(_)));
                if let Some(what) = aloud {
                    self.speak(what);
                }
                // Only after a reply that is really being spoken.
                if replied && self.mouth.speaks() && self.mouth.by_voice() {
                    self.ears.then = Some(crate::hear::For::FollowUp);
                }
            }
            News::Work(w) => {
                let done = self.st.work_news(w, now);
                self.dirty |= topic::PILL;
                let Some(id) = done else { return };
                match self.st.work.iter().find(|j| j.id == id).and_then(|j| j.answer.clone()) {
                    Some(Ok(text)) => self.speak(Aloud::Finished(text)),
                    Some(Err(t)) => self.speak(Aloud::Failed(speak::fault(t))),
                    None => {}
                }
                let empty = self.panel() == Some(&What::Ask) && self.st.draft(Field::Search).trim().is_empty();
                if empty {
                    self.brain_changed();
                }
                let Some(j) = self.st.work.iter().find(|j| j.id == id).filter(|_| !empty) else { return };
                let below = if matches!(j.answer, Some(Ok(_))) { tr("Click to read the answer").to_string() } else { first_words(&j.said) };
                if let Some(how) = self.st.went(j) {
                    self.say_and(&how, &below, To::Work(id), 3);
                }
            }
            News::Told(Ok(chat)) => {
                self.say(&tr("Passed on to {}").replace("{}", &chat), "");
                self.speak(Aloud::Told);
            }
            News::Told(Err(t)) => {
                self.say(&self.st.named(trouble(t)), "");
                self.speak(Aloud::Failed(speak::fault(t)));
            }
            News::Called(chat, words) => {
                let how = tr("That chat is called {}. Click to send it there").replace("{}", &chat);
                self.say_and(tr("Nothing was sent"), &how, To::Tell(chat, words), 6);
                self.speak(Aloud::Failed(smooth_core::speech::Fault::Called));
            }
        }
    }
    /// Done like any clear order: it says what it is about to do, and any key or click stops it.
    fn do_answer(&mut self) {
        if self.panel() != Some(&What::Ask) {
            return;
        }
        let Some(act) = crate::search::answered(&self.st) else { return };
        let row = self.st.results.iter().find(|h| crate::search::helps(h) && matches!(h.act, Act::Do(_) | Act::Work(_) | Act::Pilot(_) | Act::Planned(_)));
        // Without a row that says what will happen, nothing happens.
        let Some(title) = row.map(|h| h.title.clone()) else { return };
        self.chosen(act, title);
    }

    /// The jobs of the answer, as one thing to say yes to: all that would happen.
    fn ask_about_answer(&mut self) -> bool {
        if self.panel() != Some(&What::Ask) {
            return false;
        }
        let mut acts = vec![];
        for h in self.st.results.iter().filter(|h| crate::search::helps(h)) {
            match &h.act {
                Act::Do(v) => acts.extend(v.iter().cloned()),
                a @ (Act::Work(_) | Act::Keep(_) | Act::Tell(..) | Act::Planned(_)) => acts.push(a.clone()),
                _ => {}
            }
        }
        if acts.is_empty() {
            return false;
        }
        self.ask_yes(acts);
        true
    }
    /// Give the worker a job.
    pub fn work(&mut self, job: String) {
        let s = self.claude();
        if !self.st.cfg.ai.work || s.folder.is_empty() || self.run.hands_off {
            return;
        }
        let id = self.st.new_job(&mut self.mind, &job, Instant::now());
        claude::work(&s, id, job, self.link.post(Msg::Brain));
        self.dirty |= topic::PILL;
    }
    pub fn work_stop(&mut self, id: u32) {
        claude::stop(id);
        self.st.stop_job(id);
        self.say(tr("Stopped"), "");
        self.dirty |= topic::PILL;
    }
    pub fn stop_all_work(&mut self) {
        for id in self.st.work.iter().filter(|j| j.answer.is_none()).map(|j| j.id).collect::<Vec<_>>() {
            claude::stop(id);
            self.st.stop_job(id);
        }
        self.dirty |= topic::PILL;
    }
    pub fn work_seen(&mut self, id: u32) {
        self.st.work.retain(|j| j.id != id || j.answer.is_none());
        self.brain_changed();
    }
    /// After every painting: whether the answer of the worker was really on the screen, and somebody was there to read it. A
    /// panel that only came because it thought to have heard its name does not count.
    pub fn answer_painted(&mut self) {
        let shown = self.panel() == Some(&What::Ask) && self.st.draft(Field::Search).trim().is_empty();
        if shown && !self.ears.meek && self.visible && !self.locked && !self.st.results.is_empty() && self.st.answer_seen() {
            // Not at once: this very painting is still going on.
            self.after(Tick::Pill, 0);
        }
    }
    pub fn tell(&mut self, chat: String, words: String) {
        // An offer to send words somewhere is about the last ones only, or the same ones could go out twice.
        self.row.line.without(|s| matches!(s.what.to, To::Tell(..)));
        if self.st.cfg.ai.brain && !self.run.hands_off {
            claude::tell(&self.claude(), chat, words, self.link.post(Msg::Brain));
        }
    }

    // What it remembers.

    pub fn keep_fact(&mut self, fact: &str) {
        let path = file(brain::MEMORY);
        let old = store::read(&path);
        // It is there and cannot be read: whatever is in it must not be replaced by a single line.
        if old.is_none() && path.exists() {
            return self.say(tr("It could not be saved"), fact);
        }
        match brain::remember(self.st.cfg.ai.maker, &old.unwrap_or_default(), fact) {
            Some(new) if store::write_atomic(&path, new.as_bytes()).is_ok() => {
                self.say(tr("Remembered"), fact);
                self.speak(Aloud::Keep);
            }
            Some(_) => self.say(tr("It could not be saved"), fact),
            None => self.say(tr("Passwords, codes and card numbers are not remembered"), ""),
        }
    }
    pub fn memory(&mut self, open: bool) {
        let path = file(brain::MEMORY);
        if !open {
            let _ = std::fs::remove_file(path);
            self.dirty |= topic::VIEW;
            return;
        }
        if !path.exists() {
            let about = format!("# {}\n", tr("Only what you told it to remember, in a file on this laptop"));
            let _ = store::write_atomic(&path, about.as_bytes());
        }
        self.expect();
        self.close(false);
        self.out(Out::Open(path.to_string_lossy().into_owned()));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use smooth_core::deed::Deed;
    fn state() -> (State, Mind) {
        let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, polish: false };
        (State::new(Default::default(), look), Mind::default())
    }
    fn says(t: &str) -> Result<Answer, Trouble> {
        Ok(Answer { say: Some(t.into()), ..Default::default() })
    }

    #[test]
    fn another_maker_or_no_planner_forgets_what_was_said() {
        let now = Instant::now();
        let kept = |change: &dyn Fn(&mut Config)| {
            let mut was = Config::default();
            was.home.pulse = true;
            let mut is = was.clone();
            change(&mut is);
            let mut m = Mind::default();
            m.note("a question", "an answer", now);
            m.settings_changed(&was, &is);
            m.recent(now).len()
        };
        assert_eq!(kept(&|_| {}), 1);
        assert_eq!(kept(&|c| c.ai.maker = smooth_core::config::Maker::Gemini), 0);
        assert_eq!(kept(&|c| c.home.pulse = false), 0);
        assert!(include_str!("../app.rs").contains("self.mind.settings_changed(&was, &now);"));
    }
    #[test]
    fn what_has_heard_the_planner_does_not_hear_the_next_question() {
        let mut m = Mind::default();
        // It is a new process exactly where the last question had facts.
        assert_eq!([false, true, false, false].map(|facts| m.fresh_for(facts)), [false, false, true, false]);
        let send = crate::app::body(include_str!("claude.rs"), "pub(super) fn send_quick(");
        assert!(send.find("fresh_for(").unwrap() < send.find("claude::ask(").unwrap() && send.contains("claude::forget();"));
        assert!(!include_str!("check.rs").contains("claude::ask("));
    }
    #[test]
    fn an_answer_to_an_old_question_is_ignored() {
        let (mut st, mut m) = state();
        let t = Instant::now();
        st.asks(&mut m, 1, "when does the ferry go", false, t);
        assert!(matches!(st.brain, Brain::Thinking(_)));
        // He has changed his mind, and asks something else.
        st.asks(&mut m, 2, "when does the train go", false, t);
        assert_eq!(st.comes_back(&mut m, 1, says("At nine"), t), None);
        assert!(matches!(st.brain, Brain::Thinking(_)) && st.brain_said == "when does the train go");
        assert!(st.comes_back(&mut m, 2, says("At ten"), t).is_some());
        let ten = st.brain.clone();
        assert!(matches!(&ten, Brain::Answer { answer, done: true } if answer.say.as_deref() == Some("At ten")));
        // Twice the same answer counts once, and so does one that comes after the line was cleared.
        assert_eq!((st.comes_back(&mut m, 2, says("At eleven"), t), &st.brain), (None, &ten));
        st.asks(&mut m, 3, "and the bus", false, t);
        st.forget_question(&mut m);
        assert_eq!((st.comes_back(&mut m, 3, says("Never"), t), st.brain), (None, Brain::Rest));
    }
    /// Gemini with "Let it help" on, and a sentence on the line that was heard behind the name.
    fn heard(said: &str, maker: Maker, anyone: bool) -> (State, Mind) {
        let (mut st, m) = state();
        (st.cfg.ai.maker, st.cfg.ai.brain, st.cfg.ai.anyone, st.by) = (maker, true, anyone, By::Name);
        st.results = crate::search::asked(&st, said).0;
        (st, m)
    }
    #[test]
    fn a_stranger_is_answered_only_where_anyone_is_on() {
        let (q, t) = ("why is the sky blue", Instant::now());
        let (mut st, mut m) = heard(q, Maker::Gemini, true);
        assert_eq!(st.sends(q, || false), Some(false));
        st.asks(&mut m, 1, q, false, t);
        let go = st.comes_back(&mut m, 1, says("Because of the air."), t).unwrap();
        assert!(matches!(st.says_of(go), Some(Aloud::Reply(r)) if r == "Because of the air."));
        // Asked by nobody knows whom, it is not there for the next question.
        assert_eq!(m.before.len(), 1);
        m.before.clear();
        st.asks(&mut m, 1, q, false, t);
        m.asked.as_mut().unwrap().anyone = true;
        assert!(st.comes_back(&mut m, 1, says("Because of the air."), t).is_some() && m.before.is_empty());
        // Whatever it wants done waits for Enter.
        st.asks(&mut m, 2, q, false, t);
        let a = Answer { deeds: vec![Deed::Volume(20)], say: Some("Done".into()), ..Default::default() };
        assert_eq!(st.comes_back(&mut m, 2, Ok(a.clone()), t), Some(Go::Wait));
        assert!(matches!(st.says_of(Go::Wait), Some(Aloud::Waits)) && matches!(st.brain, Brain::Answer { done: false, .. }));
        // So would `brain::may`, had it been asked.
        assert_eq!(brain::may(By::Name, None, &a, q, false), Go::Wait);
        // A learned voice: nothing of a stranger goes, and nothing is said about Enter.
        let (mut st, _) = heard(q, Maker::Gemini, true);
        assert!(st.sends(q, || true).is_none() && !st.offered(|| true));
        st.voice = Some(false);
        assert!(st.sends(q, || true).is_none());
        // His own voice goes as ever.
        st.voice = Some(true);
        assert_eq!(st.sends(q, || true), Some(true));
        // With Claude the switch means nothing.
        let (st, _) = heard(q, Maker::Claude, true);
        assert!(st.sends(q, || false).is_none() && !st.offered(|| false));
    }
    #[test]
    fn where_it_is_not_sent_enter_is_offered() {
        let q = "why is the sky blue";
        let (st, _) = heard(q, Maker::Gemini, false);
        assert!(st.sends(q, || false).is_none() && st.offered(|| false));
        // Long talk, as from a television, does not go even with anyone on.
        let long = "why is the sky blue and ".repeat(14) + "the sea";
        let (st, _) = heard(&long, Maker::Gemini, true);
        assert!(st.offers() && st.sends(&long, || false).is_none());
    }
    #[test]
    fn nothing_is_said_before_it_is_done() {
        let (mut st, mut m) = state();
        st.asks(&mut m, 1, "make it cosy", false, Instant::now());
        let a = Answer { deeds: vec![Deed::Volume(20)], say: Some("Done".into()), ..Default::default() };
        // He pressed Enter for the question. What comes back waits for another one.
        assert_eq!(st.comes_back(&mut m, 1, Ok(a), Instant::now()), Some(Go::Wait));
        assert!(matches!(st.brain, Brain::Answer { done: false, .. }) && m.before.is_empty());
        // Something else on the list is done: that was not his, and he says nothing about it.
        let row = |kind| Hit { title: "Pause".into(), sub: String::new(), icon: IconRef::Glyph('x'), kind, act: Act::Do(vec![]), more: vec![], score: 0 };
        st.results = vec![row("Claude"), row("")];
        assert_eq!(st.does_it(), None);
        st.results.pop();
        assert_eq!((st.does_it().as_deref(), st.does_it()), (Some("Done"), None), "and it is done once");
        assert!(matches!(st.brain, Brain::Answer { done: true, .. }));
    }
    #[test]
    fn what_was_left_out_is_told_with_the_question_and_after_the_jobs() {
        let (mut st, mut m) = state();
        st.asks(&mut m, 1, "do both", false, Instant::now());
        let a = Answer { deeds: vec![Deed::Restart], missed: vec!["a program that is not here".into()], ..Default::default() };
        st.comes_back(&mut m, 1, Ok(a), Instant::now());
        let left = st.left_out().unwrap();
        assert_eq!(left, tr("Not done: {}").replace("{}", "a program that is not here"));
        // Below the yes row, which stays what Enter does.
        st.confirm = Some(Confirm { acts: vec![Act::Session(Session::Restart)], title: "Restart".into(), by: st.by, voice: None, aloud: false, prior: None, left: Some(left.clone()) });
        let rows = crate::search::asked(&st, "do both").0;
        assert!(rows.len() == 2 && matches!(rows[0].act, Act::Yes) && rows[1].title == left && matches!(rows[1].act, Act::None));
        // And where the jobs run by themselves it is written out after them, whether it can be heard or not.
        let open = crate::app::body(include_str!("../hear.rs"), "pub fn open_chosen(&mut self)");
        let at = |t: &str| open.find(t).unwrap_or_else(|| panic!("{t}"));
        assert!(at("let left = self.st.left_out();") < at("self.act(a,") && at("self.act(a,") < at("self.say(&left, \"\");"));
    }
    #[test]
    fn two_failures_and_it_rests() {
        let (mut st, mut m) = state();
        let t = Instant::now();
        let mut fails = |st: &mut State, id, r| {
            st.asks(&mut m, id, "x", false, t);
            st.comes_back(&mut m, id, r, t)
        };
        assert_eq!(fails(&mut st, 1, Err(Trouble::Slow)), Some(Go::Never));
        assert_eq!((st.brain.clone(), st.brain_rests), (Brain::Trouble(Trouble::Slow), None));
        // One that he ended himself is no failure, and an answer in between begins the count again.
        fails(&mut st, 2, Err(Trouble::Stopped));
        assert_eq!((st.brain.clone(), st.brain_rests), (Brain::Rest, None));
        fails(&mut st, 3, says("yes"));
        fails(&mut st, 4, Err(Trouble::Offline));
        assert_eq!(st.brain_rests, None);
        fails(&mut st, 5, Err(Trouble::Offline));
        assert_eq!(st.brain_rests, Some(t + RESTS));
    }
    #[test]
    fn what_was_said_goes_along_for_five_minutes() {
        let mut m = Mind::default();
        let t = Instant::now();
        for (i, said) in ["one", "two", "three", "four"].iter().enumerate() {
            m.note(said, "done", t + Duration::from_secs(i as u64 * 60));
        }
        let said = |at: u64| m.recent(t + Duration::from_secs(at)).into_iter().map(|b| b.said).collect::<Vec<_>>();
        assert_eq!((said(200), said(370), said(900)), (vec!["two".to_string(), "three".into(), "four".into()], vec!["three".to_string(), "four".into()], vec![]));
    }
    #[test]
    fn what_was_only_read_does_not_go_out() {
        let (mut st, mut m) = state();
        let t = Instant::now();
        st.now = smooth_core::date::Date::new(2026, 12, 26).at(14 * 60);
        let day = st.today().add(1);
        st.todos.push(store::Todo { text: "Dentist".into(), done: false, day });
        (st.net.online, st.net.name) = (true, "Bluebell".into());
        for (said, answer) in [("what do i have tomorrow", "Dentist"), ("what wifi am i on", "Bluebell")] {
            let row = crate::search::asked(&st, said).0.swap_remove(0);
            assert!(row.title == answer && matches!(row.act, Act::Copy(_)), "{said}: {}", row.title);
            m.did(said, &row, t);
            assert!(m.before.is_empty(), "{said}");
        }
        // What was done does, but for a file.
        let row = |icon| Hit { title: "Pause".into(), sub: String::new(), icon, kind: "", act: Act::Do(vec![]), more: vec![], score: 0 };
        m.did("pause", &row(IconRef::File("x".into())), t);
        m.did("", &row(IconRef::Glyph('x')), t);
        assert!(m.before.is_empty());
        m.did("pause", &row(IconRef::Glyph('x')), t);
        assert_eq!(m.recent(t), [Before { said: "pause".into(), done: "Pause".into() }]);
    }
    #[test]
    fn a_hand_in_between_stops_what_would_start_by_itself() {
        let t = Instant::now();
        for hand in [false, true] {
            let (mut st, mut m) = state();
            // Before the question it changes nothing.
            m.by_hand();
            st.asks(&mut m, 1, "do the thing", true, t);
            if hand {
                m.by_hand();
            }
            let a = Answer { deeds: vec![Deed::Volume(20)], ..Default::default() };
            // The row is there all the same, and waits for his Enter.
            assert_eq!(st.comes_back(&mut m, 1, Ok(a), t), Some(if hand { Go::Wait } else { Go::Now }));
            assert!(matches!(st.brain, Brain::Answer { done: false, .. }));
        }
        // Every key, click and menu goes through here.
        assert!(crate::app::body(include_str!("../hear.rs"), "pub fn wait(&mut self)").contains("self.mind.by_hand();"));
    }
    #[test]
    fn a_stop_ends_the_row() {
        let (mut st, mut m) = state();
        let t = Instant::now();
        let (a, b) = (st.new_job(&mut m, "compare the two ferries", t), st.new_job(&mut m, "read the tide table", t));
        assert_eq!((a, b, st.pill()), (1, 2, Pill::Work));
        st.work_news(Work::Began(a), t);
        assert_eq!((st.job().map(|j| j.id), st.work[1].step.as_str()), (Some(a), ""), "the other one waits");
        st.stop_job(a);
        assert_eq!(st.job().map(|j| j.id), Some(b));
        // What still comes from it changes nothing, and brings nothing back.
        for w in [Work::Step(a, "Thinking".into()), Work::Done(a, Err(Trouble::Stopped)), Work::Done(a, Ok("late".into()))] {
            assert_eq!(st.work_news(w, t), None);
        }
        st.stop_job(b);
        assert_eq!((st.work.len(), st.pill()), (0, Pill::Idle));
        assert_eq!(st.new_job(&mut m, "again", t), 3, "no number is given twice");
    }
    #[test]
    fn a_finished_job_stays_until_it_was_seen() {
        let (mut st, mut m) = state();
        let t = Instant::now();
        let id = st.new_job(&mut m, "compare the two ferries", t);
        st.work_news(Work::Step(id, "Reading tides.txt".into()), t);
        assert_eq!((st.job().unwrap().step.as_str(), st.unread_answer()), ("Reading tides.txt", false));
        assert_eq!(st.work_news(Work::Done(id, Ok("The red one".into())), t), Some(id));
        assert_eq!(st.work_news(Work::Done(id, Err(Trouble::Other)), t), None, "the last word is the last word");
        // A panel that was opened for something else takes nothing away.
        st.drop_read();
        assert!(st.unread_answer() && st.pill() == Pill::Work);
        // Seen: the pill is free again, and the answer stays for as long as the panel does.
        assert!(st.answer_seen() && !st.answer_seen());
        assert_eq!((st.pill(), st.work.len()), (Pill::Idle, 1));
        st.drop_read();
        assert!(st.work.is_empty());
    }
    #[test]
    fn a_job_that_failed_is_not_called_done() {
        let job = |answer| Job { id: 1, said: "compare the two ferries".into(), since: Instant::now(), step: "Thinking".into(), answer, seen: false };
        assert_eq!(went(&job(None)), None);
        let done = went(&job(Some(Ok("The red one".into())))).unwrap();
        assert!(done.contains("compare the two ferries") && !done.contains("The red one"));
        assert_eq!(went(&job(Some(Err(Trouble::Slow)))).as_deref(), Some(tr("It took longer than 15 minutes, so it was ended")));
        assert_eq!(went(&job(Some(Err(Trouble::Offline)))).as_deref(), Some(trouble(Trouble::Offline)));
    }
    #[test]
    fn a_long_job_is_told_by_its_first_words() {
        assert_eq!(first_words(" read  the tide\ntable "), "read the tide table");
        let long = first_words("compare the two ferries across the river and tell me which one is cheaper");
        assert!(long.chars().count() <= 41 && long.ends_with("ferries across the…"), "{long}");
        assert!(first_words(&"ا".repeat(90)).chars().count() == 41);
    }
}
