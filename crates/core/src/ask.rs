//! What somebody means who says or types "open ...". Speech and typing are read the same way, and nothing in here
//! opens anything.
use crate::config::Maker;
use crate::search::{encode, fold, mark};
use crate::who;
use std::collections::HashSet;

#[derive(Clone, Debug, PartialEq)]
pub enum Wish {
    /// An order, and the name of what is to be opened.
    Open(String),
    /// Nothing to open. It stays as it was written.
    Question(String),
    /// Only a name, or the beginning of one.
    Name(String),
}

/// The name is the same but for spaces and capitals.
pub const EXACT: i32 = 3000;
/// The same without its maker and its version.
pub const SHORT: i32 = 2500;
/// The name of a site, a folder or a page of the settings.
pub const PLACE: i32 = 2400;

// The Arabic words are the ones Egyptians write.
const POLITE: &[&str] = &[
    "please", "pls", "plz", "hey", "hey siri", "hey jarvis", "jarvis", "hi", "ok", "okay", "bro", "thanks", "thank you", "for me", "now", //
    "can you", "can u", "could you", "could u", "would you", "will you", "i want", "i want to", "i wanna", "i need", "i need to", "lets", //
    "لو سمحت", "من فضلك", "بعد اذنك", "معلش", "بليز", "ممكن", "يلا", "انا", "عايز", "عاوز", "عايزه", "عاوزه", "عايزك", "عاوزك", "دلوقتي", "بسرعة", "النهارده",
];
/// The English ones are what the speech engine listens for.
pub const OPENING: &[&str] = &[
    "open", "open up", "launch", "start", "run", "show", "show me", "go to", "bring up", //
    "افتح", "افتحي", "افتحلي", "افتح لي", "تفتح", "تفتحلي", "تفتح لي", "شغل", "شغلي", "شغللي", "شغل لي", "تشغل", "تشغل لي", "تشغلي", "تشغللي", //
    "هات", "هاتلي", "وريني", "اعرض", "ادخل", "ادخل على", "ادخل ع", "خش", "خش على", "خش ع", "روح", "روح على", "روح ع", "وديني", "وديني على", "العب",
];
/// These open too, but only when they are written: with every word more, the engine hears more that nobody said.
pub const WRITTEN: &[&str] = &["play", "start playing", "go on"];
/// What stands beside a name without being part of it.
const FILLER: &[&str] = &[
    "the", "my", "app", "program", "folder", "page", "website", "browser", "settings", //
    "برنامج", "تطبيق", "لعبة", "موقع", "صفحة", "فولدر", "مجلد", "متصفح", "إعدادات",
];
/// They are the name when nothing else is left: "the settings app", "Windows settings", "my browser".
const TELLING: &[&str] = &["settings", "إعدادات", "browser", "متصفح"];
/// Whose settings these are goes without saying.
const MACHINE: &[&str] = &["windows", "pc", "computer", "laptop", "ويندوز", "كمبيوتر", "جهاز", "لابتوب"];
const ASKING: &[&str] = &[
    "what", "whats", "how", "hows", "why", "who", "whos", "when", "where", "wheres", "which", "is", "are", "do", "does", "did", "will", "would", "can", "could", "should", //
    "tell me", "explain", "write", "help me", "help with", "translate", "give me", "make me", "i want to know", //
    "ايه", "ازاي", "ليه", "مين", "فين", "امتى", "كام", "هل", "يعني ايه", "هو ايه", "هي ايه", "ما هو", "ما هي", "ما معنى", "من هو", "من هي", "كيف", "لماذا", "متى", "اين", //
    "اكتب", "اكتبلي", "تكتبلي", "اشرح", "اشرحلي", "تشرحلي", "ترجم", "ترجملي", "تترجملي", "قولي", "تقولي", "ساعدني", "تساعدني", "احكيلي", "اعرف",
];
/// Egyptians put these at the end just as well.
const ASKING_LAST: &[&str] = &["ايه", "ازاي", "ليه", "مين", "فين", "امتى", "كام"];
const MAKERS: &[&str] = &["google", "microsoft", "adobe", "mozilla"];
/// The engine does not get to hear names with these in them. Those that take something away are left out before.
const NEVER_SAID: &[&str] = &["remove", "setup", "help", "readme", "website"];

/// Name, address, other names.
pub const SITES: &[(&str, &str, &[&str])] = &[
    ("YouTube", "https://www.youtube.com/", &[]),
    ("Gmail", "https://mail.google.com/", &["google mail"]),
    ("Facebook", "https://www.facebook.com/", &[]),
    ("Instagram", "https://www.instagram.com/", &[]),
    ("TikTok", "https://www.tiktok.com/", &[]),
    // The program comes first, where there is one.
    ("WhatsApp Web", "https://web.whatsapp.com/", &["whatsapp"]),
    ("Google", "https://www.google.com/", &[]),
    ("Google Maps", "https://www.google.com/maps", &["maps"]),
    ("GitHub", "https://github.com/", &["جيت هاب", "جيتهاب"]),
];
/// The page of the helper, for whom there is no program: "open Gemini". Only where it is the helper.
const GEMINI: &[(&str, &str, &[&str])] = &[("Gemini", "https://gemini.google.com/", &["جيميناي", "جيمناي"])];
pub fn sites() -> impl Iterator<Item = &'static (&'static str, &'static str, &'static [&'static str])> {
    SITES.iter().chain(GEMINI.iter().filter(|_| who::maker() == Maker::Gemini))
}
pub const FOLDERS: &[(&str, &str)] = &[
    ("Downloads", "shell:Downloads"),
    ("Documents", "shell:Personal"),
    ("Desktop", "shell:Desktop"),
    ("Pictures", "shell:My Pictures"),
    ("Videos", "shell:My Video"),
    ("Music", "shell:My Music"),
    ("This PC", "shell:MyComputerFolder"),
];

