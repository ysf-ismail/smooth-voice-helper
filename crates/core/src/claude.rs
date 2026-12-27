//! The chats of Claude on this computer. A hook of Claude Code writes one small file for each of them.
//! Only the name, the folder, the state and the times are read. What was asked and answered is in those
//! files too; it is not looked at.
use crate::agents::Phase;
use serde_json::Value;

#[derive(Clone, Debug, PartialEq)]
pub struct Chat {
    pub id: String,
    pub title: String,
    pub folder: String,
    pub phase: Phase,
    /// Since when it has been like that, in seconds since 1970, UTC.
    pub since: i64,
    /// Its last sign of life.
    pub updated: i64,
}

/// A chat that says it works but has been silent for so long was closed without a word.
const SILENT: i64 = 3 * 3600;
/// How long a chat stays in the list after its last sign of life.
pub const KEPT: i64 = 24 * 3600;

pub fn read(text: &str) -> Option<Chat> {
    let v: Value = serde_json::from_str(text).ok()?;
    let word = |k: &str| {
        let head: String = v[k].as_str().unwrap_or("").trim_start().chars().take(160).collect();
        head.split_whitespace().collect::<Vec<_>>().join(" ")
    };
    // Far enough into the future for anyone, and nothing below can overflow.
    let time = |k: &str| v[k].as_f64().map_or(0, |t| t.clamp(0.0, 1e11) as i64);
    let phase = match v["state"].as_str()? {
        "running" => Phase::Working,
        "approval" => Phase::Approval,
        "question" => Phase::Question,
        "done" => Phase::Done,
        _ => Phase::Idle,
    };
    let (updated, since) = (time("updated"), time(if phase == Phase::Working { "run_start" } else { "since" }));
    let since = if since > 0 { since } else { updated };
    Some(Chat { id: word("id"), title: word("title"), folder: word("folder"), phase, since, updated }).filter(|c| !c.id.is_empty())
}

impl Chat {
    pub fn name(&self) -> &str {
        [&self.title, &self.folder].into_iter().find(|s| !s.is_empty()).map_or("Claude", |s| s)
    }
}

/// The chats worth showing: whoever waits comes first, then those at work, then the rest, newest first.
pub fn shown(chats: &[Chat], now: i64) -> Vec<Chat> {
    let mut v: Vec<Chat> = chats.iter().filter(|c| now - c.updated <= KEPT).cloned().collect();
    for c in &mut v {
        if c.phase == Phase::Working && now - c.updated > SILENT {
            c.phase = Phase::Idle;
        }
    }
    let rank = |p: Phase| match p {
        Phase::Approval | Phase::Question => 0,
        Phase::Working => 1,
        Phase::Done | Phase::Failed => 2,
        Phase::Idle => 3,
    };
    v.sort_by(|a, b| (rank(a.phase), b.updated, &a.id).cmp(&(rank(b.phase), a.updated, &b.id)));
    v
}

/// How many wait for the user, and how many are at work.
pub fn count(chats: &[Chat]) -> (usize, usize) {
    let n = |f: &dyn Fn(Phase) -> bool| chats.iter().filter(|c| f(c.phase)).count();
    (n(&Phase::waits), n(&|p| p == Phase::Working))
}
/// Does somebody wait now who did not before?
pub fn asks(was: &[Chat], now: &[Chat]) -> bool {
    now.iter().any(|c| c.phase.waits() && !was.iter().any(|w| w.id == c.id && w.phase.waits()))
}
/// The chats that have begun to wait since the last look, and those that have finished. One that was answered and waits again
/// has a new time. Where nobody answers, Claude itself says after a minute that a finished chat waits: that is no news.
pub fn news<'a>(was: &[Chat], now: &'a [Chat]) -> Vec<&'a Chat> {
    now.iter()
        .filter(|c| {
            let before = was.iter().find(|w| w.id == c.id);
            let other = |w: &Chat| w.phase != c.phase || w.since != c.since;
            match c.phase {
                Phase::Question if before.is_some_and(|w| w.phase == Phase::Done) => false,
                Phase::Question | Phase::Approval => before.is_none_or(|w| !w.phase.waits() || w.since != c.since),
                // One that was not there before has only been opened again.
                Phase::Done => before.is_some_and(other),
                _ => false,
            }
        })
        .collect()
}
/// Is it still as it was said: that it waits, or that it has finished?
pub fn still(c: &Chat, done: bool) -> bool {
    if done {
        c.phase == Phase::Done
    } else {
        c.phase.waits()
    }
}
/// The chats one message is about: the new ones, and those of the message before, if nobody has read that yet.
pub fn together<'a>(now: &'a [Chat], before: &[String], news: &[&Chat], done: bool) -> Vec<&'a Chat> {
    now.iter().filter(|c| still(c, done) && (before.contains(&c.id) || news.iter().any(|n| n.id == c.id))).collect()
}
/// Does this text name one of the chats?
pub fn named(chats: &[Chat], text: &str) -> bool {
    let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
    chats.iter().any(|c| !c.title.is_empty() && text.contains(&c.title))
}

