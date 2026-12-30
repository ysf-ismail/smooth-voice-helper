//! One WhatsApp message to one person: "open WhatsApp and tell Q Zebrano I will be ten minutes late".
//!
//! Everything about it that decides something is in here, and nothing in here does anything. `read` takes the sentence apart.
//! The rest answers the questions of whoever carries it out (`platform::whatsapp`), who has to ask before every step: is this
//! WhatsApp, is there exactly one such person, is his chat the one that is open, may it be typed, may it be sent. Where a
//! thing is not known the answer is no, and `Why` says which.
use crate::deed::{all_of, begins, greeted, words};

/// To whom, exactly as he is looked for, and the very text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Note {
    pub who: String,
    pub words: String,
}
/// WhatsApp was meant, and still nobody can tell what is to be sent to whom.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unclear {
    /// Where the name ends and the text begins, or one of them is missing.
    Words,
    /// More than one person, or a group.
    Many,
}

const NAMES: &[&str] = &["whatsapp", "whats app", "whatsapp web", "watsapp", "واتساب", "واتس اب", "الواتساب", "الواتس اب", "واتس", "الواتس"];
const ON: &[&str] = &["on", "in", "via", "through", "over", "using", "with", "from", "علي", "ع", "في", "من"];
const OPEN: &[&str] = &["open up", "open", "launch", "start", "go to", "افتح", "افتحلي", "افتحي", "افتح لي", "تفتح", "تفتحلي"];
const AND: &[&str] = &["and then", "and", "then", "و", "وبعدين", "بعدين"];
/// The name comes right behind these.
const TELL: &[&str] = &[
    "tell", "text", "message", "contact", "write to", "say to", "send a message to", "send a text to", "send message to", "send the message to", "write a message to", "send a text message to", //
    "بلغ", "بلغي", "كلم", "كلمي", "راسل",
];
/// The same, and they name WhatsApp themselves.
const TELL_HERE: &[&str] = &["send a whatsapp to", "send a whatsapp message to", "send whatsapp to", "send whatsapp message to", "send a message on whatsapp to", "write a whatsapp to"];
/// In Arabic the "to" is written onto the name: «قول لعمر».
const TELL_TO: &[&str] = &["قول", "قولي", "ابعت", "ابعتي", "ابعت رساله", "ابعتي رساله", "ابعت مسج", "اكتب"];
/// These are said for many other things too. So nothing is asked back where the rest does not fit.
const PERHAPS: &[&str] = &["send", "let", "find", "search for", "look for", "look up", "go to", "open the chat with", "open the chat of", "open the chat", "دور علي"];
/// Between the name and the text: "send Juno a message saying ...".
const NOUN: &[&str] = &["a message", "a text", "a text message", "a quick message", "رساله", "مسج"];
const NOUN_HERE: &[&str] = &["a whatsapp", "a whatsapp message"];
const LINK: &[&str] = &["that", "saying", "saying that", "and say", "and say that", "to say", "to say that", "to", "know", "know that", "ان", "بان", "انه", "وقول", "تقول"];
/// "Contact Juno and tell him ..."
const HIM: &[&str] = &["tell him", "tell her", "tell them", "text him", "text her", "message him", "message her", "say to him", "say to her", "send him", "send her", "let him", "let her", "قوله", "قولها", "قول له", "قول لها", "ابعتله", "ابعتلها", "بلغه", "بلغها"];
/// Nobody is called that, so a text begins here.
const BEGINS: &[&str] = &[
    "i", "im", "ill", "id", "ive", "we", "were", "well", "weve", "you", "youre", "your", "he", "hes", "she", "shes", "they", "theyre", "it", "its", "there", "theres", "this", "these", "the", "my", "our", //
    "can", "could", "will", "would", "do", "does", "did", "dont", "is", "are", "am", "was", "should", "please", "thanks", "thank you", "hi", "hello", "hey", "sorry", "good morning", "good evening", "good night", "happy", "congratulations", //
    "where", "when", "what", "whats", "why", "how", "who", "if", "not", "no", "yes", "ok", "okay", "lets", "come", "call", "wait", "meet", "today", "tomorrow", "tonight", "everything", "nothing", "a", "an", "some", //
    "اني", "انا", "احنا", "اننا", "انت", "انتي", "هو", "هي", "هما", "عايز", "عاوز", "عايزه", "عاوزه", "ممكن", "لو", "هكون", "هتاخر", "حتاخر", "هاجي", "هوصل", "هكلمك", "جاي", "جايه", "مش", "ما", "ازيك", "عامل", "عامله", "صباح", "مساء", "السلام", //
    "الاجتماع", "النهارده", "بكره", "دلوقتي", "خلاص", "وصلت", "كلمني", "استناني", "شكرا", "في",
];
const MANY: &[&str] = &["and", "or", "&", "و", "او", "everyone", "everybody", "all", "both", "group", "groups", "contacts", "friends", "list", "broadcast", "الكل", "كل", "كلهم", "جروب", "الجروب", "مجموعه", "المجموعه"];
const NOBODY: &[&str] = &["him", "her", "them", "it", "someone", "somebody", "people", "له", "لها", "لهم", "حد"];
const MYSELF: &[&str] = &["me", "us", "from", "about", "لي", "لنا"];
/// "Tell him something" is how one asks what this can do.
const SAYS_NOTHING: &[&str] = &["something", "a thing", "anything", "this", "that", "it", "حاجه"];

