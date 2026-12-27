//! Tries the player without the taskbar.
//!
//!   play spotify <song>    opens the search of Spotify and presses play on the song.
//!   play youtube <song>    opens the first video.
//!   play buttons           the names of the buttons that are seen in Spotify's window. Nothing is pressed.
use smooth_core::deed;
use smooth_platform::player;
use std::time::Duration;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let song = args.get(1..).unwrap_or_default().join(" ");
    match args.first().map(|s| s.as_str()) {
        Some("spotify") if !song.is_empty() => player::spotify(&song, deed::songs(&song)),
        Some("youtube") if !song.is_empty() => player::youtube(&song, ""),
        Some("buttons") => return player::buttons().iter().for_each(|n| println!("{n}")),
        _ => return println!("play spotify <song> | play youtube <song> | play buttons"),
    }
    // The work is on a thread of its own, which looks for 20 seconds at most.
    std::thread::sleep(Duration::from_secs(25));
}
