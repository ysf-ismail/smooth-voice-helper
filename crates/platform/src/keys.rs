//! The keys the shell answers instead of Windows. The hook has a thread to itself: whatever the
//! rest of the program does, typing stays immediate.
use crate::Post;
use std::cell::RefCell;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering::Relaxed};
use windows::Win32::Foundation::*;
use windows::Win32::Globalization::*;
use windows::Win32::System::SystemInformation::GetTickCount64;
use windows::Win32::System::Threading::*;
use windows::Win32::UI::Input::Ime::ImmGetDefaultIMEWnd;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Key {
    /// The Windows key on its own.
    Win,
    /// Win+1…9, counted from 0; with Shift: a new window.
    App(usize, bool),
    Quick,
    Tray,
    Search,
    /// Win+V: what was copied.
    Clips,
    /// Tab pressed with Alt, or held long enough for another step. The first is true backwards; the second says that this
    /// is the first one since Alt went down: whatever was left of an older round is over.
    Switch(bool, bool),
    /// Alt released: go to the chosen window.
    SwitchDone,
    /// A key pressed while the switcher is open.
    SwitchKey(u16),
    VolumeUp,
    VolumeDown,
    Mute,
    /// Keys were pressed that may have changed the keyboard language. Windows does that itself.
    Language,
    /// The key that was asked for with `AWAY`. Nobody else gets it.
    Away,
}

pub static WIN: AtomicBool = AtomicBool::new(false);
pub static ALT_TAB: AtomicBool = AtomicBool::new(false);
pub static VOLUME: AtomicBool = AtomicBool::new(false);
pub static CLIPS: AtomicBool = AtomicBool::new(false);
/// Set by the shell while the window switcher is open.
pub static SWITCHING: AtomicBool = AtomicBool::new(false);
/// Set by the shell while the away screen is there: the next key is kept, and only that one.
pub static AWAY: AtomicBool = AtomicBool::new(false);
static THREAD: AtomicU32 = AtomicU32::new(0);
/// Whether the hook is in.
pub fn running() -> bool {
    THREAD.load(Relaxed) != 0
}
/// When keys for a screenshot were pressed last, in milliseconds since the start of Windows; 0 for never.
static SNIP: AtomicU64 = AtomicU64::new(0);

/// Seconds since keys for a screenshot were pressed: Print Screen or Win+Shift+S.
pub fn since_snip() -> Option<u64> {
    let t = SNIP.load(Relaxed);
    (t != 0).then(|| unsafe { GetTickCount64() }.saturating_sub(t) / 1000)
}

/// What to do with one key event. No system calls, so it can be tested.
#[derive(Debug)]
struct Machine {
    win: bool,
    /// Something else was pressed while Win was down, and Windows saw it.
    used: bool,
    /// Something was pressed and we kept it, so Windows thinks Win was pressed alone.
    kept: bool,
    alt: bool,
    shift: bool,
    alt_kept: bool,
    /// Win+Space: Windows changes the language once Win is let go.
    space: bool,
    down: [bool; 256],
    /// Keys whose press never got to Windows.
    eaten: [bool; 256],
    /// Keys that ended the away screen and are still held: all of them is kept, repeats and release.
    gone: [bool; 256],
    /// Tab was pressed for the switcher while this Alt is down.
    tabbed: bool,
    /// When the Tab that is held makes its next step, and when it was last heard of.
    again: Option<u64>,
    heard: u64,
}
impl Default for Machine {
    fn default() -> Self {
        Self { win: false, used: false, kept: false, alt: false, shift: false, alt_kept: false, space: false, down: [false; 256], eaten: [false; 256], gone: [false; 256], tabbed: false, again: None, heard: 0 }
    }
}
#[derive(Debug, PartialEq, Default)]
struct Verdict {
    swallow: bool,
    /// Slip a meaningless key in, so that releasing Win or Alt does not count as pressing it alone.
    mask: bool,
    key: Option<Key>,
}
struct On {
    win: bool,
    alt_tab: bool,
    volume: bool,
    clips: bool,
    switching: bool,
    away: bool,
    /// Milliseconds since the start of Windows.
    now: u64,
}

/// The modifiers as Windows sees them.
struct Held {
    win: bool,
    alt: bool,
    shift: bool,
    ctrl: bool,
}