/// What things are really called, and what people call them. The speech engine knows these too, whether they are there or
/// not: "Steam" that is not there would be heard as "Teams". Capitals show where a name is taken apart to be said.
pub const ALIASES: &[(&str, &[&str])] = &[
    ("chrome", &["كروم", "جوجل كروم", "المتصفح"]),
    ("edge", &["ايدج", "ادج"]),
    ("firefox", &["فايرفوكس"]),
    ("word", &["وورد", "ورد"]),
    ("excel", &["اكسل", "اكسيل"]),
    ("PowerPoint", &["باوربوينت", "بوربوينت"]),
    ("outlook", &["اوتلوك"]),
    ("teams", &["تيمز"]),
    ("WhatsApp", &["واتساب", "واتس", "واتس اب"]),
    ("telegram", &["تليجرام", "تلجرام"]),
    ("discord", &["ديسكورد"]),
    ("zoom", &["زووم", "زوم"]),
    ("claude", &["كلود"]),
    ("ChatGPT", &["شات جي بي تي"]),
    ("steam", &["ستيم"]),
    // It is started from there. A program that is called "Minecraft" and nothing else is found all the same.
    ("minecraft launcher", &["minecraft", "ماينكرافت", "ماين كرافت"]),
    ("roblox", &["روبلوكس"]),
    ("spotify", &["سبوتيفاي"]),
    ("photoshop", &["فوتوشوب"]),
    ("CapCut", &["كاب كات"]),
    ("blender", &["بلندر"]),
    ("visual studio code", &["VS Code", "فيجوال ستوديو كود"]),
    ("VLC media player", &["VLC"]),
    ("notepad", &["نوت باد", "المفكرة"]),
    ("paint", &["الرسام", "بينت"]),
    // "Calc" sounds like "clock" too.
    ("calculator", &["calc", "الآلة الحاسبة", "الحاسبة", "كالكوليتر"]),
    ("clock", &["alarm clock", "المنبه"]),
    ("camera", &["الكاميرا"]),
    ("terminal", &["تيرمنال"]),
    ("microsoft store", &["المتجر"]),
    ("settings", &["الإعدادات"]),
    ("file explorer", &["files", "explorer", "الملفات"]),
    ("YouTube", &["يوتيوب"]),
    ("gmail", &["جيميل", "الايميل"]),
    ("facebook", &["فيسبوك", "فيس بوك", "الفيس"]),
    ("instagram", &["insta", "انستجرام", "انستغرام", "انستا"]),
    ("TikTok", &["تيك توك"]),
    ("google", &["جوجل"]),
    ("google maps", &["خرائط جوجل", "جوجل ماب", "جوجل مابس", "الخرائط", "الخرايط"]),
    ("downloads", &["التنزيلات", "الداونلود", "الداونلودز", "التحميلات"]),
    ("documents", &["المستندات"]),
    ("desktop", &["سطح المكتب", "الديسكتوب"]),
    ("pictures", &["الصور"]),
    ("videos", &["الفيديوهات"]),
    ("music", &["الموسيقى", "الأغاني"]),
    ("this pc", &["my computer", "computer", "this computer", "الكمبيوتر", "جهاز الكمبيوتر"]),
    ("wi-fi", &["واي فاي", "الواي فاي"]),
    ("bluetooth and devices", &["bluetooth", "بلوتوث"]),
    ("network and internet", &["network", "internet", "الشبكة", "الإنترنت", "النت"]),
    ("sound", &["volume", "الصوت"]),
    ("display", &["brightness", "screen", "الشاشة", "الإضاءة"]),
    ("power and sleep", &["battery", "البطارية"]),
    ("wallpaper", &["background", "الخلفية"]),
    ("windows update", &["updates", "التحديثات"]),
    ("printers and scanners", &["printers", "printer", "الطابعة"]),
    ("language and region", &["language", "اللغة"]),
    ("date and time", &["date", "التاريخ والوقت"]),
    ("keyboard", &["لوحة المفاتيح", "الكيبورد"]),
    ("mouse", &["الماوس"]),
];
/// More of them, which are written and not said. The speech engine does not get these.
pub const SHORTHAND: &[(&str, &[&str])] = &[
    ("chrome", &["browser"]),
    ("word", &["ms word", "microsoft word"]),
    ("excel", &["ms excel", "microsoft excel"]),
    ("PowerPoint", &["ms powerpoint", "microsoft powerpoint"]),
    ("command prompt", &["cmd"]),
    ("facebook", &["fb"]),
    ("YouTube", &["yt"]),
    ("gmail", &["email"]),
];
/// Whether a name means the browser he uses and no certain one: "the browser", «المتصفح». Which one that is stands in the
/// settings, `search.browser`, or it is the one Windows opens pages with.
pub fn browser(name: &str) -> bool {
    let w = low(name);
    let mut w: Vec<&str> = w.split_whitespace().map(bare).collect();
    w.retain(|x| !["the", "my", "web", "internet", "برنامج", "بتاعي"].contains(x));
    matches!(w[..], ["browser" | "متصفح" | "براوزر"])
}

