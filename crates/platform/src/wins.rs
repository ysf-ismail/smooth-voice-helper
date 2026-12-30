//! Open windows: which there are, whose they are, and what can be done with them.
use crate::util::{file_stem, hwnd, id, process_path, reg_keys, reg_text, text};
use crate::Post;
use smooth_core::layout::land;
use smooth_core::looks::{self, Fix, Under};
use smooth_core::place::{self, Edges, Move, Side, Spot};
use smooth_core::{rect, Rect};
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::Relaxed};
use std::sync::Mutex;
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::Storage::EnhancedStorage::*;
use windows::Win32::Storage::Packaging::Appx::GetApplicationUserModelId;
use windows::Win32::System::Registry::HKEY_CURRENT_USER;
use windows::Win32::System::Threading::*;
use windows::Win32::UI::Accessibility::*;
use windows::Win32::UI::HiDpi::*;
use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_LBUTTON};
use windows::Win32::UI::Shell::PropertiesSystem::*;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;

#[derive(Clone, Debug, PartialEq)]
pub struct Win {
    pub hwnd: isize,
    pub title: String,
    /// The app's own id if it has one.
    pub aumid: String,
    pub exe: String,
    pub pid: u32,
    pub minimized: bool,
    pub monitor: isize,
}

#[derive(Clone)]
struct Owner {
    aumid: String,
    exe: String,
    pid: u32,
}

/// Remembers who owns which window, so listing them is cheap.
#[derive(Default)]
pub struct Lister {
    owners: RefCell<HashMap<isize, Owner>>,
}

fn class(h: HWND) -> String {
    let mut b = [0u16; 128];
    let n = unsafe { GetClassNameW(h, &mut b) };
    String::from_utf16_lossy(&b[..n.max(0) as usize])
}
fn cloaked(h: HWND) -> bool {
    let mut v = 0u32;
    unsafe {
        let _ = DwmGetWindowAttribute(h, DWMWA_CLOAKED, &mut v as *mut _ as _, 4);
    }
    v != 0
}
pub fn title(h: isize) -> String {
    let mut b = [0u16; 512];
    let n = unsafe { GetWindowTextW(hwnd(h), &mut b) };
    String::from_utf16_lossy(&b[..n.max(0) as usize])
}

/// A transparent window that lets clicks through.
fn click_through(ex: WINDOW_EX_STYLE) -> bool {
    ex.contains(WS_EX_TRANSPARENT | WS_EX_LAYERED)
}
/// Overlays that never take focus or clicks do not count as full-screen apps.
fn overlay_style(ex: WINDOW_EX_STYLE) -> bool {
    click_through(ex) || ex.contains(WS_EX_NOACTIVATE)
}

/// Would the taskbar show it?
fn on_taskbar(h: HWND) -> bool {
    unsafe {
        if !IsWindowVisible(h).as_bool() {
            return false;
        }
        let ex = WINDOW_EX_STYLE(GetWindowLongW(h, GWL_EXSTYLE) as u32);
        if click_through(ex) {
            return false;
        }
        let forced = ex.contains(WS_EX_APPWINDOW);
        if !forced && (ex.contains(WS_EX_TOOLWINDOW) || ex.contains(WS_EX_NOACTIVATE) || GetWindow(h, GW_OWNER).is_ok_and(|o| !o.is_invalid())) {
            return false;
        }
        // Apps may ask the taskbar to leave a window out.
        if !GetPropW(h, w!("ITaskList_Deleted")).is_invalid() || cloaked(h) {
            return false;
        }
        !matches!(class(h).as_str(), "Progman" | "WorkerW" | "Shell_TrayWnd" | "Shell_SecondaryTrayWnd")
    }
}

/// The program that this window belongs to, by its path, and the class of the window.
pub fn whose(h: isize) -> (String, String) {
    (owner_of(hwnd(h)).exe, class(hwnd(h)))
}
fn window_aumid(h: HWND) -> Option<String> {
    unsafe {
        let s: IPropertyStore = SHGetPropertyStoreForWindow(h).ok()?;
        let v = s.GetValue(&PKEY_AppUserModel_ID).ok()?;
        let t = v.to_string();
        (!t.is_empty()).then_some(t)
    }
}
fn process_aumid(pid: u32) -> Option<String> {
    unsafe {
        let p = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let (mut b, mut n) = ([0u16; 256], 256u32);
        let r = GetApplicationUserModelId(p, &mut n, Some(PWSTR(b.as_mut_ptr())));
        let _ = CloseHandle(p);
        r.is_ok().then(|| text(&b))
    }
}
fn owner_of(h: HWND) -> Owner {
    unsafe {
        let mut pid = 0;
        GetWindowThreadProcessId(h, Some(&mut pid));
        // Store apps live inside a frame that belongs to someone else.
        if class(h) == "ApplicationFrameWindow" {
            if let Ok(c) = FindWindowExW(Some(h), None, w!("Windows.UI.Core.CoreWindow"), None) {
                GetWindowThreadProcessId(c, Some(&mut pid));
            }
        }
        Owner { aumid: window_aumid(h).or_else(|| process_aumid(pid)).unwrap_or_default(), exe: process_path(pid).unwrap_or_default(), pid }
    }
}

impl Lister {
    /// Front to back.
    pub fn list(&self) -> Vec<Win> {
        unsafe extern "system" fn add(h: HWND, l: LPARAM) -> BOOL {
            unsafe { (*(l.0 as *mut Vec<HWND>)).push(h) };
            true.into()
        }
        let mut all: Vec<HWND> = Vec::with_capacity(256);
        unsafe {
            let _ = EnumWindows(Some(add), LPARAM(&mut all as *mut _ as isize));
        }
        let mut owners = self.owners.borrow_mut();
        let out: Vec<Win> = all
            .into_iter()
            .filter(|h| on_taskbar(*h))
            .filter_map(|h| {
                let t = title(id(h));
                if t.is_empty() {
                    return None;
                }
                let o = owners.entry(id(h)).or_insert_with(|| owner_of(h)).clone();
                let monitor = unsafe { MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST).0 as isize };
                Some(Win { hwnd: id(h), title: t, aumid: o.aumid, exe: o.exe, pid: o.pid, minimized: unsafe { IsIconic(h).as_bool() }, monitor })
            })
            .collect();
        let live: std::collections::HashSet<isize> = out.iter().map(|w| w.hwnd).collect();
        owners.retain(|h, _| live.contains(h));
        out
    }
}

type Done = std::result::Result<(), &'static str>;
const NONE: &str = "That program has no window open";
const GAME: &str = "A game in full screen is left alone";
const FIXED: &str = "Windows does not let this window be moved";
const HUNG: &str = "That window does not answer";
const NOTHING: &str = "There is nothing to put back";
const FULL: &str = "It is in full screen. Leave that first";

