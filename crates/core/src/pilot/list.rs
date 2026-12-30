//! A window as a short numbered list. Whatever could be a password, a code or the number of a card is taken out here, so that
//! it never gets to the helper.
use super::{Look, Thing};
use crate::brain::{clean, cut};
use crate::codes;

const NAME: usize = 80;
const VALUE: usize = 200;
/// A text of the window may be longer than the name of a button.
const LONG: usize = 200;
pub const LINES: usize = 250;
pub const CHARS: usize = 14_000;
pub const HIDDEN: &str = "(hidden)";
pub const SECRET: &str = "(secret, for his own hand)";

/// A look, written down.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct List {
    pub text: String,
    /// Which thing of the look has the number 1, 2, 3 ...
    pub shown: Vec<usize>,
}
impl List {
    /// The place in `Look::things` of what has this number.
    pub fn thing(&self, number: usize) -> Option<usize> {
        self.shown.get(number.checked_sub(1)?).copied()
    }
}

/// Whether there is something in it that nobody should pass on: the number of a card, of a person or of an account, a code that
/// is only good once, or what stands behind the word for a password.
pub fn hides(text: &str) -> bool {
    !numbers(text).is_empty() || !told(text).is_empty() || codes::find(text).is_some()
}
fn digit(c: char) -> Option<char> {
    // Arabic, Persian, and the wide ones.
    ['0', '٠', '۰', '０'].iter().find_map(|zero| (c as u32).checked_sub(*zero as u32).filter(|n| *n < 10).and_then(|n| char::from_digit(n, 10)))
}
/// How two groups of digits stand to each other.
#[derive(Clone, Copy, PartialEq)]
enum Gap {
    /// They may be one number: a space, a dash, a dot, anything short.
    Near,
    /// They stand below each other, or in a list. Only what is written like a card is one.
    Far,
    /// Something is between them.
    Apart,
}
fn gap(between: &[char]) -> Gap {
    let text: String = between.iter().collect();
    let line = |c: &char| matches!(c, '\n' | '\r' | '\t' | '\u{b}' | '\u{c}' | '\u{85}' | '\u{2028}' | '\u{2029}');
    if between.len() > 3 || between.iter().any(|c| c.is_alphanumeric() || matches!(c, '+' | '=')) {
        Gap::Apart
    } else if between.iter().any(line) || [" / ", ", ", "; ", "، "].contains(&text.as_str()) {
        Gap::Far
    } else {
        Gap::Near
    }
}
/// Where such numbers stand, in letters. Of a row of groups every part is looked at that could be one, and with one in it none
/// of the row stays: where it begins and ends is not certain.
fn numbers(text: &str) -> Vec<(usize, usize)> {
    let c: Vec<char> = text.chars().collect();
    let mut out = accounts(&c);
    let mut groups: Vec<(usize, usize, String)> = vec![];
    let mut i = 0;
    while i < c.len() {
        let mut d = String::new();
        let from = i;
        while let Some(x) = c.get(i).copied().and_then(digit) {
            d.push(x);
            i += 1;
        }
        if d.is_empty() {
            i += 1;
        } else {
            groups.push((from, i, d));
        }
    }
    let gaps: Vec<Gap> = groups.windows(2).map(|g| gap(&c[g[0].1..g[1].0])).collect();
    let phone = |i: usize| groups[i].0 > 0 && c[groups[i].0 - 1] == '+';
    let mut from = 0;
    while from < groups.len() {
        let row = from + 1 + gaps[from..].iter().take_while(|g| **g == Gap::Near).count();
        let hit = (from..row).any(|i| {
            let (mut d, mut long) = (String::new(), vec![]);
            groups[i..row].iter().any(|g| {
                d += &g.2;
                long.push(g.2.len());
                // The number of a phone is no longer than this.
                secret_number(&d, &long) && !(phone(i) && d.len() <= 15)
            })
        });
        if hit {
            out.push((groups[from].0, groups[row - 1].1));
        }
        from = row;
    }
    for i in 0..groups.len() {
        for shape in [&[4, 4, 4, 4][..], &[4, 6, 5]] {
            let Some(g) = groups.get(i..i + shape.len()) else { continue };
            let d: String = g.iter().map(|g| g.2.as_str()).collect();
            let joined = gaps[i..i + shape.len() - 1].iter().all(|g| *g != Gap::Apart);
            if joined && g.iter().map(|g| g.2.len()).eq(shape.iter().copied()) && luhn(&d) && matches!(d.as_bytes()[0], b'3'..=b'6') {
                out.push((g[0].0, g[g.len() - 1].1));
            }
        }
    }
    one_after_the_other(out)
}
fn one_after_the_other(mut v: Vec<(usize, usize)>) -> Vec<(usize, usize)> {
    v.sort_unstable();
    let mut out: Vec<(usize, usize)> = vec![];
    for (from, to) in v {
        match out.last_mut() {
            Some(l) if from <= l.1 => l.1 = l.1.max(to),
            _ => out.push((from, to)),
        }
    }
    out
}
/// Accounts by their long number: two letters, two digits, and at least eleven more signs, in groups or not.
fn accounts(c: &[char]) -> Vec<(usize, usize)> {
    let mut out = vec![];
    let mut i = 0;
    let end = |from: usize| from + c[from..].iter().take_while(|c| c.is_ascii_alphanumeric()).count();
    while i < c.len() {
        let e = end(i);
        if e == i {
            i += 1;
            continue;
        }
        let begins = e - i >= 4 && c[i].is_ascii_alphabetic() && c[i + 1].is_ascii_alphabetic() && c[i + 2].is_ascii_digit() && c[i + 3].is_ascii_digit();
        let (mut to, mut second) = (e, true);
        while begins && to + 1 < c.len() && !c[to].is_alphanumeric() && !matches!(c[to], '\n' | '+' | '=') {
            let next = end(to + 1);
            let w = &c[to + 1..next];
            if w.is_empty() || !(w.iter().any(char::is_ascii_digit) || second && w.len() == 4) {
                break;
            }
            (to, second) = (next, false);
        }
        let all: Vec<&char> = c[i..to].iter().filter(|c| c.is_ascii_alphanumeric()).collect();
        if begins && all.len() >= 15 && all.iter().filter(|c| c.is_ascii_digit()).count() >= 12 {
            out.push((i, to));
        }
        i = if begins { to } else { e };
    }
    out
}
/// `long`: how long the groups are that it is written in.
fn secret_number(d: &str, long: &[usize]) -> bool {
    // Nobody can say what is in a number without a gap that is longer than a card.
    if long.len() == 1 && d.len() > 19 {
        return true;
    }
    let card = (13..=19).contains(&d.len()) && (luhn(d) || long.len() >= 4 && long[..3] == [4, 4, 4]);
    // The number of a person in Egypt: 2 or 3, the birthday, and the rest of 14.
    let b = d.as_bytes();
    let two = |i: usize| (b[i] - b'0') * 10 + b[i + 1] - b'0';
    let person = b.len() == 14 && matches!(b[0], b'2' | b'3') && (1..=12).contains(&two(3)) && (1..=31).contains(&two(5));
    card || person
}
fn luhn(d: &str) -> bool {
    let sum: u32 = d.bytes().rev().enumerate().map(|(i, b)| (u32::from(b - b'0'), i % 2 == 1)).map(|(n, twice)| if twice { n * 2 / 10 + n * 2 % 10 } else { n }).sum();
    sum % 10 == 0 && d.bytes().any(|b| b != b'0')
}
/// What stands behind the word for a secret: "PIN 4821", "my password is hunter2", also on the next line. It goes up to the next
/// space, whatever signs are in it. Behind a sign or a new line it is the whole line, and a secret of many words goes to the end.
fn told(text: &str) -> Vec<(usize, usize)> {
    const IS: &[&str] = &["is", "was", "are", "هو", "هي"];
    const MANY: &[&str] = &["phrase", "passphrase", "key", "mnemonic"];
    // "The password is wrong" tells none. "Password: wrong" does: only behind a verb these are what they look like.
    const ORDINARY: &[&str] = &[
        "required", "wrong", "incorrect", "invalid", "not", "too", "correct", "needed", "empty", "optional", "missing", "hidden", "expired", "weak", "strong", "the", "a", "an", "your", "my", "in", "on", "for", "at", "مطلوبه", "مطلوب", "غير", "خطا", "صحيحه", "خاطئه",
    ];
    let c: Vec<char> = text.chars().collect();
    let part = |c: char| c.is_whitespace() || matches!(c, ':' | '=');
    // The words, and for each of them where it ends when ":" and "=" belong to it.
    let mut w: Vec<(usize, usize, String)> = vec![];
    let mut i = 0;
    while i < c.len() {
        let e = i + c[i..].iter().take_while(|c| !part(**c)).count();
        if e > i {
            w.push((i, e, crate::deed::low(&c[i..e].iter().collect::<String>()).trim_matches(|c: char| !c.is_alphanumeric()).to_string()));
        }
        i = e.max(i + 1);
    }
    // Up to the next space of the text as it was written.
    let word = |from: usize| from + c[from..].iter().take_while(|c| !c.is_whitespace()).count();
    let space = |from: usize| from + c[from..].iter().take_while(|c| c.is_whitespace()).count();
    let number = |a: usize, b: usize| c[a..b].iter().any(|c| digit(*c).is_some());
    let letters = |a: usize, b: usize| c[a..b].iter().any(|c| c.is_alphabetic());
    let line = |from: usize| from + c[from..].iter().take_while(|c| !matches!(c, '\n' | '\r')).count();
    let skip = |from: usize| from + c[from..].iter().take_while(|c| part(**c)).count();
    let signs = |a: usize, b: usize| c[a..b].iter().any(|c| matches!(c, ':' | '=' | '\n' | '\r'));
    let several = |from: usize| c[from..].split(|c| c.is_whitespace()).filter(|w| w.iter().any(|c| c.is_alphanumeric())).count() > 1;
    // A mark of ours has the end of the line behind it, or what the list writes there. Behind any other the secret may still come.
    let marked = |at: usize, sign: bool| {
        let word: String = c[at..word(at)].iter().collect();
        let rest: String = c[at..line(at)].iter().collect();
        let behind = rest.split_once(HIDDEN).map_or("", |(_, r)| r.trim_start());
        word.contains(HIDDEN) && (!sign || behind.is_empty() || behind.starts_with(['/', '"', '\'', '\u{2026}']) || behind.starts_with("..."))
    };
    let mut out = vec![];
    for i in 0..w.len() {
        let names = |n: &usize| w.get(i..i + n).is_some_and(|p| secret_words(&p.iter().map(|w| w.2.as_str()).collect::<Vec<_>>().join(" ")));
        let Some(n) = (1..=4).rev().find(names) else { continue };
        let last = &w[i + n - 1];
        // What says that it comes now: a sign, a new line, or "is".
        let mut at = skip(last.1);
        let (mut sign, mut verb) = (signs(last.1, at), false);
        if let Some(e) = w.iter().find(|x| x.0 == at).filter(|x| IS.contains(&x.2.as_str())).map(|x| x.1) {
            verb = true;
            at = skip(e);
            sign |= signs(e, at);
        }
        let from = at;
        let mut to = at;
        // Signs alone may be all of it, or only stand between it and its name. Then both go.
        while at < c.len() && !number(at, word(at)) && !letters(at, word(at)) {
            let e = word(at);
            let said: String = c[at..e].iter().collect();
            sign |= matches!(said.as_str(), "/" | "-" | "\u{2013}" | "\u{2014}");
            if (sign || verb) && !said.chars().all(|c| matches!(c, '"' | '\'' | '\u{201c}' | '\u{201d}' | ')' | ']')) {
                to = e;
            }
            at = space(e);
        }
        if at < c.len() {
            if marked(at, sign) {
                continue;
            }
            let e = word(at);
            let said = crate::deed::low(&c[at..e].iter().collect::<String>()).trim_matches(|c: char| !c.is_alphanumeric()).to_string();
            if MANY.contains(&last.2.as_str()) && (sign || several(at)) {
                to = c.len();
            } else if sign {
                to = line(at);
            } else if number(at, e) || verb && !ORDINARY.contains(&said.as_str()) {
                to = e;
                // "48 21"
                loop {
                    let next = space(to);
                    if next >= c.len() || !number(next, word(next)) || letters(next, word(next)) {
                        break;
                    }
                    to = word(next);
                }
            }
        }
        if to > from {
            out.push((from, to));
        }
    }
    one_after_the_other(out)
}
/// The same text without them, in one line. It is masked as it stands, since a line that ends says something, and once more when it
/// has become one line, since what belongs together may only then stand together.
pub fn masked_line(text: &str) -> String {
    mask(&clean(&mask(text).replace("\r\n", "\n").replace(['\r', '\n'], " / ")))
}
/// The same text without them.
pub fn mask(text: &str) -> String {
    let c: Vec<char> = text.chars().collect();
    let (mut out, mut at) = (String::new(), 0);
    for (from, to) in one_after_the_other([numbers(text), told(text)].concat()) {
        out.extend(&c[at..from]);
        out += HIDDEN;
        at = to;
    }
    out.extend(&c[at..]);
    if codes::find(&out).is_none() {
        return out;
    }
    // Which of the words is the code is not always certain, so none of those that could be one stays.
    let could = |w: &str| {
        let core: Vec<char> = w.chars().filter(|c| c.is_alphanumeric()).collect();
        let n = core.iter().filter(|c| digit(**c).is_some()).count();
        n >= 3 && core.len() <= 10 || n >= 1 && (6..=10).contains(&core.len()) && core.iter().all(|c| c.is_ascii_uppercase() || digit(*c).is_some())
    };
    out.split(' ').map(|w| if could(w) { HIDDEN } else { w }).collect::<Vec<_>>().join(" ")
}
/// Where the marks stand in a text that was masked.
fn marks(masked: &str) -> Vec<(usize, usize)> {
    masked.match_indices(HIDDEN).map(|(i, m)| (masked[..i].chars().count(), m.len())).map(|(i, n)| (i, i + n)).collect()
}
/// The beginning of a text that was masked, never with half a mark at its end.
pub fn head(masked: &str, most: usize) -> String {
    let short = cut(masked, most);
    if short == masked {
        return short;
    }
    let to = short.chars().count() - 1;
    match marks(masked).iter().find(|(a, b)| *a < to && to < *b) {
        Some((_, b)) => masked.chars().take(*b).chain(['…']).collect(),
        None => short,
    }
}
/// The same for its end.
fn tail(masked: &str, most: usize) -> String {
    let from = masked.chars().count().saturating_sub(most);
    let from = marks(masked).iter().find(|(a, b)| *a < from && from < *b).map_or(from, |m| m.0);
    masked.chars().skip(from).collect()
}
/// The last thing that a list passes on its way out, whoever has made it. Each thing is masked by itself, so that its number stays, and
/// lines that belong to none are masked together.
pub fn gate(text: &str) -> String {
    let begins = |l: &str| l.strip_prefix('[').and_then(|r| r.split_once("] ")).filter(|(n, _)| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit())).map(|(n, _)| n.len() + 3);
    let head = |l: &str| ["in front, ", "behind it, the window:", "page: ", "("].iter().any(|b| l.starts_with(b));
    let mut parts: Vec<String> = vec![];
    for l in text.split('\n') {
        match parts.last_mut() {
            Some(p) if begins(l).is_none() && !head(l) && begins(p).is_none() && !head(p) => *p += &format!("\n{l}"),
            _ => parts.push(l.into()),
        }
    }
    let one = |p: &String| {
        let n = begins(p).unwrap_or(0);
        format!("{}{}", &p[..n], mask(&p[n..]))
    };
    parts.iter().map(one).collect::<Vec<_>>().join("\n")
}
/// What a thing is called: by itself, or by the text in front of it.
pub fn called<'a>(l: &'a Look, t: &'a Thing) -> &'a str {
    if !t.name.trim().is_empty() || !t.kind.takes_text() {
        return &t.name;
    }
    let at = l.things.iter().position(|x| std::ptr::eq(x, t)).or_else(|| l.things.iter().position(|x| x == t));
    at.and_then(|i| l.things[..i].last()).filter(|b| b.kind == super::Kind::Text && b.layer == t.layer).map_or("", |b| &b.name)
}
/// Only the name and the value together say that it is a secret: "Your code" and "482913".
pub fn both(name: &str, value: &str) -> bool {
    !value.trim().is_empty() && !hides(value) && !hides(name) && hides(&format!("{}: {value}", clean(name)))
}
/// Whether a picture of this window may be taken and sent: it may be read, and nothing on it is a secret or could not be read to
/// its end.
pub fn may_picture(l: &Look) -> bool {
    let bad = |t: &Thing| {
        let name = called(l, t);
        t.secret || t.more || secret_name(name) || hides(&t.name) || hides(&t.value) || both(name, &t.value) || hides(&t.shown) || both(name, &t.shown)
    };
    // Two texts, one after the other: "Your code", and the code.
    let after = |t: &[Thing]| t[0].kind == super::Kind::Text && t[0].layer == t[1].layer && both(&t[0].name, &t[1].name);
    !l.dark && !l.things.windows(2).any(after) && super::door(l) == super::Door::Open && !l.things.iter().any(bad) && !hides(&l.title) && !l.dialogs.iter().any(|d| hides(d) || secret_name(d))
}
/// What a field calls itself where only a password, a code or a card is written.
pub fn secret_name(name: &str) -> bool {
    let low = crate::deed::low(name);
    let w: Vec<&str> = low.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).collect();
    (0..w.len()).any(|i| (1..=4).any(|n| w.get(i..i + n).is_some_and(|p| secret_words(&p.join(" ")))))
}
/// These very words, small and with one space between them.
fn secret_words(phrase: &str) -> bool {
    const WORDS: &[&str] = &["password", "passcode", "passphrase", "pin", "otp", "cvv", "cvc", "cvv2", "cvc2", "csc", "iban", "ssn", "pwd", "باسورد", "الباسورد", "باسوورد"];
    const PHRASES: &[&str] = &[
        "security code", "verification code", "one time code", "authentication code", "login code", "2fa code", "backup code", "recovery code", "recovery key", "recovery phrase", "mnemonic", "secret key", "private key", "seed phrase", "api key", "access token", "card number", "card no",
        "credit card", "debit card", "expiry date", "expiration date", "name on card", "account number", "national id", "passport number", "social security", "enter code", "enter the code", "6 digit code", "كلمه السر", "كلمه المرور", "كلمه سر", "كلمه مرور", "الرقم السري", "رقم سري", "الرمز السري", "رمز المرور", "رمز الدخول", "كود الدخول",
        "رمز التحقق", "كود التحقق", "رمز الامان", "رقم البطاقه", "رقم الكارت", "رقم الحساب", "الرقم القومي", "رقم جواز", "رقم جواز السفر", "تاريخ الانتهاء",
    ];
    WORDS.contains(&phrase) || PHRASES.contains(&phrase)
}