impl Machine {
    /// Some releases never arrive: after Win+L they go to the lock screen, and a program
    /// running as administrator keeps its keys to itself. Without this the letters typed next
    /// would be taken for shortcuts.
    fn agree(&mut self, vk: u16, h: Held) {
        if matches!(VIRTUAL_KEY(vk), VK_LWIN | VK_RWIN | VK_LMENU | VK_RMENU | VK_MENU | VK_LSHIFT | VK_RSHIFT | VK_SHIFT | VK_LCONTROL | VK_RCONTROL) {
            // These change with this very event.
            return;
        }
        self.win &= h.win;
        self.alt &= h.alt;
        self.shift &= h.shift;
        if !h.alt {
            (self.tabbed, self.again) = (false, None);
        }
        if !h.ctrl {
            self.down[VK_LCONTROL.0 as usize] = false;
            self.down[VK_RCONTROL.0 as usize] = false;
        }
        if !h.win {
            self.down[VK_LWIN.0 as usize] = false;
            self.down[VK_RWIN.0 as usize] = false;
        }
    }
    /// A release has to go where the press went. If Windows saw one and not the other, the key
    /// would stay down for every program.
    fn step(&mut self, vk: u16, down: bool, on: &On) -> Verdict {
        let i = vk as usize & 255;
        if self.gone[i] {
            (self.gone[i], self.down[i]) = (down, down);
            return Verdict { swallow: true, mask: false, key: None };
        }
        if on.away && down && !self.down[i] {
            // Windows never hears of this key, so nothing else is to be made of it either.
            (self.gone[i], self.down[i]) = (true, true);
            return Verdict { swallow: true, mask: false, key: Some(Key::Away) };
        }
        let was = std::mem::replace(&mut self.down[i], down);
        let mut out = self.decide(vk, down, was, on);
        if !down {
            out.swallow = std::mem::take(&mut self.eaten[i]);
        } else if !out.swallow {
            self.eaten[i] = false;
        } else if !was {
            self.eaten[i] = true;
        }
        out
    }
    fn decide(&mut self, vk: u16, down: bool, was: bool, on: &On) -> Verdict {
        let v = VIRTUAL_KEY(vk);
        let mut out = Verdict::default();
        match v {
            VK_LWIN | VK_RWIN => {
                if down {
                    if !was {
                        (self.win, self.used, self.kept, self.space) = (true, false, false, false);
                    }
                } else {
                    self.win = false;
                    if std::mem::take(&mut self.space) {
                        out.key = Some(Key::Language);
                    }
                    if !self.used && (on.win || self.kept) {
                        out.mask = true;
                        if !self.kept {
                            out.key = Some(Key::Win);
                        }
                    }
                }
                return out;
            }
            VK_LMENU | VK_RMENU | VK_MENU => {
                if down && !was {
                    (self.tabbed, self.again) = (false, None);
                }
                if !down {
                    self.again = None;
                    // Also when the shell has set the flag back in the meantime, busy with the round before: else its
                    // list would stay, and the next Alt+Tab would go one further than it says.
                    if std::mem::take(&mut self.tabbed) || on.switching {
                        out.key = Some(Key::SwitchDone);
                    } else if self.shift {
                        out.key = Some(Key::Language);
                    }
                    out.mask = std::mem::take(&mut self.alt_kept);
                }
                self.alt = down;
                if self.win {
                    self.used = true;
                }
                return out;
            }
            VK_LSHIFT | VK_RSHIFT | VK_SHIFT => {
                self.shift = down;
                if !down && !on.switching && (self.alt || self.ctrl()) {
                    out.key = Some(Key::Language);
                }
                return out;
            }
            VK_LCONTROL | VK_RCONTROL | VK_CONTROL => {
                self.used |= self.win && down;
                if !down && !on.switching && self.shift {
                    out.key = Some(Key::Language);
                }
                return out;
            }
            _ => {}
        }
        if on.volume && !self.win {
            let k = match v {
                VK_VOLUME_UP => Some(Key::VolumeUp),
                VK_VOLUME_DOWN => Some(Key::VolumeDown),
                VK_VOLUME_MUTE => Some(Key::Mute),
                _ => None,
            };
            if let Some(k) = k {
                return Verdict { swallow: true, mask: false, key: (down && !(was && k == Key::Mute)).then_some(k) };
            }
        }
        if v == VK_TAB && self.alt && !self.win && on.alt_tab {
            self.alt_kept = true;
            // Alt+Shift alone is also how Windows changes the keyboard language, and it never sees the Tab.
            // What the keyboard repeats by itself is no press: the steps of a held Tab have a pace of their own.
            let press = down && (!was || on.now.saturating_sub(self.heard) > LOST);
            let key = press.then(|| Key::Switch(self.shift, !std::mem::replace(&mut self.tabbed, true)));
            self.heard = on.now;
            if press {
                self.again = Some(on.now + HOLD);
            } else if !down {
                self.again = None;
            }
            return Verdict { swallow: true, mask: down && self.shift, key };
        }
        if on.switching && self.alt {
            self.alt_kept = true;
            return Verdict { swallow: true, mask: false, key: down.then_some(Key::SwitchKey(vk)) };
        }
        if self.win {
            if !self.alt && !self.ctrl() {
                let k = match vk {
                    0x56 if on.clips && !self.shift => Some(Key::Clips),
                    _ if !on.win => None,
                    0x31..=0x39 => Some(Key::App(vk as usize - 0x31, self.shift)),
                    0x41 if !self.shift => Some(Key::Quick),
                    0x42 if !self.shift => Some(Key::Tray),
                    // Win+Shift+S is a screenshot and stays with Windows.
                    0x53 | 0x51 if !self.shift => Some(Key::Search),
                    _ => None,
                };
                if let Some(k) = k {
                    self.kept = true;
                    return Verdict { swallow: true, mask: false, key: (down && !was).then_some(k) };
                }
            }
            if down {
                self.used = true;
                self.space |= v == VK_SPACE;
            }
        }
        out
    }
    /// The next step of a Tab that is held, when its time has come.
    fn tick(&mut self, on: &On) -> Option<Key> {
        let due = self.again?;
        if !self.alt || !on.switching || on.now.saturating_sub(self.heard) > LOST {
            self.again = None;
            return None;
        }
        if on.now < due {
            return None;
        }
        self.again = Some((due + EVERY).max(on.now + EVERY / 2));
        Some(Key::Switch(self.shift, false))
    }
    fn ctrl(&self) -> bool {
        self.down[VK_LCONTROL.0 as usize] || self.down[VK_RCONTROL.0 as usize]
    }
}