/// How a window was before an order moved it.
struct Was {
    hwnd: isize,
    /// Windows gives the number of a closed window to a new one.
    pid: u32,
    place: WINDOWPLACEMENT,
    /// Where it really was. A window at the edge of the screen has another place in `place`: the one it had before that.
    outer: Spot,
}
/// What the last order moved, and which window had been in front. Only for as long as the program runs.
struct Last {
    windows: Vec<Was>,
    front: isize,
    at: Instant,
}
static LAST: Mutex<Option<Last>> = Mutex::new(None);
/// "Put this on the left and that on the right" may come as two orders. Nobody says two of them within this time.
const BREATH: Duration = Duration::from_millis(1500);
/// Windows that are still being straightened, and for which order. The next one that means the same window ends that.
static BUSY: Mutex<Vec<(isize, u32)>> = Mutex::new(Vec::new());
static TURN: AtomicU32 = AtomicU32::new(0);
fn busy() -> std::sync::MutexGuard<'static, Vec<(isize, u32)>> {
    BUSY.lock().unwrap_or_else(|e| e.into_inner())
}

/// Does what `Move` says. The names in it are ids of apps, and the shell writes into `aumid` of every window the id of the
/// app it belongs to (`State::owner`), so that one is simply compared with the other. `list` is front to back: the first one
/// that fits is the newest. The error is an English text for `tr`; its lines are in `pl.txt`.
///
/// It waits for no other program and can be called from the thread of the interface.
pub fn place(m: &Move, list: &[Win]) -> Done {
    let turn = TURN.fetch_add(1, Relaxed) + 1;
    // The panel in which it was asked for may still be in front, and is not meant.
    let front = Some(root_owner(foreground())).filter(|f| list.iter().any(|w| w.hwnd == *f)).or(list.iter().find(|w| visible(w.hwnd)).map(|w| w.hwnd)).unwrap_or(0);
    let mut was = vec![];
    let done = match m {
        Move::Back => return back(),
        Move::Front(id) => bring(id, list, front, &mut was),
        Move::Minimize(id) => pick(list, id, 0).and_then(|w| {
            may(w, How::Hide)?;
            was.extend(remember(w.hwnd));
            minimize(w.hwnd);
            Ok(())
        }),
        Move::MinimizeAll => minimize_all(list, &mut was),
        Move::Maximize(id) => pick(list, id, 0).and_then(|w| {
            may(w, How::Shape)?;
            if !sizable(w.hwnd) {
                return Err(FIXED);
            }
            was.extend(remember(w.hwnd));
            unsafe {
                let _ = ShowWindowAsync(hwnd(w.hwnd), SW_MAXIMIZE);
            }
            self::front(w.hwnd);
            Ok(())
        }),
        Move::Half(id, side) => pick(list, id, 0).and_then(|w| {
            may(w, How::Shape)?;
            aside(turn, &[(w.hwnd, *side)], &mut was)
        }),
        Move::Beside(l, r) => pick(list, l, 0).and_then(|l| {
            let r = pick(list, r, l.hwnd)?;
            // Both or none.
            may(l, How::Shape)?;
            may(r, How::Shape)?;
            aside(turn, &[(l.hwnd, Side::Left), (r.hwnd, Side::Right)], &mut was)
        }),
        Move::Desktop => desktop(list, &mut was),
    };
    // Whoever moved nothing leaves the order before it to be taken back.
    if !was.is_empty() {
        let mut last = LAST.lock().unwrap_or_else(|e| e.into_inner());
        *last = Some(joined(last.take(), Last { windows: was, front, at: Instant::now() }));
    }
    done
}
/// Orders in one breath go back together, each window to where it was before the first of them.
fn joined(old: Option<Last>, new: Last) -> Last {
    let Some(mut all) = old.filter(|o| new.at.saturating_duration_since(o.at) < BREATH) else { return new };
    all.windows.extend(new.windows.into_iter().filter(|w| !all.windows.iter().any(|o| o.hwnd == w.hwnd)).collect::<Vec<_>>());
    Last { at: new.at, ..all }
}
/// The newest window of that app that is not minimised, else its newest. Never the one that is spoken for already: with
/// "chrome and chrome side by side" two of them are meant.
fn pick<'a>(list: &'a [Win], app: &str, not: isize) -> std::result::Result<&'a Win, &'static str> {
    let of = || list.iter().filter(|w| !app.is_empty() && w.aumid == app && w.hwnd != not);
    of().find(|w| !w.minimized).or_else(|| of().next()).ok_or(NONE)
}

#[derive(Clone, Copy, PartialEq)]
enum How {
    /// Bring it to the front, as a click on its icon does.
    Show,
    Hide,
    /// Another place or another size.
    Shape,
}
fn may(w: &Win, how: How) -> Done {
    if !exists(w.hwnd) {
        return Err(NONE);
    }
    if hung(w.hwnd) {
        return Err(HUNG);
    }
    if how != How::Show && game(w) {
        return Err(GAME);
    }
    if how == How::Shape {
        // Such a one can be shown and minimised, but does not take a place from us.
        if elevated(pid(hwnd(w.hwnd))) && !elevated(std::process::id()) {
            return Err(FIXED);
        }
        // A video in a browser would keep the frame of full screen in half of it.
        if fullscreen(w.hwnd).is_some() {
            return Err(FULL);
        }
    }
    Ok(())
}
fn game(w: &Win) -> bool {
    let exe = w.exe.to_lowercase();
    fullscreen(w.hwnd).is_some() && (exe.contains("\\steamapps\\common\\") || listed_game(&exe) || game_running())
}
/// Can its size be changed? One without a frame to be pulled can still be maximised if it has the button for it.
fn sizable(h: isize) -> bool {
    let s = WINDOW_STYLE(unsafe { GetWindowLongW(hwnd(h), GWL_STYLE) } as u32);
    s.contains(WS_THICKFRAME) || s.contains(WS_MAXIMIZEBOX)
}
/// On the screen, as far as that depends on itself.
fn visible(h: isize) -> bool {
    unsafe { IsWindowVisible(hwnd(h)).as_bool() && !IsIconic(hwnd(h)).as_bool() && !behind_desktop(h) }
}

/// How it is now. What was still being done with it ends.
fn remember(h: isize) -> Option<Was> {
    busy().retain(|b| b.0 != h);
    let mut place = WINDOWPLACEMENT { length: size_of::<WINDOWPLACEMENT>() as u32, ..Default::default() };
    let mut r = RECT::default();
    unsafe {
        GetWindowPlacement(hwnd(h), &mut place).ok()?;
        GetWindowRect(hwnd(h), &mut r).ok()?;
    }
    Some(Was { hwnd: h, pid: pid(hwnd(h)), place, outer: spot(r) })
}
fn spot(r: RECT) -> Spot {
    Spot::corners(r.left, r.top, r.right, r.bottom)
}
/// The place Windows gives it, and what is seen of it. Nothing while it is minimised or maximised.
fn measure(h: isize) -> Option<(Spot, Spot)> {
    unsafe {
        let w = hwnd(h);
        if IsIconic(w).as_bool() || IsZoomed(w).as_bool() {
            return None;
        }
        let (mut r, mut q) = (RECT::default(), RECT::default());
        GetWindowRect(w, &mut r).ok()?;
        if DwmGetWindowAttribute(w, DWMWA_EXTENDED_FRAME_BOUNDS, &mut q as *mut _ as _, size_of::<RECT>() as u32).is_err() {
            q = r;
        }
        Some((spot(r), spot(q)))
    }
}
/// All of a monitor, what is left of it for windows, and its scale.
fn screen(m: HMONITOR) -> Option<(Spot, Spot, f32)> {
    unsafe {
        let mut i = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
        let (mut x, mut y) = (96, 96);
        let _ = GetDpiForMonitor(m, MDT_EFFECTIVE_DPI, &mut x, &mut y);
        GetMonitorInfoW(m, &mut i).as_bool().then(|| (spot(i.rcMonitor), spot(i.rcWork), x as f32 / 96.0))
    }
}

