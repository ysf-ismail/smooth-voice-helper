//! What is said out loud, in the words of a brief and polite butler. An order whose result can be seen or heard says nothing.
//!
//! Only words: the sound is made in `platform::speak`. Our own sentences are not on the screen, so they do not go through
//! `tr`: they are English, or Egyptian Arabic without a form that is only for a woman or only for a man.
use crate::config::Maker;
use crate::date::{minutes, Date, DAY};
use crate::feeds::Sky;
use crate::when::When;
use crate::{calc, codes, is_rtl, rtl};

/// When it may be heard at all.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Quiet {
    /// Switched on in the settings.
    pub on: bool,
    pub muted: bool,
    pub locked: bool,
    pub game: bool,
    pub full_screen: bool,
    pub call: bool,
    /// The microphone is open for a sentence. Waiting for the wake word is not meant: that stops while it speaks.
    pub listening: bool,
    /// It belongs to something that was said, or a long job is done. Not to what was typed or clicked.
    pub by_voice: bool,
    /// Somebody does not want to be disturbed.
    pub quiet_hours: bool,
}
pub fn may(s: &Quiet) -> bool {
    s.on && s.by_voice && !(s.muted || s.locked || s.game || s.full_screen || s.call || s.listening || s.quiet_hours)
}

#[derive(Clone, Debug, PartialEq)]
pub struct Said {
    /// Any number that goes up. It decides whether there is a "sir" in it, so that this does not come every time.
    pub turn: u32,
    /// He spoke Arabic.
    pub arabic: bool,
    /// Seconds of local time.
    pub now: i64,
    /// Whoever helps, for what is said about him.
    pub maker: Maker,
    pub what: What,
}
#[derive(Clone, Debug, PartialEq)]
pub enum What {
    /// It was done, and that can be seen or heard: a song, a program, the volume.
    Shown,
    /// A timer runs. Seconds.
    Timer(i64),
    /// So many seconds more for it.
    MoreTime(i64),
    /// When, and whether it is to wake somebody. As in `Act::Remind`.
    Remind(When, bool),
    Todo,
    /// It is in the memory now.
    Keep,
    /// The words are with the other chat.
    Told,
    /// Everything that was in one sentence.
    Several(Vec<What>),
    Answer(Fact),
    /// What Claude says itself: `reply::Answer::say`.
    Reply(String),
    /// Not understood.
    Unclear,
    /// It waits for his hand.
    Waits,
    /// A question that the helper could answer, and it has not gone: Enter sends it.
    Offer,
    /// A long job is done, with its answer.
    Finished(String),
    Failed(Fault),
}
/// The answer to a small question, out of what the bar knows.
#[derive(Clone, Debug, PartialEq)]
pub enum Fact {
    Time,
    Date(Date),
    Battery { percent: u8, charging: bool },
    /// Degrees in the unit of the settings. `temp`: as it is now, only for today.
    Weather { date: Date, temp: Option<i32>, low: i32, high: i32, sky: Sky },
    /// Title and artist.
    Song(Option<(String, String)>),
    Volume { percent: u8, muted: bool },
    /// Seconds that are left.
    Timer(Option<i64>),
    /// What there is on that day, with the minute of the day where it has one.
    Agenda { date: Date, items: Vec<(String, Option<i64>)> },
    /// The name of the network.
    Net(Option<String>),
    Sum(f64),
}
/// Why it was not done. The first ones are those of `platform::brain::Trouble`, see `platform::speak::fault`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fault {
    Missing,
    SignedOut,
    Offline,
    Limit,
    Slow,
    Nonsense,
    Memory,
    /// He stopped it himself. Says nothing.
    Stopped,
    Nobody,
    /// It was sent, but not in his words.
    Changed,
    /// It was sent, but to a chat with another name.
    Elsewhere,
    /// Nothing was sent, because the chat is called something else. The name is on the screen.
    Called,
    /// There is nothing of that name.
    NotFound,
    /// It is not done for anybody: deleting, sending, buying.
    Refused,
    /// Windows did not do it.
    Windows,
    Other,
}

/// No longer than this, in characters.
pub const LONGEST: usize = 220;
/// A title longer than this is broken off behind a word.
const NAME: usize = 60;
/// No more than this of an answer is looked at.
const MUCH: usize = 6000;

/// How it is said this time.
#[derive(Clone, Copy, PartialEq)]
enum Air {
    Plain,
    Sir,
    Good,
}
fn air(turn: u32) -> Air {
    [Air::Plain, Air::Sir, Air::Plain, Air::Good, Air::Plain, Air::Sir, Air::Plain, Air::Plain][turn as usize % 8]
}
/// What kind of sentence it is, for the manners around it.
#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Order,
    Fact,
    Fault,
    /// It has its manners already, or is not ours.
    Whole,
}

/// What is to be said. `None`: nothing.
pub fn aloud(s: &Said) -> Option<String> {
    let (text, kind) = body(s, &s.what)?;
    let text = match (kind, air(s.turn)) {
        (Kind::Order, Air::Good) => format!("{} {text}", if s.arabic { "حاضر يا فندم." } else { "Very good, sir." }),
        (Kind::Fault, Air::Good) if s.arabic => format!("للأسف، {text}"),
        (Kind::Fault, Air::Good) => format!("I am afraid {}", if ["Claude", "Gemini", "Windows", "I "].iter().any(|n| text.starts_with(n)) { text } else { small(&text) }),
        (Kind::Order | Kind::Fact | Kind::Fault, Air::Sir) => sir(text, s.arabic),
        _ => text,
    };
    Some(once(&text)).filter(|t| !t.is_empty())
}
/// With a "sir" at its end, unless it is long or ends in the other language.
fn sir(text: String, arabic: bool) -> String {
    let last = text.split_whitespace().rfind(|w| w.chars().any(char::is_alphabetic)).is_some_and(|w| rtl(w) == arabic);
    match text.strip_suffix('.').filter(|t| last && t.chars().count() <= 70) {
        Some(t) => format!("{t}{}.", if arabic { " يا فندم" } else { ", sir" }),
        None => text,
    }
}
/// One "sir" is polite, two are too many, whoever wrote them.
fn once(text: &str) -> String {
    let core = |w: &str| w.trim_matches(|c: char| !c.is_alphanumeric()).to_lowercase();
    let w: Vec<&str> = text.split_whitespace().collect();
    let (mut out, mut had, mut i) = (Vec::<String>::new(), false, 0);
    while i < w.len() {
        let n = if core(w[i]) == "sir" {
            1
        } else if w[i] == "يا" && w.get(i + 1).is_some_and(|x| core(x) == "فندم") {
            2
        } else {
            0
        };
        if n > 0 && had {
            // The mark behind it now stands behind the word before.
            let mark = w[i + n - 1].trim_start_matches(char::is_alphanumeric);
            if let Some(l) = out.last_mut() {
                *l = l.trim_end_matches([',', '،']).to_string() + mark;
            }
        } else {
            had |= n > 0;
            out.extend(w[i..i + n.max(1)].iter().map(|w| w.to_string()));
        }
        i += n.max(1);
    }
    out.join(" ")
}
fn small(s: &str) -> String {
    let mut c = s.chars();
    c.next().map_or(String::new(), |f| f.to_lowercase().collect::<String>() + c.as_str())
}
fn capital(s: &str) -> String {
    let mut c = s.chars();
    c.next().map_or(String::new(), |f| f.to_uppercase().collect::<String>() + c.as_str())
}

fn body(s: &Said, what: &What) -> Option<(String, Kind)> {
    let ar = s.arabic;
    let either = |en: &str, a: &str| if ar { a.to_string() } else { en.to_string() };
    let order = |t: String| Some((t, Kind::Order));
    match what {
        What::Shown => None,
        What::Timer(n) => order(capital(&lasting(*n, ar)) + "."),
        What::MoreTime(n) => order(if ar { format!("كمان {}.", lasting(*n, ar)) } else { format!("{} more.", capital(&lasting(*n, ar))) }),
        What::Remind(w, wake) => {
            let when = match w {
                When::In(n) => Some(if ar { format!("كمان {}", lasting(*n, ar)) } else { format!("in {}", lasting(*n, ar)) }),
                w => w.at(s.now).map(|at| moment(at, s.now, ar)),
            };
            let what = match (ar, wake) {
                (false, false) => "I will remind you",
                (false, true) => "I will wake you",
                (true, false) => "هفكرك",
                (true, true) => "هصحيك",
            };
            order(when.map_or(format!("{what}."), |w| format!("{what} {w}.")))
        }
        What::Todo => order(either("It is on your list.", "اتضافت للقايمة.")),
        What::Keep => order(either("I shall remember that.", "هفتكر ده.")),
        What::Told => order(either("I have passed it on.", "الرسالة اتبعتت.")),
        What::Several(v) => {
            let v: Vec<(String, Kind)> = v.iter().filter_map(|w| body(s, w)).take(3).collect();
            let kind = if v.len() == 1 { v[0].1 } else { Kind::Whole };
            // Several orders are an order again; anything else among them keeps its own manners.
            let kind = if v.iter().all(|x| x.1 == Kind::Order) { Kind::Order } else { kind };
            (!v.is_empty()).then(|| (v.into_iter().map(|x| x.0).collect::<Vec<_>>().join(" "), kind))
        }
        What::Answer(f) => Some((fact(f, s.now, ar), Kind::Fact)),
        What::Reply(t) => {
            let t = plain(t);
            let whole = |t: String| Some((t, Kind::Whole));
            if t.is_empty() {
                return None;
            }
            whole(begin(&t, usize::MAX, LONGEST).unwrap_or_else(|| either("The answer is on the screen.", "الرد على الشاشة.")))
        }
        What::Unclear => Some((
            match (air(s.turn), ar) {
                (Air::Plain, false) => "I did not get that.",
                (Air::Sir, false) => "I did not quite catch that, sir.",
                (Air::Good, false) => "I beg your pardon?",
                (Air::Plain, true) => "مفهمتش، ممكن تاني؟",
                (Air::Sir, true) => "معلش يا فندم، ممكن تاني؟",
                (Air::Good, true) => "مش واضحة، ممكن تاني؟",
            }
            .into(),
            Kind::Whole,
        )),
        What::Offer => Some((s.maker.named(&either("Press Enter and I will ask Claude.", "دوس إنتر وأنا أسأل كلود.")), Kind::Whole)),
        What::Waits => Some((
            match (air(s.turn), ar) {
                (Air::Plain, false) => "It is on the screen.",
                (Air::Sir, false) => "It is on the screen, sir.",
                (Air::Good, false) => "It is on the screen, for your approval.",
                (Air::Plain, true) => "على الشاشة.",
                (Air::Sir, true) => "على الشاشة يا فندم.",
                (Air::Good, true) => "على الشاشة، في انتظار الموافقة.",
            }
            .into(),
            Kind::Whole,
        )),
        What::Finished(t) => {
            let done = match (air(s.turn), ar) {
                (Air::Plain, false) => "Done.",
                (Air::Sir, false) => "That is done, sir.",
                (Air::Good, false) => "All done.",
                (Air::Plain | Air::Good, true) => "خلصت.",
                (Air::Sir, true) => "خلصت يا فندم.",
            };
            let t = plain(t);
            // Half a sentence can say the opposite of the whole one.
            let more = begin(&t, 2, LONGEST - done.chars().count() - 1).or_else(|| (!t.is_empty()).then(|| either("The answer is on the screen.", "الرد على الشاشة.")));
            Some((more.map_or(done.into(), |m| format!("{done} {m}")), Kind::Whole))
        }
        What::Failed(f) => fault(*f, ar).map(|t| (s.maker.named(t), Kind::Fault)),
    }
}
fn fault(f: Fault, ar: bool) -> Option<&'static str> {
    let (en, a) = match f {
        Fault::Stopped => return None,
        Fault::Missing => ("Claude is not on this computer.", "كلود مش موجود على الجهاز ده."),
        Fault::SignedOut => ("Claude is signed out.", "كلود محتاج تسجيل دخول."),
        Fault::Offline => ("There is no internet.", "مفيش نت."),
        Fault::Limit => ("The limit of your Claude account is reached.", "حد الاستخدام في حساب كلود خلص."),
        Fault::Slow => ("Claude did not answer in time.", "كلود اتأخر في الرد."),
        Fault::Nonsense => ("That answer made no sense, so nothing was done.", "الرد مكانش مفهوم، فمفيش حاجة اتعملت."),
        Fault::Memory => ("There is too little free memory for that just now.", "الذاكرة مش كفاية دلوقتي."),
        Fault::Nobody => ("I could not tell which chat that is, so nothing was sent.", "مش واضح أنهي شات، فمفيش حاجة اتبعتت."),
        Fault::Changed => ("It was sent, but not quite in your words.", "اتبعتت، بس مش بنفس الكلام بالظبط."),
        Fault::Elsewhere => ("It was sent, but to a chat with another name.", "اتبعتت، بس لشات اسمه مختلف."),
        Fault::Called => ("That chat has another name, so nothing was sent.", "الشات ده اسمه مختلف، فمفيش حاجة اتبعتت."),
        Fault::NotFound => ("I could not find that.", "مفيش حاجة بالاسم ده."),
        Fault::Refused => ("That one is for your own hand.", "دي بتتعمل باليد بس."),
        Fault::Windows => ("Windows did not do it.", "ويندوز معملهاش."),
        Fault::Other => ("That did not work.", "منفعتش."),
    };
    Some(if ar { a } else { en })
}