thread_local! {
    static STATE: RefCell<(Machine, Option<Post<Key>>)> = RefCell::new((Machine::default(), None));
    /// The timer of a held Tab; 0 while there is none.
    static PACE: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

fn on_now() -> On {
    On { win: WIN.load(Relaxed), alt_tab: ALT_TAB.load(Relaxed), volume: VOLUME.load(Relaxed), clips: CLIPS.load(Relaxed), switching: SWITCHING.load(Relaxed), away: AWAY.load(Relaxed), now: unsafe { GetTickCount64() } }
}

/// A timer only while Tab is held, for its next step.
unsafe fn pace(next: Option<u64>) {
    unsafe {
        let now = GetTickCount64();
        match next {
            Some(t) => {
                pace(None);
                PACE.set(SetTimer(None, 0, t.saturating_sub(now).max(10) as u32, None));
            }
            None => {
                let id = PACE.replace(0);
                if id != 0 {
                    let _ = KillTimer(None, id);
                }
            }
        }
    }
}

/// Marks what this program sends itself, so that it is not taken for his.
pub(crate) const OURS: usize = 0x534d_4f4f;
/// The helper is working in a window: Escape ends that at once, before anything else hears of it.
pub static PILOT: AtomicBool = AtomicBool::new(false);

/// A held Tab: so long until its second step, and so long between the following ones, whatever the keyboard is set to.
const HOLD: u64 = 450;
const EVERY: u64 = 120;
/// So long after the last sign of it a Tab that still counts as held was let go where nobody heard it. Longer than the
/// longest delay Windows has before a key repeats.
const LOST: u64 = 1100;

fn mask_key() {
    const NOTHING: VIRTUAL_KEY = VIRTUAL_KEY(0xE8);
    unsafe {
        SendInput(&[press(NOTHING, false), press(NOTHING, true)], size_of::<INPUT>() as i32);
    }
}

fn press(v: VIRTUAL_KEY, up: bool) -> INPUT {
    INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: v, dwFlags: if up { KEYEVENTF_KEYUP } else { Default::default() }, dwExtraInfo: OURS, ..Default::default() } } }
}
/// Type this into whatever has the keyboard, letter by letter and in any language. Never a key that does something: what is
/// not a letter or a space is refused, and then nothing is typed.
pub fn write(text: &str) -> bool {
    if text.chars().any(char::is_control) {
        return false;
    }
    let key = |c: u16, up: KEYBD_EVENT_FLAGS| INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki: KEYBDINPUT { wScan: c, dwFlags: KEYEVENTF_UNICODE | up, dwExtraInfo: OURS, ..Default::default() } } };
    let all: Vec<INPUT> = text.encode_utf16().flat_map(|c| [key(c, Default::default()), key(c, KEYEVENTF_KEYUP)]).collect();
    all.is_empty() || unsafe { SendInput(&all, size_of::<INPUT>() as i32) } as usize == all.len()
}
/// Press this key with those held down. Only `pilot::act` does this, after it has looked who has the keyboard.
pub(crate) fn chord(with: &[VIRTUAL_KEY], v: VIRTUAL_KEY) {
    // Without this mark they are the ones of the block with the numbers.
    let far = [VK_UP, VK_DOWN, VK_LEFT, VK_RIGHT, VK_HOME, VK_END, VK_PRIOR, VK_NEXT, VK_DELETE].contains(&v);
    let key = |up: bool| {
        let mut i = press(v, up);
        if far {
            unsafe { i.Anonymous.ki.dwFlags |= KEYEVENTF_EXTENDEDKEY };
        }
        i
    };
    let all: Vec<INPUT> = with.iter().map(|w| press(*w, false)).chain([key(false), key(true)]).chain(with.iter().rev().map(|w| press(*w, true))).collect();
    unsafe {
        SendInput(&all, size_of::<INPUT>() as i32);
    }
}
/// The keyboard language of whoever has the keyboard, the way Windows numbers them; 0 when that cannot be told.
pub fn language() -> u16 {
    unsafe {
        let front = GetForegroundWindow();
        let mut thread = GetWindowThreadProcessId(front, None);
        // The text box may belong to another thread than its window.
        let mut g = GUITHREADINFO { cbSize: size_of::<GUITHREADINFO>() as u32, ..Default::default() };
        if thread != 0 && GetGUIThreadInfo(thread, &mut g).is_ok() && !g.hwndFocus.is_invalid() {
            thread = GetWindowThreadProcessId(g.hwndFocus, None);
        } else if thread != 0 {
            // An old console window says it belongs to the program in it, which has no keyboard. The window of its
            // input method is where it really lives.
            let t = GetWindowThreadProcessId(ImmGetDefaultIMEWnd(front), None);
            if t != 0 {
                thread = t;
            }
        }
        if thread == 0 {
            return 0;
        }
        GetKeyboardLayout(thread).0 as usize as u16
    }
}
/// How many keyboards there are to choose from.
pub fn languages() -> usize {
    unsafe { GetKeyboardLayoutList(None) }.max(0) as usize
}
/// What stands for a language in a small place: its two letters, or the letter Windows uses for Arabic.
pub fn letters(language: u16) -> String {
    const ARABIC: u16 = 0x01;
    if language & 0x3ff == ARABIC {
        return "ع".into();
    }
    locale(language, LOCALE_SISO639LANGNAME).to_uppercase()
}
/// Its whole name, in the language of Windows.
pub fn language_name(language: u16) -> String {
    locale(language, LOCALE_SLOCALIZEDLANGUAGENAME)
}
fn locale(language: u16, what: u32) -> String {
    let mut b = [0u16; 96];
    let n = unsafe { GetLocaleInfoW(language as u32, what, Some(&mut b)) };
    String::from_utf16_lossy(&b[..(n.max(1) as usize - 1).min(b.len())])
}
/// Press Win+Space for the user: the next keyboard.
pub fn next_language() {
    unsafe {
        SendInput(&[press(VK_LWIN, false), press(VK_SPACE, false), press(VK_SPACE, true), press(VK_LWIN, true)], size_of::<INPUT>() as i32);
    }
}
/// What the corner of the taskbar does: every window out of the way, and back again the next time.
/// Explorer has calls for that too, but none of them does anything while its taskbar is hidden.
pub fn show_desktop() {
    unsafe {
        SendInput(&[press(VK_LWIN, false), press(VK_D, false), press(VK_D, true), press(VK_LWIN, true)], size_of::<INPUT>() as i32);
    }
}
/// Press Ctrl+V for the user.
pub fn paste() {
    unsafe {
        SendInput(&[press(VK_CONTROL, false), press(VK_V, false), press(VK_V, true), press(VK_CONTROL, true)], size_of::<INPUT>() as i32);
    }
}
/// Is something held down that would turn Ctrl+V into something else, or Enter, which would repeat?
pub fn busy() -> bool {
    [VK_LWIN, VK_RWIN, VK_SHIFT, VK_CONTROL, VK_MENU, VK_RETURN, VK_V].iter().any(|k| unsafe { GetAsyncKeyState(k.0 as i32) } < 0)
}

