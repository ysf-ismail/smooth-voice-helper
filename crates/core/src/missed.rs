//! What was asked and did not work, one line each, so that he can see what to say differently or what is still to be built.
//! It stays in a file on this laptop: it is not sent to a model and it is not in the log. Only words: the file is written by
//! the shell.
use crate::brain::{self, clean, cut};
use crate::date::{minutes, Date};

/// The name of the file in the data folder.
pub const FILE: &str = "missed.txt";
/// So many lines are kept, the oldest go first.
pub const MOST: usize = 200;
const SAID: usize = brain::FACT;

/// The new text of the file. `old` is what it was, `now` is local time in seconds, `said` his sentence, `what` our own words
/// about what did not work. `None` where nothing is to be written: what `brain::keeps` refuses is never kept.
pub fn add(old: &str, now: i64, said: &str, what: &str) -> Option<String> {
    let (said, what) = (cut(&clean(said), SAID), cut(&clean(what), SAID));
    if said.is_empty() || what.is_empty() || !brain::keeps(&said) {
        return None;
    }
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
    }
}
