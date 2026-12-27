//! Tries the voices without the taskbar.
//!
//!   speak voices                                 the voices of Windows, and whether the helper is there.
//!   speak file <voice> <text> <out.wav> [..]     writes the sound into a file. Nothing is played.
//!   speak say <voice> <text> [..]                PLAYS IT.
//!   speak hush <voice> <text> <ms> [..]          PLAYS IT, wants silence after so many milliseconds, and says how long that took.
//!
//! A voice is a name from the first list, "George", or one of the helper, "en-GB-RyanNeural". For the helper the text GOES TO THE
//! SPEECH SERVICE OF MICROSOFT, and `ears.txt` and `speak.py` have to lie next to this program. At the end may stand rate=0
//! pitch=0 volume=0.5 (without them it is as the bar speaks by default), and as-is: then the text is not put into words first, as it is with an answer of Claude.
use smooth_core::speech;
use smooth_platform::speak::{self, Engine, How, Spoken};
use std::sync::mpsc::channel;
use std::time::{Duration, Instant};

fn main() {
    let all: Vec<String> = std::env::args().skip(1).collect();
    let option = |n: &str| all.iter().find_map(|a| a.strip_prefix(n)?.strip_prefix('=')?.parse::<f32>().ok());
    let args: Vec<&str> = all.iter().map(|a| a.as_str()).filter(|a| *a != "as-is" && !["rate=", "pitch=", "volume="].iter().any(|n| a.starts_with(n))).collect();
    let t = Instant::now();
    if args == ["voices"] {
        for v in speak::voices() {
            println!("{:<8} {}", v.language, v.name);
        }
        return println!("the helper: {}. {} ms", if speak::can_help() { "there" } else { "not there" }, t.elapsed().as_millis());
    }
    let (Some(voice), Some(text)) = (args.get(1), args.get(2)) else {
        return println!("speak voices | speak file <voice> <text> <out.wav> | speak say <voice> <text> | speak hush <voice> <text> <ms>");
    };
    let how = How {
        engine: if voice.ends_with("Neural") { Engine::Helper } else { Engine::Windows },
        voice: voice.to_string(),
        voice_ar: voice.to_string(),
        rate: option("rate").map_or(speak::RATE, |v| v as i32),
        pitch: option("pitch").map_or(speak::PITCH, |v| v as i32),
        volume: option("volume").unwrap_or(1.0),
    };
    let text = if all.iter().any(|a| a == "as-is") { text.to_string() } else { speech::plain(text) };
    println!("{text}");
    for r in speech::runs(&text) {
        println!("  {}: {}", if r.arabic { "Arabic" } else { "English" }, r.text);
    }
    match (args[0], args.get(3)) {
        ("file", Some(out)) => match speak::make(&text, &how) {
            Some(s) => println!("{:.2} seconds at {} Hz, made in {} ms: {:?}", s.seconds(), s.rate, t.elapsed().as_millis(), std::fs::write(out, s.file())),
            None => println!("no sound, after {} ms", t.elapsed().as_millis()),
        },
        ("say", None) | ("hush", Some(_)) => {
            let (tx, rx) = channel();
            let tx = std::sync::Mutex::new(tx);
            let after = args.get(3).and_then(|n| n.parse().ok()).map(Duration::from_millis);
            let id = speak::say(&text, &how, std::sync::Arc::new(move |s| drop(tx.lock().unwrap().send(s))));
            let mut hushed = None;
            while let Ok(s) = rx.recv_timeout(Duration::from_secs(120)) {
                println!("{:>6} ms  {s:?}", t.elapsed().as_millis());
                match s {
                    Spoken::Began(..) => {
                        if let Some(d) = after {
                            std::thread::sleep(d);
                            speak::hush();
                            hushed = Some(Instant::now());
                        }
                    }
                    Spoken::Ended(n) if n == id => break,
                    Spoken::Ended(_) => {}
                }
            }
            if let Some(h) = hushed {
                println!("silent {} ms after it was wanted", h.elapsed().as_millis());
            }
        }
        _ => println!("what is to be done with it?"),
    }
}
