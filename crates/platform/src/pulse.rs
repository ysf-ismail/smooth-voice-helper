//! His planner (Pulse), by way of `ears/pulse.py`: one line in, one line out. What the lines mean is in `core::pulse`.
//!
//! The helper is handed to Python as it was built in, so there is no file next to the program that could be another one. It
//! asks the Pulse that runs on this laptop and nobody else.
//!
//! `watch` is how a change in Pulse is here at once: Pulse holds that one question until there is something new, so nothing is
//! asked over and over, and no Python runs while nothing happens.
use crate::speak;
use crate::util::thread;
use crate::Post;
use std::io::{Read, Write};
use std::net::TcpStream;
use std::os::windows::process::CommandExt;
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::channel;
use std::sync::Arc;
use std::time::{Duration, Instant};
use windows::Win32::System::Threading::CREATE_NO_WINDOW;

const SCRIPT: &str = include_str!("../../../ears/pulse.py");
/// Longer than the helper waits.
const PATIENCE: Duration = Duration::from_secs(15);
const MOST: u64 = 1_000_000;

/// Pulse on this laptop.
const PORT: u16 = 4870;
/// So many seconds it may hold a question; it is given up a while later.
const HOLD: u64 = 25;

/// A question that waits for a change in Pulse. Dropped, it says nothing any more.
pub struct Watch(Arc<AtomicBool>);
impl Drop for Watch {
    fn drop(&mut self) {
        self.0.store(true, Ordering::Release);
    }
}
/// Say so once, through `post`, when the number of the plan is not `since` any more: the new number, or `None` where Pulse does
/// not run or does not answer. Below 0: no number is known, so it comes at once.
pub fn watch(since: i64, post: Post<Option<i64>>) -> Watch {
    watch_at(PORT, since, post)
}
fn watch_at(port: u16, since: i64, post: Post<Option<i64>>) -> Watch {
    let off = Arc::new(AtomicBool::new(false));
    let gone = off.clone();
    thread("planner news", move || {
        while !gone.load(Ordering::Acquire) {
            let began = Instant::now();
            let rev = number(port, since);
            if gone.load(Ordering::Acquire) {
                return;
            }
            if rev != Some(since) {
                return post(rev);
            }
            // One that does not hold the question would be asked without end.
            if began.elapsed() < Duration::from_secs(1) {
                std::thread::sleep(Duration::from_secs(5));
            }
        }
    });
    Watch(off)
}
fn number(port: u16, since: i64) -> Option<i64> {
    let mut s = TcpStream::connect_timeout(&([127, 0, 0, 1], port).into(), Duration::from_millis(500)).ok()?;
    s.set_read_timeout(Some(Duration::from_secs(HOLD + 10))).ok()?;
    s.set_write_timeout(Some(Duration::from_secs(5))).ok()?;
    // In one piece: `write!` would send it in many.
    s.write_all(format!("GET /api/bar?since={since}&wait={HOLD} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nConnection: close\r\n\r\n").as_bytes()).ok()?;
    let mut all = vec![];
    s.take(MOST).read_to_end(&mut all).ok()?;
    let all = String::from_utf8(all).ok()?;
    let (head, body) = all.split_once("\r\n\r\n")?;
    head.split(' ').nth(1).filter(|c| *c == "200")?;
    smooth_core::pulse::rev(body)
}

/// Send the helper its line. What it answers, or an empty line, comes back through `post`, not on the thread of the caller.
/// `false`: there is no Python here, and nothing will come.
pub fn ask(line: String, post: Post<String>) -> bool {
    let Some(python) = speak::python() else { return false };
    thread("planner", move || post(run(&python, &line).unwrap_or_default()));
    true
}
fn run(python: &Path, line: &str) -> Option<String> {
    let mut c = Command::new(python);
    c.args(["-I", "-X", "utf8", "-c", SCRIPT]).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).creation_flags(CREATE_NO_WINDOW.0);
    let mut child = c.spawn().ok()?;
    let (tx, rx) = channel();
    let out = child.stdout.take()?;
    thread("planner answer", move || {
        let mut s = String::new();
        let _ = out.take(MOST).read_to_string(&mut s);
        let _ = tx.send(s);
    });
    // Closed once the line is in.
    let _ = child.stdin.take().map(|mut i| i.write_all(format!("{line}\n").as_bytes()));
    let got = rx.recv_timeout(PATIENCE).ok();
    let _ = child.kill();
    let _ = child.wait();
    got
}