/// Without quotation marks that would end the name, and in one line.
fn quoted(text: &str, most: usize) -> String {
    format!("\"{}\"", head(&mask(&clean(&mask(text))), most).replace('"', "'"))
}
fn line(look: &Look, t: &Thing) -> String {
    let mut l = format!("{} {}", t.kind.word(), quoted(&t.name, if t.kind.usable() { NAME } else { LONG }));
    let (name, says) = (called(look, t), !t.value.is_empty() && t.value != t.name);
    if t.secret || (t.kind.takes_text() || says) && secret_name(name) {
        l += " ";
        l += SECRET;
    } else if both(name, &t.value) {
        l += &format!(" = \"{HIDDEN}\"");
    } else if t.kind.takes_text() || says {
        // All of it is masked, and only then cut.
        let v = masked_line(&whole(t));
        // Of a long text its end counts too: that is where one writes on.
        let v = if v.chars().count() > VALUE + 60 { format!("{} ... {}", head(&v, VALUE), tail(&v, 60)) } else { v };
        l += &format!(" = \"{}\"", v.replace('"', "'"));
        if !t.shown.is_empty() {
            l += &format!(", which shows \"{}\"", head(&masked_line(&t.shown), VALUE).replace('"', "'"));
        }
    }
    match t.on {
        Some(true) if matches!(t.kind, super::Kind::Checkbox | super::Kind::Button) => l += " on",
        Some(false) if matches!(t.kind, super::Kind::Checkbox | super::Kind::Button) => l += " off",
        Some(true) => l += " (chosen)",
        _ => {}
    }
    if t.focused {
        l += " (focused)";
    }
    l
}
/// The value. Where there was more than was read, what stands at the end may be the first half of a number, and goes.
fn whole(t: &Thing) -> String {
    if !t.more {
        return t.value.clone();
    }
    let mut v = t.value.trim_end();
    loop {
        let last = v.rsplit(char::is_whitespace).next().unwrap_or("");
        let first = v.len() == t.value.trim_end().len();
        if last.is_empty() || !first && !last.chars().any(|c| digit(c).is_some()) {
            break;
        }
        v = if last.chars().count() > 60 { last_letters(v) } else { v[..v.len() - last.len()].trim_end() };
        if last.chars().count() > 60 {
            break;
        }
    }
    format!("{v} {HIDDEN}")
}
/// Up to the last letter, in a word that is too long to go whole.
fn last_letters(v: &str) -> &str {
    v.trim_end_matches(|c: char| digit(c).is_some() || !c.is_alphanumeric())
}
/// Texts that follow each other become one, and a text that only says again what the button around it is called goes.
pub fn together(things: Vec<Thing>) -> Vec<Thing> {
    let mut out: Vec<Thing> = vec![];
    let mut inside: Option<Thing> = None;
    for mut t in things {
        if t.kind != super::Kind::Text {
            if t.kind.usable() {
                inside = Some(t.clone());
            }
            out.push(t);
            continue;
        }
        t.name = clean(&t.name);
        let within = |a: &Thing| t.place.0 >= a.place.0 && t.place.1 >= a.place.1 && t.place.2 <= a.place.2 && t.place.3 <= a.place.3;
        let said = t.name.is_empty() || inside.as_ref().is_some_and(|a| within(a) && (a.name.contains(&t.name) || clean(&a.value).contains(&t.name)));
        if said {
            continue;
        }
        match out.last_mut() {
            Some(l) if l.kind == super::Kind::Text && l.layer == t.layer && l.name.chars().count() + t.name.chars().count() < LONG => {
                l.name = format!("{} {}", l.name, t.name);
                l.place = (l.place.0.min(t.place.0), l.place.1.min(t.place.1), l.place.2.max(t.place.2), l.place.3.max(t.place.3));
            }
            _ => out.push(t),
        }
    }
    out
}
/// The address as it is shown: without what stands behind the "?", which may hold a key.
fn address(page: &str) -> String {
    let p = page.split(['?', '#']).next().unwrap_or("");
    head(&mask(p.strip_prefix("https://").unwrap_or(p)), 120)
}