fn bring(app: &str, list: &[Win], front: isize, was: &mut Vec<Was>) -> Done {
    let w = pick(list, app, 0)?;
    may(w, How::Show)?;
    if w.hwnd != front || !visible(w.hwnd) {
        was.extend(remember(w.hwnd));
    }
    activate(w.hwnd);
    Ok(())
}
/// Everything but a game and what does not answer, which is told at the end.
fn minimize_all(list: &[Win], was: &mut Vec<Was>) -> Done {
    let mut done = Ok(());
    for w in list.iter().filter(|w| visible(w.hwnd)) {
        match may(w, How::Hide) {
            Ok(()) => {
                was.extend(remember(w.hwnd));
                minimize(w.hwnd);
            }
            Err(e) => done = Err(e),
        }
    }
    done
}
fn desktop(list: &[Win], was: &mut Vec<Was>) -> Done {
    let open: Vec<_> = list.iter().filter(|w| visible(w.hwnd)).collect();
    if open.iter().any(|w| game(w)) {
        return Err(GAME);
    }
    // The same keys bring everything back when there is nothing in front of the desktop, and that was not asked for.
    if !open.is_empty() {
        was.extend(open.iter().filter_map(|w| remember(w.hwnd)));
        crate::keys::show_desktop();
    }
    Ok(())
}
/// One window on one half of its monitor, or two on both halves of the monitor of the first.
fn aside(turn: u32, all: &[(isize, Side)], was: &mut Vec<Was>) -> Done {
    let m = unsafe { MonitorFromWindow(hwnd(all[0].0), MONITOR_DEFAULTTONEAREST) };
    let (full, work, scale) = screen(m).ok_or(FIXED)?;
    let mut wants = vec![];
    for (h, side) in all.iter().copied() {
        let old = remember(h).ok_or(NONE)?;
        let (sized, now, half) = (sizable(h), measure(h), place::half(work, side));
        // One that is minimised or maximised has no edges to be measured. They are looked at again once it stands there.
        let edges = match now {
            Some((outer, seen)) => Edges::between(outer, seen),
            None if sized => Edges::usual(scale),
            None => Edges::default(),
        };
        let n = spot(old.place.rcNormalPosition);
        let size = now.map_or((n.w, n.h), |(_, seen)| (seen.w, seen.h));
        let seen = if sized { half } else { place::amid(half, size, work) };
        let to = edges.around(seen);
        let free = now.is_some() || {
            let p = place::unstripped(to, full, work);
            let p = WINDOWPLACEMENT { flags: WPF_ASYNCWINDOWPLACEMENT, showCmd: SW_SHOWNOACTIVATE.0 as u32, rcNormalPosition: RECT { left: p.x, top: p.y, right: p.right(), bottom: p.bottom() }, ..old.place };
            unsafe { SetWindowPlacement(hwnd(h), &p) }.is_ok()
        };
        // On a screen with another scale it changes its size by itself, so it is told twice.
        if !free || !put(h, to, sized) || !put(h, to, sized) {
            return Err(FIXED);
        }
        wants.push(Want { hwnd: h, side, sized, seen, before: old.outer });
        was.push(old);
    }
    // The first one is in front in the end.
    for (h, _) in all.iter().rev() {
        front(*h);
    }
    busy().extend(all.iter().map(|(h, _)| (*h, turn)));
    crate::util::thread("straighten", move || {
        straighten(turn, work, &wants);
        busy().retain(|b| b.1 != turn);
    });
    Ok(())
}
fn put(h: isize, s: Spot, sized: bool) -> bool {
    let how = SWP_NOZORDER | SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS | if sized { Default::default() } else { SWP_NOSIZE };
    unsafe { SetWindowPos(hwnd(h), None, s.x, s.y, s.w, s.h, how).is_ok() }
}

/// What was asked of a window.
struct Want {
    hwnd: isize,
    side: Side,
    sized: bool,
    /// What is to be seen of it.
    seen: Spot,
    before: Spot,
}
/// A window goes to its place in its own time. Then it shows how wide its edges are and whether it is as small as it was
/// asked to be, and is put right: a few looks within a second, on a thread of its own.
fn straighten(turn: u32, work: Spot, wants: &[Want]) {
    let mut asked: Vec<_> = wants.iter().map(|w| (w.seen.w, w.seen.h)).collect();
    for (i, wait) in [90, 130, 200, 300].into_iter().enumerate() {
        std::thread::sleep(Duration::from_millis(wait));
        if busy().iter().filter(|b| b.1 == turn).count() < wants.len() {
            return;
        }
        // Whoever holds the button may be pulling at one of them.
        if unsafe { GetAsyncKeyState(VK_LBUTTON.0 as i32) } < 0 {
            continue;
        }
        let now: Vec<_> = wants.iter().filter_map(|w| measure(w.hwnd)).collect();
        // Nothing is concluded from one that has not moved yet; if it still has not after two looks, it was there already.
        if now.len() < wants.len() || i < 2 && now.iter().zip(wants).any(|(n, w)| n.0 == w.before) {
            continue;
        }
        let both = (wants.len() == 2 && wants.iter().all(|w| w.sized)).then(|| place::beside(work, now[0].1.w, now[1].1.w));
        for (n, (w, (outer, seen))) in wants.iter().zip(now).enumerate() {
            let want = both.map_or(w.seen, |b| b[n]);
            // It is only too large if it was asked for this size and did not take it.
            let same = asked[n] == (want.w, want.h);
            let to = if w.sized && same { place::held(want, (seen.w, seen.h), work, w.side) } else { want };
            asked[n] = (want.w, want.h);
            if !same || !seen.near(to) {
                // The size is asked for once more, so that one that was only late does not stay as large as it was.
                put(w.hwnd, Edges::between(outer, seen).around(Spot { w: want.w, h: want.h, ..to }), w.sized);
            }
        }
    }
}

