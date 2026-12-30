//! What was asked and did not work, one line each, so that he can see what to say differently or what is still to be built.
//! It stays in a file on this laptop: it is not sent to a model and it is not in the log. Only words: the file is written by
//! the shell.
use crate::brain::{self, clean, cut};
use crate::date::{minutes, Date};
use crate::pilot::list::mask;

/// The name of the file in the data folder.
pub const FILE: &str = "missed.txt";
/// So many lines are kept, the oldest go first.
pub const MOST: usize = 200;
const SAID: usize = brain::FACT;

/// The new text of the file. `old` is what it was, `now` is local time in seconds, `said` his sentence, `what` our own words
/// about what did not work. `None` where nothing is to be written: what `brain::keeps` refuses is never kept, in neither of them,
/// and numbers that look like a card or a code are masked in both.
pub fn add(old: &str, now: i64, said: &str, what: &str) -> Option<String> {
    // Masked before it is cut: half a number is not known as one any more. Looked at whole as it was, and as it will stand there.
    let line = |t: &str| Some(cut(&clean(&mask(&clean(t))), SAID)).filter(|l| brain::harmless(&clean(t)) && brain::keeps(l));
    let (said, what) = (line(said)?, line(what)?);
    let (day, m) = (Date::of(now), minutes(now));
    let mut lines: Vec<String> = old.lines().filter(|l| !l.trim().is_empty()).map(String::from).collect();
    lines.push(format!("{} {:02}:{:02} | {} | {}", day.key(), m / 60, m % 60, said.replace('|', "/"), what));
    lines.drain(..lines.len().saturating_sub(MOST));
    Some(lines.join("\n") + "\n")
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_line_for_each_and_the_oldest_go() {
        let now = Date::new(2026, 12, 28).at(14 * 60 + 5);
        assert_eq!(add("", now, " open the\nthing ", "open: no such program").as_deref(), Some("2026-12-28 14:05 | open the thing | open: no such program\n"));
        let mut f = String::new();
        for i in 0..250 {
            f = add(&f, now, &format!("sentence {i}"), "did not work").unwrap();
        }
        assert_eq!(f.lines().count(), MOST);
        assert!(f.lines().next().unwrap().contains("sentence 50 ") && f.ends_with("sentence 249 | did not work\n"));
    }
    #[test]
    fn what_may_not_be_remembered_is_not_written() {
        for said in ["my password is tulip", "the wifi code is 4411", "4111 1111 1111 1111", "الرقم السري ١٢٣٤", ""] {
            assert_eq!(add("", 0, said, "did not work"), None, "{said}");
        }
        assert_eq!(add("", 0, "open excel", ""), None);
        // Also where it would have been cut off, and a long sentence without anything of that is still written.
        let long = "open the list of the week ".repeat(9);
        assert_eq!((add("", 0, &format!("{long} my password is tulip"), "x"), add("", 0, "open excel", &format!("{long} my password is tulip"))), (None, None));
        assert!(add("", 0, &long, "x").is_some());
        // The same for what is said about it.
        for what in ["the password is tulip", "4111 1111 1111 1111", "الرقم السري ١٢٣٤"] {
            assert!(add("", 0, "open excel", what).is_none_or(|l| !["tulip", "4111", "١٢٣٤"].iter().any(|x| l.contains(x))), "{what}");
        }
        let iban = "it stopped at EG380019000500000000263180002";
        assert!(add("", 0, "open excel", iban).is_none_or(|l| !l.contains("263180002")) && add("", 0, iban, "x").is_none_or(|l| !l.contains("263180002")));
    }
}
