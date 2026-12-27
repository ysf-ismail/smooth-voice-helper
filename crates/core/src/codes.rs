//! Finds one-time codes in notification text. Runs on this PC only.

const HINTS: &[&str] = &[
    "code",
    "otp",
    "one-time",
    "one time",
    "passcode",
    "verification",
    "verify",
    "login",
    "log in",
    "sign in",
    "sign-in",
    "2fa",
    "kod",
    "kodu",
    "kodem",
    "hasło jednorazowe",
    "weryfik",
    "logowani",
    "autoryz",
    "uwierzyteln",
    "código",
    "codigo",
    "codice",
    "bestätigung",
    "bestatigung",
    "كود",
    "رمز",
    "التحقق",
    // Not the bare "password": every bank writes that nobody should be told it.
    "لمرة واحد",
    "لمره واحد",
    "المرور المؤقت",
    "السر المؤقت",
    "المرور المتغير",
    "السر المتغير",
    "السري المؤقت",
    "السري المتغير",
    "المرور هي",
    "السر هي",
    "المرور الخاصة بك هي",
    "السر الخاصة بك هي",
];
/// They have "code" in their name and never send one. The last two are a person: Ramzy.
const NAMES: &[&str] = &["claude code", "visual studio code", "vs code", "رمزي", "رمزى"];
/// What follows an amount of money.
const MONEY: &[&str] = &["جنيه", "ج.م", "ريال", "درهم", "دينار", "egp", "l.e", "sar", "aed"];
/// The same in short. A longer word may begin like that.
const SHORT: &[&str] = &["جم", "ج", "le"];
/// What stands before one.
const AMOUNT: &[&str] = &["egp", "sar", "aed", "جنيه", "مبلغ", "قيمة"];
/// What stands somewhere before the last digits of a card, or before a number to call.
const OTHER: &[&str] = &["المنته", "نتهية ب", "نتهي بـ", "نتهي بال", "نتهي بأر", "نتهي بار", "نتهي برقم", "بطاقتك رقم", "بطاقة رقم", "حسابك رقم", "حساب رقم", "للاستفسار", "اتصل", "اتصال", "الساخن", "hotline", "كلمنا", "واصل مع", " ending"];
/// And what stands right before them.
const RIGHT: &[&str] = &["**", "xx", "call", "call us", "call on", "call us on", "call us at"];

fn plausible(tok: &str) -> bool {
    let n = tok.chars().count();
    let digits = tok.chars().filter(|c| c.is_ascii_digit()).count();
    if digits == n {
        return (4..=8).contains(&n) && !(n == 4 && (tok.starts_with("19") || tok.starts_with("20")));
    }
    // The hidden digits of a card.
    if tok.starts_with("XX") {
        return false;
    }
    // An amount that is glued to its currency.
    if ["EGP", "SAR", "AED", "USD", "LE"].iter().any(|m| tok.strip_prefix(m).is_some_and(|r| r.bytes().all(|b| b.is_ascii_digit()))) {
        return false;
    }
    // Mixed codes: 6-8 characters, upper case only, at least one digit.
    (6..=8).contains(&n) && digits >= 1 && tok.chars().all(|c| c.is_ascii_uppercase() || c.is_ascii_digit())
}