/// One word of a text.
struct Word<'a> {
    /// Where it begins in the text.
    at: usize,
    as_written: &'a str,
    low: String,
}
/// As it is compared. "What's" and "whats" are the same.
fn low(s: &str) -> String {
    s.chars().filter(|c| !mark(c) && !matches!(c, '\'' | '\u{2019}')).map(fold).collect()
}
fn letter(c: char) -> bool {
    // C++, C#
    c.is_alphanumeric() || c == '+' || c == '#'
}
/// The words without what stands around them, and whether there is a question mark.
fn words(text: &str) -> (Vec<Word<'_>>, bool) {
    let mut asks = false;
    let mut v = vec![];
    for w in text.split_whitespace() {
        let bare = w.trim_matches(|c| !letter(c));
        // An address may have one inside.
        asks |= !w.ends_with(letter) && w.contains(['?', '؟']);
        if !bare.is_empty() {
            v.push(Word { at: w.as_ptr() as usize - text.as_ptr() as usize, as_written: bare, low: low(bare) });
        }
    }
    (v, asks)
}
/// An Arabic word without its article.
fn bare(low: &str) -> &str {
    low.strip_prefix("ال").filter(|r| r.chars().count() >= 3).unwrap_or(low)
}
/// The whole name in one piece, for comparing: no spaces, no capitals, no hyphens, no articles.
pub fn tight(name: &str) -> String {
    let words = low(name);
    // «الـ Chrome»: the article stands alone.
    words.split_whitespace().filter(|w| *w != "ال").map(bare).flat_map(|w| w.chars().filter(|c| letter(*c))).collect()
}

/// How a word sounds, roughly: its consonants, with those that are taken for each other written the same way.
fn sounds(word: &str) -> String {
    let w = low(word).replace("ph", "f").replace("ck", "k").replace("wh", "w");
    let mut out = String::new();
    let mut last = ' ';
    for c in w.chars() {
        let c = match c {
            'c' | 'q' => 'k',
            'z' => 's',
            'd' => 't',
            'b' => 'p',
            'v' => 'f',
            'a' | 'e' | 'i' | 'o' | 'u' | 'y' | 'h' => {
                last = ' ';
                continue;
            }
            c => c,
        };
        if c != last {
            out.push(c);
        }
        last = c;
    }
    out
}
/// Behind these a name is said.
const BEFORE_A_NAME: &[&str] = &["open", "open up", "launch", "start", "run", "close", "go to", "bring up", "switch to", "minimize", "maximize"];
/// Behind these a player is said, if nothing comes after it: "on Spatifi". "Partners in Crime" is not about Chrome.
const BEFORE_A_PLAYER: &[&str] = &["on", "in", "from", "with"];
const PLAYERS: &[&str] = &["spotify", "youtube", "google"];
/// What follows these is a title or something to look for, and stays as it was heard.
const BEFORE_A_TITLE: &[&str] = &["play", "playing", "put on", "search", "look", "find", "google", "watch", "listen", "remind", "add"];

/// A sentence that was heard, with the names in it as they are written. Whoever listens to any sentence at all writes a
/// name the way it sounds: "Spatifi". Only behind a word that a name follows, only where it is no name already, and only
/// when a single one sounds like that.
pub fn respell(text: &str, names: &[&str]) -> String {
    let (w, _) = words(text);
    let mut last = w.len();
    loop {
        match matching(&["please", "thanks", "thank you", "for me", "now"], &w[..last], true) {
            n if n > 0 && n < last => last -= n,
            _ => break,
        }
    }
    let is = |s: &str| names.iter().any(|n| tight(n) == tight(s));
    // An order ends where the next one begins: at the end, in front of an "and", and at a comma.
    let and = |x: &Word| ["and", "then", "end", "also"].contains(&x.low.as_str());
    let stop = |i: usize| {
        let whole = text[w[i].at..].split_whitespace().next().unwrap_or("");
        let end = whole.rfind(w[i].as_written).map_or(whole.len(), |p| p + w[i].as_written.len());
        whole[end..].contains([',', '.', ';', '،', '؛'])
    };
    let mut out = text.to_string();
    // From the end, so that what is in front stays where it is.
    for i in (1..w.len()).rev() {
        let opens = matching(BEFORE_A_NAME, &w[..i], true) > 0;
        // A comma may stand in a title too, so an order has to begin right behind it.
        let begins = |j: usize| and(&w[j]) || j + 1 < i && stop(j) && matching(BEFORE_A_NAME, &w[j + 1..i], false) == i - j - 1;
        let part = (0..i).rev().find(|&j| begins(j)).map_or(0, |j| j + 1);
        let titled = (part..i).any(|j| matching(BEFORE_A_TITLE, &w[j..i], false) > 0);
        let plays = matching(BEFORE_A_PLAYER, &w[..i], true) > 0;
        if !(opens && !titled || plays) {
            continue;
        }
        for n in [2, 1] {
            let Some(name) = w.get(i..i + n) else { continue };
            let said = join(name);
            if is(&said) || n == 2 && is(&join(&name[..1])) {
                break;
            }
            // Two words are one name that was taken apart: "what's app". "Spotify and" is not.
            let heard = sounds(&tight(&said));
            if heard.chars().count() < 3 || said.chars().any(|c| c.is_alphabetic() && !c.is_ascii()) {
                continue;
            }
            let near = |x: &&&str| {
                let (a, b) = (tight(x), tight(&said));
                sounds(&a) == heard && a.chars().next().map(|c| sounds(&c.to_string())) == b.chars().next().map(|c| sounds(&c.to_string())) && a.chars().count().abs_diff(b.chars().count()) <= 2
            };
            let ends = i + n == last || w.get(i + n).is_some_and(and) || stop(i + n - 1);
            // Behind a comma alone, and with a title in front, it has to be the whole of it: "play Close, Open Crome Doors".
            let sure = part == 0 || and(&w[part - 1]) || ends || !(0..part).any(|j| matching(BEFORE_A_TITLE, &w[j..part], false) > 0);
            let mine = |x: &&&str| opens && !titled && sure || ends && PLAYERS.contains(&tight(x).as_str());
            let mut fits: Vec<&&str> = names.iter().filter(mine).filter(near).collect();
            fits.dedup_by_key(|x| tight(x));
            if let [right] = fits[..] {
                let (from, last) = (name[0].at, &name[n - 1]);
                let from = from + text[from..].find(name[0].as_written).unwrap_or(0);
                let to = last.at + text[last.at..].find(last.as_written).unwrap_or(0) + last.as_written.len();
                out.replace_range(from..to, right);
                break;
            }
        }
    }
    out
}

