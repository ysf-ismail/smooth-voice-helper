//! Lets the speech engine listen without the taskbar, and prints what comes back.
//!
//!   listen file <sound.wav> [names]     all of a sound file, in this process. The microphone stays closed.
//!   listen helper <sound.wav> [names]   up to the first answer, through a helper process as the taskbar does it.
//!   listen microphone [names]           OPENS THE MICROPHONE, for 12 seconds at most, through the helper.
//!   listen microphone stop=3 [names]    the same, but it is told to stop after 3 seconds.
//!
//! A name of several words goes in quotes; `@names.txt` takes one from each line. Without names there are a few usual ones.
use smooth_platform::voice::{self, Heard};
use std::sync::mpsc::{channel, RecvTimeoutError};
use std::time::{Duration, Instant};

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let arg = |i: usize| args.get(i).map(|s| s.as_str());
    let how = arg(0).unwrap_or("");
    if how == "--listen" {
        return voice::child(arg(1));
    }
    let given = if how == "microphone" { 1 } else { 2 };
    if !matches!(how, "file" | "helper" | "microphone") || how != "microphone" && arg(1).is_none() {
        return println!("listen file <sound.wav> [names] | listen helper <sound.wav> [names] | listen microphone [stop=<seconds>] [names]");
    }
    let mut stop = None;
    let mut names: Vec<String> = vec![];
    for a in args.iter().skip(given) {
        if let Some(s) = a.strip_prefix("stop=") {
            stop = s.parse().ok().map(Duration::from_secs_f32);
        } else if let Some(f) = a.strip_prefix('@') {
            names.extend(std::fs::read_to_string(f).unwrap_or_default().lines().map(String::from));
        } else {
            names.push(a.clone());
        }
    }
    if names.is_empty() {
        names = ["Google Chrome", "WhatsApp", "Notepad", "Calculator", "File Explorer", "Downloads", "YouTube", "Steam", "Word", "Excel"].map(String::from).to_vec();
    }
    let said = smooth_core::ask::sayable(&names);
    let t = Instant::now();
    let at = |t: Instant| format!("{:>6} ms", t.elapsed().as_millis());
    println!("{} ways to say {} names", said.len(), names.len());
    let mut louder = 0.0f32;
    let mut show = |h: &Heard| match h {
        // There are many of these: only when it gets louder.
        Heard::Level(v) if *v <= louder => {}
        h => {
            if let Heard::Level(v) = h {
                louder = *v;
            }
            println!("{}  {h:?}", at(t));
        }
    };
    if how == "file" {
        let why = voice::hear(arg(1), &said, &mut |h| show(&h));
        return println!("{}  the end: {why:?}", at(t));
    }
    let (tx, rx) = channel();
    let post: smooth_platform::Post<(u32, Heard)> = std::sync::Arc::new(move |h| {
        let _ = tx.send(h);
    });
    let turn = if how == "helper" { voice::listen_to(arg(1).unwrap_or(""), names, post) } else { voice::listen(names, post) };
    let end = t + Duration::from_secs(15);
    let mut told = false;
    while Instant::now() < end {
        match rx.recv_timeout(Duration::from_millis(50)) {
            Ok((n, h)) => {
                assert_eq!(n, turn);
                show(&h);
                if h.last() {
                    break;
                }
            }
            Err(RecvTimeoutError::Disconnected) => break,
            Err(_) => {}
        }
        if !told && stop.is_some_and(|s| t.elapsed() > s) {
            voice::stop();
            told = true;
            println!("{}  told to stop", at(t));
        }
    }
    println!("{}  over", at(t));
}
