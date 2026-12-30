//! The download ring: what the folder shows and what the browser says, put together for the pill and the dock.
use crate::app::{App, Tick};
use crate::state::*;
use crate::views::topic;
use smooth_core::downloads::{Folder, Seen};
use smooth_core::i18n::tr;
use smooth_platform::taskband::Progress;
use smooth_platform::{downloads, taskband};
use std::collections::HashMap;
use std::time::{Duration, Instant};

const BROWSERS: [&str; 7] = ["chrome.exe", "brave.exe", "msedge.exe", "firefox.exe", "opera.exe", "vivaldi.exe", "arc.exe"];
/// How long the tick stands after a file has arrived.
const TICK: Duration = Duration::from_millis(1500);

/// The ring around a program in the dock.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Ring {
    /// Nobody knows how far it is.
    Turning,
    Share(f32),
    Done,
}

#[derive(Default)]
pub struct Downloading {
    watch: Option<(Option<downloads::Watch>, Option<taskband::Band>)>,
    coming: Vec<(String, u64)>,
    /// For each browser window that shows progress: how far, where it knows.
    said: HashMap<isize, Option<f32>>,
    done: Option<Instant>,
}

impl Downloading {
    /// A browser window said something.
    fn hear(&mut self, window: isize, p: Progress) {
        match p {
            Progress::State(0 | 4) => {
                self.said.remove(&window);
            }
            Progress::State(1) => {
                self.said.insert(window, None);
            }
            Progress::State(_) => {}
            Progress::Value(v) => {
                self.said.insert(window, Some(v));
            }
        }
    }
}

/// One file and one window that says how far: that is its share. Anything else cannot be told apart, and no share is made
/// up.
fn share(files: usize, said: &HashMap<isize, Option<f32>>) -> Option<f32> {
    match (files, said.len()) {
        (0 | 1, 1) => said.values().next().copied().flatten(),
        _ => None,
    }
}

fn downloads_of(coming: &[(String, u64)], said: &HashMap<isize, Option<f32>>) -> Vec<Download> {
    let share = share(coming.len(), said);
    if coming.is_empty() && !said.is_empty() {
        return vec![Download { name: tr("Download").into(), share }];
    }
    coming.iter().map(|f| Download { name: f.0.clone(), share }).collect()
}

/// How much is there, for where nobody knows how much there will be.
pub fn so_far(bytes: u64) -> String {
    let mb = bytes as f64 / 1_048_576.0;
    let size = if mb >= 1024.0 { format!("{:.1} GB", mb / 1024.0) } else { format!("{:.0} MB", mb.max(1.0)) };
    tr("{} so far").replace("{}", &size)
}

impl App {
    /// Watch only while the switch is on: off, there is no thread and no property.
    pub fn watch_downloads(&mut self) {
        let wanted = self.st.cfg.bar.download_ring && !self.run.hands_off;
        if wanted == self.downloading.watch.is_some() {
            return;
        }
        if !wanted {
            self.downloading = Downloading::default();
            return self.tell_downloads();
        }
        let tell = self.link.post(crate::jobs::Msg::Downloads);
        let (mut folder, began) = (Folder::default(), Instant::now());
        let mut last = Seen::default();
        let watch = downloads::watch(move |list| {
            let seen = folder.look(list, began.elapsed().as_secs());
            let going = !seen.coming.is_empty();
            if seen.done || seen.coming != last.coming {
                last = Seen { coming: seen.coming.clone(), done: false };
                tell(seen);
            }
            going
        });
        let band = taskband::start(self.link.post(|(w, p)| crate::jobs::Msg::Progress(w, p)));
        self.downloading.watch = Some((watch, band));
    }
    pub fn downloads_seen(&mut self, seen: Seen) {
        if self.downloading.watch.is_none() {
            return;
        }
        self.downloading.coming = seen.coming;
        if seen.done {
            self.downloading.done = Some(Instant::now() + TICK);
            self.after(Tick::Downloaded, TICK.as_millis() as u64);
        }
        self.tell_downloads();
    }
    pub fn progress_said(&mut self, window: isize, p: Progress) {
        let browser = self.st.wins.iter().any(|w| w.hwnd == window && BROWSERS.iter().any(|b| file(&w.exe).eq_ignore_ascii_case(b)));
        if browser && self.downloading.watch.is_some() {
            self.downloading.hear(window, p);
            self.tell_downloads();
        }
    }
    /// What has changed goes into the state, and the bar is painted again.
    pub fn tell_downloads(&mut self) {
        let open: Vec<isize> = self.st.wins.iter().map(|w| w.hwnd).collect();
        let d = &mut self.downloading;
        d.said.retain(|w, _| open.contains(w));
        d.done = d.done.filter(|t| *t > Instant::now());
        let list = downloads_of(&d.coming, &d.said);
        let ring = match (&list[..], d.done) {
            ([], Some(_)) => Some(Ring::Done),
            ([], None) => None,
            _ => Some(share(d.coming.len(), &d.said).map_or(Ring::Turning, Ring::Share)),
        };
        // On the browser that says it, else on the first open one.
        let window = d.said.keys().next().copied();
        let bytes = d.coming.iter().map(|f| f.1).sum::<u64>();
        let app = self
            .st
            .wins
            .iter()
            .find(|w| window.map_or_else(|| BROWSERS.iter().any(|b| file(&w.exe).eq_ignore_ascii_case(b)), |h| w.hwnd == h))
            .and_then(|w| self.st.owner.get(&w.hwnd).cloned());
        // After the tick there is no window to choose from any more than before: it stands where the ring was.
        let app = app.or_else(|| self.st.ring.as_ref().map(|r| r.0.clone()));
        let ring = app.zip(ring).map(|(a, r)| (a, r, if bytes > 0 && r == Ring::Turning { so_far(bytes) } else { String::new() }));
        if (&self.st.downloads, &self.st.ring) != (&list, &ring) {
            (self.st.downloads, self.st.ring) = (list, ring);
            self.dirty |= topic::PILL | topic::APPS;
        }
    }
}

fn file(path: &str) -> &str {
    path.rsplit(['\\', '/']).next().unwrap_or(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_share_is_only_said_where_it_is_certain() {
        let mut d = Downloading::default();
        let one = [("a".to_string(), 5)];
        assert_eq!(downloads_of(&one, &d.said)[0].share, None);
        d.hear(1, Progress::State(2));
        d.hear(1, Progress::Value(0.4));
        assert_eq!(downloads_of(&one, &d.said)[0].share, Some(0.4));
        let two = [("a".to_string(), 5), ("b".to_string(), 6)];
        assert!(downloads_of(&two, &d.said).iter().all(|x| x.share.is_none()), "several files, one number");
        d.hear(2, Progress::Value(0.9));
        assert_eq!(downloads_of(&one, &d.said)[0].share, None, "two windows");
        d.hear(2, Progress::State(0));
        d.hear(1, Progress::State(1));
        assert_eq!(downloads_of(&one, &d.said)[0].share, None, "unknown");
        d.hear(1, Progress::State(0));
        assert!(downloads_of(&[], &d.said).is_empty());
    }
}
