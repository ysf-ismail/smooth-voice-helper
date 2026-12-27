//! What he may say, and what comes of it: `sentences.txt`. One line for each sentence: `mark | sentence | what comes out`.
//! `A` is done by itself when it was heard, `W` is shown and waits for his hand, `Q` is a question this laptop answers, and
//! `N` does nothing at all. It is Saturday, 26 December 2026, 14:00.
use smooth_core::date::{minutes, Date};
use smooth_core::deed::{chatty, closes, doubtful, read, refused, unfinished, Deed};
use smooth_core::place::{Area, Move};
use smooth_core::question::{self, Question};
use smooth_core::when::When;
use smooth_core::{ask, calc, i18n};
use std::collections::HashSet;
use std::sync::LazyLock;

const SENTENCES: &str = include_str!("sentences.txt");
/// What was understood before reminders and windows came, and what came of it: `sentence | the deeds`. Nothing in it changes
/// unless somebody wants it to.
const OLD: &str = include_str!("old.txt");

fn known(n: &str) -> bool {
    let n = n.to_lowercase();
    let n = n.strip_prefix("ال").unwrap_or(&n);
    ["minecraft", "roblox", "claude", "spotify", "youtube", "chrome", "calculator", "notepad", "word", "كروم", "يوتيوب", "كلود", "وورد", "سبوتيفاي", "واتساب"].contains(&n)
}
/// The same, and every site, folder, page and program that has a name in here: on a real computer "sound", "music" and "desktop"
/// are names too.
fn known_at_home(n: &str) -> bool {
    static NAMES: LazyLock<HashSet<String>> = LazyLock::new(|| {
        let people = ask::ALIASES.iter().chain(ask::SHORTHAND).flat_map(|a| [&[a.0], a.1].concat());
        ask::SITES.iter().flat_map(|s| [&[s.0], s.2].concat()).chain(ask::FOLDERS.iter().map(|f| f.0)).chain(people).map(ask::tight).collect()
    });
    known(n) || NAMES.contains(&ask::tight(n))
}
fn now() -> i64 {
    Date::new(2026, 12, 26).at(14 * 60)
}
/// As it stands in the file. Nothing, if it cannot come true: "today at 9" in the afternoon makes no row either.
fn say(d: &Deed) -> Option<String> {
    let moment = |t: i64| {
        let (d, m) = (Date::of(t), minutes(t));
        let clock = format!("{:02}:{:02}", m / 60, m % 60);
        if d == Date::of(now()) {
            clock
        } else {
            format!("{} {} {clock}", d.d, &i18n::month(d.m)[..3])
        }
    };
    Some(match d {
        Deed::Open(n) => format!("Open {n:?}"),
        Deed::Play(t, on) => format!("Play {t:?} {on:?}"),
        Deed::Search(t, on) => format!("Search {t:?} {on:?}"),
        Deed::Volume(v) => format!("Volume {v}"),
        Deed::Louder(v) => format!("Louder {v}"),
        Deed::Mute(on) => format!("Mute {on}"),
        Deed::Timer(s) => format!("Timer {s}"),
        Deed::Bright(v) => format!("Bright {v}"),
        Deed::Brighter(v) => format!("Brighter {v}"),
        Deed::On(r) => format!("On {r:?}"),
        Deed::MoreTime(s) => format!("MoreTime {s}"),
        Deed::TimerPause(on) => format!("TimerPause {on}"),
        Deed::Remind(t, When::In(s)) => format!("Remind {t:?} in {s}"),
        Deed::Remind(t, w) => format!("Remind {t:?} {}{}", moment(w.at(now())?), if matches!(w, When::At { wake: true, .. }) { " wake" } else { "" }),
        Deed::Todo(t, day) => format!("Todo {t:?} {day:?}"),
        Deed::Shot(Area::Choose) => "Shot".into(),
        Deed::Shot(a) => format!("Shot {a:?}"),
        Deed::Window(m) => match m {
            Move::Front(a) => format!("Front {a:?}"),
            Move::Minimize(a) => format!("Minimize {a:?}"),
            Move::Maximize(a) => format!("Maximize {a:?}"),
            Move::Half(a, s) => format!("Half {a:?} {s:?}"),
            Move::Beside(a, b) => format!("Beside {a:?} {b:?}"),
            Move::MinimizeAll | Move::Desktop | Move::Back => format!("{m:?}"),
        },
        Deed::Pause | Deed::Resume | Deed::ResumeSpotify | Deed::Next | Deed::Previous | Deed::Replay | Deed::TimerStop | Deed::Nothing | Deed::Memory => format!("{d:?}"),
    })
}
fn deeds(text: &str) -> Option<String> {
    let all: Option<Vec<String>> = read(text, &known)?.iter().map(say).collect();
    Some(all?.join("; "))
}
fn asked(text: &str) -> Option<String> {
    Some(match question::read(text)? {
        Question::Date(d) => format!("Date {d:?}"),
        Question::Weather(d) => format!("Weather {d:?}"),
        Question::Agenda(d) => format!("Agenda {d:?}"),
        Question::Sum(v, _) => format!("Sum {}", calc::show(v)),
        q => format!("{q:?}"),
    })
}
/// Mark, sentence, what comes out.
fn lines() -> Vec<(&'static str, &'static str, &'static str)> {
    let part = |l: &'static str| {
        let mut p = l.splitn(3, '|').map(str::trim);
        (p.next().unwrap(), p.next().unwrap(), p.next().unwrap_or_else(|| panic!("{l}")))
    };
    SENTENCES.lines().filter(|l| !l.trim().is_empty() && !l.starts_with('#')).map(part).collect()
}

