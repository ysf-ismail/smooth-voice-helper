//! How far a program says it is. `ITaskbarList3` posts that to the window named in the property `TaskbandHWND` of the
//! taskbar it finds first, which is ours (`tray`). Ours has none of its own, so without this it is lost. Everything that
//! comes is posted on to Explorer's as it came, never waiting for anyone. On a thread of its own: it goes on passing on
//! while the rest of the bar is busy or stuck.
use crate::util::{hwnd, id};
use crate::Post;
use std::cell::RefCell;
use std::sync::atomic::{AtomicIsize, Ordering::Relaxed};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::*;

const PROPERTY: PCWSTR = w!("TaskbandHWND");
const VALUE: u32 = WM_USER + 64;
const STATE: u32 = WM_USER + 65;
/// What a full value is.
const FULL: f32 = 0xfffe as f32;
/// The requests that were seen to come from `ITaskbarList3`. Nothing else is passed on.
const PROVEN: [u32; 11] = [50, 60, 64, 65, 67, 68, 71, 72, 79, 80, 85];

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Progress {
    /// From 0 to 1.
    Value(f32),
    /// 0: none, 1: nobody knows how far, 2: going, 4: failed, 8: paused.
    State(u32),
}

static OURS: AtomicIsize = AtomicIsize::new(0);
/// The taskbar that carries our property.
static ON: AtomicIsize = AtomicIsize::new(0);
thread_local!(static TELL: RefCell<Option<Post<(isize, Progress)>>> = const { RefCell::new(None) });

fn proven(m: u32, hook: u32) -> bool {
    m == hook || m.checked_sub(WM_USER).is_some_and(|n| PROVEN.contains(&n))
}

/// What a request says, if it says how far something is. It comes from any program: only what is in range counts.
fn said(m: u32, l: isize) -> Option<Progress> {
    match m {
        VALUE => Some(Progress::Value((l.clamp(0, 0xfffe) as f32) / FULL)),
        STATE => matches!(l, 0 | 1 | 2 | 4 | 8).then_some(Progress::State(l as u32)),
        _ => None,
    }
}

unsafe extern "system" fn proc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    unsafe {
        if m == WM_CLOSE {
            let _ = DestroyWindow(h);
            return LRESULT(0);
        }
        if m == WM_DESTROY {
            PostQuitMessage(0);
            return LRESULT(0);
        }
        if m >= WM_USER && proven(m, RegisterWindowMessageW(w!("SHELLHOOK"))) {
            if let Some(p) = said(m, l.0).filter(|_| IsWindow(Some(HWND(w.0 as _))).as_bool()) {
                TELL.with_borrow(|t| {
                    if let Some(t) = t {
                        t((w.0 as isize, p));
                    }
                });
            }
            let real = crate::taskbar::explorer_bars().into_iter().next();
            let to = real.map(|e| GetPropW(e, PROPERTY)).filter(|t| !t.is_invalid());
            if let Some(to) = to {
                let _ = PostMessageW(Some(HWND(to.0)), m, w, l);
            }
            return LRESULT(0);
        }
        DefWindowProcW(h, m, w, l)
    }
}

/// Put our window's name on this taskbar, unless somebody has put one there.
pub fn attach(tray: isize) {
    let ours = OURS.load(Relaxed);
    if ours == 0 || tray == 0 {
        return;
    }
    unsafe {
        if GetPropW(hwnd(tray), PROPERTY).is_invalid() && SetPropW(hwnd(tray), PROPERTY, Some(HANDLE(ours as _))).is_ok() {
            ON.store(tray, Relaxed);
        }
    }
}

fn detach() {
    let (tray, ours) = (ON.swap(0, Relaxed), OURS.swap(0, Relaxed));
    unsafe {
        if tray != 0 && GetPropW(hwnd(tray), PROPERTY).0 as isize == ours {
            let _ = RemovePropW(hwnd(tray), PROPERTY);
        }
    }
}

/// Listening as long as it is kept.
pub struct Band(isize);
impl Drop for Band {
    fn drop(&mut self) {
        detach();
        unsafe {
            let _ = PostMessageW(Some(hwnd(self.0)), WM_CLOSE, WPARAM(0), LPARAM(0));
        }
    }
}

pub fn start(post: Post<(isize, Progress)>) -> Option<Band> {
    let (tx, rx) = std::sync::mpsc::channel();
    crate::util::thread("taskband", move || unsafe {
        let Ok(hi) = GetModuleHandleW(None) else { return };
        let wc = WNDCLASSW { lpfnWndProc: Some(proc), hInstance: hi.into(), lpszClassName: w!("SmoothTaskband"), ..Default::default() };
        RegisterClassW(&wc);
        TELL.set(Some(post));
        let Ok(h) = CreateWindowExW(Default::default(), w!("SmoothTaskband"), None, WS_POPUP, 0, 0, 0, 0, None, None, Some(hi.into()), None) else { return };
        let _ = tx.send(id(h));
        let mut m = MSG::default();
        while GetMessageW(&mut m, None, 0, 0).as_bool() {
            DispatchMessageW(&m);
        }
    });
    let h = rx.recv_timeout(std::time::Duration::from_secs(2)).ok()?;
    OURS.store(h, Relaxed);
    attach(crate::tray::window());
    Some(Band(h))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_what_was_seen_to_come_goes_on() {
        assert!(proven(VALUE, 0xc029) && proven(STATE, 0xc029) && proven(0xc029, 0xc029));
        assert!(!proven(WM_USER, 0xc029) && !proven(WM_USER + 200, 0xc029) && !proven(WM_COPYDATA, 0xc029));
        assert_eq!(said(VALUE, 0xfffe), Some(Progress::Value(1.0)));
        assert_eq!(said(VALUE, -5), Some(Progress::Value(0.0)));
        assert_eq!(said(VALUE, isize::MAX), Some(Progress::Value(1.0)));
        assert_eq!((said(STATE, 3), said(STATE, 1), said(WM_USER + 50, 1)), (None, Some(Progress::State(1)), None));
    }

    /// With a window that stands for the taskbar; the real one is not touched.
    #[test]
    fn the_property_is_ours_only_while_we_listen_and_nobody_elses_is_taken() {
        let window = || unsafe { CreateWindowExW(Default::default(), w!("Static"), None, WS_POPUP, 0, 0, 0, 0, None, None, None, None) }.unwrap();
        let (tray, taken) = (window(), window());
        let property = |h: HWND| unsafe { GetPropW(h, PROPERTY) }.0 as isize;
        unsafe { SetPropW(taken, PROPERTY, Some(HANDLE(7 as _))).unwrap() };
        OURS.store(id(tray), Relaxed);
        attach(id(taken));
        assert_eq!(property(taken), 7);
        attach(id(tray));
        assert_eq!(property(tray), id(tray));
        detach();
        assert_eq!((property(tray), property(taken)), (0, 7));
        attach(id(tray));
        assert_eq!(property(tray), 0, "nobody listens any more");
        unsafe {
            let _ = RemovePropW(taken, PROPERTY);
            let _ = DestroyWindow(tray);
            let _ = DestroyWindow(taken);
        }
    }
}