/// How many words at the front, or at the end, are one of these. The longest counts.
fn matching(list: &[&str], w: &[Word], end: bool) -> usize {
    let fits = |p: &&str| {
        let n = p.split_whitespace().count();
        let part = if n > w.len() { return None } else if end { &w[w.len() - n..] } else { &w[..n] };
        p.split_whitespace().zip(part).all(|(p, w)| low(p) == w.low).then_some(n)
    };
    list.iter().filter_map(fits).max().unwrap_or(0)
}
fn without_manners<'a, 'b>(mut w: &'a [Word<'b>]) -> &'a [Word<'b>] {
    loop {
        // Its name alone is a name.
        let called = Some(matching(who::calls(), w, false)).filter(|n| *n < w.len()).unwrap_or(0);
        let (a, b) = (matching(POLITE, w, false).max(called), matching(POLITE, w, true));
        // Something has to be left.
        w = match (a, b) {
            (a, _) if a > 0 && a < w.len() => &w[a..],
            (_, b) if b > 0 && b < w.len() => &w[..w.len() - b],
            _ => return w,
        };
    }
}
fn one_of(list: &[&str], w: &Word) -> bool {
    list.iter().any(|x| bare(&low(x)) == bare(&w.low))
}
fn without_filler<'a, 'b>(all: &'a [Word<'b>]) -> &'a [Word<'b>] {
    let mut w = all;
    while w.len() > 1 {
        if one_of(FILLER, &w[0]) {
            w = &w[1..];
        } else if one_of(FILLER, &w[w.len() - 1]) {
            w = &w[..w.len() - 1];
        } else {
            break;
        }
    }
    if w.iter().all(|w| one_of(FILLER, w) || one_of(MACHINE, w)) {
        if let Some(i) = TELLING.iter().find_map(|t| all.iter().position(|w| one_of(&[*t], w))) {
            return &all[i..=i];
        }
    }
    w
}
fn join(w: &[Word]) -> String {
    w.iter().map(|w| w.as_written).collect::<Vec<_>>().join(" ")
}

/// Make sense of a text. `known`: whether something is called exactly that; such a name is not taken apart, and it is no
/// question either: "whats app" is not, though it begins like one.
pub fn read(text: &str, known: &dyn Fn(&str) -> bool) -> Wish {
    let text = text.trim();
    let (all, asks) = words(text);
    let name = |w: &[Word]| {
        let whole = join(w);
        if known(&whole) {
            whole
        } else {
            join(without_filler(w))
        }
    };
    if !asks && known(&join(&all)) {
        return Wish::Name(join(&all));
    }
    let w = without_manners(&all);
    let n = matching(who::asks(), w, false);
    if n > 0 {
        return match w.get(n) {
            Some(first) => Wish::Question(text[first.at..].into()),
            None => Wish::Open(who::maker().who().into()),
        };
    }
    let n = matching(OPENING, w, false).max(matching(WRITTEN, w, false));
    if n > 0 && n < w.len() {
        // "Open Hi-Fi Player" says hello to nobody.
        let rest = if known(&join(&w[n..])) { &w[n..] } else { without_manners(&w[n..]) };
        // "Show me how ..."
        return if matching(ASKING, rest, false) > 0 && !known(&join(rest)) { Wish::Question(text.into()) } else { Wish::Open(name(rest)) };
    }
    // "Can you swim" is a question, though "can you" is only polite in front of "open".
    if asks || matching(ASKING, w, false) > 0 || matching(ASKING, &all, false) > 0 || w.len() > 1 && matching(ASKING_LAST, w, true) > 0 {
        return Wish::Question(text.into());
    }
    Wish::Name(name(w))
}

/// To the speech engine "Claude" and "clock" are nearly one word: it sometimes takes "open Claude" for "open
/// clock", and is certain. Where there is a Claude, it is what gets offered then. "Alarm clock" cannot be mistaken.
pub fn claude_for_clock(heard: &str) -> Option<String> {
    let before = heard.strip_suffix(" clock")?;
    (!before.ends_with("alarm")).then(|| format!("{before} claude"))
}

/// Which name was meant by one that people only say.
pub fn alias(name: &str) -> Option<&'static str> {
    let n = tight(name);
    ALIASES.iter().chain(SHORTHAND).find(|a| a.1.iter().any(|said| tight(said) == n)).map(|a| a.0)
}

fn maker(w: &str) -> bool {
    MAKERS.contains(&low(w).as_str())
}
/// A version, a year, or no word at all.
fn version(w: &str) -> bool {
    let w = low(w);
    let n = w.trim_start_matches('v');
    let number = n.starts_with(|c: char| c.is_ascii_digit()) && n.chars().all(|c| c.is_ascii_digit() || c == '.');
    number || !w.chars().any(char::is_alphanumeric) || ["x64", "x86", "64-bit", "32-bit"].contains(&w.as_str())
}
/// A name without its maker in front and without version, year and remarks at the end. Whatever would leave too little
/// stays.
fn short(name: &str) -> String {
    let main = name.split(['(', '[']).next().filter(|m| !m.trim().is_empty()).unwrap_or(name);
    let mut w: Vec<&str> = main.split_whitespace().collect();
    let enough = |w: &[&str]| w.iter().flat_map(|w| w.chars()).filter(|c| c.is_alphabetic()).count() >= 3 && !(w.len() == 1 && maker(w[0]));
    if w.len() > 1 && maker(w[0]) && enough(&w[1..]) {
        w.remove(0);
    }
    while w.len() > 1 && version(w[w.len() - 1]) && enough(&w[..w.len() - 1]) {
        w.pop();
    }
    w.join(" ")
}

