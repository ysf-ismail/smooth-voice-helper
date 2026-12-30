//! His planner (Pulse): the questions that are answered here, without any AI, in English and in Egyptian Arabic, and what
//! may be ticked. The data is what `ears/pulse.py` hands over; how it is fetched is in `platform::pulse`.
use crate::brain::bones;
use crate::date::{minutes, Date};
use crate::day;
use crate::search::{fold, mark};
use crate::speech::in_arabic;
use serde::Deserialize;
use serde_json::{json, Value};
use std::collections::HashMap;

pub mod edit;

/// A new day starts at six in the morning, as in Pulse.
const DAY_STARTS: i64 = 6 * 3600;
/// What his planner calls today.
pub fn today(now: i64) -> Date {
    Date::of(now - DAY_STARTS)
}
/// The minute of that day: two in the night is 26 hours after it began.
pub fn minute(now: i64) -> u16 {
    (minutes(now) + if minutes(now) * 60 < DAY_STARTS { 1440 } else { 0 }) as u16
}
/// The number of the plan in an answer of Pulse. It is another one after every change.
pub fn rev(answer: &str) -> Option<i64> {
    serde_json::from_str::<Value>(answer).ok()?.get("rev")?.as_i64()
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Block {
    pub id: String,
    pub date: String,
    pub start: String,
    pub end: String,
    pub subject: String,
    pub name: String,
    pub title: String,
    pub done: bool,
    pub exam: bool,
}
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Task {
    pub id: String,
    pub title: String,
    pub date: String,
    pub time: String,
    pub done: bool,
    pub repeats: bool,
}
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Subject {
    pub id: String,
    pub name: String,
}
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Exam {
    pub subject: String,
    pub name: String,
    pub date: String,
    pub time: String,
    /// "L1", "T2": all of them, and those that are done.
    pub parts: Vec<String>,
    pub over: Vec<String>,
}
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Prayers {
    /// The day of the calendar they are for. Empty: that of the plan.
    pub day: String,
    /// Of that day, "HH:MM" by name.
    pub times: HashMap<String, String>,
    /// Ticked on that day, and on the one before it.
    pub done: Vec<String>,
    pub before: Vec<String>,
}
/// What the helper hands over. Blocks and tasks of today and the six days after it.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Data {
    pub ok: bool,
    pub why: String,
    pub day: String,
    pub blocks: Vec<Block>,
    pub tasks: Vec<Task>,
    pub exams: Vec<Exam>,
    pub subjects: Vec<Subject>,
    pub prayers: Prayers,
    /// The number of this plan. Below 0: this Pulse gives none.
    #[serde(default = "nothing")]
    pub rev: i64,
}
fn nothing() -> i64 {
    -1
}
impl Data {
    /// Whether the times of the prayers are known. Without them nothing is said of a prayer, because it would be a guess.
    fn timed(&self) -> bool {
        PRAYERS.iter().all(|p| self.prayers.times.contains_key(*p))
    }
    /// Whether it is still about this day, for the plan and for the prayers.
    pub fn holds(&self, now: i64) -> bool {
        self.day == today(now).key() && (self.prayers.day.is_empty() || self.prayers.day == Date::of(now).key())
    }
}

/// One line of the helper: what it knows, or its word for why not.
pub fn parse(line: &str) -> Result<Data, String> {
    match serde_json::from_str::<Data>(line.trim()) {
        Ok(d) if d.ok => Ok(d),
        Ok(d) if !d.why.is_empty() => Err(d.why),
        _ => Err("bad".into()),
    }
}

const PRAYERS: [&str; 5] = ["fajr", "dhuhr", "asr", "maghrib", "isha"];
const PRAYER_EN: [&str; 5] = ["Fajr", "Dhuhr", "Asr", "Maghrib", "Isha"];
const PRAYER_AR: [&str; 5] = ["الفجر", "الضهر", "العصر", "المغرب", "العشا"];
/// As they are said, and as a machine hears them.
const HEARD: [&[&str]; 5] = [
    &["fajr", "fajer", "fagr", "فجر"],
    &["dhuhr", "duhr", "zuhr", "zuhur", "zohr", "dhur", "duhur", "zohar", "ضهر", "ظهر"],
    &["asr", "asar", "عصر"],
    &["maghrib", "maghreb", "magrib", "مغرب"],
    &["isha", "esha", "ishaa", "عشا", "عشاء"],
];
/// Words for a part of a subject, and what each is.
const KINDS: [(&str, &str); 11] = [
    ("video", "video"),
    ("session", "session"),
    ("recording", "recording"),
    ("lecture", "lecture"),
    ("tutorial", "tutorial"),
    ("section", "tutorial"),
    ("فيديو", "video"),
    ("محاضره", "lecture"),
    ("المحاضره", "lecture"),
    ("سكشن", "tutorial"),
    ("تسجيل", "recording"),
];
const NUMBERS: [&str; 10] = ["one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten"];
const NUMBERS_AR: [&str; 10] = ["واحد", "اتنين", "تلاته", "اربعه", "خمسه", "سته", "سبعه", "تمانيه", "تسعه", "عشره"];

