//! The day as blocks of study: the thin line along the foot of the pill at the top, and what is said beside the orb.

/// Times are minutes after midnight.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Block {
    pub start: u16,
    pub end: u16,
    pub done: bool,
    pub title: String,
}

/// The line stands for the day from 8:00 to midnight.
pub const FROM: u16 = 8 * 60;
pub const TO: u16 = 24 * 60;

/// A piece of the line, from 0 to 1 along it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Piece {
    pub from: f32,
    pub to: f32,
    pub done: bool,
}

/// Where a time is on the line.
pub fn along(minute: u16) -> f32 {
    (minute.clamp(FROM, TO) - FROM) as f32 / (TO - FROM) as f32
}
/// One piece for every block; what lies outside of the line is left out. No blocks: no line.
pub fn line(blocks: &[Block]) -> Vec<Piece> {
    blocks.iter().map(|b| Piece { from: along(b.start), to: along(b.end), done: b.done }).filter(|p| p.to > p.from).collect()
}

/// The block to talk about.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Now<'a> {
    /// It is running, with so many minutes left.
    Running(&'a Block, u16),
    /// The next one, in so many minutes.
    Next(&'a Block, u16),
}
/// The one that runs, or else the one that comes next. What is done already is neither.
pub fn now(blocks: &[Block], minute: u16) -> Option<Now<'_>> {
    let open = || blocks.iter().filter(|b| !b.done && b.end > b.start);
    if let Some(b) = open().filter(|b| b.start <= minute && minute < b.end).min_by_key(|b| b.end) {
        return Some(Now::Running(b, b.end - minute));
    }
    open().filter(|b| b.start > minute).min_by_key(|b| b.start).map(|b| Now::Next(b, b.start - minute))
}
/// `40 min`, `2 h`, `1 h 5 min`.
pub fn for_how_long(minutes: u16) -> String {
    match (minutes / 60, minutes % 60) {
        (0, m) => format!("{m} min"),
        (h, 0) => format!("{h} h"),
        (h, m) => format!("{h} h {m} min"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn b(start: u16, end: u16, done: bool) -> Block {
        Block { start: start * 60, end: end * 60, done, title: format!("{start}") }
    }
    #[test]
    fn the_line_goes_from_eight_to_midnight() {
        assert_eq!(line(&[]), vec![]);
        let v = line(&[b(8, 12, true), b(16, 24, false), b(5, 7, false)]);
        assert_eq!(v, vec![Piece { from: 0.0, to: 0.25, done: true }, Piece { from: 0.5, to: 1.0, done: false }]);
        assert_eq!((along(0), along(16 * 60), along(TO)), (0.0, 0.5, 1.0));
    }
    #[test]
    fn the_running_block_comes_before_the_next_one() {
        let day = [b(9, 10, true), b(11, 13, false), b(15, 16, false)];
        assert_eq!(now(&day, 9 * 60 + 30), Some(Now::Next(&day[1], 90)));
        assert_eq!(now(&day, 12 * 60 + 20), Some(Now::Running(&day[1], 40)));
        assert_eq!(now(&day, 13 * 60), Some(Now::Next(&day[2], 120)));
        assert_eq!(now(&day, 16 * 60), None);
        assert_eq!([40, 120, 65].map(for_how_long), ["40 min", "2 h", "1 h 5 min"]);
    }
}
