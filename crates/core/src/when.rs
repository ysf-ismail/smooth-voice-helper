//! When something is to happen: "in ten minutes", "tomorrow at 5", «بكرة الساعة خمسة العصر». Seconds of local time, as in
//! `OwnEvent::start`.
//!
//! `whole` reads words that are a time and nothing else. `first` and `last` look for the longest such piece at the front and
//! at the end of a sentence.
use crate::date::{Date, DAY};
use crate::deed::{begins, ends, longest, low, number, same, seconds};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Day {
    Any,
    Today,
    Tomorrow,
    AfterTomorrow,
    /// 0 is Monday, as in `Date::weekday`.
    Week(u8),
}
/// The part of the day that was named: "in the morning", "tonight".
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Part {
    Any,
    Am,
    Pm,
    Night,
    Dawn,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum When {
    /// Seconds from the moment it is carried out.
    In(i64),
    /// `minutes`: as it was said, 0..1440. `exact`: 13 and more, or a part of the day was said and is worked in already.
    At { day: Day, minutes: i64, exact: bool, wake: bool },
    /// A day without a time. A to-do and no reminder.
    On(Day),
    /// Decided: seconds of local time.
    Fixed(i64),
}

const DAYS: &[(Day, &[&str])] = &[
    (Day::Today, &["today", "النهارده", "انهارده", "النهاردا", "انهاردا", "اليوم"]),
    (Day::Tomorrow, &["tomorrow", "tmrw", "بكره", "بكرا", "غدا"]),
    (Day::AfterTomorrow, &["the day after tomorrow", "day after tomorrow", "بعد بكره", "بعد بكرا", "بعد غد"]),
    (Day::Week(0), &["monday", "الاتنين", "الاثنين"]),
    (Day::Week(1), &["tuesday", "التلات", "الثلاثاء", "التلاتاء"]),
    (Day::Week(2), &["wednesday", "الاربع", "الاربعاء"]),
    (Day::Week(3), &["thursday", "الخميس"]),
    (Day::Week(4), &["friday", "الجمعه"]),
    (Day::Week(5), &["saturday", "السبت"]),
    (Day::Week(6), &["sunday", "الحد", "الاحد"]),
];
/// The words for a part of the day.
#[derive(Clone, Copy)]
struct Hours {
    part: Part,
    /// The time that is meant where no hour is said. Minutes; less than nothing: an hour has to be said.
    alone: i64,
    /// "Morning" alone is not enough: "remind me to say good morning". It needs an hour or a day.
    weak: bool,
    today: bool,
}
const fn hours(part: Part, alone: i64) -> Hours {
    Hours { part, alone, weak: false, today: false }
}
const NOON: i64 = 720;
const EVENING: i64 = 1200;
const PARTS: &[(Hours, &[&str])] = &[
    (hours(Part::Am, -1), &["am", "a.m", "ص"]),
    (hours(Part::Pm, -1), &["pm", "p.m", "م"]),
    (hours(Part::Am, 540), &["in the morning", "الصبح", "صباحا", "الصبحيه", "في الصبح"]),
    (Hours { today: true, ..hours(Part::Am, 540) }, &["this morning"]),
    (Hours { weak: true, ..hours(Part::Am, 540) }, &["morning"]),
    (hours(Part::Pm, NOON), &["noon", "at noon", "midday", "الضهر", "الظهر", "في الضهر"]),
    (hours(Part::Pm, 960), &["in the afternoon", "العصر", "بعد الضهر", "بعد الظهر"]),
    (Hours { today: true, ..hours(Part::Pm, 960) }, &["this afternoon"]),
    (Hours { weak: true, ..hours(Part::Pm, 960) }, &["afternoon"]),
    (hours(Part::Pm, EVENING), &["in the evening", "المغرب", "العشاء", "مساء", "المساء"]),
    (Hours { today: true, ..hours(Part::Pm, EVENING) }, &["this evening"]),
    (Hours { weak: true, ..hours(Part::Pm, EVENING) }, &["evening"]),
    (hours(Part::Night, EVENING), &["at night", "بالليل", "باليل", "بليل", "ليلا", "في الليل"]),
    (Hours { today: true, ..hours(Part::Night, EVENING) }, &["tonight", "الليله", "الليله دي"]),
    (Hours { weak: true, ..hours(Part::Night, EVENING) }, &["night"]),
    (hours(Part::Night, 0), &["midnight", "at midnight", "نص الليل", "منتصف الليل"]),
    (hours(Part::Dawn, 300), &["at dawn", "الفجر"]),
    (Hours { weak: true, ..hours(Part::Dawn, 300) }, &["dawn"]),
];

/// An hour that was said.
struct Clock {
    /// Minutes, 0..1440. If it is not `exact`, it may be either half of the day.
    minutes: i64,
    /// Whether the hour is one of 24: 17, 0.
    exact: bool,
    /// Whether it can be nothing else: "at 5", "5:30", «خمسة الا ربع». A number alone may count something.
    sure: bool,
    /// "5pm" is one word.
    part: Option<Hours>,
    words: usize,
}
/// A whole hour, in figures or as one word.
fn hour(w: &str) -> Option<i64> {
    let (h, _) = number(&[w])?;
    (h.fract() == 0.0 && h <= 24.0 && !w.contains('%') && !["a", "an"].contains(&low(w).as_str())).then_some(h as i64)
}
fn clock(w: &[&str]) -> Option<Clock> {
    let at = begins(w, &["at", "at about", "at around", "around", "الساعه", "علي الساعه", "ع الساعه", "في الساعه"]);
    let r = &w[at..];
    // "Half past five", "ten to six"
    let round = || {
        let (m, n) = number(r).map(|(v, n)| (if v < 1.0 { v * 60.0 } else { v }, n))?;
        let (to, past) = (begins(&r[n..], &["to"]), begins(&r[n..], &["past", "after"]));
        let h = hour(r.get(n + 1)?).filter(|h| (1..=12).contains(h))?;
        let fits = [5.0, 10.0, 15.0, 20.0, 25.0].contains(&m) || m == 30.0 && past > 0;
        (fits && to + past == 1).then(|| (h * 60 + if to > 0 { -m as i64 } else { m as i64 }, n + 2))
    };
    if let Some((minutes, n)) = round() {
        return Some(Clock { minutes: twelve(minutes), exact: false, sure: true, part: None, words: at + n });
    }
    let first = low(r.first()?);
    // "5pm", "5:30", "٥م"
    let figures = first.trim_end_matches(|c: char| !c.is_ascii_digit());
    let end = &first[figures.len()..];
    let part = if figures.is_empty() || end.is_empty() { None } else { Some(longest(&[end], PARTS).map(|p| p.0).filter(|p| p.alone < 0)?) };
    let mut c = Clock { minutes: 0, exact: false, sure: at > 0 || part.is_some(), part, words: at + 1 };
    // "5.30" is a time only behind "at".
    if let Some((h, m)) = figures.split_once(':').or_else(|| figures.split_once('.').filter(|_| c.sure)) {
        let (h, m) = (h.parse::<u8>().ok()?, Some(m).filter(|m| m.len() == 2)?.parse::<u8>().ok()?);
        let all = i64::from(h) * 60 + i64::from(m);
        (c.sure, c.exact) = (true, h > 12 || h == 0);
        c.minutes = if c.exact { all } else { twelve(all) };
        return (h < 24 && m < 60).then_some(c);
    }
    let h = hour(if figures.is_empty() { r[0] } else { figures })?;
    let (mut m, mut i) = (0, 1);
    if begins(&r[i..], &["oclock"]) > 0 {
        c.sure = true;
        i += 1;
    }
    // «ونص», «وربع», «و عشرة», «الا ربع», «ونص وخمسة»
    while let Some(x) = r.get(i) {
        let minus = same(x, "الا");
        let glued = x.strip_prefix('و').filter(|y| !y.is_empty());
        if !minus && glued.is_none() && !same(x, "و") {
            break;
        }
        let behind: Vec<&str> = glued.into_iter().chain(r[i + 1..].iter().copied()).collect();
        let Some((v, n)) = number(&behind).filter(|(v, _)| *v > 0.0 && *v < 60.0) else { break };
        let v = if v < 1.0 { (v * 60.0).round() } else { v } as i64;
        m += if minus { -v } else { v };
        i += n + usize::from(glued.is_none());
        i += begins(&r[i..], &["دقيقه", "دقايق"]);
        c.sure = true;
    }
    // "Five thirty"
    if i == 1 && figures.is_empty() && r[0].is_ascii() {
        let more = number(&r[1..]).filter(|(v, _)| r[1].chars().all(|c| c.is_alphabetic() || c == '-') && *v >= 10.0 && *v < 60.0 && v.fract() == 0.0);
        if let Some((v, n)) = more {
            (m, i, c.sure) = (v as i64, 1 + n, true);
        }
    }
    let all = h * 60 + m;
    if !(0..1500).contains(&all) || m >= 60 {
        return None;
    }
    c.exact = h > 12 || h == 0;
    c.minutes = if c.exact { all % 1440 } else { twelve(all) };
    c.words = at + i;
    Some(c)
}
/// Before one o'clock it is twelve and something: a quarter to one is 12:45.
fn twelve(minutes: i64) -> i64 {
    let m = minutes.rem_euclid(720);
    if m < 60 {
        m + 720
    } else {
        m
    }
}

/// The time that these words are, if there is nothing else in them.
pub(crate) fn whole(w: &[&str]) -> Option<When> {
    let long = |n: usize, r: &[&str]| (n > 0).then(|| seconds(r)).flatten().map(When::In);
    let (a, b) = (begins(w, &["in", "after", "بعد", "كمان"]), ends(w, &["from now"]));
    if let Some(t) = long(a, &w[a..]).or_else(|| long(b, &w[..w.len() - b])) {
        return Some(t);
    }
    let (mut day, mut said, mut part) = (None, None::<Clock>, None::<Hours>);
    let mut i = 0;
    while i < w.len() {
        let r = &w[i..];
        let on = begins(r, &["on", "this", "يوم", "في", "في يوم"]);
        i += if let Some((p, n)) = longest(r, PARTS).filter(|_| part.is_none()) {
            part = Some(p);
            n
        } else if let Some((d, n)) = longest(&r[on..], DAYS).filter(|_| day.is_none()) {
            day = Some(d);
            n + on
        } else {
            let c = clock(r).filter(|c| said.is_none() && (c.part.is_none() || part.is_none()))?;
            part = part.or(c.part);
            let n = c.words;
            said = Some(c);
            n
        };
    }
    let today = part.is_some_and(|p| p.today);
    if today && day.is_some_and(|d| d != Day::Today) {
        return None;
    }
    let named = day.or(today.then_some(Day::Today));
    let Some(p) = part else {
        return match said {
            Some(c) => c.sure.then_some(When::At { day: named.unwrap_or(Day::Any), minutes: c.minutes, exact: c.exact, wake: false }),
            None => named.map(When::On),
        };
    };
    let minutes = match said {
        None if p.alone < 0 || p.weak && day.is_none() => return None,
        None => p.alone,
        // "15 am"
        Some(c) if c.exact && c.minutes >= 780 => (p.part != Part::Am && p.part != Part::Dawn).then_some(c.minutes)?,
        Some(c) => {
            let m = c.minutes % 720;
            match p.part {
                Part::Am | Part::Dawn | Part::Any => m,
                // Eleven at noon is before it.
                Part::Pm if p.alone == NOON && m >= 600 => m,
                // Twelve in the evening is midnight.
                Part::Pm if p.alone == EVENING && m < 60 => m,
                Part::Pm => m + 720,
                Part::Night if m >= 300 => m + 720,
                Part::Night => m,
            }
        }
    };
    // The small hours belong to the night of the day before.
    let night = p.part == Part::Night || p.part == Part::Pm && p.alone == EVENING;
    let day = match named.unwrap_or(Day::Any) {
        d if !night || minutes >= 300 => d,
        Day::Any | Day::Today => Day::Any,
        Day::Tomorrow => Day::AfterTomorrow,
        Day::AfterTomorrow => return None,
        Day::Week(d) => Day::Week((d + 1) % 7),
    };
    Some(When::At { day, minutes, exact: true, wake: false })
}
/// No time has more words.
const LONGEST: usize = 10;
/// At the front of these words, and how many of them it took.
pub fn first(w: &[&str]) -> Option<(When, usize)> {
    (1..=w.len().min(LONGEST)).rev().find_map(|n| whole(&w[..n]).map(|t| (t, n)))
}
/// At their end, and how many of them it took.
pub fn last(w: &[&str]) -> Option<(When, usize)> {
    (1..=w.len().min(LONGEST)).rev().find_map(|n| whole(&w[w.len() - n..]).map(|t| (t, n)))
}

/// Whether a time stands at the front of these words or at their end that is not for this: "every day", "on 5 January",
/// "next week", "in three days". For what a reminder is made of: to leave such a thing out would be a wrong promise.
pub(crate) fn too_much(w: &[&str]) -> bool {
    /// What a word has to do with such a time.
    #[derive(Clone, Copy, PartialEq)]
    enum Word {
        /// It is one, in whatever company.
        Always,
        /// It is one beside a day, a unit or a number.
        Repeats,
        /// It is one beside a number.
        Month,
        /// "In three days", «بعد أسبوع»
        Behind,
        Long,
        Short,
        Between,
    }
    use Word::*;
    const WORDS: &[(Word, &[&str])] = &[
        (Always, &["daily", "weekly", "monthly", "everyday", "weekend", "يوميا", "اسبوعيا", "شهريا"]),
        (Repeats, &["every", "each", "next", "كل", "الجاي", "الجايه", "جاي", "القادم", "قبل"]),
        (Month, &["january", "february", "march", "april", "may", "june", "july", "august", "september", "october", "november", "december", "jan", "feb", "aug", "sept", "oct", "nov", "dec"]),
        (Month, &["يناير", "فبراير", "مارس", "ابريل", "مايو", "يونيو", "يونيه", "يوليو", "يوليه", "اغسطس", "سبتمبر", "اكتوبر", "نوفمبر", "ديسمبر", "شهر"]),
        (Behind, &["in", "after", "بعد", "كمان"]),
        (Long, &["day", "days", "week", "weeks", "month", "months", "year", "years", "يوم", "يومين", "ايام", "تيام", "اسبوع", "اسبوعين", "اسابيع", "الاسبوع", "شهرين", "شهور", "الشهر", "سنه", "السنه"]),
        (Short, &["minute", "minutes", "hour", "hours", "morning", "evening", "night", "afternoon", "noon", "pm", "am", "دقيقه", "دقايق", "ساعه", "ساعات", "ساعتين", "ليله", "صبح", "الصبح", "بالليل", "الضهر", "العصر", "المغرب", "الفجر", "جمعه", "سبت", "حد", "اتنين", "تلات", "اربع", "خميس"]),
        (Between, &["at", "on", "of", "the", "and", "this", "الساعه", "في"]),
    ];
    // "5th", "21st", "5/1"
    let date = |w: &str| {
        let w = low(w);
        let end = w.trim_start_matches(|c: char| c.is_ascii_digit());
        end.len() < w.len() && (["st", "nd", "rd", "th"].contains(&end) || end.contains(['/', '-']) && end.chars().all(|c| c.is_ascii_digit() || c == '/' || c == '-'))
    };
    let kind = |w: &str| {
        let other = || if date(w) { Some(Always) } else { (number(&[w]).is_some() || w.contains(':')).then_some(Between) };
        longest(&[w], WORDS).map(|x| x.0).or_else(|| longest(&[w], DAYS).map(|_| Short)).or_else(other)
    };
    let much = |v: Vec<Word>, w: &[&str]| {
        let has = |k: Word| v.contains(&k);
        // «يوم ٥ في الشهر»
        let date = w.windows(2).any(|p| same(p[0], "يوم") && number(&p[1..]).is_some());
        let figures = w.iter().any(|x| number(&[x]).is_some() && !["a", "an"].contains(&low(x).as_str()));
        date || has(Always) || has(Repeats) && (has(Long) || has(Short) || figures) || has(Month) && figures || has(Behind) && has(Long)
    };
    let front: Vec<Word> = w.iter().map_while(|x| kind(x)).collect();
    let end: Vec<Word> = w.iter().rev().map_while(|x| kind(x)).collect();
    let (a, b) = (front.len(), w.len() - end.len());
    much(front, &w[..a]) || much(end, &w[b..])
}

impl Day {
    /// The date it means, seen from today. `Any` is today.
    pub fn date(self, today: Date) -> Date {
        today.add(match self {
            Day::Any | Day::Today => 0,
            Day::Tomorrow => 1,
            Day::AfterTomorrow => 2,
            Day::Week(d) => (i64::from(d) - today.weekday() as i64).rem_euclid(7),
        })
    }
}
impl When {
    /// The moment it means, in seconds of local time. `None`: it is over, or it is a day only.
    pub fn at(self, now: i64) -> Option<i64> {
        const HOUR: i64 = 3600;
        let (day, minutes, exact, wake) = match self {
            When::In(s) => return now.checked_add(s),
            When::Fixed(t) => return (t >= now.saturating_sub(60)).then_some(t),
            When::On(_) => return None,
            When::At { day, minutes, exact, wake } => (day, minutes, exact, wake),
        };
        let today = Date::of(now);
        // Without "in the morning" or "in the evening" it may be either half of the day.
        let hours = if exact { vec![minutes] } else { vec![minutes % 720, minutes % 720 + 720] };
        let on = |d: Date| hours.iter().map(|m| d.at(*m)).filter(|t| *t > now).collect::<Vec<i64>>();
        let awake = if wake { 4 * HOUR..=12 * HOUR } else { 7 * HOUR..=23 * HOUR };
        let late = !(6 * HOUR..22 * HOUR).contains(&now.rem_euclid(DAY));
        // The first of them that is not in the middle of the night, unless it is night now and one comes soon.
        let choose = |v: Vec<i64>, soon: bool| {
            let near = v.first().filter(|t| exact || soon && late && **t - now < 6 * HOUR);
            near.or(v.iter().find(|t| awake.contains(&t.rem_euclid(DAY)))).or(v.first()).copied()
        };
        match day {
            Day::Any => choose([on(today), on(today.add(1)), on(today.add(2))].concat(), true),
            Day::Today => choose(on(today), true),
            // At eleven in the evening "tomorrow at 2" is not three hours from now.
            Day::Tomorrow | Day::AfterTomorrow => choose(on(day.date(today)), false),
            Day::Week(_) => {
                let d = day.date(today);
                choose(on(d), d == today).or_else(|| choose(on(d.add(7)), false))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn at(d: Date, h: i64, m: i64) -> i64 {
        d.at(h * 60 + m)
    }
    #[test]
    fn when_it_will_be() {
        let (sat, sun, mon) = (Date::new(2026, 12, 26), Date::new(2026, 12, 27), Date::new(2026, 12, 28));
        let two = at(sat, 14, 0);
        for (said, now, want) in [
            ("in 10 minutes", two, Some(at(sat, 14, 10))),
            ("at 5", two, Some(at(sat, 17, 0))),
            ("at 9", two, Some(at(sat, 21, 0))),
            ("at 2", two, Some(at(sun, 14, 0))),
            ("at 2", at(sat, 13, 30), Some(at(sat, 14, 0))),
            ("at 2", at(sat, 1, 30), Some(at(sat, 2, 0))),
            ("at 12", at(sat, 22, 0), Some(at(sun, 0, 0))),
            ("at 12", at(sat, 23, 50), Some(at(sun, 0, 0))),
            ("at 8", at(sat, 23, 0), Some(at(sun, 8, 0))),
            ("at 17:30", two, Some(at(sat, 17, 30))),
            ("at 9 am", two, Some(at(sun, 9, 0))),
            ("today at 9 am", two, None),
            ("tomorrow at 5", two, Some(at(sun, 17, 0))),
            ("tomorrow morning", two, Some(at(sun, 9, 0))),
            ("tonight", two, Some(at(sat, 20, 0))),
            ("on Monday at 10", two, Some(at(mon, 10, 0))),
            ("on Saturday at 1", two, Some(at(Date::new(2027, 1, 2), 13, 0))),
            ("wake at 7", two, Some(at(sun, 7, 0))),
            ("wake at 7", at(sat, 2, 0), Some(at(sat, 7, 0))),
            ("بعد ساعتين", two, Some(at(sat, 16, 0))),
            ("الساعة خمسة ونص", two, Some(at(sat, 17, 30))),
            ("بكرة الساعة ٨ الصبح", two, Some(at(sun, 8, 0))),
            ("٢ بالليل", two, Some(at(sun, 2, 0))),
            ("خمسة إلا ربع", two, Some(at(sat, 16, 45))),
            ("بعد بكرة العصر", two, Some(at(mon, 16, 0))),
            // And as it is said just as well.
            ("at half past 5", two, Some(at(sat, 17, 30))),
            ("at a quarter to six", two, Some(at(sat, 17, 45))),
            ("at five thirty", two, Some(at(sat, 17, 30))),
            ("at five o'clock", two, Some(at(sat, 17, 0))),
            ("5:30pm", two, Some(at(sat, 17, 30))),
            ("5 p.m", two, Some(at(sat, 17, 0))),
            ("tonight at 1", two, Some(at(sun, 1, 0))),
            ("tomorrow at 1 at night", two, Some(at(mon, 1, 0))),
            ("tomorrow at 1 am", two, Some(at(sun, 1, 0))),
            ("tonight at 9", at(sat, 22, 0), None),
            ("at noon", two, Some(at(sun, 12, 0))),
            ("at midnight", two, Some(at(sun, 0, 0))),
            ("wake at 3", at(sat, 23, 0), Some(at(sun, 3, 0))),
            ("tomorrow at 2", at(sat, 23, 0), Some(at(sun, 14, 0))),
            ("today at 11:30", two, Some(at(sat, 23, 30))),
            ("الساعة واحدة إلا ربع", two, Some(at(sun, 12, 45))),
            ("الساعة ٥ وعشر دقايق", two, Some(at(sat, 17, 10))),
            ("الساعة خمسة ونص وخمسة", two, Some(at(sat, 17, 35))),
            ("يوم الخميس الساعة ٦ المغرب", two, Some(at(Date::new(2026, 12, 31), 18, 0))),
            ("بكره ١٢ الضهر", two, Some(at(sun, 12, 0))),
            ("٥م", two, Some(at(sat, 17, 0))),
            ("الساعة ١٢ بالليل", two, Some(at(sun, 0, 0))),
        ] {
            let (wake, words) = said.strip_prefix("wake ").map_or((false, said), |s| (true, s));
            let w: Vec<&str> = words.split_whitespace().collect();
            let (mut t, n) = first(&w).unwrap_or_else(|| panic!("{said}"));
            assert_eq!((n, last(&w)), (w.len(), Some((t, n))), "{said}");
            if let When::At { wake: w, .. } = &mut t {
                *w = wake;
            }
            assert_eq!(t.at(now), want, "{said}");
        }
        assert_eq!((When::On(Day::Tomorrow).at(two), When::Fixed(two - 60).at(two), When::Fixed(two - 61).at(two), When::In(i64::MAX).at(two)), (None, Some(two - 60), None, None));
    }
    /// From any moment of a week, what was said comes later than now, and soon.
    #[test]
    fn it_is_never_over_before_it_begins() {
        let from = Date::new(2026, 12, 26).at(0);
        for said in ["at 5", "at 12", "at 12:30", "tonight at 2", "on saturday at 1", "tomorrow at 7", "friday morning", "at 17:30", "بكرة ٢ بالليل", "٣ الفجر"] {
            let w: Vec<&str> = said.split_whitespace().collect();
            let t = whole(&w).unwrap();
            for now in (0..7 * 24 * 4).map(|q| from + q * 900 + 7) {
                let at = t.at(now).unwrap_or_else(|| panic!("{said} {now}"));
                assert!(at > now && at - now <= 8 * DAY, "{said} {now}");
            }
        }
    }
    #[test]
    fn what_is_no_time() {
        for t in ["5", "good", "night", "evening", "at", "on", "in", "in 40 hours", "at 25", "at 5 people", "15 am", "tomorrow today", "at 5:75", "الساعة", "خمسة", "", "tomorrow tonight", "5 5", "بعد", "at 5%"] {
            let w: Vec<&str> = t.split_whitespace().collect();
            assert_eq!(whole(&w), None, "{t}");
        }
    }
    #[test]
    fn dates_and_every_day_are_too_much() {
        let much = |t: &str| too_much(&t.split_whitespace().collect::<Vec<_>>());
        for t in [
            "every day at 8 to take my pills", "to pay the rent on 5 january", "to pay it on the 5th", "next week to call", "to call next monday", "in 3 days to call", "to call her in a week", "to pay in may 5", //
            "to see him on 5/1", "كل يوم الساعة ٨", "ادفع الايجار يوم ٥ يناير", "بعد اسبوع اكلمه", "اكلمه الخميس الجاي", "كل جمعة اتصل", "يوم ٥ في الشهر ادفع", "ادفع يوم ٥",
        ] {
            assert!(much(t), "{t}");
        }
        for t in ["to call every customer", "to ask if i may", "at 5 to call mom", "tomorrow to pay", "اخلص كل الشغل", "to buy 2 tickets", "to read the book of the year", "to see what comes next", "", "بعد ساعة اطفي الفرن"] {
            assert!(!much(t), "{t}");
        }
    }
    #[test]
    fn a_day_is_a_date() {
        let sat = Date::new(2026, 12, 26);
        for (d, want) in [(Day::Any, 26), (Day::Today, 26), (Day::Tomorrow, 27), (Day::AfterTomorrow, 28), (Day::Week(5), 26), (Day::Week(0), 28), (Day::Week(3), 31)] {
            assert_eq!(d.date(sat), Date::new(2026, 12, want));
        }
    }
}
