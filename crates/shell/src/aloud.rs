//! Answers out loud: only to somebody who has just spoken, or when a long job is done.
//!
//! The words are made in `core::speech` and the sound in `platform::speak`. Here is only when: never in a game, in a call,
//! behind the lock, with the sound off or while the microphone is open. While it speaks, nobody listens for the name, or
//! it would hear itself. The greeting is the one exception: the microphone stays open, and hears nothing meanwhile.
use crate::app::{App, Tick};
use crate::jobs::Msg;
use crate::views::topic;
use smooth_core::speech::{self, Quiet, Said, What};
use smooth_platform::speak::{self, Engine, How, Spoken};
use smooth_platform::util;
use std::time::{Duration, Instant};

/// What is answered later than this belongs to nothing that was said.
const STILL: Duration = Duration::from_secs(90);
/// The room is quiet again so long after the last word, in milliseconds.
const ECHO: u64 = 400;

#[derive(Default)]
pub struct Mouth {
    /// What is being said now, and a moment after it.
    now: Option<u32>,
    /// How many things were said. It decides how polite the next one is.
    turn: u32,
    /// When somebody has spoken, and whether it was Arabic.
    heard: Option<(Instant, bool)>,
    /// Several orders in one sentence are answered in one.
    many: Option<Vec<What>>,
}
impl Mouth {
    pub fn speaks(&self) -> bool {
        self.now.is_some()
    }
    /// Somebody has said this, so an answer may be heard too.
    pub fn was_told(&mut self, t: &str) {
        self.heard = Some((Instant::now(), speech::in_arabic(t)));
    }
    /// The hand does it now: whoever clicks and types gets no speeches.
    pub fn by_hand(&mut self) {
        self.heard = None;
    }
    /// What is answered was said, and no hand has been at it since.
    pub fn by_voice(&self) -> bool {
        self.heard.is_some()
    }
    fn language(&self, long: bool, now: Instant) -> Option<bool> {
        let recent = self.heard.filter(|h| now.saturating_duration_since(h.0) < STILL).map(|h| h.1);
        recent.or(long.then_some(false))
    }
}

