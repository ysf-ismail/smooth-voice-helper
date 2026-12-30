//! Does one action on one window. First the way that a screen reader has: it needs no mouse, no keyboard and no window in front.
//! Only where there is none, or where it did nothing the last time, a real click or real keys, and those only while that very
//! window is in front and he has left the mouse and the keys alone for a moment.
//!
//! Nothing here decides whether something may be done. That was `core::pilot::go`, with a look of a moment ago.
use super::see::{belonging, copied_now, value, Eyes, Seen};
use super::{still_on, watch};
use crate::util::{cursor, hwnd};
use crate::{clipboard, keys, wins};
use smooth_core::pilot::acts::To;
use smooth_core::pilot::{breaks, commits, in_excel, only_keys, row_name, starts_new, Do, Does, Key, Kind, Thing};
use std::cell::Cell;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::SeqCst};
use std::sync::OnceLock;
use std::time::Duration;
use windows::core::{Interface, BSTR, HSTRING};
use windows::Win32::Foundation::{HANDLE, POINT, WAIT_OBJECT_0};
use windows::Win32::System::SystemInformation::GetTickCount;
use windows::Win32::System::Threading::{CreateEventW, ResetEvent, SetEvent, WaitForSingleObject};
use windows::Win32::UI::Accessibility::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Did {
    /// It was given to the window. What came of it is seen in the next look.
    Done,
    /// It cannot be done there. Why, for the helper.
    Not(&'static str),
    /// It needs real keys or a real click, and he is using them himself, or has another window in front.
    Yours,
    Stopped,
}

/// So long he must have touched nothing.
const HANDS_OFF: u32 = 1200;
const AT_ONCE: usize = 6;
/// So long the arrow stands there before it is looked at once more, in milliseconds.
const SETTLES: u64 = 150;
static OURS: AtomicU32 = AtomicU32::new(0);
static HIS: AtomicU32 = AtomicU32::new(0);

fn tick() -> u32 {
    unsafe { GetTickCount() }
}
/// Milliseconds since he pressed a key or moved the mouse. What was sent from here does not count.
fn hands_off() -> u32 {
    let mut i = LASTINPUTINFO { cbSize: size_of::<LASTINPUTINFO>() as u32, dwTime: 0 };
    let _ = unsafe { GetLastInputInfo(&mut i) };
    let ours = OURS.load(SeqCst);
    // Newer than the last of ours, by more than Windows may be late.
    if ours == 0 || i.dwTime.wrapping_sub(ours) as i32 > 40 {
        HIS.store(i.dwTime, SeqCst);
    }
    tick().wrapping_sub(HIS.load(SeqCst))
}
fn sent() {
    OURS.store(tick(), SeqCst);
}
static HOLDS: AtomicU32 = AtomicU32::new(0);
/// The arrow is on its way for the helper.
struct Holds;
impl Holds {
    fn new() -> Holds {
        HOLDS.fetch_add(1, SeqCst);
        Holds
    }
}
impl Drop for Holds {
    fn drop(&mut self) {
        sent();
        HOLDS.fetch_sub(1, SeqCst);
    }
}
/// Whether the mouse and the keys are, or were a moment ago, moved from here.
pub(super) fn ours() -> bool {
    let last = OURS.load(SeqCst);
    HOLDS.load(SeqCst) > 0 || last != 0 && tick().wrapping_sub(last) < 150
}
fn rest(ms: u64) {
    std::thread::sleep(Duration::from_millis(ms));
}
/// The only way to a real click, and to the wheel.
fn give(what: &[(MOUSE_EVENT_FLAGS, i32)]) {
    let all: Vec<INPUT> = what.iter().map(|(f, by)| INPUT { r#type: INPUT_MOUSE, Anonymous: INPUT_0 { mi: MOUSEINPUT { dwFlags: *f, mouseData: *by as u32, dwExtraInfo: keys::OURS, ..Default::default() } } }).collect();
    unsafe { SendInput(&all, size_of::<INPUT>() as i32) };
    sent();
}
fn arrow(to: (i32, i32)) {
    let _ = unsafe { SetCursorPos(to.0, to.1) };
    sent();
}

static HELD: AtomicBool = AtomicBool::new(false);
/// The left button while something is drawn. When this goes, whatever the reason, the button is up.
struct Pressed<'a, F: Fn(bool)>(&'a AtomicBool, F);
impl<'a, F: Fn(bool)> Pressed<'a, F> {
    fn new(held: &'a AtomicBool, give: F) -> Self {
        let p = Pressed(held, give);
        held.store(true, SeqCst);
        (p.1)(true);
        // A stop between the two has let go of a button that was not down yet. So it is let go of once more at the end.
        held.store(true, SeqCst);
        p
    }
}
impl<F: Fn(bool)> Drop for Pressed<'_, F> {
    fn drop(&mut self) {
        let_go(self.0, &self.1);
    }
}
fn let_go(held: &AtomicBool, give: impl Fn(bool)) {
    if held.swap(false, SeqCst) {
        give(false);
    }
}
fn left(down: bool) {
    static MARK: OnceLock<isize> = OnceLock::new();
    let mark = HANDLE(*MARK.get_or_init(|| mark_of(std::process::id())) as _);
    if down {
        let _ = unsafe { SetEvent(mark) };
        give(&[(MOUSEEVENTF_LEFTDOWN, 0)]);
        let _ = unsafe { SetEvent(mark) };
    } else {
        give(&[(MOUSEEVENTF_LEFTUP, 0)]);
        let _ = unsafe { ResetEvent(mark) };
    }
}
/// The button is let go of at once, from any thread, if it is held from here. Waits for nobody.
pub(super) fn release() {
    let_go(&HELD, left);
}
/// What says that this process holds the button. Whoever has it open still knows it when that process is gone.
pub fn mark_of(pid: u32) -> isize {
    unsafe { CreateEventW(None, true, false, &HSTRING::from(format!("Local\\SmoothButton-{pid}"))) }.map_or(0, |h| h.0 as isize)
}
/// For the guard, once that process has ended in whatever way: a button that it held is let go of.
pub fn release_after(mark: isize) {
    if mark != 0 && unsafe { WaitForSingleObject(HANDLE(mark as _), 0) } == WAIT_OBJECT_0 {
        give(&[(MOUSEEVENTF_LEFTUP, 0)]);
        let _ = unsafe { ResetEvent(HANDLE(mark as _)) };
    }
}
/// The places from here to there, the last of them exactly there. A program that draws has to see the arrow on its way.
fn way(from: (i32, i32), to: (i32, i32)) -> Vec<(i32, i32)> {
    let (dx, dy) = (f64::from(to.0 - from.0), f64::from(to.1 - from.1));
    let n = (dx.hypot(dy) / 12.0).ceil().clamp(8.0, 80.0) as i32;
    (1..=n).map(|i| if i == n { to } else { (from.0 + (dx * f64::from(i) / f64::from(n)).round() as i32, from.1 + (dy * f64::from(i) / f64::from(n)).round() as i32) }).collect()
}
/// The button goes down, the arrow goes this way, and the button comes up. `not` is asked at every place, and with an answer it ends
/// there. However it ends, what `press` gave is dropped, and that lets go of the button.
fn drawn<P>(way: &[(i32, i32)], press: impl FnOnce() -> P, mut go: impl FnMut((i32, i32)), mut not: impl FnMut((i32, i32)) -> Option<Did>) -> Did {
    let _pressed = press();
    for p in way {
        go(*p);
        if let Some(why) = not(*p) {
            return why;
        }
    }
    Did::Done
}

/// A place on the screen, and what is there by `Look::beneath`. `on`: what it has to be a part of, if that is known.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Aim {
    pub at: (i32, i32),
    pub of: Vec<Vec<i32>>,
    pub on: Vec<i32>,
}
pub const ELSE: &str = "not done: something else lies at that place";

