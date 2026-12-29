//! What is to be done when somebody asks for more than opening something: "open Spotify and play Through the Wire by Kanye
//! West", "set a timer for ten minutes". Nothing in here does anything, and there is nothing among it that deletes, sends
//! or buys. What switches something off is only shown until he has said yes (`brain::needs_yes`).
//!
//! A sentence goes through it once. `read` takes it apart where one order ends and the next begins, and `one` reads each
//! part: first whether all of it stands in the table `WHOLE`, then one small function for each kind of order. Every one of
//! them has to understand all the words it is given.

use crate::place::{Area, Move, Side};
use crate::when::{self, Day, When};
use crate::who;
use std::collections::HashSet;
use std::sync::LazyLock;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum On {
    Spotify,
    YouTube,
    Google,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Radio {
    Wifi,
    Bluetooth,
}
#[derive(Clone, Debug, PartialEq)]
pub enum Deed {
    /// A name, exactly as it was said. Finding what it belongs to is done elsewhere.
    Open(String),
    /// A song, or whatever is to be played, as it was said: "Stand by Me by Ben E. King".
    Play(String, On),
    Search(String, On),
    Pause,
    Resume,
    /// Go on with the music, and in Spotify: "open Spotify and play music".
    ResumeSpotify,
    Next,
    Previous,
    /// Hundredths.
    Volume(u8),
    /// By so many hundredths.
    Louder(i32),
    Mute(bool),
    /// Seconds.
    Timer(i64),
    /// From the beginning.
    Replay,
    /// Hundredths, 10..=100. A black screen cannot be read, so there is no less.
    Bright(u8),
    Brighter(i32),
    On(Radio),
    /// Waits for his yes.
    Off(Radio),
    /// Ask one program to close, as its cross would. It is never ended by force. The name is what was said.
    Close(String),
    Lock,
    /// These three wait for his yes.
    Sleep,
    Restart,
    ShutDown,
    /// Seconds.
    MoreTime(i64),
    TimerStop,
    /// Pause it, or let it go on.
    TimerPause(bool),
    /// What, and when. An empty text is allowed.
    Remind(String, When),
    Todo(String, Day),
    Shot(Area),
    /// "Never mind": the panel goes, nothing else.
    Nothing,
    /// The names in it are what was said.
    Window(Move),
    /// "What do you know about me": opens the memory file.
    Memory,
}

/// As it is compared: small letters, no harakat, no apostrophes, and one letter where people write several: ا for أ إ آ,
/// ه for ة, ي for ى. The lists in here are compared in the same way, so they may be written as people write.
fn plain(c: char) -> Option<char> {
    // Nearly every letter that is looked at, and there are many thousands for a sentence.
    if c.is_ascii() {
        return (c != '\'').then_some(c.to_ascii_lowercase());
    }
    Some(match c {
        '\u{64b}'..='\u{652}' | '\u{640}' | 'ء' | '’' | '‘' => return None,
        'أ' | 'إ' | 'آ' => 'ا',
        'ى' | 'ئ' => 'ي',
        'ؤ' => 'و',
        'ة' => 'ه',
        '٠'..='٩' => char::from(b'0' + (c as u32 - '٠' as u32) as u8),
        '٪' => '%',
        'ا'..='ي' => c,
        c => c.to_lowercase().next().unwrap_or(c),
    })
}
fn folded(s: &str) -> impl Iterator<Item = char> + '_ {
    s.chars().filter_map(plain)
}
pub(crate) fn low(s: &str) -> String {
    folded(s).collect()
}
pub(crate) fn same(a: &str, b: &str) -> bool {
    folded(a).eq(folded(b))
}

/// The words, without what stands around them. "wire." is "wire", "AC/DC" stays. An article that stands alone is left out:
/// that is how an English name is written down behind an Arabic one, «على الـ YouTube».
pub(crate) fn words(text: &str) -> Vec<&str> {
    let edge = |c: char| !c.is_alphanumeric() && !"%$&+#'".contains(c);
    text.split_whitespace().map(|w| w.trim_matches(edge)).filter(|w| !w.is_empty() && !same(w, "ال")).collect()
}
/// How many words at the beginning are this phrase.
fn fits(w: &[&str], phrase: &str) -> Option<usize> {
    let mut n = 0;
    for p in phrase.split_whitespace() {
        w.get(n).filter(|w| same(p, w))?;
        n += 1;
    }
    Some(n)
}
/// Whether this letter of a phrase cannot be that one of a word. Nearly every phrase is out of the question after one look,
/// and there are thousands of looks in every sentence.
fn other(phrase: Option<char>, word: Option<char>) -> bool {
    phrase.and_then(plain).is_some_and(|c| Some(c) != word)
}
/// How many words at the beginning are one of these. The longest counts.
pub(crate) fn begins(w: &[&str], list: &[&str]) -> usize {
    let first = w.first().and_then(|w| folded(w).next());
    list.iter().filter(|p| !other(p.chars().next(), first)).filter_map(|p| fits(w, p)).max().unwrap_or(0)
}
pub(crate) fn ends(w: &[&str], list: &[&str]) -> usize {
    let at_end = |p: &&str| {
        let n = p.split_whitespace().count();
        (n <= w.len()).then(|| fits(&w[w.len() - n..], p)).flatten()
    };
    let last = w.last().and_then(|w| folded(w).last());
    list.iter().filter(|p| !other(p.chars().next_back(), last)).filter_map(at_end).max().unwrap_or(0)
}
pub(crate) fn all_of(w: &[&str], list: &[&str]) -> bool {
    begins(w, list) == w.len()
}
/// What the words at the beginning say, by a table, and how many they are. The longest counts.
pub(crate) fn longest<T: Clone>(w: &[&str], table: &[(T, &[&str])]) -> Option<(T, usize)> {
    let mut best: Option<(&T, usize)> = None;
    for (t, list) in table {
        let n = begins(w, list);
        if n > best.map_or(0, |b| b.1) {
            best = Some((t, n));
        }
    }
    best.map(|(t, n)| (t.clone(), n))
}

const POLITE: &[&str] = &[
    "please", "pls", "plz", "hey", "hey siri", "hey jarvis", "jarvis", "hi", "ok", "okay", "yo", "bro", "now", "thanks", "thank you", "for me", "just", //
    "can you", "can u", "could you", "would you", "will you", "i want you to", "i need you to", "i want to", "i want", "i wanna", "i need to", "i'd like to", "i would like to", "lets", "go ahead and", //
    "لو سمحت", "من فضلك", "بعد اذنك", "بليز", "معلش", "ممكن", "يلا", "انا", "عايزك", "عاوزك", "عايز", "عاوز", "عايزه", "عاوزه", "دلوقتي", "شكرا",
];
/// These say nothing in front of an order. At its end they may.
const WELL: &[&str] = &["um", "umm", "uh", "so", "well", "alright", "طب", "طيب", "ياريت", "يا ريت", "بقولك", "بقولك ايه"];
/// These say nothing at the end of an order: "skip this song real quick".
const TAIL: &[&str] = &["real quick", "quickly", "quick", "for a sec", "for a second", "for a bit", "again", "too", "as well", "بسرعه", "شويه", "كمان", "تاني", "بقي", "كده"];
/// "End" is what "and" sounds like. It parts nothing unless an order stands in front of it and another one behind it.
const AND: &[&str] = &["and then", "and also", "and", "end", "then", "after that", "also", "&", "وبعدين", "بعدين", "ثم", "و", "وكمان"];
/// Behind one of these stands what is to be done next, and hardly ever the rest of a title.
const THEN: &[&str] = &["and then", "then", "after that", "وبعدين", "بعدين", "ثم"];
/// Behind a thing to be played almost any word may belong to its title. These do not.
const AFTER_A_TITLE: &[&str] = &["please", "pls", "plz", "لو سمحت", "من فضلك"];

/// The panel goes away. Only as the whole sentence.
const NOTHING: &[&str] = &[
    "never mind", "nevermind", "never mind that", "forget it", "forget about it", "cancel", "cancel that", "leave it", "no thanks", "no thank you", //
    "خلاص", "سيبك", "سيبك منه", "مش مهم", "ولا حاجه", "الغي", "بلاش", "كنسل", "انسي", "مش عايز", "مش عاوز", "لا خلاص", "خلاص كده", "لا شكرا",
];
/// Whole orders, word for word.
const WHOLE: &[(Deed, &[&str])] = &[
    (Deed::Mute(true), &["mute", "mute it", "mute the sound", "mute the volume", "mute the laptop", "mute the computer", "silence", "turn the sound off", "turn off the sound", "turn the volume off", "turn off the volume", "sound off"]),
    (Deed::Mute(true), &["اقفل الصوت", "اقفلي الصوت", "اكتم الصوت", "اكتم", "كتم الصوت", "تقفل الصوت", "تكتم الصوت", "قفل الصوت", "اطفي الصوت", "طفي الصوت"]),
    (Deed::Mute(false), &["unmute", "unmute it", "unmute the sound", "sound on", "turn the sound on", "turn on the sound", "turn the sound back on", "turn the volume back on"]),
    (Deed::Mute(false), &["افتح الصوت", "افتحي الصوت", "رجع الصوت", "شغل الصوت", "ترجع الصوت", "تفتح الصوت"]),
    (Deed::Replay, &["replay", "replay it", "replay that", "replay this", "replay the song", "replay this song", "play it again", "play that again", "play this again", "play the song again", "play this song again", "play that song again"]),
    (Deed::Replay, &["restart the song", "restart this song", "start the song over", "start it over", "play it from the beginning", "play it from the start", "from the beginning"]),
    (Deed::Replay, &["شغلها تاني", "شغل الاغنيه تاني", "شغل الاغنيه دي تاني", "عيدها", "عيدها تاني", "عيد الاغنيه", "عيد الاغنيه دي", "عيد الاغنيه تاني", "من الاول", "شغلها من الاول", "شغل الاغنيه من الاول", "شغل تاني", "رجعها من الاول", "رجع الاغنيه من الاول", "ابداها من الاول"]),
    (Deed::Next, &["another song", "a different song", "play another song", "play a different song", "play something else", "play something different", "put something else on", "play another one", "play the next one"]),
    (Deed::Next, &["change the song", "change this song", "skip this one", "skip this", "skip it", "skip that", "next one", "the next one", "the next song", "skip to the next song", "skip to the next one", "go to the next song", "switch the song", "switch songs", "change songs"]),
    (Deed::Next, &["شغل اللي بعدها", "شغل اللي بعده", "غير الاغنيه", "غير الاغنيه دي", "غيرها", "اغنيه تانيه", "شغل اغنيه تانيه", "هات اغنيه تانيه", "شغل حاجه تانيه", "شغل واحده تانيه", "عدي الاغنيه", "عدي الاغنيه دي", "عديها", "الاغنيه اللي بعدها", "تغير الاغنيه", "شغل الاغنيه اللي بعدها", "هات الاغنيه اللي بعدها", "شغل اللي بعديها"]),
    (Deed::Previous, &["go back one song", "go back one", "go back to the last song", "go back to the previous song", "play the previous one", "play the last one", "the previous song", "previous one"]),
    (Deed::Previous, &["رجع الاغنيه", "رجع الاغنيه اللي فاتت", "شغل اللي قبلها", "شغل الاغنيه اللي قبلها", "الاغنيه اللي قبلها", "الاغنيه اللي فاتت", "هات الاغنيه اللي فاتت", "شغل الاغنيه اللي فاتت", "رجع اللي فاتت", "رجع اللي قبلها"]),
    (Deed::Pause, &["turn off the music", "turn the music off", "turn off the song", "pause the video", "stop the video", "stop the songs"]),
    (Deed::Pause, &["وقفها", "وقفه", "اوقفها", "اقفل المزيكا", "اقفل الموسيقي", "اقفل الاغنيه", "اقفل الاغاني", "وقف الفيديو", "اطفي المزيكا", "طفي المزيكا"]),
    (Deed::Resume, &["turn on the music", "turn the music on", "turn the music back on", "put the music on", "put music on", "put some music on", "play the video", "resume the video", "continue the video", "play my songs"]),
    (Deed::Resume, &["شغلها", "شغله", "كملها", "كمل الفيديو", "شغل الفيديو", "رجع المزيكا", "رجع الموسيقي"]),
    (Deed::TimerStop, &["stop the timer", "cancel the timer", "turn off the timer", "turn the timer off", "end the timer", "stop my timer", "cancel my timer", "stop timer", "cancel timer", "timer off"]),
    (Deed::TimerStop, &["الغي التايمر", "الغيلي التايمر", "وقف التايمر", "اقفل التايمر", "كنسل التايمر", "تلغي التايمر", "توقف التايمر", "شيل التايمر"]),
    (Deed::TimerPause(true), &["pause the timer", "pause my timer", "pause timer", "وقف التايمر شويه", "وقف التايمر مؤقتا"]),
    (Deed::TimerPause(false), &["resume the timer", "continue the timer", "unpause the timer", "resume my timer", "resume timer", "كمل التايمر", "تكمل التايمر", "رجع التايمر"]),
    (Deed::Window(Move::MinimizeAll), &["minimize everything", "minimise everything", "minimize all", "minimize all windows", "minimize all the windows", "minimize all my windows", "hide everything", "hide all windows"]),
    (Deed::Window(Move::MinimizeAll), &["صغر كل حاجه", "صغر كله", "صغر كل الشبابيك", "صغر كل البرامج", "صغرهم كلهم", "نزل كل حاجه تحت", "نزل كله تحت"]),
    (Deed::Window(Move::Desktop), &["show the desktop", "show desktop", "show me the desktop", "show me my desktop", "show my desktop"]),
    (Deed::Window(Move::Desktop), &["وريني الديسكتوب", "وريني الديسك توب", "وريني سطح المكتب", "اظهر سطح المكتب", "اظهر الديسكتوب", "هات سطح المكتب", "هات الديسكتوب"]),
    (Deed::Window(Move::Back), &["put it back", "put them back", "put it back where it was", "put them back where they were", "put everything back", "put everything back where it was", "put that back", "move it back", "move them back"]),
    (Deed::Window(Move::Back), &["رجعه زي ما كان", "رجعها زي ما كانت", "رجعهم زي ما كانوا", "رجع كل حاجه زي ما كانت", "رجعه مكانه", "رجعها مكانها", "رجعهم مكانهم", "رجع الشباك مكانه"]),
    (Deed::Lock, &["lock", "lock the computer", "lock the laptop", "lock the pc", "lock the screen", "lock my computer", "lock my laptop", "lock my pc", "lock my screen", "lock it now", "lock this computer", "lock this laptop"]),
    (Deed::Lock, &["اعمل لوك", "اقفل الشاشه", "قفل الشاشه", "اقفلي الشاشه"]),
    (Deed::Sleep, &["sleep", "go to sleep", "put the computer to sleep", "put the laptop to sleep", "put the pc to sleep", "put it to sleep", "sleep the computer", "sleep the laptop"]),
    (Deed::Sleep, &["نيم الجهاز", "نيم اللابتوب", "نيم الكمبيوتر", "اعمل سليب"]),
    (Deed::Restart, &["restart", "reboot", "restart the computer", "restart the laptop", "restart the pc", "restart my computer", "restart my laptop", "restart my pc", "reboot the computer", "reboot the laptop", "reboot the pc"]),
    (Deed::Restart, &["اعمل ريستارت", "رستر الجهاز", "ريستارت للجهاز", "اعمل ريستارت للجهاز", "اعمل ريستارت للابتوب"]),
    (Deed::ShutDown, &["shut down", "shutdown", "shut down the computer", "shut down the laptop", "shut down the pc", "shut down my computer", "shut down my laptop", "shut down my pc", "turn off the computer", "turn off the laptop", "turn off the pc", "turn off my computer", "turn off my laptop", "turn off my pc", "turn the computer off", "turn the laptop off"]),
    (Deed::ShutDown, &["اقفل الجهاز", "اقفل اللابتوب", "اقفل الكمبيوتر", "اطفي الجهاز", "اطفي اللابتوب", "اطفي الكمبيوتر", "طفي الجهاز", "طفي اللابتوب", "طفي الكمبيوتر"]),
    (Deed::Memory, &["what do you know about me", "what do you remember about me", "what do you remember", "what have you remembered", "what you know about me", "show me what you know about me", "show me what you remember", "tell me what you know about me", "open your memory", "show me your memory"]),
    (Deed::Memory, &["تعرف ايه عني", "انت تعرف ايه عني", "عارف ايه عني", "انت عارف ايه عني", "فاكر ايه عني", "انت فاكر ايه عني", "تعرفي ايه عني", "وريني تعرف ايه عني", "ايه اللي تعرفه عني", "ايه اللي انت عارفه عني", "بتعرف ايه عني"]),
];

