//! What comes back from Claude, read by our own rules. Nothing in here does anything. A job that is not on the list, or
//! filled in wrongly, is left out and written down in `missed`; what is broken as a whole drops all of it.
use crate::pulse::edit::Wish as Edit;
use crate::ask::takes_away;
use crate::brain::{self, clean, cut};
use crate::date::{Date, DAY};
use crate::deed::{Deed, On, Radio};
use crate::i18n::tr;
use crate::place::{Area, Move, Side};
use crate::search::as_url;
use crate::when::{Day, When};
use serde_json::{Map, Value};

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Answer {
    /// What is to be done, in its order, at most 6. Empty where there is nothing to do.
    pub deeds: Vec<Deed>,
    /// Words for the owner, cleaned and at most 240 characters. Never read as an order, and shown only after our own code
    /// has done the deeds.
    pub say: Option<String>,
    /// A job of minutes for the worker, in clear words.
    pub work: Option<String>,
    /// Another chat of his, and the words for it.
    pub tell: Option<(String, String)>,
    /// One sentence to remember. `brain::keeps` has let it through already.
    pub keep: Option<String>,
    /// Something to be done inside a program. `pilot::not_for_it` has not looked at it yet.
    pub pilot: Option<Inside>,
    /// Changes in his planner, at most 10, all of them or none. Whether they fit his plan is seen by `pulse::edit::edits`.
    pub plan: Vec<Edit>,
    /// The jobs that were left out: which, and why, in our own words only. Never anything the model wrote.
    pub missed: Vec<String>,
}
/// Work inside a program or a page. What may be done there is decided at each step of it, by `pilot::go`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Inside {
    /// A program or a site by its name. Empty: the window in front.
    pub app: String,
    /// His whole wish.
    pub goal: String,
}
/// The words a job may be called by, so that `missed` can name it without repeating what the model wrote.
const KNOWN: [&str; 25] = [
    "open", "play", "music", "volume", "mute", "brightness", "wifi", "bluetooth", "timer", "remind", "todo", "search", "settings", "shot", "front", "minimize", "maximize", "half", "beside", "desktop", "close", "lock", "sleep",
    "restart", "shutdown",
];

/// An answer of the quick half is at most 1,000 tokens long.
const WHOLE: usize = 16 * 1024;
const JOBS: usize = 6;
const SAY: usize = 240;
const WORK: usize = 1000;
const NAME: usize = 60;
const TEXT: usize = 300;
const YEAR: i64 = 366 * DAY;

pub(crate) type Fields = Map<String, Value>;
pub(crate) type Read<T> = Result<T, &'static str>;

/// `now`: seconds of local time. The error says why, in a few English words for the log, and never quotes the answer.
pub fn read(text: &str, now: i64) -> Read<Answer> {
    if text.len() > WHOLE {
        return Err("too long");
    }
    let v: Value = serde_json::from_str(bare(text)).map_err(|_| "not one JSON object")?;
    let v = v.as_object().ok_or("not one JSON object")?;
    if v.keys().any(|k| !["jobs", "say", "work", "tell", "keep", "pilot", "plan"].contains(&k.as_str())) {
        return Err("an unknown field");
    }
    let mut a = Answer::default();
    // A field that is there and empty says as much as one that is not there.
    if let Some(jobs) = v.get("jobs").filter(|j| !j.is_null()) {
        let jobs = jobs.as_array().ok_or("jobs is no list")?;
        if jobs.len() > JOBS {
            return Err("too many jobs");
        }
        for (i, j) in jobs.iter().enumerate() {
            match j.as_object().ok_or("a job is no object").and_then(|f| job(f, now)) {
                Ok(d) => a.deeds.push(d),
                Err(why) => {
                    let called = j.get("do").and_then(Value::as_str).and_then(|d| KNOWN.iter().find(|k| **k == d));
                    a.missed.push(format!("{}: {why}", called.map_or_else(|| format!("part {}", i + 1), |k| k.to_string())));
                }
            }
        }
    }
    let words = |k: &'static str| match v.get(k) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(s)) => Ok(Some(clean(s)).filter(|s| !s.is_empty())),
        Some(_) => Err("words that are no text"),
    };
    a.say = words("say")?.map(|s| cut(&without_links(&s), SAY)).filter(|s| !s.is_empty());
    a.work = words("work")?;
    if a.work.as_ref().is_some_and(|w| w.chars().count() > WORK) {
        return Err("work is too long");
    }
    if let Some(t) = v.get("tell").filter(|t| !t.is_null()) {
        let t = t.as_object().ok_or("tell is no object")?;
        if t.contains_key("do") {
            return Err("an unknown field");
        }
        only(t, &["chat", "words"])?;
        a.tell = Some((text_of(t, "chat", NAME)?, text_of(t, "words", WORK)?));
    }
    if let Some(k) = words("keep")? {
        if k.chars().count() > brain::FACT {
            return Err("too long to remember");
        }
        if brain::keeps(&k) {
            a.keep = Some(k);
        } else {
            // Whatever it says about that is not true: nothing is kept.
            a.say = Some(tr("Passwords, codes and card numbers are not remembered").into());
        }
    }
    if let Some(p) = v.get("pilot").filter(|p| !p.is_null()) {
        match p.as_object().ok_or("it is no object").and_then(inside) {
            Ok(p) => a.pilot = Some(p),
            Err(why) => a.missed.push(format!("pilot: {why}")),
        }
    }
    if let Some(plan) = v.get("plan").filter(|p| !p.is_null()) {
        let read = plan.as_array().ok_or("the plan is no list").and_then(|l| {
            if l.len() > crate::pulse::edit::MOST {
                return Err("too many changes");
            }
            l.iter().map(|c| c.as_object().ok_or("a change is no object").and_then(crate::pulse::edit::wish)).collect::<Read<Vec<_>>>()
        });
        match read {
            Ok(l) => a.plan = l,
            // Half of a change is worse than nothing.
            Err(why) => a.missed.push(format!("plan: {why}")),
        }
    }
    if a == Answer::default() {
        return Err("nothing in it");
    }
    Ok(a)
}

