//! Answers to small questions, out of what the bar knows already. Never out of a code, a notification, what was copied or
//! the title of a window: an answer is copied with Enter, and may be read by whoever stands behind him.
use crate::search::{day_name, left};
use crate::state::*;
use crate::ui::g;
use crate::views::bar::{degrees, net_glyph, volume_glyph, whole_degrees};
use crate::views::widgets::sky_name;
use smooth_core::date::{self, Date};
use smooth_core::i18n::{capital, long_date, tr};
use smooth_core::question::Question;
use smooth_core::speech::Fact;
use smooth_core::when::Day;

/// The title, what stands below it, and the sign. `None`: there is nothing to say, and the rows are those of any question.
pub fn reply(st: &State, q: &Question) -> Option<(String, String, IconRef)> {
    let (title, sub, sign) = match q {
        Question::Time => (st.clock(date::minutes(st.now)), capital(&long_date(st.today())), g::CLOCK),
        Question::Date(d) => (capital(&long_date(d.date(st.today()))), String::new(), g::CALENDAR),
        Question::Battery => battery(st)?,
        Question::Weather(d) => weather(st, *d)?,
        Question::Sun(d, rise) => {
            let (date, minute) = sun(st, *d, *rise)?;
            let what = if *rise { tr("Sunrise") } else { tr("Sunset") };
            (st.clock(minute), format!("{what}, {}", long_date(date)), g::CLOCK)
        }
        Question::Song => match st.track.as_ref().filter(|t| !t.title.is_empty()) {
            Some(t) if t.playing => (t.title.clone(), t.artist.clone(), g::PLAY),
            Some(t) => (t.title.clone(), tr("Paused").into(), g::PAUSE),
            None => (tr("Nothing is playing").into(), String::new(), g::PLAY),
        },
        // Without anything to hear it from there is no loudness either.
        Question::Volume if st.sound.device.is_empty() => return None,
        Question::Volume => {
            let sub = if st.sound.muted { tr("Muted") } else { "" };
            (format!("{}%", (st.sound.volume * 100.0).round() as i32), sub.into(), volume_glyph(st))
        }
        Question::Timer => match &st.timer {
            Some(t) => {
                let sub = if t.paused.is_some() {
                    tr("Paused")
                } else if t.focus {
                    tr("Focus")
                } else {
                    tr("Timer")
                };
                (date::countdown(left(t)), sub.into(), g::TIMER)
            }
            None => (tr("No timer is running").into(), String::new(), g::TIMER),
        },
        Question::Agenda(d) => agenda(st, d.date(st.today())),
        Question::Net if !st.net.online => (tr("Not connected").into(), String::new(), g::OFFLINE),
        Question::Net if st.net.name.is_empty() => (tr("Connected").into(), String::new(), g::NETWORK),
        Question::Net => (st.net.name.clone(), tr("Connected").into(), net_glyph(st)),
        Question::Sum(x, sum) => (smooth_core::calc::show(*x), sum.clone(), g::CALC),
    };
    Some((title, sub, IconRef::Glyph(sign)))
}

/// The same for the voice. What has no row has nothing to say either.
pub fn fact(st: &State, q: &Question) -> Option<Fact> {
    reply(st, q)?;
    let today = st.today();
    Some(match q {
        Question::Time => Fact::Time,
        Question::Date(d) => Fact::Date(d.date(today)),
        Question::Battery => st.battery.as_ref().map(|b| Fact::Battery { percent: b.percent, charging: b.charging })?,
        Question::Weather(d) => {
            let (w, date) = (st.weather.as_ref()?, d.date(today));
            let (_, low, high, sky) = *w.days.iter().find(|x| x.0 == date)?;
            let now = date == today;
            Fact::Weather { date, temp: now.then(|| whole_degrees(st, w.temp)), low: whole_degrees(st, low), high: whole_degrees(st, high), sky: if now { w.sky } else { sky } }
        }
        Question::Sun(d, rise) => {
            let (date, minute) = sun(st, *d, *rise)?;
            Fact::Sun { date, rise: *rise, minute }
        }
        Question::Song => Fact::Song(st.track.as_ref().filter(|t| !t.title.is_empty()).map(|t| (t.title.clone(), t.artist.clone()))),
        Question::Volume => Fact::Volume { percent: (st.sound.volume * 100.0).round() as u8, muted: st.sound.muted },
        Question::Timer => Fact::Timer(st.timer.as_ref().map(left)),
        Question::Agenda(d) => {
            let date = d.date(today);
            let coming = st.agenda(date).into_iter().filter(|e| e.1.max(e.0) > st.now - 300);
            let mut items: Vec<(String, Option<i64>)> = coming.map(|(a, b, title, ..)| (title, (a >= date.at(0) && !(a == date.at(0) && b >= date.add(1).at(0))).then(|| date::minutes(a)))).collect();
            items.extend(st.todos.iter().filter(|t| !t.done && t.day == date).map(|t| (t.text.clone(), None)));
            Fact::Agenda { date, items }
        }
        Question::Net => Fact::Net(st.net.online.then(|| st.net.name.clone())),
        Question::Sum(x, _) => Fact::Sum(*x),
    })
}

