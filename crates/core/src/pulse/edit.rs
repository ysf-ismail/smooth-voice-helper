//! What Claude may have changed in his planner: tasks, study blocks and ticks. Claude only says what is wanted. Which one is
//! meant, whether it can be, and every word that is shown about it come from here and from his own plan.
use super::*;
use crate::brain::{clean, cut};
use crate::reply::{Fields, Read};

/// At most so many changes in one sentence, as Pulse has it.
pub const MOST: usize = 10;
/// More than so many are not done without a yes.
const FEW: usize = 3;
const TITLE: usize = 120;
/// How far ahead something may be put.
const AHEAD: i64 = 366;

/// One change as Claude wrote it. Only its shape has been looked at.
#[derive(Clone, Debug, PartialEq)]
pub enum Wish {
    Task { title: String, date: String, time: Option<String> },
    Block { subject: String, title: String, date: String, start: String, end: String },
    Change { id: String, title: Option<String>, date: Option<String>, start: Option<String>, end: Option<String> },
    Delete(String),
    Tick(String, bool),
    Undo,
}

/// One change, with exactly the fields that belong to it.
pub(crate) fn wish(f: &Fields) -> Read<Wish> {
    let only = |must: &[&str], may: &[&str]| {
        if f.keys().any(|k| k != "do" && !must.contains(&k.as_str()) && !may.contains(&k.as_str())) {
            return Err("an unknown field");
        }
        if must.iter().any(|k| !f.contains_key(*k)) {
            return Err("a field is missing");
        }
        Ok(())
    };
    let text = |k: &str| f.get(k).and_then(Value::as_str).ok_or("a wrong type");
    let title = |k: &str| {
        let t = cut(&clean(text(k)?), TITLE);
        if t.is_empty() { Err("a text that is empty or too long") } else { Ok(t) }
    };
    let date = || {
        let d = text("date")?;
        Date::parse(d).filter(|p| p.key() == d && (2000..2100).contains(&p.y) && (1..=12).contains(&p.m) && (1..=p.month_len()).contains(&p.d)).map(|_| d.to_string()).ok_or("not a day")
    };
    let time = |k: &str| {
        let t = text(k)?;
        let b = t.as_bytes();
        let right = b.len() == 5 && b[2] == b':' && [0, 1, 3, 4].iter().all(|&i| b[i].is_ascii_digit()) && clock(t) < 1440 && b[3] < b'6';
        if right { Ok(t.to_string()) } else { Err("not a time") }
    };
    let id = || {
        let i = text("id")?;
        let plain = !i.is_empty() && i.len() <= 40 && i.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_');
        if plain { Ok(i.to_string()) } else { Err("not an id") }
    };
    let maybe = |k: &str, read: &dyn Fn(&str) -> Read<String>| if f.contains_key(k) { read(k).map(Some) } else { Ok(None) };
    Ok(match text("do")? {
        "add_task" => {
            only(&["title", "date"], &["time"])?;
            // Any time, or none said: both are the same.
            let any = f.get("time").and_then(Value::as_str) == Some("");
            Wish::Task { title: title("title")?, date: date()?, time: if any { None } else { maybe("time", &time)? } }
        }
        "add_block" => {
            only(&["subject", "title", "date", "start", "end"], &[])?;
            Wish::Block { subject: title("subject")?, title: title("title")?, date: date()?, start: time("start")?, end: time("end")? }
        }
        "change" => {
            only(&["id"], &["title", "date", "start", "end", "time"])?;
            if f.contains_key("time") && f.contains_key("start") {
                return Err("two times");
            }
            let start = if f.contains_key("time") { maybe("time", &time)? } else { maybe("start", &time)? };
            let w = Wish::Change { id: id()?, title: maybe("title", &title)?, date: maybe("date", &|_| date())?, start, end: maybe("end", &time)? };
            if matches!(&w, Wish::Change { title: None, date: None, start: None, end: None, .. }) {
                return Err("nothing to change");
            }
            w
        }
        "delete" => {
            only(&["id"], &[])?;
            Wish::Delete(id()?)
        }
        "tick" => {
            only(&["id", "on"], &[])?;
            Wish::Tick(id()?, f.get("on").and_then(Value::as_bool).ok_or("a wrong type")?)
        }
        "undo" => {
            only(&[], &[])?;
            Wish::Undo
        }
        _ => return Err("an unknown word"),
    })
}

