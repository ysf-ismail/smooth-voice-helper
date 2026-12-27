//! A song that was asked for. On YouTube the first video its own search finds is opened. In Spotify its search is opened,
//! and the play button of the song is pressed the way a screen reader would press it: no key is sent, and the mouse stays
//! where it is. All of it happens on a thread of its own, and a newer order ends an older one.
use crate::util::{self, hwnd, process_path};
use crate::web;
use smooth_core::search::{encode, fold, mark};
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};
use std::sync::mpsc::channel;
use std::time::{Duration, Instant};
use windows::core::BOOL;
use windows::Win32::Foundation::{HWND, LPARAM};
use windows::Win32::System::Com::*;
use windows::Win32::System::Threading::{GetCurrentThread, SetThreadPriority, THREAD_PRIORITY_BELOW_NORMAL};
use windows::Win32::System::Variant::VARIANT;
use windows::Win32::UI::Accessibility::*;
use windows::Win32::UI::WindowsAndMessaging::{EnumWindows, GetForegroundWindow, GetWindowThreadProcessId, IsWindowVisible};

/// Which order is the newest one.
static ORDER: AtomicU32 = AtomicU32::new(0);
fn order() -> u32 {
    ORDER.fetch_add(1, Relaxed).wrapping_add(1)
}
fn newest(me: u32) -> bool {
    ORDER.load(Relaxed) == me
}
/// Whatever is still being looked for is not wanted any more.
pub fn stop() {
    order();
}

pub fn results_page(song: &str) -> String {
    format!("https://www.youtube.com/results?search_query={}", encode(song))
}
/// The first video, or the page with all of them where none can be told, in the browser from the settings (`util::open_web`).
pub fn youtube(song: &str, browser: &str) {
    let (me, results, browser) = (order(), results_page(song), browser.to_string());
    util::thread("player", move || {
        let (tx, rx) = channel();
        let url = results.clone();
        util::thread("lookup", move || {
            let page = web::fetch(&url, 6 << 20, |_| {}).unwrap_or_default();
            let _ = tx.send(first_video(&String::from_utf8_lossy(&page)).map(|v| format!("https://www.youtube.com/watch?v={v}")));
        });
        // On a slow line the page with the results is better than nothing for half a minute. A late answer is dropped.
        let video = rx.recv_timeout(Duration::from_secs(4)).ok().flatten();
        if newest(me) {
            util::open_web(&video.unwrap_or(results), &browser);
        }
    });
}
/// The first video of a results page that is neither an advertisement nor a short.
pub fn first_video(page: &str) -> Option<&str> {
    const VIDEO: &str = r#""videoRenderer":{"videoId":""#;
    const AD: &str = r#""adSlotRenderer":"#;
    let ads: Vec<(usize, usize)> = page.match_indices(AD).map(|(i, _)| (i, i + AD.len() + object(&page[i + AD.len()..]))).collect();
    page.match_indices(VIDEO).filter(|(i, _)| !ads.iter().any(|a| a.0 < *i && *i < a.1)).find_map(|(i, _)| {
        let rest = &page[i + VIDEO.len()..];
        let id = rest.get(..11)?;
        let good = id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-') && rest[11..].starts_with('"');
        (good && !page.contains(&format!("/shorts/{id}"))).then_some(id)
    })
}
/// How long the object is that begins here; all that is left if it never ends.
fn object(s: &str) -> usize {
    let (mut depth, mut quoted, mut escaped) = (0i32, false, false);
    for (i, b) in s.bytes().enumerate() {
        match b {
            _ if escaped => escaped = false,
            b'\\' if quoted => escaped = true,
            b'"' => quoted = !quoted,
            b'{' if !quoted => depth += 1,
            b'}' if !quoted => {
                depth -= 1;
                if depth <= 0 {
                    return i + 1;
                }
            }
            _ => {}
        }
    }
    s.len()
}