pub fn battery(st: &State) -> Option<(String, String, char)> {
    let b = st.battery.as_ref()?;
    let tenths = usize::from(b.percent.min(100)) / 10;
    let sub = match b.minutes {
        _ if b.charging => tr("Charging").to_string(),
        _ if b.plugged => tr("Plugged in").to_string(),
        Some(m) if m > 0 => format!("{}, {}", tr("On battery"), tr("{} left").replace("{}", &date::span(i64::from(m) * 60))),
        _ => tr("On battery").to_string(),
    };
    Some((format!("{}%", b.percent), sub, if b.charging { g::CHARGING[tenths] } else { g::BATTERY[tenths] }))
}

/// Only what was fetched today: yesterday's forecast is no answer.
/// The day that was meant and its sunrise or sunset, where the forecast has it.
fn sun(st: &State, d: Day, rise: bool) -> Option<(Date, i64)> {
    let date = d.date(st.today());
    let (_, up, down) = *st.weather.as_ref()?.sun.iter().find(|x| x.0 == date)?;
    Some((date, i64::from(if rise { up } else { down })))
}
/// The town's weather and sun in one line, for the helper. Numbers and the name of the town, nothing else.
pub fn outside_now(st: &State) -> Option<String> {
    let (town, w) = (st.cfg.weather.town.as_ref()?, st.weather.as_ref()?);
    let today = st.today();
    let mut s = format!("Where he is: {}. Now {} degrees, feels like {}.", town.name, whole_degrees(st, w.temp), whole_degrees(st, w.feels));
    for date in [today, today.add(1)] {
        let day = if date == today { "Today" } else { "Tomorrow" };
        if let Some((_, low, high, sky)) = w.days.iter().find(|x| x.0 == date) {
            s += &format!(" {day}: {} to {}, {}.", whole_degrees(st, *low), whole_degrees(st, *high), sky_name(*sky));
        }
        if let Some((_, up, down)) = w.sun.iter().find(|x| x.0 == date) {
            s += &format!(" {day} sunrise {:02}:{:02}, sunset {:02}:{:02}.", up / 60, up % 60, down / 60, down % 60);
        }
    }
    Some(s)
}
fn weather(st: &State, d: Day) -> Option<(String, String, char)> {
    let (w, today) = (st.weather.as_ref()?, st.today());
    w.days.first().filter(|x| x.0 == today)?;
    let day = d.date(today);
    if day == today {
        let hour = date::minutes(st.now) / 60;
        // The hours go on into tomorrow, where they begin with 0 again.
        let mut before = None;
        let rest = w.hours.iter().take_while(|h| before.replace(h.0).is_none_or(|b| b < h.0)).filter(|h| i64::from(h.0) >= hour);
        let rain = rest.map(|h| h.3).reduce(f32::max).map(|p| tr("Chance of rain {}%").replace("{}", &format!("{p:.0}")));
        return Some((format!("{}, {}", degrees(st, w.temp), sky_name(w.sky)), rain.unwrap_or_default(), g::SUN));
    }
    let (_, low, high, sky) = w.days.iter().find(|x| x.0 == day)?;
    Some((format!("{} / {}, {}", degrees(st, *low), degrees(st, *high), sky_name(*sky)), day_name(st, day), g::SUN))
}

