//! The one door through which the bar changes something on the laptop, so that an automatic check can keep it shut.
use crate::app::App;
use smooth_platform::{audio, media, net, power, util};
use std::time::Duration;

pub enum Out {
    Audio(audio::Cmd),
    Net(net::Cmd),
    Light(power::Cmd),
    Media(media::Cmd),
    /// A path, a link, a page of the settings.
    Open(String),
    /// The sound of an alarm, on or off.
    Ring(bool),
}
impl Out {
    fn kind(&self) -> &'static str {
        match self {
            Out::Audio(_) => "sound",
            Out::Net(_) => "network",
            Out::Light(_) => "brightness",
            Out::Media(_) => "player",
            Out::Open(_) => "open",
            Out::Ring(_) => "alarm",
        }
    }
}
impl App {
    pub fn out(&self, o: Out) {
        if self.run.hands_off {
            // Only what kind of thing it was. Never an address or a title.
            return eprintln!("not done: {}", o.kind());
        }
        match o {
            Out::Audio(c) => drop(self.to.audio.send(c)),
            Out::Net(c) => drop(self.to.net.send(c)),
            Out::Light(c) => drop(self.to.light.send(c)),
            Out::Media(c) => drop(self.to.media.send(c)),
            Out::Open(u) => {
                let browser = self.st.cfg.search.browser.clone();
                util::thread("open", move || {
                    if u.starts_with("ms-screenclip:") {
                        // Our own panel should not be in the picture.
                        std::thread::sleep(Duration::from_millis(350));
                    }
                    if web(&u) {
                        util::open_web(&u, &browser);
                    } else {
                        util::open(&u);
                    }
                });
            }
            Out::Ring(on) => util::ring(on),
        }
    }
}
/// Whether it is for a browser.
fn web(u: &str) -> bool {
    ["http://", "https://"].iter().any(|s| u.get(..s.len()).is_some_and(|x| x.eq_ignore_ascii_case(s)))
}

#[cfg(test)]
mod tests {
    /// Whoever sends something past the door is found here. What only looks may go directly.
    #[test]
    fn with_hands_off_nothing_leaves() {
        let looks = ["audio::Cmd::Watch(", "net::Cmd::Scan", "net::Cmd::Refresh", "power::Cmd::Refresh", "notify::Cmd::"];
        for (name, code) in [("acts.rs", include_str!("acts.rs")), ("claude.rs", include_str!("acts/claude.rs")), ("input.rs", include_str!("input.rs")), ("app.rs", include_str!("app.rs")), ("remind.rs", include_str!("remind.rs"))] {
            for (n, line) in code.lines().enumerate() {
                let sends = ["audio", "net", "light", "media"].iter().any(|s| line.contains(&format!("self.to.{s}.send(")));
                assert!(!sends || looks.iter().any(|l| line.contains(l)), "{name}:{}: {line}", n + 1);
                assert!(!line.contains("util::open(") && !line.contains("util::open_web(") && !line.contains("util::ring("), "{name}:{}: {line}", n + 1);
            }
        }
    }
    #[test]
    fn what_is_for_a_browser() {
        assert!(super::web("https://example.com") && super::web("HTTP://example.com"));
        assert!(!super::web("ms-settings:") && !super::web("spotify:search:x") && !super::web("http") && !super::web("C:\\x"));
    }
}