/// What to do with the buttons that are there.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Pick {
    /// Which one, and whether it is the very thing or only another version of it.
    Press(usize, bool),
    /// The song plays already, and whether it is the very thing or only another version of it.
    Playing(bool),
    /// No such song is there, but an album or a playlist of that name.
    List(usize),
    Nothing,
}
/// As names are compared: no capitals, accents or punctuation.
fn plain(s: &str) -> String {
    let unseen = |c: &char| mark(c) || matches!(c, '\'' | '\u{2019}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}');
    let s: String = s.chars().filter(|c| !unseen(c)).map(fold).collect();
    s.replace('&', " and ").split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).collect::<Vec<_>>().join(" ")
}
/// The consonants of a name, however it is spelled: an English Spotify calls «تملي معاك» "Tamally Maak", and people who
/// write Arabic with Latin letters type "tamally ma3ak".
fn sound(s: &str) -> String {
    let of = |c: char| match c {
        'ب' | 'پ' | 'b' | 'p' => "b",
        'ت' | 'ط' | 't' | '6' => "t",
        'ث' | 'س' | 'ص' | 's' | '9' => "s",
        'ج' | 'g' | 'j' => "g",
        'ح' | 'ه' | 'h' | '7' => "h",
        'خ' | '5' => "kh",
        'د' | 'ض' | 'd' => "d",
        'ذ' | 'ز' | 'ظ' | 'z' => "z",
        'ر' | 'r' => "r",
        'ش' => "sh",
        'غ' => "gh",
        'ف' | 'ڤ' | 'f' | 'v' => "f",
        'ق' | 'ك' | 'k' | 'q' | 'c' => "k",
        'ل' | 'l' => "l",
        'م' | 'm' => "m",
        'ن' | 'n' => "n",
        'x' => "ks",
        _ => "",
    };
    let (mut out, mut last) = (String::new(), None);
    for w in s.to_lowercase().split(|c: char| !c.is_alphanumeric() && !mark(&c)) {
        // The breath at the end is written by some and left out by others.
        for c in w.trim_end_matches(['h', 'ه', 'ة']).chars().filter(|c| !mark(c)) {
            let said = of(c);
            // A letter that is written twice is one: "Tamally". With a vowel between them they are two: "Leila".
            if said.is_empty() || last != Some(said) {
                out += said;
            }
            last = Some(said).filter(|x| !x.is_empty());
        }
    }
    out
}
/// Whether this is Arabic, in its own letters or with digits for the letters that Latin has not.
fn arabic(s: &str) -> bool {
    let digits = |w: &str| w.contains(['2', '3', '5', '7']) && w.chars().filter(|c| c.is_ascii_alphabetic()).count() > 1;
    s.chars().any(|c| ('\u{621}'..='\u{64a}').contains(&c)) || s.split_whitespace().any(digits)
}
/// Whether an Arabic song is this one by its sound. Without its artist the title has to be longer, as short ones sound alike.
fn sounds(title: &str, artists: &str, wanted: &str, by: Option<&str>) -> bool {
    let (said, named) = (sound(wanted), by.map(sound));
    let right = match &named {
        Some(n) => n.len() > 1 && artists.split(',').any(|a| sound(a) == *n),
        None => said.len() > 3,
    };
    // Arabic does not write short vowels, so letters that stand side by side there may be apart here.
    let once = |s: &str| {
        let mut v: Vec<char> = s.chars().collect();
        v.dedup();
        v
    };
    let heard = sound(title);
    right && said.len() > 1 && (heard == said || said.len() > 3 && once(&heard) == once(&said))
}
/// A title without "(feat. ...)" and "- Remastered 2011", and what was taken off.
fn bare(title: &str) -> (String, String) {
    let (head, tail) = title.split_once(" - ").unwrap_or((title, ""));
    let (mut kept, mut extra, mut depth) = (String::new(), String::new(), 0);
    for c in head.chars() {
        match c {
            '(' | '[' => {
                depth += 1;
                extra.push(' ');
            }
            ')' | ']' if depth > 0 => depth -= 1,
            _ if depth > 0 => extra.push(c),
            _ => kept.push(c),
        }
    }
    (kept, format!("{extra} {tail}"))
}
/// How well a button, without its "Play", fits: 3 the very name, 2 the same recording with remarks, 1 another version, 0
/// not at all.
fn fits(button: &str, guesses: &[(String, Option<String>)]) -> u8 {
    const OTHER: &[&str] = &["live", "remix", "mix", "acoustic", "instrumental", "karaoke", "cover", "sped", "slowed", "reverb", "nightcore", "demo", "reprise"];
    // They stand between the names of artists, and Spotify writes commas there.
    const JOINS: &[&str] = &["and", "ft", "feat", "featuring", "x", "و"];
    let other = |s: &str| plain(s).split(' ').any(|w| OTHER.contains(&w));
    let mut best = 0;
    for (title, artist) in [Some((button, "")), button.rsplit_once(" by ")].into_iter().flatten() {
        for (wanted, by) in guesses {
            let theirs = plain(artist);
            let has = |said: &str| {
                let mut w = said.split(' ').filter(|w| !w.is_empty() && !JOINS.contains(w)).peekable();
                w.peek().is_some() && w.all(|w| theirs.split(' ').any(|t| t == w))
            };
            // "acdc" is AC/DC.
            let right = by.as_ref().is_none_or(|b| has(&plain(b)) || !theirs.is_empty() && plain(b).replace(' ', "") == theirs.replace(' ', ""));
            let (short, extra) = bare(title);
            if (arabic(wanted) || by.as_deref().is_some_and(arabic)) && sounds(&short, artist, wanted, by.as_deref()) {
                best = best.max(2 - u8::from(other(&extra)));
            }
            let mut wanted = plain(wanted);
            if !right || wanted.is_empty() {
                continue;
            }
            let (head, tail) = title.split_once(" - ").unwrap_or((title, ""));
            // Without "by": the title, and the artist right after it.
            if by.is_none() {
                let said = [plain(title), plain(&short)].into_iter().find(|t| wanted.strip_prefix(t.as_str()).and_then(|r| r.strip_prefix(' ')).is_some_and(&has));
                wanted = said.unwrap_or(wanted);
            }
            let score = if plain(title) == wanted {
                3
            } else if plain(&short) == wanted {
                2 - u8::from(other(&extra))
            } else if plain(head) == wanted {
                // "(I Can't Get No) Satisfaction": the brackets were said too.
                2 - u8::from(other(tail))
            } else {
                0
            };
            best = best.max(score);
        }
    }
    best
}
/// What is read in the window of Spotify, in its order: a button or a link, and its name.
#[derive(Clone, Debug, PartialEq)]
pub struct Seen {
    pub link: bool,
    pub name: String,
}
/// A button that plays something, with its place and its full name, "Play Through the Wire by Kanye West".
#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    pub at: usize,
    pub name: String,
    /// It plays an album or a playlist from its beginning.
    pub list: bool,
}
/// The buttons that play something.
///
/// Some versions of Spotify write all of that on the button. Others write only the title, and the artist is in the links
/// behind it: button "Play X", links "X", "artist", "artist", button "More options for X". The best result of a search has
/// them the other way round: links "X", "artist", button "More options for X", and then a button that only says "Play". Any
/// other "Play" belongs to what was playing before.
pub fn rows(seen: &[Seen]) -> Vec<Row> {
    let links = |from: usize| -> Vec<&str> { seen[from..].iter().take_while(|s| s.link).map(|s| s.name.trim()).filter(|n| !n.is_empty()).collect() };
    // A song goes to the liked songs. What goes to the library is an album, a playlist or a podcast.
    let list = |from: usize| {
        let shelf = |n: &str| n.starts_with("Save ") && n.ends_with(" to Your Library") || n.starts_with("Remove ") && n.ends_with(" from Your Library");
        seen[from..].iter().skip_while(|s| s.link).take(2).take_while(|s| !s.link && !s.name.starts_with("Play")).any(|s| shelf(s.name.trim()))
    };
    let mut out = vec![];
    for (i, s) in seen.iter().enumerate().filter(|s| !s.1.link) {
        let name = s.name.trim();
        let verb = if name.starts_with("Play") { "Play" } else if name.starts_with("Pause") { "Pause" } else { continue };
        let title = &name[verb.len()..];
        if title.is_empty() {
            const MORE: &str = "More options for ";
            let Some(m) = (i.saturating_sub(4)..i).rev().take_while(|&k| !seen[k].link).find(|&k| seen[k].name.starts_with(MORE)) else { continue };
            let first = (0..m).rev().take_while(|&k| seen[k].link).last();
            let (Some(l), title) = (first.map(links), seen[m].name[MORE.len()..].trim()) else { continue };
            // Other links may stand right above it, such as "Songs" and "Albums".
            if let Some(t) = (0..l.len().saturating_sub(1)).rev().find(|&t| l[t] == title) {
                out.push(Row { at: i, name: format!("{verb} {title} by {}", l[t + 1..].join(", ")), list: list(m) });
            }
        } else if let Some(title) = title.strip_prefix(' ') {
            let l = links(i + 1);
            let whole = l.len() > 1 && l[0] == title.trim();
            let name = if whole { format!("{verb} {} by {}", l[0], l[1..].join(", ")) } else { name.to_string() };
            out.push(Row { at: i, name, list: list(i + 1) });
        }
    }
    out
}
/// The play button of the wanted song among all the buttons, by their names. A button that is only called "Play" belongs
/// to what is playing already, and is never pressed. `guesses` are titles and artists that may have been meant.
pub fn choose(rows: &[Row], guesses: &[(String, Option<String>)]) -> Pick {
    // The best of them, how well it fits, and how well what is playing does.
    let best = |list: bool| {
        let (mut at, mut play, mut pause) = (0, 0, 0);
        for (i, r) in rows.iter().enumerate().filter(|r| r.1.list == list) {
            if let Some(song) = verb(&r.name, "Play ") {
                let score = fits(song, guesses);
                if score > play {
                    (at, play) = (i, score);
                }
            } else if let Some(song) = verb(&r.name, "Pause ") {
                let score = fits(song, guesses);
                if list && score > play {
                    (at, play) = (i, score);
                }
                pause = pause.max(score);
            }
        }
        (at, play, pause)
    };
    let ((at, play, pause), (album, whole, _)) = (best(false), best(true));
    if pause > 1 && pause >= play {
        Pick::Playing(true)
    } else if play > 1 {
        Pick::Press(at, true)
    } else if whole > 1 {
        Pick::List(album)
    } else if pause > 0 {
        Pick::Playing(false)
    } else if play > 0 {
        Pick::Press(at, false)
    } else {
        Pick::Nothing
    }
}
/// The name of a button behind its first word.
fn verb<'a>(name: &'a str, word: &str) -> Option<&'a str> {
    name.get(..word.len()).filter(|w| w.eq_ignore_ascii_case(word)).map(|_| &name[word.len()..])
}