/// What goes to Pulse, and what is said of it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Edits {
    /// The changes as Pulse takes them, one JSON list.
    pub changes: String,
    /// "Add Choir tomorrow at 17:15", and once it is written, "Added Choir tomorrow at 17:15".
    pub will: String,
    pub did: String,
    /// Something is lost by it, or it is a lot at once: his yes comes first.
    pub asks: bool,
}

enum Item<'a> {
    Block(&'a Block),
    Task(&'a Task),
}
/// Verbs: what will be done, and what was. English and Arabic.
const ADD: [&str; 4] = ["Add {}", "Added {}", "هضيف {}", "ضفت {}"];
const MOVE: [&str; 4] = ["Move {}", "Moved {}", "هنقل {}", "نقلت {}"];
const NAME: [&str; 4] = ["Rename {}", "Renamed {}", "هغيّر اسم {}", "غيّرت اسم {}"];
const DELETE: [&str; 4] = ["Delete {}", "Deleted {}", "همسح {}", "مسحت {}"];
const TICK: [&str; 4] = ["Tick {}", "Ticked {}", "هعلّم على {}", "علّمت على {}"];
const UNTICK: [&str; 4] = ["Untick {}", "Unticked {}", "هشيل العلامة من {}", "شلت العلامة من {}"];
const UNDO: [&str; 4] = ["Undo the last change in your planner", "Undid the last change in your planner", "هرجّع آخر تغيير في الخطة", "رجّعت آخر تغيير في الخطة"];

const WEEK: [&str; 7] = ["Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday"];
const WEEK_AR: [&str; 7] = ["الاتنين", "التلات", "الأربع", "الخميس", "الجمعة", "السبت", "الحد"];
/// "today", "on Thursday", "on 9 January".
fn on_day(key: &str, today: Date, ar: bool) -> String {
    let Some(d) = Date::parse(key) else { return key.into() };
    match (d.days() - today.days(), ar) {
        (0, false) => "today".into(),
        (0, true) => "النهارده".into(),
        (1, false) => "tomorrow".into(),
        (1, true) => "بكرة".into(),
        (2..=6, false) => format!("on {}", WEEK[d.weekday()]),
        (2..=6, true) => format!("يوم {}", WEEK_AR[d.weekday()]),
        (_, false) => format!("on {}", said_date(key, false)),
        (_, true) => format!("يوم {}", said_date(key, true)),
    }
}
fn at_time(t: &str, ar: bool) -> String {
    match (t.is_empty(), ar) {
        (true, _) => String::new(),
        (_, false) => format!(" at {t}"),
        (_, true) => format!(" الساعة {t}"),
    }
}
fn span(a: &str, b: &str, ar: bool) -> String {
    if ar { format!(" من {a} لـ {b}") } else { format!(", {a} to {b}") }
}
fn hm(m: u16) -> String {
    format!("{:02}:{:02}", m / 60, m % 60)
}

/// The one subject of this name.
fn subject<'a>(said: &str, d: &'a Data) -> Option<&'a Subject> {
    let w = words(said);
    if let Some(s) = d.subjects.iter().find(|s| words(&s.name) == w) {
        return Some(s);
    }
    let score = |s: &Subject| words(&s.name).iter().filter(|n| n.len() > 2 && w.iter().any(|w| fits(w, n))).count();
    let best = d.subjects.iter().map(score).max().filter(|b| *b > 0)?;
    let mut hit = d.subjects.iter().filter(|s| score(s) == best);
    hit.next().filter(|_| hit.next().is_none())
}

