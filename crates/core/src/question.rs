//! Small questions that this laptop can answer by itself: "what time is it", «البطارية كام». The rest is for Claude.
use crate::calc;
use crate::deed::{all_of, begins, ends, greeted, longest, low, number, polite, words};
use crate::when::{self, Day, When};

#[derive(Clone, Debug, PartialEq)]
pub enum Question {
    Time,
    Date(Day),
    Battery,
    Weather(Day),
    /// When the sun rises (`true`) or sets.
    Sun(Day, bool),
    Song,
    Volume,
    Timer,
    Agenda(Day),
    Net,
    /// The result, and the sum as it was understood.
    Sum(f64, String),
}

const TELL: &[&str] = &["tell me", "do you know", "قولي", "تقولي", "قوللي", "تقوللي", "هو", "هي"];
/// Questions that name no day, or the day is what is asked for.
const ASKED: &[(Question, &[&str])] = &[
    (Question::Time, &["what time is it", "whats the time", "what is the time", "what time is it right", "الساعه كام", "كام الساعه", "الساعه كم", "كم الساعه", "الوقت كام"]),
    (Question::Date(Day::Today), &["what day is it", "whats the date", "what is the date", "what date is it", "whats todays date", "what is todays date", "todays date", "what day is today", "whats today"]),
    (Question::Date(Day::Today), &["النهارده ايه", "النهارده كام", "انهارده ايه", "انهارده كام", "النهارده يوم ايه", "النهارده كام في الشهر", "تاريخ النهارده", "تاريخ النهارده ايه", "ايه النهارده", "التاريخ ايه", "التاريخ كام", "التاريخ كام النهارده", "التاريخ ايه النهارده", "النهارده التاريخ كام", "النهارده التاريخ ايه", "احنا يوم ايه", "احنا كام في الشهر"]),
    (Question::Date(Day::Tomorrow), &["بكره ايه", "بكره كام", "بكره يوم ايه", "بكره كام في الشهر", "تاريخ بكره", "تاريخ بكره ايه"]),
    (Question::Battery, &["how much battery", "how much battery do i have", "how much battery do i have left", "how much battery is left", "how much battery left", "whats my battery", "whats the battery", "whats my battery at", "whats my battery level", "whats the battery level", "battery level", "hows my battery", "hows the battery"]),
    (Question::Battery, &["البطاريه كام", "الشحن كام", "البطاريه فيها كام", "البطاريه فيها كام في الميه", "البطاريه كام في الميه", "فاضل كام في البطاريه", "البطاريه فاضل فيها كام", "فاضل قد ايه في البطاريه", "نسبه البطاريه كام", "الشحن فيه كام", "اللابتوب فيه شحن كام"]),
    (Question::Song, &["what song is this", "whats this song", "what song is playing", "whats playing", "what is playing", "whats playing right", "who sings this", "who sings this song", "who is singing", "whos singing", "whats the name of this song"]),
    (Question::Song, &["ايه الاغنيه دي", "الاغنيه دي ايه", "اسم الاغنيه ايه", "اسم الاغنيه دي ايه", "مين بيغني", "مين بيغني دي", "مين اللي بيغني دي", "مين اللي بيغني", "ايه اللي شغال", "ايه اسم الاغنيه", "ايه اسم الاغنيه دي"]),
    (Question::Volume, &["whats the volume", "what is the volume", "how loud is it", "whats the volume at", "volume level", "how loud is the volume", "الصوت كام", "الصوت علي كام", "الصوت عامل كام"]),
    (Question::Timer, &["how much time is left", "how much time do i have left", "how much time left", "how long is left", "how long left", "how much is left on the timer", "how much time is left on the timer", "how long is left on the timer", "whats left on the timer", "time left"]),
    (Question::Timer, &["فاضل كام في التايمر", "التايمر فاضله كام", "التايمر فاضل فيه كام", "فاضل قد ايه في التايمر", "التايمر فاضله قد ايه", "فاضل كام دقيقه", "التايمر فيه كام"]),
    (Question::Net, &["am i online", "what wifi am i on", "which wifi am i on", "what wi-fi am i on", "which wi-fi am i on", "whats my wifi", "what network am i on", "am i connected", "is the internet working"]),
    (Question::Net, &["علي انهي واي فاي", "علي انهي شبكه", "انا علي انهي واي فاي", "انا علي انهي شبكه", "الواي فاي اسمه ايه", "النت شغال", "متوصل بالنت", "متوصل علي انهي واي فاي"]),
];
/// Questions about a day, which stands in front of them or behind them, or goes without saying: today.
const DAILY: &[(fn(Day) -> Question, &[&str])] = &[
    (Question::Date, &["what day is it", "what day is", "whats the date", "what is the date"]),
    (Question::Weather, &["whats the weather", "whats the weather like", "what is the weather", "what is the weather like", "hows the weather", "how is the weather", "how is the weather looking", "hows the weather looking", "whats the weather going to be", "whats the weather going to be like", "whats the weather gonna be", "whats the weather gonna be like", "whats the forecast", "whats the temperature", "what is the temperature", "how hot is it", "how cold is it", "how warm is it"]),
    (Question::Weather, &["will it rain", "is it going to rain", "is it gonna rain", "is it raining", "does it rain", "do i need an umbrella"]),
    (Question::Weather, &["الجو عامل ايه", "الجو ايه", "الجو عامل ازاي", "الجو ازاي", "اخبار الجو", "اخبار الجو ايه", "الجو هيبقي عامل ايه", "الجو هيكون عامل ايه", "الجو هيبقي ايه", "ايه اخبار الجو", "هتمطر", "الدنيا هتمطر", "الدنيا بتمطر", "الطقس ايه", "الطقس عامل ايه", "درجه الحراره كام"]),
    (|d| Question::Sun(d, true), &["sunrise", "sunrise time", "the sunrise time", "when is sunrise", "when is the sunrise", "when is the sunrise time", "what time is sunrise", "what time is the sunrise", "whats the sunrise time", "what is the sunrise time", "what time does the sun rise", "when does the sun rise", "when will the sun rise", "what time is sunrise at"]),
    (|d| Question::Sun(d, false), &["sunset", "sunset time", "the sunset time", "when is sunset", "when is the sunset", "when is the sunset time", "what time is sunset", "what time is the sunset", "whats the sunset time", "what is the sunset time", "what time does the sun set", "when does the sun set", "when will the sun set", "what time is sunset at"]),
    (|d| Question::Sun(d, true), &["الشروق امتي", "الشروق الساعه كام", "الشمس هتطلع امتي", "الشمس بتطلع امتي", "الشمس هتطلع الساعه كام", "ميعاد الشروق", "ميعاد الشروق ايه"]),
    (|d| Question::Sun(d, false), &["الغروب امتي", "الغروب الساعه كام", "الشمس هتغرب امتي", "الشمس بتغرب امتي", "الشمس هتغرب الساعه كام", "ميعاد الغروب", "ميعاد الغروب ايه"]),
    (Question::Agenda, &["what do i have", "what do i have on", "what do i have planned", "whats on my calendar", "what is on my calendar", "what do i have on my calendar", "what am i doing", "whats on my schedule", "whats my schedule", "do i have anything", "do i have anything on", "whats on my to-do list", "whats on my list", "whats my day like"]),
    (Question::Agenda, &["عندي ايه", "انا عندي ايه", "عندي مواعيد ايه", "عندي حاجه", "ورايا ايه", "انا ورايا ايه", "مواعيدي ايه"]),
];
/// Whether what he said has to do with the weather, the sun or where he is. Only then are the town and its weather told to
/// the helper.
pub fn about_outside(said: &str) -> bool {
    const PARTS: &[&str] = &["weather", "forecast", "temperature", "degrees", "rain", "umbrella", "sunrise", "sunset", "sunny", "outside", "jacket", "hoodie", "wear", "cold", "warm", "windy", "الجو", "الطقس", "مطر", "تمطر", "بتمطر", "الشمس", "شروق", "غروب", "برد", "الحر", "حرارة", "البس", "هلبس", "بره"];
    const WHOLE: &[&str] = &["sun", "hot", "wind", "dark", "city", "where", "حر", "فين"];
    said.to_lowercase().split(|c: char| !c.is_alphanumeric()).any(|w| WHOLE.contains(&w) || PARTS.iter().any(|p| w.starts_with(p) || (!p.is_ascii() && w.ends_with(p))))
}
/// "Weather tomorrow", but not "weather", which is the name of a panel.
const WITH_A_DAY: &[&str] = &["weather", "the weather", "الجو", "الطقس"];

