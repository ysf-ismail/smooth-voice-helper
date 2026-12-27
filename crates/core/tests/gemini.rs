//! The same program for somebody whose helper is Gemini. The name is one switch for the whole process, so all of it is one test
//! in a process of its own.
use smooth_core::ask::{self, Wish};
use smooth_core::config::{Config, Maker};
use smooth_core::deed;
use smooth_core::i18n::tr;
use smooth_core::who;

#[test]
fn it_is_hey_gemini_everywhere() {
    who::set(Config::parse("[ai]\nmaker = \"gemini\"\n").ai.maker);
    assert_eq!((who::maker(), who::wake(), who::maker().who(), who::model()), (Maker::Gemini, "Hey Gemini", "Gemini", "hey_gemini.npz"));

    let known = |n: &str| ["notepad", "gemini", "كروم"].contains(&n.to_lowercase().as_str());
    let wish = |t: &str| ask::read(t, &known);
    let notepad = Wish::Open("notepad".into());
    for called in ["hey gemini", "Hey Gemini,", "hi gemini", "OK Gemini", "okay gemini", "hey jiminy", "Hey gemeni,"] {
        assert_eq!(wish(&format!("{called} open notepad")), notepad, "{called}");
    }
    for called in ["يا جيميناي", "هاي جيميناي"] {
        assert_eq!(wish(&format!("{called} افتح كروم")), Wish::Open("كروم".into()), "{called}");
    }
    // Orders that are done here at once, and questions for it.
    for called in ["hey gemini", "Hey Gemini,", "hey jiminy", "يا جيميناي", "هاي جيميناي"] {
        let told = deed::read(&format!("{called} volume 20"), &known);
        assert!(told.is_some() && told == deed::read("volume 20", &known), "{called}");
    }
    assert_eq!(wish("ask gemini zebra"), Wish::Question("zebra".into()));
    // It is a name of its own too.
    assert_eq!((wish("open gemini"), wish("hey gemini, open gemini")), (Wish::Open("gemini".into()), Wish::Open("gemini".into())));
    assert!(ask::sites().any(|s| s.0 == "Gemini" && s.1.starts_with("https://gemini.google.com")));
    // The other one is somebody else now.
    assert_ne!(wish("hey claude open notepad"), notepad);

    // What stands on the screen, in both languages.
    let en = who::maker().named(tr("Ask Claude here"));
    smooth_core::i18n::set_polish(true);
    let pl = who::maker().named(tr("Ask Claude here"));
    smooth_core::i18n::set_polish(false);
    assert_eq!((en.as_str(), pl.as_str()), ("Ask Gemini here", "Zapytaj Gemini tutaj"));
    // The program Claude, for whoever has it, is not the helper.
    assert_eq!(tr("Ask Claude"), "Ask Claude");

    who::set(Maker::Claude);
    assert_eq!((wish("hey claude open notepad"), who::maker().named(tr("Ask Claude here"))), (notepad, "Ask Claude here".into()));
    assert!(!ask::sites().any(|s| s.0 == "Gemini"));
}