impl App {
    /// Say it, if this is the moment for it. What was still being said ends.
    pub fn speak(&mut self, what: What) {
        if let Some(v) = &mut self.mouth.many {
            return v.push(what);
        }
        let long = matches!(what, What::Finished(_));
        let arabic = match &what {
            What::Finished(t) => Some(speech::in_arabic(t)),
            // Asked for by voice or by hand, so what comes back is said aloud.
            What::Reply(t) => self.mouth.language(long, Instant::now()).or(Some(speech::in_arabic(t))),
            _ => self.mouth.language(long, Instant::now()),
        };
        let Some(arabic) = arabic else { return };
        // Whoever has just asked wants to hear the answer, also when nothing else may disturb him.
        if !self.may_speak(self.ears.turn.is_some(), long && self.quiet()) {
            return;
        }
        self.mouth.turn = self.mouth.turn.wrapping_add(1);
        let Some(text) = speech::aloud(&Said { turn: self.mouth.turn, arabic, now: util::local_now(), maker: self.st.cfg.ai.maker, what }) else { return };
        self.cancel(Tick::Mouth);
        self.quieter(true);
        self.shows_saying(Some(text.clone()));
        self.mouth.now = Some(speak::say(&text, &self.how(), self.link.post(Msg::Spoken)));
        self.wait_for_word();
    }
    fn may_speak(&self, listening: bool, quiet_hours: bool) -> bool {
        let quiet = Quiet {
            on: self.st.cfg.speech.on,
            muted: self.st.sound.muted || self.st.sound.volume <= 0.0,
            locked: self.locked,
            game: self.playing,
            full_screen: !self.covered.is_empty(),
            call: !self.nobody_talks(),
            listening,
            by_voice: true,
            quiet_hours,
        };
        !self.run.hands_off && speech::may(&quiet)
    }
    fn how(&self) -> How {
        let c = &self.st.cfg.speech;
        How {
            engine: if c.natural { Engine::Helper } else { Engine::Windows },
            voice: c.voice.clone(),
            voice_ar: c.voice_ar.clone(),
            rate: c.rate,
            pitch: c.pitch,
            volume: 1.0,
        }
    }
    /// He has only said the name, and waits. The listening goes on: what he says next is his order.
    pub fn greet(&mut self, turn: u32) {
        if !self.st.cfg.speech.greet || !self.may_speak(false, false) {
            return;
        }
        // If it is not there, because there was no internet or somebody has cleaned up, it is there the next time.
        self.keep_greeting();
        self.cancel(Tick::Mouth);
        let text = self.greeting();
        self.shows_saying(Some(text.clone()));
        self.mouth.now = Some(speak::greet(&text, &self.how(), turn, &util::data_dir(), self.link.post(Msg::Spoken)));
    }
    fn greeting(&self) -> String {
        let c = &self.st.cfg;
        speech::greeting(&speech::called(&c.speech.call_me, &c.general.name))
    }
    /// So that it comes at once when it is wanted. After the start, and when something about it has changed.
    pub fn keep_greeting(&self) {
        let c = &self.st.cfg;
        if c.speech.on && c.speech.greet && c.search.wake && !self.run.hands_off && smooth_platform::voice::can_wake() {
            speak::keep_greeting(&self.greeting(), &self.how(), &util::data_dir());
        }
    }
    pub fn spoken(&mut self, s: Spoken) {
        if let Spoken::Ended(id) = s {
            if self.mouth.now == Some(id) {
                if self.ears.turn.is_none() {
                    self.quieter(false);
                }
                self.later(Tick::Mouth, ECHO);
            }
        }
    }
    /// What was said has died away in the room: it listens for its name again.
    pub fn mouth_rests(&mut self) {
        self.mouth.now = None;
        self.shows_saying(None);
        self.listen_next();
        self.wait_for_word();
    }
    /// The pill at the top and the orb show what is being said.
    fn shows_saying(&mut self, words: Option<String>) {
        if self.st.speaking != words {
            self.st.speaking = words;
            self.dirty |= topic::PILL | topic::VIEW;
        }
    }
    /// Stop in the middle of the word.
    pub fn be_silent(&mut self) {
        if self.mouth.speaks() {
            speak::hush();
        }
    }
    /// What follows belongs together, and is answered together.
    pub fn speak_once(&mut self) {
        self.mouth.many = Some(vec![]);
    }
    /// All of it is done. `says`: what Claude has to say about it, which goes before our own words.
    pub fn spoke_once(&mut self, says: Option<&str>) {
        let mut v = self.mouth.many.take().unwrap_or_default();
        match says {
            Some(s) => self.speak(What::Reply(s.into())),
            None if v.len() == 1 => self.speak(v.remove(0)),
            None if !v.is_empty() => self.speak(What::Several(v)),
            None => {}
        }
    }
    /// The button in the settings.
    pub fn try_voice(&mut self) {
        self.be_silent();
        self.mouth.was_told("");
        self.speak(What::Answer(speech::Fact::Time));
        self.mouth.by_hand();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_who_spoke_is_answered() {
        let (mut m, now) = (Mouth::default(), Instant::now());
        assert_eq!(m.language(false, now), None);
        // A long job is announced, whoever gave it.
        assert_eq!(m.language(true, now), Some(false));
        m.was_told("الساعة كام");
        assert!(m.by_voice());
        assert_eq!(m.language(false, Instant::now()), Some(true));
        m.was_told("what time is it");
        assert_eq!(m.language(false, Instant::now()), Some(false));
        assert_eq!(m.language(false, Instant::now() + STILL), None);
        m.by_hand();
        assert!(!m.by_voice());
        assert_eq!(m.language(false, Instant::now()), None);
    }
    #[test]
    fn whoever_types_the_next_question_is_not_answered_out_loud() {
        // The panel may still be open from what was said, and only the line is new.
        let typed = crate::app::body(include_str!("input.rs"), "pub fn edited(&mut self, f: Field)");
        assert!(typed.find("self.mouth.by_hand();").unwrap() < typed.find("match f {").unwrap());
        // What was heard goes another way to the line.
        assert!(!crate::app::body(include_str!("hear.rs"), "fn write(&mut self, t: &str)").contains("edited("));
    }
    #[test]
    fn a_greeting_keeps_to_the_same_rules() {
        let own = include_str!("aloud.rs");
        // It is asked the same as everything else that is said. Only the open microphone is no reason: that is what it is for.
        for (head, asks) in [("pub fn greet(&mut self, turn: u32)", "self.may_speak(false, false)"), ("pub fn speak(&mut self, what: What)", "self.may_speak(self.ears.turn.is_some(), long && self.quiet())")] {
            let code = crate::app::body(own, head);
            assert!(code.find(asks).unwrap() < code.find("speak::").unwrap(), "{head}");
        }
        assert!(crate::app::body(own, "fn may_speak(").contains("!self.run.hands_off && speech::may(&quiet)"));
        // Whatever ends the listening ends the greeting too: a key, a click, the lock, a game.
        assert!(crate::app::body(include_str!("hear.rs"), "fn ends_listening(&mut self)").contains("self.be_silent();"));
        // Only for the listening that is going on.
        let heard = crate::app::body(include_str!("hear.rs"), "pub fn heard(&mut self");
        assert!(heard.find("if self.ears.turn != Some(turn) {").unwrap() < heard.find("Heard::Alone => self.greet(turn),").unwrap());
        // And he has only to speak, and it is still.
        assert!(heard.contains("Heard::Over => self.be_silent(),"));
    }
    #[test]
    fn what_plays_is_loud_again_before_the_bar_ends() {
        // Nobody reads the news any more that it is quiet, so it is not left to `spoken`.
        let end = crate::app::body(include_str!("app.rs"), "fn leave(&mut self)");
        let at = |t: &str| end.find(t).unwrap_or_else(|| panic!("{t}"));
        assert!(at("speak::hush()") < at("self.quieter(false);") && at("self.quieter(false);") < at("audio::wait_raised("));
        assert!(at("audio::wait_raised(") < at("self.save()") && at("self.save()") < at("taskbar::give_back("));
    }
}