/// Opens the search of Spotify, and presses play on the song once it shows.
pub fn spotify(song: &str, guesses: Vec<(String, Option<String>)>) {
    let (me, song) = (order(), song.to_string());
    util::thread("player", move || {
        // Walking through the window of Spotify must not get in the way of a game.
        unsafe {
            let _ = SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_BELOW_NORMAL);
        }
        if newest(me) && search(&song) {
            press(me, &song, &guesses);
        }
        // `util::thread` has begun it, and everything that was made with it is gone by now.
        unsafe { CoUninitialize() };
    });
}
fn search(song: &str) -> bool {
    util::open(&format!("spotify:search:{}", encode(song)))
}
fn automation() -> Option<IUIAutomation> {
    unsafe { CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER) }.ok()
}
/// The windows of Spotify that can be seen.
fn on_screen() -> Vec<isize> {
    unsafe extern "system" fn add(h: HWND, l: LPARAM) -> BOOL {
        unsafe {
            let out = &mut *(l.0 as *mut Vec<isize>);
            let mut pid = 0;
            GetWindowThreadProcessId(h, Some(&mut pid));
            if IsWindowVisible(h).as_bool() && process_path(pid).is_some_and(|p| p.to_ascii_lowercase().ends_with(r"\spotify.exe")) {
                out.push(util::id(h));
            }
            true.into()
        }
    }
    let mut v: Vec<isize> = vec![];
    unsafe {
        let _ = EnumWindows(Some(add), LPARAM(&mut v as *mut _ as isize));
    }
    v
}
/// Every button and link in them, by name, and the thing itself. Chromium only builds this tree once it has been asked for.
fn look(ui: &IUIAutomation) -> (Vec<Seen>, Vec<IUIAutomationElement>) {
    let (mut seen, mut things) = (vec![], vec![]);
    unsafe {
        let kind = |k: UIA_CONTROLTYPE_ID| ui.CreatePropertyCondition(UIA_ControlTypePropertyId, &VARIANT::from(k.0));
        let either = kind(UIA_ButtonControlTypeId).and_then(|a| ui.CreateOrCondition(&a, &kind(UIA_HyperlinkControlTypeId)?));
        // The names come along with them, instead of being asked for one by one.
        let cache = ui.CreateCacheRequest().and_then(|c| c.AddProperty(UIA_NamePropertyId).and(c.AddProperty(UIA_ControlTypePropertyId)).map(|()| c));
        let (Ok(either), Ok(cache)) = (either, cache) else { return (seen, things) };
        for w in on_screen() {
            let Ok(found) = ui.ElementFromHandle(hwnd(w)).and_then(|root| root.FindAllBuildCache(TreeScope_Descendants, &either, &cache)) else { continue };
            for i in 0..found.Length().unwrap_or(0) {
                if let Ok(e) = found.GetElement(i) {
                    seen.push(Seen { link: e.CachedControlType().is_ok_and(|t| t == UIA_HyperlinkControlTypeId), name: e.CachedName().map(|n| n.to_string()).unwrap_or_default() });
                    things.push(e);
                }
            }
        }
    }
    (seen, things)
}
/// Results come slowly, and more slowly still when Spotify has to start first: look again and again for a while. Another
/// version of the song is only taken when nothing better has come for some seconds.
///
/// Where only the album is found, it is searched for once more by the name that Spotify gives it, which brings the song of
/// the same name: «تملي معاك» finds the album "Tamally Maak". If there is no such song, the album was meant.
fn press(me: u32, song: &str, guesses: &[(String, Option<String>)]) {
    let Some(ui) = automation() else { return };
    let (since, mut seen, mut again) = (Instant::now(), 0, false);
    while newest(me) && since.elapsed() < Duration::from_secs(20) {
        std::thread::sleep(Duration::from_millis(300));
        let (all, things) = look(&ui);
        let rows = rows(&all);
        seen += u32::from(!rows.is_empty());
        let play = |r: &Row| unsafe { things[r.at].GetCurrentPatternAs::<IUIAutomationInvokePattern>(UIA_InvokePatternId).and_then(|p| p.Invoke()) }.is_ok();
        match choose(&rows, guesses) {
            Pick::Playing(very) if very || seen > 10 => return,
            Pick::Press(i, very) if newest(me) && (very || seen > 10) => {
                // Another version is not put over what somebody has chosen there meanwhile.
                if !very && taken_over(since) {
                    return;
                }
                if play(&rows[i]) {
                    return;
                }
            }
            Pick::List(i) if newest(me) && (seen > 10 || seen > 3 && !again) => {
                if taken_over(since) {
                    return;
                }
                let (name, its) = (&rows[i].name, verb(&rows[i].name, "Play ").or(verb(&rows[i].name, "Pause ")).unwrap_or_default());
                let its = its.rsplit_once(" by ").map_or(its.to_string(), |(title, artist)| format!("{title} {artist}"));
                if !again && plain(&its) != plain(song).replace(" by ", " ") {
                    (again, seen) = (true, 0);
                    search(&its);
                } else if seen > 10 && (verb(name, "Pause ").is_some() || play(&rows[i])) {
                    return;
                }
            }
            _ => {}
        }
    }
}
/// Whether somebody has used the mouse or the keys since then, with Spotify in front.
fn taken_over(since: Instant) -> bool {
    since.elapsed().as_secs() > u64::from(util::idle_seconds()) + 1 && on_screen().contains(&util::id(unsafe { GetForegroundWindow() }))
}
/// The buttons that play something in Spotify, as they are understood, for trying this out.
pub fn buttons() -> Vec<String> {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
    }
    let names = automation().map_or(vec![], |ui| {
        // The first look is what makes Spotify tell.
        look(&ui);
        std::thread::sleep(Duration::from_secs(1));
        rows(&look(&ui).0).into_iter().map(|r| if r.list { format!("{} [list]", r.name) } else { r.name }).collect()
    });
    unsafe { CoUninitialize() };
    names
}