/// The longest name, in words.
const LONGEST_NAME: usize = 5;

/// Without what cannot be seen, and with one space between words. What is shown, said, typed and compared is this.
pub fn tidy(s: &str) -> String {
    let unseen = |c: char| matches!(c, '\u{ad}' | '\u{200b}'..='\u{200f}' | '\u{2028}'..='\u{202e}' | '\u{2060}'..='\u{2069}' | '\u{feff}' | '\u{fffc}') || c.is_control() && !c.is_whitespace();
    let seen: String = s.chars().filter(|c| !unseen(*c)).collect();
    seen.split_whitespace().collect::<Vec<_>>().join(" ")
}
/// Whether this is the very name, whatever capitals it is written with. "Juno" is not "Juno Work".
pub fn same_name(a: &str, b: &str) -> bool {
    let low = |s: &str| tidy(s).to_lowercase();
    !low(a).is_empty() && low(a) == low(b)
}
/// "On WhatsApp", and how many words that is.
fn here(w: &[&str]) -> usize {
    let on = begins(w, ON);
    let name = begins(&w[on..], NAMES);
    if on > 0 && name > 0 { on + name } else { 0 }
}

/// What is to be sent to whom, if this sentence asks for a WhatsApp message. `None`: it is about something else.
pub fn read(text: &str) -> Option<Result<Note, Unclear>> {
    let text = &tidy(text)[..];
    let at = |w: &str| w.as_ptr() as usize - text.as_ptr() as usize;
    let end = |w: &str| at(w) + w.len();
    let all = words(text);
    let mut w = greeted(&all).to_vec();
    // "Open WhatsApp and ..."
    let open = begins(&w, OPEN);
    let app = begins(&w[open..], NAMES);
    let front = app > 0;
    if front {
        w.drain(..open + app);
        let and = begins(&w, AND);
        w.drain(..and);
        // «وقول لعمر»: the "and" is written onto the word.
        if let Some(r) = w.first().and_then(|x| x.strip_prefix('و')) {
            let whole = [&[r], &w[1..]].concat();
            if and == 0 && [TELL, TELL_TO].iter().any(|l| begins(&whole, l) > 0) {
                w = whole;
            }
        }
    }
    let (mut n, mut named, mut sure, mut onto) = (begins(&w, TELL), front, true, false);
    for (list, names, certain, arabic) in [(TELL_HERE, true, true, false), (TELL_TO, front, true, true), (PERHAPS, front, false, false)] {
        let k = begins(&w, list);
        if k > n {
            (n, named, sure, onto) = (k, names, certain, arabic);
        }
    }
    // "WhatsApp Juno that ..."
    let verb = front && open == 0 && n == 0;
    if n == 0 && !verb {
        return None;
    }
    let r = &w[n..];
    if r.is_empty() || begins(r, MYSELF) > 0 {
        return None;
    }
    // "Tell all my contacts on WhatsApp ..."
    if sure && all_of(&r[..1], MANY) && (named || (1..r.len()).any(|i| here(&r[i..]) > 0)) {
        return Some(Err(Unclear::Many));
    }
    let cut = split(r, |x| text[end(x)..].starts_with([',', ':', '،']), verb);
    // "Send the photo to Juno", "find Juno", "let Juno go": other things, unless what follows shows that it is a message.
    if n > 0 && !sure {
        let how = cut.as_ref().map(|c| c.how)?;
        let fits = match w[0] {
            _ if begins(&w, &["send"]) > 0 => how == How::Noun,
            _ if begins(&w, &["let"]) > 0 => how == How::Know,
            _ => how == How::Him,
        };
        if !fits {
            return None;
        }
    }
    let (last, mut stop) = (r.len(), text.len());
    let mut behind = cut.as_ref().map_or(last, |c| c.text);
    named |= cut.as_ref().is_some_and(|c| c.named);
    // "... on WhatsApp" at the very end is not a part of the text, unless it was said before already.
    if !named {
        let k = (2..=4.min(last)).find(|k| here(&r[last - k..]) == *k)?;
        stop = at(r[last - k]);
        behind = behind.min(last - k);
    }
    let unclear = |u| (sure && !verb).then_some(Err(u));
    let Some(cut) = cut else { return unclear(Unclear::Words) };
    let mut name = text[at(r[0])..end(r[cut.name - 1])].to_string();
    if onto {
        name = match name.strip_prefix('ل') {
            Some(x) if x.starts_with('ل') => format!("ا{x}"),
            Some(x) => x.trim_start_matches('\u{640}').trim().to_string(),
            None => return None,
        };
    }
    let who = words(&name);
    if cut.many || who.iter().any(|x| all_of(&[x], MANY)) {
        return Some(Err(Unclear::Many));
    }
    if who.is_empty() || who.len() > LONGEST_NAME || all_of(&who, NOBODY) || behind >= last {
        return unclear(Unclear::Words);
    }
    // From the end of what was said before it, so that nothing in front of its first word gets lost.
    let from = end(r[behind - 1]);
    let said = text.get(from..stop).unwrap_or_default();
    let quoted = said.trim_start_matches([',', ':', '،', ' ']).starts_with(['"', '\u{201c}']);
    let mut said = said.trim_start_matches([',', ':', '،', ' ', '.']).trim_end_matches([',', '،', ' ']);
    if quoted {
        said = said.trim_matches(['"', '\u{201c}', '\u{201d}']);
    }
    let its = words(said);
    if its.is_empty() || all_of(&its, SAYS_NOTHING) {
        return unclear(Unclear::Words);
    }
    Some(Ok(Note { who: name, words: said.into() }))
}
/// Where the name ends and where the text begins, in words.
struct Cut {
    name: usize,
    text: usize,
    /// WhatsApp was named between them.
    named: bool,
    /// More names came behind a comma.
    many: bool,
    how: How,
}
/// What the name ended at.
#[derive(Clone, Copy, PartialEq, Eq)]
enum How {
    /// "a message"
    Noun,
    /// "know that"
    Know,
    /// "and tell him"
    Him,
    Else,
}
/// The first place where a name can end. `stop`: whether a comma follows this word. `strict`: only a "that" counts.
fn split(r: &[&str], stop: impl Fn(&str) -> bool, strict: bool) -> Option<Cut> {
    for i in 1..r.len().min(LONGEST_NAME + 3) {
        let rest = &r[i..];
        let link = |from: usize| from + begins(&r[from..], LINK);
        let cut = |text, named, how| Some(Cut { name: i, text, named, many: false, how });
        let know = |from: usize| if begins(&r[from..], &["know"]) > 0 { How::Know } else { How::Else };
        if strict {
            if begins(rest, LINK) > 0 && begins(rest, &["to", "know"]) == 0 {
                return cut(link(i), true, How::Else);
            }
            continue;
        }
        let on = here(rest);
        if on > 0 {
            // "Tell Juno on WhatsApp that ...", and "contact Juno on WhatsApp and tell him ..."
            let him = tells_him(&r[i + on..]);
            return cut(link(i + on + him), true, if him > 0 { How::Him } else { know(i + on) });
        }
        let him = tells_him(rest);
        if him > 0 {
            return cut(link(i + him), false, How::Him);
        }
        let (noun, its) = (begins(rest, NOUN), begins(rest, NOUN_HERE));
        if noun.max(its) > 0 {
            let on = here(&r[i + noun.max(its)..]);
            return cut(link(i + noun.max(its) + on), its > noun || on > 0, How::Noun);
        }
        if begins(rest, LINK) > 0 {
            return cut(link(i), false, know(i));
        }
        if begins(rest, BEGINS) > 0 {
            return cut(i, false, How::Else);
        }
        if stop(r[i - 1]) {
            // "Tell Juno, Pippa and Moss that ...": an "and", and only behind it the text.
            let next = (1..rest.len().min(8)).find(|k| begins(&rest[*k..], LINK) > 0 || begins(&rest[*k..], BEGINS) > 0);
            let many = next.is_some_and(|k| rest[..k].iter().any(|x| all_of(&[x], AND)));
            return Some(Cut { name: i, text: i, named: false, many, how: How::Else });
        }
    }
    None
}
fn tells_him(w: &[&str]) -> usize {
    let and = begins(w, AND);
    let him = begins(&w[and..], HIM);
    if him > 0 {
        return and + him;
    }
    w.first().and_then(|x| x.strip_prefix('و')).map_or(0, |x| begins(&[&[x], &w[1..]].concat(), HIM))
}