pub fn list(l: &Look) -> List {
    let mut head = format!("{}: {}", self::head(&mask(&clean(&l.program)), 40), quoted(&l.title, NAME));
    if let Some(p) = l.pages.first() {
        head += &format!("\npage: {}", address(p));
    }
    // What is open in front of the window comes first, the newest at the top.
    let mut order: Vec<usize> = (0..l.things.len()).collect();
    order.sort_by_key(|i| std::cmp::Reverse(l.things[*i].layer));
    let lines: Vec<String> = l.things.iter().map(|t| line(l, t)).collect();
    let middle = |t: &Thing| ((t.place.0 + t.place.2) / 2, (t.place.1 + t.place.3) / 2);
    let from = l.focus().map(middle).unwrap_or((l.place.0, l.place.1));
    let far = |t: &Thing| {
        let m = middle(t);
        (m.0 - from.0).unsigned_abs() + (m.1 - from.1).unsigned_abs()
    };
    // Where not all of it has room: dialogs, then what is nearest to the focus.
    let mut near = order.clone();
    near.sort_by_key(|i| (l.things[*i].layer == 0, !l.things[*i].focused, far(&l.things[*i])));
    let (mut room, mut stays) = (CHARS - head.len().min(1000) - 100, vec![false; lines.len()]);
    for i in near.into_iter().take(LINES) {
        let long = lines[i].chars().count() + 7;
        if long > room {
            break;
        }
        room -= long;
        stays[i] = true;
    }
    let (mut text, mut shown, mut layer) = (head, vec![], u32::MAX);
    for i in order.into_iter().filter(|i| stays[*i]) {
        let of = l.things[i].layer;
        if of != layer && (of > 0 || layer != u32::MAX) {
            let title = (of as usize).checked_sub(1).and_then(|n| l.dialogs.get(n)).filter(|t| !t.is_empty());
            text += &match (of, title) {
                (0, _) => "\nbehind it, the window:".into(),
                (_, Some(t)) => format!("\nin front, the dialog {}:", quoted(t, NAME)),
                _ => "\nin front, a menu or a dialog:".to_string(),
            };
        }
        layer = of;
        shown.push(i);
        text += &format!("\n[{}] {}", shown.len(), lines[i]);
    }
    let left = l.things.len() - shown.len();
    if left > 0 {
        text += &format!("\n({left} more things are not in this list)");
    }
    if !l.unread.is_empty() {
        text += "\n(a part of the page is not read, and nothing can be done in it)";
    }
    List { text, shown }
}

