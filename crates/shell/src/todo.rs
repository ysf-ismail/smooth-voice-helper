//! The to-do list on the desktop: today's study blocks and his own to-dos, with round ticks. Here is what is on it, how
//! it is drawn and where a click lands; the window of it is one of the cards in `desk`.
use crate::state::State;
use crate::ui::g;
use smooth_compose::{Align, Painter, TextStyle};
use smooth_core::color::Color;
use smooth_core::i18n::tr;
use smooth_core::{rect, Rect};

const HEAD: f32 = 46.0;
const ROW: f32 = 34.0;
const MORE: f32 = 22.0;
const FOOT: f32 = 8.0;
/// Where the words of a row begin; left of it is the tick.
const WORDS: f32 = 48.0;
/// The most lines it ever shows.
pub(crate) const MOST: usize = 8;

/// Whose line it is.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Which {
    /// A study block of his planner, by its id there.
    Block(String),
    /// A to-do of the bar, by its place in the list.
    Own(usize),
    /// A block that cannot be ticked, as nothing names it.
    Plain,
}
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Row {
    pub which: Which,
    pub title: String,
    pub time: String,
    pub done: bool,
    /// It is running.
    pub now: bool,
}

/// Every line there is, the blocks of today first.
pub(crate) fn rows(st: &State) -> Vec<Row> {
    let minute = smooth_core::pulse::minute(st.now);
    let day = smooth_core::pulse::today(st.now).key();
    // The blocks of today are built from these in this order, so the place tells which id each one has.
    let ids: Vec<&str> = st.plan.data.iter().flat_map(|d| d.blocks.iter().filter(|b| b.date == day)).map(|b| b.id.as_str()).collect();
    let ids = (ids.len() == st.day_blocks.len()).then_some(ids);
    let mut v: Vec<(u16, Row)> = st
        .day_blocks
        .iter()
        .enumerate()
        .map(|(i, b)| {
            let id = ids.as_ref().map(|v| v[i]).filter(|id| !id.is_empty());
            // What was just clicked shows at once; if it is refused, this goes away again.
            let done = st.plan.ticking.as_ref().filter(|t| Some(t.0.as_str()) == id).map_or(b.done, |t| t.1);
            let which = id.map_or(Which::Plain, |id| Which::Block(id.into()));
            (b.start, Row { which, title: b.title.clone(), time: st.clock(i64::from(b.start)), done, now: !done && b.start <= minute && minute < b.end })
        })
        .collect();
    v.sort_by_key(|r| r.0);
    let own = st.todos.iter().enumerate().map(|(i, t)| Row { which: Which::Own(i), title: t.text.clone(), time: String::new(), done: t.done, now: false });
    v.into_iter().map(|r| r.1).chain(own).collect()
}

/// Which lines are shown when only `most` fit, and how many are not. What runs comes before what is open, and that before
/// what is done; the ones that are shown keep their order.
pub(crate) fn pick(all: Vec<Row>, most: usize) -> (Vec<Row>, usize) {
    if all.len() <= most {
        return (all, 0);
    }
    let mut order: Vec<usize> = (0..all.len()).collect();
    order.sort_by_key(|&i| (if all[i].now { 0 } else if all[i].done { 2 } else { 1 }, i));
    order.truncate(most);
    let left = all.len() - order.len();
    (all.into_iter().enumerate().filter(|(i, _)| order.contains(i)).map(|r| r.1).collect(), left)
}

/// How high the card is with so many lines, in units.
pub(crate) fn high(lines: usize, more: bool) -> f32 {
    HEAD + lines.max(1) as f32 * ROW + if more { MORE } else { 0.0 } + FOOT
}
/// How many of `total` lines go into a card of at most `room` units.
pub(crate) fn fits(room: f32, total: usize) -> usize {
    (1..=total.min(MOST)).rev().find(|&n| high(n, total > n) <= room).unwrap_or(0)
}

/// The words cut to the width, with dots. For Arabic the dots are at its end too, which is on the left.
fn trimmed(p: &Painter, s: &str, size: f32, weight: u16, w: f32) -> String {
    if p.measure(s, size, weight) <= w {
        return s.to_string();
    }
    let chars: Vec<char> = s.chars().collect();
    let with = |n: usize| format!("{}…", chars[..n].iter().collect::<String>().trim_end());
    let (mut low, mut high) = (0, chars.len());
    while low < high {
        let mid = (low + high).div_ceil(2);
        if p.measure(&with(mid), size, weight) <= w {
            low = mid;
        } else {
            high = mid - 1;
        }
    }
    with(low)
}
fn style(size: f32, weight: u16, color: Color, align: Align) -> TextStyle {
    TextStyle { size, weight, align, color, wrap: false }
}