fn plain(word: &str) -> String {
    word.chars().filter(|c| !mark(c)).map(fold).collect()
}
/// Small letters, no signs, numbers as digits.
fn words(text: &str) -> Vec<String> {
    let text = text.replace(['\'', '\u{2019}'], "");
    text.split(|c: char| !(c.is_alphanumeric() || mark(&c)))
        .filter(|w| !w.is_empty())
        .map(|w| {
            let w: String = plain(w).chars().map(|c| c.to_digit(10).map_or(c, |d| char::from(b'0' + d as u8))).collect();
            let n = NUMBERS.iter().position(|n| *n == w).or_else(|| NUMBERS_AR.iter().position(|n| plain(n) == w));
            n.map_or(w, |n| (n + 1).to_string())
        })
        .collect()
}
fn any(w: &str, list: &[&str]) -> bool {
    list.iter().any(|l| plain(l) == w)
}
/// "asr", «العصر», «والمغرب».
fn prayer(w: &str) -> Option<usize> {
    let bare = w.strip_prefix('و').unwrap_or(w);
    let bare = bare.strip_prefix("ال").unwrap_or(bare);
    HEARD.iter().position(|v| any(w, v) || any(bare, v))
}
fn kind(w: &str) -> Option<&'static str> {
    let w = w.strip_suffix('s').filter(|w| w.len() > 3).unwrap_or(w);
    KINDS.iter().find(|k| plain(k.0) == w).map(|k| k.1)
}

/// How well a word that was heard fits a word of a name.
fn fits(said: &str, name: &str) -> bool {
    let (a, b) = (said.chars().count(), name.chars().count());
    said == name || a >= 4 && name.starts_with(said) || a >= 5 && b >= 5 && (close(said, name) || bones(said).len() > 2 && bones(said) == bones(name))
}
/// One letter more, less or different; two in a long word.
fn close(a: &str, b: &str) -> bool {
    let (a, b): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (i, x) in a.iter().enumerate() {
        let mut last = row[0];
        row[0] = i + 1;
        for (j, y) in b.iter().enumerate() {
            let other = (last + usize::from(x != y)).min(row[j] + 1).min(row[j + 1] + 1);
            last = row[j + 1];
            row[j + 1] = other;
        }
    }
    row[b.len()] <= 1 + usize::from(a.len() >= 9)
}
/// Which subjects these words mean, the best fits only, and the words that had nothing to do with them.
fn subjects(said: &[String], d: &Data) -> (Vec<usize>, Vec<String>) {
    let names: Vec<Vec<String>> = d.exams.iter().map(|e| words(&e.name)).collect();
    let score = |n: &[String]| n.iter().filter(|w| w.len() > 2 && said.iter().any(|s| fits(s, w))).count();
    let best = names.iter().map(|n| score(n)).max().unwrap_or(0);
    let hit: Vec<usize> = (0..names.len()).filter(|&i| best > 0 && score(&names[i]) == best).collect();
    let rest = said.iter().filter(|s| !hit.iter().any(|&i| names[i].iter().any(|w| w.len() > 2 && fits(s, w)))).cloned().collect();
    (hit, rest)
}

/// The exams of the next two months.
fn near(d: &Data) -> Vec<usize> {
    let Some(today) = Date::parse(&d.day) else { return vec![] };
    (0..d.exams.len()).filter(|&i| Date::parse(&d.exams[i].date).is_some_and(|e| (0..=60).contains(&(e.days() - today.days())))).collect()
}

/// What is asked or ordered.
#[derive(Clone, Debug, PartialEq)]
pub enum Ask {
    Missed,
    Left,
    Did(usize),
    Check,
    /// Today, or so many days from now.
    Day(i64),
    Next,
    Days(Vec<usize>),
    Much(Vec<usize>),
    Tasks,
    Tick { on: bool, words: Vec<String> },
}

/// Said around a question, and no part of it.
const AROUND: [&str; 20] = ["hey", "hi", "claude", "please", "pls", "can", "you", "tell", "me", "so", "ok", "okay", "bro", "man", "يا", "كلود", "طب", "قولي", "سمحت", "لو"];
const DAYS: [&str; 6] = ["today", "tonight", "tomorrow", "النهارده", "انهارده", "بكره"];

