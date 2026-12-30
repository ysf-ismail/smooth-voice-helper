//! The microphone light: only while another program has the microphone. Our own listening is no call.
use crate::app::{App, Tick};
use crate::views::topic;
use smooth_core::i18n::tr;
use smooth_platform::mic::{self, Level};
use std::time::{Duration, Instant};

/// A mute of ours stays this long after the last program let go of the microphone: many let go for a moment and take it again.
const LET_GO: Duration = Duration::from_secs(10);

/// Whether the mute stays for now, though no program has the microphone.
fn holds(asked: bool, gone: Duration) -> bool {
    asked && gone < LET_GO
}

#[derive(Clone, Debug, PartialEq)]
pub struct Call {
    /// The program's path or app id.
    pub program: String,
    pub since: Instant,
    pub level: Level,
}

/// How a program is called in the card: the name of its file, without what stands around it.
pub fn name(program: &str) -> &str {
    let file = program.rsplit(['\\', '/']).next().unwrap_or(program);
    let file = file.split(['!', '_']).next().unwrap_or(file);
    let file = file.strip_suffix(".exe").unwrap_or(file);
    file.rsplit('.').next().unwrap_or(file)
}

impl App {
    /// Listen to the level only during such a call: else there is no thread.
    pub fn watch_call(&mut self) {
        let asked = self.mic.as_ref().is_some_and(|m| m.asked());
        // Switching the light off in the middle of a call must not open a microphone that he muted.
        let wanted = (self.st.cfg.bar.mic_light || asked) && !self.run.hands_off;
        let other = self.ears.in_use.microphone.iter().find(|p| wanted && !self.own(p)).cloned();
        match other {
            Some(program) => {
                self.call_gone = None;
                if self.st.call.as_ref().is_none_or(|c| c.program != program) {
                    let since = self.st.call.as_ref().map_or_else(Instant::now, |c| c.since);
                    let level = self.st.call.as_ref().map_or(Level::Quiet, |c| c.level);
                    self.st.call = Some(Call { program, since, level });
                    self.dirty |= topic::PRIVACY;
                }
                if self.mic.is_none() {
                    self.mic = Some(mic::watch(self.link.post(crate::jobs::Msg::Mic)));
                }
            }
            None => {
                let gone = *self.call_gone.get_or_insert_with(Instant::now);
                if holds(asked, gone.elapsed()) {
                    if !self.waiting(Tick::CallGone) {
                        self.after(Tick::CallGone, LET_GO.as_millis() as u64 + 100);
                    }
                    return;
                }
                // Dropped: a mute of ours is taken back.
                self.mic = None;
                self.call_gone = None;
                if asked {
                    self.say(tr("Microphone is open again"), tr("The call is over, so the mute was taken back."));
                }
                if self.st.call.take().is_some() {
                    self.dirty |= topic::PRIVACY;
                }
            }
        }
    }
    pub fn mic_level(&mut self, level: Level) {
        if let Some(c) = self.st.call.as_mut().filter(|c| c.level != level) {
            c.level = level;
            self.dirty |= topic::PRIVACY;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_short_gap_in_a_call_does_not_open_the_microphone() {
        assert!(holds(true, Duration::ZERO) && holds(true, Duration::from_secs(9)));
        assert!(!holds(true, LET_GO));
        assert!(!holds(false, Duration::ZERO), "nothing of ours to keep");
    }

    #[test]
    fn a_program_is_called_by_its_own_name() {
        assert_eq!(name(r"C:\Program Files\Google\Chrome\chrome.exe"), "chrome");
        assert_eq!(name("MSTeams_8wekyb3d8bbwe"), "MSTeams");
        assert_eq!(name("5319275A.WhatsAppDesktop_cv1g1gvanyjgm!App"), "WhatsAppDesktop");
    }
}