/// What is still to come on that day, and what is to be done then.
fn agenda(st: &State, day: Date) -> (String, String, char) {
    let own = |s: i64| format!("{} ", st.clock(date::minutes(s)));
    let events = st.agenda(day).into_iter().filter(|e| e.1.max(e.0) > st.now - 300);
    // What fills the day from its beginning to its end has no time.
    let all_day = |a: i64, b: i64| a <= day.at(0) && b >= day.add(1).at(0);
    let mut all: Vec<String> = events.map(|(a, b, title, ..)| if all_day(a, b) || a < day.at(0) { title } else { own(a) + &title }).collect();
    all.extend(st.todos.iter().filter(|t| !t.done && t.day == day).map(|t| t.text.clone()));
    if all.is_empty() {
        return (tr("Nothing planned").into(), day_name(st, day), g::CALENDAR);
    }
    let title = all.remove(0);
    let mut below: Vec<String> = all.iter().take(2).cloned().collect();
    if all.len() > 2 {
        below.push(tr("and {} more").replace("{}", &(all.len() - 2).to_string()));
    }
    (title, below.join(", "), g::CALENDAR)
}

#[cfg(test)]
mod tests {
    use super::*;
    use smooth_core::feeds::{Sky, Weather};
    use smooth_core::ics::Event;
    use smooth_core::store::Todo;
    const DAY: Date = Date { y: 2026, m: 12, d: 26 };
    /// Saturday, two in the afternoon, and nothing known yet.
    fn state() -> State {
        let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, polish: false };
        let mut st = State::new(Default::default(), look);
        st.now = DAY.at(14 * 60);
        st
    }
    fn said(st: &State, q: Question) -> Option<(String, String)> {
        reply(st, &q).map(|r| (r.0, r.1))
    }
    fn is(title: &str, sub: &str) -> Option<(String, String)> {
        Some((title.into(), sub.into()))
    }
    #[test]
    fn the_voice_knows_what_the_row_knows() {
        let mut st = state();
        let f = |st: &State, q: Question| fact(st, &q);
        assert_eq!(f(&st, Question::Time), Some(Fact::Time));
        assert_eq!(f(&st, Question::Date(Day::Tomorrow)), Some(Fact::Date(DAY.add(1))));
        // No row, no word.
        assert_eq!((f(&st, Question::Battery), f(&st, Question::Weather(Day::Today)), f(&st, Question::Volume)), (None, None, None));
        assert_eq!(f(&st, Question::Net), Some(Fact::Net(None)));
        assert_eq!(f(&st, Question::Song), Some(Fact::Song(None)));
        assert_eq!(f(&st, Question::Sum(96.0, "12 * 8".into())), Some(Fact::Sum(96.0)));
        st.todos.push(Todo { text: "Milk".into(), done: false, day: DAY });
        assert_eq!(f(&st, Question::Agenda(Day::Today)), Some(Fact::Agenda { date: DAY, items: vec![("Milk".into(), None)] }));
        assert_eq!(f(&st, Question::Agenda(Day::Tomorrow)), Some(Fact::Agenda { date: DAY.add(1), items: vec![] }));
        st.timer = Some(Timer { total: 600, ends: std::time::Instant::now(), paused: Some(std::time::Duration::from_secs(65)), focus: false });
        assert_eq!(f(&st, Question::Timer), Some(Fact::Timer(Some(65))));
    }
    #[test]
    fn what_the_bar_knows_is_said() {
        let mut st = state();
        assert_eq!(said(&st, Question::Time), is("14:00", "Saturday, December 26"));
        assert_eq!(said(&st, Question::Date(Day::Today)), is("Saturday, December 26", ""));
        assert_eq!(said(&st, Question::Song), is("Nothing is playing", ""));
        assert_eq!(said(&st, Question::Timer), is("No timer is running", ""));
        assert_eq!(said(&st, Question::Net), is("Not connected", ""));
        assert_eq!(said(&st, Question::Agenda(Day::Today)), is("Nothing planned", "Today"));
        assert_eq!(said(&st, Question::Sum(96.0, "12 * 8".into())), is("96", "12 * 8"));
        let battery = |charging, plugged, minutes| Some(smooth_platform::power::Battery { percent: 64, charging, plugged, saver: false, minutes });
        for (b, sub) in [(battery(true, true, Some(30)), "Charging"), (battery(false, true, Some(30)), "Plugged in"), (battery(false, false, Some(130)), "On battery, 2h 10m left"), (battery(false, false, None), "On battery")] {
            st.battery = b;
            assert_eq!(said(&st, Question::Battery), is("64%", sub));
        }
        (st.sound.device, st.sound.volume, st.sound.muted) = ("x".into(), 0.3, true);
        assert_eq!(said(&st, Question::Volume), is("30%", "Muted"));
        st.timer = Some(Timer { total: 600, ends: std::time::Instant::now(), paused: Some(std::time::Duration::from_secs(65)), focus: false });
        assert_eq!(said(&st, Question::Timer), is("1:05", "Paused"));
        (st.net.online, st.net.name) = (true, "Attic".into());
        assert_eq!(said(&st, Question::Net), is("Attic", "Connected"));
    }
    #[test]
    fn what_it_does_not_know_it_does_not_say() {
        let st = state();
        for q in [Question::Battery, Question::Weather(Day::Today), Question::Volume] {
            assert!(reply(&st, &q).is_none(), "{q:?}");
        }
    }
    #[test]
    fn the_weather_is_of_today_or_it_is_none() {
        let mut st = state();
        let hours = [(13, 90.0), (14, 10.0), (20, 35.0), (23, 5.0), (0, 80.0)].map(|(h, p)| (h, 20.0, Sky::Clear, p)).to_vec();
        let days = vec![(DAY, 12.0, 21.0, Sky::Clear), (DAY.add(1), 9.4, 18.6, Sky::Rain)];
        st.weather = Some(Weather { sun: vec![], temp: 20.6, feels: 20.0, wind: 1.0, humidity: 1.0, sky: Sky::Partly, day: true, hours, days });
        // Neither the hour that is over nor the night after counts.
        assert_eq!(said(&st, Question::Weather(Day::Today)), is("21°, Partly cloudy", "Chance of rain 35%"));
        st.now += date::DAY;
        assert_eq!(said(&st, Question::Weather(Day::Today)), None);
    }
    #[test]
    fn a_day_says_what_is_left_of_it() {
        let mut st = state();
        let event = |title: &str, a: i64, b: i64, all_day| Event { title: title.into(), place: String::new(), start: DAY.at(a), end: DAY.at(b), all_day };
        st.events = vec![event("Breakfast", 540, 600, false), event("Dentist", 1020, 1050, false), event("Fair", 0, 1440, true)];
        let todo = |text: &str, done, day| Todo { text: text.into(), done, day };
        st.todos = vec![todo("Milk", false, DAY), todo("Bread", true, DAY), todo("Rent", false, DAY.add(1)), todo("Soap", false, DAY)];
        assert_eq!(said(&st, Question::Agenda(Day::Today)), is("Fair", "17:00 Dentist, Milk, and 1 more"));
    }
    /// Codes, messages, what was copied and what the windows are called.
    #[test]
    fn nothing_private_is_an_answer() {
        const SECRET: &str = "Zanzibar";
        let mut st = state();
        let until = std::time::Instant::now() + std::time::Duration::from_secs(60);
        st.code = Some(Code { digits: SECRET.into(), from: SECRET.into(), copied: false, until });
        st.wins = vec![smooth_platform::wins::Win { hwnd: 7, title: SECRET.into(), aumid: String::new(), exe: SECRET.into(), pid: 1, minimized: false, monitor: 1 }];
        st.stash.push(smooth_core::stash::StashKind::Text(SECRET.into()), 1, None);
        (st.active, st.brain_said) = (7, SECRET.into());
        let all = [Question::Time, Question::Date(Day::Any), Question::Battery, Question::Weather(Day::Any), Question::Song, Question::Volume, Question::Timer, Question::Agenda(Day::Any), Question::Net];
        for q in all {
            let r = reply(&st, &q);
            assert!(r.is_none_or(|r| !r.0.contains(SECRET) && !r.1.contains(SECRET)), "{q:?}");
        }
    }
}