const OPEN: &[&str] = &["open up", "open", "launch", "start up", "start", "run", "go to", "bring up", "show me", "افتح", "افتحلي", "افتحي", "افتح لي", "تفتح", "تفتحلي", "تفتح لي"];
/// Of these the ones that mean a window which is there already, where there is one.
const GO: &[&str] = &["go to", "bring up"];
/// The word for playing, which opens where a program or a game is named after it.
const PROGRAM: &[&str] = &["شغل برنامج", "شغلي برنامج", "شغللي برنامج", "شغل لي برنامج", "شغل لعبه", "شغل لي لعبه", "شغل تطبيق", "شغل لي تطبيق", "تشغل برنامج", "تشغل لي برنامج", "تشغل لعبه", "تشغل تطبيق"];
const PLAY: &[&str] = &["play me", "play", "start playing", "put on", "listen to", "شغل", "شغل لي", "شغلي", "شغللي", "تشغل", "تشغل لي", "تشغلي", "تشغللي", "سمعني", "تسمعني"];
/// "Hear X" is no order and neither is «اسمع», "listen!", unless somebody wants to. So the wanting is not only polite here.
const WISHED: &[&str] = &[
    "i want to hear", "i wanna hear", "i'd like to hear", "i need to hear", "let me hear", //
    "عايز اسمع", "عاوز اسمع", "عايزه اسمع", "عاوزه اسمع", "نفسي اسمع", "ممكن اسمع", "حابب اسمع", "حابه اسمع",
];
/// These go to YouTube.
const WATCH: &[&str] = &["watch", "اتفرج علي"];
const SEARCH: &[&str] = &[
    "search for", "search", "look up", "look for", "find me", "google", "دور علي", "تدور علي", "دورلي علي", "دور لي علي", "ابحث عن", "تبحث عن", "ابحثلي عن", "ابحث علي", //
    "سيرش", "سيرش علي", "سيرش عن", "سيرشلي علي", "اعمل سيرش علي", "اعمل سيرش عن",
];
const PAUSE: &[&str] = &["pause", "stop", "وقف", "اوقف", "توقف"];
const RESUME: &[&str] = &["resume", "continue", "unpause", "keep playing", "start the music", "start music", "start some music", "كمل", "تكمل"];
const NEXT: &[&str] = &["next", "skip", "play the next", "play next", "اللي بعدها", "هات اللي بعدها", "اللي بعده", "هات اللي بعده", "اللي بعديها", "التالي", "التاليه"];
const PREVIOUS: &[&str] = &["previous", "go back a", "play previous", "play the previous", "play last", "play the last", "last", "اللي قبلها", "هات اللي قبلها", "اللي قبله", "هات اللي قبله", "هات اللي فات", "هات اللي فاتت", "السابق", "السابقه"];
const MUSIC: &[&str] = &[
    "the music", "music", "the song", "this song", "song", "the track", "track", "playing", "it", "spotify", "some music", "my music", "one", //
    "a song", "any song", "some songs", "something", "anything", "الاغنيه", "المزيكا", "الموسيقي", "اغنيه", "اي اغنيه", "حاجه", "اي حاجه", //
    "مزيكا", "موسيقي", "اغاني", "الاغاني", "شويه اغاني", "شويه مزيكا",
];
/// «شغل» is "turn on" as well, and these are in his flat and not in this laptop. «شغل دماغك» is "use your head".
const AT_HOME: &[&str] = &[
    "النور", "الانوار", "اللمبه", "التكييف", "المروحه", "الغساله", "العربيه", "التلفزيون", "التليفزيون", "السخان", "الدفايه", "البوتاجاز", "الفرن", "الميكروويف", "الخلاط", "المكنسه", "الراوتر", "الموتور", "الماتور", "دماغك", "مخك", //
    "the lights", "the light", "the kettle", "the oven", "the heater",
];
/// In front of whoever sings it, who is all that was named: "play something by Fairuz".
const ANY_BY: &[&str] = &["something by", "anything by", "some songs by", "songs by", "some music by", "a song by", "any song by"];
const SPOTIFY: &[&str] = &["on spotify", "in spotify", "from spotify", "with spotify", "using spotify", "spotify", "علي سبوتيفاي", "ع سبوتيفاي", "سبوتيفاي", "من سبوتيفاي", "علي spotify", "ع spotify", "علي سبوتي فاي", "علي اسبوتيفاي", "علي سبوتفاي", "علي سبوتيفي"];
const YOUTUBE: &[&str] = &["on youtube", "in youtube", "from youtube", "with youtube", "youtube", "on yt", "yt", "علي يوتيوب", "ع يوتيوب", "يوتيوب", "من يوتيوب", "في يوتيوب", "علي youtube", "ع youtube", "علي يوتوب", "علي يو تيوب"];
const GOOGLE: &[&str] = &["on google", "in google", "with google", "on the internet", "on the web", "online", "علي جوجل", "في جوجل", "علي النت", "ع النت", "علي google"];
/// The same in Arabic, where the "by" is written onto the name: «حاجة لعمرو دياب».
const ANY_OF: &[&str] = &["حاجه", "اي حاجه", "اي اغنيه", "اغاني", "شويه اغاني"];
/// Only what can hardly begin a title: there is a "Song 2", and "A Song for You".
const SONG: &[&str] = &["the song called", "a song called", "song called", "the song", "the track", "اغنيه"];

const TIMER: &[&str] = &[
    "set a timer for", "set a timer of", "set a timer to", "set a timer", "set the timer for", "set the timer to", "set timer for", "set timer to", "set timer", "start a timer for", "start a timer", //
    "start timer", "timer for", "timer", "countdown", "remind me in", "wake me in", "wake me up in", "set an alarm in", //
    "تايمر", "اعمل تايمر", "اعملي تايمر", "اعمللي تايمر", "اعمل لي تايمر", "شغل تايمر", "شغللي تايمر", "حط تايمر", "حطلي تايمر", "ظبط تايمر", "اظبط تايمر", "ظبطلي تايمر", "تعمل تايمر", "تعملي تايمر", "تعمللي تايمر", "تحط تايمر", "تظبط تايمر", //
    "فكرني بعد", "تفكرني بعد", "صحيني بعد", "تصحيني بعد",
];
const REMIND: &[&str] = &[
    "remind me", "set a reminder", "set me a reminder", "create a reminder", "make a reminder", "add a reminder", "put a reminder", //
    "فكرني", "فكريني", "تفكرني", "تفكريني", "ذكرني", "تذكرني", "نبهني", "تنبهني", "اعمل تذكير", "اعملي تذكير", "ضيف تذكير", "حط تذكير",
];
const WAKE_ME: &[&str] = &[
    "wake me up", "wake me", "set an alarm", "set the alarm", "set my alarm", "set alarm", "alarm", "create an alarm", "make an alarm", //
    "صحيني", "تصحيني", "اظبط المنبه", "اظبطلي المنبه", "ظبط المنبه", "ظبطلي المنبه", "تظبط المنبه", "تظبطلي المنبه", "اظبط منبه", "ظبط منبه", "اعمل منبه", "اعملي منبه", "حط منبه", "حطلي منبه", "منبه", "المنبه",
];
/// What says nothing on a list: "remind me about it", «فكرني بيها».
const NOTHING_SAID: &[&str] = &["it", "this", "that", "them", "later", "بيه", "بيها", "بيهم", "بكده", "بده", "بعدين", "تاني", "ده", "دي"];
/// A time that only he knows: «بعد الغدا», «لما اوصل».
const UNKNOWN_TIME: &[&str] = &["بعد", "قبل", "لما", "اول ما", "وقت ما", "ساعه ما", "كل ما"];
/// Between "remind me" and what it is about.
const ABOUT: &[&str] = &["to", "about", "that", "of", "اني", "ان", "اننا", "ب", "عشان", "علشان"];
const TASK: &[&str] = &["add a task", "add task", "add a to-do", "add a todo", "add a to do", "new task", "new to-do", "new todo", "ضيف مهمه", "مهمه جديده"];
const ADD: &[&str] = &["add", "put", "write", "ضيف", "ضيفلي", "اضف", "تضيف", "تضيفلي", "حط", "حطلي", "اكتب", "اكتبلي", "سجل"];
const LIST: &[&str] = &["to-do list", "todo list", "to do list", "to-dos", "todos", "to dos", "to-do", "tasks", "task list", "list"];
const LIST_ARABIC: &[&str] = &["للقايمه", "للقائمه", "في القايمه", "علي القايمه", "علي المهام", "للمهام", "في المهام", "لقايمه المهام", "علي قايمه المهام", "للتو دو ليست", "للليست", "في الليست", "علي الليست"];

const MINIMIZE: &[&str] = &["minimize", "minimise", "صغر", "صغرلي", "تصغر", "تصغرلي"];
const MAXIMIZE: &[&str] = &["maximize", "maximise", "كبر", "كبرلي", "تكبر", "تكبرلي"];
const FRONT: &[&str] = &["switch to", "switch over to", "switch back to", "go back to", "jump to", "روح علي", "روح ل", "حول علي", "ارجع علي", "ارجع ل"];
const PLACED: &[&str] = &["put", "move", "snap", "place", "set", "keep", "حط", "حطلي", "تحط", "تحطلي", "خلي", "ودي", "انقل", "هات", "هاتلي"];
const LEFT: &[&str] = &[
    "on the left", "to the left", "on the left side", "to the left side", "on my left", "on the left half", "to the left half", "left", //
    "علي الشمال", "علي شمال", "ع الشمال", "عالشمال", "شمال", "الشمال", "ناحيه الشمال", "علي اليسار", "ع اليسار", "يسار", "علي ايدي الشمال",
];
const RIGHT: &[&str] = &[
    "on the right", "to the right", "on the right side", "to the right side", "on my right", "on the right half", "to the right half", "right", //
    "علي اليمين", "علي يمين", "ع اليمين", "عاليمين", "يمين", "اليمين", "ناحيه اليمين", "علي ايدي اليمين",
];
const TOGETHER: &[&str] = &["side by side", "next to each other", "beside each other", "جنب بعض", "جمب بعض"];
const NEXT_TO: &[&str] = &["next to", "beside", "جنب", "جمب"];

/// Orders begin with these too. What begins with one and cannot be read is no order.
const BEGIN: &[&str] = &[
    "set", "turn", "mute", "unmute", "volume", "raise the", "lower the", "increase the", "decrease the", "timer", "louder", "quieter", "brightness", "brighter", "dimmer", "dim the", "max volume", "full volume", "make it", "make the", "crank", "add", "put", "bring", "move", "snap", //
    "take a screenshot", "screenshot", "switch on", "enable", "replay", //
    "تايمر", "علي الصوت", "وطي", "اعمل", "اعملي", "حط", "ظبط", "اظبط", "تعمل تايمر", "تحط تايمر", "تظبط تايمر", "خد سكرين", "سكرين شوت", "صور الشاشه", "ضيف", "زود",
];
/// And with these, but behind a title such a one is a part of it: "Come and Listen to My Heart".
const SOFT: &[&str] = &["listen to", "watch", "put on"];