/// What becomes of the changes in his plan as it is now. All of them or none; the error is a sentence for him.
pub fn edits(wishes: &[Wish], d: &Data, now: i64, ar: bool) -> Result<Edits, String> {
    let no = |en: &str, arabic: &str| Err::<Edits, String>(if ar { format!("{arabic} ومغيرتش حاجة.") } else { format!("{en}, so nothing was changed.") });
    let day = today(now);
    if wishes.contains(&Wish::Undo) {
        if wishes.len() > 1 {
            return no("Undo goes on its own", "الرجوع بيتعمل لوحده،");
        }
        let v = usize::from(ar) * 2;
        return Ok(Edits { changes: r#"[{"kind":"undo"}]"#.into(), will: UNDO[v].into(), did: UNDO[v + 1].into(), asks: false });
    }
    if d.day != day.key() {
        return no("I don't have today's plan yet", "لسه مجبتش خطة النهارده،");
    }
    if wishes.is_empty() || wishes.len() > MOST {
        return no("That's too much at once", "ده كتير مرة واحدة،");
    }
    // Each is worked out from the plan as it is, so a second change of the same thing would be told wrongly.
    let ids: Vec<&str> = wishes.iter().filter_map(|w| match w { Wish::Change { id, .. } | Wish::Delete(id) | Wish::Tick(id, _) => Some(id.as_str()), _ => None }).collect();
    if ids.iter().enumerate().any(|(i, id)| ids[..i].contains(id)) {
        return no("That is two changes to the same thing", "دول تغييرين لنفس الحاجة،");
    }
    let over = |key: &str| Date::parse(key).is_none_or(|k| !(0..=AHEAD).contains(&(k.days() - day.days())));
    let (mut changes, mut will, mut did, mut asks) = (vec![], vec![], vec![], wishes.len() > FEW);
    let mut tell = |verb: [&str; 4], what: String| {
        let v = usize::from(ar) * 2;
        will.push(verb[v].replacen("{}", &what, 1));
        did.push(verb[v + 1].replacen("{}", &what, 1));
    };
    let every = |t: &Task| match (t.repeats, ar) {
        (false, _) => "",
        (true, false) => ", every time it comes",
        (true, true) => " في كل مرة",
    };
    for w in wishes {
        let item = match w {
            Wish::Change { id, .. } | Wish::Delete(id) | Wish::Tick(id, _) => {
                let task = || d.tasks.iter().find(|t| t.id == *id && t.date == d.day).or_else(|| d.tasks.iter().find(|t| t.id == *id)).map(Item::Task);
                match d.blocks.iter().find(|b| b.id == *id).map(Item::Block).or_else(task) {
                    Some(Item::Block(b)) if b.exam => return no("Exams are only changed in Pulse itself", "الامتحانات بتتغير من Pulse نفسه،"),
                    Some(i) => Some(i),
                    None => return no("I couldn't find that in the next seven days of your planner", "مش لاقي ده في خطة السبع أيام الجاية،"),
                }
            }
            _ => None,
        };
        match (w, item) {
            (Wish::Task { title, date, time }, _) => {
                if over(date) {
                    return no("That day is over or too far away", "اليوم ده فات أو بعيد أوي،");
                }
                let time = time.clone().unwrap_or_default();
                changes.push(json!({"kind": "task_add", "title": title, "date": date, "time": time}));
                tell(ADD, format!("{title} {}{}", on_day(date, day, ar), at_time(&time, ar)));
            }
            (Wish::Block { subject: s, title, date, start, end }, _) => {
                let Some(s) = subject(s, d) else {
                    return no("I don't know which subject that is", "مش عارف دي أنهي مادة،");
                };
                if over(date) {
                    return no("That day is over or too far away", "اليوم ده فات أو بعيد أوي،");
                }
                if clock(end) <= clock(start) {
                    return no("It would end before it starts", "كده هتخلص قبل ما تبدأ،");
                }
                changes.push(json!({"kind": "block_add", "subject": s.id, "title": title, "date": date, "start": start, "end": end}));
                tell(ADD, format!("{}, {title} {}{}", s.name, on_day(date, day, ar), span(start, end, ar)));
            }
            (Wish::Change { id, title, date, start, end }, Some(item)) => {
                let (old_title, old_date, old_start, old_end, name, block) = match &item {
                    Item::Block(b) => (&b.title, &b.date, b.start.as_str(), b.end.as_str(), block_name(b), true),
                    Item::Task(t) => (&t.title, &t.date, t.time.as_str(), "", t.title.clone(), false),
                };
                if end.is_some() && !block {
                    return no("A task has no end", "المهمة ملهاش وقت نهاية،");
                }
                // A block that is only given a new start stays as long as it was.
                let end = match (start, end, block) {
                    (Some(s), None, true) => {
                        let until = clock(s) + clock(old_end).saturating_sub(clock(old_start));
                        if until >= 1440 {
                            return no("It would run past midnight", "كده هتعدي نص الليل،");
                        }
                        Some(hm(until))
                    }
                    _ => end.clone(),
                };
                let mut c = json!({"kind": if block { "block_edit" } else { "task_edit" }, "id": id});
                let title = title.as_ref().filter(|t| *t != old_title);
                let date = date.as_ref().filter(|x| *x != old_date);
                if date.is_some_and(|x| over(x)) {
                    return no("That day is over or too far away", "اليوم ده فات أو بعيد أوي،");
                }
                let start = start.as_deref().filter(|s| *s != old_start);
                let end = end.as_deref().filter(|e| *e != old_end);
                let (from, to) = (start.unwrap_or(old_start), end.unwrap_or(old_end));
                if block && clock(to) <= clock(from) {
                    return no("It would end before it starts", "كده هتخلص قبل ما تبدأ،");
                }
                for (k, v) in [("title", title.map(String::as_str)), ("date", date.map(String::as_str)), (if block { "start" } else { "time" }, start), ("end", end)] {
                    if let Some(v) = v {
                        c[k] = v.into();
                    }
                }
                if title.is_none() && date.is_none() && start.is_none() && end.is_none() {
                    return no("It's like that already", "هي كده أصلاً،");
                }
                if let Item::Task(t) = &item {
                    // Its date is only where it begins: the days it comes on would stay as they are.
                    if t.repeats && date.is_some() {
                        return no("The days of a task that repeats are only changed in Pulse itself", "أيام المهمة اللي بتتكرر بتتغير من Pulse نفسه،");
                    }
                    asks |= t.repeats;
                }
                let more = if let Item::Task(t) = &item { every(t) } else { "" };
                if let Some(t) = title {
                    tell(NAME, format!("{name} {} {t}{more}", if ar { "لـ" } else { "to" }));
                }
                if date.is_some() || start.is_some() || end.is_some() {
                    let when = on_day(date.unwrap_or(old_date), day, ar) + &if block { span(from, to, ar) } else { at_time(from, ar) };
                    tell(MOVE, format!("{name}: {when}{more}"));
                }
                changes.push(c);
            }
            (Wish::Delete(id), Some(item)) => {
                asks = true;
                let (kind, what) = match &item {
                    Item::Block(b) => ("block_delete", format!("{} {}{}", block_name(b), on_day(&b.date, day, ar), span(&b.start, &b.end, ar))),
                    Item::Task(t) => ("task_delete", format!("{} {}{}{}", t.title, on_day(&t.date, day, ar), at_time(&t.time, ar), every(t))),
                };
                changes.push(json!({"kind": kind, "id": id}));
                tell(DELETE, what);
            }
            (Wish::Tick(id, on), Some(item)) => {
                let (c, name, date) = match &item {
                    Item::Block(b) => (json!({"kind": "block", "id": id, "on": on}), block_name(b), &b.date),
                    Item::Task(t) => (json!({"kind": "task", "id": id, "date": t.date, "on": on}), t.title.clone(), &t.date),
                };
                let name = if *date == d.day { name } else { format!("{name} {}", on_day(date, day, ar)) };
                changes.push(c);
                tell(if *on { TICK } else { UNTICK }, name);
            }
            _ => return no("I couldn't make sense of that", "مش فاهم ده،"),
        }
    }
    let join = |v: Vec<String>| v.join(if ar { "، " } else { "; " });
    Ok(Edits { changes: Value::Array(changes).to_string(), will: join(will), did: join(did), asks })
}

/// What is said behind a change when Pulse found that something else is at the same time. `over`: its own sentences.
pub fn clash(over: &[&str], ar: bool) -> String {
    match (over, ar) {
        ([], _) => String::new(),
        (_, true) => " خد بالك، فيه حاجة تانية في نفس الوقت.".into(),
        ([one, ..], false) => format!(" Careful: {}.", one.replace('"', "").trim_end_matches('.')),
    }
}

/// Whether all of this sentence takes the last change back. `just`: something was changed a moment ago, and then "undo that"
/// is about it; otherwise the planner has to be named.
pub fn undoes(said: &str, just: bool) -> bool {
    const PLAN: &[&str] = &["planner", "pulse", "plan", "البلانر", "بلس", "الخطه", "خطه"];
    const REST: &[&str] = &["hey", "claude", "please", "the", "that", "it", "my", "in", "last", "change", "back", "take", "put", "undo", "كلود", "يا", "اخر", "تغيير", "ده", "دي", "في", "رجع", "رجعها", "رجعه", "تاني", "الغي"];
    let w = words(said);
    let has = |l: &[&str]| w.iter().any(|w| any(w, l));
    let verb = has(&["undo", "رجع", "رجعها", "رجعه"]) || w.windows(3).any(|w| (w[0] == "take" || w[0] == "put") && w[2] == "back");
    verb && w.iter().all(|w| any(w, PLAN) || any(w, REST)) && (just || has(PLAN))
}

/// Whether a sentence begins like an order to change the plan, and is long enough to be one. What it is about, `about` says:
/// "move my study block to eight" is for the planner, "add oil to the engine" is not.
pub fn orders(said: &str) -> bool {
    const FRONT: &[&str] = &["please", "can", "could", "you", "would", "hey", "claude", "ok", "okay", "now", "just", "لو", "سمحت", "ممكن", "يا", "كلود", "من", "فضلك"];
    const DO: &[&str] = &[
        "move", "reschedule", "shift", "push", "postpone", "delay", "add", "put", "delete", "remove", "cancel", "change", "swap", //
        "انقل", "انقلي", "حرك", "اجل", "اجلي", "ضيف", "زود", "حط", "احذف", "امسح", "شيل", "الغي", "غير", "عدل", "خلي",
    ];
    let w = words(said);
    let w = &w[w.iter().take_while(|w| any(w, FRONT)).count()..];
    w.len() >= 4 && any(&w[0], DO)
}

/// What stands in the planner for the next seven days, one in each line with its id, for a question that may change it.
pub fn items(d: &Data, now: i64) -> String {
    let day = today(now);
    if d.day != day.key() {
        return String::new();
    }
    let week = |key: &str| Date::parse(key).map_or("", |k| WEEK[k.weekday()]);
    let tidy = |s: &str| cut(&clean(s).replace('|', "/"), 90);
    let mark = |done: bool| if done { " | done" } else { "" };
    let mut v: Vec<(String, String)> = vec![];
    for b in d.blocks.iter().filter(|b| !b.exam) {
        v.push((format!("{} {}", b.date, b.start), format!("{} | block | {} {} {}-{} | {}{}", b.id, week(&b.date), b.date, b.start, b.end, tidy(&block_name(b)), mark(b.done))));
    }
    let mut seen: Vec<&str> = vec![];
    for t in &d.tasks {
        // One that repeats is one thing with one id.
        if seen.contains(&t.id.as_str()) {
            continue;
        }
        seen.push(&t.id);
        let time = if t.time.is_empty() { "any time" } else { &t.time };
        v.push((format!("{} {}", t.date, t.time), format!("{} | task | {} {} {time} | {}{}{}", t.id, week(&t.date), t.date, tidy(&t.title), if t.repeats { " | repeats" } else { "" }, mark(t.done))));
    }
    v.sort();
    let subjects: Vec<String> = d.subjects.iter().map(|s| tidy(&s.name)).collect();
    let mut out = format!("today: {} {}\nsubjects: {}", week(&d.day), d.day, subjects.join(", "));
    for (_, line) in v {
        if out.chars().count() + 1 + line.chars().count() > 4500 {
            break;
        }
        out += "\n";
        out += &line;
    }
    out
}

#[cfg(test)]
mod tests;
