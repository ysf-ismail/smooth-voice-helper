//! Asks the real Claude the way the taskbar does. THE SENTENCES GO TO CLAUDE, on the account that is signed in on this laptop.
//!
//!   claude ask <file>                      every line of the file is a sentence, one after the other
//!   claude work <folder> <chats> <job>     the worker, with what it is doing; an empty "" for chats leaves them out
//!   claude tell <chat> <words>             hands the words over to another chat
//!   claude line [chats]                    what the worker is started with, one option on each line; nothing is asked
//!
//! The day is always Saturday, 26 December 2026, 14:00, so that two runs can be compared.
use smooth_core::brain::{question, Ask, Before};
use smooth_core::date::Date;
use smooth_core::reply;
use smooth_platform::brain::{self, News, Setup, Work};
use std::sync::mpsc::channel;
use std::time::{Duration, Instant};

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let a: Vec<&str> = a.iter().map(|x| x.as_str()).collect();
    let (tx, rx) = channel::<News>();
    let t = Instant::now();
    match a[..] {
        ["ask", file] => {
            let now = Date { y: 2026, m: 12, d: 26 }.at(0) + 14 * 3600;
            let s = Setup::default();
            for said in std::fs::read_to_string(file).unwrap().lines().filter(|l| !l.trim().is_empty()) {
                // said, open programs, installed ones, said before, done before: with tabs between them, and commas in the lists.
                let mut part = said.split('\t');
                let said = part.next().unwrap_or_default();
                let mut list = || part.next().unwrap_or_default().split(',').filter(|x| !x.is_empty()).map(String::from).collect::<Vec<_>>();
                let (open, programs, before, done) = (list(), list(), list().join(","), list().join(","));
                let before = if before.is_empty() { vec![] } else { vec![Before { said: before, done }] };
                let line = question(&Ask { said: said.into(), now, open, programs, before, know: String::new(), report: vec![], planner: String::new(), items: String::new() });
                let (t, tx) = (Instant::now(), tx.clone());
                brain::ask(&s, line, std::sync::Arc::new(move |n| drop(tx.send(n))));
                match rx.recv_timeout(Duration::from_secs(40)) {
                    Ok(News::Quick(_, Ok(text))) => println!("{:.1} s  {said}\n       {text}\n       {:?}", t.elapsed().as_secs_f32(), reply::read(&text, now)),
                    other => println!("{:.1} s  {said}\n       {other:?}", t.elapsed().as_secs_f32()),
                }
            }
            brain::forget();
            std::thread::sleep(Duration::from_millis(500));
        }
        ["work", folder, chats, job] => {
            let s = Setup { folder: folder.into(), chats: chats.into(), ..Default::default() };
            brain::work(&s, 1, job.into(), std::sync::Arc::new(move |n| drop(tx.send(n))));
            while let Ok(n) = rx.recv_timeout(Duration::from_secs(16 * 60)) {
                println!("{:.1} s  {n:?}", t.elapsed().as_secs_f32());
                if matches!(n, News::Work(Work::Done(..))) {
                    break;
                }
            }
        }
        ["line"] | ["line", _] => {
            let s = Setup { chats: a.get(1).copied().unwrap_or_default().into(), ..Default::default() };
            brain::worker_line(&s).iter().for_each(|l| println!("{}", l.replace('\n', " ")));
        }
        ["tell", chat, words] => {
            brain::tell(&Setup::default(), chat.into(), words.into(), std::sync::Arc::new(move |n| drop(tx.send(n))));
            println!("{:?} {:.1} s", rx.recv_timeout(Duration::from_secs(90)), t.elapsed().as_secs_f32());
        }
        _ => println!("claude ask <file> | claude work <folder> <chats> <job> | claude tell <chat> <words> | claude line [chats]"),
    }
}
