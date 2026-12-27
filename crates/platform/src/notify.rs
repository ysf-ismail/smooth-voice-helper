//! Notifications that other apps show.
use crate::sqlite::Db;
use crate::Post;
use smooth_core::toast::{face, lines, link, Face};
use std::collections::HashSet;
use std::ffi::CStr;
use std::path::Path;
use std::sync::mpsc::{channel, RecvTimeoutError, Sender};
use std::time::{Duration, Instant};
use windows::core::*;
use windows::UI::Notifications::Management::*;
use windows::UI::Notifications::*;

#[derive(Clone, Debug, PartialEq)]
pub struct Note {
    pub id: u32,
    pub app: String,
    pub aumid: String,
    pub title: String,
    pub body: String,
    /// Seconds since 1970, UTC.
    pub at: i64,
    pub face: Option<Face>,
    /// Where a click leads, when the notification says so itself.
    pub link: Option<String>,
}
#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    /// Windows does not let us read them.
    Denied,
    /// Everything there is, and which of it is new.
    All(Vec<Note>, Vec<u32>),
}
#[derive(Clone, Copy, Debug)]
pub enum Cmd {
    Look,
    Remove(u32),
    Clear,
}

fn list() -> Option<Db> {
    let dir = std::env::var_os("LOCALAPPDATA")?;
    Db::open(&Path::new(&dir).join(r"Microsoft\Windows\Notifications\wpndatabase.db"))
}
/// Differs as soon as one came, went or was replaced. Asking Windows for all of them takes it a tenth of a second when
/// there are fifty, this next to nothing. `None` when nobody can tell.
fn mark() -> Option<Vec<String>> {
    list()?.rows(c"SELECT count(*), sum(Id), max(ArrivalTime) FROM Notification WHERE Type = 'toast' AND Id > ?1", 0)?.pop()
}

/// Read them from the list that Windows itself keeps. The official way to the words of a notification brings
/// some builds of Windows 11 down, along with whoever asked, as soon as there are three of them. It also leaves
/// out the pictures. `None` when the list cannot be read or looks different than expected. `known` are those
/// from the last time.
fn read(ids: &[u32], known: &[Note]) -> Option<Vec<Note>> {
    const ONE: &CStr = c"SELECT n.Payload, h.PrimaryId, n.ArrivalTime FROM Notification n JOIN NotificationHandler h ON h.RecordId = n.HandlerId WHERE n.Id = ?1 ORDER BY n.ArrivalTime DESC LIMIT 1";
    let db = list()?;
    let mut out = vec![];
    for id in ids {
        let Some([xml, sender, at]) = db.rows(ONE, *id as i64)?.pop().and_then(|r| <[String; 3]>::try_from(r).ok()) else { continue };
        let mut lines = lines(&xml);
        let title = if lines.is_empty() { String::new() } else { lines.remove(0) };
        out.push(Note {
            id: *id,
            app: known.iter().find(|n| n.aumid == sender).map_or_else(|| crate::apps::sender_name(&sender), |n| n.app.clone()),
            aumid: sender,
            title,
            body: lines.join("\n"),
            at: at.parse::<i64>().unwrap_or(0) / 10_000_000 - 11_644_473_600,
            face: face(&xml),
            link: link(&xml),
        });
    }
    Some(out)
}

pub fn start(post: Post<Event>) -> Sender<Cmd> {
    let (tx, rx) = channel();
    crate::util::thread("notifications", move || {
        let Ok(l) = UserNotificationListener::Current() else { return post(Event::Denied) };
        let allowed = |s: Result<UserNotificationListenerAccessStatus>| s.is_ok_and(|s| s == UserNotificationListenerAccessStatus::Allowed);
        if !allowed(l.GetAccessStatus()) && !allowed(l.RequestAccessAsync().and_then(|a| a.join())) {
            post(Event::Denied);
        }
        let mut last: Vec<Note> = vec![];
        // What there was at the last look, words or not.
        let (mut looked, mut late): (Vec<u32>, u32) = (vec![], 0);
        let mut seen: Option<HashSet<u32>> = None;
        // What `mark` said before the last look, and when that was.
        let (mut before, mut asked): (Option<Vec<String>>, Option<Instant>) = (None, None);
        loop {
            // The change event only works for packaged apps, so look every now and then.
            let cmd = rx.recv_timeout(Duration::from_millis(1500));
            let waited = cmd.is_err();
            match cmd {
                Ok(Cmd::Remove(id)) => {
                    let _ = l.RemoveNotification(id);
                }
                Ok(Cmd::Clear) => {
                    let _ = l.ClearNotifications();
                }
                Ok(Cmd::Look) | Err(RecvTimeoutError::Timeout) => {}
                Err(_) => break,
            }
            if !allowed(l.GetAccessStatus()) {
                asked = None;
                continue;
            }
            // Nothing changed. Every half minute it is asked all the same, in case the mark does not tell everything.
            let now = mark();
            if waited && late == 0 && now.is_some() && now == before && asked.is_some_and(|t| t.elapsed() < Duration::from_secs(30)) {
                continue;
            }
            (before, asked) = (now, Some(Instant::now()));
            let Ok(list) = l.GetNotificationsAsync(NotificationKinds::Toast).and_then(|a| a.join()) else {
                asked = None;
                continue;
            };
            let ids: Vec<u32> = (&list).into_iter().filter_map(|n| n.Id().ok()).collect();
            if seen.is_some() && ids.len() == looked.len() && ids.iter().all(|i| looked.contains(i)) {
                continue;
            }
            // When it cannot be read there is nothing to show. Never the official way instead: it can take
            // this program down with it.
            let Some(mut now) = read(&ids, &last) else {
                asked = None;
                continue;
            };
            // One that is not written down yet is there the next time. If it never is, that is that.
            late = if now.len() < ids.len() && late < 5 { late + 1 } else { 0 };
            looked = if late == 0 { ids } else { vec![] };
            now.retain(|n| !n.title.is_empty() || !n.body.is_empty());
            now.sort_by_key(|n| std::cmp::Reverse(n.at));
            let ids: HashSet<u32> = now.iter().map(|n| n.id).collect();
            // What was there before we started is not news.
            let new = seen.as_ref().map_or(vec![], |s| ids.difference(s).copied().collect());
            seen = Some(ids);
            if now != last {
                last = now.clone();
                post(Event::All(now, new));
            }
        }
    });
    tx
}
