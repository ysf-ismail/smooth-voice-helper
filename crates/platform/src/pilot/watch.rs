//! Whether he takes the mouse or the keys himself while the helper works in the window that is in front. Then it waits for him before
//! the next action, also where it needs neither of them. What the helper itself sends does not count, and what he does in another
//! window neither.
use super::{act, still_on};
use crate::util::{cursor, thread};
use crate::wins;
use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, AtomicIsize, AtomicU64, Ordering::SeqCst};
use std::time::Duration;
use windows::Win32::System::SystemInformation::GetTickCount64;
use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_LBUTTON, VK_MBUTTON, VK_RBUTTON};

/// He has moved it when it went this far, in dots of the screen, within so many milliseconds. A table that shakes moves it less.
const FAR: i32 = 40;
const WITHIN: u64 = 500;
/// So long after he has answered, or after the beginning, his hand is still on its way back.
const AFTER: u64 = 1500;

static WINDOW: AtomicIsize = AtomicIsize::new(0);
static HIS: AtomicBool = AtomicBool::new(false);
static KEY: AtomicBool = AtomicBool::new(false);
static KEYS: AtomicU64 = AtomicU64::new(0);
static DEAF: AtomicU64 = AtomicU64::new(0);

fn tick() -> u64 {
    unsafe { GetTickCount64() }
}
/// From the hook of the keys: he has pressed one that is not Escape.
pub(crate) fn key() {
    KEY.store(true, SeqCst);
    KEYS.fetch_add(1, SeqCst);
}
/// How many he has pressed until now.
pub(super) fn keys() -> u64 {
    KEYS.load(SeqCst)
}
/// It was seen elsewhere that he has taken over.
pub(super) fn took() {
    HIS.store(true, SeqCst);
}
/// The window it works in from now on.
pub(super) fn window(w: isize) {
    WINDOW.store(w, SeqCst);
    forget();
}
/// Whether he has done something there since this was asked the last time.
pub(super) fn his() -> bool {
    HIS.swap(false, SeqCst)
}
/// What he did until now was his answer.
pub(super) fn forget() {
    DEAF.store(tick() + AFTER, SeqCst);
    KEY.store(false, SeqCst);
    HIS.store(false, SeqCst);
}
/// Where the arrow was in the last half second.
#[derive(Default)]
struct Trail(VecDeque<(u64, (i32, i32))>);
impl Trail {
    fn moved(&mut self, at: u64, to: (i32, i32)) -> bool {
        self.0.retain(|(t, _)| at.saturating_sub(*t) <= WITHIN);
        self.0.push_back((at, to));
        self.0.iter().any(|(_, p)| (p.0 - to.0).pow(2) + (p.1 - to.1).pow(2) > FAR * FAR)
    }
}
/// What is seen in one moment.
struct Now {
    at: u64,
    arrow: (i32, i32),
    /// A button of the mouse, or a key.
    pressed: bool,
    /// The window it works in is the one in front.
    front: bool,
    /// The helper has the mouse or the keys itself.
    ours: bool,
    deaf: u64,
}
fn counts(trail: &mut Trail, n: &Now) -> bool {
    if !n.front || n.ours || n.at < n.deaf {
        *trail = Trail::default();
        return false;
    }
    trail.moved(n.at, n.arrow) || n.pressed
}
/// It looks for as long as this order is the newest one.
pub(super) fn start(me: u32) {
    forget();
    thread("pilot watch", move || {
        let mut trail = Trail::default();
        while still_on(me) {
            std::thread::sleep(Duration::from_millis(40));
            // Asked in any case, so that nothing of before is still there the next time.
            let clicks = [VK_LBUTTON, VK_RBUTTON, VK_MBUTTON].map(|b| unsafe { GetAsyncKeyState(b.0 as i32) } != 0).contains(&true);
            let pressed = KEY.swap(false, SeqCst) || clicks;
            let (w, front) = (WINDOW.load(SeqCst), wins::foreground());
            let front = w != 0 && front != 0 && (front == w || wins::root_owner(front) == wins::root_owner(w));
            if counts(&mut trail, &Now { at: tick(), arrow: cursor(), pressed, front, ours: act::ours(), deaf: DEAF.load(SeqCst) }) {
                HIS.store(true, SeqCst);
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn seen(all: &[(u64, i32)], n: impl Fn(u64, i32) -> Now) -> bool {
        let mut t = Trail::default();
        all.iter().any(|(at, x)| counts(&mut t, &n(*at, *x)))
    }
    fn plain(at: u64, x: i32) -> Now {
        Now { at, arrow: (x, 0), pressed: false, front: true, ours: false, deaf: 0 }
    }
    #[test]
    fn a_hand_on_the_mouse_is_seen() {
        let way = [(0, 0), (100, 20), (200, 45)];
        assert!(seen(&way, plain));
        // A table that shakes, and an arrow that creeps.
        assert!(!seen(&[(0, 0), (40, 9), (80, -8), (120, 12), (160, -12), (200, 0)], plain));
        assert!(!seen(&[(0, 0), (400, 30), (800, 60), (1200, 90)], plain));
        // Somewhere else in front, the helper's own, and the way back from his answer.
        assert!(!seen(&way, |t, x| Now { front: false, ..plain(t, x) }) && !seen(&way, |t, x| Now { ours: true, ..plain(t, x) }) && !seen(&way, |t, x| Now { deaf: 300, ..plain(t, x) }));
        // What was before does not count together with what comes after it.
        assert!(!seen(&[(0, 0), (100, 500), (200, 510)], |t, x| Now { ours: t < 150, ..plain(t, x) }));
        assert!(seen(&[(0, 0)], |t, x| Now { pressed: true, ..plain(t, x) }) && !seen(&[(0, 0)], |t, x| Now { pressed: true, front: false, ..plain(t, x) }));
    }
}