/// `lines` and `more` as `pick` gave them; `count`: done and all, of the whole list.
pub(crate) fn draw(p: &mut Painter, lines: &[Row], more: usize, count: (usize, usize), accent: Color) {
    let w = p.area().w;
    let white = |a: f32| Color::WHITE.alpha(a);
    p.text(tr("To do today"), rect(20.0, 13.0, w - 130.0, 24.0), style(17.0, 600, white(0.95), Align::Left));
    if count.1 > 0 {
        let said = tr("{} of {} done").replacen("{}", &count.0.to_string(), 1).replacen("{}", &count.1.to_string(), 1);
        p.text(&said, rect(w - 130.0, 17.0, 112.0, 20.0), style(12.5, 400, white(0.55), Align::Right));
    }
    if lines.is_empty() {
        p.text(tr("Nothing on the list. Enjoy it."), rect(20.0, HEAD + 6.0, w - 40.0, 22.0), style(13.5, 400, white(0.6), Align::Left));
        return;
    }
    for (i, r) in lines.iter().enumerate() {
        let y = HEAD + i as f32 * ROW;
        if r.now {
            p.fill(rect(8.0, y + 1.0, w - 16.0, ROW - 2.0), 11.0, accent.alpha(0.16));
        }
        let (cx, cy) = (27.0, y + ROW / 2.0);
        let dot = rect(cx - 9.0, cy - 9.0, 18.0, 18.0);
        if r.done {
            p.fill(dot, 9.0, accent.alpha(0.55));
            p.icon(g::CHECK, dot, 10.5, Color::BLACK.alpha(0.85));
        } else {
            p.stroke(dot, 9.0, 1.6, if r.now { accent } else { white(0.45) });
        }
        let time_w = if r.time.is_empty() { 0.0 } else { p.measure(&r.time, 12.0, 400) + 10.0 };
        let box_w = w - WORDS - 18.0 - time_w;
        let title = trimmed(p, &r.title, 14.0, if r.now { 600 } else { 400 }, box_w);
        let ink = if r.done { white(0.38) } else { white(0.94) };
        p.text(&title, rect(WORDS, cy - 10.0, box_w, 20.0), style(14.0, if r.now { 600 } else { 400 }, ink, Align::Left));
        if r.done {
            let long = p.measure(&title, 14.0, 400).min(box_w);
            p.fill(rect(WORDS, cy + 0.5, long, 1.2), 0.0, white(0.40));
        }
        if time_w > 0.0 {
            let ink = if r.now { accent } else { white(if r.done { 0.30 } else { 0.55 }) };
            p.text(&r.time, rect(w - 18.0 - time_w, cy - 9.0, time_w, 18.0), style(12.0, if r.now { 600 } else { 400 }, ink, Align::Right));
        }
    }
    if more > 0 {
        let y = HEAD + lines.len() as f32 * ROW;
        p.text(&tr("and {} more").replace("{}", &more.to_string()), rect(WORDS, y + 2.0, w - WORDS - 18.0, 18.0), style(12.5, 400, white(0.5), Align::Left));
    }
}

/// What a click on the card means.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Hit {
    Tick(usize),
    /// Open the planner: at this line, or at today.
    Open(Option<usize>),
}
/// The parts that take a click, in units. Everywhere else it goes through to the desktop. Without the planner there is
/// nothing to open, and only the ticks are taken.
pub(crate) fn parts(lines: &[Row], w: f32, planner: bool) -> Vec<(Rect, Hit)> {
    let mut v = vec![];
    if planner {
        v.push((rect(0.0, 0.0, w, HEAD), Hit::Open(None)));
    }
    for (i, r) in lines.iter().enumerate() {
        let y = HEAD + i as f32 * ROW;
        if r.which != Which::Plain {
            v.push((rect(10.0, y, WORDS - 12.0, ROW), Hit::Tick(i)));
        }
        if planner {
            v.push((rect(WORDS, y, w - WORDS - 10.0, ROW), Hit::Open(Some(i))));
        }
    }
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(n: usize, done: bool, now: bool) -> Row {
        Row { which: Which::Own(n), title: n.to_string(), time: String::new(), done, now }
    }

    #[test]
    fn what_matters_is_shown_first_and_the_order_stays() {
        let all: Vec<Row> = (0..12).map(|n| row(n, n < 5, n == 9)).collect();
        let (shown, more) = pick(all.clone(), 8);
        assert_eq!(more, 4);
        assert_eq!(shown.iter().map(|r| r.title.as_str()).collect::<Vec<_>>(), ["0", "5", "6", "7", "8", "9", "10", "11"]);
        assert_eq!(pick(all.clone(), 3).0.iter().map(|r| r.title.as_str()).collect::<Vec<_>>(), ["5", "6", "9"]);
        assert_eq!(pick(all[..3].to_vec(), 8).1, 0);
    }

    #[test]
    fn it_takes_as_many_lines_as_there_is_room_for() {
        assert_eq!(fits(1000.0, 20), MOST);
        assert_eq!(fits(1000.0, 3), 3);
        assert_eq!(fits(high(5, true), 20), 5);
        assert_eq!(fits(high(5, true) - 1.0, 20), 4);
        assert_eq!(fits(40.0, 20), 0);
        assert!(high(0, false) >= HEAD + ROW, "an empty list has a line that says so");
    }

    #[test]
    fn only_the_ticks_the_names_and_the_head_take_a_click() {
        let lines = [row(0, false, false), Row { which: Which::Plain, ..row(1, false, false) }];
        let v = parts(&lines, 340.0, true);
        let at = |x: f32, y: f32| v.iter().find(|p| p.0.contains(x, y)).map(|p| p.1);
        assert_eq!(at(27.0, HEAD + 17.0), Some(Hit::Tick(0)));
        assert_eq!(at(200.0, HEAD + 17.0), Some(Hit::Open(Some(0))));
        assert_eq!(at(27.0, HEAD + ROW + 17.0), None, "a block without an id cannot be ticked");
        assert_eq!(at(100.0, 10.0), Some(Hit::Open(None)));
        assert_eq!(at(4.0, HEAD + 17.0), None);
        assert_eq!(at(100.0, HEAD + 2.0 * ROW + 4.0), None);
        let without = parts(&lines, 340.0, false);
        assert_eq!(without.iter().map(|p| p.1).collect::<Vec<_>>(), [Hit::Tick(0)]);
    }
}