pub struct Hand<'a> {
    pub eyes: &'a Eyes,
    /// The order this belongs to. A newer one, or a stop, and nothing more is done.
    pub me: u32,
    /// The way without the mouse did nothing the last time.
    pub real: bool,
    /// Never a real key or click, whatever happens.
    pub gentle: bool,
}

impl Hand<'_> {
    /// `aims`: for places in a picture, where they are on the screen and which things they were judged as.
    pub fn act(&self, d: &Do, s: &Seen, t: Option<&Thing>, aims: &[Aim]) -> Did {
        if !still_on(self.me) {
            return Did::Stopped;
        }
        let e = t.and_then(|t| s.element(t));
        match (d, t, e) {
            (Do::Wait(n), ..) => {
                for _ in 0..u32::from(*n) * 10 {
                    if !still_on(self.me) {
                        return Did::Stopped;
                    }
                    rest(100);
                }
                Did::Done
            }
            (Do::Key(k), ..) => self.key(*k, s),
            (Do::Folder(n), ..) => make_folder(&s.look.folder, n),
            (Do::Point { .. }, ..) => match aims {
                [a] => self.click(s, a.at, false, 1, Some(a)),
                _ => Did::Not("there is no picture"),
            },
            (Do::Drag { .. }, ..) => match aims {
                [a, b] => self.drag(s, a, b),
                _ => Did::Not("there is no picture"),
            },
            (Do::Press(_), Some(t), Some(e)) => self.press(s, t, e),
            (Do::Double(_), Some(t), Some(e)) => {
                if !self.real && t.kind == Kind::ListItem && invoke(e) { Did::Done } else { self.at(s, e, false, 2) }
            }
            (Do::Right(_), Some(_), Some(e)) => {
                let menu = !self.real && e.cast::<IUIAutomationElement3>().and_then(|e| unsafe { e.ShowContextMenu() }).is_ok();
                if menu { Did::Done } else { self.at(s, e, true, 1) }
            }
            (Do::Check { on, .. }, Some(t), Some(e)) => {
                if t.on == Some(*on) {
                    return Did::Not("it is like that already");
                }
                self.press(s, t, e)
            }
            (Do::Type { text, add, .. }, Some(t), Some(e)) => self.write(s, t, e, text, *add),
            (Do::Choose { item: None, .. }, Some(t), Some(e)) => self.press(s, t, e),
            (Do::Choose { item: Some(i), .. }, Some(t), Some(e)) => self.choose(s, t, e, i),
            (Do::Scroll { to, .. }, Some(_), Some(e)) => self.scroll(s, e, *to),
            _ => Did::Not("it is not there any more"),
        }
    }

    fn press(&self, s: &Seen, t: &Thing, e: &IUIAutomationElement) -> Did {
        unsafe {
            // Chosen alone it would not open, and it has nothing else that it could do.
            if starts_new(&s.look, t) && invoke(e) {
                return Did::Done;
            }
            // It was judged as something that only chooses or only opens, so it is done in that way or not at all.
            match t.does {
                Does::Selects => return if e.GetCurrentPatternAs::<IUIAutomationSelectionItemPattern>(UIA_SelectionItemPatternId).and_then(|p| p.Select()).is_ok() { Did::Done } else { Did::Not("it could not be chosen") },
                Does::Opens => {
                    let p = e.GetCurrentPatternAs::<IUIAutomationExpandCollapsePattern>(UIA_ExpandCollapsePatternId);
                    let ok = p.and_then(|p| if p.CurrentExpandCollapseState()? == ExpandCollapseState_Expanded { p.Collapse() } else { p.Expand() }).is_ok();
                    return if ok { Did::Done } else { Did::Not("it could not be opened") };
                }
                Does::Unknown => {}
            }
            if t.kind.takes_text() {
                return if e.SetFocus().is_ok() { Did::Done } else { self.at(s, e, false, 1) };
            }
            if !self.real {
                if t.on.is_some() && e.GetCurrentPatternAs::<IUIAutomationTogglePattern>(UIA_TogglePatternId).and_then(|p| p.Toggle()).is_ok() {
                    return Did::Done;
                }
                if invoke(e) {
                    return Did::Done;
                }
            }
        }
        self.at(s, e, false, 1)
    }

    fn write(&self, s: &Seen, t: &Thing, e: &IUIAutomationElement, text: &str, add: bool) -> Did {
        // Asked again, now: a field can become one for a password at any moment.
        if unsafe { e.CurrentIsPassword() }.map_or(true, |p| p.as_bool()) {
            return Did::Not("it is a field for a password");
        }
        // A break in a field with one line is Enter, and that one has a name of its own.
        if text.chars().any(|c| breaks(c) && !(c == '\n' && t.lines)) {
            return Did::Not("line breaks cannot be typed there");
        }
        if in_excel(&s.look, t) {
            return super::excel::write(s.window, &s.look.book, t, text, add);
        }
        // Only what is ended with Enter is taken there, and that is a real key: without it nothing is begun.
        let (ends, keys_only) = (commits(&s.look, t), only_keys(&s.look, t));
        if let Some(why) = ends.then(|| self.may(s)).flatten() {
            return why;
        }
        if keys_only && t.kind == Kind::Cell {
            return self.into_cell(s, t, e, text, add);
        }
        if !self.real && !keys_only {
            let whole = match set_to(t, text, add, || value(e)) {
                Ok(w) => w,
                Err(why) => return Did::Not(why),
            };
            let field = unsafe { e.GetCurrentPatternAs::<IUIAutomationValuePattern>(UIA_ValuePatternId) };
            if let (Ok(p), Some(whole)) = (field, whole) {
                let open = unsafe { p.CurrentIsReadOnly() }.is_ok_and(|r| !r.as_bool());
                // Some take it and forget it.
                let same = |v: String| v.replace("\r\n", "\n").replace('\r', "\n").trim_end_matches('\n') == whole.trim_end_matches('\n');
                if open && unsafe { p.SetValue(&BSTR::from(whole.as_str())) }.is_ok() && value(e).is_some_and(same) {
                    return if ends { self.enters(s, || self.has_keys(e)) } else { Did::Done };
                }
            }
        }
        // Keys would mark and rename whatever is chosen in the list.
        if row_name(&s.look, t) {
            return Did::Not("it cannot be renamed there: choose it, and press f2");
        }
        if let Some(why) = self.may(s) {
            return why;
        }
        let _ = unsafe { e.SetFocus() };
        rest(80);
        if !self.has_keys(e) {
            return Did::Not("it does not take the keyboard");
        }
        // Everything is marked and written over, or the end is gone to.
        self.chord(&[VK_CONTROL], if add { VK_END } else { VK_A });
        rest(40);
        match self.types(s, text, || self.has_keys(e)) {
            Did::Done if ends => self.enters(s, || self.has_keys(e)),
            did => did,
        }
    }
    fn has_keys(&self, e: &IUIAutomationElement) -> bool {
        unsafe { self.eyes.ui.GetFocusedElement().and_then(|f| self.eyes.ui.CompareElements(&f, e)) }.is_ok_and(|b| b.as_bool())
    }
    /// The Enter that a text needs behind it to be taken. It was judged together with the text.
    fn enters(&self, s: &Seen, mine: impl Fn() -> bool) -> Did {
        if let Some(why) = self.may(s) {
            return part(why);
        }
        if !mine() {
            return Did::Not(PART);
        }
        self.chord(&[], VK_RETURN);
        rest(60);
        Did::Done
    }
    /// A table says of its cells that they take a text, and forgets it. So the cell is chosen, the text is typed, and Enter ends it.
    /// What was there goes with the first letter, so nothing is marked before. While it is written the keyboard is in a field over
    /// the cell, which was not there before.
    fn into_cell(&self, s: &Seen, t: &Thing, e: &IUIAutomationElement, text: &str, add: bool) -> Did {
        let _ = unsafe { e.GetCurrentPatternAs::<IUIAutomationSelectionItemPattern>(UIA_SelectionItemPatternId).and_then(|p| p.Select()) };
        let _ = unsafe { e.SetFocus() };
        // It takes a moment, both to get there and to open the field.
        let here = |writes: bool| (0..10).any(|n| {
            if n > 0 {
                rest(50);
            }
            self.has_keys(e) || self.focus(s).is_some_and(|f| of_cell(&f, t, writes))
        });
        if !here(false) {
            return Did::Not("the cell does not take the keyboard");
        }
        let how = begins_cell(text, add);
        for (n, k) in how.iter().enumerate() {
            if let Some(why) = self.may(s) {
                return if n == 0 { why } else { part(why) };
            }
            if !here(false) {
                return Did::Not("the keyboard went somewhere else");
            }
            self.chord(&[], *k);
            rest(120);
        }
        if text.is_empty() {
            return Did::Done;
        }
        // A cell that is left half written keeps the keyboard. What stood in it comes back with Escape, only while it is free to be sent
        // and the keyboard is still in this window.
        let back = |did: Did| {
            if matches!(did, Did::Not(_)) && self.may(s).is_none() && self.focus(s).is_some_and(|f| f.inside && !f.secret) {
                self.chord(&[], VK_ESCAPE);
                return Did::Not("the text could not be ended there, so the cell is as it was");
            }
            did
        };
        match self.types(s, text, || here(true)) {
            Did::Done => {}
            did => return back(did),
        }
        if let Some(why) = self.may(s) {
            return part(why);
        }
        if !here(true) {
            return back(Did::Not(PART));
        }
        // Where the table has put a proposal behind it, that goes. Else there is nothing behind it.
        self.chord(&[], VK_DELETE);
        rest(40);
        back(self.enters(s, || here(true)))
    }
    /// What has the keyboard now, and whether it belongs to this very window.
    fn focus(&self, s: &Seen) -> Option<Focus> {
        unsafe {
            let f = self.eyes.ui.GetFocusedElement().ok()?;
            let pid = f.CurrentProcessId().ok()? as u32;
            let walker = self.eyes.ui.RawViewWalker().ok()?;
            let (mut at, mut top) = (f.clone(), 0);
            for _ in 0..40 {
                let h = at.CurrentNativeWindowHandle().unwrap_or_default();
                if !h.is_invalid() {
                    top = crate::util::id(GetAncestor(h, GA_ROOT));
                    break;
                }
                at = walker.GetParentElement(&at).ok()?;
            }
            let id = super::see::runtime_id(&f);
            Some(Focus {
                kind: f.CurrentControlType().ok()?,
                name: f.CurrentName().map(|n| n.to_string()).unwrap_or_default(),
                inside: top == s.window && pid == wins::pid(hwnd(s.window)),
                secret: f.CurrentIsPassword().map_or(true, |p| p.as_bool()),
                known: s.look.things.iter().find(|t| t.id == id).map(|t| t.name.clone()),
            })
        }
    }
    /// Letter by letter. `mine`: whether it is still that field that gets them.
    fn types(&self, s: &Seen, text: &str, mine: impl Fn() -> bool) -> Did {
        let all: Vec<char> = text.chars().collect();
        for (n, some) in all.chunks(AT_ONCE).enumerate() {
            if !still_on(self.me) {
                return Did::Stopped;
            }
            if let Some(why) = self.may(s) {
                return if n == 0 { why } else { part(why) };
            }
            if !mine() {
                return Did::Not(PART);
            }
            for piece in some.split_inclusive(|c| *c == '\n') {
                let line: String = piece.iter().filter(|c| **c != '\n').collect();
                keys::write(&line);
                if piece.last() == Some(&'\n') {
                    self.chord(&[], VK_RETURN);
                }
            }
            sent();
            rest(20);
        }
        Did::Done
    }

    fn choose(&self, s: &Seen, t: &Thing, e: &IUIAutomationElement, item: &str) -> Did {
        let expand = unsafe { e.GetCurrentPatternAs::<IUIAutomationExpandCollapsePattern>(UIA_ExpandCollapsePatternId) };
        if t.does == Does::Opens {
            if let Ok(p) = &expand {
                let _ = unsafe { p.Expand() };
                rest(250);
            }
        }
        let same = |n: &str| n.trim().to_lowercase() == item.trim().to_lowercase();
        let mut found = vec![];
        // In itself, and in the list that has opened, which may be a window of its own.
        let roots = belonging(s.window).into_iter().filter_map(|w| unsafe { self.eyes.ui.ElementFromHandle(hwnd(w)) }.ok());
        for r in std::iter::once(e.clone()).chain(roots) {
            unsafe {
                let name = self.eyes.ui.CreatePropertyConditionEx(UIA_NamePropertyId, &BSTR::from(item.trim()).into(), PropertyConditionFlags_IgnoreCase);
                let Ok(all) = name.and_then(|n| r.FindAll(TreeScope_Descendants, &n)) else { continue };
                for i in 0..all.Length().unwrap_or(0) {
                    let Ok(x) = all.GetElement(i) else { continue };
                    let entry = x.CurrentControlType().is_ok_and(|k| [UIA_ListItemControlTypeId, UIA_TreeItemControlTypeId, UIA_DataItemControlTypeId].contains(&k));
                    if entry && x.CurrentName().is_ok_and(|n| same(&n.to_string())) && !found.iter().any(|f| self.eyes.ui.CompareElements(f, &x).is_ok_and(|b| b.as_bool())) {
                        found.push(x);
                    }
                }
            }
            if !found.is_empty() {
                break;
            }
        }
        let [x] = found.as_slice() else {
            if let Ok(p) = &expand {
                let _ = unsafe { p.Collapse() };
            }
            return Did::Not(if found.is_empty() { "there is no entry with this name" } else { "several entries have this name" });
        };
        if !still_on(self.me) {
            return Did::Stopped;
        }
        let ok = unsafe { x.GetCurrentPatternAs::<IUIAutomationSelectionItemPattern>(UIA_SelectionItemPatternId).and_then(|p| p.Select()) }.is_ok();
        if let Ok(p) = &expand {
            let _ = unsafe { p.Collapse() };
        }
        if ok { Did::Done } else { Did::Not("it could not be chosen") }
    }

    fn scroll(&self, s: &Seen, e: &IUIAutomationElement, to: To) -> Did {
        unsafe {
            // It, or the nearest thing around it that scrolls.
            let walker = self.eyes.ui.ControlViewWalker();
            let mut at = Some(e.clone());
            for _ in 0..25 {
                let Some(x) = at else { break };
                if let Ok(p) = x.GetCurrentPatternAs::<IUIAutomationScrollPattern>(UIA_ScrollPatternId) {
                    let (h, v) = (p.CurrentHorizontallyScrollable().is_ok_and(|b| b.as_bool()), p.CurrentVerticallyScrollable().is_ok_and(|b| b.as_bool()));
                    let none = ScrollAmount_NoAmount;
                    let how = match to {
                        To::Up if v => Some((none, ScrollAmount_LargeDecrement)),
                        To::Down if v => Some((none, ScrollAmount_LargeIncrement)),
                        To::Left if h => Some((ScrollAmount_LargeDecrement, none)),
                        To::Right if h => Some((ScrollAmount_LargeIncrement, none)),
                        _ => None,
                    };
                    if let Some((h, v)) = how {
                        return if p.Scroll(h, v).is_ok() { Did::Done } else { Did::Not("it goes no further") };
                    }
                }
                at = walker.as_ref().ok().and_then(|w| w.GetParentElement(&x).ok());
            }
        }
        let Some(p) = middle(e) else { return Did::Not("it cannot be scrolled") };
        let (flag, by) = match to {
            To::Up => (MOUSEEVENTF_WHEEL, 480),
            To::Down => (MOUSEEVENTF_WHEEL, -480),
            To::Left => (MOUSEEVENTF_HWHEEL, -480),
            To::Right => (MOUSEEVENTF_HWHEEL, 480),
        };
        self.mouse(s, p, &[(flag, by)], None)
    }

    fn key(&self, k: Key, s: &Seen) -> Did {
        if let Some(why) = self.may(s) {
            return why;
        }
        // What has the keyboard has to be what it was when this was judged.
        let now = unsafe { self.eyes.ui.GetFocusedElement() }.ok();
        let was = s.look.focus().and_then(|t| s.element(t));
        let same = match (was, now) {
            (Some(a), Some(b)) => unsafe { self.eyes.ui.CompareElements(a, &b) }.is_ok_and(|b| b.as_bool()),
            (None, _) => true,
            (Some(_), None) => false,
        };
        if !same {
            return Did::Not("the keyboard went somewhere else");
        }
        let (with, v) = virtual_key(k);
        let before = clipboard::turn();
        self.chord(with, v);
        if matches!(k, Key::Ctrl('c' | 'x')) {
            rest(200);
            for _ in 0..4 {
                if clipboard::turn() == before {
                    rest(100);
                }
            }
            copied_now(before, s.window);
        }
        Did::Done
    }

    // Real keys and a real mouse. Everything goes through these three.

    /// `None`: now. Asked right before each of them.
    fn may(&self, s: &Seen) -> Option<Did> {
        if !still_on(self.me) {
            return Some(Did::Stopped);
        }
        (self.gentle || !free(s)).then_some(Did::Yours)
    }
    fn chord(&self, with: &[VIRTUAL_KEY], v: VIRTUAL_KEY) {
        keys::chord(with, v);
        sent();
    }
    fn at(&self, s: &Seen, e: &IUIAutomationElement, right: bool, times: u32) -> Did {
        match middle(e) {
            Some(p) => self.click(s, p, right, times, None),
            None => Did::Not("it cannot be seen"),
        }
    }
    /// Whether something else lies over that place.
    fn under(&self, s: &Seen, p: (i32, i32)) -> Option<Did> {
        let w = unsafe { GetAncestor(WindowFromPoint(POINT { x: p.0, y: p.1 }), GA_ROOT) };
        let w = crate::util::id(w);
        if s.look.is_unread(p) {
            return Some(Did::Not("that part of the page is not read, so nothing is done there"));
        }
        (w != s.window && !s.roots.contains(&w)).then_some(Did::Not("something else lies over it"))
    }
    /// `of`: only if it is what was judged that gets it.
    fn click(&self, s: &Seen, p: (i32, i32), right: bool, times: u32, of: Option<&Aim>) -> Did {
        let (down, up) = if right { (MOUSEEVENTF_RIGHTDOWN, MOUSEEVENTF_RIGHTUP) } else { (MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP) };
        let all: Vec<_> = (0..times).flat_map(|_| [(down, 0), (up, 0)]).collect();
        self.mouse(s, p, &all, of)
    }
    /// Go there, do it, and put the arrow back where he had it.
    fn mouse(&self, s: &Seen, p: (i32, i32), what: &[(MOUSE_EVENT_FLAGS, i32)], of: Option<&Aim>) -> Did {
        let not = || self.not_there(s, p, of);
        let _held = Holds::new();
        let was = cursor();
        there(
            not,
            || arrow(p),
            // What only comes when the arrow is over it is there by now.
            || rest(SETTLES),
            // He has taken it somewhere else himself.
            || not().or_else(|| (cursor() != p).then_some(Did::Yours)),
            || {
                give(what);
                rest(60);
            },
            || {
                if cursor() == p {
                    arrow(was)
                }
            },
        )
    }
    /// Why nothing is done at this place now.
    fn not_there(&self, s: &Seen, p: (i32, i32), of: Option<&Aim>) -> Option<Did> {
        // Which one it is takes a moment to find out, so the rest is asked after it.
        match of {
            Some(a) if !s.meant(self.eyes, p, &a.of, &a.on) => Some(Did::Not(ELSE)),
            _ => self.may(s).or_else(|| self.under(s, p)),
        }
    }
    /// From one place to another with the button held. Both are asked about as for a click, and then at every step whether it may go on.
    fn drag(&self, s: &Seen, a: &Aim, b: &Aim) -> Did {
        let not = || self.not_there(s, b.at, Some(b)).or_else(|| self.not_there(s, a.at, Some(a)));
        let _held = Holds::new();
        let (was, at, end, keys) = (cursor(), Cell::new(a.at), Cell::new(Did::Done), watch::keys());
        let press = || {
            let p = Pressed::new(&HELD, left);
            rest(40);
            p
        };
        let go = |p: (i32, i32)| {
            // A stop has let go of the button already. The arrow stays where it is.
            if !still_on(self.me) {
                return;
            }
            arrow(p);
            at.set(p);
            // Some programs hear only of what comes from a mouse.
            give(&[(MOUSEEVENTF_MOVE, 0)]);
            rest(if p == b.at { 80 } else { 12 });
        };
        let his = || cursor() != at.get() || watch::keys() != keys;
        let did = there(
            not,
            || arrow(a.at),
            || rest(SETTLES),
            || not().or_else(|| his().then_some(Did::Yours)),
            || end.set(drawn(&way(a.at, b.at), press, go, |p| self.may(s).or_else(|| his().then_some(Did::Yours)).or_else(|| self.under(s, p)))),
            || {
                if cursor() == at.get() {
                    arrow(was)
                }
            },
        );
        match (did, end.get()) {
            // It is not begun anew over the part that is there, and he is waited for.
            (Did::Done, Did::Yours) => {
                watch::took();
                Did::Not("he used the mouse or the keys, and only a part was drawn")
            }
            (Did::Done, end) => {
                rest(200);
                end
            }
            (why, _) => why,
        }
    }
}
/// The folder that is open, and a new one in it. Nothing that is there already is touched.
fn make_folder(open: &str, name: &str) -> Did {
    match std::fs::create_dir(std::path::Path::new(open.trim()).join(name)) {
        Ok(()) => Did::Done,
        Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => Did::Not("not done: something of that name is there already"),
        Err(_) => Did::Not("not done: Windows does not let a folder be made there"),
    }
}
/// Whether real keys and clicks would get there now, and he uses none himself.
pub fn free(s: &Seen) -> bool {
    let front = wins::foreground();
    let ours = front == s.window || s.roots.contains(&front) || wins::root_owner(front) == wins::root_owner(s.window) && front != 0;
    ours && hands_off() >= HANDS_OFF && !keys::busy()
}
/// The arrow goes there first, and everything is asked once more with it there: right before the click, with nothing in between.
fn there(before: impl FnOnce() -> Option<Did>, go: impl FnOnce(), settle: impl FnOnce(), again: impl FnOnce() -> Option<Did>, click: impl FnOnce(), back: impl FnOnce()) -> Did {
    if let Some(why) = before() {
        return why;
    }
    go();
    settle();
    let why = again();
    if why.is_none() {
        click();
    }
    back();
    why.unwrap_or(Did::Done)
}