#[test]
fn every_sentence_does_what_it_should() {
    let mut wrong = vec![];
    for (mark, text, want) in lines() {
        let (did, ask) = (deeds(text), asked(text));
        // Only what is played or looked for may have been said to somebody else.
        let titled = read(text, &known).is_some_and(|d| d.iter().any(|d| matches!(d, Deed::Play(..) | Deed::Search(..))));
        let doubt = doubtful(text) || unfinished(text) || titled && chatty(text);
        let right = match mark {
            "A" => did.as_deref() == Some(want) && !doubt && !refused(text) && !closes(text) && ask.is_none(),
            "W" => did.as_deref() == Some(want) && doubt && !refused(text) && ask.is_none(),
            "Q" => ask.as_deref() == Some(want) && did.is_none(),
            "N" => did.is_none() && ask.is_none() && want.is_empty(),
            _ => panic!("{mark}"),
        };
        if !right {
            wrong.push(format!("{mark} | {text} | {want}\n      did {did:?}, answered {ask:?}, doubt {doubt}, refused {}, closes {}", refused(text), closes(text)));
        }
    }
    assert!(wrong.is_empty(), "{} of them are wrong:\n{}", wrong.len(), wrong.join("\n"));
}
/// More names must not make an order out of what is none, or another order out of one.
#[test]
fn it_is_the_same_where_much_has_a_name() {
    for (_, text, _) in lines() {
        assert_eq!(read(text, &known_at_home), read(text, &known), "{text}");
    }
}
#[test]
fn every_old_sentence_still_does_the_same() {
    let old: Vec<_> = OLD.lines().map(|l| l.split_once(" | ").unwrap()).collect();
    assert!(old.len() > 600);
    let wrong: Vec<String> = old.iter().map(|(t, want)| (t, want, format!("{:?}", read(t, &known).unwrap_or_default()))).filter(|(_, want, did)| *want != did).map(|(t, want, did)| format!("{t}\n   was {want}\n   is  {did}")).collect();
    assert!(wrong.is_empty(), "{} of them are wrong:\n{}", wrong.len(), wrong.join("\n"));
}
/// The list grows and does not shrink, and nothing stands in it twice.
#[test]
fn there_are_enough_of_them() {
    let all = lines();
    let nothing = all.iter().filter(|l| l.0 == "N").count();
    let arabic = all.iter().filter(|l| l.1.chars().any(smooth_core::is_rtl)).count();
    assert!(all.len() >= 420 && nothing >= 110 && arabic >= 200, "{} {nothing} {arabic}", all.len());
    for (i, l) in all.iter().enumerate() {
        assert!(!all[..i].iter().any(|o| o.1 == l.1), "{}", l.1);
    }
}
/// The same sentence in the ways it may be written down: with and without a full stop, in capitals, called by the name.
#[test]
fn it_does_not_matter_how_it_is_written() {
    for (mark, text, want) in lines() {
        if mark != "A" || text.contains('.') || want.contains('"') {
            continue;
        }
        for t in [format!("{text}."), text.to_uppercase(), format!("Hey Claude, {text}"), format!("يا كلود {text}"), format!("  {text} please "), text.replace('ة', "ه").replace('أ', "ا").replace('إ', "ا"), text.replace('ي', "ى")] {
            assert_eq!(deeds(&t).as_deref(), Some(want), "{t}");
        }
    }
}
#[test]
fn what_is_for_his_own_hand() {
    for t in ["delete everything on my desktop", "Hey Claude, send a message to my dad", "shut down the computer", "lock my laptop", "please buy me a new phone", "restart the laptop", "sign out", "امسح كل حاجة", "ممكن تبعت رسالة", "اطفي اللابتوب", "اقفل الجهاز"] {
        assert!(refused(t) && !closes(t) && deeds(t).is_none(), "{t}");
    }
    for t in ["remind me to send the invoice", "restart the song", "play Send My Love", "pause", "", "open the door", "فكرني ابعت الفاتورة", "اقفل الصوت"] {
        assert!(!refused(t), "{t}");
    }
    for t in ["close chrome", "Close the window.", "quit spotify", "hey claude close word", "اقفل كروم", "ممكن تقفل كروم", "اقفلي الشباك ده"] {
        assert!(closes(t) && deeds(t).is_none(), "{t}");
    }
    for t in ["close", "اقفل", "اقفل الصوت", "اقفل المزيكا", "اقفل التايمر", "اقفل الواي فاي", "اقفل اللابتوب", "close to you by the carpenters", "play closer", "open chrome", ""] {
        assert!(!closes(t), "{t}");
    }
}
/// Every word more on the line is read again, with every key. 200 sentences take less than three frames.
#[test]
fn reading_is_fast() {
    let all: Vec<_> = lines().into_iter().take(200).collect();
    // The best of some runs: something else may be working on this computer.
    let best = (0..30)
        .map(|_| {
            let t = std::time::Instant::now();
            for (_, s, _) in &all {
                std::hint::black_box((read(s, &known), question::read(s), doubtful(s), refused(s)));
            }
            t.elapsed()
        })
        .min()
        .unwrap();
    assert!(best.as_millis() < if cfg!(debug_assertions) { 1000 } else { 50 }, "{best:?}");
}