/// Everything the last order moved goes back, and to the front comes what was there.
fn back() -> Done {
    let mut kept = LAST.lock().unwrap_or_else(|e| e.into_inner());
    let Some(Last { mut windows, front, at }) = kept.take() else { return Err(NOTHING) };
    windows.retain(|w| exists(w.hwnd) && pid(hwnd(w.hwnd)) == w.pid);
    if windows.is_empty() {
        return Err(NOTHING);
    }
    let all: Vec<isize> = windows.iter().map(|w| w.hwnd).collect();
    let mut done = Ok(());
    // The one that was in front comes last. One that does not take it can be asked again.
    let mut left: Vec<Was> = vec![];
    for w in windows.into_iter().rev() {
        let r = if hung(w.hwnd) { Err(HUNG) } else { restore(&w).then_some(()).ok_or(FIXED) };
        if r.is_err() {
            done = r;
            left.insert(0, w);
        }
    }
    if !left.is_empty() {
        *kept = Some(Last { windows: left, front, at });
    }
    drop(kept);
    // One that was minimised in the meantime stays so, unless it was us.
    if exists(front) && !hung(front) && (all.contains(&front) || visible(front)) {
        self::front(front);
    }
    done
}
fn restore(w: &Was) -> bool {
    let Some(now) = remember(w.hwnd) else { return false };
    // As `GetWindowPlacement` says it: 1 as usual, 2 minimised, 3 maximised.
    let (state, old) = (now.place.showCmd, w.place.showCmd);
    if state == old && now.outer == w.outer {
        return true;
    }
    if state != old || old != SW_SHOWNORMAL.0 as u32 {
        let p = WINDOWPLACEMENT { flags: w.place.flags | WPF_ASYNCWINDOWPLACEMENT, showCmd: quietly(old), ..w.place };
        if unsafe { SetWindowPlacement(hwnd(w.hwnd), &p) }.is_err() {
            // A program that runs as administrator takes only this much from us.
            let (small, was_small) = (SW_SHOWMINIMIZED.0 as u32 == state, SW_SHOWMINIMIZED.0 as u32 == old);
            match (small, was_small) {
                (true, false) => activate(w.hwnd),
                (false, true) => minimize(w.hwnd),
                _ => return false,
            }
            return true;
        }
    }
    old != SW_SHOWNORMAL.0 as u32 || put(w.hwnd, w.outer, true) && put(w.hwnd, w.outer, true)
}
/// The way into a state that takes the keyboard from nobody, as far as there is one.
fn quietly(state: u32) -> u32 {
    match SHOW_WINDOW_CMD(state as i32) {
        SW_SHOWMINIMIZED => SW_SHOWMINNOACTIVE.0 as u32,
        SW_SHOWMAXIMIZED => state,
        _ => SW_SHOWNOACTIVATE.0 as u32,
    }
}

pub fn foreground() -> isize {
    unsafe { id(GetForegroundWindow()) }
}
/// The window itself, or the main one if it is a dialog of it.
pub fn root_owner(h: isize) -> isize {
    unsafe { id(GetAncestor(hwnd(h), GA_ROOTOWNER)) }
}
pub fn pid(h: HWND) -> u32 {
    let mut p = 0;
    unsafe { GetWindowThreadProcessId(h, Some(&mut p)) };
    p
}
pub fn exists(h: isize) -> bool {
    unsafe { IsWindow(Some(hwnd(h))).as_bool() }
}
pub fn activate(h: isize) {
    unsafe {
        let w = hwnd(h);
        // Windows refuses this for programs that run as administrator, but lets us switch to them,
        // which brings them back as well.
        if IsIconic(w).as_bool() && !ShowWindowAsync(w, SW_RESTORE).as_bool() {
            crate::util::earn_foreground();
            SwitchToThisWindow(w, true);
        }
    }
    front(h);
}
/// Give it the keyboard, whatever state it is in.
pub fn front(h: isize) {
    crate::util::earn_foreground();
    unsafe {
        // Bring its open dialog, if there is one.
        let _ = SetForegroundWindow(GetLastActivePopup(hwnd(h)));
    }
}

/// Let whoever wants to come to the front, as far as this is ours to give.
pub fn let_forward() {
    unsafe {
        let _ = AllowSetForegroundWindow(ASFW_ANY);
    }
}

/// Where a window ends up when it is dropped somewhere.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Landing {
    pub monitor: isize,
    /// What will be seen of it, on the desktop.
    pub seen: Rect,
    /// Its real place, which includes the invisible edges that are there to be grabbed.
    place: Rect,
    maximized: bool,
}
fn from(r: RECT) -> Rect {
    rect(r.left as f32, r.top as f32, (r.right - r.left) as f32, (r.bottom - r.top) as f32)
}
/// Where window `h` goes when it is dropped at that point of the desktop. A maximised one stays
/// maximised and a full-screen one full-screen, so on the screen they are on they go nowhere.
/// Others keep their size.
pub fn landing(h: isize, x: i32, y: i32) -> Option<Landing> {
    unsafe {
        let w = hwnd(h);
        let mut p = WINDOWPLACEMENT { length: size_of::<WINDOWPLACEMENT>() as u32, ..Default::default() };
        GetWindowPlacement(w, &mut p).ok()?;
        let info = |m: HMONITOR| {
            let mut i = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
            GetMonitorInfoW(m, &mut i).as_bool().then_some(i)
        };
        let dpi = |m: HMONITOR| {
            let (mut x, mut y) = (96, 96);
            let _ = GetDpiForMonitor(m, MDT_EFFECTIVE_DPI, &mut x, &mut y);
            x as f32
        };
        let (was, to) = (MonitorFromWindow(w, MONITOR_DEFAULTTONEAREST), MonitorFromPoint(POINT { x, y }, MONITOR_DEFAULTTONEAREST));
        let (old, new) = (info(was)?, info(to)?);
        let hidden = IsIconic(w).as_bool();
        let maximized = IsZoomed(w).as_bool() || hidden && p.flags.contains(WPF_RESTORETOMAXIMIZED);
        if maximized && !hidden && was == to {
            return None;
        }
        let mut place = from(p.rcNormalPosition);
        let mut edges = [0.0; 4];
        if !hidden && !maximized {
            let mut r = RECT::default();
            GetWindowRect(w, &mut r).ok()?;
            place = from(r);
            if r == old.rcMonitor {
                let all = from(new.rcMonitor);
                return (was != to).then_some(Landing { monitor: id_of(to), seen: all, place: all, maximized });
            }
            let mut q = RECT::default();
            if DwmGetWindowAttribute(w, DWMWA_EXTENDED_FRAME_BOUNDS, &mut q as *mut _ as _, size_of::<RECT>() as u32).is_ok() {
                edges = [q.left - r.left, q.top - r.top, r.right - q.right, r.bottom - q.bottom].map(|e| e.max(0) as f32);
            }
        }
        let k = dpi(to) / dpi(was);
        let [l, t, r, b] = edges;
        let seen = land(((place.w - l - r) * k, (place.h - t - b) * k), (x as f32, y as f32), from(new.rcWork));
        let place = rect(seen.x - l * k, seen.y - t * k, seen.w + (l + r) * k, seen.h + (t + b) * k);
        Some(Landing { monitor: id_of(to), seen: if maximized { from(new.rcWork) } else { seen }, place, maximized })
    }
}
/// Move it there. `false` when Windows does not allow it, because the program
/// runs as administrator. A program that hangs moves when it is back.
pub fn move_to(h: isize, l: &Landing) -> bool {
    unsafe {
        let (w, r) = (hwnd(h), l.place);
        if IsIconic(w).as_bool() || IsZoomed(w).as_bool() {
            let p = WINDOWPLACEMENT {
                length: size_of::<WINDOWPLACEMENT>() as u32,
                flags: WPF_ASYNCWINDOWPLACEMENT,
                showCmd: SW_SHOWNOACTIVATE.0 as u32,
                rcNormalPosition: RECT { left: r.x as i32, top: r.y as i32, right: r.right() as i32, bottom: r.bottom() as i32 },
                ..Default::default()
            };
            if SetWindowPlacement(w, &p).is_err() {
                return false;
            }
        }
        // On a screen with another scale it changes its size by itself, so it is told twice.
        for _ in 0..2 {
            if SetWindowPos(w, None, r.x as i32, r.y as i32, r.w as i32, r.h as i32, SWP_NOZORDER | SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS).is_err() {
                return false;
            }
        }
        if l.maximized {
            let _ = ShowWindowAsync(w, SW_MAXIMIZE);
        }
        true
    }
}
fn id_of(m: HMONITOR) -> isize {
    m.0 as isize
}
pub fn minimize(h: isize) {
    unsafe {
        // A program that runs as administrator does not take this from us, but it does take the command of its own menu.
        if !ShowWindowAsync(hwnd(h), SW_MINIMIZE).as_bool() {
            let _ = PostMessageW(Some(hwnd(h)), WM_SYSCOMMAND, WPARAM(SC_MINIMIZE as usize), LPARAM(0));
        }
    }
}
/// Ask a window to close. A program with unsaved work asks about it by itself.
pub fn quit(h: isize) {
    unsafe {
        let _ = PostMessageW(Some(hwnd(h)), WM_CLOSE, WPARAM(0), LPARAM(0));
    }
}
pub fn close(h: isize) {
    unsafe {
        let _ = PostMessageW(Some(hwnd(h)), WM_SYSCOMMAND, WPARAM(SC_CLOSE as usize), LPARAM(0));
    }
}
pub fn hung(h: isize) -> bool {
    unsafe { IsHungAppWindow(hwnd(h)).as_bool() }
}
/// The process that draws the desktop.
pub fn is_shell(pid: u32) -> bool {
    let mut p = 0;
    unsafe { GetWindowThreadProcessId(GetShellWindow(), Some(&mut p)) };
    pid == 0 || pid == p
}
/// End a program, but never the desktop.
pub fn end_task(pid: u32) -> bool {
    !is_shell(pid) && end(pid)
}
pub fn end(pid: u32) -> bool {
    unsafe {
        let Ok(p) = OpenProcess(PROCESS_TERMINATE, false, pid) else { return false };
        let r = TerminateProcess(p, 1).is_ok();
        let _ = CloseHandle(p);
        r
    }
}
pub fn elevated(pid: u32) -> bool {
    use windows::Win32::Security::*;
    unsafe {
        let Ok(p) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else { return true };
        let mut t = HANDLE::default();
        let mut e = TOKEN_ELEVATION::default();
        let mut n = 0;
        let ok = OpenProcessToken(p, TOKEN_QUERY, &mut t).is_ok() && GetTokenInformation(t, TokenElevation, Some(&mut e as *mut _ as _), size_of::<TOKEN_ELEVATION>() as u32, &mut n).is_ok();
        let _ = CloseHandle(t);
        let _ = CloseHandle(p);
        !ok || e.TokenIsElevated != 0
    }
}