fn fact(f: &Fact, now: i64, ar: bool) -> String {
    let today = Date::of(now);
    // Names and titles that others have written, without a full stop of their own, and not without an end.
    let name = |t: &str| {
        let mut n = String::new();
        for w in plain(t).split_whitespace() {
            if n.chars().count() + w.chars().count() >= NAME {
                break;
            }
            n = if n.is_empty() { w.into() } else { n + " " + w };
        }
        n.trim_end_matches(['.', '!', '?', '؟', ',', '،', ':', ';', '؛']).to_string()
    };
    match f {
        Fact::Time => {
            let m = minutes(now);
            match (m, ar) {
                (0, false) => "Midnight.".into(),
                (720, false) => "Twelve noon.".into(),
                (0 | 720, true) => format!("الساعة اتناشر {}.", part(m, true)),
                (_, false) if m % 60 == 0 => format!("{} o'clock.", capital(&clock(m, false))),
                (_, false) => capital(&clock(m, false)) + ".",
                (_, true) => format!("الساعة {}.", clock(m, true)),
            }
        }
        Fact::Date(d) => {
            let day = if ar { format!("{}، {}", AR_DAYS[d.weekday()], dated(*d, true)) } else { format!("{}, {}", EN_DAYS[d.weekday()], dated(*d, false)) };
            let year = match (d.y == today.y, ar) {
                (true, _) => String::new(),
                (false, true) => format!(" {}", arabic(d.y.max(0) as u64)),
                (false, false) => format!(" {}", d.y),
            };
            let of = match (d.days() - today.days(), ar) {
                (0, false) => "It is",
                (1, false) => "Tomorrow is",
                (_, false) => "That is",
                (0, true) => "النهارده",
                (1, true) => "بكرة",
                (_, true) => "ده يوم",
            };
            format!("{of} {day}{year}.")
        }
        Fact::Battery { percent, charging } => {
            let p = percents(*percent, ar);
            match (ar, charging) {
                (false, false) => format!("It is {p}."),
                (false, true) => format!("It is {p}, and charging."),
                (true, false) => format!("{p}."),
                (true, true) => format!("{p}، وبيشحن."),
            }
        }
        Fact::Weather { date, temp, low, high, sky } => {
            // Whatever the weather service sends: nobody has seen more degrees than this.
            let sane = |t: i32| t.clamp(-150, 150);
            weather(*date, temp.map(sane), sane(*low.min(high)), sane(*high.max(low)), *sky, today, ar)
        }
        Fact::Song(None) => (if ar { "مفيش حاجة شغالة." } else { "Nothing is playing." }).into(),
        Fact::Song(Some((title, artist))) => {
            let (t, a) = (name(title), name(artist));
            let this = if ar { "دي" } else { "That is" };
            match (t.is_empty(), a.is_empty()) {
                (true, _) => (if ar { "الاسم على الشاشة." } else { "The title is on the screen." }).into(),
                (_, true) => format!("{this} {t}."),
                // What is English stays in one piece, for the voice that can read it.
                _ if ar && (rtl(&t) || rtl(&a)) => format!("{this} {t}، غنا {a}."),
                _ => format!("{this} {t}, by {a}."),
            }
        }
        Fact::Volume { muted: true, .. } => (if ar { "الصوت مقفول." } else { "The sound is off." }).into(),
        Fact::Volume { percent, .. } if ar => format!("الصوت على {}.", percents(*percent, ar)),
        Fact::Volume { percent, .. } => format!("The volume is at {}.", percents(*percent, ar)),
        Fact::Timer(None) => (if ar { "مفيش تايمر شغال." } else { "No timer is running." }).into(),
        // Nobody counts the seconds of a quarter of an hour.
        Fact::Timer(Some(n)) => {
            let n = if *n >= 600 { (n + 30) / 60 * 60 } else { *n };
            if ar {
                format!("فاضل {}.", lasting(n, ar))
            } else {
                format!("{} left.", capital(&lasting(n, ar)))
            }
        }
        Fact::Agenda { date, items } => {
            let day = day(*date, today, ar);
            let items: Vec<(String, Option<i64>)> = items.iter().map(|(t, m)| (name(t), *m)).filter(|x| !x.0.is_empty()).collect();
            let n = items.len() as u64;
            if n == 0 {
                return if ar { format!("مفيش حاجة {day}.") } else { format!("Nothing {day}.") };
            }
            // Three short ones, or as many long ones as somebody can keep in mind.
            let mut room = 0;
            let few = items.iter().enumerate().take(3).take_while(|(i, x)| {
                room += x.0.chars().count() + 30;
                *i == 0 || room <= 170
            });
            let said: Vec<String> = few.map(|x| x.1).map(|(t, m)| m.map_or(t.clone(), |m| if ar { format!("{t}، الساعة {}", clock(m, ar)) } else { format!("{t}, at {}", clock(m, ar)) })).collect();
            let more = n - said.len() as u64;
            if ar {
                let more = if more == 0 { String::new() } else { format!("، وكمان {}", things(more)) };
                format!("{} {day}: {}{more}.", things(n), said.join("، "))
            } else {
                let last = if more == 0 { String::new() } else { format!("; and {} more", english(more)) };
                format!("{} {} {day}: {}{last}.", capital(&english(n)), if n == 1 { "thing" } else { "things" }, said.join("; "))
            }
        }
        Fact::Net(None) => (if ar { "مفيش نت." } else { "There is no connection." }).into(),
        Fact::Net(Some(n)) => match (name(n), ar) {
            (n, false) if n.is_empty() => "You are online.".into(),
            (n, true) if n.is_empty() => "النت شغال.".into(),
            (n, false) => format!("You are on {n}."),
            (n, true) => format!("النت شغال، على {n}."),
        },
        Fact::Sum(v) => {
            let near = (v * 1000.0).round() / 1000.0;
            let about = (near - v).abs() > 1e-9;
            // Nobody can follow the digits of a number like that.
            if !v.is_finite() || v.abs() >= 1e9 || about && near == 0.0 {
                return (if ar { "الناتج على الشاشة." } else { "The result is on the screen." }).into();
            }
            let n = numbers(&calc::show(near), ar);
            match (about, ar) {
                (false, false) => format!("It is {n}."),
                (true, false) => format!("It is about {n}."),
                (false, true) => format!("{n}."),
                (true, true) => format!("حوالي {n}."),
            }
        }
    }
}
fn things(n: u64) -> String {
    counted(n, "حاجة واحدة", "حاجتين", "حاجات", "حاجة")
}
fn percents(p: u8, ar: bool) -> String {
    if ar {
        format!("{} في المية", arabic(p.into()))
    } else {
        format!("{p} percent")
    }
}
fn weather(date: Date, temp: Option<i32>, low: i32, high: i32, sky: Sky, today: Date, ar: bool) -> String {
    let n = |t: i32| match (t < 0, ar) {
        (false, false) => t.to_string(),
        (true, false) => format!("minus {}", -t),
        (false, true) => arabic(t as u64),
        (true, true) => format!("ناقص {}", arabic(t.unsigned_abs().into())),
    };
    // With the word for them, which in Arabic depends on the number.
    let degrees = |t: i32| match ar {
        false => format!("{} {}", n(t), if t.abs() == 1 { "degree" } else { "degrees" }),
        true => format!("{}{}", if t < 0 { "ناقص " } else { "" }, counted(t.unsigned_abs().into(), "درجة واحدة", "درجتين", "درجات", "درجة")),
    };
    let now = temp.filter(|_| date == today);
    let sky = match (sky, ar, now.is_some()) {
        (Sky::Clear, false, true) => "and clear",
        (Sky::Clear, false, false) => "with a clear sky",
        (Sky::Partly, false, _) => "with some clouds",
        (Sky::Cloudy, false, true) => "and cloudy",
        (Sky::Cloudy, false, false) => "under clouds",
        (Sky::Fog, false, _) => "with fog",
        (Sky::Rain, false, _) => "with rain",
        (Sky::Snow, false, _) => "with snow",
        (Sky::Storm, false, _) => "with a storm",
        (Sky::Clear, true, _) => "والجو صافي",
        (Sky::Partly, true, _) => "وفيه شوية سحاب",
        (Sky::Cloudy, true, _) => "والجو مغيم",
        (Sky::Fog, true, _) => "وفيه شبورة",
        (Sky::Rain, true, _) => "وفيه مطر",
        (Sky::Snow, true, _) => "وفيه تلج",
        (Sky::Storm, true, _) => "وفيه عاصفة",
    };
    let day = day(date, today, ar);
    match (now, ar) {
        (Some(t), false) => format!("It is {}, {sky}.", degrees(t)),
        (Some(t), true) => format!("{}، {sky}.", degrees(t)),
        (None, false) if low == high => format!("{}, {}, {sky}.", capital(&day), degrees(low)),
        (None, true) if low == high => format!("{day} {}، {sky}.", degrees(low)),
        (None, false) => format!("{}, {} to {}, {sky}.", capital(&day), n(low), degrees(high)),
        (None, true) => format!("{day} من {} ل{}، {sky}.", n(low), degrees(high)),
    }
}

// Numbers and times.

const ONES: [&str; 20] = ["zero", "one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten", "eleven", "twelve", "thirteen", "fourteen", "fifteen", "sixteen", "seventeen", "eighteen", "nineteen"];
const TENS: [&str; 10] = ["", "", "twenty", "thirty", "forty", "fifty", "sixty", "seventy", "eighty", "ninety"];
const ORDINALS: [&str; 31] = [
    "first", "second", "third", "fourth", "fifth", "sixth", "seventh", "eighth", "ninth", "tenth", "eleventh", "twelfth", "thirteenth", "fourteenth", "fifteenth", "sixteenth", "seventeenth", "eighteenth", "nineteenth", //
    "twentieth", "twenty-first", "twenty-second", "twenty-third", "twenty-fourth", "twenty-fifth", "twenty-sixth", "twenty-seventh", "twenty-eighth", "twenty-ninth", "thirtieth", "thirty-first",
];
const EN_DAYS: [&str; 7] = ["Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday"];
const EN_MONTHS: [&str; 12] = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];
const AR_ONES: [&str; 20] = ["صفر", "واحد", "اتنين", "تلاتة", "أربعة", "خمسة", "ستة", "سبعة", "تمانية", "تسعة", "عشرة", "حداشر", "اتناشر", "تلتاشر", "أربعتاشر", "خمستاشر", "ستاشر", "سبعتاشر", "تمنتاشر", "تسعتاشر"];
const AR_TENS: [&str; 10] = ["", "", "عشرين", "تلاتين", "أربعين", "خمسين", "ستين", "سبعين", "تمانين", "تسعين"];
const AR_HUNDREDS: [&str; 10] = ["", "مية", "ميتين", "تلتمية", "ربعمية", "خمسمية", "ستمية", "سبعمية", "تمنمية", "تسعمية"];
/// In front of what is counted: «خمس دقايق», but «خمسة وعشرين دقيقة».
const AR_SHORT: [&str; 11] = ["", "", "", "تلات", "أربع", "خمس", "ست", "سبع", "تمن", "تسع", "عشر"];
const AR_DAYS: [&str; 7] = ["الاتنين", "التلات", "الأربع", "الخميس", "الجمعة", "السبت", "الحد"];
const AR_MONTHS: [&str; 12] = ["يناير", "فبراير", "مارس", "أبريل", "مايو", "يونيو", "يوليو", "أغسطس", "سبتمبر", "أكتوبر", "نوفمبر", "ديسمبر"];

