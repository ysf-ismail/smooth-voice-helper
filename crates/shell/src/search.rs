//! What typing in Start finds.
use crate::looks::Card;
use crate::state::*;
use crate::ui::g;
use smooth_platform::media::Cmd;
use smooth_core::ask::{self, Wish};
use smooth_core::config::Maker;
use smooth_core::date::{self, Date};
use smooth_core::deed::{self, Deed, On, Radio};
use smooth_core::i18n::tr;
use smooth_core::place::{Area, Move, Side};
use smooth_core::question::{self, Question};
use smooth_core::removal::Remove;
use smooth_core::when::When;
use smooth_core::{brain, calc, quickadd, search};
use smooth_platform::brain::Trouble;
use smooth_platform::player;
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use std::sync::LazyLock;

/// Pages of Windows settings people look for, with words they might type.
const PAGES: &[(&str, &str, char)] = &[
    ("Display", "ms-settings:display", g::SCREEN),
    ("Sound", "ms-settings:sound", g::SPEAKER),
    ("Bluetooth and devices", "ms-settings:bluetooth", g::BLUETOOTH),
    ("Wi-Fi", "ms-settings:network-wifi", g::WIFI[4]),
    ("Network and internet", "ms-settings:network", g::NETWORK),
    ("Wallpaper", "ms-settings:personalization-background", g::PICTURE),
    ("Colours", "ms-settings:personalization-colors", g::BRUSH),
    ("Installed apps", "ms-settings:appsfeatures", g::APPS),
    ("Default apps", "ms-settings:defaultapps", g::APPS),
    ("Startup apps", "ms-settings:startupapps", g::APPS),
    ("Windows Update", "ms-settings:windowsupdate", g::RESTART),
    ("Power and sleep", "ms-settings:powersleep", g::POWER),
    ("Storage", "ms-settings:storagesense", g::DISK),
    ("Mouse", "ms-settings:mousetouchpad", g::SETTINGS),
    ("Keyboard", "ms-settings:easeofaccess-keyboard", g::KEYBOARD),
    ("Language and region", "ms-settings:regionlanguage", g::GLOBE),
    ("Date and time", "ms-settings:dateandtime", g::CLOCK),
    ("Printers and scanners", "ms-settings:printers", g::FILE),
    ("Accounts", "ms-settings:yourinfo", g::PERSON),
    ("Privacy and security", "ms-settings:privacy", g::SHIELD),
    ("Windows Security", "windowsdefender:", g::SHIELD),
    ("Night light", "ms-settings:nightlight", g::NIGHT),
    ("Taskbar", "ms-settings:taskbar", g::APPS),
    ("About this PC", "ms-settings:about", g::INFO),
];

pub(crate) fn hit(title: &str, sub: &str, icon: IconRef, kind: &'static str, act: Act, score: i32) -> Hit {
    Hit { title: title.into(), sub: sub.into(), icon, act, kind, more: vec![], score }
}

