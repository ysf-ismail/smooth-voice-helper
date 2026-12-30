//! What the helper may answer, read strictly: one field that is not known, and the whole answer counts for nothing.
use crate::brain::{clean, cut};
use crate::reply::{bare, name_of, Fields, Read};
use serde_json::Value;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum To {
    Up,
    Down,
    Left,
    Right,
}
impl To {
    pub fn word(self) -> &'static str {
        match self {
            To::Up => "up",
            To::Down => "down",
            To::Left => "left",
            To::Right => "right",
        }
    }
}
/// The keys there are. Never the Windows key, never alt with F4, never ctrl with alt.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
    /// A small letter or a digit.
    Ctrl(char),
    CtrlShift(char),
    Alt(char),
    /// 2 to 12.
    F(u8),
    Enter,
    Tab,
    BackTab,
    Escape,
    Arrow(To),
    Home,
    End,
    PageUp,
    PageDown,
    Delete,
    Backspace,
    Space,
}
impl Key {
    pub fn read(name: &str) -> Option<Key> {
        let n = name.trim().to_ascii_lowercase().replace(' ', "");
        let one = |s: &str| {
            let mut c = s.chars();
            c.next().filter(|x| x.is_ascii_alphanumeric() && c.next().is_none())
        };
        Some(match n.as_str() {
            "enter" | "return" => Key::Enter,
            "tab" => Key::Tab,
            "shift+tab" => Key::BackTab,
            "escape" | "esc" => Key::Escape,
            "up" => Key::Arrow(To::Up),
            "down" => Key::Arrow(To::Down),
            "left" => Key::Arrow(To::Left),
            "right" => Key::Arrow(To::Right),
            "home" => Key::Home,
            "end" => Key::End,
            "pageup" => Key::PageUp,
            "pagedown" => Key::PageDown,
            "delete" | "del" => Key::Delete,
            "backspace" => Key::Backspace,
            "space" => Key::Space,
            n => {
                if let Some(c) = n.strip_prefix("ctrl+shift+") {
                    Key::CtrlShift(one(c)?)
                } else if let Some(c) = n.strip_prefix("ctrl+") {
                    Key::Ctrl(one(c)?)
                } else if let Some(c) = n.strip_prefix("alt+") {
                    Key::Alt(one(c)?)
                } else {
                    let f = n.strip_prefix('f').filter(|f| !f.starts_with(['0', '+']))?.parse::<u8>().ok()?;
                    (2..=12).contains(&f).then_some(Key::F(f))?
                }
            }
        })
    }
    pub fn word(self) -> String {
        match self {
            Key::Ctrl(c) => format!("ctrl+{c}"),
            Key::CtrlShift(c) => format!("ctrl+shift+{c}"),
            Key::Alt(c) => format!("alt+{c}"),
            Key::F(n) => format!("f{n}"),
            Key::Enter => "enter".into(),
            Key::Tab => "tab".into(),
            Key::BackTab => "shift+tab".into(),
            Key::Escape => "escape".into(),
            Key::Arrow(t) => t.word().into(),
            Key::Home => "home".into(),
            Key::End => "end".into(),
            Key::PageUp => "pageup".into(),
            Key::PageDown => "pagedown".into(),
            Key::Delete => "delete".into(),
            Key::Backspace => "backspace".into(),
            Key::Space => "space".into(),
        }
    }
}

/// One action. The numbers are those of the list it was answered to.
#[derive(Clone, Debug, PartialEq)]
pub enum Do {
    Press(usize),
    Double(usize),
    Right(usize),
    /// `add`: behind what is there.
    Type { at: usize, text: String, add: bool },
    /// An entry of this combo or list, or this entry itself.
    Choose { at: usize, item: Option<String> },
    Check { at: usize, on: bool },
    Scroll { at: usize, to: To },
    Key(Key),
    Wait(u8),
    /// A place in the picture, and what is there in the helper's words.
    Point { x: u32, y: u32, what: String },
    /// A new folder of this name, in the one that is open in the Explorer. It is made with its name at once, so that nothing has to be
    /// renamed afterwards.
    Folder(String),
    /// From one place in the picture to another with the button held, in a program to draw with. What is drawn, in the helper's words.
    Drag { from: (u32, u32), to: (u32, u32), what: String },
    Open(String),
}
impl Do {
    /// The thing it is about.
    pub fn at(&self) -> Option<usize> {
        match self {
            Do::Press(n) | Do::Double(n) | Do::Right(n) => Some(*n),
            Do::Type { at, .. } | Do::Choose { at, .. } | Do::Check { at, .. } | Do::Scroll { at, .. } => Some(*at),
            Do::Key(_) | Do::Wait(_) | Do::Point { .. } | Do::Drag { .. } | Do::Folder(_) | Do::Open(_) => None,
        }
    }
    /// The places in the picture that it is about.
    pub fn spots(&self) -> Vec<(u32, u32)> {
        match self {
            Do::Point { x, y, .. } => vec![(*x, *y)],
            Do::Drag { from, to, .. } => vec![*from, *to],
            _ => vec![],
        }
    }
}
#[derive(Clone, Debug, PartialEq)]
pub struct Step {
    pub act: Do,
    /// The helper thinks he should be asked. It can say so, and never the opposite.
    pub risky: bool,
}
#[derive(Clone, Debug, PartialEq)]
pub enum Answer {
    Do { steps: Vec<Step>, why: String },
    Done(String),
    Stuck(String),
    Ask { question: String, options: Vec<String> },
}