#[cfg(test)]
mod tests {
    use super::*;
    use smooth_core::deed::songs;

    fn video(id: &str) -> String {
        format!(r#"{{"videoRenderer":{{"videoId":"{id}","title":{{}}}}}}"#)
    }
    #[test]
    fn the_first_video_of_a_page_is_found() {
        let page = format!("<script>var ytInitialData = [{},{}];</script>", video("abc_DEF-123"), video("zzzzzzzzzzz"));
        assert_eq!(first_video(&page), Some("abc_DEF-123"));
    }
    #[test]
    fn a_page_without_a_result_gives_nothing() {
        for page in ["", "<html>Before you continue</html>", r#"{"playlistRenderer":{"playlistId":"PL123456789"}}"#] {
            assert_eq!(first_video(page), None, "{page}");
        }
    }
    #[test]
    fn broken_html_gives_nothing() {
        for page in [r#""videoRenderer":{"videoId":""#, r#""videoRenderer":{"videoId":"abc"#, r#""videoRenderer":{"videoId":"abcdefghijklmnop"}"#, r#""videoRenderer":{"videoId":"abc&def<>gh"}"#, r#""videoRenderer":{"videoId":"abcdefghijé"}"#, r#""adSlotRenderer":{"x":{"videoRenderer":{"videoId":"abcdefghijk""#] {
            assert_eq!(first_video(page), None, "{page}");
        }
    }
    #[test]
    fn shorts_and_advertisements_are_skipped() {
        let ad = format!(r#"{{"adSlotRenderer":{{"note":"a }} in text","content":{}}}}}"#, video("adadadadada"));
        let short = format!(r#"{}{{"url":"/shorts/shortshorts"}}"#, video("shortshorts"));
        let promoted = r#"{"promotedVideoRenderer":{"videoId":"promopromop"}}"#;
        let reel = r#"{"reelItemRenderer":{"videoId":"reelreelree"}}"#;
        let page = format!("[{ad},{promoted},{reel},{short},{}]", video("goodgoodgoo"));
        assert_eq!(first_video(&page), Some("goodgoodgoo"));
    }
    fn pick(said: &str, names: &[&str]) -> Pick {
        choose(&names.iter().map(|n| Row { at: 0, name: n.trim_start_matches('*').into(), list: n.starts_with('*') }).collect::<Vec<_>>(), &songs(said))
    }
    const WIRE: &str = "Through the wire by kanye west";
    #[test]
    fn the_exact_song_is_pressed() {
        let names = ["Home", "Play", "Play Through the Wire - Live by Kanye West", "Play Through The Wire by Kanye West", "Play Through the Wire by Kanye West"];
        assert_eq!(pick(WIRE, &names), Pick::Press(3, true));
        assert_eq!(pick("stand by me by ben e king", &["Play Stand by Me by Ben E. King"]), Pick::Press(0, true));
        assert_eq!(pick("Stand by Me", &["Play Stand by Me by Ben E. King"]), Pick::Press(0, true));
        assert_eq!(pick("dont stop me now by queen", &["Play Don't Stop Me Now - Remastered 2011 by Queen"]), Pick::Press(0, true));
        assert_eq!(pick("Deja vu by beyonce", &["Play Déjà Vu (feat. Jay-Z) by Beyoncé, JAY-Z"]), Pick::Press(0, true));
    }
    #[test]
    fn the_wrong_artist_is_not_pressed() {
        assert_eq!(pick(WIRE, &["Play Through the Wire by The String Tribute", "Play Through the Wire", "Play Kanye West"]), Pick::Nothing);
    }
    #[test]
    fn a_live_or_remastered_one_comes_after_the_real_one() {
        let live = "Play Through the Wire (Live) by Kanye West";
        let remaster = "Play Through the Wire - 2011 Remaster by Kanye West";
        assert_eq!(pick(WIRE, &[live, remaster]), Pick::Press(1, true));
        assert_eq!(pick(WIRE, &[live]), Pick::Press(0, false));
        assert_eq!(pick("Through the wire live by kanye west", &["Play Through the Wire - Live by Kanye West"]), Pick::Press(0, true));
    }
    #[test]
    fn a_button_that_only_says_play_is_left_alone() {
        assert_eq!(pick(WIRE, &["Play", "Pause", "play "]), Pick::Nothing);
        assert_eq!(pick("play", &["Play"]), Pick::Nothing);
    }
    #[test]
    fn what_plays_already_is_not_started_again() {
        assert_eq!(pick(WIRE, &["Pause Through the Wire by Kanye West", "Play Through the Wire - Live by Kanye West"]), Pick::Playing(true));
        // Another version that plays does not end the search: the real one may not have loaded yet.
        assert_eq!(pick(WIRE, &["Pause Through the Wire - Live by Kanye West"]), Pick::Playing(false));
        assert_eq!(pick(WIRE, &["Pause Through the Wire - Live by Kanye West", "Play Through the Wire by Kanye West"]), Pick::Press(1, true));
    }
    #[test]
    fn an_arabic_title_is_found() {
        assert_eq!(pick("تملي معاك", &["Play تملّي معاك by عمرو دياب"]), Pick::Press(0, true));
        assert_eq!(pick("تملي معاك بتاعة عمرو دياب", &["Play تملي معاك by عمرو دياب"]), Pick::Press(0, true));
    }
    #[test]
    fn an_arabic_song_is_known_by_its_sound() {
        let names = ["Play This Is Amr Diab", "Play Maak Alby by Amr Diab", "Play تملي معاك by Stephen Alexander", "Play Tamally Maak - Live by Amr Diab", "Play Tamally Maak by Amr Diab", "Play El Leila by Mahmoud El Esseily"];
        for said in ["تملي معاك لعمرو دياب", "تملي معاك بتاعة عمرو دياب", "tamally ma3ak by amr diab", "Tamally Maak by عمرو دياب"] {
            assert_eq!(pick(said, &names), Pick::Press(4, true), "{said}");
        }
        for (said, name) in [
            ("نور العين لعمرو دياب", "Play Nour El Ein by Amr Diab"),
            ("بحبك وحشتيني لحسين الجسمي", "Play Bahebak Wahashtini by Hussain Al Jassmi"),
            ("الليلة لعمرو دياب", "Play El Leila by Amr Diab"),
            ("كان عندنا طاحون لفيروز", "Play Kan Endena Tahoun by Fairuz"),
        ] {
            assert_eq!(pick(said, &[name]), Pick::Press(0, true), "{said}: {} {}", sound(said), sound(name));
        }
        // Not by its first words, not by somebody else, and not by one or two letters.
        for (said, name) in [
            ("كان عندنا طاحون لفيروز", "Play Kan Endena Tahoun Sahar El Laialy by Fairuz"),
            ("تملي معاك لعمرو دياب", "Play Tamally Maak by Ramy Sabry"),
            ("يا انا", "Play Yana by Nobody"),
            ("ليله", "Play Lola by The Kinks"),
        ] {
            assert_eq!(pick(said, &[name]), Pick::Nothing, "{said}");
        }
        assert_eq!((sound("Fairuz"), sound("تملي معاك"), sound("Habibah")), ("frz".into(), "tmlmk".into(), "hbb".into()));
    }
    #[test]
    fn artists_are_named_in_many_ways() {
        for (said, name) in [
            ("under pressure by queen and david bowie", "Play Under Pressure - Remastered 2011 by Queen, David Bowie"),
            ("love the way you lie by eminem ft rihanna", "Play Love The Way You Lie by Eminem, Rihanna"),
            ("through the wire kanye west", "Play Through the Wire by Kanye West"),
            ("blinding lights the weeknd", "Play Blinding Lights by The Weeknd"),
            ("تملي معاك لعمرو دياب", "Play تملي معاك by عمرو دياب"),
            ("thunderstruck by acdc", "Play Thunderstruck by AC/DC"),
            ("i can't get no satisfaction by the rolling stones", "Play (I Can't Get No) Satisfaction - Mono by The Rolling Stones"),
        ] {
            assert_eq!(pick(said, &[name]), Pick::Press(0, true), "{said}");
        }
        assert_eq!(pick("through the wire kanye west", &["Play Through the Wire by The String Tribute"]), Pick::Nothing);
        assert_eq!(pick("under pressure by queen and david bowie", &["Play Under Pressure by Queen"]), Pick::Nothing);
    }
    /// "=" is a link, everything else a button: as Spotify 1.314 shows a search.
    fn seen(names: &[&str]) -> Vec<Seen> {
        names.iter().map(|n| Seen { link: n.starts_with('='), name: n.trim_start_matches('=').into() }).collect()
    }
    const SEARCH: &[&str] = &[
        "Home", "=Songs", "=Albums", //
        "=Through The Wire", "=Kanye West", "More options for Through The Wire", "Add to playlist", "Play", //
        "Play Through The Wire", "=Through The Wire", "=Kanye West", "More options for Through The Wire", "Add to Liked Songs", //
        "Play Through the Wire (Karaoke Version) - Originally Performed By Kanye West", "=Through the Wire (Karaoke Version) - Originally Performed By Kanye West", "=A Nice Vibe", "More options for Through the Wire", //
        "Play Overnight Celebrity (feat. Miri Ben-Ari)", "=Overnight Celebrity (feat. Miri Ben-Ari)", "=Twista", "=Miri Ben-Ari", "More options for Overnight Celebrity", //
        "Play Kanye West", "=Kanye West", "Follow", //
        "=Mon\u{eb}y so big", "=Yeat", "Add to playlist", "Enable shuffle", "Previous", "Play", "Next",
    ];
    fn pick_in(said: &str, all: &[&str]) -> Option<usize> {
        let r = rows(&seen(all));
        match choose(&r, &songs(said)) {
            Pick::Press(i, true) => Some(r[i].at),
            _ => None,
        }
    }
    #[test]
    fn the_artist_is_read_beside_the_button() {
        let r: Vec<String> = rows(&seen(SEARCH)).into_iter().map(|r| r.name).collect();
        assert_eq!(r[1], "Play Through The Wire by Kanye West");
        assert_eq!(r[3], "Play Overnight Celebrity (feat. Miri Ben-Ari) by Twista, Miri Ben-Ari");
        // The best result, although its button only says "Play".
        assert_eq!(pick_in(WIRE, SEARCH), Some(7));
        assert_eq!(pick_in("Through the wire", SEARCH), Some(7));
        assert_eq!(pick_in("overnight celebrity by twista", SEARCH), Some(17));
        // The button of the player at the bottom is nobody's.
        assert_eq!(pick_in("Money so big by yeat", SEARCH), None);
        assert!(r.iter().all(|n| !n.contains("so big")));
        assert_eq!(pick_in("through the wire by the string tribute", SEARCH), None);
    }
    #[test]
    fn a_window_without_rows_gives_nothing() {
        for all in [&["Play"][..], &["=A", "Play"], &["More options for A", "Play"], &["=A", "More options for A", "Play"], &["=B", "=C", "More options for A", "Play"], &["Pause", "Playlists", "Player"]] {
            assert_eq!(rows(&seen(all)), vec![], "{all:?}");
        }
        assert_eq!(rows(&seen(&["=A", "=B", "More options for A", "Pause"])), vec![Row { at: 3, name: "Pause A by B".into(), list: false }]);
        // A band whose song has its own name.
        assert_eq!(rows(&seen(&["=X", "=A", "=A", "More options for A", "Play"])), vec![Row { at: 4, name: "Play A by A".into(), list: false }]);
    }
    #[test]
    fn an_album_is_not_the_song_of_its_name() {
        // As Spotify showed it: pressing the album played its first song, "El Alem Allah".
        let album = ["Play Tamally Maak", "=Tamally Maak", "=Amr Diab", "More options for Tamally Maak", "Save Tamally Maak to Your Library"];
        let song = ["Play Tamally Maak", "=Tamally Maak", "=Amr Diab", "More options for Tamally Maak", "Add to Liked Songs"];
        let lists = |all: &[&str]| rows(&seen(all)).iter().map(|r| r.list).collect::<Vec<_>>();
        assert_eq!(lists(&[&album[..], &song[..], &album[..]].concat()), [true, false, true]);
        assert_eq!(pick_in("تملي معاك لعمرو دياب", &[&album[..], &song[..]].concat()), Some(5));
        assert_eq!(pick_in("تملي معاك لعمرو دياب", &album), None);
        // The best result, saved already and playing.
        assert_eq!(lists(&["=Graduation", "=Kanye West", "More options for Graduation", "Remove Graduation from Your Library", "Pause"]), [true]);
        assert_eq!(lists(&["=Graduation", "=Kanye West", "More options for Graduation", "Add to playlist", "Pause"]), [false]);
        // Without "More options", the row below does not count.
        assert_eq!(lists(&["Play A", "=A", "=B", "Play C", "=C", "=D", "Save C to Your Library"]), [false, true]);
        for (names, want) in [
            (&["*Play Tamally Maak by Amr Diab"][..], Pick::List(0)),
            // Another song of the album is playing.
            (&["*Pause Tamally Maak by Amr Diab"], Pick::List(0)),
            (&["*Pause Tamally Maak by Amr Diab", "Play Tamally Maak by Amr Diab"], Pick::Press(1, true)),
            (&["*Play Tamally Maak by Amr Diab", "Pause Tamally Maak by Amr Diab"], Pick::Playing(true)),
            (&["Play Tamally Maak - Live by Amr Diab", "*Play Tamally Maak by Amr Diab"], Pick::List(1)),
            (&["*Play Tamally Maak - Live by Amr Diab"], Pick::Nothing),
        ] {
            assert_eq!(pick("tamally maak by amr diab", names), want, "{names:?}");
        }
    }
    #[test]
    fn nothing_that_fits_means_nothing() {
        assert_eq!(pick(WIRE, &[]), Pick::Nothing);
        assert_eq!(pick(WIRE, &["Play Gold Digger by Kanye West", "Play Through the Wire Interlude by Kanye West", "Play Wire by Kanye West", "Save to Your Library"]), Pick::Nothing);
        assert_eq!(pick("!!!", &["Play ??? by X"]), Pick::Nothing);
    }
}