#[cfg(test)]
mod tests {
    use super::*;
    const NOW: i64 = 1_000_000;
    fn chat(id: &str, state: &str, ago: i64) -> Chat {
        read(&format!(r#"{{"id":"{id}","state":"{state}","title":"T {id}","folder":"F","updated":{}.25,"since":5.5,"run_start":7.5}}"#, NOW - ago)).unwrap()
    }
    #[test]
    fn reads_what_the_hook_writes() {
        let c = read(r#"{"id":"a1","cwd":"C:\\Work","transcript":"C:\\x.jsonl","updated":1000.75,"folder":"Work","title":"  Fix\nthe  door ","state":"approval","line":"a secret","since":900.5,"seq":4}"#).unwrap();
        assert_eq!(c, Chat { id: "a1".into(), title: "Fix the door".into(), folder: "Work".into(), phase: Phase::Approval, since: 900, updated: 1000 });
        assert!(!format!("{c:?}").contains("secret"), "what was said stays where it is");
        let c = read(r#"{"id":"b","state":"done","updated":50,"title":null,"folder":""}"#).unwrap();
        assert_eq!((c.name(), c.since), ("Claude", 50));
        for bad in ["", "[]", "{}", "7", r#"{"id":"","state":"idle"}"#, r#"{"id":"x"}"#, r#"{"id":3,"state":"idle"}"#] {
            assert_eq!(read(bad), None, "{bad}");
        }
        assert_eq!((chat("r", "running", 0).since, chat("d", "done", 0).since), (7, 5));
    }
    #[test]
    fn whoever_waits_comes_first() {
        let all = [chat("old", "done", KEPT + 1), chat("idle", "idle", 5), chat("lost", "running", SILENT + 1), chat("done", "done", 9), chat("busy", "running", 60), chat("busier", "running", 2), chat("ask", "question", 400)];
        let v = shown(&all, NOW);
        assert_eq!(v.iter().map(|c| c.id.as_str()).collect::<Vec<_>>(), ["ask", "busier", "busy", "done", "idle", "lost"]);
        assert_eq!(count(&v), (1, 2));
    }
    #[test]
    fn asks_once() {
        let (busy, ask) = ([chat("a", "running", 1)], [chat("a", "question", 0)]);
        assert!(asks(&busy, &ask) && asks(&[], &ask));
        assert!(!asks(&ask, &ask) && !asks(&ask, &busy) && !asks(&[], &busy));
        assert!(!asks(&ask, &[chat("a", "approval", 0)]), "it was waiting already");
    }
    fn since(c: Chat, since: i64) -> Chat {
        Chat { since, ..c }
    }
    fn ids(v: Vec<&Chat>) -> String {
        v.iter().map(|c| c.id.as_str()).collect::<Vec<_>>().join(" ")
    }
    #[test]
    fn only_who_begins_to_wait_is_news() {
        let new = |was: &[Chat], now: &[Chat]| ids(news(was, now));
        let (busy, ask, may, done) = (chat("a", "running", 1), chat("a", "question", 0), chat("a", "approval", 0), chat("a", "done", 0));
        for c in [&ask, &may] {
            assert_eq!((new(&[busy.clone()], &[c.clone()]).as_str(), new(&[], &[c.clone()]).as_str()), ("a", "a"));
            // It goes on waiting, also with another sign of life.
            assert_eq!(new(&[c.clone()], &[Chat { updated: NOW + 50, ..c.clone() }]), "");
            assert_eq!(new(&[c.clone()], &[busy.clone()]), "");
        }
        assert_eq!(new(&[ask.clone()], &[may.clone()]), "", "one wait with two names");
        // It was answered and asks again, all between two looks.
        assert_eq!(new(&[may.clone()], &[since(may.clone(), 9)]), "a");
        // Three at the same time, and one that has been waiting all along.
        let was = [chat("a", "running", 1), chat("b", "idle", 1), chat("old", "question", 9)];
        assert_eq!(new(&was, &[chat("a", "approval", 0), chat("b", "question", 0), chat("c", "question", 0), chat("old", "question", 9)]), "a b c");
        // It has finished, once. After a minute without an answer Claude calls that waiting.
        assert_eq!((new(&[busy.clone()], &[done.clone()]).as_str(), new(&[may], &[done.clone()]).as_str()), ("a", "a"));
        assert_eq!(new(&[done.clone()], &[since(done.clone(), 9)]), "a", "it ran again between two looks");
        assert_eq!((new(&[done.clone()], &[done.clone()]).as_str(), new(&[], &[done.clone()]).as_str()), ("", ""));
        assert_eq!(new(&[done.clone()], &[since(ask, 60)]), "");
        // Working and doing nothing are never told, nor that a chat is gone.
        assert_eq!((new(&[done.clone()], &[busy]).as_str(), new(&[done.clone()], &[chat("a", "idle", 0)]).as_str(), new(&[done], &[]).as_str()), ("", "", ""));
    }
    #[test]
    fn several_are_one_message() {
        let now = [chat("a", "question", 0), chat("b", "running", 0), chat("c", "approval", 0), chat("d", "done", 0), chat("e", "question", 0)];
        // a and b were said a moment ago and b has been answered since; c is new; e has been waiting for long.
        let before = ["a".to_string(), "b".to_string()];
        assert_eq!(ids(together(&now, &before, &[&now[2], &now[3]], false)), "a c");
        assert_eq!(ids(together(&now, &[], &[&now[2], &now[3]], true)), "d");
        assert_eq!(ids(together(&now, &["b".to_string()], &[], false)), "");
    }
    #[test]
    fn a_message_of_claude_itself_is_recognised_by_the_name() {
        let all = [chat("a", "running", 0), Chat { title: String::new(), ..chat("b", "running", 0) }];
        assert!(named(&all, "T  a\nClaude needs your permission") && named(&all, "Claude\n\"T a\" is waiting"));
        assert!(!named(&all, "Claude\nYour weekly report is ready") && !named(&all, "F") && !named(&[], "T a"));
    }
}
