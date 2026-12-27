//! Ranking for Start and Alt+Tab: accent-blind, forgiving, and fast enough to run on every key.

pub fn fold(c: char) -> char {
    match c.to_lowercase().next().unwrap_or(c) {
        'ą' | 'á' | 'à' | 'â' | 'ä' | 'ã' | 'å' => 'a',
        'ć' | 'ç' | 'č' => 'c',
        'ę' | 'é' | 'è' | 'ê' | 'ë' | 'ě' => 'e',
        'í' | 'ì' | 'î' | 'ï' => 'i',
        'ł' => 'l',
        'ń' | 'ñ' | 'ň' => 'n',
        'ó' | 'ò' | 'ô' | 'ö' | 'õ' | 'ø' => 'o',
        'ś' | 'š' | 'ß' => 's',
        'ú' | 'ù' | 'û' | 'ü' | 'ů' => 'u',
        'ź' | 'ż' | 'ž' => 'z',
        'ý' | 'ÿ' => 'y',
        // What people write for one another in Arabic.
        'أ' | 'إ' | 'آ' | 'ٱ' => 'ا',
        'ة' => 'ه',
        'ى' | 'ئ' | 'ی' => 'ي',
        'ؤ' => 'و',
        'ک' => 'ك',
        '٠'..='٩' => char::from(b'0' + (c as u32 - '٠' as u32) as u8),
        c => c,
    }
}
/// Marks above and below Arabic letters, and the line that makes words longer. Nobody searches for them.
pub fn mark(c: &char) -> bool {
    matches!(c, '\u{640}' | '\u{64b}'..='\u{65f}' | '\u{670}' | '\u{200c}'..='\u{200f}')
}

/// The Arabic keyboard, and what the same keys write in English.
const KEYS: [&str; 2] = ["ضصثقفغعهخحجدشسيبلاتنمكطئءؤرىةوزظذ", "qwertyuiop[]asdfghjkl;'zxcvnm,./`"];
/// The same with Shift. Three more keys write two letters each: T, G and B.
const SHIFTED: &[(char, char)] = &[
    ('\u{64e}', 'q'),
    ('\u{64b}', 'w'),
    ('\u{64f}', 'e'),
    ('\u{64c}', 'r'),
    ('إ', 'y'),
    ('\u{2018}', 'u'),
    ('÷', 'i'),
    ('×', 'o'),
    ('؛', 'p'),
    ('\u{650}', 'a'),
    ('\u{64d}', 's'),
    (']', 'd'),
    ('[', 'f'),
    ('أ', 'h'),
    ('\u{640}', 'j'),
    ('،', 'k'),
    ('/', 'l'),
    ('~', 'z'),
    ('\u{652}', 'x'),
    ('}', 'c'),
    ('{', 'v'),
    ('آ', 'n'),
    ('\u{2019}', 'm'),
];
/// What was meant, if the keyboard was still in Arabic: "ىخفث" is "note". One key writes two letters, so there can
/// be two answers.
pub fn other_keys(query: &str) -> Vec<String> {
    let one = |c: char| {
        let plain = KEYS[0].chars().position(|k| k == c).and_then(|i| KEYS[1].chars().nth(i));
        plain.or_else(|| SHIFTED.iter().find(|s| s.0 == c).map(|s| s.1)).unwrap_or(c)
    };
    let read = |s: &str| -> String { s.chars().map(one).collect() };
    let mut v = vec![read(&query.replace("لا", "b").replace("لإ", "t").replace("لأ", "g").replace("لآ", "b"))];
    if query.contains("لا") {
        v.push(read(query));
    }
    v
}

/// Higher is better; `None` when `query` does not match. Every query word must match somewhere.
pub fn score(query: &str, name: &str) -> Option<i32> {
    let found = match_words(query, name);
    if found.is_some() || !query.chars().any(crate::is_rtl) {
        return found;
    }
    // Nothing is called that. The keyboard may have been in the other language.
    // Only what is really in the name counts then, or an Arabic word would find something by chance.
    other_keys(query).iter().filter_map(|q| words(q, name, 200)).max().map(|s| s - 50)
}
fn match_words(query: &str, name: &str) -> Option<i32> {
    words(query, name, i32::MIN)
}
/// Every word has to score more than `above`. Up to 200 its letters are only somewhere in the name.
fn words(query: &str, name: &str, above: i32) -> Option<i32> {
    let name: Vec<char> = name.chars().filter(|c| !mark(c)).collect();
    let low: Vec<char> = name.iter().map(|&c| fold(c)).collect();
    let start = |i: usize| i == 0 || !low[i - 1].is_alphanumeric() || (name[i].is_uppercase() && name[i - 1].is_lowercase()) || (low[i].is_ascii_digit() && !low[i - 1].is_ascii_digit());
    let mut total = 0;
    let mut any = false;
    for word in query.split_whitespace() {
        let q: Vec<char> = word.chars().filter(|c| !mark(c)).map(fold).collect();
        // Nothing but marks: Shift and a letter on the Arabic keyboard.
        if q.is_empty() {
            continue;
        }
        any = true;
        total += word_score(&q, &low, &start).filter(|s| *s > above)?;
    }
    any.then_some(total - (low.len() as i32) / 4)
}

