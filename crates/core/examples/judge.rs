//! Asks the judge of Pilot about a window that is made up. Nothing is looked at, nothing is started and nothing is done: it reads
//! a file and prints lines.
//!
//! judge <file.json>          one window, or a list of them
//!
//! {"said":"go to example.com and tidy up", "exe":"brave.exe", "title":"Shop - Brave", "pages":["https://example.com/"],
//!  "things":[{"kind":"button","name":"Delete all","page":true},
//!            {"kind":"edit","name":"Address and search bar","value":"example.com"}],
//!  "try":[{"press":1},{"key":"enter"}]}
//!
//! The number of a thing is its place in "things", from 1. A window can also have: "class", "program", "dialogs" (titles), "folder",
//! "clip" ({"text":"..","more":true}), "app", "dark" (something on it could not be read). A link without "link" leads nobody knows where. A thing: "value", "on", "secret", "focused", "layer", "page", "lines", "more", "link", "marked",
//! "does" ("opens" or "selects"), "file" (its true ending), "folder" (its true path). The actions are those that the helper has, as they stand
//! in `PILOT`.
use serde_json::{json, Value};
use smooth_core::pilot::list::list;
use smooth_core::pilot::{door, fits, go, may_picture, question, read, shown, Answer, Clip, Does, Kind, Look, Real, Scope, Thing};

fn text(v: &Value, k: &str) -> String {
    v[k].as_str().unwrap_or("").into()
}
fn all<T>(v: &Value, f: impl Fn(&Value) -> T) -> Vec<T> {
    v.as_array().map(|a| a.iter().map(f).collect()).unwrap_or_default()
}
fn thing(v: &Value) -> Thing {
    const KINDS: [Kind; 15] = [
        Kind::Button, Kind::Link, Kind::Edit, Kind::Document, Kind::Checkbox, Kind::Radio, Kind::Tab, Kind::MenuItem, Kind::ListItem, Kind::TreeItem, Kind::Combo, Kind::Slider, Kind::Cell, Kind::Image, Kind::Text,
    ];
    let named = text(v, "kind");
    let yes = |k: &str| v[k].as_bool().unwrap_or(false);
    Thing {
        kind: KINDS.into_iter().find(|k| k.word() == named).unwrap_or_else(|| panic!("there is no kind {named:?}")),
        name: text(v, "name"),
        value: text(v, "value"),
        more: yes("more"),
        on: v["on"].as_bool(),
        secret: yes("secret"),
        focused: yes("focused"),
        layer: v["layer"].as_u64().unwrap_or(0) as u32,
        page: yes("page"),
        lines: yes("lines"),
        marked: v["marked"].as_bool(),
        link: text(v, "link"),
        does: match v["does"].as_str() {
            Some("opens") => Does::Opens,
            Some("selects") => Does::Selects,
            _ => Does::Unknown,
        },
        real: v["file"].as_str().map(|e| Real::File(e.into())).or(v["folder"].as_str().map(|p| Real::Folder(p.into()))),
        ..Default::default()
    }
}
fn judge(v: &Value) {
    let exe = text(v, "exe");
    let program = v["program"].as_str().map_or_else(|| exe.trim_end_matches(".exe").to_string(), String::from);
    let l = Look {
        program,
        exe,
        class: text(v, "class"),
        title: text(v, "title"),
        pages: all(&v["pages"], |p| p.as_str().unwrap_or("").into()),
        things: all(&v["things"], thing),
        dialogs: all(&v["dialogs"], |p| p.as_str().unwrap_or("").into()),
        folder: text(v, "folder"),
        dark: v["dark"].as_bool().unwrap_or(false),
        clip: v["clip"].as_object().map(|c| Clip { text: c.get("text").and_then(Value::as_str).unwrap_or("").into(), more: c.get("more").and_then(Value::as_bool).unwrap_or(false) }),
        ..Default::default()
    };
    let c = Scope { said: text(v, "said"), goal: text(v, "said"), app: text(v, "app"), ..Default::default() };
    println!("door: {:?}, a picture may be taken: {}", door(&l), may_picture(&l));
    println!("goes out: {}", question(&c, &[], &list(&l).text, None));
    for one in all(&v["try"], Value::clone) {
        let at = |n: usize| n.checked_sub(1);
        match read(&json!({"do": [one], "why": "x"}).to_string()) {
            Ok(Answer::Do { steps, .. }) => {
                let s = &steps[0];
                let g = go(&s.act, s.risky, &l, &c, at);
                println!("{one} -> {g:?}");
                if let Err(e) = fits(&s.act, &l, at) {
                    println!("    it is not even tried: {e}");
                }
                println!("    he would be shown: {}", shown(&s.act, g, &l, at).map_or("nothing, it cannot be shown whole and is not done".into(), |s| s.text));
            }
            a => println!("{one} -> not understood: {a:?}"),
        }
    }
    println!();
}
fn main() {
    let file = std::env::args().nth(1).expect("the way to call it stands at the top of judge.rs");
    let v: Value = serde_json::from_str(&std::fs::read_to_string(file).expect("the file")).expect("JSON");
    match &v {
        Value::Array(a) => a.iter().for_each(judge),
        v => judge(v),
    }
}