/// Only if the whole text is that question.
pub fn read(text: &str) -> Option<Question> {
    if let Some(s) = sum(text) {
        return Some(s);
    }
    let all = words(text);
    let mut w = polite(greeted(&all));
    let n = begins(w, TELL);
    if n > 0 && n < w.len() {
        w = polite(&w[n..]);
    }
    if let Some((q, _)) = longest(w, ASKED).filter(|(_, n)| *n == w.len()) {
        return Some(q);
    }
    let day = |t: Option<(When, usize)>| t.and_then(|(t, n)| if let When::On(d) = t { Some((d, n)) } else { None });
    let (day, r) = match (day(when::last(w)), day(when::first(w))) {
        (Some((d, n)), _) => (Some(d), &w[..w.len() - n]),
        (_, Some((d, n))) => (Some(d), &w[n..]),
        _ => (None, w),
    };
    if day.is_some() && !r.is_empty() && all_of(r, WITH_A_DAY) {
        return day.map(Question::Weather);
    }
    let (about, _) = longest(r, DAILY).filter(|(_, n)| *n == r.len())?;
    Some(about(day.unwrap_or(Day::Today)))
}

/// "What is 12 times 8", «١٥ في ٤»: at least two numbers and what is to be done with them, and nothing else.
fn sum(text: &str) -> Option<Question> {
    const FRONT: &[&str] = &["what is", "whats", "how much is", "calculate", "how much are", "كام", "احسب", "احسبلي", "يعني كام", "كم"];
    const END: &[&str] = &["كام", "بكام", "يساوي كام", "يساوي", "تساوي كام", "بيساوي كام", "equals", "equals what", "كم"];
    const SIGNS: &[(&str, &[&str])] = &[
        ("% of", &["percent of", "per cent of", "% of", "في الميه من", "في المائه من", "بالميه من", "% من"]),
        ("%", &["percent", "per cent", "في الميه", "في المائه", "بالميه"]),
        ("+", &["plus", "+", "زائد", "زايد"]),
        ("-", &["minus", "-", "ناقص"]),
        ("×", &["times", "multiplied by", "x", "×", "*", "في", "ضرب", "مضروب في"]),
        ("÷", &["divided by", "over", "÷", "/", "علي", "مقسوم علي", "اقسم علي", "قسمه"]),
        ("^", &["^", "to the power of"]),
    ];
    // Here the signs are what counts, so only a comma or a question mark goes from the end of a word.
    let all: Vec<&str> = text.split_whitespace().map(|w| w.trim_end_matches([',', '?', '؟', '!', '=', '،'])).map(|w| w.strip_suffix('.').unwrap_or(w)).filter(|w| !w.is_empty()).collect();
    let w = polite(greeted(&all));
    let w = &w[begins(w, TELL)..];
    let front = begins(w, FRONT);
    let w = &w[front..];
    let end = ends(w, END);
    let w = &w[..w.len() - end];
    // "12-25" alone may be a date, "24/7" is no sum at all, and "1920x1080" is a screen.
    if w.len() == 1 && front + end == 0 && !w[0].trim_start_matches(['+', '(']).contains(['+', '*', '(', '%', '^', '×', '÷']) {
        return None;
    }
    let (mut out, mut numbers, mut signs) = (String::new(), 0, 0);
    // Two numbers with nothing between them are the number of a telephone.
    let apart = |out: &str| !out.trim_end().ends_with(|c: char| c.is_ascii_digit() || c == '%');
    let mut i = 0;
    while i < w.len() {
        if !out.is_empty() {
            out.push(' ');
        }
        if let Some((sign, n)) = longest(&w[i..], SIGNS) {
            // "15 %" is written in one piece.
            if sign.starts_with('%') {
                out.pop();
            }
            out += sign;
            signs += 1;
            i += n;
            continue;
        }
        let figures = low(w[i]).replace('٬', ",").replace('٫', ".");
        if figures.starts_with(|c: char| c.is_ascii_digit() || "(-+.".contains(c)) && figures.chars().all(|c| c.is_ascii_digit() || ".,+-*/()%^×÷x".contains(c)) {
            if figures.starts_with(|c: char| c.is_ascii_digit() || c == '.') && !apart(&out) {
                return None;
            }
            let figures = figures.replace('x', "×");
            numbers += figures.split(|c: char| !(c.is_ascii_digit() || c == '.' || c == ',')).filter(|n| !n.is_empty()).count();
            signs += figures.trim_start_matches(['-', '+']).matches(|c| "+-*/%^×÷".contains(c)).count();
            // "15% of 80"
            let of = figures.ends_with('%') && begins(&w[i + 1..], &["of", "من"]) > 0;
            out += &figures;
            if of {
                out += " of";
                i += 1;
            }
            i += 1;
            continue;
        }
        let (n, took) = number(&w[i..]).filter(|_| !["a", "an", "full", "max", "maximum"].contains(&low(w[i]).as_str()) && apart(&out))?;
        let half = n < 1.0 && begins(&w[i + took..], &["of"]) > 0;
        out += &calc::show(n);
        if half {
            out += " ×";
            signs += 1;
            i += 1;
        }
        numbers += 1;
        i += took;
    }
    // "100 minus 10 percent": what people mean by it is not what a calculator makes of it.
    let odd = out.match_indices('%').any(|(i, _)| {
        let before = out[..i].trim_end_matches(|c: char| c.is_ascii_digit() || ".,".contains(c)).trim_end();
        before.ends_with(['+', '-']) && !out[i..].starts_with("% of")
    });
    if numbers < 2 || signs == 0 || odd {
        return None;
    }
    calc::eval(&out).map(|v| Question::Sum(v, out))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::deed;
    #[test]
    fn the_sun() {
        for t in ["When is the sunrise time?", "when is sunrise", "Hey Claude, what time does the sun rise?", "الشروق امتى؟"] {
            assert_eq!(read(t), Some(Question::Sun(Day::Today, true)), "{t}");
        }
        assert_eq!(read("when is sunset tomorrow"), Some(Question::Sun(Day::Tomorrow, false)));
    }
    #[test]
    fn what_is_about_outside() {
        for t in ["should I take a jacket?", "is it too hot to run today", "what should i wear", "when is the sunrise time", "الجو عامل ايه", "هلبس ايه"] {
            assert!(about_outside(t), "{t}");
        }
        for t in ["open brave", "what did I do on Sunday", "play my hotel playlist", "who wrote this window", "tell Robin I will be late", "كلم احمد"] {
            assert!(!about_outside(t), "{t}");
        }
    }
    #[test]
    fn sums() {
        for (t, want) in [
            ("what is 12 times 8", "96"),
            ("What's 12 plus 8?", "20"),
            ("how much is 15% of 1,200", "180"),
            ("15 percent of 80", "12"),
            ("twenty five times four", "100"),
            ("100 divided by 8", "12.5"),
            ("2+2", "4"),
            ("2 + 2 =", "4"),
            ("half of 90", "45"),
            ("two hundred and fifty plus one", "251"),
            ("what is 10-3", "7"),
            ("1,200,000 / 4", "300000"),
            ("(2+3)*4", "20"),
            ("what is 5 x 5", "25"),
            ("١٥ في ٤", "60"),
            ("كام خمسة في ستة", "30"),
            ("خمسة وعشرين زائد خمسة يساوي كام؟", "30"),
            ("١٠ في المية من ٥٠٠", "50"),
            ("مية على اربعة", "25"),
            ("tell me 7 times 6", "42"),
        ] {
            let Some(Question::Sum(v, said)) = read(t) else { panic!("{t}") };
            assert_eq!(calc::show(v), want, "{t}: {said}");
        }
        assert_eq!(read("what is 12 times 8"), Some(Question::Sum(96.0, "12 × 8".into())));
        assert_eq!(read("15% of 1,200"), Some(Question::Sum(180.0, "15% of 1,200".into())));
        for t in ["42", "what is 42", "24/7", "2026-12-25", "12-25", "1920x1080", "+20 100 123 4567", "010 123-4567", "+20-100-123", "5 six plus 1", "5 apples plus 3", "10 minus 10 percent", "100 - 10%", "what is love", "في", "7-zip", "c++", "what is", "", "plus", "5 plus", "1 / 0", "x", "over 9000", "one", "a times two"] {
            assert_eq!(read(t), None, "{t}");
        }
    }
    #[test]
    fn a_day_in_front_or_behind() {
        for t in ["Will it rain tomorrow?", "بكرة هتمطر؟", "هي الدنيا هتمطر بكره", "weather tomorrow", "الجو بكرة", "Tell me what's the weather like tomorrow"] {
            assert_eq!(read(t), Some(Question::Weather(Day::Tomorrow)), "{t}");
        }
        assert_eq!(read("what's the weather?"), Some(Question::Weather(Day::Today)));
        assert_eq!(read("what do i have on friday"), Some(Question::Agenda(Day::Week(4))));
        assert_eq!(read("what day is it tomorrow"), Some(Question::Date(Day::Tomorrow)));
        // One word more, and it is a question for somebody else. And a name alone is one.
        for t in ["what's the weather in London", "what time is it in Tokyo", "how much battery does it have", "battery", "weather", "time", "date", "today", "tomorrow", "الجو", "البطارية", "what do i have to do", "whats the time tomorrow", "weather today and tomorrow", "tell me", "قولي"] {
            assert_eq!(read(t), None, "{t}");
        }
    }
    /// The lists are compared without apostrophes and capitals, so every line of them has to be found as it stands here.
    #[test]
    fn every_line_is_found() {
        for (q, list) in ASKED {
            for t in *list {
                assert_eq!(read(t).as_ref(), Some(q), "{t}");
            }
        }
        for (q, list) in DAILY {
            for t in *list {
                assert_eq!(read(&format!("{t} tomorrow")), Some(q(Day::Tomorrow)), "{t}");
            }
        }
        // None of them is an order as well.
        for t in ASKED.iter().flat_map(|a| a.1).chain(DAILY.iter().flat_map(|a| a.1)) {
            assert_eq!(deed::read(t, &|_| false), None, "{t}");
        }
    }
}