const WHOLE: usize = 64 * 1024;
const MOST: usize = 4;
const SAY: usize = 240;
const TEXT: usize = 12_000;
const NAME: usize = 200;

/// The error says why, in words of ours, and never quotes the answer.
pub fn read(text: &str) -> Read<Answer> {
    if text.len() > WHOLE {
        return Err("too long");
    }
    let v: Value = serde_json::from_str(bare(text)).map_err(|_| "not one JSON object")?;
    let v = v.as_object().ok_or("not one JSON object")?;
    let words = |k: &str| -> Read<String> {
        let t = cut(&clean(v.get(k).and_then(Value::as_str).ok_or("a wrong type")?), SAY);
        if t.is_empty() { Err("an empty text") } else { Ok(t) }
    };
    if v.contains_key("do") {
        fields(v, &["do", "why", "risky"])?;
        let all = v["do"].as_array().ok_or("do is no list")?;
        if all.is_empty() || all.len() > MOST {
            return Err("too many actions, or none");
        }
        let risky = flag(v, "risky")?;
        let mut steps = vec![];
        for a in all {
            let mut s = step(a.as_object().ok_or("an action is no object")?)?;
            s.risky |= risky;
            steps.push(s);
        }
        let why = if v.contains_key("why") { words("why")? } else { String::new() };
        return Ok(Answer::Do { steps, why });
    }
    if v.contains_key("ask") {
        fields(v, &["ask", "options"])?;
        let options = match v.get("options") {
            None => vec![],
            Some(o) => o.as_array().ok_or("options is no list")?.iter().map(|o| o.as_str().map(|o| cut(&clean(o), 60)).filter(|o| !o.is_empty()).ok_or("an option is no text")).collect::<Read<Vec<_>>>()?,
        };
        if options.len() > 5 {
            return Err("too many options");
        }
        return Ok(Answer::Ask { question: words("ask")?, options });
    }
    if v.contains_key("done") {
        fields(v, &["done"])?;
        return Ok(Answer::Done(words("done")?));
    }
    fields(v, &["stuck"])?;
    Ok(Answer::Stuck(words("stuck")?))
}