/// Only whole sentences are taken: what merely mentions a prayer or an exam goes on to whoever can think.
pub fn read(text: &str, d: &Data) -> Option<Ask> {
    let mut w = words(text);
    let tomorrow = w.iter().any(|w| any(w, &["tomorrow", "بكره"]));
    let day_named = w.iter().any(|w| any(w, &DAYS));
    let start = w.iter().position(|w| !any(w, &AROUND))?;
    w.drain(..start);
    while w.last().is_some_and(|w| any(w, &AROUND)) {
        w.pop();
    }
    if let Some(tick) = ticking(&w, d) {
        return Some(tick);
    }
    w.retain(|w| !any(w, &DAYS));
    let line = w.join(" ");
    let is = |list: &[&str]| list.iter().any(|l| words(l).join(" ") == line);
    let has = |list: &[&str]| w.iter().any(|w| any(w, list));
    let first = w.first().map_or("", |s| s.as_str());
    let prayers = has(&["prayer", "prayers", "salah", "salat"]) || w.iter().any(|w| w.starts_with("صلا") || w.starts_with("الصلا") || w.starts_with("صلو") || w.starts_with("الصلو"));
    let asking = any(first, &["what", "which", "did", "have", "how", "any", "do", "check", "ايه", "انا", "هو", "هل", "فاضل", "كام", "فيه", "في"]);
    if prayers && asking && w.len() <= 10 {
        if has(&["miss", "missed", "فاتني", "فاتتني", "فاتوني", "فاتت", "ضيعت"]) {
            return Some(Ask::Missed);
        }
        if has(&["left", "remaining", "فاضل", "فاضله", "باقي", "الباقيه", "فاضلين"]) {
            return Some(Ask::Left);
        }
    }
    // "Did I pray asr", «هو انا صليت العصر».
    let prayed = [&["did", "i", "pray"][..], &["have", "i", "prayed"]].iter().any(|p| w.len() > 3 && w.iter().zip(p.iter()).all(|(a, b)| a == b));
    let rest: &[String] = if prayed {
        &w[3..]
    } else {
        let skip = w.iter().take_while(|w| any(w, &["هو", "هل", "انا"])).count();
        match w.get(skip) {
            Some(v) if v == "صليت" => &w[skip + 1..],
            _ => &[],
        }
    };
    if let Some((i, more)) = rest.first().and_then(|r| prayer(r)).map(|i| (i, &rest[1..])) {
        if more.iter().all(|m| any(m, &["yet", "prayer", "ولا", "لا", "لسه"])) {
            return Some(Ask::Did(i));
        }
    }
    if is(&["check my pulse", "check pulse", "check the pulse", "check my pulse app", "check the pulse app", "check pulse app", "check my planner", "check the planner", "check my plan", "whats in my planner", "whats on my planner", "بص على بلس", "بص على البلانر", "شوف البلانر", "شوف بلس", "شوف الجدول بتاعي"]) {
        return Some(Ask::Check);
    }
    let on_day = Ask::Day(i64::from(tomorrow));
    if day_named && is(&["what do i have", "whats on", "what is on", "what am i studying", "what do i study", "what do i have to study", "whats the plan", "عندي ايه", "ايه اللي عندي", "هذاكر ايه", "ورايا ايه"]) || is(&["whats my plan", "what is my plan", "ايه الخطه"]) {
        return Some(on_day);
    }
    if is(&["whats next", "what is next", "what do i have next", "whats up next", "what should i study now", "ايه اللي بعده", "ايه اللي جاي", "ايه بعد كده"]) {
        return Some(Ask::Next);
    }
    if is(&["what are my tasks", "what tasks do i have", "my tasks", "show my tasks", "what tasks are left", "ايه المهام", "ايه التاسكات", "عندي مهام ايه", "ايه التاسكات اللي عندي"]) {
        return Some(Ask::Tasks);
    }
    // All of them: only those that are near. The planner also has courses that end in the summer.
    if is(&["when are my exams", "what exams do i have", "which exams do i have", "what are my exams", "my exams", "how many days to my exams", "how many days until my exams", "امتحاناتي امتي", "الامتحانات امتي", "عندي امتحانات ايه", "ايه الامتحانات اللي عندي"]) {
        return Some(Ask::Days(near(d))).filter(|_| !near(d).is_empty());
    }
    if is(&["how much is left to study", "how much do i have left to study", "what is left to study", "whats left to study", "فاضلي قد ايه مذاكره", "فاضل قد ايه مذاكره", "فاضلي ايه اذاكره"]) {
        return Some(Ask::Much(near(d))).filter(|_| !near(d).is_empty());
    }
    let after = |list: &[&str]| {
        list.iter().find_map(|p| {
            let p = words(p);
            (w.len() > p.len() && w[..p.len()] == p[..]).then(|| w[p.len()..].to_vec())
        })
    };
    let only = |rest: Vec<String>| {
        let (hit, other) = subjects(&rest, d);
        (!hit.is_empty() && other.iter().all(|o| any(o, &["exam", "my", "the", "left", "امتحان", "ماده", "امتي"]))).then_some(hit)
    };
    if let Some(v) = after(&["how many days to", "how many days until", "how many days till", "how many days for", "how many days before", "how long until", "when is my", "when is the", "فاضل كام يوم على", "كام يوم على", "امتحان"]).and_then(only) {
        return Some(Ask::Days(v));
    }
    if let Some(v) = after(&["how much is left in", "how much is left of", "how much do i have left in", "how much is left for", "what is left in", "whats left in", "فاضل ايه في", "فاضل قد ايه في", "فاضلي ايه في"]).and_then(only) {
        return Some(Ask::Much(v));
    }
    None
}