/// What is only for his own hand.
const REFUSED: &[&str] = &[
    "delete", "erase", "send", "buy", "pay", "log out", "log in", "sign out", "sign in", //
    "امسح", "امسحي", "امسحلي", "تمسح", "تمسحلي", "احذف", "احذفي", "تحذف", "ابعت", "ابعتي", "ابعتلي", "تبعت", "تبعتلي", "اشتري", "اشتريلي", "تشتري", "تشتريلي", "ادفع", "ادفعلي", "تدفع", //
    "سجل دخول", "سجل خروج",
];
/// What a radio is switched off with.
const OFF: &[&str] = &["turn off", "switch off", "disable", "اقفل", "اقفلي", "قفل", "اطفي", "طفي"];
const CLOSE: &[&str] = &["close", "quit", "exit", "اقفل", "اقفلي", "اقفللي", "قفل", "تقفل", "تقفللي", "سكر"];
/// Somebody corrects himself.
const DOUBT: &[&str] = &[
    "no wait", "wait no", "scratch that", "i mean", "i meant", "actually no", "no actually", "actually play", "but dont", "never mind", "nevermind", //
    "لا استني", "استني لا", "لا لا", "قصدي", "اقصد", "لا مش", "لا خلاص",
];

/// Without the article, which Egyptians write in front of the players: «على اليوتيوب».
fn bare<'a>(w: &[&'a str]) -> Vec<&'a str> {
    w.iter().map(|x| x.strip_prefix("ال").filter(|r| r.chars().count() >= 3).unwrap_or(x)).collect()
}
/// The place that is named at the end, and the words without it.
fn place<'a, 'b>(w: &'a [&'b str]) -> (&'a [&'b str], Option<On>) {
    for (list, on) in [(SPOTIFY, On::Spotify), (YOUTUBE, On::YouTube), (GOOGLE, On::Google)] {
        let n = ends(&bare(w), list).max(ends(w, list));
        // "Spotify" alone at the end belongs to the title, unless something says "on".
        if n > 1 && n < w.len() {
            return (&w[..w.len() - n], Some(on));
        }
    }
    (w, None)
}
/// How many words at the front only call or greet, or ask nicely.
fn hello(w: &[&str]) -> usize {
    if begins(w, WISHED) > 0 {
        return 0;
    }
    begins(w, POLITE).max(begins(w, WELL)).max(begins(w, who::calls()))
}
pub(crate) fn polite<'a, 'b>(mut w: &'a [&'b str]) -> &'a [&'b str] {
    loop {
        // "I want to hear" is more than polite.
        let front = if begins(w, WISHED) > 0 { 0 } else { begins(w, POLITE) };
        let (a, b) = (front, ends(w, POLITE));
        w = match (a, b) {
            (a, _) if a > 0 && a < w.len() => &w[a..],
            (_, b) if b > 0 && b < w.len() => &w[..w.len() - b],
            _ => return w,
        };
    }
}
/// Without the politeness in front of it.
pub(crate) fn greeted<'a, 'b>(mut w: &'a [&'b str]) -> &'a [&'b str] {
    loop {
        let n = hello(w);
        if n == 0 || n >= w.len() {
            return w;
        }
        w = &w[n..];
    }
}
/// How many words at the front say that something is to be played.
fn plays(w: &[&str]) -> usize {
    begins(w, PLAY).max(begins(w, WISHED)).max(begins(w, WATCH))
}
/// Whether what follows is a text of his own, of which no word may get lost.
fn notes(w: &[&str]) -> bool {
    [REMIND, WAKE_ME, TASK, ADD].iter().any(|l| begins(w, l) > 0)
}
/// Without the politeness around an order. "Just Dance" and "Don't Stop Me Now" keep all their words; "on Spotify for me"
/// does not end with one of them.
fn manners<'a, 'b>(w: &'a [&'b str]) -> &'a [&'b str] {
    let mut w = greeted(w);
    let title = plays(w) > 0;
    if !title && !notes(w) {
        return polite(w);
    }
    loop {
        let (safe, any) = (ends(w, AFTER_A_TITLE), ends(w, POLITE));
        let n = match safe {
            0 if title && any > 0 && any < w.len() && place(&w[..w.len() - any]).1.is_some() => any,
            n => n,
        };
        if n == 0 || n >= w.len() {
            return w;
        }
        w = &w[..w.len() - n];
    }
}
/// What stood from the first of these words to the last, signs and all: "10 - 3". They have to be pieces of `text`.
fn as_said(text: &str, w: &[&str]) -> String {
    let (Some(first), Some(last)) = (w.first(), w.last()) else { return String::new() };
    let at = |s: &str| s.as_ptr() as usize - text.as_ptr() as usize;
    let quote = |c: &char| ['"', '\u{201c}', '\u{201d}'].contains(c);
    let (from, to) = (at(first), at(last) + last.len());
    let before: usize = text[..from].chars().rev().take_while(quote).map(char::len_utf8).sum();
    let after: usize = text[to..].chars().take_while(quote).map(char::len_utf8).sum();
    text[from - before..to + after].to_string()
}
/// Whether the order is "google ...".
pub fn googles(text: &str) -> bool {
    begins(greeted(&words(text)), &["google"]) > 0
}
fn which(name: &[&str]) -> Option<On> {
    let name = &bare(name)[..];
    let whole = |list| (begins(name, list) == name.len()).then_some(());
    whole(SPOTIFY).map(|_| On::Spotify).or(whole(YOUTUBE).map(|_| On::YouTube)).or(whole(&["google", "جوجل"]).map(|_| On::Google))
}
/// The name of something there is, out of words that say it with an article or an "app" around it.
fn called(mut w: &[&str], known: &dyn Fn(&str) -> bool) -> Option<String> {
    while !w.is_empty() {
        let name = w.join(" ");
        if known(&name) {
            return Some(name);
        }
        let front = begins(w, &["the", "my", "برنامج", "تطبيق", "لعبه", "موقع", "شباك"]);
        let end = ends(w, TAIL).max(ends(w, &["app", "window", "program", "website", "site", "بتاعي"]));
        w = match (front, end) {
            (0, 0) => return None,
            (0, n) => &w[..w.len() - n],
            (n, _) => &w[n..],
        };
    }
    None
}
/// «ويوتيوب»: the "and" is written onto the name.
fn after_and<'a>(w: &[&'a str]) -> Option<Vec<&'a str>> {
    let r = w.first()?.strip_prefix('و').filter(|r| !r.is_empty())?;
    Some([&[r], &w[1..]].concat())
}
/// Several names with an "and" or a comma between them, and every one of them known. `stop`: whether a comma follows.
fn names(w: &[&str], known: &dyn Fn(&str) -> bool, stop: &dyn Fn(&str) -> bool) -> Option<Vec<String>> {
    for n in (1..=w.len().min(8)).rev() {
        let r = &w[n..];
        let k = begins(r, AND);
        let glued = after_and(r);
        let rest = match &glued {
            _ if r.is_empty() || k > 0 => &r[k..],
            Some(v) => &v[..],
            None if stop(w[n - 1]) => r,
            None => continue,
        };
        if let Some(name) = called(&w[..n], known) {
            if r.is_empty() {
                return Some(vec![name]);
            }
            if let Some(more) = names(rest, known, stop) {
                return Some([vec![name], more].concat());
            }
        }
    }
    None
}

/// "25", "twenty five", "٢٥", «خمسة وعشرين», "half" of the next one. How many words it took.
pub(crate) fn number(w: &[&str]) -> Option<(f64, usize)> {
    const PARTS: &[(f64, &[&str])] = &[(0.25, &["ربع", "quarter", "a quarter"]), (1.0 / 3.0, &["تلت", "ثلث"]), (0.5, &["نص", "نصف", "half", "half a", "half an", "a half"]), (100.0, &["hundred", "full", "max", "maximum", "a hundred"])];
    const ONES: &[(u32, &[&str])] = &[
        (0, &["zero", "صفر"]), (1, &["a", "an", "one", "واحد", "واحده"]), (2, &["two", "اتنين", "تنين", "اثنين"]), (3, &["three", "تلاته", "تلات", "ثلاثه", "ثلاث"]), (4, &["four", "اربعه", "اربع"]), //
        (5, &["five", "خمسه", "خمس"]), (6, &["six", "سته", "ست"]), (7, &["seven", "سبعه", "سبع"]), (8, &["eight", "تمانيه", "تمن", "تمان", "تماني", "ثمانيه", "ثمان", "ثماني"]), (9, &["nine", "تسعه", "تسع"]), //
        (10, &["ten", "عشره", "عشر"]), (11, &["eleven", "حداشر", "احداشر"]), (12, &["twelve", "اتناشر", "اثناشر"]), (13, &["thirteen", "تلتاشر", "تلاتاشر"]), (14, &["fourteen", "اربعتاشر"]), (15, &["fifteen", "خمستاشر", "خمسطاشر"]), //
        (16, &["sixteen", "ستاشر", "سطاشر"]), (17, &["seventeen", "سبعتاشر", "سبعطاشر"]), (18, &["eighteen", "تمنتاشر", "تمنطاشر"]), (19, &["nineteen", "تسعتاشر", "تسعطاشر"]),
    ];
    const TENS: &[(u32, &[&str])] = &[
        (20, &["twenty", "عشرين", "عشرون"]), (30, &["thirty", "تلاتين", "ثلاثين"]), (40, &["forty", "اربعين"]), (50, &["fifty", "خمسين"]), //
        (60, &["sixty", "ستين"]), (70, &["seventy", "سبعين"]), (80, &["eighty", "تمانين", "ثمانين"]), (90, &["ninety", "تسعين"]),
    ];
    const HUNDREDS: &[(u32, &[&str])] = &[
        (100, &["ميه", "مائه"]), (200, &["ميتين", "مائتين"]), (300, &["تلتميه", "تلاتميه", "ثلاثمائه", "ثلاثميه"]), (400, &["ربعميه", "اربعميه", "اربعمائه"]), (500, &["خمسميه", "خمسمائه"]), //
        (600, &["ستميه", "ستمائه"]), (700, &["سبعميه", "سبعمائه"]), (800, &["تمنميه", "ثمانمائه"]), (900, &["تسعميه", "تسعمائه"]),
    ];
    let one = |x: &str| longest(&[x], ONES).map(|o| o.0);
    let ten = |x: &str| longest(&[x], TENS).map(|t| t.0);
    let first = *w.first()?;
    let figures = low(first);
    if let Ok(n) = figures.trim_end_matches('%').parse::<f64>() {
        return (n.is_finite() && n >= 0.0).then_some((n, 1));
    }
    // «تلت ساعة» is a third of one, «تلت دقايق» are three.
    if same(first, "تلت") && begins(&w[1..], &["ثواني", "دقايق", "ساعات"]) > 0 {
        return Some((3.0, 1));
    }
    // The word behind an "and", which in Arabic is written onto it or stands alone, and how many words that is.
    let behind = |i: usize| -> Option<(&str, usize)> {
        let x = *w.get(i)?;
        if same(x, "و") || same(x, "and") {
            return w.get(i + 1).map(|r| (*r, 2));
        }
        x.strip_prefix('و').map(|r| (r, 1))
    };
    let hundreds = |n: u32, i: usize| {
        let more = behind(i).and_then(|(x, k)| {
            if let Some(t) = ten(x) {
                let o = w.get(i + k).filter(|y| y.is_ascii() && !["a", "an"].contains(y)).and_then(|y| one(y)).filter(|o| (1..10).contains(o));
                return Some((t + o.unwrap_or(0), k + o.map_or(0, |_| 1)));
            }
            let o = one(x).filter(|_| !["a", "an"].contains(&x))?;
            let t = behind(i + k).and_then(|(y, j)| ten(y).map(|t| (t, j)));
            Some(t.map_or((o, k), |(t, j)| (t + o, k + j)))
        });
        let (m, k) = more.unwrap_or((0, 0));
        Some((f64::from(n + m), i + k))
    };
    if let Some((n, took)) = longest(w, PARTS) {
        return if n == 100.0 && same(w[took - 1], "hundred") { hundreds(100, took) } else { Some((n, took)) };
    }
    if let Some((n, _)) = longest(&w[..1], HUNDREDS) {
        return hundreds(n, 1);
    }
    // "twenty-five", "twenty five"
    let (tens, ones) = figures.split_once('-').map_or((&figures[..], None), |(a, b)| (a, Some(b)));
    if let Some(t) = ten(tens) {
        let glued = ones.and_then(one).filter(|o| (1..10).contains(o));
        if ones.is_some() {
            return glued.map(|o| (f64::from(t + o), 1));
        }
        let o = w.get(1).filter(|x| x.is_ascii() && !["a", "an"].contains(&low(x).as_str())).and_then(|x| one(x)).filter(|o| (1..10).contains(o));
        return Some((f64::from(t + o.unwrap_or(0)), if o.is_some() { 2 } else { 1 }));
    }
    let n = one(first)?;
    if n > 0 && w.get(1).is_some_and(|x| same(x, "hundred")) {
        return hundreds(n * 100, 2);
    }
    // «خمسة وعشرين»
    if (1..10).contains(&n) && !first.is_ascii() {
        if let Some((t, k)) = behind(1).and_then(|(x, k)| ten(x).map(|t| (t, k))) {
            return Some((f64::from(t + n), 1 + k));
        }
    }
    Some((f64::from(n), 1))
}
/// "ten minutes", "an hour and a half", "1h 20m", "minute and thirty seconds". All words have to belong to it.
pub(crate) fn seconds(w: &[&str]) -> Option<i64> {
    const UNITS: &[(f64, &[&str])] = &[
        (1.0, &["second", "seconds", "sec", "secs", "s", "ثانيه", "ثواني"]), //
        (60.0, &["minute", "minutes", "min", "mins", "m", "دقيقه", "دقايق"]),
        (3600.0, &["hour", "hours", "hr", "hrs", "h", "ساعه", "ساعات"]),
    ];
    // Two of them are one word in Arabic.
    const TWO: &[(f64, &[&str])] = &[(1.0, &["ثانيتين"]), (60.0, &["دقيقتين"]), (3600.0, &["ساعتين"])];
    let unit = |w: Option<&&str>| longest(&[w?], UNITS).map(|u| u.0);
    // "1h30m" is four words, and «ونص» is two.
    let mut apart: Vec<String> = vec![];
    for x in w {
        let mut x = low(x);
        if let Some(r) = x.strip_prefix('و').filter(|r| number(&[*r]).is_some()) {
            apart.push("و".into());
            x = r.to_string();
        }
        let digit = |c: char| c.is_ascii_digit() || c == '.';
        let mut from = 0;
        for (i, c) in x.char_indices().skip(1) {
            if x[..i].ends_with(digit) != digit(c) && (x[..i].ends_with(|c: char| c.is_ascii_digit()) || c.is_ascii_digit()) {
                apart.push(x[from..i].trim_matches('-').to_string());
                from = i;
            }
        }
        apart.push(x[from..].trim_matches('-').to_string());
    }
    let w: Vec<&str> = apart.iter().map(String::as_str).filter(|x| !x.is_empty()).collect();
    let (mut i, mut sum, mut last) = (0, 0.0, 0.0);
    while i < w.len() {
        if ["and", "و"].contains(&w[i]) && i > 0 {
            i += 1;
            continue;
        }
        if let Some((t, _)) = longest(&w[i..i + 1], TWO) {
            last = t;
            sum += 2.0 * t;
            i += 1;
            continue;
        }
        if let Some(u) = unit(w.get(i)).filter(|_| i == 0) {
            (sum, last) = (u, u);
            i += 1;
            continue;
        }
        let (mut n, took) = number(&w[i..])?;
        i += took;
        // "two and a half hours", "a quarter of an hour"
        let and = begins(&w[i..], &["and", "و"]);
        if let Some((part, k)) = number(&w[i + and..]).filter(|(p, k)| and > 0 && *p < 1.0 && *p > 0.0 && unit(w.get(i + and + k)).is_some()) {
            n += part;
            i += and + k;
        } else if n < 1.0 {
            i += begins(&w[i..], &["of an", "of a"]);
        }
        match unit(w.get(i)) {
            Some(u) => {
                last = u;
                sum += n * u;
                i += 1;
            }
            // "an hour and a half", «ساعة وربع»
            None if n < 1.0 && last > 0.0 => sum += n * last,
            None => return None,
        }
    }
    (sum >= 1.0 && sum <= 24.0 * 3600.0).then_some(sum.round() as i64)
}