#[cfg(test)]
mod tests {
    use super::super::Kind;
    use super::*;

    fn thing(kind: Kind, name: &str) -> Thing {
        Thing { kind, name: name.into(), ..Default::default() }
    }
    fn look(things: Vec<Thing>) -> Look {
        Look { program: "Notepad".into(), title: "a.txt".into(), things, ..Default::default() }
    }
    #[test]
    fn one_line_for_each() {
        let l = look(vec![
            thing(Kind::Button, "Save"),
            Thing { value: "list.txt".into(), focused: true, ..thing(Kind::Edit, "File name") },
            Thing { on: Some(true), ..thing(Kind::Checkbox, "Bold") },
            thing(Kind::Text, "3 items"),
            Thing { on: Some(true), ..thing(Kind::Tab, "Home") },
            Thing { value: "a\nb".into(), ..thing(Kind::Document, "") },
            Thing { value: "40".into(), ..thing(Kind::Slider, "Volume \"up\"") },
        ]);
        let t = list(&l);
        assert_eq!(
            t.text,
            "Notepad: \"a.txt\"\n[1] button \"Save\"\n[2] edit \"File name\" = \"list.txt\" (focused)\n[3] checkbox \"Bold\" on\n[4] text \"3 items\"\n[5] tab \"Home\" (chosen)\n[6] document \"\" = \"a / b\"\n[7] slider \"Volume 'up'\" = \"40\""
        );
        assert_eq!((t.thing(2), t.thing(0), t.thing(8)), (Some(1), None, None));
    }
    #[test]
    fn a_dialog_comes_first() {
        let mut l = look(vec![thing(Kind::Button, "Behind"), Thing { layer: 1, ..thing(Kind::Button, "Save") }, Thing { layer: 2, ..thing(Kind::MenuItem, "Copy") }]);
        l.dialogs = vec!["Save as".into(), String::new()];
        let t = list(&l);
        assert_eq!(t.text, "Notepad: \"a.txt\"\nin front, a menu or a dialog:\n[1] menu item \"Copy\"\nin front, the dialog \"Save as\":\n[2] button \"Save\"\nbehind it, the window:\n[3] button \"Behind\"");
        assert_eq!(t.shown, [2, 1, 0]);
    }
    #[test]
    fn never_more_than_there_is_room_for() {
        let long = "word ".repeat(100);
        let mut v: Vec<Thing> = (0..600).map(|i| Thing { place: (0, i * 10, 10, i * 10 + 10), value: long.clone(), ..thing(Kind::Edit, &format!("field {i}")) }).collect();
        v[300].focused = true;
        v.push(Thing { layer: 1, place: (0, 90_000, 5, 90_005), ..thing(Kind::Button, "In the dialog") });
        let t = list(&look(v.clone()));
        assert!(t.text.chars().count() <= CHARS && t.shown.len() < 250, "{} {}", t.text.chars().count(), t.shown.len());
        assert!(t.text.contains("In the dialog") && t.shown.contains(&300) && t.shown.contains(&301) && !t.shown.contains(&0) && !t.shown.contains(&599));
        assert!(t.text.ends_with(&format!("({} more things are not in this list)", 601 - t.shown.len())));
        for x in &mut v {
            x.value.clear();
        }
        let t = list(&look(v));
        assert_eq!(t.shown.len(), LINES);
        assert!(t.shown[1..].windows(2).all(|w| w[0] < w[1]), "in their order");
    }
    #[test]
    fn a_password_is_never_in_it() {
        let secret = Thing { secret: true, value: "hunter2".into(), ..thing(Kind::Edit, "Password") };
        // One that forgot to say that it is one.
        let named = Thing { value: "hunter2".into(), ..thing(Kind::Edit, "Your PIN") };
        let t = list(&look(vec![secret, named])).text;
        assert!(!t.contains("hunter2") && t.matches(SECRET).count() == 2, "{t}");
    }
    #[test]
    fn numbers_of_cards_and_codes_are_taken_out() {
        for (t, m) in [
            ("4111 1111 1111 1111", "(hidden)"),
            ("card 4111-1111-1111-1111 ok", "card (hidden) ok"),
            ("5500000000000004", "(hidden)"),
            ("٤١١١١١١١١١١١١١١١", "(hidden)"),
            ("1234 5678 9012 3456", "(hidden)"),
            ("29001011234567", "(hidden)"),
            ("pay to EG380019000500000000263180002 now", "pay to (hidden) now"),
            ("Your login code is 482913", "Your login code is (hidden)"),
            ("رمز التحقق: ٤٨٢٩١٣", "رمز التحقق: (hidden)"),
            ("Verification code: 7KQ2XM", "Verification code: (hidden)"),
        ] {
            assert!(hides(t), "{t}");
            assert_eq!(mask(t), m);
            let l = list(&look(vec![Thing { value: t.into(), ..thing(Kind::Edit, "x") }, thing(Kind::Text, t), thing(Kind::Button, t)])).text;
            assert_eq!(l.matches(HIDDEN).count(), 3, "{l}");
        }
        for t in ["+20 100 123 4567", "010 1234 5678", "2026-12-29 18:00", "1,234,567,890,123.50", "Order 123456", "4200 * 15%", "630", "3.14159265358979", "Room 204512", ""] {
            assert!(!hides(t), "{t}");
            assert_eq!(mask(t), t);
        }
        // Not cut in half either.
        let l = list(&look(vec![Thing { value: format!("{} 4111 1111 1111 1111 {}", "x".repeat(188), "y".repeat(45)), ..thing(Kind::Document, "") }])).text;
        assert!(!l.contains("1111"), "{l}");
        let l = list(&look(vec![Thing { value: format!("{} 4111 1111 1111 1111", "x ".repeat(180)), ..thing(Kind::Document, "") }])).text;
        assert!(!l.contains("1111") && l.contains(HIDDEN), "{l}");
    }
    #[test]
    fn fields_that_are_for_his_own_hand() {
        for n in ["Password", "Current password", "PIN", "Enter PIN", "Card number", "Name on card", "Security code", "CVV", "كلمة السر", "كلمة المرور", "الرقم القومي", "OTP", "رقم البطاقة", "API key", "Verification code"] {
            assert!(secret_name(n), "{n}");
        }
        for n in ["File name", "Pinned", "Zip code", "Source code", "Shopping list", "Card title", "Spinner", "اسم الملف", "Search", "Opinion", "Key"] {
            assert!(!secret_name(n), "{n}");
        }
    }
    #[test]
    fn the_address_without_its_secrets() {
        let mut l = look(vec![]);
        l.pages = vec!["https://github.com/a/b?token=abc#x".into()];
        assert_eq!(list(&l).text, "Notepad: \"a.txt\"\npage: github.com/a/b");
    }
    #[test]
    fn texts_that_belong_together() {
        let at = |l: i32, t: i32, r: i32, b: i32, x: Thing| Thing { place: (l, t, r, b), ..x };
        let v = together(vec![
            at(0, 0, 50, 20, thing(Kind::Button, "Save file")),
            at(5, 5, 40, 15, thing(Kind::Text, "Save")),
            at(60, 0, 80, 20, thing(Kind::Text, "3")),
            at(80, 0, 99, 20, thing(Kind::Text, "items")),
            thing(Kind::Text, " "),
            at(0, 30, 50, 50, thing(Kind::Link, "More")),
            at(60, 30, 80, 50, thing(Kind::Text, "More")),
        ]);
        let names: Vec<&str> = v.iter().map(|t| t.name.as_str()).collect();
        assert_eq!(names, ["Save file", "3 items", "More", "More"]);
        assert_eq!(v[1].place, (60, 0, 99, 20));
    }
}