/// In words up to 99. The voices read larger numbers right by themselves.
fn english(n: u64) -> String {
    match n {
        0..20 => ONES[n as usize].into(),
        20..100 if n % 10 == 0 => TENS[n as usize / 10].into(),
        20..100 => format!("{}-{}", TENS[n as usize / 10], ONES[n as usize % 10]),
        _ => n.to_string(),
    }
}
/// As Egyptians count, always in words: an Arabic voice reads digits in the language of the news.
pub fn arabic(n: u64) -> String {
    let mut parts: Vec<String> = vec![];
    let mut rest = n;
    for (size, one, two) in [(1_000_000_000, "مليار", "اتنين مليار"), (1_000_000, "مليون", "اتنين مليون"), (1000, "ألف", "ألفين")] {
        let k = rest / size;
        rest %= size;
        match k {
            0 => {}
            1 => parts.push(one.into()),
            2 => parts.push(two.into()),
            3..=10 if size == 1000 => parts.push(format!("{} تلاف", AR_SHORT[k as usize])),
            _ => parts.push(format!("{} {one}", arabic(k))),
        }
    }
    if rest >= 100 {
        parts.push(AR_HUNDREDS[rest as usize / 100].into());
        rest %= 100;
    }
    if rest >= 20 {
        if rest % 10 > 0 {
            parts.push(AR_ONES[rest as usize % 10].into());
        }
        parts.push(AR_TENS[rest as usize / 10].into());
    } else if rest > 0 || parts.is_empty() {
        parts.push(AR_ONES[rest as usize].into());
    }
    parts.join(" و")
}
/// The number together with what is counted: one of them, two of them, three to ten, and more.
fn counted(n: u64, one: &str, two: &str, few: &str, many: &str) -> String {
    match (n, n % 100) {
        (1, _) => one.into(),
        (2, _) => two.into(),
        (3..=10, _) => format!("{} {few}", AR_SHORT[n as usize]),
        (_, r @ 3..=10) => format!("{} و{} {few}", arabic(n - r), AR_SHORT[r as usize]),
        _ => format!("{} {many}", arabic(n)),
    }
}
/// "Half an hour", "ten minutes", «ساعة ونص», without a capital letter.
fn lasting(secs: i64, ar: bool) -> String {
    let secs = secs.max(0) as u64;
    let (h, m, s) = (secs / 3600, secs / 60 % 60, secs % 60);
    if ar {
        let hours = |h| counted(h, "ساعة", "ساعتين", "ساعات", "ساعة");
        let mins = |m| counted(m, "دقيقة", "دقيقتين", "دقايق", "دقيقة");
        return match (h, m, s) {
            (0, 30, 0) => "نص ساعة".into(),
            (0, 15, 0) => "ربع ساعة".into(),
            (0, 20, 0) => "تلت ساعة".into(),
            (0, 0, 30) => "نص دقيقة".into(),
            (1.., 15 | 20 | 30, 0) => format!("{} و{}", hours(h), if m == 15 { "ربع" } else if m == 20 { "تلت" } else { "نص" }),
            (0, 1.., 30) => format!("{} ونص", mins(m)),
            _ => {
                let mut v = vec![];
                v.extend((h > 0).then(|| hours(h)));
                v.extend((m > 0).then(|| mins(m)));
                v.extend((s > 0 || v.is_empty()).then(|| counted(s, "ثانية", "ثانيتين", "ثواني", "ثانية")));
                v.join(" و")
            }
        };
    }
    let of = |n: u64, what: &str| format!("{} {what}{}", english(n), if n == 1 { "" } else { "s" });
    match (h, m, s) {
        (0, 30, 0) => "half an hour".into(),
        (0, 0, 30) => "half a minute".into(),
        (1, 30, 0) => "an hour and a half".into(),
        (1, 0, 0) => "an hour".into(),
        (0, 1, 30) => "a minute and a half".into(),
        (2.., 30, 0) => format!("{} and a half hours", english(h)),
        _ => {
            let v: Vec<String> = [(h, "hour"), (m, "minute"), (s, "second")].into_iter().filter(|x| x.0 > 0).map(|x| of(x.0, x.1)).collect();
            match v.len() {
                0 => of(0, "second"),
                3 => format!("{}, {} and {}", v[0], v[1], v[2]),
                _ => v.join(" and "),
            }
        }
    }
}
/// "Twenty past four", «أربعة وتلت». Which half of the day it is, is not in it.
fn clock(m: i64, ar: bool) -> String {
    let (h, m) = (m / 60 % 24, (m % 60) as u64);
    let hour = |h: i64| {
        let h = if h % 12 == 0 { 12 } else { h as usize % 12 };
        match (ar, h) {
            (false, _) => ONES[h],
            // The hour is a woman in Arabic, but only at one o'clock can that be heard.
            (true, 1) => "واحدة",
            (true, _) => AR_ONES[h],
        }
    };
    if ar {
        let mins = |m| counted(m, "دقيقة", "دقيقتين", "دقايق", "دقيقة");
        return match m {
            0 => hour(h).into(),
            5 => format!("{} وخمسة", hour(h)),
            10 => format!("{} وعشرة", hour(h)),
            15 => format!("{} وربع", hour(h)),
            20 => format!("{} وتلت", hour(h)),
            25 => format!("{} ونص إلا خمسة", hour(h)),
            30 => format!("{} ونص", hour(h)),
            35 => format!("{} ونص وخمسة", hour(h)),
            40 => format!("{} إلا تلت", hour(h + 1)),
            45 => format!("{} إلا ربع", hour(h + 1)),
            50 => format!("{} إلا عشرة", hour(h + 1)),
            55 => format!("{} إلا خمسة", hour(h + 1)),
            1..40 => format!("{} و{}", hour(h), mins(m)),
            _ => format!("{} إلا {}", hour(h + 1), mins(60 - m)),
        };
    }
    let mins = |m: u64| if m % 5 == 0 { english(m) } else { format!("{} minute{}", english(m), if m == 1 { "" } else { "s" }) };
    match m {
        0 => hour(h).into(),
        15 => format!("quarter past {}", hour(h)),
        30 => format!("half past {}", hour(h)),
        45 => format!("quarter to {}", hour(h + 1)),
        1..30 => format!("{} past {}", mins(m), hour(h)),
        _ => format!("{} to {}", mins(60 - m), hour(h + 1)),
    }
}
/// Which part of the day it is.
fn part(m: i64, ar: bool) -> &'static str {
    match (m / 60 % 24, ar) {
        (0..=3 | 21.., false) => "at night",
        (4..=11, false) => "in the morning",
        (12..=17, false) => "in the afternoon",
        (_, false) => "in the evening",
        (4..=5, true) => "الفجر",
        (6..=11, true) => "الصبح",
        (12..=14, true) => "الضهر",
        (15..=17, true) => "العصر",
        (18, true) => "المغرب",
        (_, true) => "بالليل",
    }
}
/// The time with the part of the day.
fn exact(m: i64, ar: bool) -> String {
    match (m, ar) {
        (0, false) => "midnight".into(),
        (720, false) => "noon".into(),
        _ => format!("{} {}", clock(m, ar), part(m, ar)),
    }
}
/// "The twenty-sixth of December", «ستة وعشرين ديسمبر».
fn dated(d: Date, ar: bool) -> String {
    let month = (d.m.clamp(1, 12) - 1) as usize;
    if ar {
        format!("{} {}", arabic(d.d.into()), AR_MONTHS[month])
    } else {
        format!("the {} of {}", ORDINALS[(d.d.clamp(1, 31) - 1) as usize], EN_MONTHS[month])
    }
}
/// "Tomorrow", "on Monday", «يوم الاتنين».
fn day(d: Date, today: Date, ar: bool) -> String {
    match (d.days() - today.days(), ar) {
        (0, false) => "today".into(),
        (1, false) => "tomorrow".into(),
        (0, true) => "النهارده".into(),
        (1, true) => "بكرة".into(),
        (2..=6, false) => format!("on {}", EN_DAYS[d.weekday()]),
        (2..=6, true) => format!("يوم {}", AR_DAYS[d.weekday()]),
        (_, false) => format!("on {}", dated(d, ar)),
        (_, true) => format!("يوم {}", dated(d, ar)),
    }
}
/// "At five", and when that is not the next five o'clock: "tomorrow at five in the afternoon".
fn moment(at: i64, now: i64, ar: bool) -> String {
    let m = minutes(at);
    match ((0..DAY / 2).contains(&(at - now)), ar) {
        (true, false) => format!("at {}", clock(m, ar)),
        (true, true) => format!("الساعة {}", clock(m, ar)),
        (false, false) => format!("{} at {}", day(Date::of(at), Date::of(now), ar), exact(m, ar)),
        (false, true) => format!("{} الساعة {}", day(Date::of(at), Date::of(now), ar), exact(m, ar)),
    }
}

// What others have written.

const BEFORE: &[char] = &['(', '[', '{', '«', '"', '\'', '“', '”', '‘', '’', '*', '_', '<'];
const BEHIND: &[char] = &['.', ',', ';', ':', '!', '?', '…', ')', ']', '}', '»', '"', '\'', '“', '”', '‘', '’', '*', '_', '>', '؟', '،', '؛'];
/// What stands around a word, and the word.
fn edges(w: &str) -> (&str, &str, &str) {
    let core = w.trim_start_matches(BEFORE);
    let before = &w[..w.len() - core.len()];
    let inner = core.trim_end_matches(BEHIND);
    (before, inner, &core[inner.len()..])
}

/// A text from Claude or from anywhere else as it can be said: without markdown, links, paths, codes and pictures, and with
/// times, percent, degrees and dates in words. In Arabic every number is in words. Whole sentences, in one line.
pub fn plain(text: &str) -> String {
    let text: String = text.chars().take(MUCH).collect();
    let ar = in_arabic(&text);
    let code = codes::find(&text);
    let (mut out, mut fenced) = (String::new(), false);
    for l in text.lines() {
        let l = l.trim();
        if l.starts_with("~~~") {
            fenced = !fenced;
            continue;
        }
        // A block of code may begin behind the last word of a line.
        let opens = l.matches("```").count() % 2 == 1;
        fenced ^= opens;
        let l = if opens && fenced { l.split("```").next().unwrap_or("") } else { l };
        // A table cannot be listened to.
        if fenced != opens || l.starts_with('|') {
            continue;
        }
        let l = without(&inline(unlisted(l)), ar, code.as_deref());
        let l = runs(&l).iter().map(|r| numbers(&r.text, r.arabic)).collect::<Vec<_>>().join(" ");
        let l = tidy(&l);
        if !l.chars().any(char::is_alphanumeric) {
            continue;
        }
        if !out.is_empty() {
            out.push(' ');
        }
        out.push_str(&l);
        if !l.trim_end_matches([')', '"', '»', '”', '\'']).ends_with(['.', '!', '?', '؟', ':', ',', '،', ';', '؛']) {
            out.push('.');
        }
    }
    out
}
/// Without the signs of a heading, a quotation or a list.
fn unlisted(mut l: &str) -> &str {
    loop {
        let was = l;
        l = l.trim_start_matches(['#', '>']).trim_start();
        for sign in ["- ", "* ", "+ ", "• ", "– ", "— ", "[ ] ", "[x] ", "[X] "] {
            l = l.strip_prefix(sign).unwrap_or(l).trim_start();
        }
        let n = l.bytes().take_while(u8::is_ascii_digit).count();
        if (1..=3).contains(&n) {
            l = l[n..].strip_prefix(". ").or(l[n..].strip_prefix(") ")).unwrap_or(l).trim_start();
        }
        if l == was {
            return l;
        }
    }
}
/// Links in brackets, code between ticks, tags and pictures.
fn inline(l: &str) -> String {
    let c: Vec<char> = l.chars().collect();
    let find = |from: usize, x: char| c.get(from..).and_then(|r| r.iter().position(|y| *y == x)).map(|n| n + from);
    let link = |at: usize| {
        let mid = find(at, ']')?;
        let end = c.get(mid + 1).filter(|x| **x == '(').and_then(|_| find(mid + 1, ')'))?;
        Some((c[at + 1..mid].iter().collect::<String>(), end + 1))
    };
    let (mut out, mut i) = (String::new(), 0);
    while i < c.len() {
        match c[i] {
            '!' if c.get(i + 1) == Some(&'[') && link(i + 1).is_some() => {
                i = link(i + 1).map_or(i + 1, |l| l.1);
                continue;
            }
            '[' if link(i).is_some() => {
                if let Some((words, end)) = link(i) {
                    out.push_str(&inline(&words));
                    i = end;
                    continue;
                }
            }
            '`' => {
                let n = c[i..].iter().take_while(|x| **x == '`').count();
                if let Some(end) = find(i + n, '`') {
                    let said: String = c[i + n..end].iter().collect();
                    // `cargo test` can be said, `x = f(y)` cannot.
                    if !said.contains("--") && said.chars().all(|x| x.is_alphanumeric() || " -'.,:%".contains(x)) {
                        out.push_str(&said);
                    } else if said.contains(['\\', '/']) {
                        // A path in it takes the word in front of it along.
                        out.push_str(said.split_whitespace().next().filter(|w| is_path(w)).unwrap_or(""));
                    }
                    i = end + c[end..].iter().take_while(|x| **x == '`').count();
                    continue;
                }
            }
            '<' if c.get(i + 1).is_some_and(|x| x.is_ascii_alphabetic() || *x == '/') && find(i, '>').is_some_and(|e| e - i < 60) && !c[i..].starts_with(&['<', 'h', 't', 't', 'p']) => {
                out.push(' ');
                i = find(i, '>').map_or(i + 1, |e| e + 1);
                continue;
            }
            // Struck out is not said.
            '~' if c.get(i + 1) == Some(&'~') => {
                let end = (i + 2..c.len()).find(|e| c[*e] == '~' && c.get(e + 1) == Some(&'~'));
                i = end.unwrap_or(i) + 2;
                continue;
            }
            '→' | '⇒' | '➜' | '➔' => out.push(','),
            '&' if c.get(i + 1).is_none_or(|x| x.is_whitespace()) => out.push_str(if in_arabic(l) { "و" } else { "and" }),
            '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2060}'..='\u{206f}' | '\u{fe00}'..='\u{fe0f}' | '\u{feff}' => {}
            x if unsaid(x) || x.is_control() => out.push(' '),
            x => out.push(x),
        }
        i += 1;
    }
    out
}
/// Pictures, arrows and boxes.
fn unsaid(c: char) -> bool {
    matches!(c, '\u{20d0}'..='\u{20ff}' | '\u{2190}'..='\u{21ff}' | '\u{2300}'..='\u{23ff}' | '\u{2460}'..='\u{27bf}' | '\u{2900}'..='\u{297f}' | '\u{2b00}'..='\u{2bff}' | '\u{e000}'..='\u{f8ff}' | '\u{1f000}'..='\u{1faff}' | '\u{e0000}'..='\u{e0fff}')
}
/// Without links, paths, codes and telephone numbers, and without the stars around a word.
fn without(l: &str, ar: bool, code: Option<&str>) -> String {
    let w: Vec<&str> = l.split_whitespace().collect();
    let mut out: Vec<String> = vec![];
    let mut i = 0;
    while i < w.len() {
        let (before, core, behind) = edges(w[i]);
        // <https://example.com> is a link too.
        let whole = |t: &str| format!("{}{t}{}", before.replace('<', ""), behind.replace('>', ""));
        let mut last = i;
        if drive(core) {
            // The name of a folder may have spaces in it.
            for j in i + 1..w.len().min(i + 9) {
                if named(edges(w[last]).1) || drive(edges(w[j]).1) {
                    break;
                }
                if w[j].contains('\\') {
                    last = j;
                }
            }
        }
        if core.contains("://") || core.starts_with("www.") || !core.contains('@') && site(core) {
            out.push(whole(if ar { "لينك" } else { "a link" }));
        } else if core.split_once('@').is_some_and(|(a, b)| !a.is_empty() && b.contains('.')) {
            out.push(whole(if ar { "عنوان إيميل" } else { "an e-mail address" }));
        } else if is_path(core) {
            gone(&mut out, edges(w[last]).2);
        } else if is_code(core) || code.is_some_and(|c| digits(core) == c) {
            gone(&mut out, behind);
        } else if let Some(n) = telephone(&w[i..]) {
            out.push(format!("{before}{}{}", if ar { "رقم" } else { "a number" }, edges(w[i + n - 1]).2));
            last = i + n - 1;
        } else {
            out.push(unstarred(w[i]));
        }
        i = last + 1;
    }
    out.join(" ")
}
/// It is left out, together with the "in" in front of it. The mark behind it stays.
fn gone(out: &mut Vec<String>, behind: &str) {
    const IN: &[&str] = &["in", "at", "to", "from", "under", "into", "as", "في", "على", "من", "تحت", "جوه"];
    if out.last().is_some_and(|w| IN.contains(&w.to_lowercase().as_str())) {
        out.pop();
        if out.last().is_some_and(|w| ["is", "are", "was", "were"].contains(&w.as_str())) {
            out.push("there".into());
        }
    }
    let mark: String = behind.chars().filter(|c| ".,;:!?؟،؛".contains(*c)).collect();
    if let Some(l) = out.last_mut() {
        l.push_str(&mark);
    }
}
fn unstarred(w: &str) -> String {
    // "2 * 3" is a sum.
    if w == "*" {
        return w.into();
    }
    let w = w.replace("~~", "").replace('*', "");
    w.trim_matches('_').replace('_', " ")
}
fn drive(w: &str) -> bool {
    let b = w.as_bytes();
    b.len() >= 3 && b[0].is_ascii_alphabetic() && b[1] == b':' && (b[2] == b'\\' || b[2] == b'/')
}
/// It ends like the name of a file.
fn named(w: &str) -> bool {
    w.rsplit_once('.').is_some_and(|(_, e)| (1..=5).contains(&e.len()) && e.chars().all(|c| c.is_ascii_alphanumeric()))
}
/// "example.com/page". Without a page it can be said.
fn site(w: &str) -> bool {
    let Some((host, _)) = w.split_once('/') else { return false };
    let end = host.rsplit_once('.').map_or("", |x| x.1);
    host.len() > end.len() + 1 && (2..=6).contains(&end.len()) && end.chars().all(|c| c.is_ascii_alphabetic()) && host.chars().all(|c| c.is_ascii_alphanumeric() || ".-:".contains(c))
}
fn is_path(w: &str) -> bool {
    let letters = w.chars().any(char::is_alphabetic);
    drive(w) || w.contains('\\') || letters && (["/", "~/", "./", "../"].iter().any(|s| w.starts_with(s)) || w.matches('/').count() >= 2 || w.contains('/') && named(w))
}
/// "c702c8e", "x7Kp9Qz2": letters and digits without an order. "Windows11" and "1h20m30s" are none.
fn is_code(w: &str) -> bool {
    let w: Vec<char> = w.chars().filter(|c| *c != '-').collect();
    let (digit, letter) = (w.iter().filter(|c| c.is_ascii_digit()).count(), w.iter().filter(|c| c.is_ascii_alphabetic()).count());
    if digit == 0 || letter == 0 || digit + letter != w.len() || w.len() < 7 || w.iter().all(|c| c.is_ascii_digit() || "hmsd".contains(*c)) {
        return false;
    }
    let turns = w.windows(2).filter(|p| p[0].is_ascii_digit() != p[1].is_ascii_digit()).count();
    let front: String = w.iter().take_while(|c| !c.is_ascii_digit()).collect();
    w.iter().all(char::is_ascii_hexdigit) && (turns >= 2 || front.is_empty()) || turns >= 3 || digit >= 6 && !front.is_empty() && unit(&front).is_none()
}
/// So many of these words are one telephone number, or the number of a card.
fn telephone(w: &[&str]) -> Option<usize> {
    let only = |t: &str| digits(t).chars().all(|c| c.is_ascii_digit() || "+-()".contains(c)) && t.chars().any(char::is_numeric);
    let count = |t: &str| t.chars().filter(|c| c.is_numeric()).count();
    let mut n = 0;
    while n < w.len().min(8) && only(edges(w[n]).1) {
        n += 1;
        if !edges(w[n - 1]).2.trim_end_matches(')').is_empty() {
            break;
        }
    }
    let first = digits(edges(w.first()?).1);
    if n == 0 || a_date(&first).is_some() {
        return None;
    }
    let all: usize = w[..n].iter().map(|t| count(t)).sum();
    let begins = first.starts_with(['0', '+']);
    // Without one of these in front, several numbers in a row are only one if they come in fours.
    let card = n >= 3 && w[..n].iter().all(|t| count(t) == 4) && all >= 12;
    if begins && all >= 7 || card {
        return Some(n);
    }
    (count(w[0]) >= 10).then_some(1)
}
/// No holes where something was left out, and one mark where there would be two.
fn tidy(l: &str) -> String {
    let mut l = l.to_string();
    for empty in ["()", "( )", "[]", "[ ]", "\"\"", "«»", "“”"] {
        l = l.replace(empty, " ");
    }
    let mut out = String::new();
    for w in l.split_whitespace() {
        if !out.is_empty() && !w.chars().all(|c| ".,;:!?؟،؛)".contains(c)) {
            out.push(' ');
        }
        for c in w.chars() {
            let last = out.trim_end().chars().last();
            let (soft, hard) = (last.is_some_and(|l| ",;:،؛".contains(l)), last.is_some_and(|l| ".!?؟…".contains(l)));
            if (soft || hard) && ",;:،؛".contains(c) || hard && c == '.' {
                continue;
            }
            if soft && ".!?؟".contains(c) {
                out.truncate(out.trim_end().len());
                out.pop();
            }
            out.push(c);
        }
    }
    out.trim_matches(|c: char| c.is_whitespace() || ",;،؛".contains(c)).to_string()
}