/// "Tick video 1 and video 2 microbiology", «علم على العصر», "I prayed asr".
fn ticking(w: &[String], d: &Data) -> Option<Ask> {
    let starts = |p: &str| {
        let p = words(p);
        (w.len() > p.len() && w[..p.len()] == p[..]).then_some(p.len())
    };
    let off = ["untick", "uncheck", "un tick", "شيل العلامه من", "شيل العلامه عن", "الغي علامه"].iter().find_map(|p| starts(p));
    let on = ["tick off", "tick", "check off", "mark", "علم على", "علملي على", "صح على"].iter().find_map(|p| starts(p));
    let (on, from) = match (off, on) {
        (Some(n), _) => (false, n),
        (None, Some(n)) => (true, n),
        _ => {
            let n = starts("i prayed").or_else(|| starts("i have prayed")).or_else(|| starts("ive prayed"))?;
            return w[n..].iter().all(|w| prayer(w).is_some() || any(w, &["and", "today"])).then(|| Ask::Tick { on: true, words: w[n..].to_vec() });
        }
    };
    let rest: Vec<String> = w[from..].to_vec();
    // Only what has something to do with the planner: "mark my words" goes on.
    let known = |r: &String| prayer(r).is_some() || kind(r).is_some() || d.tasks.iter().any(|t| r.len() > 2 && !any(r, &["the", "and", "for", "you"]) && words(&t.title).contains(r));
    (rest.iter().any(known) || !subjects(&rest, d).0.is_empty()).then_some(Ask::Tick { on, words: rest })
}

fn clock(t: &str) -> u16 {
    t.split_once(':').and_then(|(h, m)| Some(h.parse::<u16>().ok()? * 60 + m.parse::<u16>().ok()?)).unwrap_or(0)
}
fn and(list: &[String], arabic: bool) -> String {
    match list {
        [] => String::new(),
        [one] => one.clone(),
        [head @ .., last] if arabic => format!("{} و{last}", head.join("، ")),
        [head @ .., last] => format!("{} and {last}", head.join(", ")),
    }
}
fn prayer_name(i: usize, arabic: bool) -> String {
    if arabic { PRAYER_AR[i] } else { PRAYER_EN[i] }.into()
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum State {
    Done,
    Missed,
    Open,
    Later,
}
/// Where each prayer stands. Before the dawn prayer the day is still yesterday: its last prayer runs.
/// "Missed" only once the time of the next one has come.
fn prayers(d: &Data, now: i64) -> (Date, [State; 5]) {
    let m = minutes(now) as u16;
    let at = PRAYERS.map(|p| d.prayers.times.get(p).map_or(0, |t| clock(t)));
    let night = m < at[0];
    // What was read before midnight calls yesterday "that day".
    let old = d.prayers.day == Date::of(now).add(-1).key();
    let done: &[String] = match (night, old) {
        (true, false) => &d.prayers.before,
        (false, true) => &[],
        _ => &d.prayers.done,
    };
    let mut out = [State::Done; 5];
    for (i, o) in out.iter_mut().enumerate() {
        *o = if done.iter().any(|x| x == PRAYERS[i]) {
            State::Done
        } else if night {
            if i == 4 {
                State::Open
            } else {
                State::Missed
            }
        } else if i < 4 && m >= at[i + 1] {
            State::Missed
        } else if m >= at[i] {
            State::Open
        } else {
            State::Later
        };
    }
    (Date::of(now).add(-i64::from(night)), out)
}
fn of(states: &[State; 5], s: State, arabic: bool) -> Vec<String> {
    (0..5).filter(|&i| states[i] == s).map(|i| prayer_name(i, arabic)).collect()
}
fn missed(states: &[State; 5], ar: bool) -> String {
    let (gone, open) = (of(states, State::Missed, ar), of(states, State::Open, ar));
    let mut out = match (gone.is_empty(), ar) {
        (true, false) => "You haven't missed any prayer.".to_string(),
        (true, true) => "مفيش صلاة فاتت.".into(),
        (false, false) => format!("You missed {}.", and(&gone, false)),
        (false, true) => format!("فاتك {}.", and(&gone, true)),
    };
    for o in open {
        out += &if ar { format!(" وقت {o} لسه موجود.") } else { format!(" {o} is still open.") };
    }
    out
}

const MONTHS: [&str; 12] = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];
const MONTHS_AR: [&str; 12] = ["يناير", "فبراير", "مارس", "أبريل", "مايو", "يونيو", "يوليو", "أغسطس", "سبتمبر", "أكتوبر", "نوفمبر", "ديسمبر"];

