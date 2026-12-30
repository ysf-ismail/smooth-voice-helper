//! His planner (Pulse) in the bar: when it is read, what is said of it, what is ticked, and what the helper was asked to
//! change in it. The words are in `core::pulse`, the way to it in `platform::pulse`. Off unless `[home] pulse` says so.
//!
//! No voice is known here. So anybody may ask what stands in the plan and tick what is done, and everything spoken that
//! adds, changes, takes back or deletes waits for Enter or a click, also after a click (`acts::check::fate`). Deleting asks
//! once more.
//!
//! While Pulse runs on this laptop it says itself when something is new, so the plan is read then and not every few minutes.
use crate::app::App;
use crate::jobs::Msg;
use crate::state::*;
use crate::views::topic;
use smooth_core::i18n::tr;
use smooth_core::pulse::edit::{self, Edits, Wish};
use smooth_core::pulse::{self, Ask, Data};
use smooth_core::speech::What as Aloud;
use smooth_platform::pulse as helper;
use std::time::{Duration, Instant};

/// How often it is read by itself, and how old it may be when he asks.
const RESTS: Duration = Duration::from_secs(300);
const FRESH: Duration = Duration::from_secs(15);
/// So long after a change of the bar "undo that" means the planner.
const JUST: Duration = Duration::from_secs(120);

/// A place in Pulse to be opened in the browser.
#[derive(Clone, Debug, PartialEq)]
pub enum Page {
    Today,
    #[allow(dead_code)] // Pulse tasks are not on the bar yet.
    Task(String),
    Block(String),
}
/// Its address. An id that could say something else in an address opens the day instead.
pub fn page(p: &Page) -> String {
    let plain = |id: &str| !id.is_empty() && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_');
    let part = match p {
        Page::Task(id) if plain(id) => format!("task={id}"),
        Page::Block(id) if plain(id) => format!("block={id}"),
        _ => "today".into(),
    };
    format!("http://localhost:4870/#{part}")
}

/// What the bar knows of it.
#[derive(Default)]
pub struct Plan {
    pub data: Option<Data>,
    /// Why the last reading brought nothing: a word of the helper.
    pub off: String,
    /// A block that was clicked on the desktop and how it was set, while that is being written. It is shown so at once.
    pub ticking: Option<(String, bool)>,
    /// When the bar last changed something in it.
    changed: Option<Instant>,
    /// What the bar wrote last, a tick too: that is what Pulse takes back. `None` where it is not known.
    last: Option<String>,
}
/// What the app keeps while the helper is at it.
#[derive(Default)]
pub struct Reads {
    asked: Option<Instant>,
    busy: bool,
    /// A question that was heard and is answered when the reading is back, and whether it was heard as a whole order of
    /// somebody who may give it: only then is a tick of it written without a hand.
    owed: Option<(String, bool)>,
    /// What is being written.
    writing: Option<Writing>,
    /// The reading that is under way began before a tick was written, so it is read once more.
    old: bool,
    /// The question that waits in Pulse for something new.
    watch: Option<helper::Watch>,
    /// Something is new and could not be read yet: a game, or the lock.
    stale: bool,
}
/// What is said when it is written: ticks in the words of a tick, anything else in those of a change.
struct Writing {
    done: String,
    edit: bool,
    undo: bool,
    arabic: bool,
}

impl Reads {
    fn owe(&mut self, said: &str, may: bool) {
        self.owed = Some((said.into(), may));
    }
    /// A hand has done something, or the microphone is shut: what was heard before is not done any more.
    pub fn cancel(&mut self) {
        self.owed = None;
    }
    /// The line says this now.
    fn line_is(&mut self, line: &str) {
        if self.owed.as_ref().is_some_and(|o| o.0 != line) {
            self.owed = None;
        }
    }
    /// What is still owed for this line.
    fn due(&mut self, line: &str) -> Option<(String, bool)> {
        self.owed.take().filter(|o| o.0 == line)
    }
}
/// Whether what was owed is carried out now with no Enter and no click.
fn by_itself(act: &Act, may: bool) -> bool {
    may && matches!(act, Act::Planner(..))
}

impl Plan {
    /// Something was sent to be written, and this came of it.
    fn wrote(&mut self, w: &Writing, ok: bool, why: &str) {
        match (ok, why) {
            (true, _) => self.last = (!w.undo).then(|| w.done.trim_end_matches('.').to_string()),
            // It may be saved or not, so the last one is not known.
            (false, "" | "unsure") => self.last = None,
            _ => {}
        }
    }
}