/// A name, taken apart once to be compared with every key that is pressed.
pub struct Name(Vec<(String, i32)>);
impl Name {
    pub fn new(name: &str) -> Name {
        let brief = short(name);
        let mut v = vec![(tight(name), EXACT), (tight(&brief), SHORT)];
        // "Seven zip" and "notepad plus plus".
        if name.contains(|c: char| c.is_ascii_digit() || "+#&".contains(c)) {
            v.extend(say(name).map(|n| (tight(&n), EXACT)));
            v.extend(say(&brief).map(|n| (tight(&n), SHORT)));
        }
        v.retain(|n| !n.0.is_empty());
        Name(v)
    }
    /// How sure it is that this was meant: `EXACT`, `SHORT` or not at all. `said` has to be `tight`.
    pub fn is(&self, said: &str) -> Option<i32> {
        self.0.iter().filter(|n| n.0 == said).map(|n| n.1).max()
    }
}
pub fn same(said: &str, name: &str) -> Option<i32> {
    Name::new(name).is(&tight(said))
}

/// Whether this would take something away: uninstallers and "reset preferences" stand in the Start menu like programs.
pub fn takes_away(name: &str) -> bool {
    // "Imou.uninst" is one, "Background Remover" and "Preset Editor" are not.
    tight(name).contains("uninst") || low(name).split(|c: char| !letter(c)).any(|w| w == "remove" || w == "reset")
}

/// How a name is said, for the speech engine: whole, and without maker and version. Nothing for what nobody should
/// start by voice, and for what an English engine cannot read.
pub fn spoken(name: &str) -> Vec<String> {
    let t = tight(name);
    if takes_away(name) || NEVER_SAID.iter().any(|n| t.contains(n)) {
        return vec![];
    }
    let mut v: Vec<String> = [name, &short(name)].into_iter().filter_map(say).collect();
    v.dedup();
    v
}
/// At most so many ways to say something: with each, the engine takes a little longer to begin.
pub const SAYABLE: usize = 400;
/// All the ways to say these names, each of them once. The first ones count most.
pub fn sayable(names: &[String]) -> Vec<String> {
    let mut seen = HashSet::new();
    names.iter().flat_map(|n| spoken(n)).filter(|n| seen.insert(n.clone())).take(SAYABLE).collect()
}
fn say(name: &str) -> Option<String> {
    const NUMBERS: [&str; 21] = [
        "zero", "one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten", "eleven", "twelve", "thirteen", "fourteen", "fifteen", "sixteen", "seventeen", "eighteen",
        "nineteen", "twenty",
    ];
    if name.chars().any(|c| c.is_alphanumeric() && !c.is_ascii()) {
        return None;
    }
    // Where one word ends and the next begins inside of WhatsApp, HTMLEditor and 3D.
    let c: Vec<char> = name.chars().collect();
    let mut parts: Vec<String> = vec![];
    let mut now = String::new();
    for i in 0..c.len() {
        let split = i > 0 && {
            let (was, is) = (c[i - 1], c[i]);
            let last = is.is_uppercase() && c.get(i + 1).is_some_and(|n| n.is_lowercase());
            was.is_lowercase() && is.is_uppercase() || was.is_uppercase() && last || was.is_alphabetic() && is.is_ascii_digit() || was.is_ascii_digit() && is.is_alphabetic()
        };
        if split || !c[i].is_alphanumeric() {
            parts.extend(Some(std::mem::take(&mut now)).filter(|n| !n.is_empty()));
        }
        match c[i] {
            '+' => parts.push("plus".into()),
            '#' => parts.push("sharp".into()),
            '&' => parts.push("and".into()),
            l if l.is_alphanumeric() => now.push(l),
            _ => {}
        }
    }
    parts.extend(Some(now).filter(|n| !n.is_empty()));
    let mut out = vec![];
    for p in &parts {
        let capitals = p.len() > 1 && p.chars().all(|c| c.is_uppercase());
        if p.starts_with(|c: char| c.is_ascii_digit()) {
            out.push(NUMBERS.get(p.parse::<usize>().ok()?)?.to_string());
        } else if capitals && (p.len() <= 3 || p.len() == 4 && !p.contains(['A', 'E', 'I', 'O', 'U'])) {
            // VLC
            out.extend(p.chars().map(|c| c.to_lowercase().to_string()));
        } else {
            out.push(p.to_lowercase());
        }
    }
    let said = out.join(" ");
    // One letter is no name for the ear, and nobody says a whole sentence.
    (said.chars().filter(|c| c.is_alphabetic()).count() >= 2 && out.len() <= 7).then_some(said)
}