/// Digits and their marks as in English.
fn digits(s: &str) -> String {
    let one = |c: char| match c {
        '٠'..='٩' => char::from(b'0' + (c as u32 - '٠' as u32) as u8),
        '۰'..='۹' => char::from(b'0' + (c as u32 - '۰' as u32) as u8),
        '٪' => '%',
        '٫' => '.',
        '٬' => ',',
        '\u{2212}' => '-',
        c => c,
    };
    s.chars().map(one).collect()
}
/// "1,200.50" is 1200 and "50".
fn value(s: &str) -> Option<(u64, &str)> {
    let ok = |x: &str| !x.is_empty() && x.bytes().all(|b| b.is_ascii_digit());
    let (whole, part) = s.split_once('.').map_or((s, None), |(a, b)| (a, Some(b)));
    let groups: Vec<&str> = whole.split(',').collect();
    let right = groups.iter().all(|g| ok(g)) && (groups.len() == 1 || groups[0].len() <= 3 && groups[1..].iter().all(|g| g.len() == 3));
    if !right || part.is_some_and(|p| !ok(p)) {
        return None;
    }
    let whole = groups.concat();
    Some((whole.parse().ok().filter(|n| *n < 1_000_000_000_000)?, part.unwrap_or("").trim_end_matches('0')))
}
/// With what stands behind the point: «تلاتة ونص», «تلاتة فاصلة أربعتاشر».
fn pointed(whole: u64, part: &str) -> String {
    match (whole, part) {
        (n, "") => arabic(n),
        (0, "5") => "نص".into(),
        (0, "25") => "ربع".into(),
        (0, "75") => "تلات تربع".into(),
        (n, "5") => format!("{} ونص", arabic(n)),
        (n, "25") => format!("{} وربع", arabic(n)),
        (n, "75") => format!("{} إلا ربع", arabic(n + 1)),
        (n, p) if p.len() <= 3 && !p.starts_with('0') => format!("{} فاصلة {}", arabic(n), arabic(p.parse().unwrap_or(0))),
        (n, p) => format!("{} فاصلة {}", arabic(n), p.bytes().map(|b| AR_ONES[(b - b'0') as usize % 10]).collect::<Vec<_>>().join(" ")),
    }
}
/// Every number of this text in words, as far as the voice would not find them itself.
fn numbers(text: &str, ar: bool) -> String {
    let t = digits(text);
    let w: Vec<&str> = t.split_whitespace().collect();
    // A mark behind a word parts it from the next one.
    let follows = |i: usize, behind: &str| w.get(i).filter(|_| behind.is_empty()).map(|n| edges(n)).filter(|n| n.0.is_empty()).unwrap_or_default();
    let mut out: Vec<String> = vec![];
    let mut i = 0;
    while i < w.len() {
        let (before, mut core, mut behind) = edges(w[i]);
        let prev = if i > 0 { w[i - 1] } else { "" };
        let mut next = follows(i + 1, behind);
        i += 1;
        // "EGP 4,200" is one thing.
        let joined;
        if matches!(unit(core), Some(Unit::Money(..))) && next.1.starts_with(|c: char| c.is_ascii_digit()) {
            joined = format!("{core}{}", next.1);
            (core, behind) = (&joined, next.2);
            next = follows(i + 1, behind);
            i += 1;
        }
        let said = if core.contains(|c: char| c.is_ascii_digit()) { number(core, next.1, prev, ar) } else { None };
        match said {
            Some((t, true)) => {
                out.push(format!("{before}{t}{}", next.2));
                i += 1;
            }
            Some((t, false)) => out.push(format!("{before}{t}{behind}")),
            None if ar && core.chars().all(|c| c.is_ascii_digit() || ".,:/-–".contains(c)) => {
                let groups: Vec<String> = core.split(|c: char| !c.is_ascii_digit()).filter(|g| !g.is_empty()).map(|g| value(g).map_or("رقم".into(), |v| arabic(v.0))).collect();
                out.push(format!("{before}{}{behind}", groups.join(" ")));
            }
            None => out.push(format!("{before}{core}{behind}")),
        }
    }
    out.join(" ")
}
/// What is counted in threes to tens: «خمس أيام».
const FEW: &[&str] = &[
    "دقايق", "دقائق", "ساعات", "ثواني", "أيام", "ايام", "شهور", "أشهر", "أسابيع", "سنين", "سنوات", "مرات", "درجات", "حاجات", "رسايل", "رسائل", "ملفات", "صفحات", "صور", "مكالمات", "طلبات", "إعلانات", "اعلانات", "نقط", "نقاط", "مواعيد", "خطوات",
];
/// One number with the sign or the word that belongs to it, and whether the next word was used up. `None`: it can stay.
fn number(core: &str, next: &str, prev: &str, ar: bool) -> Option<(String, bool)> {
    let at = core.find(|c: char| c.is_ascii_digit())?;
    // «و5», «ب50», «الـ20»: a letter that is glued to it.
    if core[..at].chars().next().is_some_and(is_rtl) {
        let glue: String = core[..at].chars().filter(|c| *c != 'ـ' && *c != '-').collect();
        if !["و", "ب", "ل", "ف", "ال", "بال", "وال", "لل", "ك"].contains(&glue.as_str()) {
            return None;
        }
        return number(&core[at..], next, prev, ar).map(|(t, used)| (glue + &t, used));
    }
    // «5دقايق».
    if let Some(n) = core.char_indices().find(|(i, c)| *i > at && is_rtl(*c)).map(|x| x.0) {
        let (a, b) = core.split_at(n);
        let (t, used) = number(a, b, prev, ar).unwrap_or((a.into(), false));
        return Some((if used { t } else { format!("{t} {b}") }, false));
    }
    if let Some(t) = a_time(core, next, prev, ar) {
        return Some(t);
    }
    if let Some(d) = a_date(core) {
        let t = dated(d, ar);
        let t = if prev.eq_ignore_ascii_case("the") { t.trim_start_matches("the ").to_string() } else { t };
        return Some((if ar { format!("{t} {}", arabic(d.y as u64)) } else { format!("{t} {}", d.y) }, false));
    }
    for (sign, en, a) in [("~", "about ", "حوالي "), ("≈", "about ", "حوالي "), ("#", "number ", "رقم "), ("-", "minus ", "ناقص "), ("+", "plus ", "زائد ")] {
        if let Some(rest) = core.strip_prefix(sign).filter(|r| !r.starts_with(['-', '+', '~', '#', '≈'])) {
            let (t, used) = number(rest, next, "", ar).unwrap_or((rest.into(), false));
            return Some((format!("{}{t}", if ar { a } else { en }), used));
        }
    }
    amount(core, next, prev, ar)
}
#[derive(Clone, Copy, PartialEq)]
enum Unit {
    None,
    Percent,
    Degrees,
    Money(&'static str, &'static str, &'static str),
}
fn unit(s: &str) -> Option<Unit> {
    const POUNDS: Unit = Unit::Money("pound", "pounds", "جنيه");
    Some(match s {
        "" => Unit::None,
        "%" => Unit::Percent,
        "°" | "°C" | "º" | "ºC" | "℃" | "°م" => Unit::Degrees,
        "$" | "USD" => Unit::Money("dollar", "dollars", "دولار"),
        "€" | "EUR" => Unit::Money("euro", "euros", "يورو"),
        "£" | "GBP" => Unit::Money("pound", "pounds", "جنيه استرليني"),
        "EGP" | "LE" | "L.E" | "E£" | "ج.م" | "جم" => POUNDS,
        _ => return None,
    })
}
fn amount(core: &str, next: &str, prev: &str, ar: bool) -> Option<(String, bool)> {
    let from = core.find(|c: char| c.is_ascii_digit())?;
    let to = core.rfind(|c: char| c.is_ascii_digit())? + 1;
    let (front, n, end) = (unit(&core[..from])?, &core[from..to], &core[to..]);
    let (end, thousand) = match end {
        "k" | "K" => (Unit::None, true),
        e => (unit(e)?, false),
    };
    let own = if front == Unit::None { end } else { front };
    // "50 %", "4,200 EGP". A word like "LE" only counts behind a number, and that is here.
    let word = if own == Unit::None && !next.is_empty() { unit(next).filter(|u| *u != Unit::None) } else { None };
    let of = word.unwrap_or(own);
    let many = ["million", "billion", "thousand", "مليون", "مليار", "ألف", "الف", "تلاف", "آلاف"].contains(&next);
    if let Some((a, b)) = n.split_once(['-', '–']) {
        let ((x, p), (y, q)) = (value(a)?, value(b)?);
        let size = |s: &str| s.replace(',', "").parse::<f64>().unwrap_or(0.0);
        // "10-20", but neither a telephone number nor "3-1", which is how a match ended.
        if size(b) <= size(a) || a.len() > 4 && !a.contains(',') {
            return None;
        }
        let t = if ar { format!("{} ل{}", pointed(x, p), with(y, q, of)) } else { format!("{a} to {}", english_with(b, y, of)) };
        return Some((t, word.is_some()));
    }
    if ar && n.contains('/') {
        let (a, b) = n.split_once('/')?;
        let ((x, ""), (y, "")) = (value(a)?, value(b)?) else { return None };
        return Some((format!("{} على {}", arabic(x), arabic(y)), false));
    }
    if ar && n.matches('.').count() > 1 {
        let v: Option<Vec<String>> = n.split('.').map(|p| value(p).map(|v| arabic(v.0))).collect();
        return Some((v?.join(" نقطة "), false));
    }
    let (whole, part) = value(n)?;
    if n.len() >= 10 && !n.contains([',', '.']) {
        return Some(((if ar { "رقم" } else { "a number" }).into(), false));
    }
    if many && of != Unit::None {
        let Unit::Money(_, money, ar_money) = of else { return None };
        return Some((if ar { format!("{} {next} {ar_money}", pointed(whole, part)) } else { format!("{n} {next} {money}") }, true));
    }
    if ar {
        if thousand {
            let less = format!("{part:0<3}").parse::<u64>().ok().filter(|_| part.len() <= 3)?;
            return Some((with(whole * 1000 + less, "", of), word.is_some()));
        }
        if of == Unit::None && part.is_empty() {
            if whole == 1 && prev.starts_with("الساع") {
                return Some(("واحدة".into(), false));
            }
            if (3..=10).contains(&whole) && FEW.contains(&next) {
                return Some((AR_SHORT[whole as usize].into(), false));
            }
            if (3..=10).contains(&whole) && ["ألف", "الف", "تلاف", "آلاف"].contains(&next) {
                return Some((format!("{} تلاف", AR_SHORT[whole as usize]), true));
            }
        }
        return Some((with(whole, part, of), word.is_some()));
    }
    if of == Unit::None {
        return None;
    }
    if thousand {
        return Some((english_with(&format!("{n} thousand"), 0, of), word.is_some()));
    }
    Some((english_with(n, whole, of), word.is_some()))
}
/// An Arabic number and what it is a number of.
fn with(whole: u64, part: &str, of: Unit) -> String {
    match of {
        Unit::None => pointed(whole, part),
        Unit::Percent => format!("{} في المية", pointed(whole, part)),
        Unit::Degrees if part.is_empty() => counted(whole, "درجة واحدة", "درجتين", "درجات", "درجة"),
        Unit::Degrees => format!("{} درجة", pointed(whole, part)),
        Unit::Money(_, _, m) => format!("{} {m}", pointed(whole, part)),
    }
}
fn english_with(n: &str, whole: u64, of: Unit) -> String {
    let one = whole == 1 && !n.contains('.');
    match of {
        Unit::None => n.into(),
        Unit::Percent => format!("{n} percent"),
        Unit::Degrees => format!("{n} {}", if one { "degree" } else { "degrees" }),
        Unit::Money(a, b, _) => format!("{n} {}", if one { a } else { b }),
    }
}
/// "16:20", "4:20 PM", "5pm", «5:30 م», and from one to another: "16:00-17:30".
fn a_time(core: &str, next: &str, prev: &str, ar: bool) -> Option<(String, bool)> {
    let half = |s: &str| match s.replace('.', "").to_lowercase().as_str() {
        "am" | "ص" | "صباحا" | "صباحًا" => Some(false),
        "pm" | "م" | "مساء" | "مساءً" => Some(true),
        _ => None,
    };
    let bare = |s: &str| {
        let (h, m) = s.split_once(':')?;
        let ok = |x: &str| x.bytes().all(|b| b.is_ascii_digit());
        let (h, m): (i64, i64) = ((1..=2).contains(&h.len()) && ok(h) && m.len() == 2 && ok(m)).then(|| (h.parse().ok(), m.parse().ok())).and_then(|(h, m)| Some((h?, m?)))?;
        (h < 24 && m < 60).then_some(h * 60 + m)
    };
    if let Some((a, b)) = core.split_once(['-', '–']) {
        let (a, b) = (bare(a)?, bare(b)?);
        let known = a >= 780 || b >= 780;
        let end = if known { exact(b, ar) } else { clock(b, ar) };
        return Some((if ar { format!("{} ل{end}", clock(a, ar)) } else { format!("{} to {end}", clock(a, ar)) }, false));
    }
    let glued = core.find(|c: char| c.is_ascii_alphabetic());
    let (time, own) = match glued {
        Some(n) => (&core[..n], Some(half(&core[n..])?)),
        None => (core, None),
    };
    let after = if own.is_none() { half(next) } else { None };
    // «5 م» may be five metres.
    let hour = || time.parse::<i64>().ok().filter(|h| (1..=12).contains(h) && (own.is_some() || after.is_some()) && (next.is_ascii() || prev.starts_with("الساع"))).map(|h| h * 60);
    let m = bare(time).or_else(hour)?;
    let pm = own.or(after);
    let m = match pm {
        Some(p) if m / 60 % 12 == 0 => m % 60 + if p { 720 } else { 0 },
        Some(true) if m < 720 => m + 720,
        _ => m,
    };
    // Whoever wrote the part of the day behind it has said it already.
    let told = ["الصبح", "الفجر", "الضهر", "العصر", "المغرب", "العشا", "بالليل", "بليل"].contains(&next) || ["tonight", "o'clock"].contains(&next);
    let known = pm.is_some() || !(60..780).contains(&m);
    Some((if known && !told { exact(m, ar) } else { clock(m, ar) }, after.is_some()))
}
/// "2026-12-26" and "26/12/2026". With only two numbers nobody knows which one is the month.
fn a_date(core: &str) -> Option<Date> {
    let mut p = core.split(['-', '/', '.']);
    let (a, b, c) = (p.next()?, p.next()?, p.next()?);
    let (y, m, d) = if a.len() == 4 { (a, b, c) } else { (c, b, a) };
    let ok = p.next().is_none() && y.len() == 4 && [m, d].iter().all(|x| (1..=2).contains(&x.len())) && [y, m, d].iter().all(|x| x.bytes().all(|b| b.is_ascii_digit()));
    ok.then(|| Date::parse(&format!("{y}-{m:0>2}-{d:0>2}"))).flatten()
}

fn sentences(t: &str) -> Vec<&str> {
    let c: Vec<(usize, char)> = t.char_indices().collect();
    let (mut out, mut from) = (vec![], 0);
    for (k, &(at, x)) in c.iter().enumerate() {
        if at < from || !['.', '!', '?', '؟', '…'].contains(&x) {
            continue;
        }
        let e = k + 1 + c[k + 1..].iter().take_while(|x| [')', ']', '»', '"', '”', '’', '\''].contains(&x.1)).count();
        if c.get(e).is_some_and(|x| !x.1.is_whitespace()) || x == '.' && shortened(&t[from..at]) {
            continue;
        }
        let end = c.get(e).map_or(t.len(), |x| x.0);
        out.push(t[from..end].trim());
        from = end;
    }
    out.push(t[from..].trim());
    out.retain(|s| !s.is_empty());
    out
}
/// The point belongs to the word: "Mr.", "e.g.", "J."
fn shortened(s: &str) -> bool {
    let w = s.rsplit(|c: char| c.is_whitespace() || c == '(').next().unwrap_or("");
    let single = w.len() == 1 && w.chars().all(|c| c.is_ascii_uppercase() && c != 'I');
    single || ["mr", "mrs", "ms", "dr", "st", "vs", "e.g", "i.e", "approx"].contains(&w.to_lowercase().as_str())
}
/// So many whole sentences from its beginning, in so much room. `None` if not even the first one fits.
fn begin(t: &str, most: usize, room: usize) -> Option<String> {
    let mut out = String::new();
    for s in sentences(t).into_iter().take(most) {
        if out.chars().count() + usize::from(!out.is_empty()) + s.chars().count() > room {
            break;
        }
        if !out.is_empty() {
            out.push(' ');
        }
        out.push_str(s);
    }
    (!out.is_empty()).then_some(out)
}

// For the voices.

/// A piece for one voice.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Run {
    pub arabic: bool,
    pub text: String,
}
/// `None`: neither, like a number.
fn script(w: &str) -> Option<bool> {
    if w.chars().any(is_rtl) {
        Some(true)
    } else {
        w.chars().any(char::is_alphabetic).then_some(false)
    }
}
fn tally(text: &str) -> (usize, usize) {
    let all: Vec<bool> = text.split_whitespace().filter_map(script).collect();
    (all.iter().filter(|a| **a).count(), all.iter().filter(|a| !**a).count())
}
/// Whether an Arabic voice is at home in it: it begins like that, or there is hardly anything else in it.
pub fn in_arabic(text: &str) -> bool {
    let (ar, en) = tally(text);
    ar > 0 && (rtl(text) || ar >= 2 * en)
}
/// Cut where the language changes. In an Arabic sentence one or two English words stay where they are: a voice that changes
/// for each name is worse than a name with an accent. An English voice cannot read a single Arabic letter, so there every
/// Arabic word goes to the other one.
pub fn runs(text: &str) -> Vec<Run> {
    let home = in_arabic(text);
    let w: Vec<&str> = text.split_whitespace().collect();
    // What is neither belongs to what stands before it, and at the beginning to what comes.
    let mut now = w.iter().find_map(|w| script(w)).unwrap_or(false);
    let mut pieces: Vec<(bool, Vec<&str>)> = vec![];
    for w in w {
        now = script(w).unwrap_or(now);
        match pieces.last_mut() {
            Some(p) if p.0 == now => p.1.push(w),
            _ => pieces.push((now, vec![w])),
        }
    }
    let mut out: Vec<Run> = vec![];
    for (arabic, w) in pieces {
        let words = w.iter().filter(|w| script(w).is_some()).count();
        let arabic = arabic || home && words <= 2;
        match out.last_mut() {
            Some(r) if r.arabic == arabic => {
                r.text.push(' ');
                r.text.push_str(&w.join(" "));
            }
            _ => out.push(Run { arabic, text: w.join(" ") }),
        }
    }
    out
}
/// The same text, spelled so that the voices of Windows say it right: "I have read it" is said like "red". The voices of the
/// helper find that out by themselves, and must not get this.
pub fn spoken(text: &str) -> String {
    const BEFORE: &[&str] = &["have", "has", "had", "having", "i've", "you've", "we've", "they've", "is", "are", "was", "were", "be", "been", "being", "he's", "she's", "it's", "haven't", "hasn't", "hadn't", "wasn't", "weren't"];
    const BETWEEN: &[&str] = &["just", "already", "not", "never", "now", "all", "only", "also", "ever", "i", "you", "he", "she", "we", "they"];
    let mut out = String::with_capacity(text.len());
    let mut before: Vec<String> = vec![];
    for piece in text.split_inclusive(char::is_whitespace) {
        let word = piece.trim_matches(|c: char| !c.is_alphanumeric()).replace('’', "'").to_lowercase();
        let past = word == "read" && before.iter().rev().find(|w| !BETWEEN.contains(&w.as_str())).is_some_and(|w| BEFORE.contains(&w.as_str()));
        if past {
            out.push_str(&piece.replacen("read", "red", 1).replacen("Read", "Red", 1));
        } else {
            out.push_str(piece);
        }
        if !word.is_empty() {
            before.push(word);
        }
        // A new sentence begins from nothing.
        if piece.trim_end().ends_with(['.', '!', '?', ';', ':']) {
            before.clear();
        }
    }
    out
}
/// The one line for the helper (`ears/speak.py`). `rate` in percent, `pitch` in hertz, both as a change.
pub fn request(text: &str, voice: &str, rate: i32, pitch: i32) -> String {
    serde_json::json!({ "text": text, "voice": voice, "rate": format!("{:+}%", rate.clamp(-50, 50)), "pitch": format!("{:+}Hz", pitch.clamp(-50, 50)) }).to_string()
}