fn block_name(b: &Block) -> String {
    match (b.name.is_empty(), b.title.is_empty()) {
        (false, false) => format!("{}, {}", b.name, b.title),
        (false, true) => b.name.clone(),
        _ => b.title.clone(),
    }
}
fn listed(b: &Block, ar: bool) -> String {
    let done = match (b.done, ar) {
        (false, _) => "",
        (true, false) => " (done)",
        (true, true) => " (خلصت)",
    };
    format!("{} {} {}{done}", block_name(b), if ar { "الساعة" } else { "at" }, b.start)
}
fn one_day(d: &Data, day: Date, ar: bool, ahead: bool) -> String {
    let key = day.key();
    let blocks: Vec<String> = d.blocks.iter().filter(|b| b.date == key).map(|b| listed(b, ar)).collect();
    let tasks: Vec<String> = d.tasks.iter().filter(|t| t.date == key && !t.done).map(|t| t.title.clone()).collect();
    let name = match (ahead, ar) {
        (false, false) => "Today",
        (false, true) => "النهارده",
        (true, false) => "Tomorrow",
        (true, true) => "بكرة",
    };
    let mut out = match (blocks.is_empty(), ar) {
        (true, false) => format!("No study blocks {}.", name.to_lowercase()),
        (true, true) => format!("مفيش مذاكرة {name}."),
        (false, _) => format!("{name}: {}.", blocks.join("; ")),
    };
    if !tasks.is_empty() {
        out += &if ar { format!(" المهام: {}.", and(&tasks, true)) } else { format!(" Tasks: {}.", and(&tasks, false)) };
    }
    out
}
/// The blocks of one day, as the line in the pill takes them.
pub fn day_blocks(d: &Data, today: Date) -> Vec<day::Block> {
    let key = today.key();
    d.blocks.iter().filter(|b| b.date == key).map(|b| day::Block { start: clock(&b.start), end: clock(&b.end), done: b.done, title: block_name(b) }).collect()
}
fn next(d: &Data, now: i64, ar: bool) -> String {
    let today = today(now);
    let blocks = day_blocks(d, today);
    match day::now(&blocks, minute(now)) {
        Some(day::Now::Running(b, left)) if ar => format!("دلوقتي {}، فاضل {} دقيقة.", b.title, left),
        Some(day::Now::Running(b, left)) => format!("Now: {}, {} left.", b.title, day::for_how_long(left)),
        Some(day::Now::Next(b, _)) if ar => format!("الجاي {} الساعة {:02}:{:02}.", b.title, b.start / 60, b.start % 60),
        Some(day::Now::Next(b, _)) => format!("Next is {} at {:02}:{:02}.", b.title, b.start / 60, b.start % 60),
        None => match d.blocks.iter().find(|b| b.date > today.key() && !b.done) {
            Some(b) if ar => format!("مفيش حاجة تانية النهارده. الجاي {} يوم {}.", block_name(b), said_date(&b.date, true)),
            Some(b) => format!("Nothing else today. Next is {} on {}.", block_name(b), said_date(&b.date, false)),
            None if ar => "مفيش حاجة تانية في الخطة.".into(),
            None => "Nothing else is planned.".into(),
        },
    }
}
fn said_date(key: &str, ar: bool) -> String {
    Date::parse(key).map_or_else(|| key.into(), |d| format!("{} {}", d.d, if ar { MONTHS_AR } else { MONTHS }[usize::from(d.m.clamp(1, 12)) - 1]))
}
fn until(e: &Exam, today: Date, ar: bool) -> String {
    let n = Date::parse(&e.date).map_or(0, |d| d.days() - today.days());
    let at = match (e.time.is_empty(), ar) {
        (true, _) => String::new(),
        (_, false) => format!(" at {}", e.time),
        (_, true) => format!(" الساعة {}", e.time),
    };
    match (n, ar) {
        (0, false) => format!("The {} exam is today{at}.", e.name),
        (0, true) => format!("امتحان {} النهارده{at}.", e.name),
        (1, false) => format!("The {} exam is tomorrow{at}.", e.name),
        (1, true) => format!("امتحان {} بكرة{at}.", e.name),
        (_, false) => format!("{n} days to {}: {}.", e.name, said_date(&e.date, false)),
        (_, true) => format!("فاضل {n} يوم على {}: {}.", e.name, said_date(&e.date, true)),
    }
}
fn left(e: &Exam, ar: bool) -> String {
    let count = |c: char| e.parts.iter().filter(|p| p.starts_with(c) && !e.over.contains(p)).count();
    let (l, t) = (count('L'), count('T'));
    let s = |n: usize| if n == 1 { "" } else { "s" };
    match (l, t, ar) {
        // Nothing is written down for this subject: that is not the same as finished.
        (0, 0, false) if e.parts.is_empty() => format!("{}: no lectures in the planner.", e.name),
        (0, 0, true) if e.parts.is_empty() => format!("{}: مفيش محاضرات مكتوبة في الخطة.", e.name),
        (0, 0, false) => format!("{}: all done.", e.name),
        (0, 0, true) => format!("{}: كله خلص.", e.name),
        (_, _, false) => format!("{}: {l} lecture{} and {t} tutorial{} left.", e.name, s(l), s(t)),
        (_, _, true) => format!("{}: فاضل {l} محاضرة و{t} سكشن.", e.name),
    }
}