/// Why it was not sent. Every one of them but `Unsure` means that nothing has left.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Why {
    /// The browser of the settings is not there, or Windows names none.
    NoBrowser,
    /// It is one that shows its page in another way, such as Firefox.
    OtherBrowser,
    /// The page did not come, or something on it is not where it is expected.
    NoPage,
    Layout,
    SignedOut,
    /// WhatsApp says that it is in use in another tab.
    Elsewhere,
    /// There is something in the search box that is not ours.
    Searching,
    Nobody,
    Two,
    WrongChat,
    Group,
    /// Something of his is in the box for the text already.
    Draft,
    /// Another window or another field has the keyboard now, or a key is held down.
    Moved,
    /// What stands in the box is not what he has said yes to.
    Changed,
    /// The game, the lock, the switch in the settings, or he has closed it.
    Stopped,
    /// The button was pressed, and it cannot be seen that it went. It is not pressed again.
    Unsure,
}

/// Whether this is the address of WhatsApp itself, and of nobody who looks like it.
pub fn is_whatsapp(url: &str) -> bool {
    url.strip_prefix("https://web.whatsapp.com").is_some_and(|r| r.is_empty() || r.starts_with(['/', '?', '#']))
}
/// Whether a tab of the browser is called what WhatsApp calls its own: "(3) WhatsApp". What the browser writes behind it does
/// not count. The address is looked at afterwards.
pub fn is_tab(name: &str) -> bool {
    let name = name.trim();
    let name = name.strip_prefix('(').and_then(|r| r.split_once(") ")).filter(|(n, _)| n.chars().all(|c| c.is_ascii_digit() || c == '+')).map_or(name, |r| r.1);
    ["WhatsApp", "WhatsApp Web"].iter().any(|n| name.strip_prefix(n).is_some_and(|r| r.is_empty() || r.starts_with(" - ")))
}
/// Which of the results is the person. `rows`: for every place where exactly this name stands, the row it is in. Only one
/// row may have it.
pub fn pick(rows: &[usize]) -> Result<usize, Why> {
    let first = *rows.first().ok_or(Why::Nobody)?;
    if rows.iter().all(|r| *r == first) { Ok(0) } else { Err(Why::Two) }
}
/// Whether the results have come to rest: the last three looks have seen the same.
pub fn settled(looks: &[Vec<usize>]) -> bool {
    matches!(looks, [.., a, b, c] if !c.is_empty() && a == b && b == c)
}

