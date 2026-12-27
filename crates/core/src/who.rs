//! What the helper is called. `ai.maker` in the settings decides, and this is the one place that knows what it is called by:
//! the name, the words it is called by and the file with these words. (A text of ours about the helper gets its name from
//! `Maker::named`, and from nowhere else.)
use crate::config::Maker;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};

static GEMINI: AtomicBool = AtomicBool::new(false);

/// As the settings say. Set at the start and whenever they change.
pub fn set(m: Maker) {
    GEMINI.store(m == Maker::Gemini, Relaxed);
}
pub fn maker() -> Maker {
    if GEMINI.load(Relaxed) {
        Maker::Gemini
    } else {
        Maker::Claude
    }
}
fn either<T>(claude: T, gemini: T) -> T {
    match maker() {
        Maker::Claude => claude,
        Maker::Gemini => gemini,
    }
}
/// The words the microphone waits for, as every text on screen writes them. It is called so too where it says something.
pub fn wake() -> &'static str {
    either("Hey Claude", "Hey Gemini")
}
/// The file with the wake word. `ears.py` knows these two names and no other.
pub fn model() -> &'static str {
    either("hey_claude.npz", "hey_gemini.npz")
}

/// What it is called by, with the ways in which that is written down when it was heard. Only at the front: "open Chrome and
/// Claude" keeps its Claude.
const CLAUDE: &[&str] = &[
    "hey claude", "hi claude", "ok claude", "okay claude", "hey cloud", "hey claud", "hey clod", "hey clawed", "hey jarvis", "hey travis", "hey jervis", //
    "هاي كلود", "هاي كلاود", "يا كلود", "يا كلاود", "هيي كلود", "اوكي كلود", "هاي جارفيس", "هاي جارفس", "يا جارفيس", "يا جارفس",
];
const GEMINI_CALLS: &[&str] = &[
    "hey gemini", "hi gemini", "ok gemini", "okay gemini", "hey jiminy", "hey gemeni", "hey jimini", "hey jemini", "hey geminy", "hey gimini", "hey gemni", "hi jiminy", "hi gemeni", //
    "هاي جيميناي", "يا جيميناي", "هيي جيميناي", "اوكي جيميناي", "هاي جيمناي", "يا جيمناي", "هاي جمناي", "يا جمناي", "هاي جيميني", "يا جيميني", "هاي جيمني", "يا جيمني", "هاي جميني", "يا جميني",
];
pub(crate) fn calls() -> &'static [&'static str] {
    either(CLAUDE, GEMINI_CALLS)
}
/// A question for it, and what follows is the question.
pub(crate) fn asks() -> &'static [&'static str] {
    either(&["ask claude", "اسأل كلود"], &["ask gemini", "اسأل جيميناي"])
}

#[cfg(test)]
mod tests {
    use super::*;
    /// Nobody has chosen anything: it is Claude, as ever. The other one is tried in `tests/gemini.rs`, in a process of its
    /// own, because this is one switch for the whole program.
    #[test]
    fn it_is_claude_until_the_settings_say_otherwise() {
        assert_eq!((maker(), wake(), model()), (Maker::Claude, "Hey Claude", "hey_claude.npz"));
        assert!(calls().contains(&"hey claude") && !calls().iter().any(|c| c.contains("gemini")));
    }
}
