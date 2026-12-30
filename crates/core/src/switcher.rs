//! Which window Alt+Tab goes to. No Windows code.
//!
//! What lies on top of what does not say where one has been: a window that is always on top, one that was minimised, or one
//! that is not on the taskbar at all shifts it, and then "one further" is not the window before this one.

/// So many windows are remembered.
const RECENT: usize = 64;

/// A window was in front: it is the most recent one now.
pub fn seen(recent: &mut Vec<isize>, h: isize) {
    recent.retain(|x| *x != h);
    recent.insert(0, h);
    recent.truncate(RECENT);
}

/// The window one is in. `front`: what Windows says is in front; `last`: the last window of another program that was, for
/// when one of our own panels has the keyboard. `left`: a switch that was made a moment ago, from where to where, as
/// Windows may still name the old one.
pub fn here(front: isize, ours: bool, last: isize, left: Option<(isize, isize)>) -> isize {
    let h = if ours { last } else { front };
    match left {
        Some((from, to)) if from == h => to,
        _ => h,
    }
}

/// The windows in the order Alt+Tab offers them: the one he is in, then the others as he was in them, then those he was
/// never in as they lie. `z`: every window on the taskbar, front to back.
pub fn order(z: &[isize], recent: &[isize], here: Option<isize>) -> Vec<isize> {
    let mut out: Vec<isize> = Vec::with_capacity(z.len());
    for h in here.iter().chain(recent).chain(z) {
        if z.contains(h) && !out.contains(h) {
            out.push(*h);
        }
    }
    out
}

/// Which of them the first press chooses.
pub fn first(list: &[isize], here: Option<isize>, back: bool) -> usize {
    match list.len() {
        0 => 0,
        n if back => n - 1,
        // Where he is in none of them, on the desktop for one, the first is the one he was in before.
        n => usize::from(list.first().copied() == here) % n,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn goes(z: &[isize], recent: &[isize], here: Option<isize>) -> isize {
        let list = order(z, recent, here);
        list[first(&list, here, false)]
    }

    #[test]
    fn one_press_goes_to_the_window_he_was_in_before() {
        // 3 is pinned on top of everything; he works in 1 and was in 2 before.
        assert_eq!(goes(&[3, 1, 2], &[1, 2, 3], Some(1)), 2);
    }
    #[test]
    fn from_the_desktop_it_goes_to_the_last_one() {
        assert_eq!(goes(&[1, 2, 3], &[1, 2, 3], None), 1);
    }
    #[test]
    fn and_the_next_one_comes_back_for_ever() {
        // Window 9 lies on top of everything, and the order on the screen is never brought up to date.
        let (z, mut recent, mut here) = ([9, 1, 2, 3], vec![1, 2, 3, 9], 1);
        for _ in 0..6 {
            let to = goes(&z, &recent, Some(here));
            assert_eq!(to, if here == 1 { 2 } else { 1 });
            (here, _) = (to, seen(&mut recent, to));
        }
    }
    #[test]
    fn a_window_that_closed_is_not_offered_and_new_ones_come_last() {
        assert_eq!(order(&[4, 2, 1], &[1, 7, 2], Some(1)), [1, 2, 4]);
        assert_eq!(order(&[5, 6], &[], Some(5)), [5, 6]);
        assert_eq!(first(&[5], Some(5), false), 0);
        assert_eq!(first(&[1, 2, 3], Some(1), true), 2);
        assert_eq!(first(&[], None, false), 0);
    }
    #[test]
    fn where_he_is() {
        assert_eq!(here(3, false, 1, None), 3);
        assert_eq!(here(100, true, 1, None), 1, "our own panel has the keyboard");
        assert_eq!(here(1, false, 1, Some((1, 2))), 2, "Windows has not caught up");
        assert_eq!(here(3, false, 1, Some((1, 2))), 3, "he has gone elsewhere");
    }
}