fn untimed(ar: bool) -> &'static str {
    if ar { "مفيش مواعيد صلاة جاية من البلانر." } else { "Your planner gave me no prayer times." }
}
/// What he hears back, in the language of the question. `d` is what the helper said today.
pub fn answer(ask: &Ask, d: &Data, now: i64, said: &str) -> String {
    let ar = in_arabic(said);
    let today = today(now);
    if d.day != today.key() {
        return if ar { "لسه مجبتش خطة النهارده." } else { "I don't have today's plan yet." }.into();
    }
    if !d.timed() && matches!(ask, Ask::Missed | Ask::Did(_) | Ask::Left) {
        return untimed(ar).into();
    }
    let (_, states) = prayers(d, now);
    let each = |v: &[usize], f: &dyn Fn(&Exam) -> String| v.iter().filter_map(|&i| d.exams.get(i)).map(f).collect::<Vec<_>>().join(" ");
    match ask {
        Ask::Missed => missed(&states, ar),
        Ask::Did(i) => {
            let name = prayer_name(*i, ar);
            let at = d.prayers.times.get(PRAYERS[*i]).cloned().unwrap_or_default();
            match (states[*i], ar) {
                (State::Done, false) => format!("Yes, {name} is ticked."),
                (State::Done, true) => format!("أيوه، {name} متعلم عليها."),
                (State::Missed, false) => format!("No, you missed {name}."),
                (State::Missed, true) => format!("لأ، {name} فاتت."),
                (State::Open, false) => format!("Not yet. {name} is still open."),
                (State::Open, true) => format!("لسه. وقت {name} موجود."),
                (State::Later, false) => format!("Not yet. {name} is at {at}."),
                (State::Later, true) => format!("لسه. {name} الساعة {at}."),
            }
        }
        Ask::Left => {
            let rest: Vec<String> = (0..5).filter(|&i| matches!(states[i], State::Open | State::Later)).map(|i| prayer_name(i, ar)).collect();
            let gone = of(&states, State::Missed, ar);
            let mut out = match (rest.is_empty(), ar) {
                (true, false) => "No prayers left today.".to_string(),
                (true, true) => "مفيش صلوات فاضلة.".into(),
                (false, false) => format!("Left: {}.", and(&rest, false)),
                (false, true) => format!("فاضل {}.", and(&rest, true)),
            };
            if !gone.is_empty() {
                out += &if ar { format!(" وفاتك {}.", and(&gone, true)) } else { format!(" You missed {}.", and(&gone, false)) };
            }
            out
        }
        Ask::Check if !d.timed() => format!("{} {}", next(d, now, ar), one_day(d, today, ar, false)),
        Ask::Check => format!("{} {} {}", missed(&states, ar), next(d, now, ar), one_day(d, today, ar, false)),
        Ask::Day(n) => one_day(d, today.add(*n), ar, *n > 0),
        Ask::Next => next(d, now, ar),
        Ask::Days(v) => each(v, &|e| until(e, today, ar)),
        Ask::Much(v) => each(v, &|e| left(e, ar)),
        Ask::Tasks => {
            let key = today.key();
            let open: Vec<String> = d.tasks.iter().filter(|t| t.date == key && !t.done).map(|t| t.title.clone()).collect();
            match (open.is_empty(), ar) {
                (true, false) => "No tasks left today.".into(),
                (true, true) => "مفيش مهام فاضلة النهارده.".into(),
                (false, false) => format!("Your tasks: {}.", and(&open, false)),
                (false, true) => format!("المهام: {}.", and(&open, true)),
            }
        }
        Ask::Tick { on, words } => match resolve(*on, words, d, now, ar) {
            Ok((_, names)) => {
                let names = and(&names, ar);
                match (on, ar) {
                    (true, false) => format!("Tick {names}"),
                    (true, true) => format!("علّم على {names}"),
                    (false, false) => format!("Untick {names}"),
                    (false, true) => format!("شيل العلامة من {names}"),
                }
            }
            Err(why) => why,
        },
    }
}
/// What is said once it is written down.
pub fn done(on: bool, names: &[String], said: &str) -> String {
    let ar = in_arabic(said);
    let names = and(names, ar);
    match (on, ar) {
        (true, false) => format!("Ticked {names}."),
        (true, true) => format!("علّمت على {names}."),
        (false, false) => format!("Unticked {names}."),
        (false, true) => format!("شلت العلامة من {names}."),
    }
}