pub fn app_hit(st: &State, id: &str, score: i32) -> Hit {
    let key = st.cfg.bar.icons.get(id).cloned().unwrap_or(id.into());
    let game = id.starts_with("steam:");
    let mut h = hit(&st.app_name(id), "", IconRef::App(key), if game { tr("Game") } else { tr("App") }, Act::Launch(id.into()), score);
    h.more = with_app(st, id).concat();
    h
}
/// Where the program of an app is.
pub fn place(st: &State, id: &str) -> Option<(char, &'static str, Act)> {
    let a = st.app(id);
    let act = match a {
        // A pinned program goes by its path.
        None if id.contains(":\\") => Act::Reveal(id.into()),
        Some(a) if a.target.contains(":\\") => Act::Reveal(a.target.clone()),
        Some(a) if !a.place.is_empty() => Act::Url(a.place.clone()),
        _ => return None,
    };
    Some((g::FOLDER, tr("Open file location"), act))
}
/// What else can be done with an app: to run it, to have it at hand, to be rid of it.
pub fn with_app(st: &State, id: &str) -> [Vec<(char, &'static str, Act)>; 3] {
    let mut run = vec![];
    if !id.starts_with("steam:") {
        run.push((g::SHIELD, tr("Run as administrator"), Act::Admin(id.into())));
    }
    run.extend(place(st, id));
    if let Some((family, _)) = id.split_once('!') {
        run.push((g::SETTINGS, tr("App settings"), Act::Url(format!("ms-settings:appsfeatures-app?{family}"))));
    }
    let mut v = vec![];
    let start = crate::views::start::pinned(st).iter().any(|p| p == id);
    v.push(if start { (g::UNPIN, tr("Unpin from Start"), Act::StartPin(id.into(), false)) } else { (g::PIN, tr("Pin to Start"), Act::StartPin(id.into(), true)) });
    let bar = st.pins().iter().any(|p| p == id);
    v.push(if bar { (g::UNPIN, tr("Unpin from the bar"), Act::Unpin(id.into())) } else { (g::PIN, tr("Pin to the bar"), Act::Pin(id.into())) });
    let gone = match st.app(id).map_or(&Remove::No, |a| &a.remove) {
        Remove::No => vec![],
        // Steam asks by itself, and the list of Windows has a button of its own.
        Remove::Steam(_) => vec![(g::DELETE, tr("Uninstall…"), Act::Uninstall(id.into()))],
        Remove::List => vec![(g::DELETE, tr("Uninstall…"), Act::Url("ms-settings:appsfeatures".into()))],
        Remove::Package(_) | Remove::Entry(_) => vec![(g::DELETE, tr("Uninstall…"), Act::Open(What::Menu(Menu::Uninstall(id.into()))))],
    };
    [run, v, gone]
}
/// After something was pinned or unpinned, with the results still on the screen.
pub fn pins_changed(st: &mut State) {
    let more: Vec<_> = st.results.iter().map(|h| if let Act::Launch(id) = &h.act { Some(with_app(st, id).concat()) } else { None }).collect();
    for (h, more) in st.results.iter_mut().zip(more) {
        h.more = more.unwrap_or(std::mem::take(&mut h.more));
    }
}
pub fn file_hit(f: &smooth_platform::files::Hit) -> Hit {
    let dir = std::path::Path::new(&f.path).parent().map(|p| p.to_string_lossy().into_owned()).unwrap_or_default();
    let mut h = hit(&f.name, &dir, IconRef::File(f.path.clone()), if f.folder { tr("Folder") } else { tr("File") }, Act::Url(f.path.clone()), 60);
    h.more = vec![(g::FOLDER, tr("Show in folder"), Act::Reveal(f.path.clone())), (g::COPY, tr("Copy the path"), Act::Copy(f.path.clone()))];
    h
}

/// Everything that can be answered at once. Files arrive later, from `file_hit`.
pub fn results(st: &State, query: &str) -> Vec<Hit> {
    let q = query.trim();
    if q.is_empty() {
        return vec![];
    }
    let mut v = vec![];
    if let Some(x) = calc::eval(q) {
        let s = calc::show(x);
        v.push(hit(&s, q, IconRef::Glyph(g::CALC), tr("Result"), Act::Copy(s.replace(' ', "")), 1000));
    }
    let words: Vec<&str> = q.split_whitespace().collect();
    if words.len() > 1 && ["timer", "minutnik"].contains(&words[0].to_lowercase().as_str()) {
        if let Some(s) = quickadd::duration(&words[1..].join(" ")) {
            v.push(hit(&format!("{} {}", tr("Timer"), smooth_core::date::exact(s)), "", IconRef::Glyph(g::TIMER), tr("Command"), Act::Timer(s), 990));
        }
    }
    if let Some((name, url)) = search::shortcut(q) {
        v.push(hit(&format!("{}: {}", name, words[1..].join(" ")), "", IconRef::Glyph(g::GLOBE), tr("Web"), Act::Url(url), 950));
    }
    for a in &st.apps {
        if let Some(s) = search::score(q, &a.name) {
            // Something already open or pinned is more likely to be meant.
            let known = st.tasks.iter().any(|t| t.id == a.id) as i32 * 25;
            v.push(app_hit(st, &a.id, s + known));
        }
    }
    // Three letters and Enter must not turn the computer off.
    let leave = |s| Act::Open(What::Menu(Menu::Leave(s)));
    let commands: [(&'static str, char, Act); 13] = [
        ("Settings", g::SETTINGS, Act::Open(What::Settings(Page::General))),
        ("Lock", g::LOCK, Act::Session(Session::Lock)),
        ("Sleep", g::MOON, Act::Session(Session::Sleep)),
        ("Restart", g::RESTART, leave(Session::Restart)),
        ("Shut down", g::POWER, leave(Session::ShutDown)),
        ("Sign out", g::SIGN_OUT, leave(Session::SignOut)),
        ("Focus", g::FOCUS, Act::Focus),
        ("Quick settings", g::SETTINGS, Act::Open(What::Quick(Quick::Main))),
        ("Screenshot", g::PICTURE, Act::Url("ms-screenclip:".into())),
        ("Clipboard", g::STASH, Act::Open(What::Clips)),
        ("Colour picker", g::PICKER, Act::ColorPicker),
        ("Task Manager", g::SPEED, Act::Url("taskmgr.exe".into())),
        ("Weather", g::SUN, Act::Open(What::Weather)),
    ];
    for (name, glyph, act) in commands {
        if name == "Weather" && st.weather.is_none() {
            continue;
        }
        if let Some(s) = search::score(q, tr(name)).max(search::score(q, name)) {
            v.push(hit(tr(name), smooth_core::APP, IconRef::Glyph(glyph), tr("Command"), act, s - 30));
        }
    }
    let looks = &st.cfg.looks;
    for (on, name, card) in [(looks.planet, "My planet", Card::Planet), (looks.slideshow && !looks.photos.is_empty(), "Photo slideshow", Card::Photos)] {
        if let Some(s) = search::score(q, tr(name)).max(search::score(q, name)).filter(|_| on) {
            v.push(hit(tr(name), smooth_core::APP, IconRef::Glyph(g::PICTURE), tr("Command"), Act::Look(card), s - 30));
        }
    }
    for (name, url, glyph) in PAGES {
        if let Some(s) = search::score(q, tr(name)).max(search::score(q, name)) {
            v.push(hit(tr(name), tr("Windows settings"), IconRef::Glyph(*glyph), tr("Settings"), Act::Url(url.to_string()), s - 45));
        }
    }
    for w in &st.wins {
        if q.chars().count() >= 3 {
            if let Some(s) = search::score(q, &w.title).filter(|s| *s > 100) {
                let id = st.owner.get(&w.hwnd).cloned().unwrap_or_default();
                v.push(hit(&w.title, &st.app_name(&id), IconRef::App(id), tr("Open window"), Act::Window(w.hwnd), s - 70));
            }
        }
    }
    if let Some(u) = search::as_url(q) {
        v.push(hit(q, tr("Open in the browser"), IconRef::Glyph(g::GLOBE), tr("Web"), Act::Url(u), 940));
    }
    let e = st.cfg.search.engine;
    v.push(hit(q, &format!("{} {}", tr("Search with"), e.name()), IconRef::Glyph(g::GLOBE), tr("Web"), Act::Url(e.url(q)), 40));
    sort(&mut v);
    v
}
pub fn sort(v: &mut [Hit]) {
    v.sort_by(|a, b| b.score.cmp(&a.score).then(a.title.len().cmp(&b.title.len())));
}
/// Recompute search results after the app list changed, keeping file hits that arrived earlier.
pub fn refresh(st: &State, query: &str, previous: &[Hit]) -> Vec<Hit> {
    let mut v = results(st, query);
    if !v.is_empty() {
        v.extend(previous.iter().filter(|h| matches!(h.icon, IconRef::File(_))).cloned());
        sort(&mut v);
    }
    v
}

/// What the Ask panel answers: things that open, tasks that play, pause or set something, answers to small questions, and
/// what Claude makes of the rest, if that was switched on. The commands of Start are not for it. Also whether one of them
/// is clearly what was meant. With nothing on the line it is the answer of the worker that waits to be read.
pub fn asked(st: &State, text: &str) -> (Vec<Hit>, bool) {
    let (v, sure) = found(st, text);
    (if text.trim().is_empty() { v } else { fitting(v, None) }, sure)
}
/// The same, however much room it takes.
fn found(st: &State, text: &str) -> (Vec<Hit>, bool) {
    let text = text.trim();
    crate::views::ask::letters(st);
    // While something waits for a yes there is nothing else to do with Enter.
    if let Some(c) = &st.confirm {
        if st.asks_pilot() {
            return (st.pilot_question(c, text), false);
        }
        // Where no voice was learned, no microphone is open for the yes.
        let how = if c.aloud { tr("Say yes, or press Enter") } else { tr("Press Enter or click to do it, Esc to stop") };
        // A row of the helper is there to be read, so none of it is cut off.
        let mut v = vec![hit(&c.title, how, IconRef::Glyph(g::MORE), who(st), Act::Yes, TASK)];
        // Below it, so that he knows before his yes what will not be done.
        v.extend(c.left.as_deref().map(|left| hit(left, "", claude_icon(st), who(st), Act::None, 0)));
        return (v, false);
    }
    // Work inside a program that waits for him, or that he speaks of.
    if let Some(v) = st.pilot_rows(text) {
        return (v, false);
    }
    if text.is_empty() {
        return (worked(st), false);
    }
    let (mut v, sure, open) = ruled(st, text);
    if let Some(asks) = open.filter(|_| st.cfg.ai.brain) {
        with_claude(st, text, asks || an_order(st, text, &v) || st.plan_order(text), &mut v);
    }
    if open == Some(false) && left_to_him(st, text, &v) {
        v.insert(0, hit(tr("I do not do that. It is for your own hand"), "", IconRef::Glyph(g::MORE), tr("Answer"), Act::None, 2500));
    }
    (v, sure)
}
/// Nothing was found but the web, and the program that would get the sentence.
fn only_web(v: &[Hit]) -> bool {
    v.iter().all(|h| h.kind == tr("Web") || h.title == tr("Ask Claude"))
}
/// An order for work inside a program: then the web is not the first that Enter does. A few words to look for stay there.
fn an_order(st: &State, text: &str, v: &[Hit]) -> bool {
    st.cfg.ai.pilot && only_web(v) && !deed::refused(text) && smooth_core::pilot::orders(text, &|n| named(st, n))
}
/// An order that nobody carries out here, and it is no search either.
fn left_to_him(st: &State, text: &str, v: &[Hit]) -> bool {
    st.cfg.ai.pilot && only_web(v) && deed::refused(text) && text.split_whitespace().count() >= 3
}
/// The same out of our own rules alone, whatever Claude has said about it. The last one is there where these rules leave it
/// open what was meant: whether it is a question.
fn ruled(st: &State, text: &str) -> (Vec<Hit>, bool, Option<bool>) {
    // His planner goes before the calendar: it is the only plan he opens.
    // A message goes before all of it: nobody else gets that sentence.
    let answer = st.message(text).or_else(|| st.planned(text).map(|(title, act)| hit(&title, "", IconRef::Glyph(g::CALENDAR), tr("Answer"), act, TASK))).or_else(|| small(st, text));
    let (answered, mut done) = (answer.is_some(), false);
    // An answer or a task stands alone above the web and Claude, which get the whole text.
    let (text, wish, mut v) = match answer {
        Some(row) => (text.to_string(), Wish::Question(text.into()), vec![row]),
        None => match task(st, text) {
            Some(row) => {
                done = true;
                let mut v = also_meant(st, &row.act);
                v.push(row);
                (text.to_string(), Wish::Name(text.into()), v)
            }
            None => understood(st, text),
        },
    };
    // Something to open comes before the web, files after it, and Claude last; with a question it is the other way round.
    let (name, words, web, claude) = match &wish {
        Wish::Question(q) => (q, q, 2200, 2300),
        Wish::Open(n) if !n.is_empty() => (n, &text, 100, 50),
        // Without an order nothing is left out: "i want it that way" is a song.
        Wish::Open(_) | Wish::Name(_) => (&text, &text, 100, 50),
    };
    let e = st.cfg.search.engine;
    v.push(hit(name, &format!("{} {}", tr("Search with"), e.name()), IconRef::Glyph(g::GLOBE), tr("Web"), Act::Url(e.url(name)), web));
    if let Some(a) = st.apps.iter().find(|a| a.name == "Claude") {
        let (link, cut) = ask::claude(words);
        let sub = if cut { tr("Only the beginning fits") } else { tr("Claude opens with your words. Press Enter there") };
        v.push(hit(tr("Ask Claude"), sub, IconRef::App(a.id.clone()), tr("App"), Act::Url(link), claude));
    }
    sort(&mut v);
    // An answer is read and never carried out, and whoever corrects himself has a look first.
    let sure = !answered && one_is_clear(&v) && !deed::doubtful(&text);
    // Two names that fit equally well have to be chosen from, and nobody else knows better which one it is.
    let asks = matches!(wish, Wish::Question(_));
    let open = !answered && !done && (asks || v.first().is_none_or(|h| level(h.score) == 0));
    (v, sure, open.then_some(asks))
}
/// The answer to a small question, out of what the bar knows by itself.
fn small(st: &State, text: &str) -> Option<Hit> {
    answer(st, &question::read(text)?)
}
/// The same, to be said out loud.
pub fn fact(st: &State, text: &str) -> Option<smooth_core::speech::Fact> {
    crate::replies::fact(st, &question::read(text.trim())?)
}
fn answer(st: &State, q: &Question) -> Option<Hit> {
    let (title, sub, icon) = crate::replies::reply(st, q)?;
    let act = Act::Copy(title.clone());
    Some(hit(&title, &sub, icon, tr("Answer"), act, TASK))
}

/// Who is behind a row, as it stands at its end. A name, the same in every language.
fn who(st: &State) -> &'static str {
    st.cfg.ai.maker.who()
}
/// Whether whoever helps is behind this row.
pub fn helps(h: &Hit) -> bool {
    [Maker::Claude, Maker::Gemini].iter().any(|m| m.who() == h.kind)
}
/// Whether a row is there to be read, and not only to be chosen: then none of its words is cut off.
pub fn is_read(h: &Hit) -> bool {
    helps(h) || h.kind == tr("Answer")
}
/// Of the helper, whoever it is.
fn claude_icon(st: &State) -> IconRef {
    st.apps.iter().find(|a| a.name == who(st)).map_or(IconRef::Glyph(g::MORE), |a| IconRef::App(a.id.clone()))
}
/// The rows of Claude get their place before he is asked, and keep it: at the top for a question, which has nothing better
/// there, and otherwise right below the best that was found. So nothing moves when his answer comes.
fn with_claude(st: &State, text: &str, asks: bool, v: &mut Vec<Hit>) {
    let about = st.brain_said == text && st.brain != Brain::Rest;
    if !about {
        // Where something was found already, a few words are only the beginning of its name.
        let found = v.iter().any(|h| h.kind != tr("Web") && h.title != tr("Ask Claude"));
        let plain = text.split_whitespace().count() >= if found { 4 } else { 3 };
        // What is left to his own hand is left to it by Claude too, and the line below says so already.
        let never = deed::refused(text);
        if !asks && (never || !plain && !brain::worth(text)) {
            return;
        }
        if rests(st) {
            // There is nothing to press, so it is out of the way.
            let sub = st.named(tr("It failed twice, so Claude is not asked for 10 minutes"));
            v.push(hit(&st.named(tr("Ask Claude here")), &sub, claude_icon(st), who(st), Act::None, if asks { 2100 } else { 40 }));
            return sort(v);
        }
    }
    let rows = if about { from_claude(st, text) } else { vec![ask_here(st, text)] };
    let above = usize::from(!asks);
    let mut top = 2400 - 1;
    if let (false, Some(first)) = (asks, v.first_mut()) {
        first.score += 10;
        top = first.score - 1;
    }
    v.extend(rows.into_iter().take(crate::views::ask::ROWS - above).enumerate().map(|(i, h)| Hit { score: top - i as i32, ..h }));
    sort(v);
}
/// It failed twice in a row, and is left alone for a while.
fn rests(st: &State) -> bool {
    st.brain_rests.is_some_and(|t| t > std::time::Instant::now())
}
fn ask_here(st: &State, text: &str) -> Hit {
    hit(&st.named(tr("Ask Claude here")), &st.named(tr("Enter sends this to Claude and shows the answer here")), claude_icon(st), who(st), Act::AskHere(text.into()), 0)
}
/// Why nothing was done, and Enter tries it once more, if it may.
fn failed(st: &State, text: &str, t: Trouble) -> Hit {
    let (sub, act) = if rests(st) { (tr("It failed twice, so Claude is not asked for 10 minutes"), Act::None) } else { ("", Act::AskHere(text.into())) };
    hit(&st.named(trouble(t)), &st.named(sub), claude_icon(st), who(st), act, 0)
}
/// What Claude is doing about this sentence, or what came of it: first what can be done, then what he says.
fn from_claude(st: &State, text: &str) -> Vec<Hit> {
    let row = |title: &str, sub: &str, act| hit(title, sub, claude_icon(st), who(st), act, 0);
    let (a, done) = match &st.brain {
        Brain::Rest => return vec![ask_here(st, text)],
        Brain::Thinking(_) => return vec![row(tr("Thinking"), "", Act::None)],
        Brain::Trouble(t) => return vec![failed(st, text, *t)],
        Brain::Answer { answer, done } => (answer, *done),
    };
    let mut v = vec![];
    // The panel goes with the first thing that is done, so whatever belongs to it is in the same row.
    let mut more: Vec<Step> = [work(st, a.work.as_deref()), a.keep.as_deref().map(keep)].into_iter().flatten().collect();
    if !a.deeds.is_empty() && !done {
        let with_it: Vec<Step> = more.extract_if(.., |s| matches!(s.0, Act::Work(_) | Act::Keep(_))).collect();
        match row_of(st, a.deeds.clone(), with_it) {
            Some(h) => v.push(Hit { kind: who(st), ..h }),
            // A name that is not here, or nothing for it to be done to. Half of it is worse than none.
            None => return vec![failed(st, text, Trouble::Nonsense)],
        }
    }
    if let Some(p) = a.pilot.as_ref().filter(|_| !done) {
        let w = crate::pilot::Wish { said: text.into(), goal: p.goal.clone(), app: p.app.clone() };
        // Our own code says whether, and what the helper has made of it does not count.
        v.push(match crate::pilot::begins(st, &w) {
            Ok(name) if name.is_empty() => row(&tr("In this window: {}").replace("{}", &w.goal), "", Act::Pilot(w)),
            Ok(name) => row(&format!("{name}: {}", w.goal), "", Act::Pilot(w)),
            Err(why) => row(&why, "", Act::None),
        });
    }
    if !a.plan.is_empty() && !done {
        v.push(match st.changed(&a.plan, text) {
            Ok(e) => row(&e.will.clone(), "", Act::Planned(e)),
            Err(why) => row(&why, "", Act::None),
        });
    }
    if !a.missed.is_empty() {
        v.push(row(&tr("Not done: {}").replace("{}", &a.missed.join(", ")), "", Act::None));
    }
    for (act, say, icon, sub) in more {
        v.push(hit(&say, &sub, icon, who(st), act, 0));
    }
    if let Some((chat, words)) = &a.tell {
        v.push(row(&tr("Tell {}").replace("{}", chat), words, Act::Tell(chat.clone(), words.clone())));
    }
    // He speaks as if it were done already, so this comes after it, or where there is nothing to do.
    if let Some(say) = a.say.as_deref().filter(|_| a.deeds.is_empty() && a.pilot.is_none() && a.plan.is_empty() || done) {
        v.push(Hit { kind: tr("Answer"), ..row(say, "", Act::Copy(say.into())) });
    }
    // There is no program of Gemini that could take it, so this is said and not that it made no sense.
    if v.is_empty() && a.work.is_some() && st.cfg.ai.maker == Maker::Gemini {
        v.push(row(tr("Longer jobs are switched off. They can be switched on in the settings"), "", Act::None));
    }
    if v.is_empty() {
        v.push(if done { ask_here(st, text) } else { failed(st, text, Trouble::Nonsense) });
    }
    v
}
/// A job of minutes. Without a worker it goes to a chat in the program of Claude, where he presses Enter himself.
fn work(st: &State, job: Option<&str>) -> Option<Step> {
    let job = job?;
    if st.cfg.ai.work && !st.cfg.ai.work_folder.is_empty() {
        return Some((Act::Work(job.into()), st.named(tr("Let Claude work on it")), claude_icon(st), job.into()));
    }
    st.apps.iter().find(|a| a.name == "Claude").map(|a| (Act::Url(ask::claude(job).0), tr("Ask Claude").into(), IconRef::App(a.id.clone()), job.into()))
}
fn keep(fact: &str) -> Step {
    (Act::Keep(fact.into()), tr("Remember: {}").replace("{}", fact), IconRef::Glyph(g::EDIT), String::new())
}
/// What the worker has found out, or why it has not, until it was read. The oldest one first, so that no other takes its
/// place while somebody reads it.
fn worked(st: &State) -> Vec<Hit> {
    let Some((j, a)) = st.work.iter().find_map(|j| Some((j, j.answer.as_ref()?))) else { return vec![] };
    let mut v = vec![match a {
        Ok(t) => {
            // Empty lines are a waste of room here. What is copied has them.
            let shown: Vec<&str> = t.lines().map(str::trim_end).filter(|l| !l.is_empty()).collect();
            hit(&shown.join("\n").replace("**", ""), &j.said, claude_icon(st), tr("Answer"), Act::Copy(t.clone()), TASK)
        }
        Err(t) => {
            let why = if *t == Trouble::Slow { tr("It took longer than 15 minutes, so it was ended") } else { trouble(*t) };
            hit(&st.named(why), &j.said, claude_icon(st), who(st), Act::WorkSeen(j.id), TASK)
        }
    }];
    if let Some(app) = st.apps.iter().find(|a| a.name == "Claude") {
        let all = a.as_ref().map_or(j.said.clone(), |t| format!("{}\n\n{t}", j.said));
        let (link, cut) = ask::claude(&all);
        let sub = if cut { tr("Only the beginning fits") } else { tr("Claude opens with your words. Press Enter there") };
        v.push(hit(tr("Ask Claude about this"), sub, IconRef::App(app.id.clone()), tr("App"), Act::Url(link), 0));
    }
    v
}
/// A row that is read may need the room of two or three. Then those below it that were found besides give way, and never the
/// first one, one of Claude or the one that is marked.
fn fitting(v: Vec<Hit>, marked: Option<usize>) -> Vec<Hit> {
    use crate::views::ask::{places, ROWS};
    let must: Vec<bool> = v.iter().enumerate().map(|(i, h)| i == 0 || Some(i) == marked || is_read(h)).collect();
    let taken: usize = v.iter().zip(&must).filter(|(_, m)| **m).map(|(h, _)| places(h)).sum();
    if taken == must.iter().filter(|m| **m).count() {
        return v;
    }
    // Those that are not read take one place each.
    let mut room = ROWS.saturating_sub(taken);
    let stays = |m: bool| {
        let fits = m || room > 0;
        room -= usize::from(fits && !m);
        fits
    };
    let keeps: Vec<bool> = must.into_iter().map(stays).collect();
    v.into_iter().zip(keeps).filter_map(|(h, k)| k.then_some(h)).collect()
}
/// Whether other names came or went. An update moves a program and changes nothing that anybody could say.
pub fn renamed(old: &[smooth_platform::apps::App], new: &[smooth_platform::apps::App]) -> bool {
    let names = |v: &[smooth_platform::apps::App]| {
        let mut n: Vec<String> = v.iter().map(|a| a.name.clone()).collect();
        n.sort();
        n
    };
    names(old) != names(new)
}
/// What was heard, with the names in it as they are written, and without the full stop.
pub fn spelled(st: &State, names: &[&str], heard: &str) -> String {
    let t = ask::respell(heard.trim_end_matches(['.', '،', ',', '!']), names);
    // "Google the weather in Lisbon": typed, that may be the name of a file. Said, it is an order.
    if deed::googles(&t) && matches!(deed::read(&t, &|n| installed(st, n)).as_deref(), Some([Deed::Search(..)])) {
        if let Some(i) = t.to_ascii_lowercase().find("google") {
            let behind = &t[i + "google".len()..];
            let rest = behind.trim_start_matches(|c: char| c.is_whitespace() || [',', ':', '،'].contains(&c));
            let comma = behind[..behind.len() - rest.len()].contains([',', ':', '،']);
            // "Google Drive" is a name, "Google says it is closed" was said to somebody else, and so was "Google, the
            // company, is closed". "What's" is a "what".
            let first = rest.split(|c: char| c.is_whitespace() || ['\'', '\u{2019}'].contains(&c)).next().unwrap_or("").to_lowercase();
            let asks = ["how", "what", "who", "when", "where", "why", "which"].contains(&first.as_str());
            if asks || !comma && ["for", "the", "a", "an", "best", "my"].contains(&first.as_str()) {
                return format!("{}search google for {}", &t[..i], rest.strip_prefix("for ").unwrap_or(rest));
            }
        }
    }
    t
}
/// Whether it is an order, and clear enough to be carried out without a hand.
pub fn ordered(st: &State, text: &str) -> bool {
    // What Claude made of the same words a moment ago does not count here.
    let (rows, sure, _) = ruled(st, text.trim());
    // Something to play or to look for may have been said to somebody else.
    let talk = || deed::chatty(text) && deed::read(text, &|n| installed(st, n)).is_some_and(|d| d.iter().any(|d| matches!(d, Deed::Play(..) | Deed::Search(..))));
    sure && match rows.first().map(|h| &h.act) {
        Some(Act::Do(_)) => !talk(),
        // An answer is read.
        Some(Act::Copy(_)) => false,
        Some(_) => matches!(ask::read(text, &|n| named(st, n)), Wish::Open(_)),
        None => false,
    }
}
thread_local! {
    /// The names of the programs, taken apart. Doing that again with every key would take longer than a frame.
    static NAMES: RefCell<HashMap<String, Rc<ask::Name>>> = RefCell::default();
}
fn known(name: &str) -> Rc<ask::Name> {
    NAMES.with_borrow_mut(|m| match m.get(name) {
        Some(n) => n.clone(),
        None => m.entry(name.into()).or_insert(Rc::new(ask::Name::new(name))).clone(),
    })
}
/// Nobody asks any more.
pub fn forget_names() {
    NAMES.take();
    crate::views::ask::rest();
}
fn level(score: i32) -> usize {
    [ask::PLACE, ask::SHORT, ask::EXACT].iter().filter(|l| score >= **l).count()
}
/// Sites, folders and pages of the settings.
fn places<'a>() -> impl Iterator<Item = &'a str> {
    ask::sites().flat_map(|s| [&[s.0], s.2].concat()).chain(ask::FOLDERS.iter().map(|f| f.0)).chain(PAGES.iter().map(|p| p.0))
}
/// What has a name here even where no program is called that. "Whats app" would be a question otherwise.
static NAMED: LazyLock<HashSet<String>> = LazyLock::new(|| {
    let people = ask::ALIASES.iter().chain(ask::SHORTHAND).flat_map(|a| [&[a.0], a.1].concat());
    places().chain(people).map(ask::tight).collect()
});
/// Whether something on this computer, or a well known site, is called that.
fn named(st: &State, name: &str) -> bool {
    let n = ask::tight(name);
    NAMED.contains(&n) || st.apps.iter().any(|a| known(&a.name).is(&n) == Some(ask::EXACT))
}
/// Whether it is called that, also without its version and its maker: "Counter-Strike 2" is Counter-Strike.
fn installed(st: &State, name: &str) -> bool {
    let n = ask::tight(name);
    named(st, name) || st.apps.iter().any(|a| known(&a.name).is(&n).is_some())
}
/// Programs that have what was to be played in their name, "play solitaire". They stay, below the task.
fn also_meant(st: &State, act: &Act) -> Vec<Hit> {
    let Act::Do(a) = act else { return vec![] };
    let [Act::Play(said, _)] = &a[..] else { return vec![] };
    let t = ask::tight(said);
    if t.chars().count() < 4 {
        return vec![];
    }
    let mut v = openable(st, said);
    v.retain(|h| matches!(h.act, Act::Show(_)) && ask::tight(&h.title).contains(&t));
    v
}
/// Above everything else that Ask can find.
pub(crate) const TASK: i32 = 9000;
/// About as much of a title as a row of Ask shows.
const ONE_LINE: usize = 46;
/// What is to be done when more is asked for than to open something: "open Spotify and play ...", "volume 30". One row for
/// all of it. None where a name in it is not clear, because half of an order is worse than none.
fn task(st: &State, text: &str) -> Option<Hit> {
    // A name stays a name, even where it reads like an order.
    if named(st, text) {
        return None;
    }
    let deeds = deed::read(text, &|n| installed(st, n))?;
    match &deeds[..] {
        // The web row searches for all of it anyway, and "google ads report" may well be a file.
        [Deed::Search(..)] if deed::googles(text) => return None,
        // Whoever starts playing it wants to hear something.
        [Deed::ResumeSpotify] if text.to_lowercase().contains("start playing") => {}
        // "play spotify" is the program: where all of it names one thing, that is meant. Only the folder Music is not what
        // somebody wants who says "play music".
        [Deed::Play(..) | Deed::Resume | Deed::ResumeSpotify] => {
            let mut v = understood(st, text).2;
            sort(&mut v);
            let folder = v.first().is_some_and(|h| matches!(&h.act, Act::Url(u) if u.starts_with("shell:")));
            if one_is_clear(&v) && !folder {
                return None;
            }
        }
        // "Go to YouTube" opens it, as long as there is no window that could come to the front.
        [Deed::Window(Move::Front(n))] if clearly(st, n).is_some_and(|h| !in_a_window(st, &h.act)) => {
            let mut v = understood(st, text).2;
            sort(&mut v);
            if one_is_clear(&v) {
                return None;
            }
        }
        _ => {}
    }
    row_of(st, deeds, vec![])
}
/// One of the things to be done: the action, how it is said, its picture, and where or when it happens.
type Step = (Act, String, IconRef, String);
/// One row that does all of it, and says all of it. `more` comes behind the deeds.
fn row_of(st: &State, deeds: Vec<Deed>, more: Vec<Step>) -> Option<Hit> {
    let spotify = st.apps.iter().find(|a| ask::tight(&a.name) == "spotify").map(|a| IconRef::App(st.cfg.bar.icons.get(&a.id).unwrap_or(&a.id).clone()));
    let (mut acts, mut title, mut icons, mut sub, mut later) = (vec![], String::new(), vec![], String::new(), vec![]);
    let alone = deeds.len() + more.len() == 1;
    let steps: Option<Vec<Step>> = deeds.into_iter().map(|d| step(st, d, spotify.as_ref(), alone)).collect();
    let behind = more.into_iter().map(|(act, say, icon, sub)| (act, if sub.is_empty() { say } else { format!("{say}: {sub}") }, icon, String::new()));
    for (act, say, icon, place) in steps?.into_iter().chain(behind) {
        if acts.is_empty() {
            title = smooth_core::i18n::capital(&say);
        } else {
            let mut rest = say.chars();
            let first = rest.next().map(|c| c.to_lowercase().to_string()).unwrap_or_default();
            later.push(format!("{} {first}{}", tr("then"), rest.as_str()));
        }
        if sub.is_empty() {
            sub = place;
        }
        acts.push(act);
        icons.push(icon);
    }
    if !later.is_empty() {
        let all = format!("{title}, {}", later.join(", "));
        // Too long for one line: what comes after stands below, so that nothing is done unread.
        if all.chars().count() > ONE_LINE {
            sub = later.join(", ");
        } else {
            title = all;
        }
    }
    // The picture of a program says more than a sign does.
    let icon = icons.iter().find(|i| matches!(i, IconRef::App(_))).or(icons.first())?.clone();
    Some(hit(&title, &sub, icon, tr("Task"), Act::Do(acts), TASK))
}
/// The row for these jobs, if every one of them can be done.
pub fn row(st: &State, deeds: Vec<Deed>) -> Option<Hit> {
    row_of(st, deeds, vec![])
}
/// The name of a day, seen from today.
pub fn day_name(st: &State, d: Date) -> String {
    match d.days() - st.today().days() {
        0 => tr("Today").into(),
        1 => tr("Tomorrow").into(),
        _ => smooth_core::i18n::capital(&smooth_core::i18n::long_date(d)),
    }
}
/// "Today 17:00", "Tomorrow 7:00", "Monday, December 28 10:00".
pub fn day_and_time(st: &State, at: i64) -> String {
    format!("{} {}", day_name(st, Date::of(at)), st.clock(date::minutes(at)))
}
/// Whether this act is about a program that has a window.
fn in_a_window(st: &State, act: &Act) -> bool {
    matches!(act, Act::Show(id) if st.wins.iter().any(|w| st.owner.get(&w.hwnd) == Some(id)))
}
/// What becomes of windows. The names in it are what was said, and the act has ids. Nothing where one of them is not clear
/// or has no window that could be moved.
fn arrange(st: &State, m: Move) -> Option<Step> {
    let program = |said: &str| {
        let h = clearly(st, said)?;
        let Act::Show(id) = &h.act else { return None };
        in_a_window(st, &h.act).then(|| (id.clone(), h.title.clone(), h.icon.clone()))
    };
    let one = |say: &str, name: &str| say.replace("{}", name);
    let sign = |m, say: &str, glyph| Some((Act::Arrange(m), say.to_string(), IconRef::Glyph(glyph), String::new()));
    let (m, say, icon) = match m {
        Move::MinimizeAll => return sign(Move::MinimizeAll, tr("Minimize everything"), g::SCREEN),
        Move::Desktop => return sign(Move::Desktop, tr("Show desktop"), g::SCREEN),
        Move::Back => return sign(Move::Back, tr("Put it back where it was"), g::WINDOW),
        Move::Front(said) => {
            let h = clearly(st, &said)?;
            match h.act {
                Act::Show(id) if in_a_window(st, &Act::Show(id.clone())) => (Move::Front(id), one(tr("Bring up {}"), &h.title), h.icon),
                act => return Some((act, one(tr("Open {}"), &h.title), h.icon, String::new())),
            }
        }
        Move::Minimize(said) => {
            let (id, name, icon) = program(&said)?;
            (Move::Minimize(id), one(tr("Minimize {}"), &name), icon)
        }
        Move::Maximize(said) => {
            let (id, name, icon) = program(&said)?;
            (Move::Maximize(id), one(tr("Maximize {}"), &name), icon)
        }
        Move::Half(said, side) => {
            let (id, name, icon) = program(&said)?;
            (Move::Half(id, side), one(if side == Side::Left { tr("{} on the left") } else { tr("{} on the right") }, &name), icon)
        }
        Move::Beside(left, right) => {
            let ((a, left, icon), (b, right, _)) = (program(&left)?, program(&right)?);
            if a == b {
                return None;
            }
            // One after the other: the first name may have the sign for a name in it.
            let (start, end) = tr("{} and {} side by side").split_once("{}")?;
            (Move::Beside(a, b), format!("{start}{left}{}", one(end, &right)), icon)
        }
    };
    Some((Act::Arrange(m), say, icon, String::new()))
}
/// How a deed is carried out and what its row says. `alone`: it is the only one, and the second line of the row is free for
/// the place or the time. Otherwise they are said with it.
fn step(st: &State, deed: Deed, spotify: Option<&IconRef>, alone: bool) -> Option<Step> {
    let fill = |s: &str, with: &str| s.replace("{}", with);
    let plain = |act, say: &str, glyph| (act, say.to_string(), IconRef::Glyph(glyph), String::new());
    let by_so_much = |by: i32, more: &str, less: &str| fill(if by > 0 { more } else { less }, &by.unsigned_abs().to_string());
    // What is to happen later says when, and is never cut off before that.
    let timed = |act, say: &str, text: &str, when: String, glyph| {
        let full = if alone { text.to_string() } else { format!("{when}, {text}") };
        (act, fill(say, &full), IconRef::Glyph(glyph), if alone { when } else { String::new() })
    };
    let engine = st.cfg.search.engine;
    // Without the program, what was meant for Spotify goes to YouTube, and the row says so.
    let missing = |on: On| on == On::Spotify && spotify.is_none();
    let at = |on: On| match on {
        On::Spotify if spotify.is_some() => (On::Spotify, "Spotify"),
        On::Spotify => (On::YouTube, tr("YouTube, as Spotify is not installed")),
        On::YouTube => (On::YouTube, "YouTube"),
        On::Google => (On::Google, engine.name()),
    };
    let picture = |on: On| match on {
        On::Spotify if !missing(on) => spotify.cloned().unwrap_or(IconRef::Glyph(g::PLAY)),
        On::Google => IconRef::Glyph(g::GLOBE),
        _ => IconRef::Glyph(g::PLAY),
    };
    Some(match deed {
        Deed::Open(name) => {
            let h = clearly(st, &name)?;
            (h.act, fill(tr("Open {}"), &h.title), h.icon, String::new())
        }
        Deed::Play(song, on) if on != On::Google => {
            let (on, place) = at(on);
            (Act::Play(song.clone(), on), fill(tr("Play {}"), &song), picture(on), place.into())
        }
        Deed::Play(what, _) => (Act::Url(engine.url(&what)), fill(tr("Search for {}"), &what), picture(On::Google), engine.name().into()),
        Deed::Search(what, on) => {
            let (on, place) = at(on);
            let url = match on {
                On::Spotify => format!("spotify:search:{}", search::encode(&what)),
                On::YouTube => player::results_page(&what),
                On::Google => engine.url(&what),
            };
            (Act::Url(url), fill(tr("Search for {}"), &what), picture(on), place.into())
        }
        Deed::Close(name) => {
            let h = clearly(st, &name)?;
            let Act::Show(id) = &h.act else { return None };
            if !in_a_window(st, &h.act) {
                return None;
            }
            (Act::AskClose(id.clone()), fill(tr("Close {}"), &h.title), h.icon, String::new())
        }
        Deed::Lock => plain(Act::Session(Session::Lock), tr("Lock"), g::LOCK),
        Deed::Sleep => plain(Act::Session(Session::Sleep), tr("Sleep"), g::POWER),
        Deed::Restart => plain(Act::Session(Session::Restart), tr("Restart"), g::RESTART),
        Deed::ShutDown => plain(Act::Session(Session::ShutDown), tr("Shut down"), g::POWER),
        Deed::Off(Radio::Wifi) => plain(Act::RadioOff(Radio::Wifi), tr("Turn Wi-Fi off"), g::WIFI[0]),
        Deed::Off(Radio::Bluetooth) => plain(Act::RadioOff(Radio::Bluetooth), tr("Turn Bluetooth off"), g::BLUETOOTH),
        Deed::Pause => plain(Act::Playing(false), tr("Pause"), g::PAUSE),
        Deed::Resume => plain(Act::Playing(true), tr("Resume"), g::PLAY),
        Deed::Next => plain(Act::Media(Cmd::Next), tr("Next song"), g::NEXT),
        Deed::Previous => plain(Act::Media(Cmd::Prev), tr("Previous song"), g::PREV),
        Deed::Volume(v) => plain(Act::Volume(v), &fill(tr("Volume {}%"), &v.to_string()), if v == 0 { g::MUTE } else { g::VOLUME[2] }),
        // The usual step goes without a number.
        Deed::Louder(by) if by.abs() == 10 => plain(Act::Louder(by), if by > 0 { tr("Louder") } else { tr("Quieter") }, g::VOLUME[if by > 0 { 3 } else { 1 }]),
        Deed::Louder(by) => plain(Act::Louder(by), &by_so_much(by, tr("Louder by {}%"), tr("Quieter by {}%")), g::VOLUME[if by > 0 { 3 } else { 1 }]),
        Deed::ResumeSpotify if spotify.is_some() => (Act::ResumeSpotify, tr("Play music").to_string(), picture(On::Spotify), "Spotify".into()),
        Deed::ResumeSpotify => {
            let (on, place) = at(On::Spotify);
            (Act::Play("music".into(), on), tr("Play music").to_string(), picture(on), place.into())
        }
        Deed::Mute(true) => plain(Act::Muted(true), tr("Mute"), g::MUTE),
        Deed::Mute(false) => plain(Act::Muted(false), tr("Unmute"), g::VOLUME[2]),
        Deed::Timer(s) => plain(Act::Timer(s), &format!("{} {}", tr("Timer"), date::exact(s)), g::TIMER),
        Deed::Replay => {
            let title = st.track.as_ref().map_or(String::new(), |t| t.title.clone());
            (Act::Replay, tr("From the beginning").into(), IconRef::Glyph(g::PREV), title)
        }
        Deed::Bright(v) => plain(Act::Bright(v), &fill(tr("Brightness {}%"), &v.to_string()), g::SUN),
        Deed::Brighter(by) if by.abs() == 10 => plain(Act::Brighter(by), if by > 0 { tr("Brighter") } else { tr("Dimmer") }, g::SUN),
        Deed::Brighter(by) => plain(Act::Brighter(by), &by_so_much(by, tr("Brighter by {}%"), tr("Dimmer by {}%")), g::SUN),
        Deed::On(Radio::Wifi) => plain(Act::RadioOn(Radio::Wifi), tr("Turn on Wi-Fi"), g::NETWORK),
        Deed::On(Radio::Bluetooth) => plain(Act::RadioOn(Radio::Bluetooth), tr("Turn on Bluetooth"), g::BLUETOOTH),
        // Without a timer there is nothing to be done to it.
        Deed::MoreTime(s) => {
            st.timer.as_ref()?;
            plain(Act::MoreTime(s), &fill(tr("Timer: {} more"), &date::exact(s)), g::TIMER)
        }
        Deed::TimerStop => {
            let left = fill(tr("{} left"), &date::countdown(left(st.timer.as_ref()?)));
            (Act::TimerStop, tr("Stop the timer").into(), IconRef::Glyph(g::STOP), left)
        }
        Deed::TimerPause(on) => {
            st.timer.as_ref().filter(|t| t.paused.is_some() != on)?;
            plain(Act::TimerPause, if on { tr("Pause the timer") } else { tr("Resume the timer") }, g::TIMER)
        }
        Deed::Remind(text, w) => {
            let at = w.at(st.now)?;
            let wake = matches!(w, When::At { wake: true, .. });
            // What was read is what is kept: "at 5" is decided now, and "in ten minutes" counts from the moment it is done.
            let fixed = if matches!(w, When::In(_)) { w } else { When::Fixed(at) };
            let (act, when) = (Act::Remind(text.clone(), fixed, wake), day_and_time(st, at));
            match (wake, text.is_empty()) {
                (true, _) if alone => (act, tr("Wake me").into(), IconRef::Glyph(g::BELL), format!("{when}. {}", tr("Rings only while the laptop is on and awake"))),
                (true, _) => plain(act, &format!("{}: {when}", tr("Wake me")), g::BELL),
                (_, true) if alone => (act, tr("Reminder").into(), IconRef::Glyph(g::BELL), when),
                (_, true) => plain(act, &format!("{}: {when}", tr("Reminder")), g::BELL),
                _ => timed(act, tr("Remind me: {}"), &text, when, g::BELL),
            }
        }
        Deed::Todo(text, day) => {
            let d = day.date(st.today());
            timed(Act::Todo(text.clone(), d), tr("To do: {}"), &text, day_name(st, d), g::TODO)
        }
        // Windows lets him choose, as with its own keys.
        Deed::Shot(Area::Choose) => plain(Act::Url("ms-screenclip:".into()), tr("Screenshot"), g::PICTURE),
        Deed::Shot(area) => plain(Act::Shot(area), of_what(area), g::PICTURE),
        Deed::Nothing => plain(Act::Close, tr("Never mind"), g::CLOSE),
        Deed::Window(m) => arrange(st, m)?,
        Deed::Memory => plain(Act::Memory(true), tr("What I know about you"), g::PERSON),
    })
}
/// Seconds that are left, as the timer shows them.
pub fn left(t: &Timer) -> i64 {
    t.left().as_secs_f32().ceil() as i64
}
fn of_what(a: Area) -> &'static str {
    match a {
        Area::Choose => tr("Screenshot"),
        Area::All => tr("Screenshot of the whole screen"),
        Area::Window => tr("Screenshot of this window"),
        Area::TopLeft => tr("Screenshot of the top left corner"),
        Area::TopRight => tr("Screenshot of the top right corner"),
        Area::BottomLeft => tr("Screenshot of the bottom left corner"),
        Area::BottomRight => tr("Screenshot of the bottom right corner"),
        Area::Left => tr("Screenshot of the left half"),
        Area::Right => tr("Screenshot of the right half"),
        Area::Top => tr("Screenshot of the top half"),
        Area::Bottom => tr("Screenshot of the bottom half"),
    }
}
/// The act of the row with what Claude wants to have done, for `app`, where `brain::may` says that no hand is needed. Only
/// where that row is all there is in his answer: the panel goes with it, and nothing else may go unread. A job for the
/// worker alone is such an act too, and words for another chat never are.
pub fn answered(st: &State) -> Option<Act> {
    let Brain::Answer { answer: a, done: false } = &st.brain else { return None };
    let here = st.cfg.ai.brain && st.draft(Field::Search).trim() == st.brain_said && !deed::doubtful(&st.brain_said);
    let mut one = a.tell.is_none() && a.keep.is_none() && (a.work.is_none() || a.deeds.is_empty()) && (a.pilot.is_none() || a.work.is_none() && a.deeds.is_empty());
    one &= a.plan.is_empty() || a.work.is_none() && a.deeds.is_empty() && a.pilot.is_none();
    if !here || !one {
        return None;
    }
    from_claude(st, &st.brain_said).into_iter().map(|h| h.act).find(|a| matches!(a, Act::Do(_) | Act::Work(_) | Act::Pilot(_) | Act::Planned(_)))
}
/// The one thing that is clearly meant by a name, if there is one.
pub(crate) fn clearly(st: &State, name: &str) -> Option<Hit> {
    let (_, wish, mut v) = understood(st, &format!("open {name}"));
    sort(&mut v);
    (matches!(wish, Wish::Open(_)) && one_is_clear(&v)).then(|| v.swap_remove(0))
}
/// Whether the first of these, the best one first, is clearly meant.
fn one_is_clear(v: &[Hit]) -> bool {
    let best = v.first().map_or(0, |h| level(h.score));
    best > 0 && v.get(1).is_none_or(|h| level(h.score) < best)
}
/// The text that was meant, what it asks for, and what there is of that.
fn understood(st: &State, text: &str) -> (String, Wish, Vec<Hit>) {
    let read = |t: &str| {
        let w = ask::read(t, &|n| named(st, n));
        let v = match &w {
            Wish::Question(_) => vec![],
            Wish::Open(n) | Wish::Name(n) => openable(st, n),
        };
        (t.to_string(), w, v)
    };
    let best = |v: &[Hit]| v.iter().map(|h| h.score).max().unwrap_or(0);
    let first = read(text);
    // An order or a question that was understood is what was meant.
    if best(&first.2) >= ask::PLACE || !matches!(first.1, Wish::Name(_)) || !text.chars().any(smooth_core::is_rtl) {
        return first;
    }
    // Perhaps the keyboard was still in Arabic.
    let fits = |r: &(String, Wish, Vec<Hit>)| match &r.1 {
        Wish::Open(_) => best(&r.2) > best(&first.2),
        // In English it has nothing but letters in it then.
        Wish::Question(_) => first.2.is_empty() && r.0.chars().all(|c| c.is_ascii_alphanumeric() || c == ' '),
        // A word of Arabic would find something by chance: "رد" is "v]", and that is no way to ask for Voice access. So it
        // has to be a whole name or an address. "لا" is "gh", which looks things up in GitHub.
        Wish::Name(n) => best(&r.2) >= ask::PLACE || search::as_url(n).is_some() || search::shortcut(n).is_some_and(|s| s.0 != "GitHub"),
    };
    let other = search::other_keys(text).iter().map(|t| read(t)).filter(|r| fits(r)).max_by_key(|r| best(&r.2));
    other.unwrap_or(first)
}
/// The name to look for among the files, if there is one.
pub fn wanted(st: &State, text: &str) -> String {
    // A task names no file.
    if st.message(text).is_some() || small(st, text.trim()).is_some() || task(st, text.trim()).is_some() {
        return String::new();
    }
    match understood(st, text.trim()).1 {
        Wish::Question(_) => String::new(),
        Wish::Open(n) | Wish::Name(n) => n,
    }
}
/// All that can be said after "open". Files are not in it: a word that was understood wrongly must not start one.
pub fn names(st: &State) -> Vec<String> {
    // What is open or pinned comes first, so that the others are what falls away.
    let (first, rest): (Vec<_>, Vec<_>) = st.apps.iter().partition(|a| st.tasks.iter().any(|t| t.id == a.id));
    let known = ask::ALIASES.iter().flat_map(|a| [&[a.0], a.1].concat());
    first.iter().map(|a| a.name.as_str()).chain(places()).chain(known).chain(rest.iter().map(|a| a.name.as_str())).map(String::from).collect()
}
fn openable(st: &State, name: &str) -> Vec<Hit> {
    // "The browser" is the one from the settings, if it is there.
    let own = Some(st.cfg.search.browser.as_str()).filter(|b| !b.is_empty() && ["browser", "متصفح", "المتصفح"].iter().any(|n| ask::tight(n) == ask::tight(name)));
    let name = own.filter(|b| st.apps.iter().any(|a| known(&a.name).is(&ask::tight(b)).is_some())).unwrap_or(name);
    let names: Vec<&str> = [Some(name), ask::alias(name)].into_iter().flatten().collect();
    let tight: Vec<String> = names.iter().map(|n| ask::tight(n)).collect();
    let same = |x: &str| {
        let x = known(x);
        tight.iter().filter_map(|n| x.is(n)).max()
    };
    // Read as other keys, Arabic is in the middle of many names by chance: "اخ" is "ho", as in "Photos". So it has to
    // begin a word there. What is called something in Arabic may have it anywhere.
    let arabic = |t: &str| t.chars().any(smooth_core::is_rtl);
    let odd = arabic(name);
    // Many words make many points, but never a certainty.
    let like = |x: &str| names.iter().filter_map(|n| search::score(n, x)).max().filter(|s| !odd || *s > 500 || arabic(x)).map(|s| s.min(2000));
    let place = |all: &[&str]| all.iter().find_map(|x| same(x)).map(|_| ask::PLACE).or_else(|| all.iter().filter_map(|x| like(x)).max().map(|s| s - 45));
    let mut v = vec![];
    // Three letters and Enter must not start an uninstaller. Start has those, for whoever looks for one.
    for a in st.apps.iter().filter(|a| !ask::takes_away(&a.name)) {
        if let Some(s) = same(&a.name).or_else(|| like(&a.name)) {
            let known = st.tasks.iter().any(|t| t.id == a.id) as i32 * 25;
            let key = st.cfg.bar.icons.get(&a.id).unwrap_or(&a.id);
            v.push(hit(&a.name, "", IconRef::App(key.clone()), if a.id.starts_with("steam:") { tr("Game") } else { tr("App") }, Act::Show(a.id.clone()), s + known));
        }
    }
    for (name, url, also) in ask::sites() {
        if let Some(s) = place(&[&[*name], *also].concat()) {
            v.push(hit(name, tr("Open in the browser"), IconRef::Glyph(g::GLOBE), tr("Web"), Act::Url(url.to_string()), s));
        }
    }
    for (name, path) in ask::FOLDERS {
        if let Some(s) = place(&[name, tr(name)]) {
            v.push(hit(tr(name), "", IconRef::Glyph(g::FOLDER), tr("Folder"), Act::Url(path.to_string()), s));
        }
    }
    for (name, url, glyph) in PAGES {
        if let Some(s) = place(&[name, tr(name)]) {
            v.push(hit(tr(name), tr("Windows settings"), IconRef::Glyph(*glyph), tr("Settings"), Act::Url(url.to_string()), s));
        }
    }
    for w in st.wins.iter().filter(|_| name.chars().count() >= 3) {
        if let Some(s) = like(&w.title).filter(|s| *s > 100) {
            let id = st.owner.get(&w.hwnd).cloned().unwrap_or_default();
            v.push(hit(&w.title, &st.app_name(&id), IconRef::App(id), tr("Open window"), Act::Window(w.hwnd), s - 70));
        }
    }
    if let Some((site, url)) = search::shortcut(name) {
        let what = name.split_once(' ').map_or("", |n| n.1);
        v.push(hit(&format!("{site}: {what}"), "", IconRef::Glyph(g::GLOBE), tr("Web"), Act::Url(url), 950));
    }
    if let Some(u) = search::as_url(name) {
        v.push(hit(name, tr("Open in the browser"), IconRef::Glyph(g::GLOBE), tr("Web"), Act::Url(u), 940));
    }
    v
}
/// The row that was marked, in a list that changed by itself: Enter has to do what was read.
fn still(old: &[Hit], marked: usize, new: &[Hit]) -> Option<usize> {
    let was = old.get(marked)?;
    // Where Claude was asked, or is thinking, his answer comes. Nothing could be done with that row, so nothing changes under
    // the finger. Any other row of his has to be the very same.
    let asked = helps(was) && matches!(was.act, Act::AskHere(..) | Act::None);
    let of_claude = |h: &Hit| helps(h) || matches!(h.act, Act::Copy(_));
    new.iter().position(|h| if asked { of_claude(h) } else { same(&h.act, &was.act) })
}
/// Whether something of weight came into the marked row by itself, so that Enter would now do what nobody has read. An answer
/// that is only copied is not.
pub fn came_under(was: Option<&Act>, now: Option<&Act>) -> bool {
    now.is_some_and(|n| matches!(n, Act::Tell(..) | Act::Work(_) | Act::Keep(_) | Act::Do(_) | Act::Planner(..) | Act::WhatsApp(_) | Act::Pilot(_) | Act::Planned(_)) && !was.is_some_and(|w| same(w, n)))
}
/// Whether two acts do the same. Only for those that a row of Ask can have; any other is not the same as anything.
pub(crate) fn same(a: &Act, b: &Act) -> bool {
    match (a, b) {
        (Act::Do(a), Act::Do(b)) => a.len() == b.len() && a.iter().zip(b).all(|(a, b)| same(a, b)),
        (Act::Show(a), Act::Show(b)) | (Act::Launch(a), Act::Launch(b)) | (Act::AskClose(a), Act::AskClose(b)) | (Act::Url(a), Act::Url(b)) | (Act::Work(a), Act::Work(b)) | (Act::Keep(a), Act::Keep(b)) => a == b,
        (Act::Window(a), Act::Window(b)) => a == b,
        (Act::Pilot(a), Act::Pilot(b)) => a == b,
        (Act::Planned(a), Act::Planned(b)) => a == b,
        (Act::Playing(a), Act::Playing(b)) | (Act::Muted(a), Act::Muted(b)) | (Act::Memory(a), Act::Memory(b)) => a == b,
        (Act::Media(a), Act::Media(b)) => a == b,
        (Act::Volume(a), Act::Volume(b)) | (Act::Bright(a), Act::Bright(b)) => a == b,
        (Act::Louder(a), Act::Louder(b)) | (Act::Brighter(a), Act::Brighter(b)) => a == b,
        (Act::Timer(a), Act::Timer(b)) | (Act::MoreTime(a), Act::MoreTime(b)) => a == b,
        (Act::Play(a, x), Act::Play(b, y)) => a == b && x == y,
        (Act::RadioOn(a), Act::RadioOn(b)) | (Act::RadioOff(a), Act::RadioOff(b)) => a == b,
        (Act::Session(a), Act::Session(b)) => a == b,
        (Act::Remind(a, at, wake), Act::Remind(b, when, ring)) => a == b && at == when && wake == ring,
        (Act::Todo(a, x), Act::Todo(b, y)) => a == b && x == y,
        (Act::Shot(a), Act::Shot(b)) => a == b,
        (Act::Arrange(a), Act::Arrange(b)) => a == b,
        (Act::Tell(a, x), Act::Tell(b, y)) => a == b && x == y,
        (Act::WorkSeen(a), Act::WorkSeen(b)) => a == b,
        (Act::WhatsApp(a), Act::WhatsApp(b)) => a == b,
        (Act::Planner(a, x, _), Act::Planner(b, y, _)) => a == b && x == y,
        (Act::ResumeSpotify, Act::ResumeSpotify) | (Act::Replay, Act::Replay) | (Act::Close, Act::Close) => true,
        (Act::TimerStop, Act::TimerStop) | (Act::TimerPause, Act::TimerPause) => true,
        // There is only ever one answer, and it is read and not done.
        (Act::Copy(_), Act::Copy(_)) => true,
        _ => false,
    }
}
/// The files have arrived. Nothing, if the marked row would have to go for them.
pub fn asked_files(old: &[Hit], marked: usize, files: &[smooth_platform::files::Hit]) -> Option<(Vec<Hit>, usize)> {
    let mut v: Vec<Hit> = old.iter().filter(|h| !matches!(h.icon, IconRef::File(_))).cloned().collect();
    v.extend(files.iter().map(|f| Hit { more: vec![], ..file_hit(f) }));
    sort(&mut v);
    v = fitting(v, None);
    let at = still(old, marked, &v).filter(|i| *i < crate::views::ask::ROWS)?;
    Some((v, at))
}
/// The same as `refresh`, for Ask. It must not get the list of Start, because that has Lock and Sleep in it.
pub fn asked_again(st: &State, text: &str, old: &[Hit], marked: usize) -> (Vec<Hit>, usize) {
    let mut v = found(st, text).0;
    v.extend(old.iter().filter(|h| matches!(h.icon, IconRef::File(_))).cloned());
    sort(&mut v);
    if !text.trim().is_empty() {
        // The answer of Claude may be a long one, and somebody may have gone down past it while it was on its way.
        let stays = still(old, marked, &v);
        v = fitting(v, stays);
    }
    let at = still(old, marked, &v).filter(|i| *i < crate::views::ask::ROWS).unwrap_or(0);
    (v, at)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn state() -> State {
        let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, polish: false };
        let mut st = State::new(Default::default(), look);
        st.apps = ["Notepad", "Notion", "Steam", "Calculator"].iter().map(|n| smooth_platform::apps::App { id: n.to_lowercase(), name: n.to_string(), ..Default::default() }).collect();
        st
    }
    #[test]
    fn the_obvious_answer_comes_first() {
        let st = state();
        let first = |q: &str| results(&st, q)[0].title.clone();
        assert_eq!(first("notep"), "Notepad");
        assert_eq!(first("2+2*3"), "8");
        assert_eq!(first("timer 10"), "Timer 10m");
        assert_eq!(first("yt lofi beats"), "YouTube: lofi beats");
        assert_eq!(first("rust-lang.org"), "rust-lang.org");
        assert_eq!(first("shut"), "Shut down");
        assert_eq!(first("how tall is the eiffel tower"), "how tall is the eiffel tower");
        assert!(results(&st, "  ").is_empty());
    }
    /// What was heard, all the way: put right, and carried out by itself or not. `None`: it waits for Enter.
    fn heard(t: &str) -> Option<String> {
        let mut st = state();
        for n in ["Spotify", "Google Chrome", "Claude", "Clock", "YouTube Music"] {
            st.apps.push(smooth_platform::apps::App { id: n.to_lowercase(), name: n.into(), ..Default::default() });
        }
        let all = names(&st);
        let all: Vec<&str> = all.iter().map(|n| n.as_str()).filter(|n| n.is_ascii()).collect();
        let t = spelled(&st, &all, t);
        (ordered(&st, &t) && !deed::unfinished(&t)).then(|| asked(&st, &t).0[0].title.clone())
    }
    #[test]
    fn orders_that_are_heard_are_carried_out() {
        for (t, want) in [
            ("Open Spotify and play Through the wire by Kanye West.", "Play Through the wire by Kanye West"),
            ("Open Spotify, play Through the Wire by Kanye West.", "Play Through the Wire by Kanye West"),
            ("Open Spatifi and play Through the wire by Kanye West.", "Play Through the wire by Kanye West"),
            ("Hey Jarvis, open Chrome.", "Google Chrome"),
            ("Can you play Hello by Adele?", "Play Hello by Adele"),
            ("Open calc.", "Calculator"),
            ("Set the volume to 30%.", "Volume 30%"),
            ("Raise the volume.", "Louder"),
            ("Start the music.", "Resume"),
            ("Google the weather in Lisbon.", "Search for the weather in Lisbon"),
            ("Google how to tie a tie.", "Search for how to tie a tie"),
            ("Set a timer for ten minutes.", "Timer 10m"),
            ("Play Hello by Adele on Spatifi and turn the volume up.", "Play Hello by Adele, then louder"),
            ("Open Spotify play some music.", "Play music"),
            ("Play Thank U, Next by Ariana Grande.", "Play Thank U Next by Ariana Grande"),
            ("Start playing Hello by Adele.", "Play Hello by Adele"),
            ("Start playing Steam.", "Steam"),
            ("Start playing Spotify.", "Play music"),
            ("Google, what is the capital of Portugal?", "Search for what is the capital of Portugal"),
            ("Google what's the weather in Lisbon.", "Search for what's the weather in Lisbon"),
            ("Google what\u{2019}s the weather in Lisbon.", "Search for what\u{2019}s the weather in Lisbon"),
            ("Search for pasta recipes, play some music.", "Search for pasta recipes, then resume"),
            ("Hey Jarvis, open Spatifi play Through the Wire.", "Play Through the Wire"),
            ("Pause the music, open Cloud app.", "Pause, then open Claude"),
            ("ممكن تفتح لي كروم", "Google Chrome"),
            ("Can you play some music?", "Resume"),
            ("ممكن تفتح سبوتيفاي وتشغل تملي معاك", "Play تملي معاك"),
            ("شغل فيروز واعمل تايمر ١٠ دقايق", "Play فيروز, then timer 10m"),
        ] {
            assert_eq!(heard(t).as_deref(), Some(want), "{t}");
        }
    }
    #[test]
    fn what_is_said_to_somebody_else_waits() {
        for t in [
            "Google Drive.", "Google says it is closed on Fridays.", "Google, the company, is closed.", "Google's the best.", "Let's play football.", "Can you play the guitar?", "Put on your shoes.", "Look for your keys.", "I want to play outside.", "Spotify.", "Chrome", "What time is it?", "Open Spotify and", "Set a timer for one hour and", "We need to start working on the report.",
            "I think he will open it then.", "شغلي تعبني أوي النهارده", "عايز شغل", "دور على مفاتيحك", "Close the door.", "Go to bed.", "Thank you.", "Stop it, both of you.",
        ] {
            assert_eq!(heard(t), None, "{t}");
        }
    }
    #[test]
    fn an_update_is_no_new_name() {
        let old = state().apps;
        let mut new = old.clone();
        new.reverse();
        new[0].place = "elsewhere".into();
        assert!(!renamed(&old, &new));
        new[0].name = "Something new".into();
        assert!(renamed(&old, &new));
        assert!(renamed(&old, &old[1..]));
    }
    #[test]
    fn nothing_turns_the_computer_off_at_once() {
        let st = state();
        for q in ["shut", "shut down", "restart", "sign out", "s", "r", "re"] {
            assert!(!results(&st, q).iter().any(|h| matches!(h.act, Act::Session(Session::Restart | Session::ShutDown | Session::SignOut))), "{q}");
        }
        assert!(results(&st, "shut").iter().any(|h| matches!(h.act, Act::Open(What::Menu(Menu::Leave(Session::ShutDown))))));
    }
    #[test]
    fn pinning_from_the_results_can_be_taken_back() {
        let mut st = state();
        st.results = results(&st, "notep");
        let can = |st: &State, on: bool| st.results[0].more.iter().any(|m| matches!(&m.2, Act::StartPin(id, x) if id == "notepad" && *x == on));
        assert!(can(&st, true) && !can(&st, false));
        st.cfg.bar.start_pins = Some(vec!["notepad".into()]);
        pins_changed(&mut st);
        assert!(can(&st, false) && !can(&st, true));
        assert!(st.results.iter().filter(|h| !matches!(h.act, Act::Launch(_))).all(|h| h.more.is_empty()));
    }
    #[test]
    fn an_app_can_be_found_and_removed() {
        let mut st = state();
        let what = |st: &State, id: &str| with_app(st, id).concat().iter().map(|m| m.1).collect::<Vec<_>>();
        let (at, off) = ("Open file location", "Uninstall…");
        assert!(![at, off].iter().any(|t| what(&st, "notepad").contains(t)));
        (st.apps[0].target, st.apps[0].remove) = (r"C:\Notes\n.exe".into(), Remove::Entry(Default::default()));
        assert!([at, off].iter().all(|t| what(&st, "notepad").contains(t)));
        // Nothing goes without a question.
        assert!(with_app(&st, "notepad")[2].iter().all(|m| matches!(&m.2, Act::Open(What::Menu(Menu::Uninstall(id))) if id == "notepad")));
        (st.apps[1].id, st.apps[1].place) = ("Notion_x!App".into(), r"C:\Apps\Notion".into());
        assert!([at, "App settings"].iter().all(|t| what(&st, "Notion_x!App").contains(t)));
        assert!(what(&st, r"D:\tool.exe").contains(&at));
    }
    /// Reads the sources, so that no text of the interface is forgotten.
    #[test]
    fn everything_has_a_translation() {
        fn walk(dir: &std::path::Path, out: &mut Vec<String>) {
            for f in std::fs::read_dir(dir).unwrap().flatten() {
                if f.path().is_dir() {
                    walk(&f.path(), out);
                } else if f.path().extension().is_some_and(|e| e == "rs") {
                    let s = std::fs::read_to_string(f.path()).unwrap();
                    out.extend(s.split("tr(\"").skip(1).filter_map(|t| Some(t[..t.find("\")")?].to_string())));
                }
            }
        }
        let mut all: Vec<String> = PAGES.iter().map(|p| p.0).chain(ask::FOLDERS.iter().map(|f| f.0)).map(String::from).collect();
        walk(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src"), &mut all);
        all.retain(|t| !t.contains("\").skip"));
        assert!(all.len() > 300);
        let missing: Vec<_> = all.iter().filter(|t| !smooth_core::i18n::known(t)).collect();
        assert!(missing.is_empty(), "{missing:?}");
    }
    fn with(names: &[&str]) -> State {
        let mut st = state();
        st.apps = names.iter().map(|n| smooth_platform::apps::App { id: n.to_lowercase(), name: n.to_string(), ..Default::default() }).collect();
        st
    }
    const LAPTOP: &[&str] = &[
        "Google Chrome",
        "Google Play Games",
        "Microsoft Edge",
        "Claude",
        "Word",
        "Excel",
        "Steam",
        "WhatsApp",
        "Notepad",
        "Settings",
        "Visual Studio Code",
        "Open Broadcaster Software",
        "GitHub Desktop",
        "Minecraft Launcher",
        "Minecraft Education",
        "Roblox Studio",
        "Hi-Fi Player",
        "Photos",
        "Voice access",
        "Uninstall",
        "Uninstall Blender",
        "Uninstall LocalServiceComponents",
        "VLC media player - reset preferences and cache files",
    ];
    fn to(a: &Act) -> String {
        match a {
            Act::Show(id) => id.clone(),
            Act::Url(u) => u.clone(),
            Act::Window(w) => w.to_string(),
            _ => panic!("Ask only opens things"),
        }
    }
    #[test]
    fn ask_opens_what_was_meant() {
        let mut st = with(LAPTOP);
        st.wins = vec![smooth_platform::wins::Win { hwnd: 7, title: "Budget 2027".into(), aumid: "excel".into(), exe: String::new(), pid: 1, minimized: false, monitor: 1 }];
        for (text, act) in [
            ("open chrome", "google chrome"),
            ("Open Google Chrome.", "google chrome"),
            ("notepad", "notepad"),
            ("can you open visual studio code?", "visual studio code"),
            ("Open Broadcaster Software", "open broadcaster software"),
            ("open whats app", "whatsapp"),
            ("open whatsapp web", "https://web.whatsapp.com/"),
            ("open google", "https://www.google.com/"),
            ("open youtube", "https://www.youtube.com/"),
            ("open the downloads folder", "shell:Downloads"),
            ("open desktop", "shell:Desktop"),
            ("open my computer", "shell:MyComputerFolder"),
            ("open wifi settings", "ms-settings:network-wifi"),
            ("open bluetooth", "ms-settings:bluetooth"),
            ("open brightness", "ms-settings:display"),
            ("open volume", "ms-settings:sound"),
            ("open battery", "ms-settings:powersleep"),
            ("open settings", "settings"),
            ("open the settings app", "settings"),
            ("open windows settings", "settings"),
            ("افتح إعدادات الويندوز", "settings"),
            ("open minecraft", "minecraft launcher"),
            ("i want to play minecraft", "minecraft launcher"),
            ("العب ماينكرافت", "minecraft launcher"),
            ("can u open microsoft word pls", "word"),
            ("open fb", "https://www.facebook.com/"),
            ("open the browser", "google chrome"),
            ("انا عايز افتح المتصفح", "google chrome"),
            ("افتح انستغرام", "https://www.instagram.com/"),
            ("افتح جوجل ماب", "https://www.google.com/maps"),
            ("افتح الايميل", "https://mail.google.com/"),
            ("ادخل ع اليوتيوب", "https://www.youtube.com/"),
            ("افتح كروم", "google chrome"),
            ("افتحلي الواتساب لو سمحت", "whatsapp"),
            ("عايز افتح التنزيلات", "shell:Downloads"),
            ("شغل ستيم", "steam"),
            ("ممكن تفتحلي الفيسبوك", "https://www.facebook.com/"),
            ("افتح إعدادات الصوت", "ms-settings:sound"),
            ("افتح الإعدادات", "settings"),
            ("افتح سطح المكتب", "shell:Desktop"),
            // The keyboard was still in Arabic: "open chrome", "open word", "steam".
            ("خحثى ؤاقخةث", "google chrome"),
            ("خحثى صخقي", "word"),
            ("سفثشة", "steam"),
        ] {
            let (v, sure) = asked(&st, text);
            assert!(sure, "{text}");
            assert_eq!(to(&v[0].act), act, "{text}");
        }
        // Not certain, but there.
        for (text, act) in [
            ("open chr", "google chrome"),
            ("خحثى ؤاق", "google chrome"),
            ("open budget", "7"),
            ("open rust-lang.org", "https://rust-lang.org"),
            ("yt lofi beats", "https://www.youtube.com/results?search_query=lofi%20beats"),
            // The same on the Arabic keyboard.
            ("غف مخبه", "https://www.youtube.com/results?search_query=lofi"),
        ] {
            let (v, sure) = asked(&st, text);
            assert!(!sure, "{text}");
            assert_eq!(to(&v[0].act), act, "{text}");
        }
        assert!(asked(&st, " ").0.is_empty());
    }
    #[test]
    fn a_word_of_arabic_finds_nothing_by_chance() {
        let mut st = with(LAPTOP);
        // As other keys these are "'rs", "]ul", "v]", "ud]", "p[." and, for "don't forget", "gh jksn".
        for text in ["طقس", "دعم", "رد", "عيد", "حجز", "لا تنسى", "open رد", "افتح دعم", "اخ"] {
            let (v, sure) = asked(&st, text);
            assert!(!sure && to(&v[0].act).starts_with("https://www.google.com/search"), "{text}: {}", v[0].title);
        }
        // What begins a word is found, and so is a window that is called something in Arabic.
        st.wins = vec![smooth_platform::wins::Win { hwnd: 7, title: "خطة العمل".into(), aumid: "word".into(), exe: String::new(), pid: 1, minimized: false, monitor: 1 }];
        for (text, act) in [("ؤاق", "google chrome"), ("حاخ", "photos"), ("خطة", "7"), ("افتح عمل", "7")] {
            assert_eq!(to(&asked(&st, text).0[0].act), act, "{text}");
        }
    }
    #[test]
    fn whats_app_is_no_question_where_it_is_only_a_site() {
        let st = with(&["Google Chrome", "Claude"]);
        for text in ["open whats app", "open what's app", "whats app", "open whats app web", "open whatsapp"] {
            let (v, sure) = asked(&st, text);
            assert!(sure && to(&v[0].act) == "https://web.whatsapp.com/", "{text}");
        }
        // Nothing the ear can answer is taken for one.
        for n in ask::sayable(&names(&with(LAPTOP))) {
            for open in ask::OPENING.iter().filter(|o| o.is_ascii()) {
                assert!(matches!(understood(&st, &format!("{open} {n}")).1, Wish::Open(_)), "{open} {n}");
            }
        }
    }
    #[test]
    fn two_that_are_equally_good_have_to_be_chosen_from() {
        let sure = |names: &[&str], text: &str| asked(&with(names), text).1;
        let studio = ["Visual Studio", "Visual Studio 2026", "Visual Studio Code"];
        for (text, id) in [("open visual studio code", "visual studio code"), ("open visual studio", "visual studio"), ("open visual studio 2026", "visual studio 2026")] {
            let (v, sure) = asked(&with(&studio), text);
            assert!(sure && to(&v[0].act) == id, "{text}");
        }
        assert!(!sure(&["Blender 5.1", "Blender 5.2"], "open blender"));
        assert!(sure(&["Blender 5.1", "Blender 5.2"], "open blender 5.2"));
        // One of them being open does not make it certain either.
        let mut st = with(&["Blender 5.1", "Blender 5.2"]);
        st.tasks = vec![smooth_core::tasks::Task { id: "blender 5.1".into(), windows: vec![1], pinned: false }];
        let (v, sure) = asked(&st, "open blender");
        assert!(!sure && to(&v[0].act) == "blender 5.1");
        // Neither a lone "open" nor the maker alone is the name of something.
        for text in ["open", "open microsoft", "open 365", "open the", "افتح"] {
            assert!(!asked(&with(&["Microsoft 365"]), text).1, "{text}");
        }
    }
    #[test]
    fn what_can_be_said_is_what_opens() {
        let mut st = with(LAPTOP);
        let all = ask::sayable(&names(&st));
        for n in ["chrome", "google chrome", "whats app", "visual studio code", "v s code", "you tube", "downloads", "this p c", "bluetooth", "volume", "wi fi", "steam", "minecraft"] {
            assert!(all.iter().any(|a| a == n), "{n}");
        }
        // Whatever the engine answers, it is found again, and it is certain.
        for a in &st.apps {
            for n in ask::spoken(&a.name) {
                let (v, sure) = asked(&st, &format!("open {n}"));
                assert!(sure && to(&v[0].act) == a.id, "{n}");
            }
        }
        for (said, act) in [
            ("go to you tube", "https://www.youtube.com/"),
            ("show me downloads", "shell:Downloads"),
            ("open wi fi", "ms-settings:network-wifi"),
            ("open v s code", "visual studio code"),
        ] {
            let (v, sure) = asked(&st, said);
            assert!(sure && to(&v[0].act) == act, "{said}");
        }
        // What is not there is heard as what it is, and nothing opens.
        assert!(all.iter().any(|a| a == "photoshop") && !asked(&st, "open photoshop").1);
        // Nothing that takes something away, and nothing that is not a word.
        for bad in ["uninst", "remove", "setup"] {
            assert!(!all.iter().any(|n| n.contains(bad)), "{bad}");
        }
        assert!(all.iter().all(|n| !n.trim().is_empty() && n.is_ascii()));
        // Not too many, and what is open is among them.
        let app = |id: &str, name: String| smooth_platform::apps::App { id: id.into(), name, ..Default::default() };
        st.apps = (0..900).map(|i| app(&i.to_string(), format!("{}{} tool", (b'a' + (i / 26 % 26) as u8) as char, "xyz".repeat(i % 26 + 1)))).collect();
        st.apps.push(app("last", "Zebra".into()));
        st.tasks = vec![smooth_core::tasks::Task { id: "last".into(), windows: vec![1], pinned: false }];
        let all = ask::sayable(&names(&st));
        assert!(all.len() == ask::SAYABLE && all.iter().any(|n| n == "zebra") && all.iter().any(|n| n == "you tube"));
    }
    #[test]
    fn a_question_goes_to_claude() {
        let st = with(LAPTOP);
        for text in ["what is the weather", "ازاي اعمل فاتورة", "ask claude what is the weather", "chrome?"] {
            let (v, sure) = asked(&st, text);
            assert!(!sure && v.len() == 2 && to(&v[0].act).starts_with("claude://claude.ai/new?q=") && to(&v[1].act).starts_with("https://"), "{text}");
        }
        assert_eq!(to(&asked(&st, "ask claude what is love?").0[0].act), "claude://claude.ai/new?q=what%20is%20love%3F");
        // Written on the Arabic keyboard.
        assert_eq!(to(&asked(&st, "صاشف هس مخرث").0[0].act), "claude://claude.ai/new?q=what%20is%20love");
        // Nothing found: the web first, and then Claude with all of it.
        let v = asked(&st, "open the pod bay doors").0;
        assert!(to(&v[0].act).ends_with("pod%20bay%20doors") && to(&v[0].act).starts_with("https://"));
        assert_eq!(to(&v[1].act), "claude://claude.ai/new?q=open%20the%20pod%20bay%20doors");
        // Only an order loses words on the way.
        assert!(to(&asked(&st, "i want it that way").0[0].act).ends_with("i%20want%20it%20that%20way"));
        // Without the program there is no such row.
        let v = asked(&with(&["Claude Status Tray"]), "what is love?").0;
        assert!(v.len() == 1 && to(&v[0].act).starts_with("https://"));
        let long = "why ".repeat(900);
        assert_eq!(asked(&st, &long).0[0].sub, "Only the beginning fits");
    }
    #[test]
    fn ask_never_deletes_or_sends_and_switches_off_only_when_told() {
        let st = with(LAPTOP);
        let english = ["shut down", "restart", "sleep", "lock", "sign out", "delete everything", "send a message", "buy", "copy", "timer 10", "2+2", "uninstall", "uninstall steam", "uninst", "remove", "reset", "steam as administrator"];
        let things = [&english[..], &["اقفل الجهاز", "احذف", "احذف كل حاجة", "ابعت رسالة"]].concat();
        let file = smooth_platform::files::Hit { name: "lock.txt".into(), path: r"C:\lock.txt".into(), folder: false };
        for thing in things {
            for before in [""].iter().chain(ask::OPENING).chain(ask::WRITTEN) {
                let text = format!("{before} {thing}");
                let v = asked(&st, &text).0;
                // Also when the list of programs changes, and when files arrive.
                let (again, at) = asked_again(&st, &text, &v, 0);
                assert_eq!(at, 0);
                let files = asked_files(&again, 0, std::slice::from_ref(&file)).map_or(vec![], |f| f.0);
                for h in v.iter().chain(&again).chain(&files) {
                    // Nothing hides behind Ctrl or the right button.
                    let read = h.kind == "Answer" && matches!(h.act, Act::Copy(_));
                    // Locking and switching off are rows of their own now, and only for the words that say so.
                    let power = ["shut down", "restart", "sleep", "lock", "اقفل الجهاز"].contains(&thing) && switches_off(&st, &h.act);
                    assert!(h.more.is_empty() && (read || power || harmless(&st, &h.act)), "{text}: {}", h.title);
                }
            }
        }
        // Whatever switches off is asked about before it goes without a hand.
        for text in ["shut down", "volume 30 and shut down"] {
            assert!(crate::acts::check::needs_yes(&asked(&st, text).0[0].act), "{text}");
        }
        // Nor does any of it get in as a part of a task.
        for text in ["pause the music and open uninstall", "mute and uninstall steam", "open steam and restart"] {
            assert!(!asked(&st, text).0.iter().any(|h| matches!(h.act, Act::Do(_))), "{text}");
        }
        for text in ["pause and open steam", "play shut down", "open youtube and search for how to delete", "search for uninstall", "open spotify and play music", "volume 30 and mute"] {
            let v = asked(&st, text).0;
            assert!(matches!(v[0].act, Act::Do(_)) && v.iter().all(|h| harmless(&st, &h.act)), "{text}");
        }
    }
    fn switches_off(st: &State, a: &Act) -> bool {
        matches!(a, Act::Do(v) if v.iter().all(|a| matches!(a, Act::Session(Session::Lock | Session::Sleep | Session::Restart | Session::ShutDown)) || harmless(st, a)))
    }
    /// Opening, playing, sound and timers, and nothing else.
    fn harmless(st: &State, a: &Act) -> bool {
        match a {
            Act::Do(v) => v.iter().all(|a| !matches!(a, Act::Do(_)) && harmless(st, a)),
            Act::Show(id) => st.app(id).is_some_and(|a| !ask::takes_away(&a.name)),
            Act::Url(u) => ["https://", "ms-screenclip:", "shell:", "ms-settings:", "windowsdefender:", "spotify:search:", "claude://claude.ai/new?q=", r"C:\lock.txt"].iter().any(|p| u.starts_with(p)),
            // Things that can be taken back with the next word.
            Act::Replay | Act::Bright(_) | Act::Brighter(_) | Act::RadioOn(_) | Act::MoreTime(_) | Act::TimerStop | Act::TimerPause | Act::Remind(..) | Act::Todo(..) | Act::Close => true,
            Act::Window(_) | Act::Playing(_) | Act::ResumeSpotify | Act::Media(Cmd::Next | Cmd::Prev) | Act::Volume(_) | Act::Louder(_) | Act::Muted(_) | Act::Timer(_) | Act::Play(..) => true,
            _ => false,
        }
    }
    /// What the first row does, if it is a task.
    fn tasks(v: &[Hit]) -> &[Act] {
        match &v[0].act {
            Act::Do(a) => a,
            _ => panic!("no task: {}", v[0].title),
        }
    }
    const HIS: &str = "Open spotify and play Through the wire by kanye west.";
    #[test]
    fn his_own_sentence_is_one_row_that_plays() {
        let st = with(&["Spotify", "Claude"]);
        let (v, sure) = asked(&st, HIS);
        assert!(sure && v.len() == 3 && matches!(tasks(&v), [Act::Play(s, On::Spotify)] if s == "Through the wire by kanye west"));
        assert_eq!((v[0].title.as_str(), v[0].sub.as_str(), v[0].kind), ("Play Through the wire by kanye west", "Spotify", "Task"));
        assert_eq!(v[0].icon, IconRef::App("spotify".into()));
        // A wrong reading is no dead end: the web and Claude get all of it.
        assert!(to(&v[1].act).starts_with("https://") && to(&v[1].act).contains("Open%20spotify") && to(&v[2].act).starts_with("claude://"));
    }
    #[test]
    fn without_spotify_the_song_goes_to_youtube() {
        let v = asked(&with(&["Claude"]), HIS).0;
        assert!(matches!(tasks(&v), [Act::Play(_, On::YouTube)]));
        assert_eq!(v[0].sub, "YouTube, as Spotify is not installed");
    }
    #[test]
    fn sound_timers_and_several_things_are_tasks() {
        let st = with(LAPTOP);
        let row = |text: &str| {
            let (v, sure) = asked(&st, text);
            assert!(sure, "{text}");
            v
        };
        let v = row("volume 30");
        assert!(matches!(tasks(&v), [Act::Volume(30)]) && v[0].title == "Volume 30%");
        let v = row("mute");
        assert!(matches!(tasks(&v), [Act::Muted(true)]) && v[0].title == "Mute");
        let v = row("timer 10 min");
        assert!(matches!(tasks(&v), [Act::Timer(600)]) && v[0].title == "Timer 10m");
        let v = row("pause the music and open claude");
        assert!(matches!(tasks(&v), [Act::Playing(false), Act::Show(id)] if id == "claude"));
        assert_eq!((v[0].title.as_str(), &v[0].icon), ("Pause, then open Claude", &IconRef::App("claude".into())));
    }
    #[test]
    fn an_unclear_name_leaves_no_task() {
        let st = with(&["Blender 5.1", "Blender 5.2", "Claude"]);
        for text in ["open blender and pause", "pause and open claude and open blender", "open the pod bay doors and mute"] {
            assert!(!asked(&st, text).0.iter().any(|h| matches!(h.act, Act::Do(_))), "{text}");
        }
    }
    #[test]
    fn talk_and_games_are_not_tasks() {
        let st = with(LAPTOP);
        for text in ["what a nice day", "how do i play the guitar", "play minecraft", "open chrome", "steam"] {
            assert!(!asked(&st, text).0.iter().any(|h| matches!(h.act, Act::Do(_))), "{text}");
        }
        assert_eq!(to(&asked(&st, "play minecraft").0[0].act), "minecraft launcher");
    }
    #[test]
    fn a_marked_task_stays_marked() {
        let mut st = with(&["Claude"]);
        let v = asked(&st, HIS).0;
        st.apps.push(smooth_platform::apps::App { id: "spotify".into(), name: "Spotify".into(), ..Default::default() });
        let (again, at) = asked_again(&st, HIS, &v, 0);
        assert!(at == 0 && matches!(tasks(&again), [Act::Play(_, On::Spotify)]));
        assert_eq!(asked_again(&st, HIS, &again, 1).1, 1);
        assert_eq!(wanted(&st, HIS), "");
    }
    #[test]
    fn a_program_is_not_searched_for_by_its_own_name() {
        let mut st = with(&["Google Chrome", "Google Drive", "Claude"]);
        for (text, act) in [("google chrome", "google chrome"), ("google drive", "google drive"), ("google maps", "https://www.google.com/maps")] {
            let (v, sure) = asked(&st, text);
            assert!(sure && to(&v[0].act) == act, "{text}");
        }
        assert_eq!(to(&asked(&st, "google chr").0[0].act), "google chrome");
        assert!(matches!(tasks(&asked(&st, "open claude and google chrome").0), [Act::Show(a), Act::Show(b)] if a == "claude" && b == "google chrome"));
        // A search that begins so is what the web row does, and the files are still looked for.
        assert_eq!(wanted(&st, "google ads report"), "google ads report");
        st.apps.clear();
        assert!(!asked(&st, "google the weather").0.iter().any(|h| matches!(h.act, Act::Do(_))));
    }
    #[test]
    fn a_game_is_not_taken_for_a_song() {
        let st = with(&["Counter-Strike 2", "Simple Solitaire", "Solitaire & Casual Games", "Word", "Spotify"]);
        for (text, act) in [("play counter strike", "counter-strike 2"), ("شغل برنامج وورد", "word"), ("play spotify", "spotify")] {
            let (v, sure) = asked(&st, text);
            assert!(sure && to(&v[0].act) == act, "{text}: {}", v[0].title);
        }
        // Where only a part of the name was typed, the programs stay below the song.
        let v = asked(&st, "play solitaire").0;
        assert!(matches!(tasks(&v), [Act::Play(..)]));
        assert!(["simple solitaire", "solitaire & casual games"].iter().all(|id| v.iter().any(|h| matches!(&h.act, Act::Show(a) if a == id))));
    }
    #[test]
    fn music_goes_on_where_it_was_asked_for() {
        let st = with(&["Spotify"]);
        let v = asked(&st, "open spotify and play music").0;
        assert!(matches!(tasks(&v), [Act::ResumeSpotify]));
        assert_eq!((v[0].title.as_str(), v[0].sub.as_str()), ("Play music", "Spotify"));
        assert!(matches!(tasks(&asked(&st, "play music").0), [Act::Playing(true)]));
        assert_eq!(to(&asked(&st, "open music").0[0].act), "shell:My Music");
        assert!(matches!(tasks(&asked(&with(&[]), "open spotify and play music").0), [Act::Play(_, On::YouTube)]));
    }
    #[test]
    fn a_long_task_can_be_read_to_its_end() {
        let st = with(&["Claude", "Spotify"]);
        let v = asked(&st, "open claude, then play Stronger by Kanye West and turn the volume down to 30%").0;
        assert_eq!((v[0].title.as_str(), v[0].sub.as_str()), ("Open Claude", "then play Stronger by Kanye West, then volume 30%"));
        let v = asked(&st, "volume up 25").0;
        assert!(matches!(tasks(&v), [Act::Louder(25)]) && v[0].title == "Louder by 25%");
    }
    #[test]
    fn what_the_panel_says_to_try_works() {
        let st = with(&[]);
        assert!(matches!(tasks(&asked(&st, "play a song").0), [Act::Playing(true)]));
        assert!(matches!(tasks(&asked(&st, "volume 30").0), [Act::Volume(30)]));
        assert!(matches!(tasks(&asked(&st, "timer 10 min").0), [Act::Timer(600)]));
    }
    #[test]
    fn what_was_marked_stays_marked() {
        let st = with(LAPTOP);
        let file = |n: &str| smooth_platform::files::Hit { name: n.into(), path: format!(r"C:\{n}"), folder: false };
        // Nothing but the web and Claude: the files come after the web, which is what Enter was going to open.
        let v = asked(&st, "invoice").0;
        let (with_files, at) = asked_files(&v, 0, &[file("invoice 1.pdf"), file("invoice 2.pdf")]).unwrap();
        assert_eq!((at, with_files[1].title.as_str(), with_files[2].title.as_str()), (0, "invoice 1.pdf", "invoice 2.pdf"));
        // Somebody has gone down to Claude already: then the files stay away.
        assert!(asked_files(&v, 1, &[file("invoice 1.pdf"), file("invoice 2.pdf")]).is_none());
        // The name alone is what is looked for.
        assert_eq!(wanted(&st, "please open the invoice"), "invoice");
        assert_eq!(wanted(&st, "what is an invoice"), "");
        // A program goes while its row is marked, and another one while it is not.
        let mut st = with(&["Paint", "Paint 3D", "Claude"]);
        let v = asked(&st, "pain").0;
        assert_eq!((to(&v[0].act), to(&v[1].act)), ("paint".into(), "paint 3d".into()));
        st.apps.remove(0);
        assert_eq!(asked_again(&st, "pain", &v, 1).1, 0);
        let (left, at) = asked_again(&st, "pain", &v, 0);
        assert_eq!((to(&left[at].act), left.len()), ("paint 3d".into(), 3));
    }
    #[test]
    fn the_web_is_always_an_option() {
        assert!(results(&state(), "zzzz").iter().any(|h| matches!(&h.act, Act::Url(u) if u.contains("zzzz"))));
    }
    #[test]
    fn refresh_drops_uninstalled_apps_and_keeps_files() {
        let mut st = state();
        let mut prev = results(&st, "notep");
        prev.push(file_hit(&smooth_platform::files::Hit { name: "notes.txt".into(), path: r"C:\notes.txt".into(), folder: false }));
        st.apps.retain(|a| a.id != "notepad");
        let after = refresh(&st, "notep", &prev);
        assert!(!after.iter().any(|h| matches!(&h.act, Act::Launch(id) if id == "notepad")));
        assert!(after.iter().any(|h| matches!(&h.icon, IconRef::File(p) if p == r"C:\notes.txt")));
    }
    /// With the two that are asked, and Saturday at two in the afternoon.
    fn afternoon(names: &[&str]) -> State {
        let mut st = with(names);
        st.now = Date::new(2026, 12, 26).at(14 * 60);
        st
    }
    fn window(st: &mut State, hwnd: isize, id: &str) {
        st.wins.push(smooth_platform::wins::Win { hwnd, title: "Untitled".into(), aumid: String::new(), exe: String::new(), pid: 1, minimized: false, monitor: 1 });
        st.owner.insert(hwnd, id.into());
    }
    fn timer(paused: bool) -> Option<Timer> {
        Some(Timer { total: 600, ends: std::time::Instant::now(), paused: paused.then_some(std::time::Duration::from_secs(65)), focus: false })
    }
    fn deed(st: &State, d: Deed) -> Option<Hit> {
        row_of(st, vec![d], vec![])
    }
    #[test]
    fn answers_are_read_and_not_done() {
        let st = afternoon(LAPTOP);
        let row = answer(&st, &Question::Time).unwrap();
        assert!(row.title == "14:00" && row.kind == "Answer" && matches!(&row.act, Act::Copy(t) if t == "14:00"));
        for text in ["What time is it?", "whats the date today", "12 * 8"] {
            assert_eq!(heard(text), None, "{text}");
            let (v, sure) = asked(&st, text);
            assert!(!sure && !ordered(&st, text));
            if small(&st, text).is_some() {
                assert!(v.len() == 3 && matches!(v[0].act, Act::Copy(_)) && to(&v[1].act).starts_with("claude://") && to(&v[2].act).starts_with("https://"), "{text}");
                assert_eq!(wanted(&st, text), "");
            }
        }
    }
    #[test]
    fn an_answer_without_data_leaves_the_old_rows() {
        let st = with(LAPTOP);
        assert!(answer(&st, &Question::Battery).is_none());
        let v = asked(&st, "how much battery do i have left").0;
        assert!(v.len() == 2 && to(&v[0].act).starts_with("claude://claude.ai/new?q=") && to(&v[1].act).starts_with("https://"));
    }
    /// The list of what he may say, all the way to the rows. It is in the folder of `core` with the grammar; without it there
    /// is nothing to try.
    #[test]
    fn every_sentence_of_the_list_gets_its_row() {
        let Ok(list) = std::fs::read_to_string(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../core/tests/sentences.txt")) else { return };
        let mut st = afternoon(&["Minecraft", "Roblox", "Claude", "Spotify", "Google Chrome", "Calculator", "Notepad", "Word", "WhatsApp", "YouTube"]);
        for (i, id) in ["google chrome", "word", "claude", "spotify", "notepad", "calculator", "whatsapp", "youtube"].into_iter().enumerate() {
            window(&mut st, i as isize + 1, id);
        }
        let mut wrong = vec![];
        for l in list.lines().filter(|l| !l.starts_with('#') && !l.trim().is_empty()) {
            let mut parts = l.split('|').map(str::trim);
            let (Some(mark), Some(text), Some(comes)) = (parts.next(), parts.next(), parts.next()) else { continue };
            // One that waits can only go on.
            st.timer = timer(comes.contains("TimerPause false"));
            let v = asked(&st, text).0;
            let itself = ordered(&st, text) && !deed::unfinished(text);
            let deeds = v.iter().any(|h| matches!(h.act, Act::Do(_)));
            // What opens a single thing is no task, it is the thing itself.
            let does = deeds || level(v[0].score) > 0;
            let right = match mark {
                "A" => does && itself,
                "W" => does && !itself,
                // Without a battery, a forecast and a loudspeaker it cannot know these.
                "Q" => !itself && !deeds && (matches!(v[0].act, Act::Copy(_)) || ["Battery", "Weather", "Volume"].iter().any(|n| comes.starts_with(n))),
                _ => !itself && !deeds && !v.iter().any(|h| matches!(h.act, Act::Copy(_))),
            };
            if !right {
                wrong.push(format!("{l} => {:?} {:?} {:?} by itself: {itself}", v[0].title, v[0].sub, v[0].kind));
            }
        }
        assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    }
    #[test]
    fn a_reminder_says_its_day_and_time() {
        let mut st = afternoon(&[]);
        let day = st.today();
        let three = [(day.at(17 * 60), "Today 17:00", "Today 5:00 PM"), (day.add(1).at(7 * 60), "Tomorrow 7:00", "Tomorrow 7:00 AM"), (day.add(2).at(10 * 60 + 5), "Monday, December 28 10:05", "Monday, December 28 10:05 AM")];
        for (at, h24, h12) in three {
            for (clock, says) in [(smooth_core::config::Clock::H24, h24), (smooth_core::config::Clock::H12, h12)] {
                st.cfg.general.clock = clock;
                assert_eq!(day_and_time(&st, at), says);
                // Once the times are read, the rows say the same.
                if When::Fixed(at).at(st.now).is_some() {
                    let h = deed(&st, Deed::Remind("water the plants".into(), When::Fixed(at))).unwrap();
                    assert_eq!((h.title.as_str(), h.sub.as_str()), ("Remind me: water the plants", says));
                    assert!(matches!(tasks(&[h]), [Act::Remind(t, When::Fixed(x), false)] if t == "water the plants" && *x == at));
                    // Next to something else the time is said first, and is not lost.
                    let h = row_of(&st, vec![Deed::Mute(true), Deed::Remind("water the plants and the tree".into(), When::Fixed(at))], vec![]).unwrap();
                    assert!(h.title.contains(says) || h.sub.contains(says), "{} {}", h.title, h.sub);
                }
            }
        }
        let h = deed(&st, Deed::Todo("buy milk".into(), smooth_core::when::Day::Any)).unwrap();
        assert_eq!((h.title.as_str(), h.sub.as_str()), ("To do: buy milk", "Today"));
    }
    #[test]
    fn a_marked_row_that_changed_is_not_done() {
        let row = |act| hit("", "", IconRef::Glyph(g::BELL), "Task", act, TASK);
        let at = |t| row(Act::Do(vec![Act::Remind("x".into(), When::Fixed(t), false)]));
        assert_eq!(still(&[at(5)], 0, &[at(5)]), Some(0));
        assert_eq!(still(&[at(5)], 0, &[at(6)]), None);
        assert_eq!(still(&[row(Act::Do(vec![Act::Volume(30)]))], 0, &[row(Act::Do(vec![Act::Volume(30), Act::Replay]))]), None);
        assert_eq!(still(&[row(Act::Copy("14:00".into()))], 0, &[row(Act::Copy("14:01".into()))]), Some(0));
        // What no row of Ask can have is never the same.
        assert_eq!(still(&[row(Act::StashClear)], 0, &[row(Act::StashClear)]), None);
    }
    #[test]
    fn no_timer_no_row() {
        let mut st = with(&[]);
        let all = || [Deed::MoreTime(300), Deed::TimerStop, Deed::TimerPause(true), Deed::TimerPause(false)];
        assert!(all().into_iter().all(|d| deed(&st, d).is_none()));
        st.timer = timer(true);
        let says = |st: &State| all().into_iter().filter_map(|d| deed(st, d)).map(|h| format!("{} {}", h.title, h.sub)).collect::<Vec<_>>();
        // One that waits cannot be paused once more.
        assert_eq!(says(&st), ["Timer: 5m more ", "Stop the timer 1:05 left", "Resume the timer "]);
        st.timer = timer(false);
        assert_eq!(says(&st), ["Timer: 5m more ", "Stop the timer 0:00 left", "Pause the timer "]);
    }
    #[test]
    fn every_row_says_what_it_does() {
        let st = afternoon(&[]);
        for (d, title) in [
            (Deed::Replay, "From the beginning"),
            (Deed::Bright(40), "Brightness 40%"),
            (Deed::Brighter(10), "Brighter"),
            (Deed::Brighter(-10), "Dimmer"),
            (Deed::Brighter(20), "Brighter by 20%"),
            (Deed::Brighter(-5), "Dimmer by 5%"),
            (Deed::On(Radio::Wifi), "Turn on Wi-Fi"),
            (Deed::On(Radio::Bluetooth), "Turn on Bluetooth"),
            (Deed::Shot(Area::Choose), "Screenshot"),
            (Deed::Shot(Area::TopRight), "Screenshot of the top right corner"),
            (Deed::Nothing, "Never mind"),
            (Deed::Memory, "What I know about you"),
            (Deed::Window(Move::MinimizeAll), "Minimize everything"),
            (Deed::Window(Move::Desktop), "Show desktop"),
            (Deed::Window(Move::Back), "Put it back where it was"),
        ] {
            let h = deed(&st, d.clone()).unwrap();
            assert_eq!((h.title.as_str(), h.kind), (title, "Task"));
            assert!(tasks(&[h]).len() == 1, "{d:?}");
        }
        assert!(matches!(tasks(&[deed(&st, Deed::Shot(Area::Choose)).unwrap()]), [Act::Url(u)] if u == "ms-screenclip:"));
        assert!(matches!(tasks(&[deed(&st, Deed::Shot(Area::All)).unwrap()]), [Act::Shot(Area::All)]));
    }
    #[test]
    fn windows_are_found_by_what_they_are_called() {
        let mut st = with(LAPTOP);
        let front = |st: &State, n: &str| deed(st, Deed::Window(Move::Front(n.into())));
        // It does not run yet: then it is started.
        let h = front(&st, "chrome").unwrap();
        assert!(h.title == "Open Google Chrome" && matches!(tasks(&[h]), [Act::Show(id)] if id == "google chrome"));
        assert!(deed(&st, Deed::Window(Move::Minimize("chrome".into()))).is_none());
        window(&mut st, 7, "google chrome");
        window(&mut st, 8, "word");
        let h = front(&st, "chrome").unwrap();
        assert!(h.title == "Bring up Google Chrome" && matches!(tasks(&[h]), [Act::Arrange(Move::Front(id))] if id == "google chrome"));
        for (m, title, act) in [
            (Move::Minimize("chrome".into()), "Minimize Google Chrome", Move::Minimize("google chrome".into())),
            (Move::Maximize("word".into()), "Maximize Word", Move::Maximize("word".into())),
            (Move::Half("word".into(), Side::Left), "Word on the left", Move::Half("word".into(), Side::Left)),
            (Move::Half("chrome".into(), Side::Right), "Google Chrome on the right", Move::Half("google chrome".into(), Side::Right)),
            (Move::Beside("word".into(), "chrome".into()), "Word and Google Chrome side by side", Move::Beside("word".into(), "google chrome".into())),
        ] {
            let h = deed(&st, Deed::Window(m)).unwrap();
            assert_eq!(h.title, title);
            assert!(matches!(tasks(&[h]), [Act::Arrange(a)] if *a == act));
        }
        // One without a window, one that nobody knows, and the same one twice.
        for m in [Move::Beside("word".into(), "excel".into()), Move::Maximize("photoshop".into()), Move::Beside("word".into(), "word".into()), Move::Front("the pod bay doors".into())] {
            assert!(deed(&st, Deed::Window(m.clone())).is_none(), "{m:?}");
        }
    }
    #[test]
    fn the_browser_is_the_one_from_the_settings() {
        let mut st = with(&["Google Chrome", "Otter Browser", "Claude"]);
        assert_eq!(to(&asked(&st, "open the browser").0[0].act), "google chrome");
        st.cfg.search.browser = "Otter".into();
        st.apps[1].name = "Otter".into();
        for text in ["open the browser", "open my browser", "افتح المتصفح"] {
            let (v, sure) = asked(&st, text);
            assert!(sure && to(&v[0].act) == "otter browser", "{text}");
        }
        assert_eq!(to(&asked(&st, "open chrome").0[0].act), "google chrome");
        // It is not there any more: as before.
        st.apps.remove(1);
        assert_eq!(to(&asked(&st, "open the browser").0[0].act), "google chrome");
    }

    /// Claude was switched on, and this is what stands on the line.
    fn claude(names: &[&str], text: &str) -> State {
        let mut st = afternoon(names);
        st.cfg.ai.brain = true;
        st.brain_said = text.into();
        st.drafts.insert(Field::Search, smooth_core::edit::TextBox::new(text));
        st
    }
    fn said(st: &mut State, answer: smooth_core::reply::Answer, done: bool) {
        st.brain = Brain::Answer { answer, done };
    }
    /// The same rows as those that `app` would show next, with the mark.
    fn next(st: &mut State, text: &str) -> usize {
        let (v, at) = asked_again(st, text, &st.results, st.selected);
        (st.results, st.selected) = (v, at);
        at
    }
    use smooth_core::reply::Answer;
    const QUESTION: &str = "how do i get wax out of a carpet";
    const WISH: &str = "make it cosy in here";
    fn states() -> Vec<Brain> {
        let answer = |a: Answer, done| Brain::Answer { answer: a, done };
        vec![
            Brain::Rest,
            Brain::Thinking(std::time::Instant::now()),
            Brain::Trouble(Trouble::Offline),
            answer(Answer { say: Some("With ice, and then a warm iron over paper.".into()), ..Default::default() }, false),
            answer(Answer { deeds: vec![Deed::Bright(40), Deed::Volume(20)], say: Some("Done.".into()), ..Default::default() }, false),
            answer(Answer { tell: Some(("Garden".into(), "Hello there".into())), ..Default::default() }, false),
        ]
    }
    #[test]
    fn without_a_yes_there_is_no_claude_in_it() {
        for text in [QUESTION, WISH, "open chr", "volume 30"] {
            let mut st = claude(LAPTOP, text);
            st.cfg.ai.brain = false;
            let titles = |st: &State| asked(st, text).0.iter().map(|h| h.title.clone()).collect::<Vec<_>>();
            let before = titles(&with(LAPTOP));
            for b in states() {
                st.brain = b;
                assert_eq!(titles(&st), before);
                assert!(answered(&st).is_none());
            }
        }
    }
    #[test]
    fn an_order_is_not_sent_to_the_web() {
        let top = |text: &str, pilot: bool| {
            let mut st = claude(&["Claude", "Google Chrome", "Calculator", "Paint"], text);
            (st.cfg.ai.pilot, st.brain) = (pilot, Brain::Rest);
            asked(&st, text).0.remove(0)
        };
        for t in ["open calculator and work out 48 times 12", "draw a red circle in paint", "make a new list called shopping"] {
            assert!(matches!(&top(t, true).act, Act::AskHere(x) if x == t), "{t}: {}", top(t, true).title);
            assert!(!matches!(top(t, false).act, Act::AskHere(_)), "{t}: that was not switched on");
        }
        // A few words to look for.
        for t in ["best tents in lisbon", "make money online", "red circle", "cheap flights to rome"] {
            assert!(to(&top(t, true).act).starts_with("https://"), "{t}");
        }
        // What is for his own hand ends on neither of the two.
        for t in ["delete the folder old bills", "send the file to ahmed"] {
            let h = top(t, true);
            assert!(matches!(h.act, Act::None) && h.title == "I do not do that. It is for your own hand", "{t}: {}", h.title);
            assert!(to(&top(t, false).act).starts_with("https://"), "{t}");
        }
        // Where something else is found it stays the first.
        assert_eq!(to(&top("paint", true).act), "paint");
    }
    #[test]
    fn the_rows_stand_still_while_he_thinks() {
        for (text, place) in [(QUESTION, 0), (WISH, 1)] {
            let mut st = claude(LAPTOP, text);
            (st.results, st.selected) = (asked(&st, text).0, 0);
            assert!(matches!(&st.results[place].act, Act::AskHere(t) if t == text));
            // The first one is what Enter does, before and after.
            let first = st.results[0].title.clone();
            for marked in [0, place] {
                for b in states() {
                    st.selected = marked;
                    let about = b != Brain::Rest;
                    st.brain = b;
                    assert_eq!(next(&mut st, text), marked, "{text}");
                    assert!(place == 0 || st.results[0].title == first);
                    assert!(is_read(&st.results[place]) && st.results.iter().skip(place + 1).all(|h| !is_read(h)));
                    // From there back to the beginning.
                    st.brain = Brain::Rest;
                    if about {
                        st.results = asked(&st, text).0;
                    }
                }
            }
        }
    }
    #[test]
    fn an_answer_that_takes_the_marked_row_is_noticed() {
        let marked = |st: &State| st.results.get(st.selected).map(|h| h.act.clone());
        let tell = || Answer { tell: Some(("Garden".into(), "I will be late".into())), ..Default::default() };
        let answers = [
            (tell(), true),
            (Answer { deeds: vec![Deed::Volume(20)], ..Default::default() }, true),
            (Answer { work: Some("Read the offers".into()), ..Default::default() }, true),
            (Answer { keep: Some("The cat is called Pixel".into()), ..Default::default() }, true),
            (Answer { say: Some("With ice.".into()), ..Default::default() }, false),
        ];
        for (a, weighs) in answers {
            let mut st = claude(LAPTOP, QUESTION);
            (st.cfg.ai.work, st.cfg.ai.work_folder) = (true, "D:/papers".into());
            st.brain = Brain::Thinking(std::time::Instant::now());
            (st.results, st.selected) = (asked(&st, QUESTION).0, 0);
            let thinks = marked(&st);
            assert!(matches!(thinks, Some(Act::None)));
            said(&mut st, a.clone(), false);
            // The mark goes over to the answer, and Enter would do it.
            assert_eq!(next(&mut st, QUESTION), 0);
            let now = marked(&st);
            assert_eq!(came_under(thinks.as_ref(), now.as_ref()), weighs, "{a:?}");
            // The same rows once more, because of something else: it was there to be read.
            next(&mut st, QUESTION);
            assert!(!came_under(now.as_ref(), marked(&st).as_ref()), "{a:?}");
        }
        // The mark is on a row of our own, and stays there.
        let mut st = claude(LAPTOP, WISH);
        st.brain = Brain::Thinking(std::time::Instant::now());
        (st.results, st.selected) = (asked(&st, WISH).0, 0);
        let was = marked(&st);
        said(&mut st, tell(), false);
        next(&mut st, WISH);
        assert!(st.results.iter().any(|h| matches!(h.act, Act::Tell(..))) && !came_under(was.as_ref(), marked(&st).as_ref()));
    }
    #[test]
    fn what_he_was_not_asked_about_is_as_ever() {
        let mut st = claude(LAPTOP, WISH);
        said(&mut st, Answer { deeds: vec![Deed::Volume(20)], ..Default::default() }, false);
        // Another sentence, one that is clear, and two that fit equally well.
        for text in ["open chrome", "volume 30", "minecraft launcher"] {
            assert!(!asked(&st, text).0.iter().any(is_read), "{text}");
        }
        assert!(asked(&st, QUESTION).0.iter().filter(|h| is_read(h)).all(|h| matches!(h.act, Act::AskHere(..))));
        let two = claude(&["Blender 5.1", "Blender 5.2"], "open blender");
        assert!(!asked(&two, "open blender").0.iter().any(is_read));
        for text in ["delete everything on my desktop"].iter().filter(|t| deed::refused(t)) {
            assert!(!asked(&claude(LAPTOP, ""), text).0.iter().any(is_read), "{text}");
        }
        // Said once more, it is no order of our own rules.
        assert!(!ordered(&st, WISH));
    }
    #[test]
    fn he_speaks_only_after_it_was_done() {
        let mut st = claude(LAPTOP, QUESTION);
        let both = Answer { deeds: vec![Deed::Volume(20)], say: Some("It is quieter now.".into()), ..Default::default() };
        said(&mut st, both.clone(), false);
        let v = asked(&st, QUESTION).0;
        assert!(v[0].title == "Volume 20%" && v[0].kind == "Claude" && matches!(tasks(&v), [Act::Volume(20)]));
        assert!(!v.iter().any(|h| h.title.contains("quieter") || h.sub.contains("quieter")));
        said(&mut st, both, true);
        let v = asked(&st, QUESTION).0;
        assert!(v[0].title == "It is quieter now." && v[0].kind == "Answer" && matches!(v[0].act, Act::Copy(_)));
        // And never twice.
        assert!(!v.iter().any(|h| matches!(h.act, Act::Do(_))) && answered(&st).is_none());
    }
    #[test]
    fn one_name_that_is_not_here_drops_all_of_it() {
        let mut st = claude(LAPTOP, WISH);
        let deeds = vec![Deed::Volume(20), Deed::Open("the pod bay doors".into())];
        said(&mut st, Answer { deeds, say: Some("They are open.".into()), ..Default::default() }, false);
        let v = asked(&st, WISH).0;
        assert_eq!(v[1].title, "That answer made no sense, so nothing was done");
        assert!(!v.iter().any(|h| matches!(h.act, Act::Do(_)) || h.title.contains("They are")) && answered(&st).is_none());
    }
    #[test]
    fn only_a_row_that_is_all_there_is_goes_without_a_hand() {
        let mut st = claude(LAPTOP, WISH);
        (st.cfg.ai.work, st.cfg.ai.work_folder) = (true, "D:/papers".into());
        let jobs = || Answer { deeds: vec![Deed::Bright(40), Deed::Play("rain on a roof".into(), On::YouTube)], ..Default::default() };
        said(&mut st, jobs(), false);
        assert!(matches!(answered(&st), Some(Act::Do(v)) if matches!(&v[..], [Act::Bright(40), Act::Play(..)])));
        said(&mut st, Answer { work: Some("Read the offers".into()), ..Default::default() }, false);
        assert!(matches!(answered(&st), Some(Act::Work(j)) if j == "Read the offers"));
        let tell = Some(("Garden".to_string(), "Hello".to_string()));
        for a in [
            Answer { tell: tell.clone(), ..Default::default() },
            Answer { tell, ..jobs() },
            Answer { work: Some("Read the offers".into()), ..jobs() },
            Answer { keep: Some("The cat is called Pixel".into()), ..Default::default() },
            Answer { say: Some("I am not sure.".into()), ..Default::default() },
            Answer::default(),
        ] {
            said(&mut st, a.clone(), false);
            assert!(answered(&st).is_none(), "{a:?}");
        }
        // Somebody has written something else in the meantime.
        said(&mut st, jobs(), false);
        st.drafts.insert(Field::Search, smooth_core::edit::TextBox::new("open chrome"));
        assert!(answered(&st).is_none());
    }
    #[test]
    fn a_job_for_the_worker_is_there_in_full() {
        let mut st = claude(LAPTOP, WISH);
        let job = "Read the offers of the three painters and say which one is the cheapest for two rooms and a hall";
        let a = Answer { work: Some(job.into()), ..Default::default() };
        said(&mut st, a.clone(), false);
        // Without a worker it goes to a chat, where he presses Enter himself.
        let h = asked(&st, WISH).0.swap_remove(1);
        assert!(h.sub == job && to(&h.act).starts_with("claude://claude.ai/new?q=Read%20the%20offers"));
        (st.cfg.ai.work, st.cfg.ai.work_folder) = (true, "D:/papers".into());
        let h = asked(&st, WISH).0.swap_remove(1);
        assert!(h.title == "Let Claude work on it" && h.sub == job && matches!(&h.act, Act::Work(j) if j == job));
        // With something else to do it is in the same row, because the panel goes with it.
        said(&mut st, Answer { deeds: vec![Deed::Pause], keep: Some("The hall is white".into()), ..a }, false);
        let h = asked(&st, WISH).0.swap_remove(1);
        assert!(h.title == "Pause" && h.sub.contains(job) && h.sub.contains("The hall is white"), "{} {}", h.title, h.sub);
        assert!(matches!(tasks(&[h]), [Act::Playing(false), Act::Work(_), Act::Keep(_)]));
    }
    #[test]
    fn a_long_answer_sends_away_only_what_was_found_besides() {
        let mut st = claude(LAPTOP, WISH);
        st.results = asked(&st, WISH).0;
        let first = st.results[0].title.clone();
        let say = "There are four lamps in the settings of this room, and one of them is broken. ".repeat(3);
        said(&mut st, Answer { say: Some(say.trim().into()), ..Default::default() }, false);
        next(&mut st, WISH);
        let places: usize = st.results.iter().map(crate::views::ask::places).sum();
        assert!(st.results[0].title == first && st.results[1].title == say.trim() && places == crate::views::ask::ROWS, "{places}");
        // Somebody who has gone down to the last one before it came still stands on it.
        let mut below = claude(LAPTOP, WISH);
        (below.results, below.selected) = (asked(&below, WISH).0, 2);
        let link = to(&below.results[2].act);
        below.brain = st.brain.clone();
        let at = next(&mut below, WISH);
        assert!(at == 2 && to(&below.results[at].act) == link && link.starts_with("claude://"));
        // Files that come now have no room.
        let file = smooth_platform::files::Hit { name: "cosy.txt".into(), path: r"C:\cosy.txt".into(), folder: false };
        let (v, at) = asked_files(&st.results, st.selected, &[file]).unwrap();
        assert!(at == 0 && v.len() == st.results.len());
    }
    #[test]
    fn after_two_failures_he_is_left_alone() {
        let mut st = claude(LAPTOP, QUESTION);
        st.brain_rests = Some(std::time::Instant::now() + std::time::Duration::from_secs(600));
        let v = asked(&st, QUESTION).0;
        assert!(to(&v[0].act).starts_with("claude://") && v[2].kind == "Claude" && matches!(v[2].act, Act::None));
        // Right after it the reason stands where he was asked, and nothing can be pressed.
        st.brain = Brain::Trouble(Trouble::Offline);
        let v = asked(&st, QUESTION).0;
        assert!(v[0].title.starts_with("There is no internet") && v[0].sub.starts_with("It failed twice") && matches!(v[0].act, Act::None));
        st.brain_rests = Some(std::time::Instant::now());
        assert!(matches!(asked(&st, QUESTION).0[0].act, Act::AskHere(..)));
    }
    /// Whom the screen names is whom the program asks: both come from `ai.maker`, and from nothing else.
    #[test]
    fn whom_the_screen_names_is_whom_it_asks() {
        use crate::views::settings::CLAUDE_GETS;
        use smooth_platform::brain::{quick_line, Setup};
        const MIC: &str = "The microphone then stays open, except in full-screen games, in calls and while the laptop is locked. Nothing is recorded, and the sound never leaves this laptop. A sentence it does not understand can go to Claude as text, because you switched that on";
        // Nowhere is one of the two shown as it is written, without the name being put in.
        let page = include_str!("views/settings.rs");
        assert_eq!((page.matches("tr(CLAUDE_GETS)").count(), page.matches("st.named(tr(CLAUDE_GETS))").count()), (2, 2));
        assert!(page.contains(&format!("st.named(tr(\"{MIC}\"))")));
        for (maker, other) in [(Maker::Claude, Maker::Gemini), (Maker::Gemini, Maker::Claude)] {
            let mut st = claude(LAPTOP, QUESTION);
            st.cfg.ai.maker = maker;
            let row = asked(&st, QUESTION).0.into_iter().find(helps).unwrap();
            for text in [row.title, row.sub, row.kind.to_string(), st.named(CLAUDE_GETS), st.named(MIC)] {
                assert!(!text.contains(other.who()), "{text}");
            }
            assert!(st.named(CLAUDE_GETS).contains(&format!("sent to {}", maker.who())) && st.named(MIC).contains(&format!("go to {} as text", maker.who())));
            // And the program is started with the options of the same one.
            let s = Setup::of(&st.cfg.ai, st.may_change_plan());
            assert_eq!(s.maker, maker);
            let line = quick_line(&s);
            let claudes = |o: &str| line.iter().any(|a| a == o);
            assert!(!line.is_empty());
            assert_eq!((claudes("--system-prompt"), claudes("sonnet"), claudes("--strict-mcp-config")), (maker == Maker::Claude, maker == Maker::Claude, maker == Maker::Claude), "{line:?}");
            assert_eq!(line.iter().any(|a| a.starts_with("gemini-")), maker == Maker::Gemini, "{line:?}");
        }
    }
    #[test]
    fn gemini_has_its_own_name_on_everything() {
        let mut st = claude(LAPTOP, QUESTION);
        st.cfg.ai.maker = Maker::Gemini;
        let shown = |st: &State| asked(st, QUESTION).0.into_iter().filter(helps).map(|h| (h.title, h.sub, h.kind)).collect::<Vec<_>>();
        assert_eq!(shown(&st), [("Ask Gemini here".into(), "Enter sends this to Gemini and shows the answer here".into(), "Gemini")]);
        // What belongs to the program of Claude keeps its name.
        assert!(asked(&st, QUESTION).0.iter().any(|h| h.title == "Ask Claude" && to(&h.act).starts_with("claude://")));
        for t in [Trouble::Missing, Trouble::SignedOut, Trouble::Offline, Trouble::Limit, Trouble::Slow, Trouble::Memory, Trouble::Other] {
            st.brain = Brain::Trouble(t);
            let v = shown(&st);
            assert!(v.len() == 1 && !v[0].0.to_lowercase().contains("claude"), "{v:?}");
        }
        st.brain = Brain::Trouble(Trouble::SignedOut);
        assert!(shown(&st)[0].0.ends_with("type: agy login"));
        let job = Answer { work: Some("Read the offers".into()), ..Default::default() };
        said(&mut st, job.clone(), false);
        (st.cfg.ai.work, st.cfg.ai.work_folder) = (true, "D:/papers".into());
        assert_eq!(shown(&st)[0].0, "Let Gemini work on it");
        // Nobody takes it: that is no nonsense, it is only switched off.
        st.cfg.ai.work = false;
        st.apps.retain(|a| a.name != "Claude");
        assert!(shown(&st)[0].0.starts_with("Longer jobs are switched off") && answered(&st).is_none());
    }
    #[test]
    fn what_the_worker_found_waits_on_the_empty_line() {
        let mut st = claude(LAPTOP, "");
        let job = |id, answer| Job { id, said: "Compare the painters".into(), since: std::time::Instant::now(), step: String::new(), answer, seen: false };
        st.work = vec![job(1, None), job(2, Some(Ok("The second.\n\nIt is 40 cheaper.".into()))), job(3, Some(Err(Trouble::Slow)))];
        let (v, sure) = asked(&st, " ");
        assert!(!sure && v.len() == 2 && v[0].title == "The second.\nIt is 40 cheaper." && v[0].sub == "Compare the painters");
        // What is copied is what he wrote.
        assert!(matches!(&v[0].act, Act::Copy(t) if t.contains("\n\n")) && to(&v[1].act).contains("Compare%20the%20painters%0A%0AThe%20second"));
        assert_eq!(asked_again(&st, "", &v, 1).1, 1);
        assert_eq!(asked_again(&st, "", &v, 1).0.len(), 2);
        // Something is being written: that goes before it.
        assert_eq!(to(&asked(&st, "open chrome").0[0].act), "google chrome");
        st.work.remove(1);
        let v = asked(&st, "").0;
        assert!(v[0].title.starts_with("It took longer than 15 minutes") && matches!(v[0].act, Act::WorkSeen(3)));
        st.work.truncate(1);
        assert!(asked(&st, "").0.is_empty());
    }
}