unsafe extern "system" fn hook(code: i32, w: WPARAM, l: LPARAM) -> LRESULT {
    unsafe {
        if code == HC_ACTION as i32 {
            let k = &*(l.0 as *const KBDLLHOOKSTRUCT);
            if k.dwExtraInfo != OURS {
                let down = matches!(w.0 as u32, WM_KEYDOWN | WM_SYSKEYDOWN);
                if down && k.vkCode == u32::from(VK_ESCAPE.0) && PILOT.load(Relaxed) {
                    crate::pilot::stop();
                } else if down && PILOT.load(Relaxed) {
                    crate::pilot::watch::key();
                }
                let on = on_now();
                let v = STATE.with_borrow_mut(|(m, post)| {
                    let held = |v: VIRTUAL_KEY| GetAsyncKeyState(v.0 as i32) < 0;
                    let v = VIRTUAL_KEY(k.vkCode as u16);
                    if v == VK_SNAPSHOT || down && v == VK_S && held(VK_SHIFT) && (held(VK_LWIN) || held(VK_RWIN)) {
                        SNIP.store(GetTickCount64(), Relaxed);
                    }
                    m.agree(k.vkCode as u16, Held { win: held(VK_LWIN) || held(VK_RWIN), alt: held(VK_MENU), shift: held(VK_SHIFT), ctrl: held(VK_CONTROL) });
                    if on.switching && !m.alt && !held(VK_MENU) {
                        // Alt was released where we could not see it.
                        SWITCHING.store(false, Relaxed);
                        if let Some(p) = post.as_ref() {
                            p(Key::SwitchDone);
                        }
                    }
                    let before = m.again;
                    let v = m.step(k.vkCode as u16, down, &on);
                    if m.again != before {
                        pace(m.again);
                    }
                    if let (Some(key), Some(p)) = (v.key, post.as_ref()) {
                        // Before the shell gets to it, so the next key already goes to the switcher.
                        if key == Key::Away {
                            // One key and no more.
                            AWAY.store(false, Relaxed);
                        }
                        if matches!(key, Key::Switch(..)) {
                            SWITCHING.store(true, Relaxed);
                        } else if key == Key::SwitchDone {
                            // Here and not in the shell, which may get to it only after the next Tab.
                            SWITCHING.store(false, Relaxed);
                        }
                        p(key);
                    }
                    v
                });
                if v.mask {
                    mask_key();
                }
                if v.swallow {
                    return LRESULT(1);
                }
            }
        }
        CallNextHookEx(None, code, w, l)
    }
}