/// The changes for Pulse, and what they are called.
pub type Changes = (Vec<Value>, Vec<String>);

/// What exactly is meant. More than one fit, or none: a sentence that says so, and nothing is ticked at all.
pub fn resolve(on: bool, said: &[String], d: &Data, now: i64, ar: bool) -> Result<Changes, String> {
    let nothing = || if ar { "مش لاقي ده في الخطة، ومتعلمش على حاجة." } else { "I couldn't find that in your planner, so nothing was ticked." }.to_string();
    let which = |v: Vec<String>| if ar { format!("أنهي واحدة: {}؟ متعلمش على حاجة.", v.join("، ")) } else { format!("Which one: {}? Nothing was ticked.", v.join(" or ")) };
    let rest: Vec<String> = said.iter().filter(|w| !any(w, &["the", "my", "as", "done", "for", "in", "of", "and", "on", "prayer", "prayers", "to", "planner", "pulse", "today", "صلاه", "بتاع", "بتاعت", "في", "و", "النهارده"])).cloned().collect();
    let mut out: Changes = (vec![], vec![]);
    if rest.is_empty() {
        return Err(nothing());
    }
    let today = today(now);
    if rest.iter().all(|w| prayer(w).is_some()) {
        if !d.timed() {
            return Err(format!("{} {}", untimed(ar), if ar { "متعلمش على حاجة." } else { "Nothing was ticked." }));
        }
        let (day, states) = prayers(d, now);
        for i in rest.iter().filter_map(|w| prayer(w)) {
            if on && states[i] == State::Later {
                let n = prayer_name(i, ar);
                return Err(if ar { format!("وقت {n} لسه مجاش.") } else { format!("{n} isn't due yet, so nothing was ticked.") });
            }
            out.0.push(json!({"kind": "prayer", "id": PRAYERS[i], "date": day.key(), "on": on}));
            out.1.push(prayer_name(i, ar));
        }
        return Ok(out);
    }
    let (hit, rest) = subjects(&rest, d);
    let ours = |b: &&Block| !b.exam && (hit.is_empty() || hit.iter().any(|&i| d.exams[i].subject == b.subject));
    // "video 1 and video 2", "lecture 3 and 4".
    let (mut items, mut other, mut of_kind): (Vec<(&str, u32)>, Vec<String>, Option<&str>) = (vec![], vec![], None);
    for w in &rest {
        if let Some(k) = kind(w) {
            of_kind = Some(k);
        } else if let (Some(k), Ok(n)) = (of_kind, w.parse::<u32>()) {
            items.push((k, n));
        } else if w != "teach" {
            other.push(w.clone());
        }
    }
    if !items.is_empty() && other.is_empty() {
        for (k, n) in items {
            let titled = |b: &&Block| {
                let mut at = None;
                words(&b.title).iter().any(|w| match kind(w) {
                    Some(k) => {
                        at = Some(k);
                        false
                    }
                    None => at == Some(k) && w.parse() == Ok(n),
                })
            };
            let part = match k {
                "lecture" => Some(format!("L{n}")),
                "tutorial" => Some(format!("T{n}")),
                _ => None,
            };
            // With no subject named, every subject that has such a part counts, whether or not a block is named after it.
            if let (true, Some(p)) = (hit.is_empty(), &part) {
                let own: Vec<&Exam> = d.exams.iter().filter(|e| e.parts.contains(p) && e.over.contains(p) != on).collect();
                match own[..] {
                    [e] => {
                        out.0.push(json!({"kind": "lecture", "subject": e.subject, "part": p, "on": on}));
                        out.1.push(format!("{} {k} {n}", e.name));
                        continue;
                    }
                    [] => return Err(nothing()),
                    _ => return Err(which(own.iter().map(|e| e.name.clone()).collect())),
                }
            }
            let found: Vec<&Block> = d.blocks.iter().filter(ours).filter(titled).collect();
            let mut who: Vec<&str> = found.iter().map(|b| b.subject.as_str()).collect();
            if who.is_empty() {
                who = hit.iter().map(|&i| d.exams[i].subject.as_str()).collect();
            }
            who.sort_unstable();
            who.dedup();
            let name = |s: &str| d.exams.iter().find(|e| e.subject == s).map_or_else(|| s.to_string(), |e| e.name.clone());
            if who.len() > 1 {
                return Err(which(who.iter().map(|s| name(s)).collect()));
            }
            // A lecture or a tutorial is ticked by itself: its block may hold more than that one.
            let exact = part.and_then(|p| who.first().and_then(|s| d.exams.iter().find(|e| e.subject == *s && e.parts.contains(&p))).map(|e| (e, p)));
            if let Some((e, p)) = exact {
                out.0.push(json!({"kind": "lecture", "subject": e.subject, "part": p, "on": on}));
                out.1.push(format!("{} {k} {n}", e.name));
                continue;
            }
            match found[..] {
                [b] => {
                    out.0.push(json!({"kind": "block", "id": b.id, "on": on}));
                    out.1.push(format!("{} {k} {n}", b.name));
                }
                [] => return Err(nothing()),
                _ => return Err(which(found.iter().map(|b| format!("{} {}", b.title, said_date(&b.date, ar))).collect())),
            }
        }
        return Ok(out);
    }
    let key = today.key();
    if hit.is_empty() {
        let found: Vec<&Task> = d.tasks.iter().filter(|t| t.date == key && { let title = words(&t.title); rest.iter().all(|w| title.iter().any(|t| fits(w, t))) }).collect();
        return match found[..] {
            [t] => Ok((vec![json!({"kind": "task", "id": t.id, "date": t.date, "on": on})], vec![t.title.clone()])),
            [] => Err(nothing()),
            _ => Err(which(found.iter().map(|t| t.title.clone()).collect())),
        };
    }
    if rest.is_empty() {
        let found: Vec<&Block> = d.blocks.iter().filter(ours).filter(|b| b.date == key && b.done != on).collect();
        return match found[..] {
            [b] => Ok((vec![json!({"kind": "block", "id": b.id, "on": on})], vec![block_name(b)])),
            [] => Err(nothing()),
            _ => Err(which(found.iter().map(|b| format!("{} {}", b.title, b.start)).collect())),
        };
    }
    Err(nothing())
}

