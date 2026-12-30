//! Pilot: the helper works inside a program, one small thing after the other. `see` looks, `act` does, and this goes round:
//! look, ask the helper what comes next, let `core::pilot::go` decide whether that may be done, do it, wait until the window is
//! quiet, look again.
//!
//! There is one at a time in the whole bar, on a thread of its own. Every action is judged by a look that is taken right before
//! it, also after his yes: what is not the same any more is not done. A stop counts at once, and is asked about before each
//! single action.
pub mod act;
mod excel;
pub mod see;
pub(crate) mod watch;

use crate::brain::{Helper, Setup, Trouble};
use crate::image::Pixels;
use crate::{keys, util, wins, Post};
use act::{Aim, Did, Hand, ELSE};
use see::{Blind, Eyes, Seen};
use smooth_core::pilot::list::list;
use smooth_core::i18n::tr;
use smooth_core::pilot::{
    allowed, first, fits, go, in_box, in_excel, makes_folder, may_picture, not_taken, notes_page, pictured, puts_away, question, read, shown, spoils, takes_over, Answer, Do, Go, Key, Kind, Limits, Look, Over, Own, Scope, Step, Thing, Went, Why, LIMITS,
};
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::SeqCst};
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError, Sender};
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

static ORDER: AtomicU32 = AtomicU32::new(0);
static BUSY: AtomicBool = AtomicBool::new(false);
static EAR: Mutex<Option<(u32, Sender<Reply>)>> = Mutex::new(None);

/// Whether this order is still the newest one, and nobody has stopped it.
pub fn still_on(me: u32) -> bool {
    ORDER.load(SeqCst) == me
}
/// End it, from any thread. What was decided and is not done yet is not done any more.
pub fn stop() {
    ORDER.fetch_add(1, SeqCst);
    keys::PILOT.store(false, SeqCst);
    // In the middle of a line that it draws.
    act::release();
}
pub fn running() -> bool {
    BUSY.load(SeqCst)
}