/// Install the hook. Does nothing if it is already there.
/// Whether any key is taken for the bar.
pub fn any() -> bool {
    [&WIN, &ALT_TAB, &VOLUME, &CLIPS].iter().any(|k| k.load(Relaxed))
}
pub fn start(post: Post<Key>) {
    if THREAD.load(Relaxed) != 0 {
        return;
    }
    let (tx, rx) = std::sync::mpsc::channel();
    crate::util::thread("keys", move || unsafe {
        let _ = SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_TIME_CRITICAL);
        STATE.set((Machine::default(), Some(post)));
        let mut h = SetWindowsHookExW(WH_KEYBOARD_LL, Some(hook), None, 0);
        // Windows removes a hook without a word when it was too slow once. So put it in place again every now and then.
        let timer = SetTimer(None, 0, 60_000, None);
        THREAD.store(GetCurrentThreadId(), Relaxed);
        let _ = tx.send(());
        let mut m = MSG::default();
        while GetMessageW(&mut m, None, 0, 0).as_bool() {
            if m.message == WM_TIMER && m.wParam.0 != 0 && m.wParam.0 == PACE.get() {
                STATE.with_borrow_mut(|(machine, post)| {
                    let key = machine.tick(&on_now());
                    if let (Some(key), Some(p)) = (key, post.as_ref()) {
                        p(key);
                    }
                    pace(machine.again);
                });
            } else if m.message == WM_TIMER {
                if let Ok(new) = SetWindowsHookExW(WH_KEYBOARD_LL, Some(hook), None, 0) {
                    if let Ok(old) = std::mem::replace(&mut h, Ok(new)) {
                        let _ = UnhookWindowsHookEx(old);
                    }
                }
            }
        }
        let _ = KillTimer(None, timer);
        pace(None);
        if let Ok(h) = h {
            let _ = UnhookWindowsHookEx(h);
        }
        THREAD.store(0, Relaxed);
    });
    let _ = rx.recv_timeout(std::time::Duration::from_secs(2));
}
/// Remove the hook entirely, for example while a game runs.
pub fn stop() {
    let t = THREAD.load(Relaxed);
    if t != 0 {
        unsafe {
            let _ = PostThreadMessageW(t, WM_QUIT, WPARAM(0), LPARAM(0));
        }
        for _ in 0..50 {
            if THREAD.load(Relaxed) == 0 {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
        SWITCHING.store(false, Relaxed);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const ALL: On = On { win: true, alt_tab: true, volume: true, clips: true, switching: false, now: 0, away: false };
    fn run(m: &mut Machine, on: &On, keys: &[(u16, bool)]) -> Vec<Verdict> {
        keys.iter().map(|k| m.step(k.0, k.1, on)).collect()
    }
    const LWIN: u16 = VK_LWIN.0;
    const ALT: u16 = VK_LMENU.0;
    const TAB: u16 = VK_TAB.0;

    #[test]
    fn the_key_that_ends_the_away_screen_reaches_nobody_and_the_next_one_does() {
        const A: u16 = 0x41;
        let away = On { away: true, ..ALL };
        for held in [A, LWIN] {
            let mut m = Machine::default();
            let first = m.step(held, true, &away);
            assert_eq!((first.swallow, first.key, first.mask), (true, Some(Key::Away), false));
            // The flag is gone by now; the repeats and the release of that key are still kept.
            for down in [true, true, false] {
                let v = m.step(held, down, &ALL);
                assert_eq!((v.swallow, v.key, v.mask), (true, None, false), "{held} {down}");
            }
            // Everything after it goes where it always did.
            assert!(!m.step(A, true, &ALL).swallow && !m.step(A, false, &ALL).swallow);
        }
        // A release of a key that was held before the screen came is not taken away.
        let mut m = Machine::default();
        m.step(A, true, &ALL);
        assert!(!m.step(A, false, &away).swallow);
    }
    #[test]
    fn win_alone_opens_start_and_hides_it_from_windows() {
        let v = run(&mut Machine::default(), &ALL, &[(LWIN, true), (LWIN, true), (LWIN, false)]);
        assert_eq!(v[2], Verdict { swallow: false, mask: true, key: Some(Key::Win) });
        assert!(v.iter().all(|v| !v.swallow));
    }
    #[test]
    fn windows_shortcuts_stay_with_windows() {
        // Win+E, Win+Shift+S
        for keys in [&[(LWIN, true), (0x45, true), (0x45, false), (LWIN, false)][..], &[(LWIN, true), (VK_LSHIFT.0, true), (0x53, true), (0x53, false), (VK_LSHIFT.0, false), (LWIN, false)]] {
            assert!(run(&mut Machine::default(), &ALL, keys).iter().all(|v| *v == Verdict::default()));
        }
    }
    #[test]
    fn numbered_apps() {
        let v = run(&mut Machine::default(), &ALL, &[(LWIN, true), (0x33, true), (0x33, true), (0x33, false), (LWIN, false)]);
        assert_eq!(v[1], Verdict { swallow: true, mask: false, key: Some(Key::App(2, false)) });
        assert_eq!(v[2], Verdict { swallow: true, ..Default::default() }, "holding the key does not repeat");
        assert_eq!(v[4], Verdict { swallow: false, mask: true, key: None }, "start must not open afterwards");
    }
    #[test]
    fn what_was_copied() {
        const V: u16 = 0x56;
        let press = [(LWIN, true), (V, true), (V, true), (V, false), (LWIN, false)];
        // With and without the Windows key itself; neither opens the Start menu of Windows afterwards.
        for on in [ALL, On { win: false, ..ALL }] {
            let v = run(&mut Machine::default(), &on, &press);
            assert_eq!(v[1], Verdict { swallow: true, mask: false, key: Some(Key::Clips) });
            assert_eq!((v[2].key, v[2].swallow, v[3].swallow), (None, true, true));
            assert_eq!(v[4], Verdict { swallow: false, mask: true, key: None });
        }
        // Otherwise the list of Windows opens, and Win+Shift+V is somebody else's.
        for (on, keys) in [(On { clips: false, ..ALL }, &press[..]), (ALL, &[(LWIN, true), (VK_LSHIFT.0, true), (V, true), (V, false)])] {
            assert!(run(&mut Machine::default(), &on, keys).iter().all(|v| *v == Verdict::default()));
        }
        // Nothing else is touched when only this is on.
        let v = run(&mut Machine::default(), &On { win: false, ..ALL }, &[(LWIN, true), (0x33, true), (0x33, false), (LWIN, false)]);
        assert!(v.iter().all(|v| *v == Verdict::default()));
    }
    #[test]
    fn alt_tab() {
        let mut m = Machine::default();
        let v = run(&mut m, &ALL, &[(ALT, true), (TAB, true)]);
        assert_eq!(v[1].key, Some(Key::Switch(false, true)));
        let on = On { switching: true, ..ALL };
        let v = run(&mut m, &on, &[(TAB, false), (0x31, true), (ALT, false)]);
        assert_eq!(v[1], Verdict { swallow: true, mask: false, key: Some(Key::SwitchKey(0x31)) });
        assert_eq!(v[2], Verdict { swallow: false, mask: true, key: Some(Key::SwitchDone) });
    }
    #[test]
    fn a_tab_that_is_held_a_little_long_is_one_step() {
        let mut m = Machine::default();
        run(&mut m, &ALL, &[(ALT, true), (TAB, true)]);
        // What the keyboard repeats right after the press.
        let v = m.step(TAB, true, &On { switching: true, ..ALL });
        assert_eq!((v.key, v.swallow), (None, true));
    }
    #[test]
    fn letting_go_of_alt_is_told_even_if_the_shell_just_ended_the_round_before() {
        let mut m = Machine::default();
        run(&mut m, &ALL, &[(ALT, true), (TAB, true)]);
        // The shell, still busy with the last Alt+Tab, has set the flag back.
        let v = run(&mut m, &ALL, &[(TAB, false), (ALT, false)]);
        assert_eq!(v[1].key, Some(Key::SwitchDone));
    }
    #[test]
    fn a_held_tab_steps_at_its_own_pace() {
        for every in [15, 33, 400] {
            let mut m = Machine::default();
            run(&mut m, &ALL, &[(ALT, true), (TAB, true)]);
            let (mut steps, mut key) = (vec![], 250);
            for now in 1..=1200 {
                let on = On { switching: true, now, ..ALL };
                // What the keyboard sends by itself, at its delay and rate, is never a step.
                if now == key {
                    assert_eq!(m.step(TAB, true, &on).key, None, "{every}");
                    key += every;
                }
                if m.tick(&on).is_some() {
                    steps.push(now);
                }
            }
            assert_eq!(steps, [450, 570, 690, 810, 930, 1050, 1170], "repeating every {every} ms");
            assert_eq!(m.step(TAB, false, &On { switching: true, now: 1201, ..ALL }).key, None);
            assert_eq!(m.tick(&On { switching: true, now: 2000, ..ALL }), None);
        }
    }
    #[test]
    fn every_press_is_one_step_and_the_first_of_a_round_says_so() {
        let mut m = Machine::default();
        let on = |now| On { switching: true, now, ..ALL };
        assert_eq!(m.step(ALT, true, &ALL).key, None);
        assert_eq!(m.step(TAB, true, &ALL).key, Some(Key::Switch(false, true)));
        for now in [40, 80] {
            assert_eq!(m.step(TAB, false, &on(now)).key, None);
            assert_eq!(m.step(TAB, true, &on(now + 20)).key, Some(Key::Switch(false, false)));
        }
        assert_eq!(m.step(TAB, false, &on(120)).key, None);
        assert_eq!(m.step(ALT, false, &on(130)).key, Some(Key::SwitchDone));
        // Again and again, with a fast hand.
        for now in [140, 200, 260] {
            m.step(ALT, true, &On { now, ..ALL });
            assert_eq!(m.step(TAB, true, &On { now: now + 10, ..ALL }).key, Some(Key::Switch(false, true)));
            m.step(TAB, false, &on(now + 20));
            assert_eq!(m.step(ALT, false, &on(now + 30)).key, Some(Key::SwitchDone));
        }
        // A release that never came does not swallow the next press.
        m.step(ALT, true, &ALL);
        m.step(TAB, true, &On { now: 1000, ..ALL });
        assert!(m.step(TAB, true, &on(5000)).key.is_some());
    }
    #[test]
    fn a_held_tab_stops_when_the_round_is_over() {
        for over in [On { switching: false, now: 450, ..ALL }, On { switching: true, now: 1500, ..ALL }] {
            let mut m = Machine::default();
            run(&mut m, &ALL, &[(ALT, true), (TAB, true)]);
            assert_eq!(m.tick(&over), None);
            assert_eq!(m.again, None);
        }
    }
    #[test]
    fn the_keyboard_language() {
        const SHIFT: u16 = VK_LSHIFT.0;
        const CTRL: u16 = VK_LCONTROL.0;
        const SPACE: u16 = VK_SPACE.0;
        // Alt+Shift and Ctrl+Shift, whichever is let go first. Windows does the work, so nothing is kept from it.
        for other in [ALT, CTRL] {
            for (a, b) in [(SHIFT, other), (other, SHIFT)] {
                let v = run(&mut Machine::default(), &ALL, &[(other, true), (SHIFT, true), (a, false), (b, false)]);
                assert_eq!((v[2].key, v[3].key), (Some(Key::Language), None));
                assert!(v.iter().all(|v| !v.swallow && !v.mask));
            }
        }
        // Win+Space, and Start stays closed.
        let v = run(&mut Machine::default(), &ALL, &[(LWIN, true), (SPACE, true), (SPACE, false), (LWIN, false)]);
        assert_eq!(v[3], Verdict { swallow: false, mask: false, key: Some(Key::Language) });
        assert!(v.iter().all(|v| !v.swallow));
        // Typing a capital letter is nothing of the kind.
        let v = run(&mut Machine::default(), &ALL, &[(SHIFT, true), (0x41, true), (0x41, false), (SHIFT, false)]);
        assert!(v.iter().all(|v| *v == Verdict::default()));
    }
    #[test]
    fn going_backwards_does_not_change_the_language() {
        const SHIFT: u16 = VK_LSHIFT.0;
        let mut m = Machine::default();
        let v = run(&mut m, &ALL, &[(ALT, true), (SHIFT, true), (TAB, true)]);
        assert_eq!(v[2], Verdict { swallow: true, mask: true, key: Some(Key::Switch(true, true)) });
        let v = run(&mut m, &On { switching: true, ..ALL }, &[(TAB, false), (SHIFT, false), (ALT, false)]);
        assert_eq!((v[1].key, v[2].key), (None, Some(Key::SwitchDone)));
    }
    #[test]
    fn what_stands_for_a_language() {
        assert_eq!((letters(0x0409), letters(0x0809), letters(0x0401), letters(0x0c01), letters(0x0415)), ("EN".into(), "EN".into(), "ع".into(), "ع".into(), "PL".into()));
        assert!(!language_name(0x0409).is_empty() && !language_name(0x0c01).contains('\0'));
    }
    #[test]
    fn releases_follow_their_presses() {
        const CTRL: u16 = VK_LCONTROL.0;
        const W: u16 = 0x57;
        let mut m = Machine::default();
        // AltGr is Ctrl and Alt together; W was held before.
        run(&mut m, &ALL, &[(W, true), (CTRL, true), (VK_RMENU.0, true), (TAB, true)]);
        let on = On { switching: true, ..ALL };
        let v = run(&mut m, &on, &[(W, true), (W, false), (CTRL, false), (TAB, false), (0x31, true), (VK_RMENU.0, false)]);
        assert!(v[0].swallow, "repeats belong to the switcher");
        assert!(!v[1].swallow && !v[2].swallow, "Windows saw these go down");
        assert!(v[3].swallow, "and this one it did not");
        assert!(run(&mut m, &ALL, &[(0x31, false)])[0].swallow, "even when the switcher is gone");
        // Win+3, and Win is let go first: what repeats now is typed.
        let v = run(&mut m, &ALL, &[(LWIN, true), (0x33, true), (LWIN, false), (0x33, true), (0x33, false)]);
        assert!(v[1].swallow && !v[3].swallow && !v[4].swallow);
    }
    #[test]
    fn a_release_that_never_came() {
        let mut m = Machine::default();
        // Win+L; Win is let go on the lock screen.
        run(&mut m, &ALL, &[(LWIN, true), (0x4C, true)]);
        m.agree(0x41, Held { win: false, alt: false, shift: false, ctrl: false });
        assert_eq!(m.step(0x41, true, &ALL), Verdict::default(), "just the letter a");
    }
    #[test]
    fn everything_off_changes_nothing() {
        let off = On { win: false, alt_tab: false, volume: false, clips: false, switching: false, now: 0, away: false };
        let v = run(&mut Machine::default(), &off, &[(LWIN, true), (0x31, true), (0x56, true), (LWIN, false), (ALT, true), (TAB, true), (ALT, false), (VK_VOLUME_UP.0, true)]);
        assert!(v.iter().all(|v| *v == Verdict::default()));
    }
}
