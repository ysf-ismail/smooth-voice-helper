//! While music plays and nothing else is to be told, the small island goes softly round: the song's name, then the
//! greeting, then only the cover and its bars for the rest of the minute.
use crate::app::{App, Tick};
use crate::state::{Pill, State, Turn};
use crate::views::topic;
use smooth_motion::Style;
use std::time::{Duration, Instant};

const ROUND: Duration = Duration::from_secs(60);
const TITLE: Duration = Duration::from_secs(8);
const GREETING: Duration = Duration::from_secs(5);

/// What is on show this long after a song began, and how long it stays.
pub fn turn(since: Duration) -> (Turn, Duration) {
    let t = Duration::from_millis((since.as_millis() % ROUND.as_millis()) as u64);
    if t < TITLE {
        (Turn::Title, TITLE - t)
    } else if t < TITLE + GREETING {
        (Turn::Greeting, TITLE + GREETING - t)
    } else {
        (Turn::Tiny, ROUND - t)
    }
}

/// Whether there is anything to take turns with, leaving aside whether anybody can see it.
pub fn goes_round(st: &State) -> bool {
    st.cfg.bar.island && crate::layout::high(st) && st.swollen.is_none() && st.pill() == Pill::Media && st.track.as_ref().is_some_and(|t| t.playing) && crate::views::bar::talk(st).is_none()
}

impl App {
    /// Sees to it that the right one is on show, and asks to be woken for the next one. Without a next one: no timer.
    pub fn turns(&mut self) {
        let unseen = !self.visible || self.locked || self.game || self.playing || self.screens.iter().all(|s| self.covered.contains(&s.m.id));
        let now = Instant::now();
        let next = (!unseen && goes_round(&self.st)).then(|| turn(now.saturating_duration_since(self.st.turn_since)));
        let on = next.map_or(Turn::Tiny, |n| n.0);
        if self.st.turn != on {
            self.st.turn = on;
            self.dirty |= topic::PILL;
        }
        match next {
            Some((_, left)) => self.later(Tick::Turn, left.as_millis() as u64 + 1),
            None => self.cancel(Tick::Turn),
        }
    }
}

/// With "Calm" one takes the place of the other: the glass does not travel.
pub fn still(st: &State, style: Style) -> bool {
    style == Style::Calm && crate::views::bar::tiny(st)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_minute_goes_title_greeting_and_then_small() {
        let s = Duration::from_secs;
        assert_eq!(turn(s(0)), (Turn::Title, s(8)));
        assert_eq!(turn(s(7)), (Turn::Title, s(1)));
        assert_eq!(turn(s(8)), (Turn::Greeting, s(5)));
        assert_eq!(turn(s(13)), (Turn::Tiny, s(47)));
        assert_eq!(turn(s(59)), (Turn::Tiny, s(1)));
        assert_eq!(turn(s(60)), (Turn::Title, s(8)));
    }
}