fn is_fullscreen_window(class: &str, style: WINDOW_STYLE, zoomed: bool, r: RECT, q: RECT) -> bool {
    if matches!(class, "Progman" | "WorkerW" | "Shell_TrayWnd" | "XamlExplorerHostIslandWindow" | "IslandWindow" | "Windows.UI.Core.CoreWindow" | "ForegroundStaging" | "MultitaskingViewFrame") {
        return false;
    }
    // Programs that draw their own title bar clear `WS_CAPTION`, or resize to `rcWork` without
    // `WS_MAXIMIZE`, and while the taskbar is hidden `rcWork` is the whole screen.
    // Being maximised alone says nothing: a browser that was maximised still is while it plays a video in full
    // screen, but it has taken its frame off.
    let resizable = style.contains(WS_THICKFRAME);
    let maximised = zoomed || style.contains(WS_MAXIMIZE);
    if maximised && (resizable || style.contains(WS_CAPTION)) || resizable && !style.contains(WS_POPUP) {
        return false;
    }
    r.left <= q.left && r.top <= q.top && r.right >= q.right && r.bottom >= q.bottom
}

/// The monitor a window covers completely, taskbar area included.
pub fn fullscreen(h: isize) -> Option<isize> {
    unsafe {
        let w = hwnd(h);
        if h == 0 || !IsWindowVisible(w).as_bool() || cloaked(w) {
            return None;
        }
        let mut pid = 0;
        GetWindowThreadProcessId(w, Some(&mut pid));
        if pid == GetCurrentProcessId() {
            return None;
        }
        let ex = WINDOW_EX_STYLE(GetWindowLongW(w, GWL_EXSTYLE) as u32);
        if overlay_style(ex) {
            return None;
        }
        let mut r = RECT::default();
        GetWindowRect(w, &mut r).ok()?;
        let m = MonitorFromWindow(w, MONITOR_DEFAULTTONULL);
        let mut i = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
        if !GetMonitorInfoW(m, &mut i).as_bool() {
            return None;
        }
        let style = WINDOW_STYLE(GetWindowLongW(w, GWL_STYLE) as u32);
        is_fullscreen_window(&class(w), style, IsZoomed(w).as_bool(), r, i.rcMonitor).then_some(m.0 as isize)
    }
}
fn is_desktop(w: HWND) -> bool {
    matches!(class(w).as_str(), "Progman" | "WorkerW")
}
/// Whether the icons of the desktop are away because of us.
static NO_ICONS: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
/// Take the icons of Windows off the desktop, or give them back. Nothing is written into Windows: a new Explorer shows them
/// again, and then `look` makes sure of it once more. Icons that he switched off in Windows himself stay away.
pub fn desktop_icons(on: bool, look: bool) {
    use std::sync::atomic::Ordering::Relaxed;
    if NO_ICONS.swap(!on, Relaxed) == !on && !look {
        return;
    }
    let (list, his) = (icon_list(), crate::util::reg_u32(windows::Win32::System::Registry::HKEY_CURRENT_USER, r"Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced", "HideIcons") == Some(1));
    if let Some(list) = list.filter(|l| unsafe { IsWindowVisible(*l).as_bool() } != on && !(on && his)) {
        // Explorer may be busy, and nobody waits for it here.
        let _ = unsafe { ShowWindowAsync(list, if on { SW_SHOWNA } else { SW_HIDE }) };
    }
}
/// The list with the icons. It is in the window of the desktop, or in one of those behind it.
fn icon_list() -> Option<HWND> {
    let child = |of: Option<HWND>, after: Option<HWND>, class: PCWSTR| unsafe { FindWindowExW(of, after, class, None) }.ok().filter(|w| !w.is_invalid());
    let inside = |w: HWND| child(Some(w), None, w!("SHELLDLL_DefView")).and_then(|v| child(Some(v), None, w!("SysListView32")));
    child(None, None, w!("Progman")).and_then(inside).or_else(|| {
        let mut w = child(None, None, w!("WorkerW"));
        for _ in 0..200 {
            let here = w?;
            if let Some(l) = inside(here) {
                return Some(l);
            }
            w = child(None, Some(here), w!("WorkerW"));
        }
        None
    })
}
/// What a window that lies on the desktop needs so that it is seen there and nowhere else. Only looks.
pub fn desk_fix(h: isize) -> Fix {
    let me = unsafe { GetCurrentProcessId() };
    let mut own = RECT::default();
    if unsafe { GetWindowRect(hwnd(h), &mut own) }.is_err() {
        return Fix::Stay;
    }
    let below = std::iter::successors(Some(hwnd(h)), |w| unsafe { GetWindow(*w, GW_HWNDNEXT) }.ok().filter(|w| !w.is_invalid())).skip(1).take(2000);
    looks::desk_fix(
        behind_desktop(h),
        below.map(|w| unsafe {
            let (mut r, mut both) = (RECT::default(), RECT::default());
            if !IsWindowVisible(w).as_bool() || GetWindowRect(w, &mut r).is_err() || !IntersectRect(&mut both, &r, &own).as_bool() {
                Under::Other
            } else if is_desktop(w) {
                Under::Desktop
            } else if pid(w) == me || IsIconic(w).as_bool() || cloaked(w) || click_through(WINDOW_EX_STYLE(GetWindowLongW(w, GWL_EXSTYLE) as u32)) {
                Under::Other
            } else {
                Under::App
            }
        }),
    )
}
/// The highest window of the desktop that lies over `h`, where the middle of `h` is.
pub fn desktop_over(h: isize) -> Option<isize> {
    let mut r = RECT::default();
    unsafe { GetWindowRect(hwnd(h), &mut r) }.ok()?;
    let (x, y) = ((r.left + r.right) / 2, (r.top + r.bottom) / 2);
    let (mut w, mut found) = (hwnd(h), None);
    // The order may change while we go through it, so not for ever.
    for _ in 0..2000 {
        w = match unsafe { GetWindow(w, GW_HWNDPREV) } {
            Ok(p) if !p.is_invalid() => p,
            _ => break,
        };
        let mut d = RECT::default();
        if unsafe { IsWindowVisible(w).as_bool() && is_desktop(w) && GetWindowRect(w, &mut d).is_ok() } && x >= d.left && x < d.right && y >= d.top && y < d.bottom {
            found = Some(id(w));
        }
    }
    found
}
/// "Show desktop" cannot minimise every window. Some, like a full-screen game, stay as they are and the desktop comes in
/// front of them: they are not minimised, and still nothing of them is seen.
pub fn behind_desktop(h: isize) -> bool {
    unsafe {
        let mut r = RECT::default();
        if GetWindowRect(hwnd(h), &mut r).is_err() {
            return false;
        }
        let (x, y) = ((r.left + r.right) / 2, (r.top + r.bottom) / 2);
        let mut w = hwnd(h);
        // The order may change while we go through it, so not for ever.
        for _ in 0..2000 {
            w = match GetWindow(w, GW_HWNDPREV) {
                Ok(p) if !p.is_invalid() => p,
                _ => return false,
            };
            if !IsWindowVisible(w).as_bool() || !is_desktop(w) {
                continue;
            }
            let mut d = RECT::default();
            if GetWindowRect(w, &mut d).is_ok() && x >= d.left && x < d.right && y >= d.top && y < d.bottom {
                return true;
            }
        }
        false
    }
}
/// Where a window ends, seen from the strip kept free for the bar.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Foot {
    /// Before it, or beside it.
    Short,
    /// Right on it, as maximised and snapped windows do.
    Stands,
    /// It reaches into it and is seen there between the islands.
    Under,
}
fn foot(q: RECT, zoomed: bool, (l, t, r, b): (i32, i32, i32, i32), top: bool) -> Foot {
    let (over, begins) = if top { (b - q.top, q.bottom > b) } else { (q.bottom - t, q.top < t) };
    // Maximised windows may hang over by the width of a frame that is not there to be seen.
    let near = if zoomed { 16 } else { 3 };
    let (past, starts) = if top { (q.bottom <= t, q.top < b) } else { (q.top >= b, q.bottom > t) };
    match over {
        _ if q.right <= l || q.left >= r || past => Foot::Short,
        d if d.abs() <= near && begins => Foot::Stands,
        _ if starts => Foot::Under,
        _ => Foot::Short,
    }
}
/// The window that stands on the bar, which has this strip of the monitor to itself. `list` goes from front to back;
/// what is in front decides, so a window that was pulled down over the strip can still be seen there.
pub fn stands(list: impl Iterator<Item = isize>, monitor: isize, strip: (i32, i32, i32, i32), top: bool) -> Option<isize> {
    for h in list {
        unsafe {
            let w = hwnd(h);
            let zoomed = IsZoomed(w).as_bool();
            if IsIconic(w).as_bool() || zoomed && MonitorFromWindow(w, MONITOR_DEFAULTTONEAREST).0 as isize != monitor {
                continue;
            }
            let mut q = RECT::default();
            if DwmGetWindowAttribute(w, DWMWA_EXTENDED_FRAME_BOUNDS, &mut q as *mut _ as _, size_of::<RECT>() as u32).is_err() && GetWindowRect(w, &mut q).is_err() {
                continue;
            }
            match foot(q, zoomed, strip, top) {
                Foot::Short => {}
                Foot::Stands => return Some(h),
                Foot::Under => return None,
            }
        }
    }
    None
}
pub fn zoomed(h: isize) -> bool {
    unsafe { IsZoomed(hwnd(h)).as_bool() }
}
/// Does what is visible of a window reach into this part of a monitor (`left, top, right, bottom`)?
pub fn reaches(h: isize, monitor: isize, (l, t, r, b): (i32, i32, i32, i32)) -> bool {
    unsafe {
        let w = hwnd(h);
        // A maximised window hangs a little over the edges, into the next monitor.
        if IsZoomed(w).as_bool() && MonitorFromWindow(w, MONITOR_DEFAULTTONEAREST).0 as isize != monitor {
            return false;
        }
        let mut q = RECT::default();
        // Without the invisible edges that are there to be grabbed.
        if DwmGetWindowAttribute(w, DWMWA_EXTENDED_FRAME_BOUNDS, &mut q as *mut _ as _, size_of::<RECT>() as u32).is_err() && GetWindowRect(w, &mut q).is_err() {
            return false;
        }
        q.left < r && q.right > l && q.top < b && q.bottom > t
    }
}
/// How large a window is as it is seen; none for one that is minimised.
pub fn size(h: isize) -> Option<(f32, f32)> {
    let w = HWND(h as _);
    let mut q = RECT::default();
    unsafe {
        if IsIconic(w).as_bool() || DwmGetWindowAttribute(w, DWMWA_EXTENDED_FRAME_BOUNDS, &mut q as *mut _ as _, size_of::<RECT>() as u32).is_err() && GetWindowRect(w, &mut q).is_err() {
            return None;
        }
    }
    (q.right > q.left && q.bottom > q.top).then_some(((q.right - q.left) as f32, (q.bottom - q.top) as f32))
}
/// Windows itself says a full-screen game is running.
pub fn game_running() -> bool {
    unsafe { SHQueryUserNotificationState().is_ok_and(|s| s == QUNS_RUNNING_D3D_FULL_SCREEN) }
}
/// Windows keeps a list of the games it has seen, for its Game Bar and Game Mode. It knows those that come from no shop
/// and those that fill the screen with an ordinary window. `exe` is a full path in small letters.
pub fn listed_game(exe: &str) -> bool {
    const LIST: &str = r"System\GameConfigStore\Children";
    /// A game started for the first time may join the list a moment later, so a no is asked about again.
    const AGAIN: Duration = Duration::from_secs(5);
    thread_local!(static LAST: RefCell<(String, bool, Option<Instant>)> = const { RefCell::new((String::new(), false, None)) });
    if exe.is_empty() {
        return false;
    }
    LAST.with_borrow_mut(|last| {
        if last.0 != exe || !last.1 && last.2.is_none_or(|t| t.elapsed() > AGAIN) {
            let yes = reg_keys(HKEY_CURRENT_USER, LIST).iter().any(|k| reg_text(HKEY_CURRENT_USER, &format!("{LIST}\\{k}"), "MatchedExeFullPath").is_some_and(|p| p.to_lowercase() == exe));
            *last = (exe.into(), yes, Some(Instant::now()));
        }
        last.1
    })
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Change {
    /// Something appeared, disappeared, moved between desktops or was minimised.
    List,
    /// Another process took the foreground.
    Foreground,
    /// The window in front moved or changed size; only with `FOLLOW`.
    Moved,
    /// A taskbar window of Explorer was shown.
    Taskbar,
}

/// Report `Change::Moved` as well.
pub static FOLLOW: AtomicBool = AtomicBool::new(false);
/// While a window is dragged it moves with every step of the mouse; this often is enough.
const MOVES: Duration = Duration::from_millis(50);

thread_local! {
    static POST: RefCell<Option<Post<Change>>> = const { RefCell::new(None) };
    static FOLLOWED: Cell<Option<HWINEVENTHOOK>> = const { Cell::new(None) };
    static MOVED: Cell<Option<Instant>> = const { Cell::new(None) };
    static SHOWN: Cell<Option<Instant>> = const { Cell::new(None) };
}

/// Watch for what the shell hook does not report. Runs on its own thread; costs nothing while nothing happens.
pub fn watch(post: Post<Change>) {
    unsafe extern "system" fn hook(_: HWINEVENTHOOK, ev: u32, h: HWND, obj: i32, child: i32, _: u32, _: u32) {
        if obj != OBJID_WINDOW.0 || child != 0 || h.is_invalid() {
            return;
        }
        let what = match ev {
            EVENT_SYSTEM_FOREGROUND => {
                follow(h);
                Change::Foreground
            }
            EVENT_SYSTEM_MOVESIZEEND if !FOLLOW.load(Relaxed) => return,
            EVENT_SYSTEM_MOVESIZEEND => Change::Moved,
            EVENT_OBJECT_LOCATIONCHANGE => {
                let now = Instant::now();
                if unsafe { GetAncestor(h, GA_ROOT) } != h || MOVED.get().is_some_and(|t| now - t < MOVES) {
                    return;
                }
                MOVED.set(Some(now));
                Change::Moved
            }
            EVENT_OBJECT_SHOW => {
                if !matches!(class(h).as_str(), "Shell_TrayWnd" | "Shell_SecondaryTrayWnd") {
                    return;
                }
                // Explorer may show it as often as we hide it. Whoever hears of it looks again a little later.
                let now = Instant::now();
                if SHOWN.get().is_some_and(|t| now - t < MOVES) {
                    return;
                }
                SHOWN.set(Some(now));
                Change::Taskbar
            }
            _ => Change::List,
        };
        POST.with_borrow(|p| {
            if let Some(p) = p {
                p(what)
            }
        });
    }
    /// Places are reported for everything that moves, the pointer included, so listen to one thread only.
    fn follow(h: HWND) {
        unsafe {
            if let Some(old) = FOLLOWED.take() {
                let _ = UnhookWinEvent(old);
            }
            if FOLLOW.load(Relaxed) {
                let thread = GetWindowThreadProcessId(h, None);
                if thread != 0 {
                    let e = EVENT_OBJECT_LOCATIONCHANGE;
                    FOLLOWED.set(Some(SetWinEventHook(e, e, None, Some(hook), 0, thread, WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS)));
                }
            }
        }
    }
    crate::util::thread("windows", move || unsafe {
        POST.set(Some(post));
        for (a, b) in [
            (EVENT_OBJECT_CLOAKED, EVENT_OBJECT_UNCLOAKED),
            (EVENT_SYSTEM_MINIMIZESTART, EVENT_SYSTEM_MINIMIZEEND),
            (EVENT_SYSTEM_MOVESIZEEND, EVENT_SYSTEM_MOVESIZEEND),
            (EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_FOREGROUND),
            (EVENT_OBJECT_SHOW, EVENT_OBJECT_SHOW),
        ] {
            SetWinEventHook(a, b, None, Some(hook), 0, 0, WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS);
        }
        follow(GetForegroundWindow());
        let mut m = MSG::default();
        while GetMessageW(&mut m, None, 0, 0).as_bool() {
            DispatchMessageW(&m);
        }
    });
}

/// A readable name for a program without one: its file description, else the file name.
pub fn describe(exe: &str) -> String {
    use windows::Win32::Storage::FileSystem::*;
    let read = || unsafe {
        let p = HSTRING::from(exe);
        let n = GetFileVersionInfoSizeW(&p, None);
        if n == 0 {
            return None;
        }
        let mut b = vec![0u8; n as usize];
        GetFileVersionInfoW(&p, None, n, b.as_mut_ptr() as _).ok()?;
        let (mut q, mut len) = (std::ptr::null_mut(), 0u32);
        if !VerQueryValueW(b.as_ptr() as _, w!(r"\VarFileInfo\Translation"), &mut q, &mut len).as_bool() || len < 4 {
            return None;
        }
        let t = std::slice::from_raw_parts(q as *const u16, 2);
        let key = HSTRING::from(format!(r"\StringFileInfo\{:04x}{:04x}\FileDescription", t[0], t[1]));
        if !VerQueryValueW(b.as_ptr() as _, &key, &mut q, &mut len).as_bool() || len < 2 {
            return None;
        }
        let s = text(std::slice::from_raw_parts(q as *const u16, len as usize));
        (!s.trim().is_empty()).then(|| s.trim().to_string())
    };
    read().unwrap_or_else(|| file_stem(exe))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_stands_on_the_bar() {
        let r = |left, top, right, bottom| RECT { left, top, right, bottom };
        let strip = (0, 1022, 1920, 1080);
        let f = |q, zoomed| foot(q, zoomed, strip, false);
        assert_eq!(f(r(0, 0, 1920, 1022), true), Foot::Stands);
        assert_eq!(f(r(-8, -8, 1928, 1030), true), Foot::Stands, "a frame that hangs over");
        assert_eq!(f(r(960, 0, 1920, 1022), false), Foot::Stands, "half of the screen");
        assert_eq!(f(r(100, 100, 900, 800), false), Foot::Short);
        assert_eq!(f(r(100, 100, 900, 1050), false), Foot::Under);
        assert_eq!(f(r(0, 0, 1920, 1080), false), Foot::Under, "full screen");
        assert_eq!(f(r(1920, 0, 3840, 1040), true), Foot::Short, "on the next screen");
        assert_eq!(f(r(100, 1080, 900, 1500), false), Foot::Short, "below this one");
        let strip = (0, 0, 1920, 58);
        let f = |q, zoomed| foot(q, zoomed, strip, true);
        assert_eq!(f(r(0, 58, 1920, 1080), true), Foot::Stands);
        assert_eq!(f(r(0, 200, 800, 700), false), Foot::Short);
        assert_eq!(f(r(0, 20, 800, 700), false), Foot::Under);
    }
    fn win(hwnd: isize, app: &str, minimized: bool) -> Win {
        Win { hwnd, title: "Some window".into(), aumid: app.into(), exe: String::new(), pid: 0, minimized, monitor: 0 }
    }
    #[test]
    fn a_name_means_the_newest_window_that_is_not_minimised() {
        let list = [win(1, "notes", true), win(2, "paint", false), win(3, "notes", false), win(4, "notes", false), win(5, "music", true), win(6, "music", true), win(7, "", false)];
        let of = |app, not| pick(&list, app, not).map(|w| w.hwnd);
        assert_eq!(of("notes", 0), Ok(3));
        assert_eq!(of("notes", 3), Ok(4), "the second of two");
        assert_eq!(of("music", 0), Ok(5), "all of them are minimised");
        assert_eq!(of("paint", 2), Err(NONE), "side by side with itself takes two");
        assert_eq!(of("chess", 0), Err(NONE));
        assert_eq!(of("", 0), Err(NONE), "one whose app is not known is never meant");
    }
    #[test]
    fn without_a_window_nothing_is_done_and_it_says_so() {
        // No window has these numbers: they are odd, and those of Windows never are.
        let gone = [win(0x7fff_fff1, "notes", false), win(0x7fff_fff3, "paint", false)];
        let (a, b) = (|| "notes".to_string(), || "paint".to_string());
        for m in [Move::Front(a()), Move::Minimize(a()), Move::Maximize(a()), Move::Half(a(), Side::Left), Move::Beside(a(), b())] {
            assert_eq!(place(&m, &[]), Err(NONE), "{m:?}");
            if !exists(gone[0].hwnd) && !exists(gone[1].hwnd) {
                assert_eq!(place(&m, &gone), Err(NONE), "{m:?}");
            }
        }
        assert_eq!(place(&Move::MinimizeAll, &[]), Ok(()));
        assert_eq!(place(&Move::Desktop, &[]), Ok(()), "it is there already, and the keys would bring everything back");
        assert_eq!(place(&Move::Back, &[]), Err(NOTHING));
    }
    #[test]
    fn orders_in_one_breath_go_back_together() {
        let start = Instant::now();
        let last = |all: &[(isize, i32)], front, after: u64| {
            let windows = all.iter().map(|(h, x)| Was { hwnd: *h, pid: 1, place: Default::default(), outer: Spot::new(*x, 0, 9, 9) }).collect();
            Last { windows, front, at: start + Duration::from_millis(after) }
        };
        let of = |l: &Last| (l.windows.iter().map(|w| (w.hwnd, w.outer.x)).collect::<Vec<_>>(), l.front);
        let both = joined(Some(last(&[(2, 20)], 2, 0)), last(&[(4, 40), (2, 25)], 4, 100));
        assert_eq!(of(&both), (vec![(2, 20), (4, 40)], 2), "where it was before the first one");
        assert_eq!(of(&joined(Some(last(&[(2, 20)], 2, 0)), last(&[(4, 40)], 4, 5000))), (vec![(4, 40)], 4), "another order, much later");
        assert_eq!(of(&joined(None, last(&[(4, 40)], 4, 0))), (vec![(4, 40)], 4));
    }
    #[test]
    fn going_back_takes_the_keyboard_from_nobody() {
        assert_eq!(quietly(SW_SHOWNORMAL.0 as u32), SW_SHOWNOACTIVATE.0 as u32);
        assert_eq!(quietly(SW_SHOWMINIMIZED.0 as u32), SW_SHOWMINNOACTIVE.0 as u32);
        assert_eq!(quietly(SW_SHOWMAXIMIZED.0 as u32), SW_SHOWMAXIMIZED.0 as u32, "for this there is no quiet way");
    }
    #[test]
    fn a_program_windows_never_saw_as_a_game_is_not_listed() {
        assert!(!listed_game(""));
        assert!(!listed_game(r"c:\windows\explorer.exe"));
    }
    #[test]
    #[ignore = "needs a computer that has played something"]
    fn games_windows_has_seen_are_listed() {
        let list = r"System\GameConfigStore\Children";
        let all: Vec<_> = reg_keys(HKEY_CURRENT_USER, list).iter().filter_map(|k| reg_text(HKEY_CURRENT_USER, &format!("{list}\\{k}"), "MatchedExeFullPath")).collect();
        assert!(!all.is_empty());
        for p in all {
            assert!(listed_game(&p.to_lowercase()), "{p}");
        }
    }
    #[test]
    fn borderless_maximised_windows_are_not_full_screen() {
        let screen = RECT { left: 0, top: 0, right: 2560, bottom: 1600 };
        let over = RECT { left: -7, top: -7, right: 2567, bottom: 1607 };
        assert!(is_fullscreen_window("Chrome_WidgetWin_1", WS_POPUP, false, screen, screen));
        assert!(is_fullscreen_window("UnityWndClass", WINDOW_STYLE(0), false, screen, screen));
        assert!(is_fullscreen_window("Chrome_WidgetWin_1", WS_MAXIMIZE | WS_SYSMENU, true, screen, screen), "a video in a browser that was maximised");
        assert!(!is_fullscreen_window("Chrome_WidgetWin_1", WS_CAPTION | WS_THICKFRAME | WS_MAXIMIZE, true, over, screen));
        assert!(!is_fullscreen_window("Chrome_WidgetWin_1", WS_POPUP | WS_THICKFRAME | WS_MAXIMIZE, true, screen, screen));
        assert!(!is_fullscreen_window("Chrome_WidgetWin_1", WS_THICKFRAME, false, screen, screen));
        assert!(!is_fullscreen_window("IslandWindow", WS_POPUP, false, screen, screen));
        assert!(!is_fullscreen_window("Windows.UI.Core.CoreWindow", WS_POPUP, false, screen, screen));
    }
    #[test]
    fn click_through_and_overlay_styles() {
        assert!(click_through(WS_EX_TRANSPARENT | WS_EX_LAYERED));
        assert!(click_through(WS_EX_TRANSPARENT | WS_EX_LAYERED | WS_EX_TOPMOST));
        assert!(!click_through(WS_EX_TRANSPARENT));
        assert!(!click_through(WS_EX_LAYERED));
        assert!(!click_through(WINDOW_EX_STYLE(0)));
        assert!(overlay_style(WS_EX_TRANSPARENT | WS_EX_LAYERED));
        assert!(overlay_style(WS_EX_NOACTIVATE));
        assert!(!overlay_style(WS_EX_TOOLWINDOW));
        assert!(!overlay_style(WS_EX_TOPMOST));
    }
}