/// The volume and the brightness of the screen: "turn it up", "volume 30", "turn the volume down to thirty percent".
/// Every word has to say something about it, and then it is looked at what they say together.
fn level(w: &[&str]) -> Option<Deed> {
    /// What has to be named besides the word for up or down.
    #[derive(Clone, Copy, PartialEq)]
    enum Need {
        No,
        Something,
        /// «نزل الأغنية» is "download the song".
        Itself,
    }
    #[derive(Clone, Copy, PartialEq)]
    enum Say {
        Set,
        Way(i32, Need),
        /// The same, about the screen.
        Shine(i32, Need),
        Sound,
        Light,
        /// What makes the sound, and what has the light. They need a word for up or down.
        Song,
        Screen,
        It,
        To,
        At,
        By,
        /// «علي» is "raise" at the front, and "to" behind that.
        Ali,
        Degree(i32),
        Most,
        Percent,
        Idle,
    }
    use Need::*;
    use Say::*;
    const SAYS: &[(Say, &[&str])] = &[
        (Set, &["set", "put", "make", "change", "bring", "خلي", "خليلي", "تخلي", "اضبط", "ظبط", "اظبط"]),
        (Way(0, No), &["turn", "crank"]),
        (Way(1, No), &["louder"]),
        (Way(-1, No), &["quieter", "وطي", "وطيه", "وطيها"]),
        (Way(1, Something), &["up", "higher", "raise", "increase", "ارفع", "ارفعلي", "ترفع", "زود", "زودلي", "تزود", "تعلي", "تعليلي", "عليلي", "اعلي"]),
        (Way(-1, Something), &["down", "lower", "decrease", "reduce", "توطي", "وطيلي", "توطيلي", "قلل", "قللي", "تقلل", "هدي", "تهدي", "اخفض", "تخفض"]),
        (Way(1, Itself), &["كبر"]),
        (Way(-1, Itself), &["نزل", "تنزل", "صغر", "minimize"]),
        (Shine(1, No), &["brighter"]),
        (Shine(-1, No), &["dimmer"]),
        (Shine(-1, Something), &["dim", "darker"]),
        (Sound, &["the volume", "volume", "my volume", "the sound", "sound", "الصوت", "صوت", "الفوليوم", "الـ volume"]),
        (Light, &["the brightness", "brightness", "screen brightness", "the screen brightness", "my brightness", "the brightness of the screen"]),
        (Light, &["الاضاءه", "الاضائه", "اضاءه الشاشه", "اضائه الشاشه", "الاضاءه بتاعه الشاشه", "السطوع", "سطوع الشاشه", "نور الشاشه", "البرايتنس"]),
        (Song, &["the music", "music", "the song", "المزيكا", "الموسيقي", "الاغنيه", "الاغاني"]),
        (Screen, &["the screen", "screen", "my screen", "الشاشه"]),
        (It, &["it", "this", "that"]),
        (To, &["to", "ل", "الي", "لحد", "لغايه"]),
        (At, &["at"]),
        (By, &["by", "ب"]),
        (Ali, &["علي"]),
        (Degree(5), &["a bit", "a little", "a little bit", "a tiny bit", "slightly", "شويه", "شويه صغيرين", "حبه"]),
        (Degree(20), &["a lot", "way", "much", "اوي", "قوي", "كتير", "خالص"]),
        (Most, &["maximize", "all the way", "to the max", "to the maximum", "علي الاخر", "للاخر", "ع الاخر"]),
        (Percent, &["percent", "per cent", "%", "في الميه", "في المائه", "بالميه", "بالمائه"]),
        (Idle, &["more", "كمان"]),
    ];
    let (mut set, mut way, mut free, mut itself, mut arabic) = (false, 0, false, false, false);
    let (mut light, mut song, mut screen, mut it, mut dim, mut lit) = (None, false, false, false, false, false);
    let (mut to, mut at, mut by, mut most, mut much, mut v) = (false, false, false, false, None, None);
    let mut i = 0;
    while i < w.len() {
        let table = longest(&w[i..], SAYS);
        let figure = number(&w[i..]).filter(|(_, n)| table.is_none_or(|t| *n > t.1));
        if let Some((n, took)) = figure {
            // "A volume" is not the volume of one.
            if v.is_some() || ["a", "an"].contains(&w[i]) && n >= 1.0 || light.is_none() && way == 0 && !set && (1.0..10.0).contains(&n) {
                return None;
            }
            v = Some(n);
            i += took;
            continue;
        }
        let Some((say, took)) = table else {
            // «ل٥٠», «بعشرة», «للنص»
            let (rest, exact) = if let Some(r) = w[i].strip_prefix("لل") { (r, true) } else { (w[i].strip_prefix(['ل', 'ب'])?, w[i].starts_with('ل')) };
            let (n, took) = number(&[&[rest], &w[i + 1..]].concat())?;
            if v.is_some() || to || by {
                return None;
            }
            (to, by, v) = (exact, !exact, Some(n));
            i += took;
            continue;
        };
        let turn = |way: &mut i32, d: i32| {
            let ok = d == 0 || *way == 0 || *way == d;
            *way += if *way == 0 { d } else { 0 };
            ok.then_some(())
        };
        let kind = |light: &mut Option<bool>, on: bool| (*light.get_or_insert(on) == on).then_some(());
        match say {
            Set => set = true,
            Way(d, need) => {
                turn(&mut way, d)?;
                (free, itself, arabic) = (free || need == No, itself || need == Itself, arabic || !w[i].is_ascii());
            }
            Shine(d, need) => {
                turn(&mut way, d)?;
                kind(&mut light, true)?;
                dim |= need == Something;
            }
            Sound => kind(&mut light, false)?,
            Light => {
                kind(&mut light, true)?;
                lit = true;
            }
            Song => song = true,
            Screen => screen = true,
            It => it = true,
            Ali if i == 0 => {
                turn(&mut way, 1)?;
                arabic = true;
            }
            To | Ali => to = true,
            At => at = true,
            By => by = true,
            Degree(n) if much.is_none() => much = Some(n),
            Degree(_) => return None,
            Most => most = true,
            Percent if v.is_some() => {}
            Percent => return None,
            Idle => {}
        }
        i += took;
    }
    // Whether the volume or the brightness was named, or only what has one.
    let named = light.is_some();
    let on_screen = light == Some(true);
    if song && (named || way == 0 || itself) || screen && !on_screen || dim && !(lit || screen || it) {
        return None;
    }
    // "Turn it up" is about the sound, "put it up" may be about anything, and nobody "turns up at 8" for the volume.
    if !named && !song && (!free || way == 0 || at && !it) {
        return None;
    }
    let much = if most { Some(100) } else { much };
    let exact = to || at || way == 0;
    let to_level = |v: f64| if on_screen { Deed::Bright(v.clamp(10.0, 100.0) as u8) } else { Deed::Volume(v as u8) };
    let by_level = |n: i32| if on_screen { Deed::Brighter(n) } else { Deed::Louder(n) };
    match v {
        Some(v) => {
            let v = if v > 0.0 && v < 1.0 { (v * 100.0).round() } else { v };
            // "By ten" without saying which way says nothing.
            if v > 100.0 || by && (way == 0 || to) || much.is_some() {
                return None;
            }
            // «علي الصوت ٥٠» says where to go, «علي الصوت ١٠» by how much.
            let there = exact || arabic && !by && v >= 30.0;
            (there || v >= 1.0).then(|| if there { to_level(v) } else { by_level(way * v as i32) })
        }
        None if to || at || by => None,
        None if most => Some(to_level(if way < 0 { 0.0 } else { 100.0 })),
        None => (way != 0).then(|| by_level(way * much.unwrap_or(10))),
    }
}

/// Wi-Fi and Bluetooth, on and off.
fn radio(w: &[&str]) -> Option<Deed> {
    const WIFI: &[&str] = &["wifi", "wi-fi", "wi fi", "the wifi", "the wi-fi", "the wi fi", "my wifi", "الواي فاي", "واي فاي", "الوايفاي", "وايفاي", "ال wifi", "ال wi-fi", "ال wi fi", "الwifi", "الwi-fi"];
    const BLUETOOTH: &[&str] = &["bluetooth", "the bluetooth", "my bluetooth", "blue tooth", "البلوتوث", "بلوتوث", "ال bluetooth", "الbluetooth"];
    let on = begins(w, &["turn on", "switch on", "enable", "activate", "شغل", "شغلي", "شغللي", "تشغل", "تشغللي", "افتح", "افتحي", "افتحلي", "تفتح", "تفتحلي", "ولع"]);
    let off = begins(w, OFF);
    let after = ends(w, &["on", "back on"]);
    let gone = ends(w, &["off"]);
    let (r, deed): (_, fn(Radio) -> Deed) = match (on, off, after, gone) {
        (0, 0, 0, 0) => return None,
        (0, 0, n, 0) => (&w[begins(w, &["turn", "switch", "put"])..w.len() - n], Deed::On),
        (0, 0, _, n) => (&w[begins(w, &["turn", "switch"])..w.len() - n], Deed::Off),
        (0, n, ..) => (&w[n..], Deed::Off),
        (n, ..) => (&w[n..], Deed::On),
    };
    let is = |list| !r.is_empty() && all_of(r, list);
    is(WIFI).then_some(Radio::Wifi).or(is(BLUETOOTH).then_some(Radio::Bluetooth)).map(deed)
}