fn fields(f: &Fields, known: &[&str]) -> Read<()> {
    if f.keys().all(|k| known.contains(&k.as_str())) { Ok(()) } else { Err("an unknown field") }
}
fn flag(f: &Fields, k: &str) -> Read<bool> {
    match f.get(k) {
        None => Ok(false),
        Some(Value::Bool(b)) => Ok(*b),
        Some(_) => Err("a wrong type"),
    }
}
/// Text with its line breaks, and without signs that nobody sees.
fn lines(t: &str) -> String {
    t.replace("\r\n", "\n").split('\n').map(|l| l.replace('\t', "\u{1}").chars().filter(|c| *c == '\u{1}' || !unseen(*c)).map(|c| if c == '\u{1}' { '\t' } else { c }).collect::<String>()).collect::<Vec<_>>().join("\n")
}
fn unseen(c: char) -> bool {
    c.is_control() || matches!(c, '\u{ad}' | '\u{200b}' | '\u{202a}'..='\u{202e}' | '\u{2060}'..='\u{2069}' | '\u{feff}' | '\u{e0000}'..='\u{e007f}')
}
fn step(f: &Fields) -> Read<Step> {
    const KINDS: [&str; 13] = ["press", "double", "right", "type", "choose", "check", "scroll", "key", "wait", "point", "drag", "folder", "open"];
    let mut which = KINDS.iter().filter(|k| f.contains_key(**k));
    let (Some(kind), None) = (which.next(), which.next()) else { return Err("an unknown action") };
    let only = |more: &[&str]| fields(f, &[&[*kind, "risky"], more].concat());
    let at = || f[*kind].as_u64().filter(|n| (1..100_000).contains(n)).map(|n| n as usize).ok_or("a number that is none");
    let word = |k: &str| f.get(k).and_then(Value::as_str).ok_or("a wrong type");
    let act = match *kind {
        "press" | "double" | "right" => {
            only(&[])?;
            match *kind {
                "press" => Do::Press(at()?),
                "double" => Do::Double(at()?),
                _ => Do::Right(at()?),
            }
        }
        "type" => {
            only(&["text", "add"])?;
            let text = lines(word("text")?);
            if text.chars().count() > TEXT {
                return Err("a text that is too long");
            }
            Do::Type { at: at()?, text, add: flag(f, "add")? }
        }
        "choose" => {
            only(&["item"])?;
            let item = if f.contains_key("item") { Some(cut(&clean(word("item")?), NAME)).filter(|i| !i.is_empty()) } else { None };
            Do::Choose { at: at()?, item }
        }
        "check" => {
            only(&["on"])?;
            Do::Check { at: at()?, on: f.get("on").and_then(Value::as_bool).ok_or("a wrong type")? }
        }
        "scroll" => {
            only(&["to"])?;
            let to = match word("to")? {
                "up" => To::Up,
                "down" => To::Down,
                "left" => To::Left,
                "right" => To::Right,
                _ => return Err("an unknown word"),
            };
            Do::Scroll { at: at()?, to }
        }
        "key" => {
            only(&[])?;
            Do::Key(Key::read(word("key")?).ok_or("a key that is not on the list")?)
        }
        "wait" => {
            only(&[])?;
            Do::Wait(f["wait"].as_f64().filter(|s| (0.0..=5.0).contains(s)).ok_or("a number out of range")?.ceil().max(1.0) as u8)
        }
        "point" | "drag" => {
            only(&["what"])?;
            let p = f[*kind].as_array().filter(|p| p.len() == if *kind == "drag" { 4 } else { 2 }).ok_or("a point that is none")?;
            let n = |i: usize| p[i].as_f64().filter(|n| (0.0..20_000.0).contains(n)).map(|n| n as u32).ok_or("a point that is none");
            let what = cut(&clean(word("what")?), NAME);
            if what.is_empty() {
                return Err("an empty text");
            }
            if *kind == "drag" { Do::Drag { from: (n(0)?, n(1)?), to: (n(2)?, n(3)?), what } } else { Do::Point { x: n(0)?, y: n(1)?, what } }
        }
        "folder" => {
            only(&[])?;
            let name = word("folder")?.trim();
            // Not made shorter or cleaner: then it would be another name than the one that was answered.
            if name.is_empty() || name.chars().count() > NAME || name.chars().any(unseen) {
                return Err("a name that is none");
            }
            Do::Folder(name.into())
        }
        _ => {
            only(&[])?;
            Do::Open(name_of(f, "open")?)
        }
    };
    Ok(Step { act, risky: flag(f, "risky")? })
}