/// On the screen: left, top, right, bottom.
pub type Place = (i32, i32, i32, i32);
/// Whether they stand side by side in one line, as the name and the picture do at the head of a chat.
pub fn beside(a: Place, b: Place) -> bool {
    let (middle, other) = ((a.1 + a.3) / 2, (b.1 + b.3) / 2);
    a.3 > a.1 && b.3 > b.1 && (b.1..b.3).contains(&middle) | (a.1..a.3).contains(&other)
}
/// Whether this place belongs to the head of the open chat: in the line of its picture, and above the box for the text. The
/// rows of the list may lie in the same line, so `list`, where they end, is on its left.
pub fn at_head(place: Place, picture: Place, text: Place, list: i32) -> bool {
    beside(place, picture) && place.0 >= picture.0.min(list) && place.0 >= list && place.3 <= text.1
}

/// What can be seen of the chat that is open. None of it is a message.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Chat {
    /// How many boxes for a text there are, and what the only one is called.
    pub boxes: usize,
    pub label: String,
    /// What stands in it.
    pub draft: String,
    /// The picture at its head, and how often exactly this name stands beside it.
    pub heads: usize,
    pub titles: usize,
    pub group: bool,
}
/// Whether the open chat is that of this person.
pub fn right_chat(c: &Chat, who: &str) -> Result<(), Why> {
    if c.boxes != 1 || c.heads != 1 {
        return Err(Why::Layout);
    }
    if c.group {
        return Err(Why::Group);
    }
    if c.titles == 0 {
        return Err(Why::WrongChat);
    }
    // Some versions write the name on the box as well. Then it has to be the same one.
    match ["Type a message to ", "Type to "].iter().find_map(|p| c.label.strip_prefix(p)) {
        Some(x) if x.starts_with("group ") && !same_name(x, who) => Err(Why::Group),
        Some(x) if !same_name(x, who) => Err(Why::WrongChat),
        _ => Ok(()),
    }
}
/// Before the first letter.
pub fn may_type(c: &Chat, who: &str) -> Result<(), Why> {
    right_chat(c, who)?;
    if tidy(&c.draft).is_empty() { Ok(()) } else { Err(Why::Draft) }
}
/// Right before the button is pressed: the chat once more, the whole text, one button, and the keyboard where it was.
pub fn may_send(c: &Chat, note: &Note, buttons: usize, here: bool) -> Result<(), Why> {
    if !here {
        return Err(Why::Moved);
    }
    right_chat(c, &note.who)?;
    if tidy(&c.draft) != note.words {
        return Err(Why::Changed);
    }
    if buttons == 1 { Ok(()) } else { Err(Why::Layout) }
}
/// After it: the box of the same chat is empty again.
pub fn went(c: &Chat, who: &str) -> bool {
    right_chat(c, who).is_ok() && tidy(&c.draft).is_empty()
}