/// A picture of the screen, or of a part of it: "take a screenshot of the top right corner", «صور الشاشة كلها».
fn shot(w: &[&str]) -> Option<Deed> {
    #[derive(Clone, Copy, PartialEq)]
    enum Say {
        Shot,
        /// It has to be said of what.
        Of,
        Screen,
        All,
        Window,
        Up,
        Down,
        Left,
        Right,
        Idle,
    }
    use Say::*;
    const SAYS: &[(Say, &[&str])] = &[
        // "Right now" is not on the right. The "now" is gone already.
        (Shot, &["screenshot", "screen shot", "screenshot right", "screen shot right", "snapshot", "سكرين شوت", "سكرينشوت", "اسكرين شوت", "اسكرينشوت", "سكرين شورت"]),
        (Of, &["capture", "picture of", "photo of", "صور", "صورلي", "تصور", "تصورلي", "صوره"]),
        (Screen, &["screen", "الشاشه", "شاشه", "للشاشه", "لشاشه"]),
        (All, &["whole", "full", "fullscreen", "entire", "all", "everything", "كلها", "كله", "كل", "كامله", "بالكامل", "الكامله"]),
        (Window, &["window", "الشباك", "للشباك", "النافذه", "للنافذه", "الويندو"]),
        (Up, &["top", "upper", "فوق", "العلوي", "العلويه"]),
        (Down, &["bottom", "lower", "تحت", "السفلي", "السفليه"]),
        (Left, &["left", "شمال", "الشمال", "يسار", "اليسار"]),
        (Right, &["right", "يمين", "اليمين"]),
        (Idle, &["take", "grab", "get", "make", "a", "an", "the", "my", "this", "that", "of", "in", "on", "at", "corner", "side", "part", "half", "thing", "hand", "current", "active", "pops up", "popped up", "pop-up", "popup", "notification"]),
        (Idle, &["خد", "خدلي", "خد لي", "تاخد", "تاخدلي", "اعمل", "اعملي", "ل", "علي", "ع", "في", "من", "اللي", "ال", "الجزء", "للجزء", "الركن", "للركن", "الزاويه", "الحته", "ناحيه", "الناحيه", "النص", "نص", "دي", "ده", "المفتوح"]),
    ];
    let mut seen = vec![];
    let mut i = 0;
    while i < w.len() {
        let (say, n) = longest(&w[i..], SAYS)?;
        seen.push(say);
        i += n;
    }
    let has = |s: Say| seen.contains(&s);
    if seen.iter().filter(|s| [Shot, Of].contains(s)).count() != 1 || has(Of) && seen.iter().all(|s| [Of, Idle].contains(s)) {
        return None;
    }
    Some(Deed::Shot(match (has(All), has(Window), has(Up), has(Down), has(Left), has(Right)) {
        (true, false, false, false, false, false) => Area::All,
        (false, true, false, false, false, false) => Area::Window,
        (false, false, true, false, true, false) => Area::TopLeft,
        (false, false, true, false, false, true) => Area::TopRight,
        (false, false, false, true, true, false) => Area::BottomLeft,
        (false, false, false, true, false, true) => Area::BottomRight,
        (false, false, true, false, false, false) => Area::Top,
        (false, false, false, true, false, false) => Area::Bottom,
        (false, false, false, false, true, false) => Area::Left,
        (false, false, false, false, false, true) => Area::Right,
        // "A screenshot of the screen" is all of it, "capture the screen" is the usual tool.
        (false, false, false, false, false, false) => if has(Shot) && has(Screen) { Area::All } else { Area::Choose },
        _ => return None,
    }))
}

/// "Timer 10", "set a ten minute timer", "add 5 minutes".
fn timer(w: &[&str]) -> Option<Deed> {
    let needed = begins(w, &["i need a", "can i get a", "can i have a", "give me a", "محتاج", "محتاجه"]);
    let w = if ends(w, &["timer"]) == 1 || begins(&w[needed..], TIMER) > 0 { &w[needed..] } else { w };
    let n = begins(w, TIMER);
    if n > 0 {
        let t = polite(&w[n..]);
        let t = &t[begins(t, &["for", "علي", "لمده", "ل"])..];
        // A number alone is minutes: "timer 10".
        let minutes = number(t).filter(|(v, took)| *took == t.len() && *v >= 1.0 && *v <= 1440.0).map(|(v, _)| (v * 60.0).round() as i64);
        if let Some(s) = seconds(t).or(minutes) {
            return Some(Deed::Timer(s));
        }
        // «تايمر لخمس دقايق»
        if let Some(s) = t.first().and_then(|x| x.strip_prefix('ل')).and_then(|x| seconds(&[&[x], &t[1..]].concat())) {
            return Some(Deed::Timer(s));
        }
    }
    // "set a ten minute timer", «خمس دقايق تايمر»
    let n = begins(w, &["set a", "set an", "set", "start a", "start an", "start", "a", "اعمل", "اعملي", "حط", "ظبط"]);
    if ends(w, &["timer", "تايمر"]) == 1 && w.len() > n + 1 {
        if let Some(s) = seconds(&w[n..w.len() - 1]) {
            return Some(Deed::Timer(s));
        }
    }
    // More of it: "add 5 minutes to the timer", "5 more minutes", «زود التايمر خمس دقايق».
    let n = begins(w, &["add", "add another", "another", "زود", "زودلي", "ضيف", "كمان", "زود التايمر", "زودلي التايمر", "زود كمان"]);
    let r = &w[n..];
    let r = &r[..r.len() - ends(r, &["to the timer", "to my timer", "to it", "on the timer", "للتايمر", "علي التايمر"])];
    let mut long: Vec<&str> = r.iter().copied().filter(|x| !["more", "extra", "كمان"].iter().any(|m| same(m, x))).collect();
    let more = long.len() < r.len();
    if more {
        long.drain(..begins(&long, &["give me", "i need", "wait"]));
    }
    (n > 0 || more).then(|| seconds(&long)).flatten().map(Deed::MoreTime)
}

/// "Remind me at 5 to call mom", "wake me up at 7", "add milk to my list". What it is about stays as it was said.
fn note(text: &str, w: &[&str]) -> Option<Deed> {
    if let Some(d) = listed(text, w) {
        return Some(d);
    }
    let wake = begins(w, WAKE_ME);
    let n = wake.max(begins(w, REMIND));
    if n == 0 {
        return None;
    }
    let r = &w[n..];
    let r = &r[begins(r, AFTER_A_TITLE)..];
    // Every day, a date and "next week" are not for this yet, and to leave them out would be a wrong promise.
    if when::too_much(r) {
        return None;
    }
    // "For 7", «على ٧», and «صحيني سبعة»: a number behind that is an hour.
    let hour = |r: &[&str]| {
        let k = begins(r, &["for", "علي", "ل"]);
        let at = [&["at"], &r[k..]].concat();
        if k == 0 && wake == 0 { None } else { when::first(&r[k..]).map(|(t, n)| (t, n + k)).or(when::first(&at).map(|(t, n)| (t, n - 1 + k))) }
    };
    let front = when::first(r).or_else(|| hour(r));
    let taken = front.map_or(0, |f| f.1);
    let mut at = front.map(|f| f.0);
    let (time, r) = r.split_at(taken);
    let link = begins(r, ABOUT);
    let mut r = r[link..].to_vec();
    // «فكرني بالدوا» is "about the medicine".
    let glued = link == 0 && !r.is_empty() && r[0].starts_with("بال") && r[0].chars().count() > 5;
    if glued {
        r[0] = &r[0]['ب'.len_utf8()..];
    }
    // In English something has to stand between, or it is not clear where the time ends.
    if !r.is_empty() && link == 0 && w[0].is_ascii() {
        return None;
    }
    // "Good Friday" and "Black Friday" are no day to be reminded on.
    let behind = when::last(&r).filter(|(_, k)| *k == r.len() || ends(&r[..r.len() - k], &["good", "black", "happy"]) == 0);
    if let Some((t, k)) = behind {
        let cut = r.len() - k;
        // "Remind me tomorrow to call mom at 5": both together are one time. If they are not, the second belongs to the text.
        let t = if at.is_none() { Some(t) } else { when::whole(&[time, &r[cut..]].concat()) };
        if let Some(t) = t {
            at = Some(t);
            r.truncate(cut);
        }
    }
    // "At 8 and at 9" are two, and only one of them was understood.
    let half = behind.is_some() && ends(&r, &["and", "or", "و", "او"]) > 0;
    if half || front.is_none() && begins(&r, UNKNOWN_TIME) > 0 {
        return None;
    }
    let what = as_said(text, &r);
    match at {
        Some(When::At { day, minutes, exact, .. }) => (!what.is_empty() || link == 0).then_some(Deed::Remind(what, When::At { day, minutes, exact, wake: wake > 0 })),
        Some(When::In(s)) if what.is_empty() => (link == 0).then_some(Deed::Timer(s)),
        Some(When::In(s)) => Some(Deed::Remind(what, When::In(s))),
        _ if what.is_empty() || wake > 0 || all_of(&r, NOTHING_SAID) => None,
        Some(When::On(day)) => Some(Deed::Todo(what, day)),
        _ => Some(Deed::Todo(what, Day::Any)),
    }
}
/// "Add buy milk to my to-do list", «ضيف اشتري لبن للقايمة».
fn listed(text: &str, w: &[&str]) -> Option<Deed> {
    let mut day = Day::Any;
    let mut without_day = |r: &mut &[&str]| {
        if let Some((When::On(d), k)) = when::last(r).filter(|(_, k)| *k < r.len()) {
            day = d;
            *r = &r[..r.len() - k];
            // "For tomorrow"
            *r = &r[..r.len() - ends(r, &["for"])];
        }
    };
    let task = begins(w, TASK);
    let mut r = &w[task.max(begins(w, ADD))..];
    if r.len() == w.len() {
        return None;
    }
    if task > 0 {
        r = &r[begins(r, &["to", "called"])..];
        without_day(&mut r);
    } else {
        // "To my list" and how many words that is, at the front of these or at their end.
        let front = |r: &[&str]| {
            let to = begins(r, &["to", "on", "in"]);
            let my = begins(&r[to..], &["my", "the"]);
            let list = begins(&r[to + my..], LIST);
            if to > 0 && list > 0 { to + my + list } else { begins(r, LIST_ARABIC) }
        };
        let end = |r: &[&str]| (1..=r.len().min(6)).rev().find(|n| front(&r[r.len() - n..]) == *n).unwrap_or(0);
        if end(r) == 0 && front(r) == 0 {
            without_day(&mut r);
        }
        let (a, b) = (end(r), front(r));
        match (a, b) {
            (0, 0) => return None,
            (0, b) => r = &r[b..],
            (a, _) => r = &r[..r.len() - a],
        }
        without_day(&mut r);
    }
    (!r.is_empty() && !all_of(r, NOTHING_SAID)).then(|| Deed::Todo(as_said(text, r), day))
}

/// Windows and where they go. Only with names there are.
fn window(w: &[&str], known: &dyn Fn(&str) -> bool, stop: &dyn Fn(&str) -> bool) -> Option<Move> {
    let name = |w: &[&str]| called(w, known);
    for (list, make) in [(MINIMIZE, Move::Minimize as fn(String) -> Move), (MAXIMIZE, Move::Maximize), (FRONT, Move::Front)] {
        let n = begins(w, list);
        if let Some(x) = (n > 0).then(|| name(&w[n..])).flatten() {
            return Some(make(x));
        }
    }
    // "Bring X to the front", «هات X قدام», "make X full screen": something in front of the name, and something behind it.
    let around = |front: &[&str], end: &[&str]| {
        let (a, b) = (begins(w, front), ends(w, end));
        (a > 0 && b > 0 && a + b < w.len()).then(|| name(&w[a..w.len() - b])).flatten()
    };
    if let Some(x) = around(&["bring", "هات", "هاتلي", "تجيب", "جيب", "جيبلي"], &["to the front", "forward", "up", "back up", "قدام", "قدامي", "لقدام"]) {
        return Some(Move::Front(x));
    }
    if let Some(x) = around(&["make", "خلي", "كبر"], &["full screen", "fullscreen", "maximized", "ملو الشاشه", "علي الشاشه كلها", "فل سكرين", "full size"]) {
        return Some(Move::Maximize(x));
    }
    let put = begins(w, PLACED);
    let r = &w[put..];
    // Two of them.
    let n = ends(r, TOGETHER);
    if n > 0 {
        let two = names(&r[..r.len() - n], known, stop)?;
        return if let [a, b] = &two[..] { Some(Move::Beside(a.clone(), b.clone())) } else { None };
    }
    let half = |r: &[&str]| {
        [(LEFT, Side::Left), (RIGHT, Side::Right)].into_iter().find_map(|(list, side)| {
            let n = ends(r, list);
            (n > 0).then(|| name(&r[..r.len() - n])).flatten().map(|x| (x, side))
        })
    };
    for i in 1..r.len() {
        let next = begins(&r[i..], NEXT_TO);
        if next > 0 && put > 0 {
            return name(&r[..i]).zip(name(&r[i + next..])).map(|(a, b)| Move::Beside(a, b));
        }
        let and = begins(&r[i..], AND);
        let glued = after_and(&r[i..]);
        let other = match &glued {
            _ if and > 0 => &r[i + and..],
            Some(v) => &v[..],
            None if stop(r[i - 1]) => &r[i..],
            None => continue,
        };
        if let Some(two) = half(&r[..i]).zip(half(&other[begins(other, PLACED)..])) {
            return beside(two.0, two.1);
        }
    }
    half(r).filter(|_| put > 0).map(|(x, side)| Move::Half(x, side))
}
fn beside(a: (String, Side), b: (String, Side)) -> Option<Move> {
    match (a.1, b.1) {
        (Side::Left, Side::Right) => Some(Move::Beside(a.0, b.0)),
        (Side::Right, Side::Left) => Some(Move::Beside(b.0, a.0)),
        _ => None,
    }
}