#[cfg(test)]
mod tests {
    use super::*;
    fn one(a: &str) -> Read<Do> {
        match read(&format!(r#"{{"do":[{a}],"why":"x"}}"#))? {
            Answer::Do { mut steps, .. } => Ok(steps.remove(0).act),
            _ => Err("something else"),
        }
    }
    #[test]
    fn every_action() {
        let x = String::from;
        for (a, d) in [
            (r#"{"press":12}"#, Do::Press(12)),
            (r#"{"double":1}"#, Do::Double(1)),
            (r#"{"right":3}"#, Do::Right(3)),
            (r#"{"type":13,"text":"لبن\nعيش"}"#, Do::Type { at: 13, text: x("لبن\nعيش"), add: false }),
            (r#"{"type":13,"text":"a\tb","add":true}"#, Do::Type { at: 13, text: x("a\tb"), add: true }),
            (r#"{"type":13,"text":""}"#, Do::Type { at: 13, text: x(""), add: false }),
            (r#"{"choose":4,"item":"PDF"}"#, Do::Choose { at: 4, item: Some(x("PDF")) }),
            (r#"{"choose":4}"#, Do::Choose { at: 4, item: None }),
            (r#"{"check":5,"on":false}"#, Do::Check { at: 5, on: false }),
            (r#"{"scroll":6,"to":"down"}"#, Do::Scroll { at: 6, to: To::Down }),
            (r#"{"key":"Ctrl+Shift+S"}"#, Do::Key(Key::CtrlShift('s'))),
            (r#"{"wait":2.5}"#, Do::Wait(3)),
            (r#"{"point":[640,200.6],"what":"the brush"}"#, Do::Point { x: 640, y: 200, what: x("the brush") }),
            (r#"{"folder":" Invoices 2026 "}"#, Do::Folder(x("Invoices 2026"))),
            (r#"{"drag":[10,20,300.4,40],"what":"the roof"}"#, Do::Drag { from: (10, 20), to: (300, 40), what: x("the roof") }),
            (r#"{"open":"Excel"}"#, Do::Open(x("Excel"))),
        ] {
            assert_eq!(one(a), Ok(d), "{a}");
        }
    }
    #[test]
    fn what_is_not_known_refuses_all_of_it() {
        for a in [
            r#"{"press":12,"and":1}"#, r#"{"press":12,"key":"enter"}"#, r#"{"press":0}"#, r#"{"press":"12"}"#, r#"{"press":-1}"#, r#"{"run":"x"}"#, r#"{}"#, r#"{"type":1}"#, r#"{"check":1}"#, r#"{"scroll":1,"to":"in"}"#,
            r#"{"folder":" "}"#, r#"{"folder":5}"#, r#"{"folder":"a\nb"}"#, r#"{"folder":"x","in":"C:\\"}"#, r#"{"drag":[1,2],"what":"x"}"#, r#"{"drag":[1,2,3,4,5,6],"what":"x"}"#, r#"{"drag":[1,2,3,-4],"what":"x"}"#, r#"{"drag":[1,2,3,4]}"#, r#"{"point":[1,2,3,4],"what":"x"}"#, r#"{"wait":6}"#, r#"{"wait":-1}"#, r#"{"point":[1],"what":"x"}"#, r#"{"point":[1,2]}"#, r#"{"point":[1,2],"what":" "}"#, r#"{"point":[-1,2],"what":"x"}"#, r#"{"press":1,"risky":"yes"}"#, r#"{"press":1,"risky":false,"safe":true}"#,
            r#"{"open":"https://evil.example"}"#, r#"{"open":"C:\\x.exe"}"#, r#"{"open":"cmd.exe"}"#, r#"{"open":"Uninstall Steam"}"#,
        ] {
            assert!(one(a).is_err(), "{a}");
        }
        for t in [
            "", "x", "[]", "{}", r#"{"done":""}"#, r#"{"done":"a","do":[]}"#, r#"{"done":"a","note":"b"}"#, r#"{"do":[]}"#, r#"{"do":{"press":1}}"#, r#"{"do":[{"press":1},{"press":1},{"press":1},{"press":1},{"press":1}]}"#,
            r#"{"do":[{"press":1}],"goal":"new"}"#, r#"{"ask":"x","options":["1","2","3","4","5","6"]}"#, r#"{"ask":"x","options":[1]}"#, r#"{"stuck":5}"#, r#"{"do":[{"press":1}],"done":"x"}"#,
        ] {
            assert!(read(t).is_err(), "{t}");
        }
    }
    #[test]
    fn the_ends_and_the_question() {
        assert_eq!(read("```json\n{\"done\":\"It is\\nthere.\"}\n```"), Ok(Answer::Done("It is there.".into())));
        assert_eq!(read(r#"{"stuck":"no"}"#), Ok(Answer::Stuck("no".into())));
        assert_eq!(read(r#"{"ask":"Which?","options":["a","b"]}"#), Ok(Answer::Ask { question: "Which?".into(), options: vec!["a".into(), "b".into()] }));
        // Said for all of them.
        let Ok(Answer::Do { steps, why }) = read(r#"{"do":[{"press":1},{"press":2,"risky":true}],"risky":true}"#) else { panic!() };
        assert!(steps.iter().all(|s| s.risky) && why.is_empty());
    }
    #[test]
    fn only_these_keys() {
        for k in ["ctrl+s", "ctrl+shift+n", "alt+f", "f2", "f12", "enter", "tab", "shift+tab", "escape", "up", "down", "left", "right", "home", "end", "pageup", "pagedown", "delete", "backspace", "space", "ctrl+1"] {
            assert_eq!(Key::read(k).map(Key::word).as_deref(), Some(k));
        }
        for k in ["win", "win+r", "alt+f4", "ctrl+alt+delete", "ctrl+alt+a", "alt+ctrl+a", "printscreen", "f1", "f4+alt", "f13", "f02", "a", "1", "alt+tab", "alt+space", "ctrl+escape", "ctrl+shift+escape", "shift+delete", "ctrl+enter", "", "ctrl+", "ctrl+س", "ctrl+shift+alt+x"] {
            assert_eq!(Key::read(k), None, "{k}");
        }
    }
    #[test]
    fn signs_that_nobody_sees_are_not_typed() {
        assert_eq!(one("{\"type\":1,\"text\":\"a\\u202eb\\u0007c\\u200b\\r\\nd\"}"), Ok(Do::Type { at: 1, text: "abc\nd".into(), add: false }));
    }
}