fn inside(f: &Fields) -> Read<Inside> {
    if f.contains_key("do") {
        return Err("an unknown field");
    }
    only(f, &["app", "goal"])?;
    let app = if word(f, "app")?.trim().is_empty() { String::new() } else { name_of(f, "app")? };
    // There may be an address in it that he has said. It opens nothing.
    let goal = clean(word(f, "goal")?);
    if goal.is_empty() || goal.chars().count() > WORK {
        return Err("a text that is empty or too long");
    }
    Ok(Inside { app, goal })
}
/// Without the fence of three ticks that may stand around it.
pub(crate) fn bare(text: &str) -> &str {
    let t = text.trim();
    let inside = t.strip_prefix("```").and_then(|t| t.strip_suffix("```")).map(|t| t.strip_prefix("json").unwrap_or(t));
    let t = inside.unwrap_or(t).trim();
    // Sometimes it says a word around the object. One object that has a line to itself counts, if there is no other bracket.
    let mut with = t.lines().filter(|l| l.contains(['{', '}', '[', ']']));
    match (with.next().map(str::trim), with.next()) {
        (Some(l), None) if l.starts_with('{') && l.ends_with('}') => l,
        _ => t,
    }
}
/// Exactly these fields beside the word for the job, and all of them.
fn only(f: &Fields, names: &[&str]) -> Read<()> {
    if f.keys().any(|k| !names.contains(&k.as_str()) && k != "do") {
        return Err("an unknown field");
    }
    if names.iter().any(|n| !f.contains_key(*n)) {
        return Err("a field is missing");
    }
    Ok(())
}
/// Like `only`, for a job that may leave out the last one.
fn some(f: &Fields, name: &str, maybe: &str) -> Read<()> {
    if f.contains_key(maybe) {
        only(f, &[name, maybe])
    } else {
        only(f, &[name])
    }
}
/// Either this one or that one.
fn either<'a>(f: &Fields, a: &'a str, b: &'a str) -> Read<&'a str> {
    let which = if f.contains_key(a) { a } else { b };
    only(f, &[which]).map(|_| which)
}
fn word<'a>(f: &'a Fields, k: &str) -> Read<&'a str> {
    f.get(k).and_then(Value::as_str).ok_or("a wrong type")
}
/// A whole number inside of these bounds.
fn number(f: &Fields, k: &str, least: i64, most: i64) -> Read<i64> {
    let n = f.get(k).and_then(Value::as_i64).ok_or("a wrong type")?;
    if (least..=most).contains(&n) {
        Ok(n)
    } else {
        Err("a number out of range")
    }
}
fn is_true(f: &Fields, k: &str) -> Read<()> {
    match f.get(k) {
        Some(Value::Bool(true)) => Ok(()),
        Some(Value::Bool(false)) => Err("switching off is not on the list"),
        _ => Err("a wrong type"),
    }
}
fn yes_or_no(f: &Fields, k: &str) -> Read<bool> {
    f.get(k).and_then(Value::as_bool).ok_or("a wrong type")
}
/// Not empty, and neither an address nor a path in it.
fn text_of(f: &Fields, k: &str, most: usize) -> Read<String> {
    let t = clean(word(f, k)?);
    if t.is_empty() || t.chars().count() > most {
        return Err("a text that is empty or too long");
    }
    // Who hands over words may have a link in them: nothing opens it.
    if k != "words" && t.split(' ').any(leads_somewhere) {
        return Err("an address or a path");
    }
    Ok(t)
}
/// The name of a program, a folder, a site or a page. Finding what it belongs to is done elsewhere, by names only.
pub(crate) fn name_of(f: &Fields, k: &str) -> Read<String> {
    let t = text_of(f, k, NAME)?;
    let low = t.to_lowercase();
    let runs = [".exe", ".bat", ".cmd", ".com", ".ps1", ".vbs", ".msi", ".lnk", ".reg", ".scr", ".hta"].iter().any(|e| low.split(' ').any(|w| w.ends_with(e)));
    // "Something: The Second Part" is a game, "file:x" is not.
    let colon = t.contains(':') && t.replace(": ", " ").contains(':');
    let signs = t.contains(['/', '\\', '|', '<', '>', '"', '%', '*', '?', '`', '$', ';', '=']);
    // An uninstaller stands in the Start menu like a program.
    if takes_away(&t) {
        return Err("a name that takes something away");
    }
    if runs || colon || signs || low != "paint.net" && as_url(&t).is_some() {
        return Err("a name that is an address or a command");
    }
    Ok(t)
}
/// An address, or a path: `https://..`, `www...`, `C:\..`, `\\..`, `shell:..`.
fn leads_somewhere(w: &str) -> bool {
    let w = w.trim_start_matches(|c: char| !c.is_alphanumeric() && c != '\\');
    let low = w.to_lowercase();
    let drive = |w: &str| w.as_bytes().first().is_some_and(u8::is_ascii_alphabetic) && [":\\", ":/"].iter().any(|d| w[1..].starts_with(d));
    low.contains("://") || low.starts_with("www.") || w.starts_with("\\\\") || drive(w) || ["shell:", "ms-settings:", "file:", "mailto:", "javascript:"].iter().any(|s| low.starts_with(s))
}
/// What is said stays text: no links, and no signs of markup.
fn without_links(s: &str) -> String {
    let plain = s.replace("**", "").replace('`', "");
    plain.split(' ').filter(|w| !leads_somewhere(w) && !w.contains("](")).collect::<Vec<_>>().join(" ")
}
fn site(f: &Fields, or: On) -> Read<On> {
    match f.get("on") {
        None => Ok(or),
        Some(v) => match v.as_str().ok_or("a wrong type")? {
            "spotify" => Ok(On::Spotify),
            "youtube" => Ok(On::YouTube),
            "google" => Ok(On::Google),
            _ => Err("an unknown word"),
        },
    }
}
/// `2026-12-26T17:00`, in seconds of local time.
fn moment(s: &str) -> Option<i64> {
    let (d, t) = s.split_once('T')?;
    let (h, m) = t.split_once(':')?;
    let two = |s: &str| (s.len() == 2 && s.bytes().all(|b| b.is_ascii_digit())).then(|| s.parse::<i64>().ok()).flatten();
    let (h, m) = (two(h)?, two(m)?);
    let right = d.len() == 10 && d.bytes().enumerate().all(|(i, b)| if i == 4 || i == 7 { b == b'-' } else { b.is_ascii_digit() });
    (right && h < 24 && m < 60).then(|| Date::parse(d)).flatten().map(|d| d.at(h * 60 + m))
}
fn job(f: &Fields, now: i64) -> Read<Deed> {
    let by = || match number(f, "by", -100, 100)? {
        0 => Err("a number out of range"),
        n => Ok(n as i32),
    };
    Ok(match word(f, "do")? {
        "open" => {
            only(f, &["name"])?;
            Deed::Open(name_of(f, "name")?)
        }
        "play" => {
            some(f, "title", "on")?;
            match site(f, On::Spotify)? {
                On::Google => return Err("an unknown word"),
                on => Deed::Play(text_of(f, "title", TEXT)?, on),
            }
        }
        "music" => {
            only(f, &["what"])?;
            match word(f, "what")? {
                "pause" => Deed::Pause,
                "resume" => Deed::Resume,
                "next" => Deed::Next,
                "previous" => Deed::Previous,
                "again" => Deed::Replay,
                _ => return Err("an unknown word"),
            }
        }
        "volume" => match either(f, "to", "by")? {
            "to" => Deed::Volume(number(f, "to", 0, 100)? as u8),
            _ => Deed::Louder(by()?),
        },
        "mute" => {
            only(f, &["on"])?;
            Deed::Mute(yes_or_no(f, "on")?)
        }
        "brightness" => match either(f, "to", "by")? {
            // A black screen cannot be read.
            "to" => Deed::Bright(number(f, "to", 0, 100)?.max(10) as u8),
            _ => Deed::Brighter(by()?),
        },
        word @ ("wifi" | "bluetooth") => {
            only(f, &["on"])?;
            let radio = if word == "wifi" { Radio::Wifi } else { Radio::Bluetooth };
            if yes_or_no(f, "on")? {
                Deed::On(radio)
            } else {
                Deed::Off(radio)
            }
        }
        "timer" => {
            if f.contains_key("what") {
                only(f, &["what"])?;
                match self::word(f, "what")? {
                    "stop" => Deed::TimerStop,
                    "pause" => Deed::TimerPause(true),
                    "resume" => Deed::TimerPause(false),
                    _ => return Err("an unknown word"),
                }
            } else if f.contains_key("more") {
                only(f, &["more"])?;
                Deed::MoreTime(number(f, "more", 1, DAY)?)
            } else {
                only(f, &["seconds"])?;
                Deed::Timer(number(f, "seconds", 1, DAY)?)
            }
        }
        "close" => {
            only(f, &["name"])?;
            Deed::Close(name_of(f, "name")?)
        }
        "lock" => {
            only(f, &[])?;
            Deed::Lock
        }
        "sleep" => {
            only(f, &[])?;
            Deed::Sleep
        }
        "restart" => {
            only(f, &[])?;
            Deed::Restart
        }
        "shutdown" => {
            only(f, &[])?;
            Deed::ShutDown
        }
        "remind" => {
            let when = if f.contains_key("at") {
                only(f, &["text", "at"])?;
                let at = moment(word(f, "at")?).ok_or("a time that is none")?;
                if at <= now {
                    return Err("a time in the past");
                }
                if at > now + YEAR {
                    return Err("a time too far ahead");
                }
                When::Fixed(at)
            } else {
                only(f, &["text", "in_seconds"])?;
                When::In(number(f, "in_seconds", 1, YEAR)?)
            };
            // It may be a bell and nothing else.
            let text = if word(f, "text")?.trim().is_empty() { String::new() } else { text_of(f, "text", TEXT)? };
            Deed::Remind(text, when)
        }
        "todo" => {
            some(f, "text", "day")?;
            const WEEK: [&str; 7] = ["monday", "tuesday", "wednesday", "thursday", "friday", "saturday", "sunday"];
            let day = match f.get("day") {
                None => Day::Any,
                Some(d) => match d.as_str().ok_or("a wrong type")? {
                    "today" => Day::Today,
                    "tomorrow" => Day::Tomorrow,
                    d => Day::Week(WEEK.iter().position(|w| *w == d).ok_or("an unknown word")? as u8),
                },
            };
            Deed::Todo(text_of(f, "text", TEXT)?, day)
        }
        "search" => {
            some(f, "text", "on")?;
            Deed::Search(text_of(f, "text", TEXT)?, site(f, On::Google)?)
        }
        "settings" => {
            only(f, &["page"])?;
            let page = name_of(f, "page")?;
            let low = page.to_lowercase();
            Deed::Open(if low == "settings" || low.ends_with(" settings") { page } else { page + " settings" })
        }
        "shot" => {
            only(f, &["area"])?;
            Deed::Shot(match word(f, "area")? {
                "choose" => Area::Choose,
                "all" => Area::All,
                "window" => Area::Window,
                "top_left" => Area::TopLeft,
                "top_right" => Area::TopRight,
                "bottom_left" => Area::BottomLeft,
                "bottom_right" => Area::BottomRight,
                "left" => Area::Left,
                "right" => Area::Right,
                "top" => Area::Top,
                "bottom" => Area::Bottom,
                _ => return Err("an unknown word"),
            })
        }
        "front" => {
            only(f, &["name"])?;
            Deed::Window(Move::Front(name_of(f, "name")?))
        }
        "minimize" => match either(f, "all", "name")? {
            "all" => {
                is_true(f, "all")?;
                Deed::Window(Move::MinimizeAll)
            }
            _ => Deed::Window(Move::Minimize(name_of(f, "name")?)),
        },
        "maximize" => {
            only(f, &["name"])?;
            Deed::Window(Move::Maximize(name_of(f, "name")?))
        }
        "half" => {
            only(f, &["name", "side"])?;
            let side = match word(f, "side")? {
                "left" => Side::Left,
                "right" => Side::Right,
                _ => return Err("an unknown word"),
            };
            Deed::Window(Move::Half(name_of(f, "name")?, side))
        }
        "beside" => {
            only(f, &["left", "right"])?;
            Deed::Window(Move::Beside(name_of(f, "left")?, name_of(f, "right")?))
        }
        "desktop" => {
            only(f, &[])?;
            Deed::Window(Move::Desktop)
        }
        _ => return Err("an unknown job"),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    /// Saturday 26 December 2026, 14:00.
    fn now() -> i64 {
        Date::new(2026, 12, 26).at(14 * 60)
    }
    fn why(t: &str) -> &'static str {
        read(t, now()).expect_err(t)
    }
    fn one(job: &str) -> Result<Deed, String> {
        let mut a = read(&format!(r#"{{"jobs":[{job}]}}"#), now())?;
        if let Some(m) = a.missed.first() {
            return Err(m.split_once(": ").map_or("", |m| m.1).into());
        }
        assert!(a.deeds.len() == 1 && a.say.is_none() && a.work.is_none());
        Ok(a.deeds.remove(0))
    }

    #[test]
    fn every_job_becomes_its_deed() {
        let x = String::from;
        for (j, d) in [
            (r#"{"do":"open","name":"Paint.NET"}"#, Deed::Open(x("Paint.NET"))),
            (r#"{"do":"open","name":" Cats & Dogs 2: The Race "}"#, Deed::Open(x("Cats & Dogs 2: The Race"))),
            (r#"{"do":"open","name":"Node.js"}"#, Deed::Open(x("Node.js"))),
            (r#"{"do":"play","title":"Up the Stairs by Left/Right","on":"spotify"}"#, Deed::Play(x("Up the Stairs by Left/Right"), On::Spotify)),
            (r#"{"do":"play","title":"ليلة هادية"}"#, Deed::Play(x("ليلة هادية"), On::Spotify)),
            (r#"{"do":"play","title":"cats","on":"youtube"}"#, Deed::Play(x("cats"), On::YouTube)),
            (r#"{"do":"music","what":"pause"}"#, Deed::Pause),
            (r#"{"do":"music","what":"resume"}"#, Deed::Resume),
            (r#"{"do":"music","what":"next"}"#, Deed::Next),
            (r#"{"do":"music","what":"previous"}"#, Deed::Previous),
            (r#"{"do":"music","what":"again"}"#, Deed::Replay),
            (r#"{"do":"volume","to":0}"#, Deed::Volume(0)),
            (r#"{"do":"volume","to":100}"#, Deed::Volume(100)),
            (r#"{"do":"volume","by":-20}"#, Deed::Louder(-20)),
            (r#"{"do":"mute","on":true}"#, Deed::Mute(true)),
            (r#"{"do":"mute","on":false}"#, Deed::Mute(false)),
            (r#"{"do":"wifi","on":false}"#, Deed::Off(Radio::Wifi)),
            (r#"{"do":"bluetooth","on":false}"#, Deed::Off(Radio::Bluetooth)),
            (r#"{"do":"timer","what":"stop"}"#, Deed::TimerStop),
            (r#"{"do":"timer","what":"pause"}"#, Deed::TimerPause(true)),
            (r#"{"do":"timer","what":"resume"}"#, Deed::TimerPause(false)),
            (r#"{"do":"timer","more":300}"#, Deed::MoreTime(300)),
            (r#"{"do":"close","name":"Excel"}"#, Deed::Close(x("Excel"))),
            (r#"{"do":"lock"}"#, Deed::Lock),
            (r#"{"do":"sleep"}"#, Deed::Sleep),
            (r#"{"do":"restart"}"#, Deed::Restart),
            (r#"{"do":"shutdown"}"#, Deed::ShutDown),
            (r#"{"do":"brightness","to":3}"#, Deed::Bright(10)),
            (r#"{"do":"brightness","to":70}"#, Deed::Bright(70)),
            (r#"{"do":"brightness","by":15}"#, Deed::Brighter(15)),
            (r#"{"do":"wifi","on":true}"#, Deed::On(Radio::Wifi)),
            (r#"{"do":"bluetooth","on":true}"#, Deed::On(Radio::Bluetooth)),
            (r#"{"do":"timer","seconds":86400}"#, Deed::Timer(86400)),
            (r#"{"do":"remind","text":"call","in_seconds":60}"#, Deed::Remind(x("call"), When::In(60))),
            (r#"{"do":"remind","text":"","at":"2026-12-26T14:01"}"#, Deed::Remind(x(""), When::Fixed(now() + 60))),
            (r#"{"do":"remind","text":"pay","at":"2027-12-27T14:00"}"#, Deed::Remind(x("pay"), When::Fixed(now() + 366 * DAY))),
            (r#"{"do":"todo","text":"buy milk"}"#, Deed::Todo(x("buy milk"), Day::Any)),
            (r#"{"do":"todo","text":"buy milk","day":"today"}"#, Deed::Todo(x("buy milk"), Day::Today)),
            (r#"{"do":"todo","text":"buy milk","day":"sunday"}"#, Deed::Todo(x("buy milk"), Day::Week(6))),
            (r#"{"do":"search","text":"C++ vs C#: which?","on":"google"}"#, Deed::Search(x("C++ vs C#: which?"), On::Google)),
            (r#"{"do":"search","text":"lofi","on":"youtube"}"#, Deed::Search(x("lofi"), On::YouTube)),
            (r#"{"do":"settings","page":"bluetooth"}"#, Deed::Open(x("bluetooth settings"))),
            (r#"{"do":"settings","page":"Sound settings"}"#, Deed::Open(x("Sound settings"))),
            (r#"{"do":"shot","area":"top_right"}"#, Deed::Shot(Area::TopRight)),
            (r#"{"do":"shot","area":"choose"}"#, Deed::Shot(Area::Choose)),
            (r#"{"do":"front","name":"Excel"}"#, Deed::Window(Move::Front(x("Excel")))),
            (r#"{"do":"minimize","name":"Excel"}"#, Deed::Window(Move::Minimize(x("Excel")))),
            (r#"{"do":"minimize","all":true}"#, Deed::Window(Move::MinimizeAll)),
            (r#"{"do":"maximize","name":"Excel"}"#, Deed::Window(Move::Maximize(x("Excel")))),
            (r#"{"do":"half","name":"Excel","side":"right"}"#, Deed::Window(Move::Half(x("Excel"), Side::Right))),
            (r#"{"do":"beside","left":"Word","right":"Excel"}"#, Deed::Window(Move::Beside(x("Word"), x("Excel")))),
            (r#"{"do":"desktop"}"#, Deed::Window(Move::Desktop)),
        ] {
            assert_eq!(one(j), Ok(d), "{j}");
        }
    }
    #[test]
    fn a_wrong_job_is_left_out_and_the_rest_is_done() {
        for (j, e) in [
            (r#"{"do":"delete","name":"Excel"}"#, "an unknown job"),
            (r#"{"do":"Open","name":"Excel"}"#, "an unknown job"),
            (r#"{"do":"memory"}"#, "an unknown job"),
            (r#"{"name":"Excel"}"#, "a wrong type"),
            (r#"{"do":7}"#, "a wrong type"),
            (r#"{"do":"open","name":"Excel","admin":true}"#, "an unknown field"),
            (r#"{"do":"open","app":"Excel"}"#, "an unknown field"),
            (r#"{"do":"open"}"#, "a field is missing"),
            (r#"{"do":"open","name":["Excel"]}"#, "a wrong type"),
            (r#"{"do":"open","name":null}"#, "a wrong type"),
            (r#"{"do":"open","name":" "}"#, "a text that is empty or too long"),
            (r#"{"do":"open","name":"Uninstall Excel"}"#, "a name that takes something away"),
            (r#"{"do":"desktop","now":true}"#, "an unknown field"),
            (r#"{"do":"play","title":"x","on":"google"}"#, "an unknown word"),
            (r#"{"do":"play","title":"x","on":"netflix"}"#, "an unknown word"),
            (r#"{"do":"play","title":"x","on":null}"#, "a wrong type"),
            (r#"{"do":"music","what":"stop"}"#, "an unknown word"),
            (r#"{"do":"volume","to":101}"#, "a number out of range"),
            (r#"{"do":"volume","to":-1}"#, "a number out of range"),
            (r#"{"do":"volume","to":30.5}"#, "a wrong type"),
            (r#"{"do":"volume","to":"30"}"#, "a wrong type"),
            (r#"{"do":"volume","to":99999999999999999999}"#, "a wrong type"),
            (r#"{"do":"volume","by":0}"#, "a number out of range"),
            (r#"{"do":"volume","by":101}"#, "a number out of range"),
            (r#"{"do":"volume","to":30,"by":5}"#, "an unknown field"),
            (r#"{"do":"volume"}"#, "a field is missing"),
            (r#"{"do":"mute","on":1}"#, "a wrong type"),
            (r#"{"do":"brightness","to":300}"#, "a number out of range"),
            (r#"{"do":"bluetooth","on":"true"}"#, "a wrong type"),
            (r#"{"do":"timer","what":"reset"}"#, "an unknown word"),
            (r#"{"do":"timer","more":0}"#, "a number out of range"),
            (r#"{"do":"timer","more":5,"seconds":5}"#, "an unknown field"),
            (r#"{"do":"lock","now":true}"#, "an unknown field"),
            (r#"{"do":"close"}"#, "a field is missing"),
            (r#"{"do":"close","name":"cmd.exe"}"#, "a name that is an address or a command"),
            (r#"{"do":"shutdown","force":true}"#, "an unknown field"),
            (r#"{"do":"timer","seconds":0}"#, "a number out of range"),
            (r#"{"do":"timer","seconds":86401}"#, "a number out of range"),
            (r#"{"do":"remind","text":"x"}"#, "a field is missing"),
            (r#"{"do":"remind","text":"x","at":"2026-12-26T14:00"}"#, "a time in the past"),
            (r#"{"do":"remind","text":"x","at":"2025-12-27T14:00"}"#, "a time in the past"),
            (r#"{"do":"remind","text":"x","at":"2027-12-27T14:01"}"#, "a time too far ahead"),
            (r#"{"do":"remind","text":"x","at":"2026-12-27 14:01"}"#, "a time that is none"),
            (r#"{"do":"remind","text":"x","at":"2026-12-27T14:01Z"}"#, "a time that is none"),
            (r#"{"do":"remind","text":"x","at":"2026-13-01T14:01"}"#, "a time that is none"),
            (r#"{"do":"remind","text":"x","at":"2027-02-30T14:01"}"#, "a time that is none"),
            (r#"{"do":"remind","text":"x","at":"2026-12-27T24:00"}"#, "a time that is none"),
            (r#"{"do":"remind","text":"x","at":"+026-12-27T10:00"}"#, "a time that is none"),
            (r#"{"do":"remind","text":"x","in_seconds":0}"#, "a number out of range"),
            (r#"{"do":"remind","text":"x","in_seconds":60,"at":"2026-12-27T10:00"}"#, "an unknown field"),
            (r#"{"do":"remind","text":7,"in_seconds":60}"#, "a wrong type"),
            (r#"{"do":"todo","text":"x","day":"someday"}"#, "an unknown word"),
            (r#"{"do":"todo","text":"","day":"today"}"#, "a text that is empty or too long"),
            (r#"{"do":"shot","area":"everything"}"#, "an unknown word"),
            (r#"{"do":"shot"}"#, "a field is missing"),
            (r#"{"do":"half","name":"Excel","side":"top"}"#, "an unknown word"),
            (r#"{"do":"minimize","all":false}"#, "switching off is not on the list"),
            (r#"{"do":"minimize","all":true,"name":"x"}"#, "an unknown field"),
            (r#"{"do":"beside","left":"Word"}"#, "a field is missing"),
        ] {
            let a = read(&format!(r#"{{"jobs":[{j},{{"do":"desktop"}}],"say":"x"}}"#), now()).unwrap();
            assert_eq!((a.deeds, a.say.as_deref()), (vec![Deed::Window(Move::Desktop)], Some("x")), "{j}");
            assert!(a.missed.len() == 1 && a.missed[0].ends_with(&format!(": {e}")), "{j}: {:?}", a.missed);
            // Alone it is still an answer, so that he can be told.
            let a = read(&format!(r#"{{"jobs":[{j}]}}"#), now()).unwrap();
            assert!(a.deeds.is_empty() && a.missed.len() == 1, "{j}");
        }
        // It is named by our own words, never by what was written.
        let a = read(r#"{"jobs":[{"do":"format C drive"},{"do":"volume","to":500}]}"#, now()).unwrap();
        assert_eq!(a.missed, ["part 1: an unknown job", "volume: a number out of range"]);
    }
    #[test]
    fn no_job_leads_anywhere_else() {
        for n in [
            "https://example.com", "example.com", "example.net", "www.example", "C:\\\\Windows\\\\notepad", "\\\\\\\\server\\\\share", "shell:Startup", "ms-settings:about", "cmd /c del", "cmd.exe", "a.bat", "run.PS1 now", "%APPDATA%", "a|b", "a; b", "$(x)", "file:x",
            "notes/one", "\\\"x\\\"",
        ] {
            for j in [format!(r#"{{"do":"open","name":"{n}"}}"#), format!(r#"{{"do":"front","name":"{n}"}}"#), format!(r#"{{"do":"settings","page":"{n}"}}"#), format!(r#"{{"do":"beside","left":"Word","right":"{n}"}}"#)] {
                assert!(one(&j).is_err(), "{j}");
            }
        }
        for t in ["see https://example.com", "www.example.com", "C:\\\\x\\\\y.txt", "(http://a.b)", "\\\\\\\\pc\\\\d", "javascript:alert(1)"] {
            for j in [format!(r#"{{"do":"play","title":"{t}"}}"#), format!(r#"{{"do":"search","text":"{t}"}}"#), format!(r#"{{"do":"todo","text":"{t}"}}"#), format!(r#"{{"do":"remind","text":"{t}","in_seconds":9}}"#)] {
                assert_eq!(one(&j), Err("an address or a path".into()), "{j}");
            }
        }
        // Signs that nobody sees are not handed on.
        assert_eq!(one(r#"{"do":"open","name":"Ex\u202ecel\n"}"#), Ok(Deed::Open("Excel".into())));
        assert_eq!(one(r#"{"do":"play","title":"24:00 by nobody"}"#), Ok(Deed::Play("24:00 by nobody".into(), On::Spotify)));
    }
    #[test]
    fn the_other_fields() {
        let a = read("```json\n{\"jobs\":[],\"say\":\" **Hi** `you`\\n see [it](https://a.b) or https://c.d now \",\"work\":null}\n```", now()).unwrap();
        assert_eq!(a, Answer { say: Some("Hi you see or now".into()), ..Default::default() });
        let a = read(r#"{"work":"Look  for it","tell":{"chat":"Garden","words":"See https://a.b"},"keep":"Tea at four"}"#, now()).unwrap();
        assert_eq!(a, Answer { work: Some("Look for it".into()), tell: Some(("Garden".into(), "See https://a.b".into())), keep: Some("Tea at four".into()), ..Default::default() });
        let long = read(&format!(r#"{{"say":"{}"}}"#, "word ".repeat(200)), now()).unwrap().say.unwrap();
        assert!(long.chars().count() <= 240 && long.ends_with('…'));
        // What is not remembered is said, and not what Claude says about it.
        let a = read(r#"{"keep":"my password is tulip","say":"I will remember it."}"#, now()).unwrap();
        assert_eq!((a.keep, a.say.as_deref()), (None, Some("Passwords, codes and card numbers are not remembered")));
        let six = vec![r#"{"do":"desktop"}"#; 6].join(",");
        assert_eq!(read(&format!(r#"{{"jobs":[{six}]}}"#), now()).unwrap().deeds.len(), 6);
        for (t, e) in [
            (format!(r#"{{"jobs":[{six},{{"do":"desktop"}}]}}"#), "too many jobs"),
            (r#"{"do":[{"do":"desktop"}]}"#.into(), "an unknown field"),
            (r#"{"say":"x","sure":true}"#.into(), "an unknown field"),
            (r#"{"jobs":{"do":"desktop"}}"#.into(), "jobs is no list"),
            (r#"{"say":7}"#.into(), "words that are no text"),
            (r#"{"work":["x"]}"#.into(), "words that are no text"),
            (r#"{"tell":"x"}"#.into(), "tell is no object"),
            (r#"{"tell":{"chat":"x"}}"#.into(), "a field is missing"),
            (r#"{"tell":{"chat":"x","words":""}}"#.into(), "a text that is empty or too long"),
            (r#"{"tell":{"chat":"x","words":"y","file":"z"}}"#.into(), "an unknown field"),
            (r#"{"tell":{"chat":"x","words":"y","do":"z"}}"#.into(), "an unknown field"),
            (format!(r#"{{"keep":"{}"}}"#, "x".repeat(201)), "too long to remember"),
            (format!(r#"{{"work":"{}"}}"#, "x".repeat(1001)), "work is too long"),
            (format!(r#"{{"say":"{}"}}"#, "x".repeat(20_000)), "too long"),
            ("{}".into(), "nothing in it"),
            (r#"{"jobs":[],"say":""}"#.into(), "nothing in it"),
            ("".into(), "not one JSON object"),
            ("[]".into(), "not one JSON object"),
            (r#""open excel""#.into(), "not one JSON object"),
            (r#"Sure! {"say":"x"}"#.into(), "not one JSON object"),
            (r#"{"say":"x"} {"say":"y"}"#.into(), "not one JSON object"),
            ("Sure!\n{\"say\":\"x\"}\n{\"say\":\"y\"}".into(), "not one JSON object"),
            ("Like {this}:\n{\"say\":\"x\"}".into(), "not one JSON object"),
            ("{\"say\":\"x\"\nDone.".into(), "not one JSON object"),
            ("[".repeat(5000), "not one JSON object"),
        ] {
            assert_eq!(why(&t), e, "{}", &t[..t.len().min(80)]);
        }
    }
    #[test]
    fn a_word_around_it() {
        for t in ["\"in a bit\" is vague, how long?\n\n{\"say\":\"x\"}", "{\"say\":\"x\"}\nDone."] {
            assert_eq!(read(t, now()).unwrap().say.as_deref(), Some("x"));
        }
    }
    #[test]
    fn cut_in_the_middle() {
        let whole = r#"{"jobs":[{"do":"open","name":"Excel"},{"do":"volume","to":30}],"say":"تمام"}"#;
        assert!(read(whole, now()).is_ok());
        for (i, _) in whole.char_indices() {
            assert_eq!(why(&whole[..i]), "not one JSON object", "{i}");
        }
        for (i, _) in whole.char_indices().skip(1) {
            assert!(read(&whole[i..], now()).is_err(), "{i}");
        }
    }
    /// Small and repeatable (xorshift): whatever arrives, nothing panics, and what gets through is inside of the bounds.
    #[test]
    fn damaged_answers_do_no_harm() {
        let seeds = [
            r#"{"jobs":[{"do":"open","name":"Excel"},{"do":"volume","to":30},{"do":"remind","text":"x","at":"2026-12-27T10:00"}],"say":"hi"}"#,
            r#"{"tell":{"chat":"a","words":"b"},"keep":"tea at four","work":"look"}"#,
        ];
        let bits = ["\"", "{", "}", "[", ",", ":", "\\", "9", "-", "null", "\u{202e}", "ż", "```", "T", "\"do\"", " "];
        let mut d = 0x9E37_79B9_7F4A_7C15u64;
        let mut roll = |n: usize| {
            d ^= d << 13;
            d ^= d >> 7;
            d ^= d << 17;
            (d % n.max(1) as u64) as usize
        };
        for s in seeds {
            for _ in 0..20_000 {
                let mut c: Vec<char> = s.chars().collect();
                for _ in 0..1 + roll(3) {
                    let at = roll(c.len());
                    match roll(3) {
                        0 => drop(c.remove(at)),
                        1 => drop(c.splice(at..at, bits[roll(bits.len())].chars())),
                        _ => c[at] = bits[roll(bits.len())].chars().next().unwrap(),
                    }
                }
                let t: String = c.into_iter().collect();
                if let Ok(a) = read(&t, now()) {
                    for d in &a.deeds {
                        let good = match d {
                            Deed::Volume(v) => *v <= 100,
                            Deed::Remind(_, When::Fixed(at)) => *at > now() && *at <= now() + YEAR,
                            Deed::Open(n) | Deed::Close(n) | Deed::Remind(n, _) => !n.contains(['\\', '\u{202e}', '\n']),
                            Deed::Louder(_) => true,
                            _ => false,
                        };
                        assert!(good, "{t}");
                    }
                    assert!(a.deeds.len() <= 6 && a.keep.is_none_or(|k| brain::keeps(&k)), "{t}");
                }
            }
        }
    }
    #[test]
    fn work_inside_a_program() {
        let p = |t: &str| read(t, 0);
        let good = p(r#"{"pilot":{"app":"Notepad","goal":"Write: see https://example.com"}}"#).unwrap();
        assert_eq!(good.pilot, Some(Inside { app: "Notepad".into(), goal: "Write: see https://example.com".into() }));
        assert_eq!(p(r#"{"pilot":{"app":" ","goal":"Press the blue button"}}"#).unwrap().pilot.unwrap().app, "");
        // An address, a path and a command are no names, and whatever is not agreed is left out as a whole.
        for bad in [
            r#"{"app":"https://example.com","goal":"x"}"#, r#"{"app":"evil.com","goal":"x"}"#, r#"{"app":"C:\\x.exe","goal":"x"}"#, r#"{"app":"cmd.exe","goal":"x"}"#, r#"{"app":"Uninstall Discord","goal":"x"}"#, r#"{"app":"Notepad"}"#,
            r#"{"goal":"x"}"#, r#"{"app":"Notepad","goal":" "}"#, r#"{"app":"Notepad","goal":"x","yes":true}"#, r#"{"do":"open","app":"Notepad","goal":"x"}"#, r#"{"app":1,"goal":"x"}"#, r#""Notepad""#, "[]",
        ] {
            let a = p(&format!(r#"{{"pilot":{bad}}}"#)).unwrap();
            assert!(a.pilot.is_none() && a.missed.len() == 1 && a.missed[0].starts_with("pilot: "), "{bad}: {a:?}");
        }
        let long = format!(r#"{{"pilot":{{"app":"","goal":"{}"}}}}"#, "x".repeat(WORK + 1));
        assert!(p(&long).unwrap().pilot.is_none());
    }
}