/// Why there is nothing to tell.
fn sorry(why: &str) -> &'static str {
    match why {
        "" => tr("Checking your planner…"),
        "off" => tr("Pulse isn't running on this laptop"),
        "old" => tr("This Pulse can't be read from here yet. It needs its newest version"),
        _ => tr("I couldn't read your planner"),
    }
}
/// Why nothing was ticked.
fn unwritten(why: &str) -> &'static str {
    match why {
        "off" => tr("Pulse isn't running on this laptop, so nothing was ticked"),
        "old" => tr("This Pulse can't be ticked from here yet, so nothing was ticked"),
        // It was sent, or may have been, and no clear answer came: it may well be saved.
        "" | "unsure" => tr("I don't know if it was ticked, check Pulse"),
        _ => tr("Pulse said no, so nothing was ticked"),
    }
}

/// Why nothing was changed.
fn unchanged(why: &str) -> &'static str {
    match why {
        "off" => tr("Pulse isn't running on this laptop, so nothing was changed"),
        "old" => tr("This Pulse can't be changed from here yet, so nothing was changed"),
        "" | "unsure" => tr("I don't know if it was changed, check Pulse"),
        _ => tr("Pulse said no, so nothing was changed"),
    }
}

impl State {
    /// Whether the helper may be asked for changes in it. What it writes down is a row that waits for a hand.
    pub fn may_change_plan(&self) -> bool {
        self.cfg.home.pulse
    }
    /// What stands in it, for a question that is about it and may change it.
    pub fn planner_items(&self, said: &str) -> String {
        match &self.plan.data {
            Some(d) if self.may_change_plan() && pulse::about(said, d) => edit::items(d, self.now),
            _ => String::new(),
        }
    }
    /// Whether it is an order to change it that needs the helper: then Enter asks it, and not the web.
    pub fn plan_order(&self, text: &str) -> bool {
        self.may_change_plan() && edit::orders(text) && !smooth_core::deed::refused(text) && self.plan.data.as_ref().is_some_and(|d| pulse::about(text, d))
    }
    /// What becomes of the changes the helper wrote for this sentence, in the plan as it is now.
    pub fn changed(&self, wishes: &[Wish], said: &str) -> Result<Edits, String> {
        let none = Data::default();
        let mut e = edit::edits(wishes, self.plan.data.as_ref().unwrap_or(&none), self.now, smooth_core::speech::in_arabic(said))?;
        // It says what is taken back. Where that is not known it says so, and asks once more.
        if wishes.contains(&Wish::Undo) {
            e.will = match &self.plan.last {
                Some(what) => tr("Take back: {}").replace("{}", what),
                None => format!("{} ({})", e.will, tr("the bar doesn't know which one that was")),
            };
            e.asks |= self.plan.last.is_none();
        }
        Ok(e)
    }
    /// The question this is, if it is one about his planner.
    fn planner_ask(&self, text: &str) -> Option<Ask> {
        if !self.cfg.home.pulse {
            return None;
        }
        let none = Data::default();
        pulse::read(text.trim(), self.plan.data.as_ref().unwrap_or(&none))
    }
    /// The sentence for it, and what Enter does with it.
    pub fn planned(&self, text: &str) -> Option<(String, Act)> {
        if self.cfg.home.pulse && edit::undoes(text, self.plan.changed.is_some_and(|t| t.elapsed() < JUST)) {
            return self.changed(&[Wish::Undo], text).ok().map(|e| (e.will.clone(), Act::Planned(e)));
        }
        let ask = self.planner_ask(text)?;
        let Some(d) = &self.plan.data else {
            return Some((sorry(&self.plan.off).into(), Act::None));
        };
        let title = pulse::answer(&ask, d, self.now, text);
        let act = match &ask {
            // Only out of today's plan.
            Ask::Tick { on, words } if d.day == pulse::today(self.now).key() => match pulse::resolve(*on, words, d, self.now, smooth_core::speech::in_arabic(text)) {
                Ok((changes, names)) => Act::Planner(*on, serde_json::Value::Array(changes).to_string(), names),
                Err(_) => Act::Copy(title.clone()),
            },
            _ => Act::Copy(title.clone()),
        };
        Some((title, act))
    }
    /// The facts that go to the helper with a question about his plan; empty for every other one.
    pub fn planner_facts(&self, said: &str) -> String {
        match &self.plan.data {
            Some(d) if self.cfg.home.pulse && pulse::about(said, d) => pulse::facts(d, self.now),
            _ => String::new(),
        }
    }
    /// The blocks of today, for the line and the words in the pill at the top.
    pub fn planner_day(&mut self) {
        if !self.cfg.home.pulse {
            if self.plan.data.take().is_some() {
                self.day_blocks.clear();
            }
            return;
        }
        let today = pulse::today(self.now);
        if let Some(d) = &self.plan.data {
            self.day_blocks = if d.day == today.key() { pulse::day_blocks(d, today) } else { vec![] };
        }
    }
}

