//! Small talk: "how are you" needs no AI and no internet. Only whole sentences count, so a real question that begins the
//! same way still goes to the helper.

const FILL: [&str; 16] = ["hey", "hi", "claude", "gemini", "bro", "man", "buddy", "today", "doing", "so", "ok", "okay", "يا", "كلود", "جيميناي", "النهارده"];
const HOW: [&str; 12] = ["how are you", "how r u", "how are u", "how is it going", "hows it going", "how are things", "whats up", "what is up", "sup", "how do you feel", "you good", "are you okay"];
const THANKS: [&str; 5] = ["thank you so much", "thank you very much", "thanks a lot", "good job", "well done"];
const HOW_AR: [&str; 8] = ["ازيك", "إزيك", "عامل ايه", "عامل إيه", "اخبارك ايه", "أخبارك إيه", "اخبارك", "كيف حالك"];

fn bare(said: &str) -> String {
    let plain: String = said.to_lowercase().chars().filter(|c| c.is_alphanumeric() || c.is_whitespace()).collect();
    let words: Vec<&str> = plain.split_whitespace().collect();
    let keep = |w: &&str| !FILL.contains(w);
    match (words.iter().position(|w| keep(&w)), words.iter().rposition(|w| keep(&w))) {
        (Some(a), Some(b)) => words[a..=b].join(" "),
        _ => String::new(),
    }
}
/// What to say to that. `turn` is any number: it is not always the same words.
pub fn talk(said: &str, turn: u64) -> Option<&'static str> {
    let b = bare(said);
    let one = |v: &[&'static str]| Some(v[(turn % v.len() as u64) as usize]);
    // "Doing" stands at the end of "how are you doing", and is gone by now.
    if HOW.contains(&b.as_str()) {
        one(&["I'm good, thanks. What do you need?", "All good here. What are we doing?", "Doing great. What's next?"])
    } else if THANKS.contains(&b.as_str()) {
        one(&["Any time.", "You're welcome."])
    } else if HOW_AR.iter().any(|h| bare(h) == b) {
        one(&["تمام الحمد لله. أقدر أساعد في إيه؟", "كله تمام. نعمل إيه دلوقتي؟"])
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn small_talk_is_answered_here_and_nothing_else_is() {
        for s in ["how are you?", "How are you", "hey claude how are you doing today", "hey gemini how are you", "What's up bro?", "hows it going", "Thank you so much!", "ازيك", "عامل إيه؟"] {
            assert!(talk(s, 1).is_some(), "{s}");
        }
        for s in ["", "hey", "how are you going to open that", "how are the exams", "what's up with the wifi", "how is it going with the video", "open spotify", "who are you"] {
            assert_eq!(talk(s, 1), None, "{s}");
        }
        assert_ne!(talk("how are you", 0), talk("how are you", 1));
        // They go through the same door as an answer from Claude, as text in quotes.
        for n in 0..6 {
            for s in ["how are you", "good job", "ازيك"] {
                assert!(!talk(s, n).unwrap().contains(['"', '\\', '\n']));
            }
        }
    }
}