/// The link that opens a new chat of Claude with this text in it, and whether some of the text had to go. Windows has
/// cut longer links. Nothing is sent: that is for whoever sits in front of it.
pub fn claude(text: &str) -> (String, bool) {
    let mut link = String::from("claude://claude.ai/new?q=");
    for c in text.trim().chars() {
        let c = encode(c.encode_utf8(&mut [0; 4]));
        if link.len() + c.len() >= 2000 {
            return (link, true);
        }
        link += &c;
    }
    (link, false)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn clock_may_have_been_claude() {
        assert_eq!(claude_for_clock("open clock").as_deref(), Some("open claude"));
        assert_eq!(claude_for_clock("go to clock").as_deref(), Some("go to claude"));
        for other in ["open alarm clock", "open claude", "clock", "open clockify", "open chrome"] {
            assert_eq!(claude_for_clock(other), None, "{other}");
        }
        assert_eq!(alias("alarm clock"), Some("clock"));
    }
    #[test]
    fn what_is_heard_in_a_title_stays() {
        let names = ["spotify", "YouTube", "google", "chrome", "claude", "clock", "calculator", "calc", "sound", "battery", "word"];
        for t in [
            "play Partners in Crime by Ringo", "play In Cold Blood by alt-J", "search for football matches on Sunday", "search for chicken with butter", "play Open Crome by Nobody", "play Close, Open Crome Doors by Nobody", "open calc", "play Hello from the Clouds",
        ] {
            assert_eq!(respell(t, &names), t);
        }
        for (t, want) in [
            ("play Hello on Spatifi", "play Hello on spotify"),
            ("play Hello on Spatifi please", "play Hello on spotify please"),
            ("open Cloud", "open claude"),
            ("please open Cloud", "please open claude"),
            ("play Hello and open Crome", "play Hello and open chrome"),
            ("open Spatifi and play Partners in Crime", "open spotify and play Partners in Crime"),
            ("Play Hello on Spatifi and turn the volume up", "Play Hello on spotify and turn the volume up"),
            ("Play Hello on Spatifi, turn the volume up", "Play Hello on spotify, turn the volume up"),
            ("Play Hello by Adele, open Cloud", "Play Hello by Adele, open claude"),
            ("Play Hello, Goodbye by The Beatles, open Crome", "Play Hello, Goodbye by The Beatles, open chrome"),
            ("Hey Jarvis, open Spatifi play Through the Wire", "Hey Jarvis, open spotify play Through the Wire"),
            ("Pause the music, open Cloud app", "Pause the music, open claude app"),
            ("Hey Jarvis, open Crome browser", "Hey Jarvis, open chrome browser"),
        ] {
            assert_eq!(respell(t, &names), want);
        }
    }
    #[test]
    fn names_that_were_heard_are_written_right() {
        let names = ["Spotify", "Claude", "WhatsApp", "Google Chrome", "Chrome", "Discord", "Steam", "Word", "YouTube", "Excel", "Notion", "Notepad"];
        for (said, right) in [
            ("Open Spatifi and play through the wire by Kanye West.", "Open Spotify and play through the wire by Kanye West."),
            ("open cloud", "open Claude"),
            ("Open What's App", "Open What's App"),
            ("Pause the music and open cloud.", "Pause the music and open Claude."),
            ("play halo by beyonce on spotifi", "play halo by beyonce on Spotify"),
            ("Open Discort, please", "Open Discord, please"),
            // Already names, no names at all, and where no name follows.
            ("open word", "open word"),
            ("open the door", "open the door"),
            ("start working on it", "start working on it"),
            ("play cloud nine", "play cloud nine"),
            ("", ""),
            ("open", "open"),
            ("افتح كلود", "افتح كلود"),
        ] {
            assert_eq!(respell(said, &names), right);
        }
    }
    fn known(n: &str) -> bool {
        ["Open Broadcaster Software", "Google Chrome", "App Installer", "What's New", "Steam"].iter().any(|a| same(n, a) == Some(EXACT))
    }
    fn open(n: &str) -> Wish {
        Wish::Open(n.into())
    }
    #[test]
    fn orders() {
        for (text, name) in [
            ("open chrome", "chrome"),
            ("Open Chrome.", "Chrome"),
            ("open, chrome!", "chrome"),
            ("OPEN UP chrome", "chrome"),
            ("please open the downloads folder", "downloads"),
            ("can you launch word", "word"),
            ("can you open chrome?", "chrome"),
            ("hey, could you please open steam for me", "steam"),
            ("ok run blender now", "blender"),
            ("i want to open my documents", "documents"),
            ("show me the pictures", "pictures"),
            ("go to youtube", "youtube"),
            ("bring up the sound settings", "sound"),
            ("open settings", "settings"),
            ("open the settings", "settings"),
            ("start notepad++", "notepad++"),
            ("open App Installer", "App Installer"),
            ("open youtube.com", "youtube.com"),
            ("open google chrome", "google chrome"),
            ("open visual studio code please", "visual studio code"),
            ("ask claude", "Claude"),
            ("can u open chrome pls", "chrome"),
            ("plz open youtube bro", "youtube"),
            ("hi open chrome thanks", "chrome"),
            ("i wanna open discord", "discord"),
            ("would you open chrome", "chrome"),
            ("will you open chrome for me", "chrome"),
            ("i want to play minecraft", "minecraft"),
            ("let's play roblox", "roblox"),
            ("go on youtube", "youtube"),
            ("open brave browser", "brave"),
            ("open the browser", "browser"),
            // Of these the settings are the name.
            ("open the settings app", "settings"),
            ("open settings page", "settings"),
            ("open windows settings", "settings"),
            ("open my laptop settings", "settings"),
            ("open windows security settings", "windows security"),
            ("open my computer", "computer"),
            ("open windows", "windows"),
            ("open wifi settings", "wifi"),
            ("افتح إعدادات الويندوز", "إعدادات"),
            ("افتح اعدادات الواي فاي", "الواي فاي"),
            ("انا عايز افتح كروم", "كروم"),
            ("عايزك تفتحلي كروم", "كروم"),
            ("معلش افتح كروم بسرعة", "كروم"),
            ("افتح كروم بليز", "كروم"),
            ("عايز العب روبلوكس", "روبلوكس"),
            ("افتح لعبة ماينكرافت", "ماينكرافت"),
            ("ادخل يوتيوب", "يوتيوب"),
            ("ادخل ع اليوتيوب", "اليوتيوب"),
            ("خش على يوتيوب", "يوتيوب"),
            ("روح يوتيوب", "يوتيوب"),
            ("افتح كروم", "كروم"),
            ("إفتح الكروم", "الكروم"),
            ("افتحلي الواتساب لو سمحت", "الواتساب"),
            ("افتح لي برنامج وورد", "وورد"),
            ("عايز افتح التنزيلات", "التنزيلات"),
            ("عاوزة افتح صفحة الفيسبوك", "الفيسبوك"),
            ("ممكن تفتحلي اليوتيوب", "اليوتيوب"),
            ("ممكن تفتح الاكسل؟", "الاكسل"),
            ("شغل ستيم", "ستيم"),
            ("شغللي الموسيقى دلوقتي", "الموسيقى"),
            ("ادخل على موقع جوجل", "جوجل"),
            ("روح على سطح المكتب", "سطح المكتب"),
            ("هاتلي فولدر الصور", "الصور"),
            ("وريني إعدادات الصوت", "الصوت"),
            ("يلا افتح الإعدادات", "الإعدادات"),
        ] {
            assert_eq!(read(text, &known), open(name), "{text}");
        }
    }
    #[test]
    fn questions_stay_as_they_were_written() {
        for text in [
            "what is the weather",
            "What is 2 & 2?",
            "what's the time in Lisbon",
            "how do I make an invoice",
            "can you explain this",
            "please write an email",
            "tell me a story",
            "show me how to make an invoice",
            "is it open",
            "chrome?",
            "can you swim",
            "will you be there",
            "can you help me with my homework",
            "hi, help me with math",
            "translate hello to arabic",
            "give me a joke",
            "i want to know who that is",
            "ازاي اعمل فاتورة",
            "ايه اخبار الطقس",
            "يعني ايه تضخم",
            "امتى رمضان",
            "ده معناه ايه",
            "مصر فيها كام محافظة؟",
            "اكتبلي موضوع عن مصر",
            "اشرحلي الدرس ده",
            "ترجم hello",
            "قولي نكتة",
            "ممكن تساعدني في الواجب",
            "ما هي عاصمة فرنسا",
            "من هو نجيب محفوظ",
            "كيف اعمل فاتورة",
            "متى رمضان",
            "هو ايه الفرق بين الذرة والجزيء",
            "الجو عامل ايه النهارده",
            "عايز اعرف ازاي اعمل فاتورة",
        ] {
            assert_eq!(read(text, &known), Wish::Question(text.into()), "{text}");
        }
        for (text, q) in [
            ("ask claude what is love?", "what is love?"),
            ("Please, ask Claude about chrome", "about chrome"),
            ("اسأل كلود عن الطقس", "عن الطقس"),
            ("اسال كلود: افتح الباب ازاي", "افتح الباب ازاي"),
        ] {
            assert_eq!(read(text, &known), Wish::Question(q.into()), "{text}");
        }
    }
    #[test]
    fn names() {
        for (text, name) in [
            ("notepad", "notepad"),
            ("  note ", "note"),
            ("Open Broadcaster Software", "Open Broadcaster Software"),
            ("what's new", "what's new"),
            ("open", "open"),
            ("please", "please"),
            ("now", "now"),
            ("settings", "settings"),
            ("الاعدادات", "الاعدادات"),
            ("chrome app", "chrome"),
            ("chrome please", "chrome"),
            ("i want chrome", "chrome"),
            ("settings app", "settings"),
            ("windows", "windows"),
            ("my app", "app"),
            ("hi", "hi"),
            ("play", "play"),
            ("فين", "فين"),
            ("", ""),
            ("...", ""),
        ] {
            // A single question word is already a question.
            let want = if text == "فين" { Wish::Question(text.into()) } else { Wish::Name(name.into()) };
            assert_eq!(read(text, &known), want, "{text}");
        }
    }
    #[test]
    fn it_is_called_by_its_name() {
        for (t, want) in [
            ("Hey Claude, open Chrome.", open("Chrome")),
            ("hey claude open chrome and claude", open("chrome and claude")),
            ("يا كلود افتح كروم", open("كروم")),
            ("هاي كلود، افتح كروم", open("كروم")),
            ("hey claude", Wish::Name("claude".into())),
            ("open claude", open("claude")),
        ] {
            assert_eq!(read(t, &known), want, "{t}");
        }
        for t in ["browser", "the browser", "My browser", "المتصفح", "متصفح", "web browser"] {
            assert!(browser(t), "{t}");
        }
        for t in ["chrome", "tor browser", "", "the", "file browser"] {
            assert!(!browser(t), "{t}");
        }
        let names = ["Claude", "Google Chrome", "Chrome"];
        assert_eq!(tight("الـ Chrome"), "chrome");
        assert_eq!(respell("minimize Crome", &names), "minimize Chrome");
        assert_eq!(respell("remind me to go to Crome", &names), "remind me to go to Crome");
    }
    /// The lists are compared with folded text, so every word of them has to be found as it is written here.
    #[test]
    fn every_word_of_the_lists_is_found() {
        let none = |_: &str| false;
        for p in POLITE {
            assert_eq!(read(&format!("{p} open zebra"), &none), open("zebra"), "{p}");
            assert_eq!(read(&format!("zebra {p}"), &none), Wish::Name("zebra".into()), "{p}");
        }
        for o in OPENING.iter().chain(WRITTEN) {
            assert_eq!(read(&format!("{o} zebra"), &none), open("zebra"), "{o}");
        }
        for f in FILLER {
            assert_eq!(read(&format!("open {f} zebra"), &none), open("zebra"), "{f}");
            assert_eq!(read(&format!("open zebra {f}"), &none), open("zebra"), "{f}");
            assert_eq!(read(f, &none), Wish::Name(f.to_string()), "{f}");
        }
        for a in ASKING {
            let text = format!("{a} zebra");
            assert_eq!(read(&text, &none), Wish::Question(text.clone()), "{a}");
        }
        for a in ASKING_LAST {
            let text = format!("zebra {a}");
            assert_eq!(read(&text, &none), Wish::Question(text.clone()), "{a}");
        }
        for c in who::asks() {
            assert_eq!(read(&format!("{c} zebra"), &none), Wish::Question("zebra".into()), "{c}");
        }
        for (name, said) in ALIASES.iter().chain(SHORTHAND) {
            for s in *said {
                assert_eq!(alias(s), Some(*name), "{s}");
                assert!(same(s, name).is_none(), "{s} needs no line of its own");
            }
        }
    }
    #[test]
    fn people_have_names_for_things() {
        for (said, name) in [
            ("كروم", "chrome"),
            ("الكروم", "chrome"),
            ("واتساب", "WhatsApp"),
            ("الواتس", "WhatsApp"),
            ("تنزيلات", "downloads"),
            ("الفيسبوك", "facebook"),
            ("vs code", "visual studio code"),
            ("Brightness", "display"),
            ("minecraft", "minecraft launcher"),
            ("Microsoft Word", "word"),
            ("fb", "facebook"),
        ] {
            assert_eq!(alias(said), Some(name), "{said}");
        }
        assert_eq!(alias("zebra"), None);
        assert_eq!(alias(""), None);
    }
    #[test]
    fn the_same_name() {
        for (said, name, level) in [
            ("google chrome", "Google Chrome", Some(EXACT)),
            ("chrome", "Google Chrome", Some(SHORT)),
            ("whats app", "WhatsApp", Some(EXACT)),
            ("chat gpt", "ChatGPT", Some(EXACT)),
            ("wifi", "Wi-Fi", Some(EXACT)),
            ("edge", "Microsoft Edge", Some(SHORT)),
            ("visual studio", "Visual Studio", Some(EXACT)),
            ("visual studio", "Visual Studio 2026", Some(SHORT)),
            ("visual studio", "Visual Studio Code", None),
            ("visual studio code", "Visual Studio Code", Some(EXACT)),
            ("visual studio code", "Visual Studio 2026", None),
            ("blender", "Blender 5.2", Some(SHORT)),
            ("python", "Python 3.13 (64-bit)", Some(SHORT)),
            ("seven zip", "7-Zip", Some(EXACT)),
            ("paint three d", "Paint 3D", Some(EXACT)),
            ("notepad plus plus", "Notepad++", Some(EXACT)),
            ("notepad", "Notepad++", None),
            ("v l c", "VLC", Some(EXACT)),
            ("microsoft 365", "Microsoft 365", Some(EXACT)),
            // Neither the maker nor the number is a name for it.
            ("microsoft", "Microsoft 365", None),
            ("365", "Microsoft 365", None),
            ("", "Microsoft 365", None),
            ("", "", None),
            ("...", "", None),
            ("open", "Microsoft 365", None),
            ("google", "Google Chrome", None),
        ] {
            assert_eq!(same(said, name), level, "{said} / {name}");
        }
    }
    #[test]
    fn how_names_are_said() {
        for (name, said) in [
            ("Google Chrome", &["google chrome", "chrome"][..]),
            ("WhatsApp", &["whats app"]),
            ("ChatGPT", &["chat g p t"]),
            ("YouTube", &["you tube"]),
            ("VLC media player", &["v l c media player"]),
            ("Visual Studio 2026", &["visual studio"]),
            ("Blender 5.2", &["blender five two", "blender"]),
            ("7-Zip", &["seven zip"]),
            ("Notepad++", &["notepad plus plus"]),
            ("Wi-Fi", &["wi fi"]),
            ("GIMP", &["gimp"]),
            ("Claude", &["claude"]),
            // Too little is left without maker and number, and nobody says the number.
            ("Microsoft 365", &[]),
            ("Uninstall Blender", &[]),
            ("Blender Setup", &[]),
            ("Remove Smooth completely", &[]),
            ("Python 3.13 Help", &[]),
            ("ReadMe", &[]),
            ("X", &[]),
            ("مكتبة", &[]),
            ("", &[]),
        ] {
            assert_eq!(spoken(name), said, "{name}");
        }
        // Whatever is said comes back to the name.
        for name in ["Google Chrome", "WhatsApp", "ChatGPT", "7-Zip", "Notepad++", "Visual Studio 2026", "OBS Studio", "Paint 3D", "Wi-Fi", "R&D Tools"] {
            for s in spoken(name) {
                assert!(same(&s, name).is_some(), "{s} / {name}");
            }
        }
    }
    #[test]
    fn some_names_take_something_away() {
        for name in ["Uninstall", "Uninstall Node.js", "Imou.uninst", "VLC media player - reset preferences and cache files", "Remove Smooth completely"] {
            assert!(takes_away(name) && spoken(name).is_empty(), "{name}");
        }
        for name in ["Background Remover", "Preset Editor", "Google Chrome", "Remote Desktop Connection", ""] {
            assert!(!takes_away(name), "{name}");
        }
    }
    #[test]
    fn a_name_is_no_question_though_it_begins_like_one() {
        let known = |n: &str| tight(n) == "whatsapp";
        assert_eq!(read("open whats app", &known), open("whats app"));
        assert_eq!(read("open What's App please", &known), open("What's App"));
        assert_eq!(read("whats app", &known), Wish::Name("whats app".into()));
        assert_eq!(read("whats up", &known), Wish::Question("whats up".into()));
        // Nor is it polite.
        assert_eq!(read("open hi fi player", &|n: &str| tight(n) == "hifiplayer"), open("hi fi player"));
    }
    #[test]
    fn a_chat_begins_with_the_words() {
        let base = "claude://claude.ai/new?q=";
        assert_eq!(claude(" what & why? #1 "), (format!("{base}what%20%26%20why%3F%20%231"), false));
        assert_eq!(claude("a\r\nb"), (format!("{base}a%0D%0Ab"), false));
        assert_eq!(claude("ليه"), (format!("{base}%D9%84%D9%8A%D9%87"), false));
        for text in ["ب".repeat(900), "a".repeat(5000), "😀 ".repeat(400)] {
            let (link, cut) = claude(&text);
            assert!(cut && link.len() < 2000 && link.len() > 1980);
            // Whole letters only: what is in the link can be read again.
            let mut parts = link[base.len()..].split('%');
            let mut bytes = parts.next().unwrap().as_bytes().to_vec();
            for p in parts {
                bytes.push(u8::from_str_radix(&p[..2], 16).unwrap());
                bytes.extend(p[2..].bytes());
            }
            assert!(text.starts_with(&String::from_utf8(bytes).unwrap()));
        }
    }
}
