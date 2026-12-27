//! What comes and goes with a plug: the power, headphones, speakers.

/// Here the battery is worth a word, once each until the plug is in again.
const LOW: [u8; 2] = [10, 20];

/// The mark that was reached and that he has not heard of. `told`: the lowest one he has.
pub fn low(percent: u8, told: Option<u8>) -> Option<u8> {
    LOW.into_iter().find(|m| percent <= *m).filter(|m| told.is_none_or(|t| *m < t))
}

/// What is in the list now and was not before. After an empty one nothing is new: Windows has only just begun to tell.
pub fn new<'a, T>(was: &[T], now: &'a [T], id: impl Fn(&T) -> &str) -> Vec<&'a T> {
    now.iter().filter(|n| !was.is_empty() && !was.iter().any(|w| id(w) == id(n))).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    /// All that is said while the battery goes through these numbers.
    fn said(told: &mut Option<u8>, percents: &[u8]) -> Vec<(u8, u8)> {
        let mut out = vec![];
        for p in percents {
            if let Some(m) = low(*p, *told) {
                *told = Some(m);
                out.push((*p, m));
            }
        }
        out
    }
    #[test]
    fn a_low_battery_is_told_at_twenty_and_at_ten() {
        let mut told = None;
        let down: Vec<u8> = (0..=100).rev().collect();
        assert_eq!(said(&mut told, &down), [(20, 20), (10, 10)]);
        // A battery that seems to recover is no news, nor is the way down once more.
        assert_eq!(said(&mut told, &[14, 21, 20, 10, 3]), []);
        // It was plugged in.
        assert_eq!(said(&mut None, &[60, 20, 19, 20, 19]), [(20, 20)]);
    }
    #[test]
    fn a_mark_that_was_jumped_over_is_told_with_the_next_number() {
        // Asleep in the bag from 40 to 17, then to 6. Whoever starts at 8 hears one thing, not two.
        assert_eq!(said(&mut None, &[40, 17, 6]), [(17, 20), (6, 10)]);
        assert_eq!(said(&mut None, &[8, 7, 0]), [(8, 10)]);
    }
    #[test]
    fn a_device_is_new_once() {
        let f = |was: &[&'static str], now: &[&'static str]| new(was, now, |s| s).into_iter().copied().collect::<Vec<_>>();
        assert_eq!(f(&["speakers"], &["headset", "speakers", "screen"]), ["headset", "screen"]);
        assert!(f(&["speakers", "headset"], &["headset", "speakers"]).is_empty() && f(&["speakers", "headset"], &["speakers"]).is_empty());
        // The first look, and the one after Windows has started its sound again.
        assert!(f(&[], &["speakers", "headset"]).is_empty() && f(&["speakers"], &[]).is_empty());
    }
}