/// One order, out of the words of `text`. `known`: whether something on this computer, or a well known site, is called that.
/// `stop`: whether a comma follows a word.
fn one(text: &str, w: &[&str], known: &dyn Fn(&str) -> bool, stop: &dyn Fn(&str) -> bool) -> Option<Deed> {
    let w = manners(w);
    let deed = exactly(text, w, known, stop);
    // Once more without "real quick" and the like, but nothing is cut from a title. What he wants to be told was read
    // before that, with all its words.
    let n = ends(w, TAIL).max(ends(w, POLITE));
    if deed.is_some() || n == 0 || n >= w.len() || plays(w) > 0 || begins(w, SEARCH) > 0 {
        return deed;
    }
    one(text, &w[..w.len() - n], known, stop)
}
fn exactly(text: &str, w: &[&str], known: &dyn Fn(&str) -> bool, stop: &dyn Fn(&str) -> bool) -> Option<Deed> {
    if let Some((d, _)) = longest(w, WHOLE).filter(|(_, n)| *n == w.len()) {
        return Some(d);
    }
    if let Some(d) = radio(w).or_else(|| level(w)).or_else(|| shot(w)).or_else(|| timer(w)).or_else(|| note(text, w)) {
        return Some(d);
    }
    // They were read as far as they can be: "remind me every day" is not the name of anything.
    if begins(w, REMIND) > 0 || begins(w, WAKE_ME) > 0 {
        return None;
    }
    let rest = |n: usize| polite(&w[n..]);
    let music = |r: &[&str]| r.is_empty() || all_of(r, MUSIC);
    // What is playing already.
    for (list, deed) in [(PAUSE, Deed::Pause), (RESUME, Deed::Resume), (NEXT, Deed::Next), (PREVIOUS, Deed::Previous)] {
        let n = begins(w, list);
        if n > 0 && music(rest(n)) && !(rest(n).is_empty() && matches!(deed, Deed::Previous) && begins(w, &["last"]) == 1) {
            return Some(deed);
        }
    }
    // Only programs there are, and all of those that are named: "close it" says nothing.
    let n = begins(w, CLOSE);
    if n > 0 && n < w.len() {
        let r = rest(n);
        if let Some(name) = called(r, known) {
            return Some(Deed::Close(name));
        }
        if names(r, known, stop).is_some() {
            return Some(Deed::Close(r.join(" ")));
        }
    }
    if let Some(m) = window(w, known, stop) {
        return Some(Deed::Window(m));
    }
    let n = begins(w, PROGRAM);
    if n > 0 && n < w.len() {
        return Some(Deed::Open(rest(n).join(" ")));
    }
    let mut n = plays(w);
    // «هات» is "bring", and with a player behind it something to hear: «هات فيروز على اليوتيوب».
    if n == 0 && matches!(place(w).1, Some(On::Spotify | On::YouTube)) {
        n = begins(w, &["هات", "هاتلي"]);
    }
    // "play Me and Mrs Jones"
    if n == 2 && begins(w, &["play me and"]) > 0 {
        n = 1;
    }
    if n > 0 {
        let seen = begins(w, WATCH) > 0;
        // Not `rest`: what follows is a title, and "Just Dance" is one.
        let (r, on) = place(&w[n..]);
        let plain = polite(r);
        // Before the names: "play music" is not about the folder that is called Music. There is nothing to watch in it.
        if music(plain) {
            return Some(match on {
                _ if seen || plain.is_empty() && begins(w, &["listen to"]) + begins(w, WISHED) > 0 => return None,
                Some(On::YouTube) => Deed::Play("music".into(), On::YouTube),
                Some(On::Spotify) => Deed::ResumeSpotify,
                _ if !plain.is_empty() && all_of(plain, &["spotify"]) => Deed::ResumeSpotify,
                _ => Deed::Resume,
            });
        }
        if on.is_none() && all_of(plain, AT_HOME) {
            return None;
        }
        // "play Minecraft" starts the game.
        if on.is_none() && !seen && !r.is_empty() && known(&r.join(" ")) {
            return Some(Deed::Open(r.join(" ")));
        }
        let k = begins(r, SONG).max(begins(r, ANY_BY));
        let r = if k > 0 && k < r.len() { &r[k..] } else { r };
        let k = begins(r, ANY_OF);
        // «اغاني للاطفال» are songs for children and not by them.
        let whose = r.get(k).and_then(|x| x.strip_prefix('ل')).filter(|x| k > 0 && x.chars().count() > 2 && !x.starts_with('ل'));
        let r = &whose.map_or(r.to_vec(), |x| [&[x], &r[k + 1..]].concat());
        return Some(Deed::Play(r.join(" "), on.unwrap_or(if seen { On::YouTube } else { On::Spotify })));
    }
    // "google chrome" is a program, not a search for "chrome".
    if begins(w, &["google"]) > 0 && known(&w.join(" ")) {
        return Some(Deed::Open(w.join(" ")));
    }
    let n = begins(w, SEARCH);
    if n > 0 && n < w.len() {
        let named = begins(w, &["google"]) > 0;
        // "search YouTube for cats", and without the "for" where it cannot be a part of what is looked for.
        let r = rest(n);
        let bare = all_of(&w[..n], &["search"]);
        let front = [(&["youtube", "yt"][..], On::YouTube), (&["google", "the web", "the internet"], On::Google), (&["spotify"], On::Spotify)].into_iter().find_map(|(names, on)| {
            let k = begins(r, names);
            let f = if k > 0 { begins(&r[k..], &["for"]) } else { 0 };
            (k > 0 && r.len() > k + f && (f > 0 || bare && on == On::YouTube)).then_some((k + f, on))
        });
        let (r, on) = match front {
            Some((k, on)) => (&r[k..], Some(on)),
            None => place(r),
        };
        let on = on.unwrap_or(On::Google);
        return (!r.is_empty()).then(|| Deed::Search(as_said(text, r), if named { On::Google } else { on }));
    }
    let n = begins(w, OPEN);
    (n > 0 && n < w.len()).then(|| {
        let name = rest(n);
        let short = &name[..name.len() - ends(name, TAIL)];
        // "Open Chrome again", but "Open Say It Again" where that is a name.
        let name = if !short.is_empty() && !known(&name.join(" ")) && known(&short.join(" ")) { short } else { name };
        Deed::Open(name.join(" "))
    })
}

/// Everything that is to be done, in its order. Nothing at all if any part of it is not understood: half of an order is
/// worse than none. A single "open ..." is left to what reads it better.
pub fn read(text: &str, known: &dyn Fn(&str) -> bool) -> Option<Vec<Deed>> {
    // «واعمل تايمر» is "and set a timer": in Arabic the "and" is written onto the word behind it.
    let all: Vec<&str> = text.split_whitespace().collect();
    let (mut spaced, mut glued) = (String::new(), vec![]);
    for (i, w) in all.iter().enumerate() {
        spaced.push(' ');
        if let Some(r) = w.strip_prefix('و').filter(|r| i > 0 && r.chars().count() > 1) {
            let behind: Vec<&str> = [r].into_iter().chain(all[i + 1..].iter().copied()).take(6).flat_map(words).collect();
            if starts(&behind) {
                spaced += "و ";
                spaced += r;
                glued.push(r);
                continue;
            }
        }
        spaced += w;
    }
    let all = words(&spaced);
    let w = greeted(&all);
    // «عايز شغل» is somebody who wants work. Whoever wants music says «تشغل».
    let front = all.len() - w.len();
    if front > 0 && begins(w, &["شغل"]) > 0 && begins(&all[front - 1..], &["عايز", "عاوز", "عايزه", "عاوزه", "انا"]) > 0 {
        return None;
    }
    if off(w) {
        return Some(vec![Deed::Nothing]);
    }
    // Whether a comma or a full stop stands behind this word. The words are pieces of `spaced`.
    let stop = |w: &str| {
        let end = w.as_ptr() as usize - spaced.as_ptr() as usize + w.len();
        spaced[end..].trim_start_matches(['"', '\u{201d}']).starts_with([',', '.', ';', '،', '؛'])
    };
    let one = |w: &[&str]| one(&spaced, w, known, &stop);
    // Where an order can begin. It is asked for every word again and again, and what is asked about always goes on to the end.
    let begin: Vec<bool> = (0..w.len()).map(|i| starts(&w[i..])).collect();
    let total = w.len();
    // How many words part two orders in front of the word `i`: an "and" of so many, or only a comma.
    let parting = |w: &[&str], from: usize, i: usize| {
        // "Play In the End, turn the volume up": that one belongs to the title. "Open Spotify end, play Hello" has none.
        let titled = || {
            let w = greeted(&w[from..i]);
            plays(w) > 0 || begins(w, SEARCH) > 0
        };
        // "Open World's End, turn the volume up": a name.
        let named = || matches!(one(&w[from..=i]), Some(Deed::Open(x)) if known(&x));
        let n = if same(w[i], "end") && (same(w[i - 1], "the") || stop(w[i]) && (titled() || named())) { 0 } else { begins(&w[i..], AND) };
        let next = &w[(i + n).min(w.len())..];
        // "Then shut down" is no order that is carried out, but it is none that belongs to a title either.
        (!next.is_empty() && (n > 0 || stop(w[i - 1])) && (begin[total - next.len()] || begins(&w[i..], THEN) > 0 && begins(greeted(next), REFUSED) > 0)).then_some(n)
    };
    // Where the next order after an "and" begins, if there is one.
    let next = |w: &[&str]| (1..w.len()).find(|&j| parting(w, 0, j).is_some());
    // "Open Spotify play Hello", in one breath: it was a name in front, and there is something to play or to look for.
    let hurried = |w: &[&str], from: usize, i: usize| {
        i > from + 1
            && (begins(&w[i..], PLAY) > 0 || begins(&w[i..], SEARCH) > 0)
            && matches!(one(&w[from..i]), Some(Deed::Open(x)) if known(&x) && which(&words(&x)) != Some(On::Google))
            && matches!(one(&w[i..i + next(&w[i..]).unwrap_or(w.len() - i)]), Some(Deed::Play(..) | Deed::Search(..) | Deed::Resume | Deed::ResumeSpotify))
    };
    // An "and" parts two orders only where another order begins. "Rock and Roll" stays whole.
    let (mut parts, mut from, mut i) = (vec![], 0, 1);
    while i < w.len() {
        let part = parting(w, from, i);
        let n = part.unwrap_or(0);
        let two = i > from && (part.is_some() || hurried(w, from, i)) && {
            let rest = &w[i + n..];
            let rest = &rest[..next(rest).unwrap_or(rest.len())];
            let (after, bare) = (one(rest), manners(rest));
            let before = one(&w[from..i]);
            // What may go on with words that start an order.
            let goes_on = |d: &Deed| match d {
                Deed::Open(x) => known(x),
                // A comma alone is not enough for these: "Thank U, Next", "Awesome Mix, Volume 1". "Next song" and
                // "volume 10%" are nobody's title.
                // Not even with "song" behind it.
                Deed::Next if n == 0 && same(bare[0], "next") && ends(&w[from..i], &["thank u", "thank you"]) > 0 => false,
                Deed::Next | Deed::Previous | Deed::Pause | Deed::Resume => n > 0 || bare.len() > 1,
                Deed::Volume(v) => n > 0 || *v > 10 || !matches!(bare, [a, b] if same(a, "volume") && !b.ends_with('%')),
                Deed::Play(..) => begins(bare, SOFT) == 0 || begins(bare, &["put on"]) > 0,
                _ => true,
            };
            match before {
                // A title may go on with a word that starts an order: "Set Fire to the Rain", "Take the Money and Run". And
                // so may what is looked for: "ready, set, go".
                Some(Deed::Play(..) | Deed::Search(..)) => match after {
                    // "Play Drake then pause after ten minutes" has two orders in it, and one of them was not understood.
                    None | Some(Deed::Open(_)) if begins(&w[i..], THEN) > 0 && !after.as_ref().is_some_and(goes_on) => return None,
                    d => d.as_ref().is_some_and(goes_on),
                },
                // What he wants to be told goes on in the same way: "remind me to go home and turn off the music". Only
                // where its time was said before, and none is said behind, a new order begins.
                Some(Deed::Remind(..)) => after.as_ref().is_some_and(goes_on) && when::last(rest).is_none(),
                Some(Deed::Todo(..)) if begins(manners(&w[from..i]), REMIND) > 0 => false,
                // Half of an order is not carried out.
                Some(_) => true,
                None => false,
            }
        };
        if two {
            parts.push(&w[from..i]);
            from = i + n;
            i = from + 1;
        } else {
            i += 1;
        }
    }
    parts.push(&w[from..]);
    let mut out: Vec<Deed> = vec![];
    for p in parts {
        let mut d = one(p)?;
        let bare = manners(p);
        // "Open Chrome, YouTube and Spotify", «شغل كروم ويوتيوب»
        if let Deed::Open(name) | Deed::Play(name, _) = &d {
            let n = begins(bare, OPEN).max(begins(bare, PLAY));
            if let Some(several) = names(polite(&bare[n..]), known, &stop).filter(|v| n > 0 && v.len() > 1 && !known(name)) {
                out.extend(several.into_iter().map(Deed::Open));
                continue;
            }
        }
        if let Deed::Close(name) = &d {
            let n = begins(bare, CLOSE);
            if let Some(several) = names(polite(&bare[n..]), known, &stop).filter(|v| n > 0 && v.len() > 1 && !known(name)) {
                out.extend(several.into_iter().map(Deed::Close));
                continue;
            }
        }
        // "Open YouTube and search for cats" is one thing.
        if let Some(Deed::Open(before)) = out.last() {
            let on = which(&words(before));
            let named = place(bare).1.is_some();
            let playing = plays(bare) > 0;
            // "Open YouTube and play it": there is nothing yet that "it" could be. Spotify goes on with what it had.
            if on != Some(On::Spotify) && matches!(d, Deed::Resume) && all_of(bare, &["play it", "شغلها", "شغله"]) {
                return None;
            }
            match (&mut d, on) {
                // "Open Spotify and play music" goes on there, and nowhere else.
                (x @ (Deed::Resume | Deed::ResumeSpotify), Some(On::Spotify)) => {
                    *x = Deed::ResumeSpotify;
                    out.pop();
                }
                (x @ Deed::Resume, Some(On::YouTube)) if playing => {
                    *x = Deed::Play("music".into(), On::YouTube);
                    out.pop();
                }
                (Deed::Play(_, at), Some(on)) if !named && on != On::Google => {
                    *at = on;
                    out.pop();
                }
                (Deed::Search(_, at), Some(on)) if !named => {
                    *at = on;
                    out.pop();
                }
                (Deed::Play(_, at) | Deed::Search(_, at), Some(on)) if *at == on => {
                    out.pop();
                }
                _ => {}
            }
        }
        // "Put Chrome on the left and put Claude on the right" is one thing too.
        if let (Some(Deed::Window(Move::Half(a, x))), Deed::Window(Move::Half(b, y))) = (out.last(), &d) {
            if let Some(two) = beside((a.clone(), *x), (b.clone(), *y)) {
                out.pop();
                d = Deed::Window(two);
            }
        }
        out.push(d);
    }
    // Where it parted nothing after all, it goes back onto its word.
    for d in &mut out {
        if let Deed::Play(t, _) | Deed::Search(t, _) | Deed::Remind(t, _) | Deed::Todo(t, _) = d {
            for r in &glued {
                *t = t.replace(&format!(" و {r}"), &format!(" و{r}"));
            }
        }
    }
    // A song starts only some seconds after it was asked for. What would stop it or take its place cannot follow it.
    if let Some(i) = out.iter().position(|d| matches!(d, Deed::Play(..))) {
        let undoes = |d: &Deed| matches!(d, Deed::Play(..) | Deed::Pause | Deed::Resume | Deed::ResumeSpotify | Deed::Replay | Deed::Next | Deed::Previous | Deed::Search(_, On::Spotify));
        if out[i + 1..].iter().any(undoes) {
            return None;
        }
    }
    match &out[..] {
        // "Go to Chrome" is about its window. One of several stays an "open", which brings it up as well.
        [Deed::Open(_)] => {
            let w = manners(w);
            let n = begins(w, GO);
            (n > 0).then(|| called(&w[n..], known)).flatten().map(|x| vec![Deed::Window(Move::Front(x))])
        }
        _ => Some(out),
    }
}
/// Whether all of it says "never mind", also twice: «خلاص مش مهم».
fn off(w: &[&str]) -> bool {
    let mut w = polite(w);
    let some = !w.is_empty();
    while !w.is_empty() {
        let n = begins(w, NOTHING);
        if n == 0 {
            return false;
        }
        w = &w[n..];
    }
    some
}
/// What an order begins with. A single word of `WHOLE` may be anything: "The Sound and Silence".
const FRONTS: &[&[&str]] = &[OPEN, CLOSE, OFF, PROGRAM, PLAY, WATCH, WISHED, SEARCH, PAUSE, RESUME, NEXT, TIMER, REMIND, WAKE_ME, MINIMIZE, MAXIMIZE, FRONT, BEGIN];
/// The first words of all of these. Every word of a sentence is asked whether an order begins with it, and most do not.
static FIRST: LazyLock<HashSet<String>> = LazyLock::new(|| {
    let whole = WHOLE.iter().flat_map(|w| w.1).filter(|p| p.contains(' '));
    FRONTS.iter().copied().flatten().chain(whole).filter_map(|p| p.split_whitespace().next()).map(low).collect()
});
/// Whether an order can begin here.
fn starts(w: &[&str]) -> bool {
    let w = greeted(w);
    w.first().is_some_and(|x| FIRST.contains(&low(x))) && (FRONTS.iter().any(|l| begins(w, l) > 0) || longest(w, WHOLE).is_some_and(|(_, n)| n > 1))
        // «قلل الإضاءة»
        || (2..=3.min(w.len())).any(|n| level(&w[..n]).is_some())
}
/// Whether this may just as well have been said to somebody else, though it reads like something to play or to look for:
/// "Let's play football", "Can you play the guitar?", «شغلي تعبني». With a player or an artist in it, it was meant. For
/// what was heard; whoever types means it.
pub fn chatty(text: &str) -> bool {
    let all = words(text);
    let w = greeted(&all);
    let front = all.len() - w.len();
    let players = ["spotify", "youtube", "yt", "google", "سبوتيفاي", "يوتيوب", "جوجل"];
    if bare(&all).iter().any(|x| players.iter().any(|p| same(p, x))) || w.iter().skip(1).any(|x| same(x, "by")) {
        return false;
    }
    let asks = text.trim_end().ends_with(['?', '؟']);
    let hopes = (0..front).any(|i| begins(&all[i..], &["lets", "i want to", "i wanna", "i need to", "i'd like to", "i would like to"]) > 0);
    asks || hopes || begins(w, &["put on", "look for", "look up", "find me", "listen to", "watch", "i want to hear", "i wanna hear", "i'd like to hear", "i need to hear", "let me hear", "دور علي", "شغلي", "اتفرج علي"]) > 0
}
/// Whether the end of it is missing: "set a timer for one hour and". Such a one is not carried out by itself.
pub fn unfinished(text: &str) -> bool {
    let w = words(text);
    w.len() > 1 && ends(&w, &["and", "then", "by", "for", "to", "the", "a", "an", "at", "of", "about", "و", "وبعدين", "بعدين", "علي", "عن", "الساعه"]) > 0
}
/// Whether somebody corrected himself in the middle of it: "play Hello, no wait". The row is shown and waits.
pub fn doubtful(text: &str) -> bool {
    let all = words(text);
    let w = greeted(&all);
    if off(w) {
        return false;
    }
    if all_of(polite(w), &["hide everything", "hide all windows"]) {
        return true;
    }
    // A title may begin with one of these: "play Never Mind by Nirvana", also behind "open Spotify and".
    let title = |i: usize| {
        let n = plays(&w[i..]).max(begins(&w[i..], SEARCH));
        (n > 0).then(|| i + n + begins(&w[i + n..], SONG))
    };
    let titles: Vec<usize> = (0..w.len()).filter_map(title).collect();
    // «بس متشغلش حاجة»: "but don't".
    let but_not = |i: usize| same(w[i], "بس") && w.get(i + 1).is_some_and(|x| x.starts_with('م') && x.ends_with('ش'));
    (0..w.len()).any(|i| !titles.contains(&i) && begins(&w[i..], DOUBT) > 0 || but_not(i))
}
/// Whether it asks for something that is only for his own hand: "delete ...", "shut down". Only a line of help comes of it.
pub fn refused(text: &str) -> bool {
    let all = words(text);
    let w = greeted(&all);
    begins(w, REFUSED) > 0 && longest(w, WHOLE).is_none_or(|(_, n)| n < polite(w).len())
}
/// Which title and which artist may be meant. "Stand by Me" has no artist called Me, or maybe it has.
pub fn songs(said: &str) -> Vec<(String, Option<String>)> {
    let w: Vec<&str> = said.split_whitespace().collect();
    let mut out: Vec<(String, Option<String>)> = (1..w.len().saturating_sub(1))
        .rev()
        .filter(|&i| ["by", "from", "بتاعه", "بتاع", "ل"].contains(&low(w[i]).as_str()))
        .map(|i| (w[..i].join(" "), Some(w[i + 1..].join(" "))))
        .collect();
    // «تملي معاك لعمرو دياب»: "of" is written onto the name.
    out.extend((1..w.len()).rev().filter_map(|i| {
        let name = w[i].strip_prefix('ل').filter(|n| n.chars().count() >= 3)?;
        Some((w[..i].join(" "), Some([&[name], &w[i + 1..]].concat().join(" "))))
    }));
    out.push((said.to_string(), None));
    out
}

