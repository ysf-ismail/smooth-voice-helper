//! Reminders with a text and a time. Local time on purpose: "at 5" stays 5 o'clock when the clocks are changed.
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Reminder {
    pub id: u64,
    pub text: String,
    /// Local seconds.
    pub at: i64,
    /// It rings, and does not only stand there.
    pub wake: bool,
    /// It was really on the screen.
    pub told: bool,
}
/// No more than this are kept.
pub const MOST: usize = 100;

/// The ids of those that are not told and whose time has come, the oldest first.
pub fn due(v: &[Reminder], now: i64) -> Vec<u64> {
    let mut d: Vec<_> = v.iter().filter(|r| !r.told && r.at <= now).map(|r| (r.at, r.id)).collect();
    d.sort_unstable();
    d.into_iter().map(|r| r.1).collect()
}
/// The earliest time among those that are not told.
pub fn next(v: &[Reminder]) -> Option<i64> {
    v.iter().filter(|r| !r.told).map(|r| r.at).min()
}
/// Whether it comes more than two minutes after its time.
pub fn late(r: &Reminder, now: i64) -> bool {
    now - r.at > 2 * MINUTE
}
const MINUTE: i64 = 60;
/// Drops what was told more than seven days ago.
pub fn tidy(v: &mut Vec<Reminder>, now: i64) {
    v.retain(|r| !r.told || r.at > now - 7 * crate::date::DAY);
}

#[cfg(test)]
mod tests {
    use super::*;
    fn at(id: u64, at: i64, told: bool) -> Reminder {
        Reminder { id, text: "Water the plants".into(), at, wake: false, told }
    }
    #[test]
    fn whose_time_has_come() {
        let v = [at(1, 300, false), at(2, 100, false), at(3, 50, true), at(4, 200, false), at(5, 100, false)];
        assert_eq!((due(&v, 99), due(&v, 100), due(&v, 250)), (vec![], vec![2, 5], vec![2, 5, 4]));
        assert_eq!((next(&v), next(&v[2..3]), next(&[])), (Some(100), None, None));
    }
    #[test]
    fn two_minutes_are_not_late() {
        let r = at(1, 1000, false);
        assert_eq!((late(&r, 900), late(&r, 1120), late(&r, 1121)), (false, false, true));
    }
    #[test]
    fn what_was_not_told_is_never_thrown_away() {
        let week = 7 * crate::date::DAY;
        let mut v = vec![at(1, 0, false), at(2, 0, true), at(3, 10, true)];
        tidy(&mut v, week);
        assert_eq!(v.iter().map(|r| r.id).collect::<Vec<_>>(), [1, 3]);
    }
    #[test]
    fn an_older_file_can_be_read() {
        let v: Vec<Reminder> = serde_json::from_str(r#"[{"id":7,"text":"Post","at":60}]"#).unwrap();
        assert_eq!(v, [Reminder { id: 7, text: "Post".into(), at: 60, ..Default::default() }]);
    }
}