pub fn find(text: &str) -> Option<String> {
    // Digits are digits, in Arabic too.
    let western = |c| match c {
        '٠'..='٩' => char::from(b'0' + (c as u32 - '٠' as u32) as u8),
        '٫' => '.',
        '٬' => ',',
        c => c,
    };
    let text: String = text.chars().map(western).collect();
    let mut low = text.to_lowercase();
    for n in NAMES {
        low = low.replace(n, &" ".repeat(n.chars().count()));
    }
    if !HINTS.iter().any(|h| low.contains(h)) {
        return None;
    }
    let hint_at = HINTS.iter().filter_map(|h| low.find(h)).min().map_or(0, |at| low[..at].chars().count());
    let bytes: Vec<char> = text.chars().collect();
    let mut toks: Vec<(usize, String, bool)> = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i].is_ascii_alphanumeric() {
            let s = i;
            while i < bytes.len() && bytes[i].is_ascii_alphanumeric() {
                i += 1;
            }
            let money = s > 0 && matches!(bytes[s - 1], '$' | '€' | '£' | '#' | '.' | ',' | ':' | '/' | '+' | '@')
                || i < bytes.len() && matches!(bytes[i], ':' | '/' | '%' | '@')
                || i + 1 < bytes.len() && matches!(bytes[i], '.' | ',') && bytes[i + 1].is_ascii_digit();
            let after: String = bytes[i..].iter().skip_while(|c| c.is_whitespace() && **c != '\n').take(6).collect::<String>().to_lowercase() + " ";
            let before: Vec<char> = bytes[..s].iter().rev().skip_while(|c| c.is_whitespace() || **c == ':').take(14).copied().collect();
            let before = before.into_iter().rev().collect::<String>().to_lowercase();
            // What stands before another number belongs to that one.
            let own = before.rsplit(|c: char| c.is_ascii_digit()).next().unwrap_or("");
            // So does a currency right behind it, if a colon or a new line parts it from this one: "1500 EGP: 482913".
            let apart = bytes[..s].iter().rev().take_while(|c| c.is_whitespace() || **c == ':').any(|c| matches!(c, ':' | '\n'));
            let behind = |m: &str| apart && own.len() < before.len() && MONEY.contains(&m) && own.trim() == m;
            let short = SHORT.iter().any(|m| after.strip_prefix(m).is_some_and(|r| !r.starts_with(char::is_alphanumeric)));
            // A part of a phone number: "+20 10 12345678", "010 1234 5678".
            let part = |c: &&char| c.is_ascii_digit() || matches!(**c, ' ' | '\u{a0}' | '-' | '(' | ')');
            let from = s - bytes[..s].iter().rev().take_while(part).count();
            let whole: String = bytes[from..].iter().take_while(part).collect();
            let whole = whole.trim_matches(|c: char| !c.is_ascii_digit());
            let long = whole.bytes().filter(u8::is_ascii_digit).count();
            let phone = from > 0 && bytes[from - 1] == '+' && bytes[from].is_ascii_digit()
                || whole.starts_with('0') && (9..=13).contains(&long) && whole.len() > long && !whole.contains("  ") && !whole.contains(" - ");
            let other = short
                || phone
                || MONEY.iter().any(|m| after.starts_with(m))
                || AMOUNT.iter().any(|m| own.ends_with(m) && !behind(m))
                || OTHER.iter().any(|m| own.contains(m))
                || RIGHT.iter().any(|m| own.ends_with(m));
            let bad = other || money && !(s > 0 && bytes[s - 1] == ':' && (s < 2 || !bytes[s - 2].is_ascii_digit()));
            toks.push((s, bytes[s..i].iter().collect(), bad));
        } else {
            i += 1;
        }
    }
    // "482 913" and "482-913" are one code.
    let mut cands: Vec<(usize, String)> = Vec::new();
    for w in toks.windows(2) {
        let d3 = |t: &str| t.len() == 3 && t.bytes().all(|c| c.is_ascii_digit());
        if d3(&w[0].1) && d3(&w[1].1) && w[1].0 == w[0].0 + 4 && !w[0].2 && !w[1].2 {
            cands.push((w[0].0, format!("{}{}", w[0].1, w[1].1)));
        }
    }
    cands.extend(toks.iter().filter(|t| !t.2 && plausible(&t.1)).map(|t| (t.0, t.1.clone())));
    cands.into_iter().min_by_key(|(at, c)| (c.len() != 6, (*at as i64 - hint_at as i64).abs())).map(|c| c.1)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn numbers_that_are_no_codes() {
        assert_eq!(find("+20 10 12345678\nممكن كود الخصم؟"), None, "whoever wrote");
        assert_eq!(find("+20 10 12345678\nكود التفعيل 4829").as_deref(), Some("4829"));
        assert_eq!(find("لا تشارك الرمز السري مع أحد. تواصل معنا على 010 1234 5678"), None);
        assert_eq!(find("كود العميل 0100-123-4567"), None);
        assert_eq!(find("رمز التحقق 482913 للاستفسار 010 1234 5678").as_deref(), Some("482913"));
        assert_eq!(find("رمز التحقق 0042 للاستفسار 010 1234 5678").as_deref(), Some("0042"));
        assert_eq!(find("Your code for OSN+ 482913").as_deref(), Some("482913"), "a name that ends in +");
        assert_eq!(find("تم خصم 250 جم من بطاقتك المنتهية بالأرقام 4521. لا تشارك الرمز السري مع أحد"), None);
        assert_eq!(find("تم خصم 250 جم من بطاقتك التي تنتهي بـ 4521. لا تشارك الرمز السري مع أحد"), None);
        assert_eq!(find("Never share your OTP with anyone. Hotline: 19623"), None);
        assert_eq!(find("لا تشارك الرمز السري مع أحد. تواصل معنا على 19623"), None);
        assert_eq!(find("رمز التحقق ينتهي بعد ساعة: 482913").as_deref(), Some("482913"));
        assert_eq!(find("Your OTP is 482913\nEGP 1500.00 at Noon").as_deref(), Some("482913"));
        assert_eq!(find("الرقم السري المتغير لعملية الشراء هو 482913").as_deref(), Some("482913"));
    }
    #[test]
    fn finds() {
        assert_eq!(find("Your login code is 482913").as_deref(), Some("482913"));
        assert_eq!(find("482 913 to Twój kod weryfikacyjny").as_deref(), Some("482913"));
        assert_eq!(find("Verification code: 7KQ2XM").as_deref(), Some("7KQ2XM"));
        assert_eq!(find("Kod: 0042. Ważny 10 minut").as_deref(), Some("0042"));
        assert_eq!(find("G-123456 is your Google verification code").as_deref(), Some("123456"));
        assert_eq!(find("كود التفعيل الخاص بك هو 482913").as_deref(), Some("482913"));
        assert_eq!(find("رمز التحقق: ٤٨٢٩١٣ صالح لمدة ٥ دقائق").as_deref(), Some("482913"));
        assert_eq!(find("482913 هو رمز التحقق الخاص بك على واتساب").as_deref(), Some("482913"));
        assert_eq!(find("كلمة المرور لمرة واحدة 482913 لعملية بمبلغ 1500 جنيه").as_deref(), Some("482913"));
        assert_eq!(find("رمز التحقق 4829 لعملية بمبلغ EGP 1500 جميع الحقوق محفوظة").as_deref(), Some("4829"));
        for t in [
            "Your OTP for card ending 4521 is 482913",
            "Code for card ending in 1234: 482913",
            "We are sending 482913 as your login code",
            "We never call. Code: 482913",
            "OTP to pay 1500 EGP: 482913",
            "رمز التحقق لعملية بقيمة 1500 جنيه: 482913",
            "رمز التحقق لبطاقتك رقم 4521 هو 482913",
            "كلمة المرور المؤقتة الخاصة بك هي 482913",
            "كلمة السر المتغيرة 482913",
            "كلمة السر لمرة واحده هي 482913",
        ] {
            assert_eq!(find(t).as_deref(), Some("482913"), "{t}");
        }
    }
    #[test]
    fn ignores() {
        for t in ["Meeting at 14:30 in room 204512", "Your code review is ready, 2026", "Kod rabatowy na zakupy za 199,99 zł", "Login from 192.168.1.10", "Order #123456 login to view", "Claude Code\n1204 tests passed", "كود الخصم على 1500 جنيه", "تم الدفع 482913 بنجاح"] {
            assert_eq!(find(t), None, "{t}");
        }
        for t in [
            "تم خصم EGP 1500 من حسابك. لا تشارك كلمة السر مع أحد",
            "تم خصم EGP 1500 من حسابك. لا تشارك الرمز السري مع أحد",
            "كود الخصم على 1500 ج",
            "كود الخصم على 1500 جم",
            "كود الخصم: المبلغ: 1500",
            "كود الخصم ٢٥٠٠٫٥٠ جنيه",
            "كود الخصم EGP1500",
            "تم الخصم من بطاقتك المنتهية بـ 4521. لا تشارك الرمز السري",
            "لا تشارك الرمز السري مع أحد. للاستفسار 19623",
            "أحمد رمزي\nالعنوان 4500 متر من هنا",
            "تم خصم يوم 25/12 EGP 1500. لا تشارك الرمز السري مع أحد",
            "تم خصم 1500 جم\nلا تشارك الرمز السري مع أحد",
            "تم خصم 1500 جم، لا تشارك الرمز السري مع أحد",
            "تم خصم 1500 ج. لا تشارك الرمز السري",
            "You paid 1500 LE\nNever share your OTP",
            "تم خصم 1500 جم من بطاقتك رقم 4521. لا تشارك كلمة السر مع أحد",
            "تم خصم 1500 جم من بطاقتك رقم 4521. لا تشارك الرمز السري مع أحد",
            "تم خصم 1,500.00 جم من بطاقتك **4521. لا تشارك الرمز السري مع أحد",
            "لا تشارك الرمز السري مع أحد. للاستفسار يرجى الاتصال على 19623",
            "CIB will never ask for your OTP. For inquiries call 19666",
            "Card XXXX4521 was charged. Never share your OTP",
            "Card XXXX 4521 was charged. Never share your OTP",
        ] {
            assert_eq!(find(t), None, "{t}");
        }
    }
}