#[cfg(test)]
mod tests {
    use std::io::{Read, Write};
    use std::sync::mpsc::channel;
    use std::sync::Arc;
    use std::time::Duration;

    /// A stand-in that gives these answers, one to each question, and hands over what it was asked.
    fn stand(answers: Vec<(&'static str, String)>) -> (u16, std::sync::mpsc::Receiver<String>) {
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = l.local_addr().unwrap().port();
        let (tx, rx) = channel();
        std::thread::spawn(move || {
            for (code, body) in answers {
                let Ok((mut s, _)) = l.accept() else { return };
                let mut b = [0; 2000];
                let n = s.read(&mut b).unwrap_or(0);
                let _ = tx.send(String::from_utf8_lossy(&b[..n]).into_owned());
                let _ = write!(s, "HTTP/1.1 {code} X\r\nContent-Length: {}\r\n\r\n{body}", body.len());
            }
        });
        (port, rx)
    }
    #[test]
    fn a_change_in_pulse_is_told_once() {
        let plan = |rev: i64| format!(r#"{{"today":"2027-05-12","day_start":6,"rev":{rev},"plan":{{"rev":9}}}}"#);
        for (code, body, want) in [("200", plan(8), Some(8)), ("200", plan(1), Some(1)), ("200", "<html>".into(), None), ("403", plan(8), None), ("200", "{}".into(), None)] {
            let (port, asked) = stand(vec![(code, body.clone())]);
            let (tx, rx) = channel();
            let w = super::watch_at(port, 7, Arc::new(move |r| tx.send(r).unwrap()));
            assert_eq!(rx.recv_timeout(Duration::from_secs(5)), Ok(want), "{code} {body}");
            let line = asked.recv().unwrap();
            assert!(line.starts_with("GET /api/bar?since=7&wait=25 HTTP/1.1\r\n") && line.contains(&format!("Host: 127.0.0.1:{port}\r\n")), "{line}");
            assert!(rx.recv_timeout(Duration::from_millis(200)).is_err(), "once, and no more");
            drop(w);
        }
        // Nobody there.
        let port = std::net::TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
        let (tx, rx) = channel();
        let _w = super::watch_at(port, 7, Arc::new(move |r| tx.send(r).unwrap()));
        assert_eq!(rx.recv_timeout(Duration::from_secs(5)), Ok(None));
    }
    #[test]
    fn one_that_is_let_go_says_nothing_and_the_same_number_is_no_news() {
        let same = r#"{"rev":7}"#.to_string();
        let (port, asked) = stand(vec![("200", same), ("200", r#"{"rev":8}"#.into())]);
        let (tx, rx) = channel();
        let w = super::watch_at(port, 7, Arc::new(move |r| tx.send(r).unwrap()));
        asked.recv().unwrap();
        assert!(rx.recv_timeout(Duration::from_millis(500)).is_err());
        // It asks again after a while, but by then nobody wants to know.
        drop(w);
        assert!(rx.recv_timeout(Duration::from_secs(7)).is_err());
    }
    #[test]
    fn the_helper_fits_on_a_command_line_and_asks_only_this_laptop() {
        assert!(super::PORT == 4870 && super::SCRIPT.contains("PORT = 4870") && !super::SCRIPT.contains("https://") && !super::SCRIPT.contains("4880"));
        // Windows takes 32,767 characters.
        assert!(super::SCRIPT.len() < 30_000);
        assert_eq!(super::SCRIPT.matches("print(").count(), 0);
    }
}