/// Whether a sentence that is not one of ours is clearly about his plan: only then do the facts go along to the helper.
pub fn about(text: &str, d: &Data) -> bool {
    let w = words(text);
    let topic = [
        "pulse", "planner", "prayer", "prayers", "pray", "prayed", "salah", "study", "studying", "exam", "exams", "lecture", "lectures", "tutorial", "tutorials", "revise", "revision", "timetable", "schedule", "tasks", //
        "task", "البلانر", "بلس", "مهمه", "مذاكره", "اذاكر", "هذاكر", "امتحان", "امتحانات", "محاضره", "محاضرات", "سكشن", "صلاه", "صلوات", "صليت", "جدولي", "بلانر", "المهام",
    ];
    // «عشا» is dinner far more often than the prayer, so alone it is not enough.
    let praying = w.iter().any(|w| ["صلا", "الصلا", "صلي", "اصلي"].iter().any(|p| w.starts_with(&plain(p))));
    let a_prayer = |w: &String| prayer(w).is_some_and(|i| i != 4 || w.is_ascii() || praying);
    // One word of a subject's name is an everyday word ("science", "computer"): only the whole name, in its order, counts.
    let named = |e: &Exam| {
        let name = words(&e.name);
        !name.is_empty() && w.windows(name.len()).any(|s| s.iter().zip(&name).all(|(s, n)| fits(s, n)))
    };
    // The whole name of one of his tasks: "move choir to seven".
    let title = |t: &str| {
        let name = words(t);
        name.iter().any(|n| n.chars().count() > 2) && w.windows(name.len()).any(|s| s == name)
    };
    praying || w.iter().any(|w| any(w, &topic) || a_prayer(w)) || d.exams.iter().any(named) || d.tasks.iter().any(|t| title(&t.title)) || d.blocks.iter().any(|b| title(&b.title))
}
/// The short facts that go with such a question. Nothing but what may be told anyway.
pub fn facts(d: &Data, now: i64) -> String {
    let today = today(now);
    if d.day != today.key() {
        return String::new();
    }
    let ask = |a: Ask| answer(&a, d, now, "en");
    // The near exams before the week and the far ones after it: what is too long is cut off at the end.
    let mut out = if d.timed() { vec![ask(Ask::Missed), ask(Ask::Left)] } else { vec![] };
    let near = near(d);
    let exam = |i: usize| format!("{} {}", until(&d.exams[i], today, false), left(&d.exams[i], false));
    out.extend(near.iter().map(|&i| exam(i)));
    out.extend((0..7).map(|n| {
        let day = today.add(n);
        let line = one_day(d, day, false, n > 0);
        if n > 1 {
            line.replace("Tomorrow", &day.key()).replace("tomorrow", &day.key())
        } else {
            line
        }
    }));
    out.extend((0..d.exams.len()).filter(|i| !near.contains(i)).map(exam));
    crate::brain::cut(&out.join(" "), 1800)
}

#[cfg(test)]
mod tests;