#[cfg(test)]
mod tests {
    use super::*;
    fn note(who: &str, words: &str) -> Option<Result<Note, Unclear>> {
        Some(Ok(Note { who: who.into(), words: words.into() }))
    }
    #[test]
    fn his_own_ways_of_asking() {
        for said in [
            "open WhatsApp and tell Q Zebrano I will be ten minutes late",
            "Hey Claude, open WhatsApp and tell Q Zebrano that I will be ten minutes late",
            "open whats app and contact Q Zebrano and tell him I will be ten minutes late",
            "open what's app and message Q Zebrano, I will be ten minutes late",
            "please tell Q Zebrano on WhatsApp that I will be ten minutes late",
            "tell Q Zebrano I will be ten minutes late on WhatsApp",
            "contact Q Zebrano on WhatsApp and tell him that I will be ten minutes late",
            "send a WhatsApp message to Q Zebrano saying I will be ten minutes late",
            "send a message to Q Zebrano on WhatsApp: I will be ten minutes late",
            "send Q Zebrano a WhatsApp saying \"I will be ten minutes late\"",
            "can you let Q Zebrano know that I will be ten minutes late on whatsapp",
            "WhatsApp Q Zebrano that I will be ten minutes late",
        ] {
            assert_eq!(read(said), note("Q Zebrano", "I will be ten minutes late"), "{said}");
        }
        // Not a letter of the text is changed, and what ends it stays.
        assert_eq!(read("tell Juno on WhatsApp: are you home? Call me, please!"), note("Juno", "are you home? Call me, please!"));
        assert_eq!(read("open whatsapp and tell the doctor to call me"), note("the doctor", "call me"));
    }
    #[test]
    fn the_same_in_arabic() {
        for (said, who, words) in [
            ("افتح الواتساب وقول لعمر إني هتأخر عشر دقايق", "عمر", "إني هتأخر عشر دقايق"),
            ("قول لعمر على الواتساب إن الاجتماع اتأجل", "عمر", "الاجتماع اتأجل"),
            ("ابعت رسالة لعمر على الواتساب هتأخر شوية", "عمر", "هتأخر شوية"),
            ("افتح واتساب وابعت للدكتور أنا جاي", "الدكتور", "أنا جاي"),
            ("افتح الواتساب وكلم عمر وقوله أنا جاي", "عمر", "أنا جاي"),
        ] {
            assert_eq!(read(said), note(who, words), "{said}");
        }
    }
    #[test]
    fn what_is_about_something_else_is_left_alone() {
        for said in [
            "", "open whatsapp", "whatsapp", "whatsapp web", "whatsapp is down", "open whatsapp and play music", "is whatsapp down", "tell me about whatsapp", "tell me how old whatsapp is on whatsapp",
            "tell Q Zebrano I will be late", "tell Garden to start with the fence", "send the photo to Juno on whatsapp", "send Juno the file on whatsapp", "open whatsapp and search for cats", "how do I tell Juno on whatsapp that I am late",
            "message from Juno on whatsapp", "close whatsapp", "افتح الواتساب", "قول صباح الخير", "افتح الواتساب وشغل اغنيه",
        ] {
            assert_eq!(read(said), None, "{said}");
        }
    }
    #[test]
    fn half_of_it_is_asked_back() {
        for said in ["open whatsapp and tell Juno", "tell him on whatsapp that I am late", "open whatsapp and contact Q Zebrano and tell him something", "message Juno on whatsapp", "open whatsapp and tell Juno that"] {
            assert_eq!(read(said), Some(Err(Unclear::Words)), "{said}");
        }
    }
    #[test]
    fn never_to_several() {
        for said in [
            "open whatsapp and tell Juno and Pippa that I am late", "tell everyone on whatsapp that I am late", "open whatsapp and tell the family group I am late", "open whatsapp and tell Juno, Pippa and Moss that I am late",
            "tell all my contacts on whatsapp that we moved", "افتح الواتساب وقول للكل اني هتاخر",
        ] {
            assert_eq!(read(said), Some(Err(Unclear::Many)), "{said}");
        }
    }
    #[test]
    fn garbage_is_no_message_and_no_crash() {
        for said in ["tell", "tell on whatsapp", "open whatsapp and", "open whatsapp and tell", "whatsapp ,", "send a whatsapp to", "tell , on whatsapp : ,", "قول ل على الواتساب", "افتح الواتساب و", "\u{202e}\u{200f}", "tell ل on whatsapp that \"\""] {
            assert!(!matches!(read(said), Some(Ok(_))), "{said}");
        }
        // What cannot be seen is not sent, and no line ends in it: that would be an Enter.
        let Some(Ok(n)) = read("tell Juno on whatsapp that all\n is \u{202e}well\u{0}") else { panic!() };
        assert_eq!(n.words, "all is well");
        assert!(!n.words.chars().any(char::is_control));
    }
    #[test]
    fn a_name_is_the_whole_name() {
        assert!(same_name("Q Zebrano", "q  zebrano\u{200e}") && same_name("عمر", "عمر"));
        for other in ["Q Zebrano Work", "Zebrano", "Q. Zebrano", "Q Zebrane", ""] {
            assert!(!same_name("Q Zebrano", other), "{other}");
        }
        assert!(!same_name("", ""));
    }
    #[test]
    fn only_whatsapp_itself() {
        for url in ["https://web.whatsapp.com", "https://web.whatsapp.com/", "https://web.whatsapp.com/?a=b"] {
            assert!(is_whatsapp(url), "{url}");
        }
        for url in ["http://web.whatsapp.com/", "https://web.whatsapp.com.evil.example/", "https://web.whatsapp.com@evil.example/", "https://evil.example/https://web.whatsapp.com/", "https://www.whatsapp.com/", ""] {
            assert!(!is_whatsapp(url), "{url}");
        }
        assert!(["WhatsApp", "(3) WhatsApp", "(99+) WhatsApp", "WhatsApp - Memory usage - 300 MB", "WhatsApp Web"].iter().all(|t| is_tab(t)));
        assert!(!["WhatsApp tips", "What is WhatsApp", "(new) WhatsApp", "Inbox", ""].iter().any(|t| is_tab(t)));
    }
    #[test]
    fn two_of_the_same_name_are_nobody() {
        assert_eq!((pick(&[]), pick(&[4]), pick(&[4, 4]), pick(&[4, 5])), (Err(Why::Nobody), Ok(0), Ok(0), Err(Why::Two)));
        assert!(!settled(&[]) && !settled(&[vec![1], vec![1]]) && !settled(&[vec![], vec![], vec![]]));
        assert!(!settled(&[vec![1], vec![1], vec![1, 2]]) && settled(&[vec![1, 2], vec![1], vec![1], vec![1]]));
    }
    #[test]
    fn the_head_of_the_chat_is_where_the_name_counts() {
        // The list ends at 500. The picture is at its right, the box far below.
        let (picture, text) = ((520, 100, 560, 140), (600, 900, 1200, 940));
        assert!(at_head((580, 102, 700, 122), picture, text, 500));
        // In the list, in a message, and in the box.
        for place in [(100, 102, 200, 122), (580, 300, 700, 320), (600, 905, 700, 930), (580, 0, 700, 0)] {
            assert!(!at_head(place, picture, text, 500), "{place:?}");
        }
    }
    fn chat() -> Chat {
        Chat { boxes: 1, label: "Type a message".into(), draft: String::new(), heads: 1, titles: 1, group: false }
    }
    #[test]
    fn the_wrong_chat_gets_nothing() {
        let who = "Q Zebrano";
        assert_eq!(may_type(&chat(), who), Ok(()));
        assert_eq!(may_type(&Chat { label: "Type a message to q zebrano".into(), titles: 2, ..chat() }, who), Ok(()));
        for (c, why) in [
            (Chat { titles: 0, ..chat() }, Why::WrongChat),
            (Chat { label: "Type a message to Pippa".into(), ..chat() }, Why::WrongChat),
            (Chat { label: "Type to group Q Zebrano".into(), ..chat() }, Why::Group),
            (Chat { group: true, ..chat() }, Why::Group),
            (Chat { boxes: 0, ..chat() }, Why::Layout),
            (Chat { boxes: 2, ..chat() }, Why::Layout),
            (Chat { heads: 0, ..chat() }, Why::Layout),
            (Chat { draft: "mine".into(), ..chat() }, Why::Draft),
        ] {
            assert_eq!(may_type(&c, who), Err(why), "{c:?}");
        }
    }
    #[test]
    fn it_is_sent_only_as_he_said_yes_to_it() {
        let n = Note { who: "Q Zebrano".into(), words: "I am late".into() };
        let c = Chat { draft: "I am\u{a0}late\n".into(), ..chat() };
        assert_eq!(may_send(&c, &n, 1, true), Ok(()));
        assert_eq!(may_send(&c, &n, 1, false), Err(Why::Moved));
        assert_eq!((may_send(&c, &n, 0, true), may_send(&c, &n, 2, true)), (Err(Why::Layout), Err(Why::Layout)));
        for draft in ["", "I am lat", "I am latex", "x I am late", "i am late"] {
            assert_eq!(may_send(&Chat { draft: draft.into(), ..chat() }, &n, 1, true), Err(Why::Changed), "{draft}");
        }
        // He has gone to another chat in between.
        assert_eq!(may_send(&Chat { titles: 0, ..c.clone() }, &n, 1, true), Err(Why::WrongChat));
        assert!(went(&chat(), "Q Zebrano") && !went(&c, "Q Zebrano") && !went(&Chat { titles: 0, ..chat() }, "Q Zebrano"));
    }
}