const PART: &str = "the keyboard went somewhere else, and only a part was written";
/// He uses the mouse or the keys when some of it is written already. It is not begun anew behind that: what is there is looked at first.
fn part(why: Did) -> Did {
    if why == Did::Yours { Did::Not("he used the mouse or the keys, and only a part was written") } else { why }
}
/// What has the keyboard.
struct Focus {
    kind: UIA_CONTROLTYPE_ID,
    name: String,
    /// It is in the window that is worked in, and of the same program.
    inside: bool,
    secret: bool,
    /// The name of the thing of the last look that it is, if it was there.
    known: Option<String>,
}
/// Whether this is the cell, or the field in which it is written: one that has only just come, or the line for formulas. Never another
/// field of the window, and never something outside of it.
fn of_cell(f: &Focus, t: &Thing, writes: bool) -> bool {
    let cell = f.kind == UIA_DataItemControlTypeId && !t.name.trim().is_empty() && f.name == t.name;
    let field = [UIA_EditControlTypeId, UIA_DocumentControlTypeId].contains(&f.kind) && f.known.as_ref().is_none_or(|n| ["formula bar", "شريط الصيغة"].contains(&n.trim().to_lowercase().as_str()));
    f.inside && !f.secret && (cell || writes && field)
}
/// The keys before the text. Behind what is there: the cell is opened. A stroke at the beginning would go to the menus of the table, so
/// there the cell is emptied and opened first.
fn begins_cell(text: &str, add: bool) -> &'static [VIRTUAL_KEY] {
    match text.chars().next() {
        None if !add => &[VK_DELETE],
        None => &[],
        _ if add => &[VK_F2],
        Some('/' | '\\') => &[VK_DELETE, VK_F2],
        _ => &[],
    }
}
/// What the field is set to as a whole. `None`: it cannot be, since not all is known that stands in it, and what is not known
/// would be gone. Then it is written behind it with keys.
fn set_to(t: &Thing, text: &str, add: bool, now: impl FnOnce() -> Option<String>) -> Result<Option<String>, &'static str> {
    if !add {
        return Ok(Some(text.into()));
    }
    if t.more {
        return Ok(None);
    }
    let plain = |v: &str| v.replace("\r\n", "\n").replace('\r', "\n");
    match now() {
        None => Ok(None),
        Some(n) if plain(&n).trim_end_matches('\n') == plain(&t.value).trim_end_matches('\n') => Ok(Some(format!("{}{text}", t.value))),
        Some(_) => Err("what stands there has changed"),
    }
}
/// A program that opens a dialog answers this only when the dialog is closed again, and then it has worked all the same.
fn invoke(e: &IUIAutomationElement) -> bool {
    match unsafe { e.GetCurrentPatternAs::<IUIAutomationInvokePattern>(UIA_InvokePatternId) } {
        Ok(p) => unsafe { p.Invoke() }.map_or_else(|e| e.code().0 as u32 == UIA_E_TIMEOUT, |()| true),
        Err(_) => false,
    }
}
fn middle(e: &IUIAutomationElement) -> Option<(i32, i32)> {
    let mut p = POINT::default();
    if unsafe { e.GetClickablePoint(&mut p) }.is_ok_and(|b| b.as_bool()) {
        return Some((p.x, p.y));
    }
    let r = unsafe { e.CurrentBoundingRectangle() }.ok()?;
    (r.right > r.left && r.bottom > r.top).then_some(((r.left + r.right) / 2, (r.top + r.bottom) / 2))
}
/// The Windows key is not among them, and neither is what closes programs or takes pictures.
fn virtual_key(k: Key) -> (&'static [VIRTUAL_KEY], VIRTUAL_KEY) {
    let of = |c: char| VIRTUAL_KEY(c.to_ascii_uppercase() as u16);
    match k {
        Key::Ctrl(c) => (&[VK_CONTROL], of(c)),
        Key::CtrlShift(c) => (&[VK_CONTROL, VK_SHIFT], of(c)),
        Key::Alt(c) => (&[VK_MENU], of(c)),
        Key::F(n) => (&[], VIRTUAL_KEY(VK_F1.0 + u16::from(n) - 1)),
        Key::Enter => (&[], VK_RETURN),
        Key::Tab => (&[], VK_TAB),
        Key::BackTab => (&[VK_SHIFT], VK_TAB),
        Key::Escape => (&[], VK_ESCAPE),
        Key::Arrow(To::Up) => (&[], VK_UP),
        Key::Arrow(To::Down) => (&[], VK_DOWN),
        Key::Arrow(To::Left) => (&[], VK_LEFT),
        Key::Arrow(To::Right) => (&[], VK_RIGHT),
        Key::Home => (&[], VK_HOME),
        Key::End => (&[], VK_END),
        Key::PageUp => (&[], VK_PRIOR),
        Key::PageDown => (&[], VK_NEXT),
        Key::Delete => (&[], VK_DELETE),
        Key::Backspace => (&[], VK_BACK),
        Key::Space => (&[], VK_SPACE),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_click_is_asked_about_again_with_the_arrow_there() {
        use std::cell::RefCell;
        let run = |first: Option<Did>, second: Option<Did>| {
            let log = RefCell::new(vec![]);
            let note = |w: &'static str| log.borrow_mut().push(w);
            let look = |w: &'static str, d: Option<Did>| {
                note(w);
                d
            };
            let did = there(|| look("asked", first), || note("goes"), || note("waits"), || look("asked again", second), || note("clicks"), || note("back"));
            (did, log.into_inner())
        };
        assert_eq!(run(None, None), (Did::Done, vec!["asked", "goes", "waits", "asked again", "clicks", "back"]));
        // Something came up under the arrow: the arrow goes back, and nothing was done.
        for why in [Did::Not(ELSE), Did::Yours, Did::Stopped] {
            assert_eq!(run(None, Some(why)), (why, vec!["asked", "goes", "waits", "asked again", "back"]));
            assert_eq!(run(Some(why), None), (why, vec!["asked"]));
        }
        // And there is no other way to a real click: one for a click, and the four for a drag and its end.
        let code = include_str!("act.rs").split("#[cfg(test)]").next().unwrap();
        assert_eq!((code.matches("SendInput(").count(), code.matches("SetCursorPos(").count()), (1, 1));
        assert_eq!((code.matches("give(what)").count(), code.matches("give(&[").count(), code.matches("LEFTDOWN").count(), code.matches("Pressed::new(").count()), (1, 4, 2, 1));
    }
    #[test]
    fn the_button_comes_up_on_every_way_out() {
        use std::cell::RefCell;
        let run = |ends: Option<(usize, Did)>, breaks: bool| {
            let (log, held) = (RefCell::new(vec![]), AtomicBool::new(false));
            let n = Cell::new(0);
            let did = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                let press = || Pressed::new(&held, |down| log.borrow_mut().push(if down { "down" } else { "up" }));
                drawn(&[(1, 0), (2, 0), (3, 0)], press, |_| log.borrow_mut().push("goes"), |_| {
                    n.set(n.get() + 1);
                    assert!(!breaks, "it falls over in the middle");
                    ends.filter(|(at, _)| *at == n.get()).map(|(_, d)| d)
                })
            }));
            (did.ok(), log.into_inner(), held.into_inner())
        };
        assert_eq!(run(None, false), (Some(Did::Done), vec!["down", "goes", "goes", "goes", "up"], false));
        for why in [Did::Stopped, Did::Yours, Did::Not(ELSE)] {
            assert_eq!(run(Some((2, why)), false), (Some(why), vec!["down", "goes", "goes", "up"], false));
        }
        assert_eq!(run(None, true), (None, vec!["down", "goes", "up"], false));
    }
    #[test]
    fn a_stop_lets_go_of_the_button_at_once() {
        use std::cell::RefCell;
        // From another thread, in the middle: at that moment, and not when the arrow has arrived.
        let (log, held) = (RefCell::new(vec![]), AtomicBool::new(false));
        let give = |down: bool| log.borrow_mut().push(down);
        let p = Pressed::new(&held, give);
        let_go(&held, give);
        assert_eq!(*log.borrow(), [true, false]);
        drop(p);
        let_go(&held, give);
        assert_eq!(*log.borrow(), [true, false], "and never when nothing is held");
        // Right before it went down: what was let go of then was not down yet.
        let (log, held, first) = (RefCell::new(vec![]), AtomicBool::new(false), Cell::new(true));
        drop(Pressed::new(&held, |down| {
            if first.replace(false) {
                let_go(&held, |down| log.borrow_mut().push(down));
            }
            log.borrow_mut().push(down);
        }));
        assert_eq!(*log.borrow(), [false, true, false]);
        // The stop itself does it, for Escape, a spoken stop and the end of the program alike.
        let stop = include_str!("../pilot.rs").split("pub fn stop() {").nth(1).unwrap().split("\n}").next().unwrap();
        assert!(stop.find("fetch_add").unwrap() < stop.find("act::release();").unwrap());
    }
    #[test]
    fn a_button_of_a_process_that_is_gone() {
        // Only the mark, with no button: while nothing is held nothing is let go of.
        let (a, b) = (mark_of(u32::MAX), mark_of(u32::MAX));
        let on = |m: isize| unsafe { WaitForSingleObject(HANDLE(m as _), 0) } == WAIT_OBJECT_0;
        assert!(a != 0 && b != 0 && !on(b));
        let _ = unsafe { SetEvent(HANDLE(a as _)) };
        assert!(on(b), "the guard sees it through its own");
        let _ = unsafe { ResetEvent(HANDLE(a as _)) };
        assert!(!on(b));
    }
    #[test]
    fn the_way_of_a_drag() {
        for (a, b) in [((10, 10), (300, 40)), ((300, 40), (10, 10)), ((5, 5), (6, 5)), ((0, 0), (4000, 3000)), ((-100, 0), (-900, 5))] {
            let v = way(a, b);
            assert!(v.last() == Some(&b) && (8..=80).contains(&v.len()), "{a:?} {b:?}");
            let inside = |p: i32, x: i32, y: i32| (x.min(y)..=x.max(y)).contains(&p);
            assert!(v.iter().all(|p| inside(p.0, a.0, b.0) && inside(p.1, a.1, b.1)), "never beside the two ends");
        }
    }
    #[test]
    fn a_cell_is_never_set_and_only_its_own_field_is_written_in() {
        // A table says that it has taken what it was set to, and has not.
        let code = include_str!("act.rs").split("#[cfg(test)]").next().unwrap();
        let part = code.split("fn into_cell").nth(1).unwrap().split("\n    }\n").next().unwrap();
        assert!(!part.contains("SetValue") && part.contains("self.enters("));
        let write = code.split("fn write(").nth(1).unwrap();
        assert!(write.find("self.into_cell(").unwrap() < write.find("SetValue(").unwrap());
        // Those of Excel go through Excel, before any key. Elsewhere one that cannot be ended is given back.
        assert!(write.find("super::excel::write(").unwrap() < write.find("self.may(s)").unwrap());
        assert_eq!((part.matches("back(").count(), part.matches("VK_ESCAPE").count()), (3, 1));
        let t = Thing { kind: Kind::Cell, name: "B2".into(), ..Default::default() };
        let f = |kind, name: &str, known: Option<&str>| Focus { kind, name: name.into(), inside: true, secret: false, known: known.map(String::from) };
        let cell = || f(UIA_DataItemControlTypeId, "B2", Some("B2"));
        let field = || f(UIA_EditControlTypeId, "", None);
        assert!(of_cell(&cell(), &t, false) && of_cell(&cell(), &t, true));
        assert!(of_cell(&field(), &t, true) && !of_cell(&field(), &t, false), "not before it is written in");
        assert!(of_cell(&f(UIA_EditControlTypeId, "Formula Bar", Some("Formula Bar")), &t, true));
        // Another cell, another field of the window, another window, and one for a password.
        assert!(!of_cell(&f(UIA_DataItemControlTypeId, "B3", None), &t, true) && !of_cell(&f(UIA_EditControlTypeId, "Name Box", Some("Name Box")), &t, true) && !of_cell(&f(UIA_ButtonControlTypeId, "x", None), &t, true));
        for f in [Focus { inside: false, ..field() }, Focus { secret: true, ..field() }, Focus { inside: false, ..cell() }] {
            assert!(!of_cell(&f, &t, true));
        }
    }
    #[test]
    fn a_folder_is_made_with_its_name() {
        let at = std::env::temp_dir().join(format!("smooth-pilot-{}", std::process::id()));
        std::fs::create_dir_all(&at).unwrap();
        let open = at.to_string_lossy().into_owned();
        assert_eq!(make_folder(&open, "pilot test"), Did::Done);
        assert!(at.join("pilot test").is_dir());
        std::fs::write(at.join("pilot test").join("a.txt"), "x").unwrap();
        assert!(matches!(make_folder(&open, "Pilot Test"), Did::Not(w) if w.contains("already")) && at.join("pilot test").join("a.txt").is_file(), "what is there stays as it is");
        assert!(matches!(make_folder(&format!("{open}\\nowhere"), "x"), Did::Not(_)) && !at.join("nowhere").exists(), "and none is made on the way");
        std::fs::remove_dir_all(&at).unwrap();
    }
    #[test]
    fn how_a_cell_is_begun() {
        assert_eq!((begins_cell("10", false), begins_cell("10", true), begins_cell("", false)), (&[][..], &[VK_F2][..], &[VK_DELETE][..]));
        assert_eq!(begins_cell("/x", false), [VK_DELETE, VK_F2], "a stroke goes to the menus of the table");
    }
    #[test]
    fn a_part_that_is_written_is_not_begun_anew() {
        assert!(matches!(part(Did::Yours), Did::Not(w) if w.contains("only a part")));
        assert_eq!((part(Did::Stopped), part(Did::Not("x"))), (Did::Stopped, Did::Not("x")));
    }
    #[test]
    fn nothing_that_was_not_read_is_written_over() {
        let t = |v: &str, more| Thing { value: v.into(), more, ..Default::default() };
        let now = |v: &str| Some(v.to_string());
        assert_eq!(set_to(&t("milk", false), " x", true, || now("milk\r\n")), Ok(Some("milk x".into())));
        assert_eq!(set_to(&t("milk", true), " x", true, || now("milk and all the rest")), Ok(None), "only with keys, behind it");
        assert_eq!(set_to(&t("milk", false), " x", true, || None), Ok(None));
        assert!(set_to(&t("milk", false), " x", true, || now("milk and eggs")).is_err());
        assert_eq!(set_to(&t("milk", true), "x", false, || None), Ok(Some("x".into())), "all of it, and he was asked");
    }
    #[test]
    fn keys_as_windows_calls_them() {
        assert_eq!(virtual_key(Key::Ctrl('s')), (&[VK_CONTROL][..], VK_S));
        assert_eq!(virtual_key(Key::Alt('1')).1, VK_1);
        assert_eq!((virtual_key(Key::F(2)).1, virtual_key(Key::F(12)).1), (VK_F2, VK_F12));
    }
}