/// Words in front of a name that are not the name.
const TITLES: &[&str] = &["engineer", "eng", "eng.", "dr", "dr.", "mr", "mr.", "mrs", "mrs.", "ms", "ms.", "prof", "prof.", "الاستاذ", "الأستاذ", "المهندس", "الدكتور", "م.", "د.", "أ."];
/// What the greeting calls somebody: what the settings say for it, or else the first word of the name that is no title.
/// "Engineer Ada King" is called Ada.
pub fn called(call_me: &str, name: &str) -> String {
    let own = call_me.trim();
    if !own.is_empty() {
        return own.into();
    }
    name.split_whitespace().find(|w| !TITLES.contains(&w.to_lowercase().as_str())).unwrap_or("").into()
}
/// To somebody who has only said the name and waits. `name`: as `called` has it, or nothing.
pub fn greeting(name: &str) -> String {
    let name: String = name.split_whitespace().collect::<Vec<_>>().join(" ").chars().filter(|c| !c.is_control()).take(NAME).collect();
    let hey = if name.is_empty() { "Hey".into() } else { format!("Hey {name}") };
    format!("{hey}, how may I help you?")
}
/// The file in which a sentence lies ready. Another sentence, another voice or another pace is another file. `voices`: all
/// that decides how it sounds and is not in the two numbers.
pub fn kept(text: &str, voices: &[&str], rate: i32, pitch: i32) -> String {
    let all = format!("{}\n{}", request(text, "", rate, pitch), voices.join("\n"));
    let n = all.bytes().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ u64::from(b)).wrapping_mul(0x100_0000_01b3));
    format!("{KEPT}{n:016x}.wav")
}
/// How the names of these files begin. The one before goes when there is a new one.
pub const KEPT: &str = "greeting-";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_title_is_no_name() {
        for name in ["Ada", "Ada King", "Engineer Ada", "  eng. Ada King", "Dr Ada", "Dr. Ada", "Mr Ada", "MRS Ada", "Ms Ada", "Prof Ada", "Prof. Dr. Ada", "Eng Ada"] {
            assert_eq!(called("", name), "Ada", "{name}");
        }
        for name in ["الاستاذ سمير", "المهندس سمير", "الدكتور سمير", "م. سمير", "د. سمير", "أ. سمير علي"] {
            assert_eq!(called("  ", name), "سمير", "{name}");
        }
        // What is written for it counts as it stands, and a title alone is no name.
        assert_eq!((called(" Boss ", "Engineer Ada"), called("Dr Ada", "")), ("Boss".into(), "Dr Ada".into()));
        assert_eq!((called("", ""), called("", "Engineer"), called("", " \t ")), (String::new(), String::new(), String::new()));
        assert_eq!(greeting(&called("", "Engineer Ada")), "Hey Ada, how may I help you?");
        assert_eq!(greeting(&called("", "Engineer")), "Hey, how may I help you?");
    }
    #[test]
    fn who_only_calls_is_greeted() {
        assert_eq!(greeting("Ada"), "Hey Ada, how may I help you?");
        assert_eq!((greeting(""), greeting("  \n")), ("Hey, how may I help you?".into(), "Hey, how may I help you?".into()));
        assert_eq!(greeting(" Ada \t King"), "Hey Ada King, how may I help you?");
        assert!(greeting(&"x".repeat(500)).chars().count() < 100);
    }
    #[test]
    fn each_greeting_has_a_file_of_its_own() {
        let one = |t: &str, v: &str, r, p| kept(t, &["helper", v, ""], r, p);
        let first = one("Hey Ada, how may I help you?", "a", -8, -12);
        assert_eq!(first, one("Hey Ada, how may I help you?", "a", -8, -12));
        let others = [one("Hey Eva, how may I help you?", "a", -8, -12), one("Hey Ada, how may I help you?", "b", -8, -12), one("Hey Ada, how may I help you?", "a", -7, -12), one("Hey Ada, how may I help you?", "a", -8, 0)];
        assert!(others.iter().all(|o| *o != first));
        // Nothing of the name is in it, and nothing that a path could be made of.
        assert!(first.starts_with(KEPT) && first.len() == KEPT.len() + 20 && !first.contains(['/', '\\', ':']));
    }

    /// Saturday, 26 December 2026, 16:20.
    fn now() -> i64 {
        Date::new(2026, 12, 26).at(16 * 60 + 20)
    }
    /// `turn` 0 has no "sir" in it, 1 has one, 3 is "Very good, sir."
    fn say(turn: u32, arabic: bool, what: What) -> Option<String> {
        aloud(&Said { turn, arabic, now: now(), maker: Maker::Claude, what })
    }
    fn en(what: What) -> String {
        say(0, false, what).unwrap_or_default()
    }
    fn ar(what: What) -> String {
        say(0, true, what).unwrap_or_default()
    }
    fn at(d: Date, h: i64, m: i64) -> What {
        // `When::at` is somebody else's: a moment that is decided is worked out here.
        What::Reply(format!("{} | {}", moment(d.at(h * 60 + m), now(), false), moment(d.at(h * 60 + m), now(), true)))
    }

    #[test]
    fn it_is_quiet_unless_everything_is_right() {
        let yes = Quiet { on: true, by_voice: true, ..Quiet::default() };
        assert!(may(&yes));
        for no in [
            Quiet::default(),
            Quiet { on: false, ..yes },
            Quiet { by_voice: false, ..yes },
            Quiet { muted: true, ..yes },
            Quiet { locked: true, ..yes },
            Quiet { game: true, ..yes },
            Quiet { full_screen: true, ..yes },
            Quiet { call: true, ..yes },
            Quiet { listening: true, ..yes },
            Quiet { quiet_hours: true, ..yes },
        ] {
            assert!(!may(&no), "{no:?}");
        }
    }
    #[test]
    fn what_can_be_seen_or_heard_is_not_said() {
        for turn in 0..16 {
            for arabic in [false, true] {
                for w in [What::Shown, What::Failed(Fault::Stopped), What::Several(vec![]), What::Several(vec![What::Shown, What::Shown]), What::Reply(String::new()), What::Reply("🎉 ```\nlet x = 1;\n```".into())] {
                    assert_eq!(say(turn, arabic, w.clone()), None, "{w:?}");
                }
            }
        }
        assert_eq!(en(What::Several(vec![What::Shown, What::Timer(600)])), "Ten minutes.");
    }
    #[test]
    fn timers() {
        for (s, e, a) in [
            (600, "Ten minutes.", "عشر دقايق."),
            (60, "One minute.", "دقيقة."),
            (120, "Two minutes.", "دقيقتين."),
            (90, "A minute and a half.", "دقيقة ونص."),
            (30, "Half a minute.", "نص دقيقة."),
            (45, "Forty-five seconds.", "خمسة وأربعين ثانية."),
            (1500, "Twenty-five minutes.", "خمسة وعشرين دقيقة."),
            (1800, "Half an hour.", "نص ساعة."),
            (3600, "An hour.", "ساعة."),
            (5400, "An hour and a half.", "ساعة ونص."),
            (9000, "Two and a half hours.", "ساعتين ونص."),
            (4500, "One hour and fifteen minutes.", "ساعة وربع."),
            (10_800, "Three hours.", "تلات ساعات."),
            (39_600, "Eleven hours.", "حداشر ساعة."),
            (3725, "One hour, two minutes and five seconds.", "ساعة ودقيقتين وخمس ثواني."),
            (0, "Zero seconds.", "صفر ثانية."),
        ] {
            assert_eq!((en(What::Timer(s)), ar(What::Timer(s))), (e.into(), a.into()), "{s}");
        }
        assert_eq!((en(What::MoreTime(300)), ar(What::MoreTime(300))), ("Five minutes more.".into(), "كمان خمس دقايق.".into()));
    }
    #[test]
    fn reminders() {
        assert_eq!(en(What::Remind(When::In(600), false)), "I will remind you in ten minutes.");
        assert_eq!(ar(What::Remind(When::In(600), false)), "هفكرك كمان عشر دقايق.");
        assert_eq!(en(What::Remind(When::In(25_200), true)), "I will wake you in seven hours.");
        assert_eq!(ar(What::Remind(When::In(25_200), true)), "هصحيك كمان سبع ساعات.");
    }
    #[test]
    fn when_it_is() {
        let d = Date::new(2026, 12, 26);
        for (w, e, a) in [
            (at(d, 17, 0), "at five", "الساعة خمسة"),
            (at(d, 23, 30), "at half past eleven", "الساعة حداشر ونص"),
            (at(d.add(1), 1, 0), "at one", "الساعة واحدة"),
            (at(d.add(1), 17, 0), "tomorrow at five in the afternoon", "بكرة الساعة خمسة العصر"),
            (at(d.add(1), 7, 45), "tomorrow at quarter to eight in the morning", "بكرة الساعة تمانية إلا ربع الصبح"),
            (at(d.add(1), 12, 0), "tomorrow at noon", "بكرة الساعة اتناشر الضهر"),
            (at(d.add(2), 10, 0), "on Monday at ten in the morning", "يوم الاتنين الساعة عشرة الصبح"),
            (at(d.add(3), 5, 0), "on Tuesday at five in the morning", "يوم التلات الساعة خمسة الفجر"),
            (at(Date::new(2027, 1, 2), 20, 0), "on the second of January at eight in the evening", "يوم اتنين يناير الساعة تمانية بالليل"),
        ] {
            assert_eq!(w, What::Reply(format!("{e} | {a}")));
        }
    }
    #[test]
    fn what_nobody_can_see() {
        assert_eq!((en(What::Todo), ar(What::Todo)), ("It is on your list.".into(), "اتضافت للقايمة.".into()));
        assert_eq!((en(What::Keep), ar(What::Keep)), ("I shall remember that.".into(), "هفتكر ده.".into()));
        assert_eq!((en(What::Told), ar(What::Told)), ("I have passed it on.".into(), "الرسالة اتبعتت.".into()));
        assert_eq!(en(What::Several(vec![What::Shown, What::Timer(60), What::Todo])), "One minute. It is on your list.");
        assert_eq!(say(3, true, What::Several(vec![What::Timer(120), What::Keep])).unwrap(), "حاضر يا فندم. دقيقتين. هفتكر ده.");
    }
    #[test]
    fn the_butler() {
        let t = || What::Timer(600);
        assert_eq!(say(1, false, t()).unwrap(), "Ten minutes, sir.");
        assert_eq!(say(3, false, t()).unwrap(), "Very good, sir. Ten minutes.");
        assert_eq!(say(1, true, t()).unwrap(), "عشر دقايق يا فندم.");
        assert_eq!(say(3, true, t()).unwrap(), "حاضر يا فندم. عشر دقايق.");
        assert_eq!(say(3, false, What::Failed(Fault::Offline)).unwrap(), "I am afraid there is no internet.");
        assert_eq!(say(3, false, What::Failed(Fault::Slow)).unwrap(), "I am afraid Claude did not answer in time.");
        assert_eq!(say(3, false, What::Failed(Fault::Nobody)).unwrap(), "I am afraid I could not tell which chat that is, so nothing was sent.");
        assert_eq!(say(3, true, What::Failed(Fault::Offline)).unwrap(), "للأسف، مفيش نت.");
        assert_eq!(say(5, true, What::Failed(Fault::Windows)).unwrap(), "ويندوز معملهاش يا فندم.");
        // The same number always says the same, and most of the time there is no "sir".
        let with = (0..80).filter(|n| say(*n, false, t()).unwrap().contains("sir")).count();
        assert_eq!(with, 30);
        assert_eq!((0..80).filter(|n| say(*n, false, t()).unwrap().contains("Very good")).count(), 10);
        assert_eq!(say(1009, false, t()), say(1, false, t()));
    }
    #[test]
    fn it_says_who_helps() {
        let say = |turn, arabic, what| aloud(&Said { turn, arabic, now: now(), maker: Maker::Gemini, what }).unwrap();
        assert_eq!(say(3, false, What::Failed(Fault::Slow)), "I am afraid Gemini did not answer in time.");
        assert_eq!(say(0, true, What::Failed(Fault::SignedOut)), "جيميناي محتاج تسجيل دخول.");
        assert_eq!(say(0, false, What::Offer), "Press Enter and I will ask Gemini.");
        assert_eq!(say(3, true, What::Offer), "دوس إنتر وأنا أسأل جيميناي.");
        // What he was told stays as it is.
        assert_eq!(say(0, false, What::Reply("Claude is a name.".into())), "Claude is a name.");
    }
    #[test]
    fn never_two_sirs() {
        let job = |t: &str| What::Finished(t.into());
        assert_eq!(say(1, false, job("The report is ready, sir. It has two pages.")).unwrap(), "That is done, sir. The report is ready. It has two pages.");
        assert_eq!(en(What::Reply("Yes, sir. I am sure, sir.".into())), "Yes, sir. I am sure.");
        assert_eq!(ar(What::Reply("أيوه يا فندم، جاهز يا فندم.".into())), "أيوه يا فندم، جاهز.");
        assert_eq!(en(What::Reply("The desire of Siri is no sir.".into())), "The desire of Siri is no sir.");
        for turn in 0..8 {
            for (_, w) in every() {
                for arabic in [false, true] {
                    let t = say(turn, arabic, w.clone()).unwrap_or_default();
                    assert!(t.matches("sir").count() + t.matches("فندم").count() <= 1, "{t}");
                }
            }
        }
    }
    #[test]
    fn the_time() {
        let t = |h: i64, m: i64, arabic| aloud(&Said { turn: 0, arabic, now: Date::new(2026, 12, 26).at(h * 60 + m), maker: Maker::Claude, what: What::Answer(Fact::Time) }).unwrap();
        for (h, m, e, a) in [
            (16, 20, "Twenty past four.", "الساعة أربعة وتلت."),
            (16, 0, "Four o'clock.", "الساعة أربعة."),
            (13, 0, "One o'clock.", "الساعة واحدة."),
            (4, 15, "Quarter past four.", "الساعة أربعة وربع."),
            (14, 30, "Half past two.", "الساعة اتنين ونص."),
            (14, 45, "Quarter to three.", "الساعة تلاتة إلا ربع."),
            (9, 5, "Five past nine.", "الساعة تسعة وخمسة."),
            (9, 25, "Twenty-five past nine.", "الساعة تسعة ونص إلا خمسة."),
            (9, 35, "Twenty-five to ten.", "الساعة تسعة ونص وخمسة."),
            (12, 40, "Twenty to one.", "الساعة واحدة إلا تلت."),
            (23, 50, "Ten to twelve.", "الساعة اتناشر إلا عشرة."),
            (11, 55, "Five to twelve.", "الساعة اتناشر إلا خمسة."),
            (10, 12, "Twelve minutes past ten.", "الساعة عشرة واتناشر دقيقة."),
            (10, 1, "One minute past ten.", "الساعة عشرة ودقيقة."),
            (10, 57, "Three minutes to eleven.", "الساعة حداشر إلا تلات دقايق."),
            (0, 0, "Midnight.", "الساعة اتناشر بالليل."),
            (12, 0, "Twelve noon.", "الساعة اتناشر الضهر."),
            (0, 10, "Ten past twelve.", "الساعة اتناشر وعشرة."),
        ] {
            assert_eq!((t(h, m, false), t(h, m, true)), (e.into(), a.into()), "{h}:{m}");
        }
    }
    #[test]
    fn small_answers() {
        let d = Date::new(2026, 12, 26);
        for (f, e, a) in [
            (Fact::Date(d), "It is Saturday, the twenty-sixth of December.", "النهارده السبت، ستة وعشرين ديسمبر."),
            (Fact::Date(d.add(1)), "Tomorrow is Sunday, the twenty-seventh of December.", "بكرة الحد، سبعة وعشرين ديسمبر."),
            (Fact::Date(Date::new(2027, 1, 1)), "That is Friday, the first of January 2027.", "ده يوم الجمعة، واحد يناير ألفين وسبعة وعشرين."),
            (Fact::Battery { percent: 83, charging: false }, "It is 83 percent.", "تلاتة وتمانين في المية."),
            (Fact::Battery { percent: 100, charging: true }, "It is 100 percent, and charging.", "مية في المية، وبيشحن."),
            (Fact::Volume { percent: 30, muted: false }, "The volume is at 30 percent.", "الصوت على تلاتين في المية."),
            (Fact::Volume { percent: 30, muted: true }, "The sound is off.", "الصوت مقفول."),
            (Fact::Timer(None), "No timer is running.", "مفيش تايمر شغال."),
            (Fact::Timer(Some(250)), "Four minutes and ten seconds left.", "فاضل أربع دقايق وعشر ثواني."),
            (Fact::Timer(Some(1207)), "Twenty minutes left.", "فاضل تلت ساعة."),
            (Fact::Song(None), "Nothing is playing.", "مفيش حاجة شغالة."),
            (Fact::Song(Some(("Walking Home in the Rain".into(), "The Paper Boats".into()))), "That is Walking Home in the Rain, by The Paper Boats.", "دي Walking Home in the Rain, by The Paper Boats."),
            (Fact::Song(Some(("بحر وسما".into(), "فرقة المركب".into()))), "That is بحر وسما, by فرقة المركب.", "دي بحر وسما، غنا فرقة المركب."),
            (Fact::Song(Some(("Sunrise".into(), String::new()))), "That is Sunrise.", "دي Sunrise."),
            (Fact::Net(None), "There is no connection.", "مفيش نت."),
            (Fact::Net(Some("Blue_House".into())), "You are on Blue House.", "النت شغال، على Blue House."),
            (Fact::Net(Some(String::new())), "You are online.", "النت شغال."),
            (Fact::Sum(96.0), "It is 96.", "ستة وتسعين."),
            (Fact::Sum(-3.0), "It is minus 3.", "ناقص تلاتة."),
            (Fact::Sum(12.5), "It is 12.5.", "اتناشر ونص."),
            (Fact::Sum(1.0 / 3.0), "It is about 0.333.", "حوالي صفر فاصلة تلتمية وتلاتة وتلاتين."),
            (Fact::Sum(1e15), "The result is on the screen.", "الناتج على الشاشة."),
            (Fact::Sum(0.000001), "The result is on the screen.", "الناتج على الشاشة."),
        ] {
            assert_eq!((en(What::Answer(f.clone())), ar(What::Answer(f.clone()))), (e.into(), a.into()), "{f:?}");
        }
    }
    #[test]
    fn the_weather() {
        let d = Date::new(2026, 12, 26);
        let w = |date, temp, low, high, sky| What::Answer(Fact::Weather { date, temp, low, high, sky });
        for (w, e, a) in [
            (w(d, Some(19), 12, 21, Sky::Clear), "It is 19 degrees, and clear.", "تسعتاشر درجة، والجو صافي."),
            (w(d, Some(5), 2, 8, Sky::Rain), "It is 5 degrees, with rain.", "خمس درجات، وفيه مطر."),
            (w(d, Some(-1), -4, 2, Sky::Snow), "It is minus 1 degree, with snow.", "ناقص درجة واحدة، وفيه تلج."),
            (w(d.add(1), Some(19), 14, 22, Sky::Clear), "Tomorrow, 14 to 22 degrees, with a clear sky.", "بكرة من أربعتاشر لاتنين وعشرين درجة، والجو صافي."),
            (w(d.add(2), None, 3, 10, Sky::Cloudy), "On Monday, 3 to 10 degrees, under clouds.", "يوم الاتنين من تلاتة لعشر درجات، والجو مغيم."),
            (w(d, None, 20, 20, Sky::Partly), "Today, 20 degrees, with some clouds.", "النهارده عشرين درجة، وفيه شوية سحاب."),
        ] {
            assert_eq!((en(w.clone()), ar(w)), (e.into(), a.into()));
        }
    }
    #[test]
    fn what_there_is_to_do() {
        let d = Date::new(2026, 12, 26);
        let w = |date, items: &[(&str, Option<i64>)]| What::Answer(Fact::Agenda { date, items: items.iter().map(|(t, m)| (t.to_string(), *m)).collect() });
        assert_eq!(en(w(d, &[])), "Nothing today.");
        assert_eq!(ar(w(d.add(1), &[])), "مفيش حاجة بكرة.");
        assert_eq!(en(w(d.add(2), &[("Dentist", Some(17 * 60))])), "One thing on Monday: Dentist, at five.");
        assert_eq!(ar(w(d, &[("دكتور السنان", Some(17 * 60)), ("أجيب العيش", None)])), "حاجتين النهارده: دكتور السنان، الساعة خمسة، أجيب العيش.");
        let many = [("One", None), ("Two", None), ("Three", None), ("Four", None), ("Five", None)];
        assert_eq!(en(w(d, &many)), "Five things today: One; Two; Three; and two more.");
        assert_eq!(ar(w(d, &many)), "خمس حاجات النهارده: One، Two، Three، وكمان حاجتين.");
        // However long the names are.
        let long = "word ".repeat(90);
        for n in 1..6 {
            for arabic in [false, true] {
                let items = vec![(long.clone(), Some(1405)); n];
                let t = say(1, arabic, What::Answer(Fact::Agenda { date: d.add(9), items })).unwrap();
                assert!(t.chars().count() <= LONGEST && t.contains("word word"), "{t}");
            }
        }
        for arabic in [false, true] {
            let t = say(1, arabic, What::Answer(Fact::Song(Some((long.clone(), long.clone()))))).unwrap();
            assert!(t.chars().count() <= LONGEST, "{t}");
        }
    }
    #[test]
    fn a_long_job() {
        let job = |t: &str| What::Finished(t.into());
        assert_eq!(en(job("I have read all three files. The second one is newer. There is more to say about it.")), "Done. I have read all three files. The second one is newer.");
        assert_eq!(ar(job("السعر زاد ١٠٪ عن الشهر اللي فات. الباقي زي ما هو. فيه تفاصيل كتير.")), "خلصت. السعر زاد عشرة في المية عن الشهر اللي فات. الباقي زي ما هو.");
        assert_eq!(en(job("## Result\n\n- **Prices** are up 5%.\n- Costs are the same.")), "Done. Result. Prices are up 5 percent.");
        assert_eq!(en(job("")), "Done.");
        assert_eq!(ar(job("")), "خلصت.");
        // The end of a sentence, or none of it.
        let long = format!("{}.", "word ".repeat(80).trim());
        assert_eq!(en(job(&long)), "Done. The answer is on the screen.");
        assert_eq!(ar(job(&format!("{}.", "كلمة ".repeat(80).trim()))), "خلصت. الرد على الشاشة.");
        assert_eq!(en(job(&format!("It is ready. {long}"))), "Done. It is ready.");
        for n in 1..60 {
            for turn in 0..8 {
                for t in [format!("{}. And {}.", "word ".repeat(n).trim(), "more ".repeat(n).trim()), format!("{}. و{}.", "كلمة ".repeat(n).trim(), "كمان ".repeat(n).trim())] {
                    let said = say(turn, n % 2 == 0, job(&t)).unwrap();
                    assert!(said.chars().count() <= LONGEST && said.ends_with('.'), "{said}");
                }
            }
        }
    }
    #[test]
    fn what_did_not_work() {
        assert_eq!((en(What::Unclear), ar(What::Unclear)), ("I did not get that.".into(), "مفهمتش، ممكن تاني؟".into()));
        assert_eq!((en(What::Waits), ar(What::Waits)), ("It is on the screen.".into(), "على الشاشة.".into()));
        assert_eq!((en(What::Failed(Fault::NotFound)), ar(What::Failed(Fault::NotFound))), ("I could not find that.".into(), "مفيش حاجة بالاسم ده.".into()));
        assert_eq!(say(3, false, What::Failed(Fault::Called)).unwrap(), "I am afraid that chat has another name, so nothing was sent.");
        for f in [Fault::Missing, Fault::SignedOut, Fault::Offline, Fault::Limit, Fault::Slow, Fault::Nonsense, Fault::Memory, Fault::Nobody, Fault::Changed, Fault::Elsewhere, Fault::Called, Fault::NotFound, Fault::Refused, Fault::Windows, Fault::Other] {
            for (arabic, turn) in [(false, 0), (true, 0), (false, 3), (true, 3)] {
                let t = say(turn, arabic, What::Failed(f)).unwrap();
                assert!(sentences(&t).len() == 1 && t.chars().count() < 80 && t.ends_with('.'), "{t}");
            }
        }
    }
    /// One of everything that has words of our own.
    fn every() -> Vec<(&'static str, What)> {
        let d = Date::new(2026, 12, 27);
        let mut v: Vec<(&str, What)> = vec![("timer", What::Timer(5025)), ("more", What::MoreTime(61)), ("remind", What::Remind(When::In(7), false)), ("wake", What::Remind(When::In(70_000), true)), ("todo", What::Todo), ("keep", What::Keep), ("told", What::Told), ("unclear", What::Unclear), ("waits", What::Waits), ("offer", What::Offer), ("done", What::Finished(String::new()))];
        for f in [Fault::Missing, Fault::SignedOut, Fault::Offline, Fault::Limit, Fault::Slow, Fault::Nonsense, Fault::Memory, Fault::Nobody, Fault::Changed, Fault::Elsewhere, Fault::Called, Fault::NotFound, Fault::Refused, Fault::Windows, Fault::Other] {
            v.push(("fault", What::Failed(f)));
        }
        for f in [
            Fact::Time,
            Fact::Date(d),
            Fact::Date(d.add(900)),
            Fact::Battery { percent: 7, charging: true },
            Fact::Weather { date: d, temp: None, low: -2, high: 11, sky: Sky::Storm },
            Fact::Weather { date: d.add(-1), temp: Some(33), low: 20, high: 35, sky: Sky::Fog },
            Fact::Volume { percent: 55, muted: false },
            Fact::Timer(Some(61)),
            Fact::Timer(None),
            Fact::Song(None),
            Fact::Net(None),
            Fact::Agenda { date: d, items: vec![] },
            Fact::Sum(1234.56),
        ] {
            v.push(("fact", What::Answer(f)));
        }
        v
    }
    #[test]
    fn our_own_arabic_has_neither_digits_nor_latin_letters() {
        for (n, w) in every() {
            for turn in 0..8 {
                let t = say(turn, true, w.clone()).unwrap();
                assert!(!t.chars().any(|c| c.is_ascii_alphanumeric() || ('٠'..='٩').contains(&c)), "{n}: {t}");
                // Nothing that is only said to a woman.
                assert!(!t.split_whitespace().any(|w| ["انتي", "إنتي", "عايزة", "شوفي", "استني", "قولي"].contains(&w)), "{t}");
                assert_eq!(runs(&t).len(), 1, "{t}");
                let e = say(turn, false, w.clone()).unwrap();
                assert!(!e.chars().any(is_rtl) && e.starts_with(|c: char| c.is_uppercase()), "{n}: {e}");
            }
        }
    }
    #[test]
    fn numbers_in_arabic() {
        for (n, t) in [
            (0, "صفر"), (1, "واحد"), (2, "اتنين"), (10, "عشرة"), (11, "حداشر"), (19, "تسعتاشر"), (20, "عشرين"), (21, "واحد وعشرين"), (99, "تسعة وتسعين"), (100, "مية"), (105, "مية وخمسة"), (120, "مية وعشرين"), (200, "ميتين"), (342, "تلتمية واتنين وأربعين"), //
            (1000, "ألف"), (1001, "ألف وواحد"), (2000, "ألفين"), (2026, "ألفين وستة وعشرين"), (5000, "خمس تلاف"), (4200, "أربع تلاف وميتين"), (15_000, "خمستاشر ألف"), (250_000, "ميتين وخمسين ألف"), (1_000_000, "مليون"), (3_500_000, "تلاتة مليون وخمسمية ألف"), //
            (2_000_000_000, "اتنين مليار"),
        ] {
            assert_eq!(arabic(n), t, "{n}");
        }
        for (n, t) in [(1, "دقيقة"), (2, "دقيقتين"), (3, "تلات دقايق"), (10, "عشر دقايق"), (11, "حداشر دقيقة"), (100, "مية دقيقة"), (105, "مية وخمس دقايق"), (125, "مية وخمسة وعشرين دقيقة")] {
            assert_eq!(counted(n, "دقيقة", "دقيقتين", "دقايق", "دقيقة"), t);
        }
    }
    #[test]
    fn numbers_in_a_text() {
        for (t, e) in [
            ("It is 83% full.", "It is 83 percent full."),
            ("Up 12.5%, down 3%.", "Up 12.5 percent, down 3 percent."),
            ("The meeting is at 16:20.", "The meeting is at twenty past four in the afternoon."),
            ("Call at 4:20 PM, not at 9:00 a.m.", "Call at twenty past four in the afternoon, not at nine in the morning."),
            ("From 16:00-17:30 he is out.", "From four to half past five in the afternoon he is out."),
            ("It opens at 9:30.", "It opens at half past nine."),
            ("Come at 5pm.", "Come at five in the afternoon."),
            ("It is 22°C now, -3° at night.", "It is 22 degrees now, minus 3 degrees at night."),
            ("Due on 2026-12-26.", "Due on the twenty-sixth of December 2026."),
            ("Due on the 1/2/2027.", "Due on the first of February 2027."),
            ("About 10-20 people came.", "About 10 to 20 people came."),
            ("It costs 4,200 EGP.", "It costs 4,200 pounds."),
            ("It costs EGP 4,200 a month.", "It costs 4,200 pounds a month."),
            ("About $5 million, or 1 USD each.", "About 5 million dollars, or 1 dollar each."),
            ("A budget of 10K EGP.", "A budget of 10 thousand pounds."),
            ("Version 5.2.5 has 1,200 lines.", "Version 5.2.5 has 1,200 lines."),
            ("The match ended 3-1.", "The match ended 3-1."),
            ("It is open 24/7 on the 1st.", "It is open 24/7 on the 1st."),
            ("We are #3 with ~40 orders.", "We are number 3 with about 40 orders."),
            ("50 % of them", "50 percent of them."),
        ] {
            assert_eq!(plain(t), e);
        }
    }
    #[test]
    fn numbers_in_an_arabic_text() {
        for (t, e) in [
            ("البطارية 83%.", "البطارية تلاتة وتمانين في المية."),
            ("البطارية ٨٣٪.", "البطارية تلاتة وتمانين في المية."),
            ("الميعاد الساعة 5.", "الميعاد الساعة خمسة."),
            ("الميعاد الساعة 1.", "الميعاد الساعة واحدة."),
            ("الميعاد الساعة ٥:٣٠ العصر.", "الميعاد الساعة خمسة ونص العصر."),
            ("الميعاد الساعة 16:20.", "الميعاد الساعة أربعة وتلت العصر."),
            ("الميعاد الساعة 9 ص.", "الميعاد الساعة تسعة الصبح."),
            ("فاضل 5 دقايق و20 ثانية.", "فاضل خمس دقايق وعشرين ثانية."),
            ("السعر 4,200 جنيه.", "السعر أربع تلاف وميتين جنيه."),
            ("السعر ٤٬٢٠٠ ج.م.", "السعر أربع تلاف وميتين جنيه."),
            ("السعر EGP 500 في الشهر.", "السعر خمسمية جنيه في الشهر."),
            ("صرفنا 5 آلاف جنيه.", "صرفنا خمس تلاف جنيه."),
            ("المتابعين 12K دلوقتي.", "المتابعين اتناشر ألف دلوقتي."),
            ("الحرارة 22° والرطوبة ٤٠٪.", "الحرارة اتنين وعشرين درجة والرطوبة أربعين في المية."),
            ("الحرارة -3° بالليل.", "الحرارة ناقص تلات درجات بالليل."),
            ("من 10-20 طلب في اليوم.", "من عشرة لعشرين طلب في اليوم."),
            ("التسليم 26/12/2026.", "التسليم ستة وعشرين ديسمبر ألفين وستة وعشرين."),
            ("النسخة 5.2.5 نزلت.", "النسخة خمسة نقطة اتنين نقطة خمسة نزلت."),
            ("الوزن 3.5 كيلو.", "الوزن تلاتة ونص كيلو."),
            ("النتيجة 3/4.", "النتيجة تلاتة على أربعة."),
            ("الماتش خلص 3-1.", "الماتش خلص تلاتة واحد."),
            ("عنده 5دقايق بس.", "عنده خمس دقايق بس."),
            ("الخصم وصل ل50%.", "الخصم وصل لخمسين في المية."),
            ("فيه 7 رسايل جديدة.", "فيه سبع رسايل جديدة."),
        ] {
            assert_eq!(plain(t), e);
        }
    }
    #[test]
    fn links_paths_codes_and_pictures_are_not_read() {
        for (t, e) in [
            ("See https://example.com/a/b?c=1 for more.", "See a link for more."),
            ("See [the page](https://example.com/x) for more.", "See the page for more."),
            ("It is on example.com/page, too.", "It is on a link, too."),
            ("![a chart](chart.png) Here it is.", "Here it is."),
            (r"I saved it in C:\Users\Somebody\My Files\report.docx. It is short.", "I saved it. It is short."),
            (r"The report is in D:\Work\a.txt.", "The report is there."),
            ("Look at /home/somebody/x.txt and src/main.rs now.", "Look and now."),
            ("Run `make test` and then `x = f(y)`.", "Run make test and then."),
            ("```rust\nfn main() {}\n```\nThat is all.", "That is all."),
            ("Here it is: ```\nlet x = 1;\n``` and\nThat is all.", "Here it is: That is all."),
            ("[🎉 `one`](https://example.com) is ready.", "one is ready."),
            ("**Done:** the _new_ file is ~~old~~ ready 🎉🎉", "Done: the new file is ready."),
            ("Your code is 482913. Do not share it.", "Your code is. Do not share it."),
            ("Commit c702c8e is in, x7Kp9Qz2 is not.", "Commit is in, is not."),
            ("Call 0100 123 4567 now, or 01001234567.", "Call a number now, or a number."),
            ("Pay with 1234 5678 9012 3456 now.", "Pay with a number now."),
            ("Write to somebody@example.com today.", "Write to an e-mail address today."),
            ("| a | b |\n|---|---|\n| 1 | 2 |\nTwo rows.", "Two rows."),
            ("# Title\n\n1. First thing\n2. Second thing\n\n---\n> And a quote", "Title. First thing. Second thing. And a quote."),
            ("- [x] Milk\n- [ ] Bread & butter", "Milk. Bread and butter."),
            ("A → B ✅", "A, B."),
            ("My iPhone15 and Windows11 are fine, 2 * 3 too.", "My iPhone15 and Windows11 are fine, 2 * 3 too."),
            ("<b>Bold</b> and <https://example.com>", "Bold and a link."),
            ("", ""),
            ("👍", ""),
        ] {
            assert_eq!(plain(t), e, "{t}");
        }
    }
    #[test]
    fn nor_in_arabic() {
        for (t, e) in [
            ("التفاصيل هنا: https://example.com/a", "التفاصيل هنا: لينك."),
            ("شوف [الصفحة](https://example.com/x) دي.", "شوف الصفحة دي."),
            (r"حفظته في C:\Users\Somebody\report.docx. خلاص.", "حفظته. خلاص."),
            ("**تمام** ✅ كله جاهز", "تمام كله جاهز."),
            ("كود التحقق 482913 متقولوش لحد.", "كود التحقق متقولوش لحد."),
            ("كلم ٠١٠٠١٢٣٤٥٦٧ دلوقتي.", "كلم رقم دلوقتي."),
            ("- الأول\n- التاني\n- التالت؟", "الأول. التاني. التالت؟"),
            ("ابعت على somebody@example.com النهارده.", "ابعت على عنوان إيميل النهارده."),
            ("القهوة & الشاي.", "القهوة و الشاي."),
        ] {
            assert_eq!(plain(t), e, "{t}");
        }
    }
    #[test]
    fn whole_sentences() {
        assert_eq!(sentences("One. Two! Three? Four"), ["One.", "Two!", "Three?", "Four"]);
        assert_eq!(sentences("It is 3.5 now. Mr. Example said e.g. this. (Really.) Yes"), ["It is 3.5 now.", "Mr. Example said e.g. this.", "(Really.)", "Yes"]);
        assert_eq!(sentences("No. That is wrong."), ["No.", "That is wrong."]);
        assert_eq!(sentences("تمام. جاهز؟ أيوه"), ["تمام.", "جاهز؟", "أيوه"]);
        assert_eq!(begin("One. Two. Three.", 2, 100).as_deref(), Some("One. Two."));
        assert_eq!(begin("One. Two. Three.", 9, 9).as_deref(), Some("One. Two."));
        assert_eq!(begin("One. Two.", 2, 3), None);
    }
    #[test]
    fn a_voice_for_each_language() {
        let r = |t: &str| runs(t).into_iter().map(|r| (r.arabic, r.text)).collect::<Vec<_>>();
        let of = |v: &[(bool, &str)]| v.iter().map(|(a, t)| (*a, t.to_string())).collect::<Vec<_>>();
        for (t, v) in [
            ("Twenty past four.", &[(false, "Twenty past four.")][..]),
            ("الساعة أربعة وتلت.", &[(true, "الساعة أربعة وتلت.")]),
            // One or two English words stay with the Arabic voice.
            ("فتحت Google Chrome دلوقتي.", &[(true, "فتحت Google Chrome دلوقتي.")]),
            ("عندك 3 emails من Sam.", &[(true, "عندك 3 emails من Sam.")]),
            // A longer name does not.
            ("دي Walking Home in the Rain, by The Paper Boats.", &[(true, "دي"), (false, "Walking Home in the Rain, by The Paper Boats.")]),
            ("شغال دلوقتي Walking Home in the Rain على Spotify.", &[(true, "شغال دلوقتي"), (false, "Walking Home in the Rain"), (true, "على Spotify.")]),
            // The English voice cannot read Arabic at all.
            ("Your meeting with سلام is at five.", &[(false, "Your meeting with"), (true, "سلام"), (false, "is at five.")]),
            ("That is بحر وسما, by فرقة المركب.", &[(false, "That is"), (true, "بحر وسما,"), (false, "by"), (true, "فرقة المركب.")]),
            // It begins with a name, and is Arabic all the same.
            ("WhatsApp مفتوح دلوقتي.", &[(true, "WhatsApp مفتوح دلوقتي.")]),
            ("«Halo» 12 شغال يا فندم.", &[(true, "«Halo» 12 شغال يا فندم.")]),
            ("12 - 34", &[(false, "12 - 34")]),
            ("... 5 دقايق", &[(true, "... 5 دقايق")]),
            ("", &[]),
            ("  ", &[]),
        ] {
            assert_eq!(r(t), of(v), "{t}");
        }
    }
    #[test]
    fn read_as_it_is_said() {
        for (t, e) in [
            ("I have read all three files.", "I have red all three files."),
            ("Have you read it?", "Have you red it?"),
            ("It has not been read yet.", "It has not been red yet."),
            ("I've already read it, sir.", "I've already red it, sir."),
            ("I’ve just read it.", "I’ve just red it."),
            ("The message was read.", "The message was red."),
            ("Read it to me.", "Read it to me."),
            ("You have to read it.", "You have to read it."),
            ("I will read it.", "I will read it."),
            ("That is all you have. Read the next one.", "That is all you have. Read the next one."),
            ("He is ready to spread bread.", "He is ready to spread bread."),
            ("قريت كل الملفات.", "قريت كل الملفات."),
            ("", ""),
        ] {
            assert_eq!(spoken(t), e);
        }
    }
    #[test]
    fn the_line_for_the_helper() {
        assert_eq!(request("Twenty past \"four\".\nسلام", "en-GB-RyanNeural", -8, -12), "{\"text\":\"Twenty past \\\"four\\\".\\nسلام\",\"voice\":\"en-GB-RyanNeural\",\"rate\":\"-8%\",\"pitch\":\"-12Hz\"}");
        assert_eq!(request("a", "v", 0, 500), r#"{"text":"a","voice":"v","rate":"+0%","pitch":"+50Hz"}"#);
    }
    /// What is read here was written by others. Nothing of it may stop the bar.
    #[test]
    fn nothing_can_break_it() {
        let seeds = [
            r"See [a](https://x.y/z) in C:\Users\A B\c.txt, 16:20-17:30, 5pm, -3°C, EGP 4,200, $5 million, 2026-12-26, **b** `c` <b>d</b> ~~e~~ 0100 123 4567.",
            "الساعة ٥:٣٠ ص، ل50%، 5دقايق و20 ثانية، ٤٬٢٠٠ ج.م، 26/12/2026، 3/4، 5.2.5، «Walking Home in the Rain» يا فندم.",
            "```\nx\n``` | a | 1. b\n# c\n> - [x] d 12345678901234567890 999999999999 1.2.3.4 1-2-3 ٪ ° $ - + ~ #",
        ];
        let bits = ["€", "ي", "😀", "\u{0}", "\u{301}", "-", "9999999999999999999", "\"", ":", ";", ",", "\n", " ", "0", "[", "](", "`", "%", ".", "ـ", "/", "\\", "<", "٣", "@"];
        let mut n: u64 = 0x9E37_79B9_7F4A_7C15;
        let mut roll = |most: usize| {
            n ^= n << 13;
            n ^= n >> 7;
            n ^= n << 17;
            (n % most.max(1) as u64) as usize
        };
        for s in seeds {
            for _ in 0..3000 {
                let mut c: Vec<char> = s.chars().collect();
                for _ in 0..1 + roll(5) {
                    let at = roll(c.len() + 1);
                    let to = (at + roll(9)).min(c.len());
                    match roll(3) {
                        0 => c.truncate(at),
                        1 => drop(c.drain(at..to)),
                        _ => drop(c.splice(at..at, bits[roll(bits.len())].chars())),
                    }
                }
                let t: String = c.into_iter().collect();
                let said = plain(&t);
                assert!(!said.contains(['\n', '\\', '`']), "{t:?} -> {said:?}");
                for r in runs(&said) {
                    assert!(!r.text.is_empty());
                    spoken(&r.text);
                }
                for w in [What::Finished(t.clone()), What::Reply(t.clone())] {
                    assert!(say(roll(8) as u32, roll(2) == 0, w).is_none_or(|x| x.chars().count() <= LONGEST), "{t:?}");
                }
            }
        }
    }
}