impl App {
    /// Never in a game, on the lock, or where the program only tries itself.
    fn may_plan(&self) -> bool {
        self.st.cfg.home.pulse && !self.run.hands_off && !self.locked && !self.playing
    }
    fn planner_read(&mut self, older: Duration) {
        // While something is written, what is read may be the plan from before it. It is read again right after.
        if !self.may_plan() || self.reads.busy || self.reads.writing.is_some() || self.reads.asked.is_some_and(|t| t.elapsed() < older) {
            return;
        }
        self.reads.asked = Some(Instant::now());
        let post = self.link.post(|line| Msg::Planner(false, line));
        self.reads.busy = helper::ask(r#"{"op":"read"}"#.into(), post);
    }
    /// Once a minute, and when he is back from the lock.
    pub fn planner_minute(&mut self) {
        self.st.planner_day();
        if !self.st.cfg.home.pulse {
            self.reads.watch = None;
            return;
        }
        // The new day is not waited for.
        let old = self.st.plan.data.as_ref().is_some_and(|d| !d.holds(self.st.now));
        let told = self.reads.watch.is_some() && self.st.plan.data.as_ref().is_some_and(|d| d.rev >= 0);
        if self.reads.stale {
            self.planner_read(Duration::ZERO);
        } else if old {
            self.planner_read(FRESH);
        } else if !told {
            self.planner_read(RESTS);
        }
        if self.reads.watch.is_none() {
            self.planner_watch();
        }
    }
    /// Pulse is asked to say when its plan is another one than what is known here.
    fn planner_watch(&mut self) {
        if !self.st.cfg.home.pulse || self.run.hands_off {
            return;
        }
        let since = self.st.plan.data.as_ref().map_or(-1, |d| d.rev);
        self.reads.watch = Some(helper::watch(since, self.link.post(Msg::PlanNews)));
    }
    /// It said so. A number that is lower than the old one is new as well: Pulse was started again.
    pub fn planner_changed(&mut self, rev: Option<i64>) {
        self.reads.watch = None;
        // Nobody there: the next minute asks again.
        let Some(rev) = rev else { return };
        if self.st.plan.data.as_ref().is_some_and(|d| d.rev == rev) {
            return self.planner_watch();
        }
        self.reads.stale = true;
        self.planner_read(Duration::ZERO);
    }
    /// The line in Ask says something else: what is about the planner reads it at once.
    pub fn planner_line(&mut self) {
        let line = self.st.draft(Field::Search).trim();
        self.reads.line_is(line);
        let about = self.st.planner_ask(line).is_some() || !self.st.planner_facts(line).is_empty();
        if about {
            self.planner_read(FRESH);
        }
    }
    /// A sentence was heard. Whether it is about the planner, and then it is answered here: now, or when the reading is back.
    pub fn planner_heard(&mut self, said: &str, whole: bool) -> bool {
        let Some((title, _)) = self.st.planned(said) else { return false };
        if self.reads.busy && !matches!(self.ears.chosen, Some(Act::Planner(..) | Act::Planned(_))) {
            let may = whole && self.may_do();
            self.reads.owe(said.trim(), may);
        } else if self.may_do() && self.st.confirm.is_none() && !matches!(self.ears.chosen, Some(Act::Planner(..) | Act::Planned(_))) {
            self.speak(Aloud::Reply(title));
        }
        true
    }
    /// Ticks, through Pulse on this laptop. What is said of it comes when it is written.
    pub fn planner_write(&mut self, on: bool, changes: String, names: Vec<String>) {
        // One at a time: what is said of it belongs to these names.
        if !self.may_plan() || self.reads.writing.is_some() {
            return;
        }
        let said = self.st.draft(Field::Search).trim().to_string();
        let post = self.link.post(|line| Msg::Planner(true, line));
        if helper::ask(format!(r#"{{"op":"write","changes":{changes}}}"#), post) {
            self.reads.writing = Some(Writing { done: pulse::done(on, &names, &said), edit: false, undo: false, arabic: smooth_core::speech::in_arabic(&said) });
        }
    }
    /// What the helper was asked to change in it, or the last change taken back. What has to be asked about was asked about before.
    pub fn planner_edit(&mut self, e: Edits) {
        if !self.may_plan() {
            return;
        }
        if self.reads.writing.is_some() {
            return self.say(tr("I'm still at the last change, so nothing was changed"), "");
        }
        let arabic = smooth_core::speech::in_arabic(self.st.draft(Field::Search));
        let undo = e.changes.contains(r#""kind":"undo""#);
        let post = self.link.post(|line| Msg::Planner(true, line));
        // A second Enter would put the same thing in twice.
        self.close(true);
        if helper::ask(format!(r#"{{"op":"write","changes":{}}}"#, e.changes), post) {
            self.reads.writing = Some(Writing { done: e.did, edit: true, undo, arabic });
        }
    }
    /// A click on a tick of the desktop: shown at once, written through the same way as any tick, one at a time.
    pub(crate) fn planner_tick(&mut self, id: String, title: String, on: bool) {
        if self.reads.writing.is_some() {
            return;
        }
        let changes = serde_json::json!([{ "kind": "block", "id": id, "on": on }]).to_string();
        self.planner_write(on, changes, vec![title]);
        if self.reads.writing.is_some() {
            self.st.plan.ticking = Some((id, on));
        } else if self.may_plan() {
            self.say(unwritten("off"), "");
        }
    }
    /// Pulse in the browser.
    pub(crate) fn planner_open(&mut self, p: Page) {
        let at = self.keyboard();
        self.act(crate::state::Act::Url(page(&p)), at);
    }
    /// What came of a click on the desktop: the tick stays, or goes back with a short word why.
    fn planner_ticked(&mut self, id: String, on: bool, line: &str) {
        let answer: serde_json::Value = serde_json::from_str(line.trim()).unwrap_or_default();
        if answer["ok"] != true {
            return self.say(unwritten(answer["why"].as_str().unwrap_or_default()), "");
        }
        if let Some(b) = self.st.plan.data.as_mut().and_then(|d| d.blocks.iter_mut().find(|b| b.id == id)) {
            b.done = on;
        }
        self.st.planner_day();
        // He sees the tick where he clicked; the planet does not jump up over the list for it.
        self.looks_quiet();
        self.reads.old = self.reads.busy;
        self.planner_read(Duration::ZERO);
    }
    pub fn planner_news(&mut self, wrote: bool, line: String) {
        if wrote {
            let ticking = self.st.plan.ticking.take();
            let Some(w) = self.reads.writing.take() else { return };
            let answer: serde_json::Value = serde_json::from_str(line.trim()).unwrap_or_default();
            let (ok, why) = (answer["ok"] == true, answer["why"].as_str().unwrap_or_default());
            self.st.plan.wrote(&w, ok, why);
            if let Some((id, on)) = ticking {
                return self.planner_ticked(id, on, &line);
            }
            let mut told: String = match (ok, w.edit) {
                (true, _) => format!("{}{}", w.done, if w.edit { "." } else { "" }),
                (false, true) => unchanged(why).into(),
                (false, false) => unwritten(why).into(),
            };
            if ok && w.undo && (answer["kept"] == true || answer["changed"].as_array().is_none_or(|v| v.is_empty())) {
                told = tr("Something was changed again since then, and that was left alone. Check Pulse").into();
            }
            if ok && w.edit {
                self.st.plan.changed = (!w.undo).then(Instant::now);
                let over: Vec<&str> = answer["overlaps"].as_array().into_iter().flatten().filter_map(|o| o.as_str()).collect();
                told += &edit::clash(&over, w.arabic);
            }
            self.say(&told, if ok && w.edit && !w.undo { tr("Say “undo” and press Enter to take it back") } else { "" });
            self.speak(Aloud::Reply(told));
            self.planner_read(Duration::ZERO);
            return;
        }
        self.reads.busy = false;
        if std::mem::take(&mut self.reads.old) {
            return self.planner_read(Duration::ZERO);
        }
        match pulse::parse(&line) {
            Ok(d) => {
                let rev = d.rev;
                (self.st.plan.data, self.st.plan.off, self.reads.stale) = (Some(d), String::new(), false);
                // From here on Pulse says when there is something new. One that gives no number is read as before.
                if rev >= 0 {
                    self.planner_watch();
                }
            }
            // What was read before stays, with its own day on it.
            Err(why) => self.st.plan.off = why,
        }
        self.st.planner_day();
        self.dirty |= topic::PILL;
        if self.panel() != Some(&What::Ask) {
            self.reads.cancel();
            return;
        }
        self.rows_anew();
        self.dirty |= topic::SEARCH;
        let Some((said, may)) = self.reads.due(self.st.draft(Field::Search).trim()) else { return };
        let Some((title, act)) = self.st.planned(&said) else { return };
        if !self.may_do() {
            return;
        }
        if by_itself(&act, may) {
            self.chosen(act, title);
        } else {
            self.speak(Aloud::Reply(title));
        }
    }
}

/// Something the bar has written a moment ago, for a test elsewhere.
#[cfg(test)]
pub fn just_wrote(st: &mut State, what: &str) {
    (st.plan.changed, st.plan.last) = (Some(Instant::now()), Some(what.into()));
}
#[cfg(test)]
pub use tests::state as sample;

#[cfg(test)]
mod tests {
    use super::*;
    use smooth_core::date::Date;

    pub fn state() -> State {
        let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, polish: false };
        let mut st = State::new(Default::default(), look);
        st.cfg.home.pulse = true;
        st.now = Date::new(2027, 5, 12).at(17 * 60);
        let line = r#"{"ok":true,"day":"2027-05-12","blocks":[{"id":"b1","date":"2027-05-12","start":"17:40","end":"18:40","subject":"ge","name":"Geometry","title":"Video 1"}],
            "tasks":[{"id":"t1","title":"Choir","date":"2027-05-12","time":"17:15","repeats":true}],
            "subjects":[{"id":"ge","name":"Geometry"}],
            "prayers":{"times":{"fajr":"05:35","dhuhr":"13:00","asr":"16:20","maghrib":"19:05","isha":"20:18"},"done":["fajr"]},
            "exams":[{"subject":"ge","name":"Geometry","date":"2027-05-24","time":"15:45","parts":["L1"],"over":[]}]}"#;
        st.plan.data = Some(pulse::parse(&line.replace('\n', " ")).unwrap());
        st
    }

    #[test]
    fn his_questions_are_rows_and_a_tick_is_one_too() {
        let st = state();
        let (title, act) = st.planned("what prayers did I miss today").unwrap();
        assert_eq!(title, "You missed Dhuhr. Asr is still open.");
        assert!(matches!(act, Act::Copy(t) if t == title));
        let (title, act) = st.planned("tick video 1 geometry").unwrap();
        assert_eq!(title, "Tick Geometry video 1");
        assert!(matches!(&act, Act::Planner(true, changes, names) if changes == r#"[{"kind":"block","id":"b1","on":true}]"# && names == &["Geometry video 1"]));
        assert!(!crate::acts::check::needs_yes(&act));
        let (rows, sure) = crate::search::asked(&st, "tick video 1 geometry");
        assert!(matches!(rows[0].act, Act::Planner(..)) && !sure, "{}", rows[0].title);
        assert_eq!(crate::search::asked(&st, "did I pray fajr").0[0].title, "Yes, Fajr is ticked.");
    }

    #[test]
    fn enter_on_a_change_of_his_plan_asks_the_helper_and_not_the_web() {
        let mut st = state();
        st.cfg.ai.brain = true;
        let first = |st: &State, q: &str| crate::search::asked(st, q).0[0].act.clone();
        for q in ["Move my 5 PM study block today to 9 PM", "add a geometry lecture tomorrow at 6", "please push the exam revision to friday", "انقل محاضرة الساعة اربعة لبكرة"] {
            assert!(matches!(first(&st, q), Act::AskHere(_)), "{q}");
        }
        // Not about his plan, or no order: the web as before.
        for q in ["add oil to the engine", "best way to study at night", "move to germany as a student"] {
            assert!(!matches!(first(&st, q), Act::AskHere(_)), "{q}");
        }
        st.cfg.home.pulse = false;
        assert!(!matches!(first(&st, "Move my 5 PM study block today to 9 PM"), Act::AskHere(_)));
    }

    #[test]
    fn it_is_off_unless_he_switches_it_on() {
        let mut st = state();
        assert!(!st.planner_facts("am I ready for the geometry exam").is_empty());
        assert!(st.planner_facts("what is the capital of France").is_empty());
        st.planner_day();
        assert_eq!(st.day_blocks.len(), 1);
        st.cfg.home.pulse = false;
        assert!(st.planned("what prayers did I miss today").is_none());
        st.planner_day();
        assert!(st.day_blocks.is_empty() && st.plan.data.is_none());
        assert!(!smooth_core::config::Config::default().home.pulse);
    }

    /// No Pulse, or one without the door for the bar: it says so and nothing else, and his own to-dos are as they were.
    #[test]
    fn without_pulse_nothing_false_is_said() {
        let mut st = state();
        st.plan.data = None;
        for (why, says) in [("", "Checking your planner…"), ("off", "Pulse isn't running on this laptop"), ("old", "This Pulse can't be read from here yet. It needs its newest version"), ("bad", "I couldn't read your planner")] {
            st.plan.off = why.into();
            let (title, act) = st.planned("what's next").unwrap();
            assert!(title == says && matches!(act, Act::None), "{title}");
        }
        st.planner_day();
        assert!(st.day_blocks.is_empty() && st.planner_facts("am I ready for the geometry exam").is_empty());
        let day = st.today();
        st.todos = vec![smooth_core::store::Todo { text: "Buy milk".into(), done: true, day }];
        assert_eq!(st.grows(), crate::looks::Grows { done: 1, total: 1, of: crate::looks::Of::Own });
        assert_eq!(crate::todo::rows(&st).len(), 1);
    }

    /// Whoever is in the room: reading and ticking, and nothing else without a hand.
    #[test]
    fn a_voice_nobody_knows_reads_and_ticks_and_changes_nothing() {
        use crate::acts::check::{for_anybody, needs_yes};
        let st = state();
        let tick = st.planned("tick video 1 geometry").unwrap().1;
        assert!(matches!(tick, Act::Planner(..)) && for_anybody(&tick));
        let wish = |plan: &str| smooth_core::reply::read(&format!(r#"{{"plan":{plan}}}"#), st.now).unwrap().plan;
        for (plan, asks) in [
            (r#"[{"do":"change","id":"b1","start":"19:10"}]"#, false),
            (r#"[{"do":"add_task","title":"Buy milk","date":"2027-05-13"}]"#, false),
            (r#"[{"do":"delete","id":"b1"}]"#, true),
        ] {
            let act = Act::Planned(st.changed(&wish(plan), "do it").unwrap());
            assert!(!for_anybody(&act), "{plan}");
            assert_eq!(needs_yes(&act), asks, "{plan}");
        }
        let undo = st.planned("undo the last change in my planner").unwrap().1;
        assert!(matches!(undo, Act::Planned(_)) && !for_anybody(&undo));
        // Its one gate is the one of every other order.
        assert!(crate::app::body(include_str!("hear.rs"), "pub fn chosen(&mut self").contains("match fate(&act, self.st.by, self.st.voice) {"));
    }

    #[test]
    fn a_tick_that_was_not_a_whole_order_waits_for_enter() {
        let act = state().planned("tick video 1 geometry").unwrap().1;
        let mut reads = Reads::default();
        for may in [false, true] {
            reads.owe("tick video 1 geometry", may);
            let (_, kept) = reads.due("tick video 1 geometry").unwrap();
            assert_eq!(by_itself(&act, kept), may);
        }
        let heard = crate::app::body(include_str!("planner.rs"), "pub fn planner_heard(");
        assert!(heard.contains("let may = whole && self.may_do();") && heard.contains("self.reads.owe(said.trim(), may);"));
        assert!(include_str!("hear.rs").contains("self.planner_heard(&t, whole)"));
        let news = crate::app::body(include_str!("planner.rs"), "pub fn planner_news(");
        assert!(news.contains("if by_itself(&act, may) {") && news.matches("self.chosen(").count() == 1);
    }

    #[test]
    fn a_hand_in_between_stops_a_tick_that_is_still_owed() {
        let mut reads = Reads::default();
        reads.owe("tick video 1 geometry", true);
        reads.cancel();
        assert!(reads.due("tick video 1 geometry").is_none());
        assert!(crate::app::body(include_str!("hear.rs"), "pub fn wait(&mut self)").contains("self.reads.cancel();"));
        // A game does not always shut the microphone by itself, so it says so.
        let app = include_str!("app.rs");
        let game = &app[app.find("if playing != self.playing {").unwrap()..];
        assert!(game[..game.find("self.forget_claude();").unwrap()].contains("self.wait();"));
        // What is heard now is owed after the microphone is shut, not before.
        let code = crate::app::body(include_str!("hear.rs"), "fn any_sentence(");
        assert!(code.find("self.hush();").unwrap() < code.find("self.planner_heard(").unwrap());
    }

    #[test]
    fn a_tick_that_comes_under_enter_by_itself_is_not_for_an_enter_on_its_way() {
        let mut st = state();
        let data = st.plan.data.take();
        let before = crate::search::asked(&st, "tick video 1 geometry").0[0].act.clone();
        st.plan.data = data;
        let after = crate::search::asked(&st, "tick video 1 geometry").0[0].act.clone();
        assert!(matches!(after, Act::Planner(..)));
        assert!(crate::search::came_under(Some(&before), Some(&after)));
        assert!(crate::search::came_under(Some(&Act::Copy("x".into())), Some(&after)));
        assert!(!crate::search::came_under(Some(&after), Some(&after)));
        assert!(crate::app::body(include_str!("planner.rs"), "pub fn planner_news(").contains("self.rows_anew();"));
    }

    #[test]
    fn a_click_on_the_desktop_writes_one_block_and_is_taken_back_if_refused() {
        let own = include_str!("planner.rs");
        let tick = crate::app::body(own, "pub(crate) fn planner_tick(");
        assert!(tick.contains("self.reads.writing.is_some()") && tick.contains("self.planner_write(on, changes, vec![title]);"));
        let ticked = crate::app::body(own, "fn planner_ticked(");
        assert!(ticked.find("answer[\"ok\"] != true").unwrap() < ticked.find("b.done = on;").unwrap());
        assert!(!ticked.contains("self.speak("), "a click is not answered aloud");
        assert_eq!(page(&Page::Today), "http://localhost:4870/#today");
        assert_eq!(page(&Page::Task("t_1".into())), "http://localhost:4870/#task=t_1");
        assert_eq!(page(&Page::Block("b-2".into())), "http://localhost:4870/#block=b-2");
        for odd in ["", "a b", "x&y=1", "../x", "a#b"] {
            assert_eq!(page(&Page::Block(odd.into())), page(&Page::Today), "{odd}");
        }
    }

    #[test]
    fn a_write_that_may_have_been_saved_is_not_called_unticked() {
        for why in ["unsure", ""] {
            assert_eq!(unwritten(why), "I don't know if it was ticked, check Pulse");
        }
        assert!(unwritten("off").ends_with("nothing was ticked"));
    }

    #[test]
    fn what_came_from_the_planner_goes_with_that_question_only() {
        use crate::acts::claude::{chose, tried};
        let mut st = state();
        // The answer of the helper to a question that took facts along is not remembered; any other is.
        assert_eq!(tried(&mut st, "am I ready for the geometry exam", "You missed Dhuhr, and Geometry is in twelve days."), 0);
        assert_eq!(tried(&mut st, "what is the capital of France", "Paris."), 1);
        // The answers of the bar itself are rows that are only read, or one tick.
        for said in ["what prayers did I miss today", "tick video 1 geometry"] {
            let row = crate::search::asked(&st, said).0.remove(0);
            assert!(matches!(row.act, Act::Copy(_) | Act::Planner(..)));
            assert_eq!(chose(said, &row), 0);
        }
    }

    #[test]
    fn what_the_helper_wrote_for_his_plan_is_one_row_that_says_all_of_it() {
        use smooth_core::config::Maker;
        use crate::acts::check::{needs_yes, words};
        use smooth_core::reply::Answer;
        let mut st = state();
        st.cfg.ai.brain = true;
        assert!(st.may_change_plan() && st.planner_items("move video 1 geometry to ten past seven").contains("b1 | block | Wednesday 2027-05-12 17:40-18:40 | Geometry, Video 1"));
        assert!(st.planner_items("what is the capital of France").is_empty());
        let answer = |plan: &str| smooth_core::reply::read(&format!(r#"{{"plan":{plan},"say":"I moved it"}}"#), st.now).unwrap();
        let (moves, deletes, lost) = (answer(r#"[{"do":"change","id":"b1","start":"19:10"}]"#), answer(r#"[{"do":"delete","id":"b1"}]"#), answer(r#"[{"do":"delete","id":"zz"}]"#));
        let rows = |st: &mut State, a: &Answer| {
            let said = "move video 1 geometry to ten past seven";
            st.drafts.insert(Field::Search, smooth_core::edit::TextBox::new(said));
            (st.brain, st.brain_said) = (Brain::Answer { answer: a.clone(), done: false }, said.into());
            (crate::search::asked(st, said).0, crate::search::answered(st))
        };
        let (v, act) = rows(&mut st, &moves);
        let row = v.iter().find(|h| matches!(h.act, Act::Planned(_))).unwrap();
        assert_eq!(row.title, "Move Geometry, Video 1: today, 19:10 to 20:10");
        // His words speak as if it were done. They are not shown before it is.
        assert!(v.iter().all(|h| h.title != "I moved it"));
        let act = act.unwrap();
        assert!(!needs_yes(&act) && words(&st, &act).as_deref() == Some(row.title.as_str()));
        let (_, act) = rows(&mut st, &deletes);
        assert!(needs_yes(&act.unwrap()), "nothing is deleted without a yes");
        let (v, act) = rows(&mut st, &lost);
        assert!(act.is_none() && v.iter().any(|h| h.title.contains("nothing was changed") && matches!(h.act, Act::None)));
        // It is the same for both helpers, and with the switch off neither hears of it and nothing is taken.
        for maker in [Maker::Gemini, Maker::Claude] {
            st.cfg.ai.maker = maker;
            st.cfg.home.pulse = true;
            assert!(st.may_change_plan() && !maker.takes(moves.clone(), true, true).plan.is_empty() && maker.takes(moves.clone(), true, false).plan.is_empty());
            st.cfg.home.pulse = false;
            assert!(!st.may_change_plan() && st.planner_items("move video 1 geometry to ten past seven").is_empty());
        }
    }

    #[test]
    fn undo_means_the_planner_only_right_after_a_change_or_by_name() {
        let mut st = state();
        assert!(st.planned("undo that").is_none());
        // Which one that would be is not known here: it says so, and asks once more.
        let (title, act) = st.planned("undo the last change in my planner").unwrap();
        assert_eq!(title, "Undo the last change in your planner (the bar doesn't know which one that was)");
        assert!(matches!(act, Act::Planned(e) if e.changes == r#"[{"kind":"undo"}]"# && e.asks && e.will == title));
        st.plan.changed = Some(Instant::now());
        assert!(matches!(st.planned("undo that"), Some((_, Act::Planned(_)))));
        // It names what the bar wrote last. That may have been a tick, because Pulse takes that back too.
        let write = |done: &str, edit: bool, undo: bool| Writing { done: done.into(), edit, undo, arabic: false };
        let says = |st: &State| st.planned("undo that").unwrap().0;
        st.plan.wrote(&write("Moved Choir: today at 19:10", true, false), true, "");
        assert_eq!(says(&st), "Take back: Moved Choir: today at 19:10");
        st.plan.wrote(&write("Ticked Fajr.", false, false), true, "");
        assert_eq!(says(&st), "Take back: Ticked Fajr");
        // Pulse said no: it is still that one. No clear answer, or it was taken back: nobody knows.
        st.plan.wrote(&write("Added Milk", true, false), false, "refused");
        assert_eq!(says(&st), "Take back: Ticked Fajr");
        for (w, ok, why) in [(write("Added Milk", true, false), false, "unsure"), (write("Undid", true, true), true, "")] {
            st.plan.last = Some("x".into());
            st.plan.wrote(&w, ok, why);
            assert!(says(&st).ends_with("(the bar doesn't know which one that was)"));
        }
        let news = crate::app::body(include_str!("planner.rs"), "pub fn planner_news(");
        assert!(news.find("self.st.plan.wrote(&w, ok, why);").unwrap() < news.find("self.planner_ticked(").unwrap(), "a click on the desktop too");
        st.cfg.home.pulse = false;
        assert!(st.planned("undo my planner").is_none());
    }

    #[test]
    fn it_asks_pulse_and_not_the_clock() {
        let own = include_str!("planner.rs");
        let minute = crate::app::body(own, "pub fn planner_minute(");
        assert!(minute.contains("} else if !told {") && minute.contains("self.reads.watch = None;"));
        // One that gives no number: only the minute asks again, or it would go round and round.
        let news = crate::app::body(own, "pub fn planner_news(");
        assert!(news.contains("if rev >= 0 {\n                    self.planner_watch();"));
        let changed = crate::app::body(own, "pub fn planner_changed(");
        assert!(changed.find("self.reads.stale = true;").unwrap() < changed.find("self.planner_read(Duration::ZERO);").unwrap());
        assert!(crate::app::body(own, "fn planner_watch(").contains("|| self.run.hands_off"));
        // Changed once, and never by a row that is still there.
        let edit = crate::app::body(own, "pub fn planner_edit(");
        assert!(edit.find("self.close(true);").unwrap() < edit.find("helper::ask(").unwrap());
        assert!(include_str!("acts.rs").contains("Act::Planned(e) if e.asks => self.ask_yes(vec![Act::Planned(e)]),"));
        for why in ["unsure", ""] {
            assert_eq!(unchanged(why), "I don't know if it was changed, check Pulse");
        }
        assert!(["off", "old", "refused"].iter().all(|w| unchanged(w).ends_with("nothing was changed")));
    }

    #[test]
    fn a_tick_waits_for_the_same_checks_as_every_other_order() {
        let own = include_str!("planner.rs");
        assert!(crate::app::body(own, "fn may_plan(&self)").contains("!self.run.hands_off && !self.locked && !self.playing"));
        for head in ["fn planner_read(", "pub fn planner_write(", "pub fn planner_edit("] {
            let code = crate::app::body(own, head);
            assert!(code.find("may_plan()").unwrap() < code.find("helper::ask").unwrap(), "{head}");
        }
    }
}