#[cfg(test)]
mod tests {
    use super::{Deed::*, On::*, *};

    fn known(n: &str) -> bool {
        ["minecraft", "roblox", "claude", "spotify", "youtube", "chrome", "calculator"].contains(&low(n).as_str())
    }
    fn is(text: &str, want: &[Deed]) {
        assert_eq!(read(text, &known).as_deref(), Some(want), "{text}");
    }
    fn not(text: &str) {
        assert_eq!(read(text, &known), None, "{text}");
    }

    #[test]
    fn his_own_example() {
        let song = Play("Through the wire by kanye west".into(), Spotify);
        is("Open spotify and play Through the wire by kanye west.", &[song.clone()]);
        is("Hey Jarvis, open Spotify, and play Through the wire by kanye west", &[song.clone()]);
        is("can you please play Through the wire by kanye west on spotify for me", &[song.clone()]);
        is("play the song Through the wire by kanye west", &[song]);
        assert_eq!(songs("Through the wire by kanye west")[0], ("Through the wire".into(), Some("kanye west".into())));
    }
    #[test]
    fn songs_keep_their_names() {
        is("play Rock and Roll by Led Zeppelin", &[Play("Rock and Roll by Led Zeppelin".into(), Spotify)]);
        is("play Stand by Me by Ben E. King", &[Play("Stand by Me by Ben E King".into(), Spotify)]);
        is("play Pause by Pitbull", &[Play("Pause by Pitbull".into(), Spotify)]);
        is("play Blinding Lights on YouTube", &[Play("Blinding Lights".into(), YouTube)]);
        is("open youtube and play Blinding Lights", &[Play("Blinding Lights".into(), YouTube)]);
        assert_eq!(songs("Stand by Me by Ben E King")[0].0, "Stand by Me");
        assert_eq!(songs("Stand by Me").last().unwrap(), &("Stand by Me".to_string(), None));
    }
    #[test]
    fn a_game_is_started() {
        not("play minecraft please");
        is("pause the music and play minecraft", &[Pause, Open("minecraft".into())]);
    }
    #[test]
    fn several_things() {
        is("pause the music and open Claude", &[Pause, Open("Claude".into())]);
        is("open chrome and set a timer for ten minutes", &[Open("chrome".into()), Timer(600)]);
        is("open youtube and search for minecraft redstone tutorial", &[Search("minecraft redstone tutorial".into(), YouTube)]);
        is("open claude, then play Stronger by Kanye West and turn the volume down to 30%", &[Open("claude".into()), Play("Stronger by Kanye West".into(), Spotify), Volume(30)]);
        // Half of an order is not carried out.
        not("play music and set the house on fire please");
    }
    #[test]
    fn what_plays() {
        for (t, d) in [("pause", Pause), ("stop the music", Pause), ("resume", Resume), ("play", Resume), ("play some music", Resume), ("next song", Next), ("skip this song", Next), ("skip", Next), ("previous song", Previous)] {
            is(t, &[d]);
        }
        is("stop", &[Pause]);
    }
    #[test]
    fn the_volume() {
        for (t, d) in [("volume 30", Volume(30)), ("set the volume to thirty percent", Volume(30)), ("turn the volume up to twenty five", Volume(25)), ("volume to half", Volume(50)), ("volume one hundred", Volume(100)), ("turn it up", Louder(10)), ("turn the volume down", Louder(-10)), ("mute", Mute(true)), ("unmute", Mute(false))] {
            is(t, &[d]);
        }
        not("volume 300");
    }
    #[test]
    fn timers() {
        for (t, s) in [("set a timer for ten minutes", 600), ("timer 5 min", 300), ("set a 10 minute timer", 600), ("set a timer for an hour and a half", 5400), ("timer for half an hour", 1800), ("set a timer for one hour and twenty minutes", 4800), ("timer 90 seconds", 90), ("remind me in 1h 20m", 4800), ("set a timer for twenty-five minutes", 1500)] {
            is(t, &[Timer(s)]);
        }
        for t in ["set a timer", "set a timer for ten bananas", "timer for 40 hours", "timer 0 minutes"] {
            not(t);
        }
    }
    #[test]
    fn searching() {
        is("search youtube for funny cats", &[Search("funny cats".into(), YouTube)]);
        is("google the weather in lisbon", &[Search("the weather in lisbon".into(), Google)]);
        is("search for rust tutorials on youtube", &[Search("rust tutorials".into(), YouTube)]);
        is("look up best keyboards", &[Search("best keyboards".into(), Google)]);
    }
    #[test]
    fn arabic() {
        is("افتح سبوتيفاي وشغل تملي معاك", &[Play("تملي معاك".into(), Spotify)]);
        is("شغل تملي معاك على يوتيوب", &[Play("تملي معاك".into(), YouTube)]);
        is("لو سمحت وقف الأغنية", &[Pause]);
        is("تايمر ١٠ دقايق", &[Timer(600)]);
        is("وطي الصوت", &[Louder(-10)]);
        is("خلي الصوت على ٣٠", &[Volume(30)]);
    }
    #[test]
    fn a_name_that_begins_with_google_is_not_a_search() {
        let known = |n: &str| ["google chrome", "google drive", "google maps", "claude"].contains(&low(n).as_str());
        for t in ["google chrome", "google maps", "google chrome please", "i want google chrome"] {
            assert_eq!(read(t, &known), None, "{t}");
        }
        assert_eq!(read("open claude and google chrome", &known), Some(vec![Open("claude".into()), Open("google chrome".into())]));
        assert_eq!(read("google drive and mute", &known), Some(vec![Open("google drive".into()), Mute(true)]));
        assert!(googles("please google cats") && !googles("search google for cats"));
    }
    #[test]
    fn polite_words_stay_in_a_title() {
        for title in ["just dance", "don't stop me now", "hey jude by the beatles", "thank you by dido", "i want it that way by backstreet boys", "i want to break free by queen", "just the way you are by bruno mars", "please please me by the beatles", "thank you", "wait for me"] {
            is(&format!("play {title}"), &[Play(title.into(), Spotify)]);
        }
        is("play hello please", &[Play("hello".into(), Spotify)]);
        is("please play hello on youtube thanks", &[Play("hello".into(), YouTube)]);
        is("play me and mrs jones by billy paul", &[Play("me and mrs jones by billy paul".into(), Spotify)]);
        is("play song 2 by blur", &[Play("song 2 by blur".into(), Spotify)]);
        is("play a song for you by donny hathaway", &[Play("a song for you by donny hathaway".into(), Spotify)]);
        is("play me Hello", &[Play("Hello".into(), Spotify)]);
    }
    #[test]
    fn music_is_not_a_folder_where_a_player_is_named() {
        let known = |n: &str| ["music", "spotify", "youtube"].contains(&low(n).as_str());
        let is = |t: &str, want: &[Deed]| assert_eq!(read(t, &known).as_deref(), Some(want), "{t}");
        for t in ["open spotify and play music", "open spotify and play some music", "play music on spotify", "open spotify and resume"] {
            is(t, &[ResumeSpotify]);
        }
        for t in ["open youtube and play music", "play music on youtube", "open youtube and play some music"] {
            is(t, &[Play("music".into(), YouTube)]);
        }
        is("play music", &[Resume]);
    }
    #[test]
    fn a_song_or_something_is_not_a_title() {
        for t in ["play a song", "play something", "play me something", "play anything", "شغل اي اغنية", "شغل حاجة"] {
            is(t, &[Resume]);
        }
        for t in ["play previous song", "play last song", "play previous"] {
            is(t, &[Previous]);
        }
        is("play last christmas", &[Play("last christmas".into(), Spotify)]);
    }
    #[test]
    fn and_in_a_title_stays_in_it() {
        for title in ["hit and run", "take the money and run by steve miller band", "hello and set fire to the rain by adele"] {
            is(&format!("play {title}"), &[Play(title.into(), Spotify)]);
        }
        is("open youtube and play hit and run", &[Play("hit and run".into(), YouTube)]);
    }
    #[test]
    fn nothing_follows_a_song_that_would_undo_it() {
        for t in ["play hello by adele and then play someone like you by adele", "play lofi and then pause", "play drake then next song", "play hello and search spotify for adele"] {
            not(t);
        }
        is("pause and play hello", &[Pause, Play("hello".into(), Spotify)]);
    }
    #[test]
    fn egyptian_orders() {
        is("افتح اليوتيوب وشغل تملي معاك", &[Play("تملي معاك".into(), YouTube)]);
        is("شغل فيروز على اليوتيوب", &[Play("فيروز".into(), YouTube)]);
        is("شغل فيروز ع سبوتيفاي", &[Play("فيروز".into(), Spotify)]);
        for t in ["شغل برنامج وورد", "شغل لعبة ماينكرافت", "شغل برنامج كلود"] {
            not(t);
        }
        is("وقف الأغنية وشغل برنامج كلود", &[Pause, Open("كلود".into())]);
        let known = |n: &str| n == "كروم";
        assert_eq!(read("شغل لي كروم", &known), None);
        for (t, s) in [("تايمر ربع ساعة", 900), ("فكرني بعد ربع ساعة", 900), ("تايمر تلت ساعة", 1200), ("تايمر نص ساعة", 1800), ("تايمر ساعة ونص", 5400), ("تايمر ساعة وربع", 4500), ("تايمر ساعتين", 7200), ("تايمر ساعتين ونص", 9000), ("تايمر دقيقتين", 120)] {
            is(t, &[Timer(s)]);
        }
        is("خلي الصوت نص", &[Volume(50)]);
        is("خلي الصوت ربع", &[Volume(25)]);
        is("علي الصوت ١٠", &[Louder(10)]);
        assert_eq!(songs("تملي معاك لعمرو دياب")[0], ("تملي معاك".into(), Some("عمرو دياب".into())));
    }
    #[test]
    fn so_much_louder_is_not_that_loud() {
        for (t, d) in [("volume up 10", Louder(10)), ("increase volume 10", Louder(10)), ("raise the volume 10", Louder(10)), ("turn the volume up 20", Louder(20)), ("turn the volume up by 10", Louder(10)), ("turn the volume down 10%", Louder(-10)), ("volume down 10", Louder(-10)), ("increase the volume to 50", Volume(50)), ("turn the volume down to 20", Volume(20))] {
            is(t, &[d]);
        }
        not("change the volume by 10");
    }
    #[test]
    fn timers_as_they_are_typed() {
        for (t, s) in [("timer 1.5 hours", 5400), ("timer 1h30m", 5400), ("set a timer 10 minutes", 600), ("set a timer to 5 minutes", 300), ("start timer 10 min", 600), ("timer 10", 600), ("set a 10-minute timer", 600)] {
            is(t, &[Timer(s)]);
        }
    }
    #[test]
    fn a_search_keeps_its_signs() {
        is("google 10 - 3", &[Search("10 - 3".into(), Google)]);
        is("google 6 * 7", &[Search("6 * 7".into(), Google)]);
        is("search for \"through the wire\"", &[Search("\"through the wire\"".into(), Google)]);
        is("open claude and search for 100 / 4.", &[Open("claude".into()), Search("100 / 4".into(), Google)]);
    }
    #[test]
    fn a_comma_parts_two_orders() {
        let song = Play("Through the Wire by Kanye West".into(), Spotify);
        is("Open Spotify, play Through the Wire by Kanye West.", &[song.clone()]);
        is("Open Spotify. Play Through the Wire by Kanye West", &[song.clone()]);
        is("Open Spotify play Through the Wire by Kanye West", &[song.clone()]);
        is("open spotify end Play Through the Wire by Kanye West", &[song]);
        is("Play Hello by Adele, turn the volume up", &[Play("Hello by Adele".into(), Spotify), Louder(10)]);
        is("Open Claude, set a timer for ten minutes, and turn the volume down.", &[Open("Claude".into()), Timer(600), Louder(-10)]);
        is("open youtube, search for funny cats", &[Search("funny cats".into(), YouTube)]);
        is("open youtube search for funny cats", &[Search("funny cats".into(), YouTube)]);
        // A comma in a title is one in a title.
        for title in ["Run, Baby, Run", "Stop, Look, Listen", "Hello, Goodbye by The Beatles", "The End"] {
            is(&format!("play {title}"), &[Play(title.replace(',', ""), Spotify)]);
        }
        is("search for salt, pepper and oil", &[Search("salt, pepper and oil".into(), Google)]);
        let known = |n: &str| ["google", "spotify"].contains(&low(n).as_str());
        assert_eq!(read("open google play books", &known), None);
    }
    #[test]
    fn a_comma_in_a_title_parts_nothing() {
        is("play thank u, next", &[Play("thank u next".into(), Spotify)]);
        is("Play Thank U, Next by Ariana Grande", &[Play("Thank U Next by Ariana Grande".into(), Spotify)]);
        is("Play Awesome Mix, Volume 1", &[Play("Awesome Mix Volume 1".into(), Spotify)]);
        is("Play Hello, volume 40", &[Play("Hello".into(), Spotify), Volume(40)]);
        is("Play In the End, turn the volume up", &[Play("In the End".into(), Spotify), Louder(10)]);
        is("Play In the End and turn the volume up", &[Play("In the End".into(), Spotify), Louder(10)]);
        is("play See You Again by Tyler, the Creator", &[Play("See You Again by Tyler the Creator".into(), Spotify)]);
        is("play September by Earth, Wind & Fire", &[Play("September by Earth Wind & Fire".into(), Spotify)]);
        is("شغل وحشتيني لعمرو دياب", &[Play("وحشتيني لعمرو دياب".into(), Spotify)]);
        is("شغل انا وانت", &[Play("انا وانت".into(), Spotify)]);
        // Nor in what is looked for.
        for t in ["thank u, next", "flights to Dubai, show me cheap ones"] {
            is(&format!("search for {t}"), &[Search(t.into(), Google)]);
        }
        is("Search youtube for ready, set, go", &[Search("ready, set, go".into(), YouTube)]);
        is("ابحث عن ازاي افتح متجر واعمل اعلانات", &[Search("ازاي افتح متجر واعمل اعلانات".into(), Google)]);
        is("search for cats and set a timer for ten minutes", &[Search("cats".into(), Google), Timer(600)]);
        is("Play Thank U, Next please", &[Play("Thank U Next".into(), Spotify)]);
        is("Play Thank U, Next on Spotify", &[Play("Thank U Next".into(), Spotify)]);
        is("Play Thank U, Next song", &[Play("Thank U Next song".into(), Spotify)]);
        is("Search YouTube for Thank U, Next song", &[Search("Thank U, Next song".into(), YouTube)]);
        is("Search for cats, next song", &[Search("cats".into(), Google), Next]);
        is("Play Thank U, Next and turn the volume up", &[Play("Thank U Next".into(), Spotify), Louder(10)]);
        is("Play World's End, turn the volume up", &[Play("World's End".into(), Spotify), Louder(10)]);
        is("Open Spotify and play In the End, turn the volume up", &[Play("In the End".into(), Spotify), Louder(10)]);
    }
    #[test]
    fn an_order_behind_a_comma_is_one() {
        is("Search for pasta recipes, play some music.", &[Search("pasta recipes".into(), Google), Resume]);
        is("Search for cats on YouTube, pause the music.", &[Search("cats".into(), YouTube), Pause]);
        is("ابحث عن مطاعم، وقف الأغنية", &[Search("مطاعم".into(), Google), Pause]);
        for (t, v) in [("volume 10%", 10), ("volume to 10", 10), ("volume 5 percent", 5), ("set the volume to 5", 5), ("volume 40", 40)] {
            is(&format!("Play Hello by Adele, {t}."), &[Play("Hello by Adele".into(), Spotify), Volume(v)]);
            is(&format!("Search for cats, {t}"), &[Search("cats".into(), Google), Volume(v)]);
        }
        // It would be stopped before it has begun, so nothing is done at all.
        for t in ["Play Hello, pause the music", "Play Hello by Adele on Spotify, next song"] {
            assert_eq!(read(t, &|_| false), None, "{t}");
        }
        // An "and" that was heard as "end", with a pause behind it. Unless that is what it is called.
        let known = |n: &str| ["world's end", "spotify"].contains(&n.to_lowercase().as_str());
        assert_eq!(read("Open World's End, turn the volume up", &known), Some(vec![Open("World's End".into()), Louder(10)]));
        assert_eq!(read("Open Spotify end, turn the volume up", &known), Some(vec![Open("Spotify".into()), Louder(10)]));
        is("Open Spotify end, play Hello by Adele.", &[Play("Hello by Adele".into(), Spotify)]);
        is("Open Chrome end. Set a timer for ten minutes.", &[Open("Chrome".into()), Timer(600)]);
        is("Play Hello by Adele end turn the volume up", &[Play("Hello by Adele".into(), Spotify), Louder(10)]);
    }
    #[test]
    fn in_one_breath() {
        let known = |n: &str| ["spotify", "youtube", "claude"].contains(&low(n).as_str());
        for t in ["Open Spotify play some music", "open spotify play music", "Open Spotify, play some music."] {
            assert_eq!(read(t, &known), Some(vec![ResumeSpotify]), "{t}");
        }
    }
    #[test]
    fn an_arabic_and_is_part_of_the_word() {
        is("شغل فيروز واعمل تايمر ١٠ دقايق", &[Play("فيروز".into(), Spotify), Timer(600)]);
        is("شغل فيروز ووطي الصوت", &[Play("فيروز".into(), Spotify), Louder(-10)]);
        is("شغل فيروز وعلي الصوت", &[Play("فيروز".into(), Spotify), Louder(10)]);
        is("شغل فيروز وخلي الصوت ٣٠", &[Play("فيروز".into(), Spotify), Volume(30)]);
        is("افتح يوتيوب وابحث عن قطط", &[Search("قطط".into(), YouTube)]);
        is("افتح كلود، شغل فيروز على يوتيوب", &[Open("كلود".into()), Play("فيروز".into(), YouTube)]);
        // Neither «وعلى» alone nor a title is one.
        is("شغل قلبي وعلى بابك", &[Play("قلبي وعلى بابك".into(), Spotify)]);
        is("شغل انا وليلى", &[Play("انا وليلى".into(), Spotify)]);
    }
    #[test]
    fn asked_politely_in_egypt() {
        is("ممكن تفتح سبوتيفاي وتشغل تملي معاك", &[Play("تملي معاك".into(), Spotify)]);
        is("ممكن تشغل تملي معاك لعمرو دياب", &[Play("تملي معاك لعمرو دياب".into(), Spotify)]);
        is("انا عايزك تشغللي فيروز على يوتيوب", &[Play("فيروز".into(), YouTube)]);
        is("ممكن توطي الصوت", &[Louder(-10)]);
        is("ممكن تعمل تايمر ربع ساعة", &[Timer(900)]);
        is("ممكن توقف الأغنية", &[Pause]);
        is("وقف الأغنية وتشغل برنامج كلود", &[Pause, Open("كلود".into())]);
    }
    #[test]
    fn louder_and_music_in_other_words() {
        for (t, d) in [("raise the volume", Louder(10)), ("increase the volume please", Louder(10)), ("lower the sound", Louder(-10)), ("decrease volume", Louder(-10)), ("start the music", Resume), ("start music", Resume), ("jarvis pause", Pause)] {
            is(t, &[d]);
        }
        is("start playing Hello by Adele", &[Play("Hello by Adele".into(), Spotify)]);
        not("start spotify");
        not("set the volume");
    }
    #[test]
    fn what_was_said_to_somebody_else() {
        for t in [
            "Let's play football", "Can you play the guitar?", "I want to play outside", "Put on your shoes", "Look for your keys", "I wanna play", "شغلي تعبني أوي النهارده", "دور على مفاتيحك", "Hey Jarvis, can you play tennis?",
        ] {
            assert!(chatty(t), "{t}");
        }
        for t in [
            "Can you play Hello by Adele?", "Let's open Spotify and play Hello", "Can you play Hello on YouTube?", "Play Hello", "play football", "ممكن تشغل فيروز", "عايزك تشغل فيروز", "شغل فيروز", "شغلي فيروز على يوتيوب", "look for cats on google", "", "play",
            "Open Spotify and play Through the wire by kanye west.",
        ] {
            assert!(!chatty(t), "{t}");
        }
        for t in ["انا عايز شغل", "عايز شغل كويس", "عاوز شغل"] {
            not(t);
        }
        is("عايزك تشغل فيروز", &[Play("فيروز".into(), Spotify)]);
    }
    #[test]
    fn the_end_is_missing() {
        for t in ["Open Spotify and.", "Set a timer for one hour and", "play Through the Wire by", "turn the volume up to", "افتح سبوتيفاي و", "دور على"] {
            assert!(unfinished(t), "{t}");
        }
        for t in ["Open Spotify and play", "turn it up", "turn the lights on", "and", "", "وطي الصوت", "play Stand by Me"] {
            assert!(!unfinished(t), "{t}");
        }
    }
    #[test]
    fn other_talk_does_nothing() {
        for t in ["", "open chrome", "what a nice day", "how do i play the guitar", "what is a timer", "i love this song", "the volume of a sphere", "delete all my files", "next week we travel", "last night was fun"] {
            not(t);
        }
    }
}