/// What is told while it works. The number is the one that `start` gave.
#[derive(Clone, Debug, PartialEq)]
pub enum News {
    /// What it does, in plain words, in his language.
    Step(u32, String),
    /// Exactly this will be done after a yes. The answer: `Reply::Yes` or `No`. `true`: a menu is open there, or something else
    /// that goes away when the keyboard goes to another window.
    Ask(u32, String, bool),
    /// Something that it cannot know. The answer: `Reply::Says`.
    Choose(u32, String, Vec<String>),
    /// This program or site has to be opened. The answer: `Reply::Opened`.
    Open(u32, String),
    /// He uses the mouse or the keys, and it needs them. It waits for `Reply::GoOn`.
    Yours(u32),
    /// Always the last one.
    Done(u32, End),
}
#[derive(Clone, Debug, PartialEq)]
pub enum End {
    Done(String),
    Stuck(String),
    /// That is for his own hand.
    Own(Own),
    /// The action cannot be shown whole, so he could not know what he says yes to.
    TooLong,
    Over(Over),
    /// It cannot see the window.
    Blind(Blind),
    /// The program or page did not come.
    NoWindow,
    Trouble(Trouble),
    /// The helper did not answer in the way that was agreed, twice.
    Nonsense,
    /// He did not answer.
    NoAnswer,
    Stopped,
}
#[derive(Clone, Debug, PartialEq)]
pub enum Reply {
    Yes,
    No,
    GoOn,
    Says(String),
    /// `None`: it is not there, or may not be opened.
    Opened(Option<Goal>),
}
/// Which window to wait for.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Goal {
    pub window: isize,
    /// The path or the name of its program.
    pub exe: String,
}
/// Answer what was asked. An older one is not reached by it.
pub fn reply(me: u32, r: Reply) {
    if let Some((n, to)) = &*EAR.lock().unwrap_or_else(PoisonError::into_inner) {
        if *n == me {
            let _ = to.send(r);
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct Plan {
    pub setup: Setup,
    /// What he said, and where he is to be taken. Fixed from here on.
    pub scope: Scope,
    /// The window to begin with. 0: `scope.app` is opened first.
    pub window: isize,
}
/// How it goes on this laptop, whatever the settings say: every step that does something is shown first and waits for Enter or a
/// click, as nobody knows here whose voice asks. No picture is taken: Gemini could not be given one.
const SHOWN: Rules = Rules { limits: LIMITS, pictures: false, every_step: true, answer: Duration::from_secs(120) };
/// Begin. An older one ends. 0: the older one has not ended yet, so nothing was begun.
pub fn start(plan: Plan, post: Post<News>) -> u32 {
    stop();
    for _ in 0..40 {
        if !running() {
            break;
        }
        std::thread::sleep(Duration::from_millis(25));
    }
    if BUSY.swap(true, SeqCst) {
        return 0;
    }
    let me = ORDER.load(SeqCst);
    let (to, from) = channel();
    *EAR.lock().unwrap_or_else(PoisonError::into_inner) = Some((me, to));
    keys::PILOT.store(true, SeqCst);
    util::thread("pilot", move || {
        let _free = Free;
        let end = match Real::new(me, &plan, post.clone(), from) {
            Ok(mut w) => fly(&mut w, plan.scope, &SHOWN, plan.window == 0),
            Err(e) => e,
        };
        if still_on(me) {
            keys::PILOT.store(false, SeqCst);
        }
        post(News::Done(me, if still_on(me) { end } else { End::Stopped }));
    });
    me
}
/// Also when something in it panics.
struct Free;
impl Drop for Free {
    fn drop(&mut self) {
        BUSY.store(false, SeqCst);
    }
}

struct Rules {
    limits: Limits,
    pictures: bool,
    every_step: bool,
    /// So long an answer of his is waited for.
    answer: Duration,
}
/// All that the round needs of the world, so that it can be tried without one.
trait World {
    fn on(&self) -> bool;
    fn time(&self) -> Duration;
    /// `calm`: wait until nothing changes any more.
    fn look(&mut self, calm: bool) -> Result<(Look, u64), Blind>;
    /// Of this window alone. `None` also when it may not be read any more, or one that is never read has come to the front: that is
    /// looked at right before it is taken.
    fn picture(&mut self) -> Option<Picture>;
    fn think(&mut self, line: &str, picture: Option<&Picture>) -> Result<String, Trouble>;
    /// Whether Windows says as well that what was judged is what lies there, in the last look.
    fn meant(&mut self, a: &Aim) -> bool;
    fn act(&mut self, d: &Do, t: Option<&Thing>, real: bool, aims: &[Aim]) -> Did;
    fn tell(&self, what: Tell);
    /// Wait until he has let go of the mouse and the keys and the window is in front, for a short while: his yes was a key or a
    /// click too. `false`: he goes on.
    fn calm(&mut self) -> bool;
    /// Whether he has moved the mouse, clicked or pressed a key in the window it works in, since this was asked the last time.
    fn his(&mut self) -> bool;
    /// He has just answered, and the hand that did it does not count.
    fn forget(&mut self);
    /// Whether the same sheet of the same workbook is in front, with the same dialogs over it, as in this look. Asked without another look.
    fn same_sheet(&mut self, l: &Look) -> bool;
    /// Give the keyboard back to this one, which had it before he was asked. `false`: it does not take it.
    fn gives_back(&mut self, t: &Thing) -> bool;
    /// `None`: he said nothing for so long, or it was stopped.
    fn wait(&mut self, most: Duration) -> Option<Reply>;
    /// Go to this window as soon as it is there.
    fn go_to(&mut self, g: &Goal) -> bool;
}
enum Tell {
    Step(String),
    Ask(String, bool),
    Choose(String, Vec<String>),
    Open(String),
    Yours,
}
/// It is only ever in memory, and only until the answer to it is there.
struct Picture {
    png: Vec<u8>,
    px: Pixels,
}
impl Picture {
    fn size(&self) -> (u32, u32) {
        (self.px.w, self.px.h)
    }
    /// What is to be seen around this point, as a number. The same one means the same picture there.
    fn near(&self, x: u32, y: u32) -> u64 {
        use std::hash::{Hash, Hasher};
        const AROUND: u32 = 48;
        let mut h = std::hash::DefaultHasher::new();
        self.size().hash(&mut h);
        for y in y.saturating_sub(AROUND)..(y + AROUND).min(self.px.h) {
            let (a, b) = (x.saturating_sub(AROUND).min(self.px.w), (x + AROUND).min(self.px.w));
            self.px.bgra[((y * self.px.w + a) * 4) as usize..((y * self.px.w + b) * 4) as usize].hash(&mut h);
        }
        h.finish()
    }
    /// The same for all of it.
    fn all(&self) -> u64 {
        use std::hash::{Hash, Hasher};
        let mut h = std::hash::DefaultHasher::new();
        (self.size(), &self.px.bgra).hash(&mut h);
        h.finish()
    }
}
/// A picture for the helper, where the window says nearly nothing about itself or something is drawn in it. Never with something
/// secret on it, and of each program only after he was asked. What he said holds until the job is over.
fn photo(w: &mut impl World, r: &Rules, look: &mut (Look, u64), said: &mut HashMap<String, bool>, went: &mut Vec<Went>, waited: &mut Duration) -> Result<Option<Picture>, End> {
    let good = |l: &Look| pictured(l).is_some() && may_picture(l);
    let of = look.0.exe.to_lowercase();
    if !r.pictures || !good(&look.0) || said.get(&of) == Some(&false) {
        return Ok(None);
    }
    if !said.contains_key(&of) {
        let since = w.time();
        let why = if look.0.few() { tr("I can't read this window. May I look at a picture of it? It goes to Claude.") } else { tr("May I look at a picture of this window, so that I can draw in it? It goes to Claude.") };
        w.tell(Tell::Ask(why.into(), flees(&look.0)));
        let yes = yes(w, r)?;
        *waited += w.time().saturating_sub(since);
        said.insert(of.clone(), yes);
        if !yes {
            went.push(Went { what: "asked him for a picture of this window".into(), how: "he said no, so there is none" });
            return Ok(None);
        }
    }
    // While he was asked anything can have come up on it.
    *look = w.look(false).map_err(blind)?;
    if look.0.exe.to_lowercase() != of {
        return Ok(None);
    }
    taken(w, look)
}
/// The only place where a picture is taken. `look` is one of this moment. What was there while it was taken is known only
/// afterwards, so it is looked at once more, and with anything secret or anything new there the picture is thrown away.
fn taken(w: &mut impl World, look: &mut (Look, u64)) -> Result<Option<Picture>, End> {
    let good = |l: &Look| pictured(l).is_some() && may_picture(l);
    if !good(&look.0) {
        return Ok(None);
    }
    let p = w.picture();
    let before = look.1;
    *look = w.look(false).map_err(blind)?;
    Ok(p.filter(|_| good(&look.0) && look.1 == before))
}
/// Whether something is open there that goes when the keyboard does. A menu has no title.
fn flees(l: &Look) -> bool {
    l.dialogs.iter().any(|d| d.is_empty())
}
/// Whether he says yes to what he was just asked.
fn yes(w: &mut impl World, r: &Rules) -> Result<bool, End> {
    let yes = loop {
        match w.wait(r.answer) {
            Some(Reply::Yes) => break true,
            Some(Reply::No) => break false,
            Some(_) => {}
            None => return Err(if w.on() { End::NoAnswer } else { End::Stopped }),
        }
    };
    w.forget();
    Ok(yes)
}
/// He has the mouse or the keys. It goes on when he says so.
fn yours(w: &mut impl World, r: &Rules, waited: &mut Duration) -> Result<(), End> {
    let since = w.time();
    w.tell(Tell::Yours);
    loop {
        match w.wait(r.answer * 3) {
            Some(Reply::GoOn | Reply::Yes) => break,
            Some(Reply::No) => return Err(End::Stopped),
            Some(_) => {}
            None => return Err(if w.on() { End::NoAnswer } else { End::Stopped }),
        }
    }
    *waited += w.time().saturating_sub(since);
    w.forget();
    Ok(())
}
/// The one thing that is marked among the files.
fn marked(l: &Look) -> Option<&Thing> {
    let mut v = l.things.iter().filter(|t| t.layer == 0 && t.kind == Kind::ListItem && t.on == Some(true));
    v.next().filter(|_| v.next().is_none() && l.marked == Some(1))
}
/// The box for the name of the thing that was marked, as it was before he was asked. The question takes the keyboard, and then the box
/// goes.
struct Boxed {
    item: Thing,
    old: Thing,
    /// It was opened again, and this is the one.
    new: Option<Thing>,
    tried: bool,
}
impl Boxed {
    /// Whether the box in this look is the one that he was asked about: on the same thing, with the same in it.
    fn again(&self, l: &Look) -> Option<Thing> {
        let same = |a: &Thing, b: &Thing| a.name == b.name && a.real == b.real;
        let on = marked(l).is_some_and(|t| t.id == self.item.id && same(t, &self.item));
        l.things.iter().find(|t| on && in_box(l, t) && same(t, &self.old) && t.value == self.old.value).cloned()
    }
}
/// What is done before the helper is asked, if there is something. Only what needs no yes.
fn by_itself(l: &Look, scope: &Scope, number: impl Fn(usize) -> Option<usize>, thing: impl Fn(usize) -> Option<usize>) -> Option<Step> {
    let act = match first(l, scope)? {
        Ok(i) => Do::Press(number(i)?),
        Err(k) => Do::Key(k),
    };
    (go(&act, false, l, scope, thing) == Go::Now).then_some(Step { act, risky: false })
}

/// What an action was meant for when it was answered: the thing itself, not its number.
fn find(old: &Look, now: &Look, place: Option<usize>) -> Option<usize> {
    let t = old.things.get(place?)?;
    now.things.iter().position(|n| n.id == t.id && n.kind == t.kind && n.name == t.name && n.layer == t.layer)
}

fn fly(w: &mut impl World, mut scope: Scope, r: &Rules, open_first: bool) -> End {
    if open_first {
        let name = scope.app.clone();
        if let Err(e) = open(w, r, &name) {
            return e;
        }
    }
    let (mut went, mut rounds, mut still, mut waited) = (Vec::<Went>::new(), 0, 0, Duration::ZERO);
    let mut last: Option<(Do, bool)> = None;
    // How the window looked before something was drawn. What came of that is only in the next picture.
    let mut drew: Option<u64> = None;
    // So often it makes room to write before it asks. After that the helper has to find a way.
    let mut rooms = 3;
    // The last question, and how often it came in a row without anything having changed since.
    let mut asked = (String::new(), 0);
    let mut pictures = HashMap::new();
    let mut look = match w.look(true) {
        Ok(l) => l,
        Err(b) => return blind(b),
    };
    'round: loop {
        if !w.on() {
            return End::Stopped;
        }
        if let Some(o) = r.limits.over(rounds, w.time().saturating_sub(waited), still) {
            return End::Over(o);
        }
        rounds += 1;
        notes_page(&mut look.0, &mut scope);
        let own = (rooms > 0).then(|| list(&look.0)).and_then(|s| by_itself(&look.0, &scope, |i| s.shown.iter().position(|x| *x == i).map(|n| n + 1), |n| s.thing(n)));
        let picture = match own.is_none().then(|| photo(w, r, &mut look, &mut pictures, &mut went, &mut waited)) {
            None => None,
            Some(Ok(p)) => p,
            Some(Err(e)) => return e,
        };
        // It may have been looked at anew since.
        notes_page(&mut look.0, &mut scope);
        look.0.picture = picture.as_ref().map(Picture::size);
        if let (Some(was), Some(p)) = (drew.take(), &picture) {
            still = if p.all() == was { still + 1 } else { 0 };
            if still == 0 {
                asked.1 = 0;
            }
            if let Some(e) = went.last_mut().filter(|e| still > 0 && e.how == "done") {
                e.how = "nothing changed";
            }
            if let Some(o) = r.limits.over(0, Duration::ZERO, still) {
                return End::Over(o);
            }
        }
        let seen = list(&look.0);
        let ask = question(&scope, &went, &seen.text, picture.as_ref().and_then(|_| pictured(&look.0)));
        let mut answer = own.map(|s| {
            rooms -= 1;
            let why = if s.act == Do::Key(Key::Ctrl('t')) { tr("opening a new tab") } else { tr("making a new page") };
            Answer::Do { steps: vec![s], why: why.into() }
        });
        for turn in 0..2 {
            if answer.is_some() {
                break;
            }
            let line = if turn == 0 { ask.clone() } else { "That was not one line of JSON with exactly the agreed fields. Answer the last message once more.".to_string() };
            match w.think(&line, picture.as_ref().filter(|_| turn == 0)) {
                Ok(t) => {
                    if let Ok(a) = read(&t) {
                        answer = Some(a);
                        break;
                    }
                }
                Err(t) => return if w.on() { End::Trouble(t) } else { End::Stopped },
            }
        }
        // Of the picture only a number for each point that was named stays. The picture itself is gone from here on.
        let near = |d: &Do, p: &Picture| d.spots().into_iter().map(|(x, y)| p.near(x, y)).collect::<Vec<u64>>();
        let points: Vec<Vec<u64>> = match (&answer, &picture) {
            (Some(Answer::Do { steps, .. }), Some(p)) => steps.iter().map(|s| near(&s.act, p)).collect(),
            _ => vec![],
        };
        drop(picture);
        if !w.on() {
            return End::Stopped;
        }
        let (steps, why) = match answer {
            None => return End::Nonsense,
            Some(Answer::Done(t)) => return End::Done(t),
            Some(Answer::Stuck(t)) => return End::Stuck(t),
            Some(Answer::Ask { question, options }) => {
                let since = w.time();
                w.tell(Tell::Choose(question.clone(), options));
                let said = loop {
                    match w.wait(r.answer) {
                        Some(Reply::Says(t)) => break t,
                        Some(Reply::No) => return End::Stopped,
                        Some(_) => {}
                        None => return if w.on() { End::NoAnswer } else { End::Stopped },
                    }
                };
                w.forget();
                waited += w.time().saturating_sub(since);
                // It goes to the helper. It never widens what is allowed: the words of a button are not his.
                went.push(Went { what: format!("asked him: {question} He said: {said}"), how: "answered" });
                continue;
            }
            Some(Answer::Do { steps, why }) => (steps, why),
        };
        if !why.is_empty() {
            w.tell(Tell::Step(why));
        }
        let before = look.1;
        // What was written, where, and which of the things that were done it was.
        let mut written: Vec<(usize, Vec<i32>, String)> = vec![];
        // The look with which the last cell of Excel was written. The next cell is written by the same one: each is compared with what
        // stands in it anyway, right before it is written.
        let mut same: Option<(Look, u64)> = None;
        for (n, step) in steps.iter().enumerate() {
            let what = describe(&step.act, &look.0, |n| seen.thing(n));
            let mut yes: Option<(Go, String)> = None;
            let mut patient = true;
            let mut boxed: Option<Boxed> = None;
            // What had the keyboard when he was asked about a key, and whether it was given back. The question takes it.
            let mut had: Option<(Thing, bool)> = None;
            // Until it is done, or cannot be: he may have to be asked, and may be using the mouse.
            let how: &'static str = loop {
                if !w.on() {
                    return End::Stopped;
                }
                // He has taken over in that window, also where this would need neither the mouse nor the keys. A yes of before does not
                // hold after that.
                if w.his() {
                    if let Err(e) = yours(w, r, &mut waited) {
                        return e;
                    }
                    (yes, same) = (None, None);
                    takes_over(&mut scope);
                }
                // Judged by what is there now, and not by what was there when it was answered or when he said yes.
                let to_cell = |l: &Look, i: Option<usize>| matches!(step.act, Do::Type { .. }) && i.and_then(|i| l.things.get(i)).is_some_and(|t| in_excel(l, t));
                let mut now = match same.take().filter(|l| to_cell(&look.0, step.act.at().and_then(|n| seen.thing(n))) && w.same_sheet(&l.0)) {
                    Some(l) => l,
                    None => match w.look(false) {
                        Ok(l) => l,
                        Err(b) => return blind(b),
                    },
                };
                notes_page(&mut now.0, &mut scope);
                if now.0.dialogs != look.0.dialogs {
                    look = now;
                    went.push(Went { what, how: "not done: something else has opened" });
                    continue 'round;
                }
                if let Some((t, back)) = had.as_mut().filter(|(t, _)| yes.is_some() && now.0.focus().is_none_or(|f| f.id != t.id)) {
                    if *back || !w.gives_back(t) {
                        break "not done: the field that had the keyboard did not get it back";
                    }
                    *back = true;
                    continue;
                }
                let mut aims = vec![];
                let mut all = None;
                if !step.act.spots().is_empty() {
                    // He may have said no to one. Then none is taken for this either.
                    if look.0.picture.is_none() {
                        break "not done: there is no picture";
                    }
                    // Nothing says what is there but the picture, so there it has to look the very same.
                    let same = look.0.picture.is_some() && now.0.place == look.0.place;
                    let p = match taken(w, &mut now) {
                        Ok(p) => p,
                        Err(e) => return e,
                    };
                    let same = same && p.as_ref().is_some_and(|p| Some(&near(&step.act, p)) == points.get(n));
                    if !same {
                        break "not done: the picture has changed";
                    }
                    notes_page(&mut now.0, &mut scope);
                    all = p.as_ref().map(Picture::all);
                    now.0.picture = look.0.picture;
                    let drag = matches!(step.act, Do::Drag { .. });
                    if let Some(e) = fits(&step.act, &now.0, |_| None).err().filter(|_| drag) {
                        break e;
                    }
                    let on = now.0.canvas.as_ref().filter(|_| drag).map_or(vec![], |t| t.id.clone());
                    for p in step.act.spots().into_iter().filter_map(|(x, y)| now.0.on_screen(x, y)) {
                        aims.push(Aim { at: p, of: now.0.beneath(p).iter().map(|t| t.id.clone()).collect(), on: on.clone() });
                    }
                    // Before he is asked, and once more right before the click.
                    if !aims.iter().all(|a| w.meant(a)) {
                        break ELSE;
                    }
                }
                // After his yes the box is opened once more, on the very same thing, and only then it is written into.
                if let Some(b) = boxed.as_mut().filter(|b| yes.is_some() && step.act.at().is_some_and(|n| find(&look.0, &now.0, seen.thing(n)).is_none()) && b.new.as_ref().is_none_or(|t| !now.0.things.iter().any(|x| x.id == t.id))) {
                    if b.tried {
                        b.new = b.again(&now.0);
                        if b.new.is_none() {
                            break "not done: the box for the name has closed";
                        }
                    } else {
                        let same = marked(&now.0).is_some_and(|t| t.id == b.item.id && t.name == b.item.name && t.real == b.item.real);
                        if !same || go(&Do::Key(Key::F(2)), false, &now.0, &scope, |_| None) != Go::Now {
                            break "not done: the box for the name has closed";
                        }
                        match w.act(&Do::Key(Key::F(2)), None, false, &[]) {
                            Did::Done => b.tried = true,
                            Did::Stopped => return End::Stopped,
                            Did::Yours if std::mem::take(&mut patient) && w.calm() => {}
                            _ => break "not done: the box for the name has closed",
                        }
                        continue;
                    }
                }
                let again = boxed.as_ref().and_then(|b| b.new.as_ref()).and_then(|t| now.0.things.iter().position(|x| x.id == t.id));
                let thing = |n: usize| find(&look.0, &now.0, seen.thing(n)).or(again);
                if step.act.at().is_some_and(|n| seen.thing(n).is_some() && thing(n).is_none()) {
                    break "not done: it is not there any more, or is called something else";
                }
                if let Err(e) = fits(&step.act, &now.0, thing) {
                    break e;
                }
                if spoils(&step.act, &now.0, &scope, thing) {
                    break "not done: an old text of his stands there. Make a new page first, and leave the old one open";
                }
                let mut g = go(&step.act, step.risky, &now.0, &scope, thing);
                if r.every_step && g == Go::Now && !matches!(step.act, Do::Wait(_) | Do::Scroll { .. }) {
                    g = Go::Ask(Why::Unsure);
                }
                match g {
                    Go::Never(o) => return End::Own(o),
                    Go::Ask(_) => {
                        let Some(s) = shown(&step.act, g, &now.0, thing) else { return End::TooLong };
                        if yes.as_ref() != Some(&(g, s.whole.clone())) {
                            if yes.is_some() {
                                // It is not what he said yes to.
                                break "not done: it changed while he was asked";
                            }
                            // He has said yes to the very same twice, and nothing came of it. A third yes would do no more.
                            asked = if asked.0 == s.whole { (asked.0, asked.1 + 1) } else { (s.whole.clone(), 1) };
                            if asked.1 > 2 {
                                break "not done: he said yes to this twice and nothing came of it, so do it in another way or leave it out";
                            }
                            let t = step.act.at().and_then(thing).and_then(|i| now.0.things.get(i));
                            boxed = t.filter(|t| in_box(&now.0, t)).and_then(|t| Some(Boxed { item: marked(&now.0)?.clone(), old: t.clone(), new: None, tried: false }));
                            had = now.0.focus().filter(|_| matches!(step.act, Do::Key(_))).map(|t| (t.clone(), false));
                            let since = w.time();
                            w.tell(Tell::Ask(s.text, flees(&now.0)));
                            let ok = match self::yes(w, r) {
                                Ok(ok) => ok,
                                Err(e) => return e,
                            };
                            waited += w.time().saturating_sub(since);
                            if !ok {
                                went.push(Went { what, how: "he said no" });
                                match w.look(true) {
                                    Ok(l) => look = l,
                                    Err(b) => return blind(b),
                                }
                                continue 'round;
                            }
                            yes = Some((g, s.whole));
                            continue;
                        }
                        allowed(&mut scope, &step.act, g, &now.0);
                    }
                    Go::Now => {}
                }
                puts_away(&step.act, &now.0, &mut scope, thing);
                if let Do::Open(name) = &step.act {
                    match open(w, r, name) {
                        Ok(()) => break "done",
                        Err(End::NoWindow) => break "it did not open",
                        Err(e) => return e,
                    }
                }
                // The same as the last time, and that changed nothing: then with the mouse.
                let real = last.as_ref().is_some_and(|(d, idle)| *idle && *d == step.act);
                let t = step.act.at().and_then(thing).and_then(|i| now.0.things.get(i));
                let makes = makes_folder(&step.act, &now.0, thing);
                match w.act(&step.act, t, real, &aims) {
                    Did::Done => {
                        drew = all.filter(|_| matches!(step.act, Do::Drag { .. } | Do::Point { .. }) && now.0.canvas.is_some()).or(drew);
                        scope.made = makes || scope.made && matches!(step.act, Do::Wait(_));
                        if let (Do::Type { text, .. }, Some(t)) = (&step.act, t) {
                            written.push((went.len(), t.id.clone(), text.clone()));
                        }
                        same = to_cell(&now.0, step.act.at().and_then(thing)).then_some(now);
                        // In a long list it may not be seen.
                        break if matches!(step.act, Do::Folder(_)) { "done, the folder is there" } else { "done" };
                    }
                    Did::Not(e) => break e,
                    Did::Stopped => return End::Stopped,
                    // Then it is looked at and judged anew, and only what he was asked is still done.
                    Did::Yours if std::mem::take(&mut patient) && w.calm() => takes_over(&mut scope),
                    Did::Yours => {
                        patient = true;
                        takes_over(&mut scope);
                        if let Err(e) = yours(w, r, &mut waited) {
                            return e;
                        }
                        // What he did meanwhile may have changed all of it, and a yes of before does not hold any more.
                        yes = None;
                    }
                }
            };
            let done = how.starts_with("done");
            went.push(Went { what, how });
            last = Some((step.act.clone(), false));
            if !done {
                break;
            }
        }
        // What is drawn is not in the list of things, so there it would be waited for in vain.
        match w.look(drew.is_none()) {
            Ok(l) => look = l,
            Err(b) => return blind(b),
        }
        if drew.is_some() {
        } else if look.1 == before {
            still += 1;
            if let Some(l) = &mut last {
                l.1 = true;
            }
            if let Some(e) = went.last_mut().filter(|e| e.how == "done") {
                e.how = "nothing changed";
            }
        } else {
            still = 0;
            asked.1 = 0;
        }
        // Some programs say that they have taken a text, and have not. The newest look is what counts.
        for (n, id, text) in &written {
            if let Some(e) = went.get_mut(*n).filter(|e| e.how == "done" && not_taken(&look.0, id, text)) {
                e.how = "it was given to the window, and the text does not stand there";
            }
        }
    }
}
fn blind(b: Blind) -> End {
    match b {
        Blind::Shut(o) => End::Own(o),
        b => End::Blind(b),
    }
}
fn open(w: &mut impl World, r: &Rules, name: &str) -> Result<(), End> {
    w.tell(Tell::Open(name.into()));
    loop {
        match w.wait(r.answer) {
            Some(Reply::Opened(Some(g))) => return if w.go_to(&g) { Ok(()) } else if w.on() { Err(End::NoWindow) } else { Err(End::Stopped) },
            Some(Reply::Opened(None)) => return Err(End::NoWindow),
            Some(_) => {}
            None => return Err(if w.on() { End::NoWindow } else { End::Stopped }),
        }
    }
}
/// What it did, for the helper itself. He sees `why` and `shown`.
fn describe(d: &Do, l: &Look, thing: impl Fn(usize) -> Option<usize>) -> String {
    let name = d.at().and_then(thing).and_then(|i| l.things.get(i)).map_or(String::new(), |t| format!("{} \"{}\"", t.kind.word(), t.name));
    match d {
        Do::Press(_) => format!("press {name}"),
        Do::Double(_) => format!("double {name}"),
        Do::Right(_) => format!("right {name}"),
        Do::Type { text, add, .. } => format!("type \"{}\" {} {name}", text.replace('\n', " / "), if *add { "behind what is in" } else { "into" }),
        Do::Choose { item: Some(i), .. } => format!("choose \"{i}\" in {name}"),
        Do::Choose { .. } => format!("choose {name}"),
        Do::Check { on, .. } => format!("{} {name}", if *on { "switch on" } else { "switch off" }),
        Do::Scroll { to, .. } => format!("scroll {} at {name}", to.word()),
        Do::Key(k) => format!("key {}", k.word()),
        Do::Wait(n) => format!("wait {n}"),
        Do::Point { x, y, what } => format!("point {x},{y} at {what}"),
        Do::Drag { from, to, what } => format!("drag {},{} to {},{}: {what}", from.0, from.1, to.0, to.1),
        Do::Folder(n) => format!("make the folder \"{n}\""),
        Do::Open(n) => format!("open {n}"),
    }
}
/// While one window goes and another one comes, or a whole one is built anew, there is nothing to be read for a moment. That is not the
/// end of it yet. `wait`: a moment more, or `false` when it was long enough.
fn patiently<T>(mut look: impl FnMut() -> Result<T, Blind>, mut wait: impl FnMut() -> bool) -> Result<T, Blind> {
    loop {
        match look() {
            Err(Blind::Nothing | Blind::Gone) if wait() => {}
            r => return r,
        }
    }
}

/// Something that comes late is still waited for: a dialog, or a page. So where nothing has happened yet it takes longer until that is
/// believed.
const LATE: Duration = Duration::from_millis(2000);
/// Whether it is over. `before`: how it looked before the action, `was` and `is`: the last two looks.
fn quiet(before: Option<u64>, was: u64, is: u64, since: Duration) -> bool {
    was == is && (before != Some(is) || since >= LATE)
}

/// The window there really is.
struct Real {
    me: u32,
    eyes: Eyes,
    post: Post<News>,
    ear: Receiver<Reply>,
    window: isize,
    seen: Option<Seen>,
    /// Looked at before, so that a page has had its moment to build what can be read.
    known: isize,
    /// Its program, and all windows that this one had when it was looked at the last time.
    of: (u32, Vec<isize>),
    setup: Setup,
    helper: Option<Helper>,
    /// What it has been given to read so far.
    told: usize,
    since: Instant,
}
/// A helper that has read this much gets slow and dear. A new one is told all that it needs with the next question.
const ENOUGH: usize = 300_000;
impl Real {
    fn new(me: u32, plan: &Plan, post: Post<News>, ear: Receiver<Reply>) -> Result<Real, End> {
        let eyes = Eyes::new().map_err(|_| End::Blind(Blind::Nothing))?;
        // It starts while the window is being opened.
        let helper = Some(Helper::start(&plan.setup).map_err(End::Trouble)?);
        watch::start(me);
        watch::window(plan.window);
        Ok(Real { me, eyes, post, ear, window: plan.window, seen: None, known: 0, of: (0, vec![]), setup: plan.setup.clone(), helper, told: 0, since: Instant::now() })
    }
}
impl Real {
    fn sees(&mut self) -> Result<Seen, Blind> {
        let (me, since) = (self.me, Instant::now());
        let Real { eyes, window, known, of, .. } = self;
        let s = patiently(
            || {
                if !wins::exists(*window) && of.0 != 0 {
                    if let Some(w) = see::successor(&of.1, &see::windows_of(of.0), wins::root_owner(wins::foreground())) {
                        (*window, *known) = (w, 0);
                        watch::window(w);
                    }
                }
                eyes.look(*window, *known != *window)
            },
            || {
                std::thread::sleep(Duration::from_millis(200));
                still_on(me) && since.elapsed() < Duration::from_secs(3)
            },
        )?;
        let pid = wins::pid(util::hwnd(*window));
        (*known, *of) = (*window, (pid, see::windows_of(pid)));
        Ok(s)
    }
}
impl World for Real {
    fn on(&self) -> bool {
        still_on(self.me)
    }
    fn time(&self) -> Duration {
        self.since.elapsed()
    }
    fn look(&mut self, calm: bool) -> Result<(Look, u64), Blind> {
        let mut s = self.sees()?;
        // What it looked like right before the last action.
        let before = self.seen.as_ref().filter(|b| b.window == self.window).map(Seen::sign);
        let since = Instant::now();
        while calm && still_on(self.me) && since.elapsed() < Duration::from_secs(4) {
            std::thread::sleep(Duration::from_millis(300));
            let n = self.sees()?;
            let (was, is) = (s.sign(), n.sign());
            s = n;
            if quiet(before, was, is, since.elapsed()) {
                break;
            }
        }
        let out = (s.look.clone(), s.sign());
        self.seen = Some(s);
        Ok(out)
    }
    fn picture(&mut self) -> Option<Picture> {
        let front = wins::root_owner(wins::foreground());
        let mine = front == 0 || front == self.window || wins::pid(util::hwnd(front)) == std::process::id();
        if !see::open(self.window) || !mine && !see::open(front) {
            return None;
        }
        let px = crate::shot::of_window(self.window, 1280)?;
        Some(Picture { png: crate::image::png(&px).ok()?, px })
    }
    fn think(&mut self, line: &str, picture: Option<&Picture>) -> Result<String, Trouble> {
        if self.told > ENOUGH {
            self.helper = None;
            self.told = 0;
        }
        if self.helper.is_none() {
            self.helper = Some(Helper::start(&self.setup)?);
        }
        self.told += line.len() + picture.map_or(0, |_| 6000);
        let me = self.me;
        self.helper.as_mut().ok_or(Trouble::Other)?.ask(line, picture.map(|p| p.png.as_slice()), &|| still_on(me))
    }
    fn meant(&mut self, a: &Aim) -> bool {
        self.seen.as_ref().is_some_and(|s| s.meant(&self.eyes, a.at, &a.of, &a.on))
    }
    fn act(&mut self, d: &Do, t: Option<&Thing>, real: bool, aims: &[Aim]) -> Did {
        let Some(s) = &self.seen else { return Did::Not("there is no window") };
        Hand { eyes: &self.eyes, me: self.me, real, gentle: false }.act(d, s, t, aims)
    }
    fn tell(&self, what: Tell) {
        let me = self.me;
        if self.on() {
            (self.post)(match what {
                Tell::Step(t) => News::Step(me, t),
                Tell::Ask(t, menu) => News::Ask(me, t, menu),
                Tell::Choose(q, o) => News::Choose(me, q, o),
                Tell::Open(n) => News::Open(me, n),
                Tell::Yours => News::Yours(me),
            });
        }
    }
    fn calm(&mut self) -> bool {
        let since = Instant::now();
        while still_on(self.me) && since.elapsed() < Duration::from_secs(4) {
            if self.seen.as_ref().is_some_and(|s| act::free(s)) {
                return true;
            }
            std::thread::sleep(Duration::from_millis(60));
        }
        false
    }
    fn his(&mut self) -> bool {
        watch::his()
    }
    fn forget(&mut self) {
        watch::forget();
    }
    fn same_sheet(&mut self, l: &Look) -> bool {
        let roots = |s: &Seen| {
            let mut now = see::belonging(s.window);
            now.reverse();
            s.roots.len() == now.len() + 1 && s.roots[1..] == now
        };
        !l.book.is_empty() && self.seen.as_ref().is_some_and(|s| roots(s) && excel::which(s.window).is_some_and(|b| b == l.book))
    }
    fn gives_back(&mut self, t: &Thing) -> bool {
        // First the question has to be gone and the window in front again.
        if !self.calm() {
            return false;
        }
        let Some(e) = self.seen.as_ref().and_then(|s| s.element(t)) else { return false };
        let _ = unsafe { e.SetFocus() };
        (0..10).any(|_| {
            std::thread::sleep(Duration::from_millis(50));
            still_on(self.me) && unsafe { self.eyes.ui.GetFocusedElement() }.is_ok_and(|f| see::runtime_id(&f) == t.id)
        })
    }
    fn wait(&mut self, most: Duration) -> Option<Reply> {
        let end = Instant::now() + most;
        while still_on(self.me) && Instant::now() < end {
            match self.ear.recv_timeout(Duration::from_millis(100)) {
                Ok(r) => return still_on(self.me).then_some(r),
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => return None,
            }
        }
        None
    }
    fn go_to(&mut self, g: &Goal) -> bool {
        let since = Instant::now();
        let name = |p: &str| util::file_stem(p).to_lowercase();
        while still_on(self.me) && since.elapsed() < Duration::from_secs(12) {
            let f = if g.window != 0 { g.window } else { wins::root_owner(wins::foreground()) };
            let (exe, _) = wins::whose(f);
            let ours = wins::pid(util::hwnd(f)) == std::process::id();
            // A new tab in a window that was there before takes a moment to be the one in front.
            if f != 0 && !ours && wins::exists(f) && (g.window != 0 || !g.exe.is_empty() && name(&exe) == name(&g.exe) && since.elapsed() > Duration::from_millis(1200)) {
                (self.window, self.known) = (f, 0);
                watch::window(f);
                return true;
            }
            std::thread::sleep(Duration::from_millis(150));
        }
        false
    }
}

#[cfg(test)]
mod tests;