fn word_score(q: &[char], low: &[char], start: &dyn Fn(usize) -> bool) -> Option<i32> {
    let n = q.len();
    if n > low.len() {
        return None;
    }
    let mut best: Option<i32> = None;
    for i in 0..=low.len() - n {
        if low[i..i + n] == *q {
            let s = if i == 0 && n == low.len() {
                1000
            } else if i == 0 {
                800
            } else if start(i) {
                600
            } else {
                300 - i.min(40) as i32
            };
            best = best.max(Some(s + n as i32 * 4));
        }
    }
    if best.is_some() {
        return best;
    }
    // Initials: "vsc" finds Visual Studio Code.
    let initials: Vec<char> = (0..low.len()).filter(|&i| low[i].is_alphanumeric() && start(i)).map(|i| low[i]).collect();
    if n >= 2 && initials.starts_with(q) {
        return Some(500 + n as i32 * 4);
    }
    // Letters in order, starting at a word, without big holes.
    if n < 3 {
        return None;
    }
    (0..low.len())
        .filter(|&i| low[i] == q[0] && start(i))
        .filter_map(|s| {
            let (mut at, mut gaps) = (s, 0i32);
            for &c in &q[1..] {
                let next = low[at + 1..].iter().position(|&x| x == c)?;
                gaps += next as i32;
                at += next + 1;
            }
            (gaps <= n as i32).then_some(200 - gaps * 15)
        })
        .max()
}

/// `yt lofi` and friends. Returns the label and the address.
pub fn shortcut(query: &str) -> Option<(&'static str, String)> {
    let (key, rest) = query.trim().split_once(' ')?;
    let rest = rest.trim();
    if rest.is_empty() {
        return None;
    }
    let (name, base) = match key.to_lowercase().as_str() {
        "yt" => ("YouTube", "https://www.youtube.com/results?search_query="),
        "gh" => ("GitHub", "https://github.com/search?q="),
        "wiki" | "w" => ("Wikipedia", "https://en.wikipedia.org/w/index.php?search="),
        "maps" => ("Google Maps", "https://www.google.com/maps/search/"),
        "so" => ("Stack Overflow", "https://stackoverflow.com/search?q="),
        "crates" => ("crates.io", "https://crates.io/search?q="),
        _ => return None,
    };
    Some((name, format!("{base}{}", encode(rest))))
}

pub fn encode(s: &str) -> String {
    s.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect()
}

/// `example.com/x` typed into search is an address, `file.txt` is not.
pub fn as_url(q: &str) -> Option<String> {
    let q = q.trim();
    if q.contains(char::is_whitespace) {
        return None;
    }
    if q.starts_with("https://") || q.starts_with("http://") {
        return (q.len() > 10).then(|| q.to_string());
    }
    let host = q.split('/').next()?;
    let tld = host.rsplit('.').next()?;
    let known = ["com", "org", "net", "io", "dev", "pl", "eu", "de", "uk", "app", "ai", "gg", "tv", "me", "co", "gov", "edu", "xyz", "rs"];
    (host.contains('.') && !host.starts_with('.') && known.contains(&tld)).then(|| format!("https://{q}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    fn best<'a>(q: &str, names: &[&'a str]) -> Option<&'a str> {
        names.iter().filter_map(|n| score(q, n).map(|s| (s, *n))).max_by_key(|x| x.0).map(|x| x.1)
    }
    #[test]
    fn ranks() {
        let apps = ["Visual Studio Code", "Discord", "Disk Cleanup", "Microsoft Edge", "Settings", "Źródło", "Paint 3D", "Notepad++", "Steam"];
        assert_eq!(best("disc", &apps), Some("Discord"));
        assert_eq!(best("vsc", &apps), Some("Visual Studio Code"));
        assert_eq!(best("code", &apps), Some("Visual Studio Code"));
        assert_eq!(best("zrodlo", &apps), Some("Źródło"));
        assert_eq!(best("edge mic", &apps), Some("Microsoft Edge"));
        assert_eq!(best("dscrd", &apps), Some("Discord"));
        assert_eq!(best("qqq", &apps), None);
        assert_eq!(best("", &apps), None);
        assert!(score("steam", "Steam") > score("steam", "Steam Support Center"));
    }
    #[test]
    fn arabic() {
        let names = ["الإعدادات", "مكتبة الصور", "Notepad", "GitHub Desktop", "Steam"];
        for (q, n) in [("الاعدادات", 0), ("اعدادات", 0), ("مكتبه", 1), ("الصُّور", 1), ("ىخفثحشي", 2), ("لهفاعلا", 3), ("سفثشة", 4)] {
            assert_eq!(best(q, &names), Some(names[n]), "{q}");
        }
        assert_eq!(best("قطار", &names), None);
        assert_eq!(score("٢٠٢٦", "Report 2026"), score("2026", "Report 2026"));
        assert_eq!(KEYS[0].chars().count(), KEYS[1].chars().count());
        assert_eq!(other_keys("لا"), ["b", "gh"]);
        // With Shift, as names begin.
        assert!(score("\u{64d}فثشة", "Steam") > score("\u{64d}فثشة", "Microsoft Teams"));
        assert!(score("لإثشةس", "Teams").is_some() && score("لأخخلمث", "Google").is_some());
        // Marks alone are no word.
        for q in ["\u{64b}", "\u{640}", "\u{200f}", "\u{64b} \u{650}"] {
            assert_eq!(score(q, "Steam"), None);
        }
        assert_eq!(score("steam \u{64b}", "Steam"), score("steam", "Steam"));
        assert!(score("ملف", "Night light").is_none() && score("ملف م", "Night light").is_none(), "not by chance");
        // Whatever is really called that comes first.
        assert!(score("سلام", "سلام") > score("سفثشة", "Steam"));
    }
    #[test]
    fn urls_and_shortcuts() {
        assert_eq!(as_url("github.com/x").as_deref(), Some("https://github.com/x"));
        assert_eq!(as_url("notes.txt"), None);
        assert_eq!(as_url("hello world.com"), None);
        assert_eq!(shortcut("yt lo fi").unwrap().1, "https://www.youtube.com/results?search_query=lo%20fi");
        assert_eq!(encode("zażółć"), "za%C5%BC%C3%B3%C5%82%C4%87");
    }
}
