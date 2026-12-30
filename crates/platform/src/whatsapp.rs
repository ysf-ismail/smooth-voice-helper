//! Sends one WhatsApp message in the browser, the way a screen reader would: `core::whatsapp` decides every step, and this
//! only looks and does. It is started after his yes and by nothing else (`shell::whatsapp`).
//!
//! What it looks at: whatever carries exactly the wanted name, the search box, the box for the text, the picture at the head of
//! the chat and the button. Windows is asked for those alone, so no message and no other name is read. Letters are typed only
//! while that window and that box have the keyboard, which is looked at again every few letters. Enter is never pressed: the
//! button is, once, and never a second time. Nothing is written to the disk or the clipboard.
use crate::util::{self, hwnd, process_path};
use crate::{keys, wins};
use smooth_core::whatsapp::{at_head, beside, is_tab, is_whatsapp, may_send, may_type, pick, right_chat, same_name, settled, tidy, went, Chat, Note, Place, Why};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::SeqCst};
use std::time::{Duration, Instant};
use windows::core::{BOOL, BSTR};
use windows::Win32::Foundation::{HWND, LPARAM, RECT};
use windows::Win32::System::Com::*;
use windows::Win32::System::Variant::VARIANT;
use windows::Win32::UI::Accessibility::*;
use windows::Win32::UI::WindowsAndMessaging::{EnumWindows, IsWindowVisible};

const PAGE: &str = "https://web.whatsapp.com/";
/// The browsers this can work in. They are all built on Chromium and tell of their page in the same way.
const KNOWN: &[&str] = &["chrome", "msedge", "brave", "vivaldi", "opera", "chromium"];
/// So many letters are typed between two looks at who has the keyboard.
const AT_ONCE: usize = 6;

/// How the page calls its parts. Only in English: in another language it stops at the first one it cannot find.
const SEARCH: &[&str] = &["Search or start a new chat", "Search or start new chat", "Search input textbox", "Search name or number", "Ask Meta AI or Search", "Search"];
const RESULTS: &str = "Search results";
const TEXT: &[&str] = &["Type a message", "Type to "];
const PICTURE: &str = "Profile details";
const SEND: &str = "Send";
const GROUP: &[&str] = &["group info", ", You"];
/// What the panel beside a chat calls itself. Only the first two are one person: with anything else nothing is sent.
const PERSON_PANEL: &[&str] = &["Contact info", "Business info"];
const GROUP_PANEL: &[&str] = &["Group info"];
const CLOSE: &str = "Close";
const SIGN_IN: &[&str] = &["Log in with phone number", "Link with phone number", "Scan to log in", "Scan the QR code", "Steps to log in"];
const USE_HERE: &str = "Use here";

/// What became of it. `left`: what was typed may still stand in the box.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Fault {
    pub why: Why,
    pub left: bool,
}

/// Which order is the newest one, and whether one is on its way.
static ORDER: AtomicU32 = AtomicU32::new(0);
static BUSY: AtomicBool = AtomicBool::new(false);
/// A game, the lock, or it was switched off: what is not sent yet is not sent any more.
pub fn stop() {
    ORDER.fetch_add(1, SeqCst);
}

/// The program it is done in: the browser of the settings, and where none is named the one that Windows opens pages with. No
/// other one is taken instead, and one this cannot work in is not even started.
fn program(name: &str, named: impl Fn(&str) -> Option<String>, usual: impl Fn() -> Option<String>) -> Result<String, Why> {
    let exe = if name.trim().is_empty() { usual() } else { named(name.trim()) }.ok_or(Why::NoBrowser)?;
    let stem = exe.rsplit(['\\', '/']).next().unwrap_or_default().to_ascii_lowercase();
    if KNOWN.contains(&stem.trim_end_matches(".exe")) { Ok(exe) } else { Err(Why::OtherBrowser) }
}

/// `false`: one is still on its way, and this one was not begun.
pub fn send(note: Note, browser: &str, done: impl FnOnce(Result<(), Fault>) + Send + 'static) -> bool {
    if BUSY.swap(true, SeqCst) {
        return false;
    }
    let me = ORDER.fetch_add(1, SeqCst).wrapping_add(1);
    let browser = browser.to_string();
    util::thread("whatsapp", move || {
        let mut left = false;
        let r = deliver(me, &note, &browser, &mut left).map_err(|why| Fault { why, left });
        unsafe { CoUninitialize() };
        BUSY.store(false, SeqCst);
        done(r);
    });
    true
}
fn go_on(me: u32) -> Result<(), Why> {
    if ORDER.load(SeqCst) == me { Ok(()) } else { Err(Why::Stopped) }
}
fn rest(ms: u64) {
    std::thread::sleep(Duration::from_millis(ms));
}

fn deliver(me: u32, note: &Note, browser: &str, left: &mut bool) -> Result<(), Why> {
    let exe = program(browser, util::browser, util::usual_browser)?;
    let page = Page::open(me, &exe)?;
    page.ready(me)?;
    page.find(me, &note.who)?;
    // The chat of whoever was found, and of nobody else.
    let since = Instant::now();
    loop {
        go_on(me)?;
        page.in_front()?;
        match right_chat(&page.chat(&note.who).0, &note.who) {
            Ok(()) => break,
            // A group stays a group.
            Err(Why::Group) => return Err(Why::Group),
            Err(why) if since.elapsed() > Duration::from_secs(8) => return Err(why),
            Err(_) => rest(300),
        }
    }
    // Its head says only after a moment whether it is a group.
    rest(700);
    // Not being called a group is not enough: it has to say itself that it is one person.
    page.one_person(me, &note.who)?;
    let (chat, text) = page.chat(&note.who);
    may_type(&chat, &note.who)?;
    let text = text.ok_or(Why::Layout)?;
    page.focus(&text)?;
    // What he may have written there meanwhile is his.
    may_type(&page.chat(&note.who).0, &note.who)?;
    page.still()?;
    *left = true;
    page.write(me, &text, &note.words)?;
    let since = Instant::now();
    let button = loop {
        go_on(me)?;
        let (chat, text) = page.chat(&note.who);
        let mut buttons = page.buttons();
        if let Some(t) = &text {
            let line = place(t);
            buttons.retain(|b| beside(place(b), line) && place(b).0 > line.0);
        }
        let here = text.as_ref().is_some_and(|t| page.has_keyboard(t));
        match may_send(&chat, note, buttons.len(), here) {
            Ok(()) => break buttons.remove(0),
            // The page needs a moment to show what was typed.
            Err(Why::Changed | Why::Layout) if since.elapsed() < Duration::from_secs(3) => rest(150),
            Err(why) => return Err(why),
        }
    };
    go_on(me)?;
    page.still()?;
    // The one place where something is sent, and it is behind the loop: there is no way back to it.
    let pressed = unsafe { button.GetCurrentPatternAs::<IUIAutomationInvokePattern>(UIA_InvokePatternId) };
    let pressed = pressed.map_err(|_| Why::Layout)?;
    let _ = unsafe { pressed.Invoke() };
    *left = false;
    let since = Instant::now();
    while since.elapsed() < Duration::from_secs(6) {
        rest(250);
        if went(&page.chat(&note.who).0, &note.who) {
            return Ok(());
        }
    }
    Err(Why::Unsure)
}

/// WhatsApp in a window of the browser.
struct Page {
    ui: IUIAutomation,
    window: isize,
    root: IUIAutomationElement,
}
type Thing = IUIAutomationElement;

impl Page {
    /// The page that is open already, its tab, or a new one.
    fn open(me: u32, exe: &str) -> Result<Page, Why> {
        let ui: IUIAutomation = unsafe { CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER) }.map_err(|_| Why::Layout)?;
        let (since, mut asked) = (Instant::now(), false);
        loop {
            go_on(me)?;
            let windows = windows_of(exe);
            if let Some((window, root)) = windows.iter().find_map(|w| Some((*w, document(&ui, *w)?))) {
                let page = Page { ui, window, root };
                page.come_forward()?;
                return Ok(page);
            }
            // A browser only tells what is in it some moments after it was asked for the first time.
            if !asked && (windows.is_empty() || since.elapsed() > Duration::from_millis(2500)) {
                asked = true;
                match windows.iter().find_map(|w| Some((*w, tab(&ui, *w)?))) {
                    Some((w, tab)) => {
                        wins::activate(w);
                        rest(300);
                        let chosen = unsafe { tab.GetCurrentPatternAs::<IUIAutomationSelectionItemPattern>(UIA_SelectionItemPatternId).and_then(|p| p.Select()) };
                        if chosen.is_err() {
                            press(&tab);
                        }
                    }
                    None => {
                        // In this very one, and in no other where it does not start.
                        let _ = std::process::Command::new(exe).arg(PAGE).spawn();
                    }
                }
            }
            if since.elapsed() > Duration::from_secs(20) {
                return Err(Why::NoPage);
            }
            rest(400);
        }
    }
    fn come_forward(&self) -> Result<(), Why> {
        for turn in 0..15 {
            if wins::foreground() == self.window {
                return Ok(());
            }
            if turn == 0 {
                wins::activate(self.window);
            }
            rest(200);
        }
        Err(Why::Moved)
    }
    fn in_front(&self) -> Result<(), Why> {
        if wins::foreground() == self.window { Ok(()) } else { Err(Why::Moved) }
    }
    /// The window is in front and its tab still shows the very page of WhatsApp that was begun with.
    fn still(&self) -> Result<(), Why> {
        self.in_front()?;
        match document(&self.ui, self.window) {
            Some(d) if self.same(&d, &self.root) => Ok(()),
            _ => Err(Why::Moved),
        }
    }

    /// All of this kind that are called so. `part`: these words are only a part of the name.
    fn all(&self, inside: &Thing, name: &str, part: bool, kinds: &[UIA_CONTROLTYPE_ID]) -> Vec<Thing> {
        find(&self.ui, inside, name, part, kinds)
    }
    fn search_box(&self) -> Option<Thing> {
        let mut v: Vec<Thing> = SEARCH.iter().flat_map(|n| self.all(&self.root, n, false, &[UIA_EditControlTypeId, UIA_ComboBoxControlTypeId])).collect();
        (v.len() == 1).then(|| v.remove(0))
    }
    /// It has loaded, and he is signed in.
    fn ready(&self, me: u32) -> Result<(), Why> {
        let since = Instant::now();
        loop {
            go_on(me)?;
            self.in_front()?;
            // First: some of the words below may stand in a chat, and then this is there.
            if self.search_box().is_some() {
                return Ok(());
            }
            if !self.all(&self.root, USE_HERE, false, &[UIA_ButtonControlTypeId]).is_empty() {
                return Err(Why::Elsewhere);
            }
            if since.elapsed() > Duration::from_secs(2) && SIGN_IN.iter().any(|n| !self.all(&self.root, n, true, &[]).is_empty()) {
                return Err(Why::SignedOut);
            }
            if since.elapsed() > Duration::from_secs(25) {
                return Err(Why::Layout);
            }
            rest(400);
        }
    }
    /// Look for this person, and open his chat if there is exactly one.
    fn find(&self, me: u32, who: &str) -> Result<(), Why> {
        let field = self.search_box().ok_or(Why::Layout)?;
        let there = value(&field).ok_or(Why::Layout)?;
        if !same_name(&there, who) {
            if !tidy(&there).is_empty() {
                empty(&field);
                rest(300);
                if !value(&field).is_some_and(|v| tidy(&v).is_empty()) {
                    return Err(Why::Searching);
                }
            }
            self.focus(&field)?;
            self.still()?;
            self.write(me, &field, who)?;
            rest(300);
            if !value(&field).is_some_and(|v| same_name(&v, who)) {
                return Err(Why::Changed);
            }
        }
        let (since, mut looks, mut lists) = (Instant::now(), vec![], false);
        loop {
            rest(500);
            go_on(me)?;
            self.in_front()?;
            let (seen, there) = self.found(who);
            lists |= there;
            let (things, rows): (Vec<Thing>, Vec<usize>) = seen.into_iter().unzip();
            looks.push(rows);
            if settled(&looks) {
                let i = pick(looks.last().map_or(&[], |r| &r[..]))?;
                // Nobody has gone elsewhere, and it is still his name that is looked for.
                self.in_front()?;
                if !value(&field).is_some_and(|v| same_name(&v, who)) {
                    return Err(Why::Changed);
                }
                return if self.press_row(&things[i]) { Ok(()) } else { Err(Why::Layout) };
            }
            if since.elapsed() > Duration::from_secs(9) {
                return Err(if !lists { Why::Layout } else if looks.last().is_some_and(|l| !l.is_empty()) { Why::Two } else { Why::Nobody });
            }
        }
    }
    const LISTS: &[UIA_CONTROLTYPE_ID] = &[UIA_DataGridControlTypeId, UIA_ListControlTypeId, UIA_TableControlTypeId];
    const ROWS: &[UIA_CONTROLTYPE_ID] = &[UIA_DataItemControlTypeId, UIA_ListItemControlTypeId];
    /// Where exactly this name stands among the results, each with the number of its row, and whether there are results at all.
    fn found(&self, who: &str) -> (Vec<(Thing, usize)>, bool) {
        let lists = self.all(&self.root, RESULTS, true, Self::LISTS);
        let (mut out, mut rows): (Vec<(Thing, usize)>, Vec<Thing>) = (vec![], vec![]);
        for l in &lists {
            for t in self.all(l, who, false, &[]) {
                // Without a row around it, it is one of its own.
                let row = self.row(&t).unwrap_or(t.clone());
                let n = rows.iter().position(|r| self.same(r, &row)).unwrap_or_else(|| {
                    rows.push(row);
                    rows.len() - 1
                });
                out.push((t, n));
            }
        }
        (out, !lists.is_empty())
    }
    fn same(&self, a: &Thing, b: &Thing) -> bool {
        unsafe { self.ui.CompareElements(a, b) }.is_ok_and(|s| s.as_bool())
    }
    /// The thing itself and what it is in, up to its row.
    fn upwards(&self, t: &Thing) -> Vec<Thing> {
        let mut v = vec![t.clone()];
        let Ok(walker) = (unsafe { self.ui.ControlViewWalker() }) else { return v };
        while v.len() < 12 && !kind(&v[v.len() - 1]).is_some_and(|k| Self::ROWS.contains(&k)) {
            match unsafe { walker.GetParentElement(&v[v.len() - 1]) } {
                Ok(p) if !kind(&p).is_some_and(|k| Self::LISTS.contains(&k)) => v.push(p),
                _ => break,
            }
        }
        v
    }
    fn row(&self, t: &Thing) -> Option<Thing> {
        self.upwards(t).pop().filter(|r| kind(r).is_some_and(|k| Self::ROWS.contains(&k)))
    }
    fn press_row(&self, t: &Thing) -> bool {
        self.upwards(t).iter().any(press)
    }

    /// The chat that is open, and its box for the text if there is one.
    fn chat(&self, who: &str) -> (Chat, Option<Thing>) {
        let mut boxes: Vec<Thing> = vec![];
        for b in TEXT.iter().flat_map(|n| self.all(&self.root, n, true, &[UIA_EditControlTypeId])) {
            if !boxes.iter().any(|x| self.same(x, &b)) {
                boxes.push(b);
            }
        }
        let mut chat = Chat { boxes: boxes.len(), ..Chat::default() };
        if boxes.len() != 1 {
            return (chat, None);
        }
        let text = boxes.remove(0);
        chat.label = unsafe { text.CurrentName() }.map(|n| n.to_string()).unwrap_or_default();
        // What cannot be read is not called empty.
        let Some(draft) = value(&text) else { return (Chat { boxes: 0, ..chat }, None) };
        chat.draft = draft;
        let low = place(&text);
        let mut heads: Vec<Place> = self.all(&self.root, PICTURE, false, &[]).iter().map(place).filter(|p| p.3 > p.1 && p.3 <= low.1).collect();
        // The button and what is in it are one picture.
        heads.dedup_by(|a, b| beside(*a, *b));
        chat.heads = heads.len();
        // Where the list ends. Without one, the picture is what is furthest to the left.
        let list = self.search_box().map(|s| place(&s).2);
        if let ([picture], Some(list)) = (&heads[..], list) {
            let at = |t: &Thing| at_head(place(t), *picture, low, list);
            chat.titles = self.all(&self.root, who, false, &[]).iter().filter(|t| at(t)).count();
            chat.group = GROUP.iter().any(|g| self.all(&self.root, g, true, &[]).iter().any(at));
        }
        (chat, Some(text))
    }
    /// What is called so and stands beside the chat: to the right of the box for the text, where no message is.
    fn beside_the_chat(&self, who: &str, names: &[&str], kinds: &[UIA_CONTROLTYPE_ID]) -> Vec<Thing> {
        let Some(edge) = self.chat(who).1.map(|t| place(&t).2) else { return vec![] };
        names.iter().flat_map(|n| self.all(&self.root, n, false, kinds)).filter(|t| place(t).0 >= edge && place(t).2 > place(t).0).collect()
    }
    fn panel(&self, who: &str) -> bool {
        !self.beside_the_chat(who, PERSON_PANEL, &[]).is_empty() || !self.beside_the_chat(who, GROUP_PANEL, &[]).is_empty()
    }
    fn close_panel(&self, who: &str) {
        let close = self.beside_the_chat(who, &[CLOSE], &[UIA_ButtonControlTypeId]);
        if let [one] = &close[..] {
            press(one);
            rest(500);
        }
    }
    /// Opens the panel of the chat that is open and reads what it calls itself. Unknown is refused like a group.
    fn one_person(&self, me: u32, who: &str) -> Result<(), Why> {
        self.still()?;
        // One that was open already may be of another chat.
        if self.panel(who) {
            self.close_panel(who);
            if self.panel(who) {
                return Err(Why::WrongChat);
            }
        }
        let line = place(&self.chat(who).1.ok_or(Why::Layout)?);
        let picture = self.all(&self.root, PICTURE, false, &[]).into_iter().find(|t| place(t).3 > place(t).1 && place(t).3 <= line.1).ok_or(Why::Layout)?;
        let head = place(&picture);
        if !press(&picture) {
            return Err(Why::Layout);
        }
        let since = Instant::now();
        loop {
            rest(400);
            go_on(me)?;
            self.in_front()?;
            if !self.beside_the_chat(who, GROUP_PANEL, &[]).is_empty() {
                return Err(Why::Group);
            }
            // Only the panel's top line, level with the picture at the head of the chat: lower down stands what people wrote
            // about themselves and their groups.
            if self.beside_the_chat(who, PERSON_PANEL, &[]).iter().any(|t| beside(place(t), head)) {
                rest(300);
                if !self.beside_the_chat(who, GROUP_PANEL, &[]).is_empty() {
                    return Err(Why::Group);
                }
                self.close_panel(who);
                return Ok(());
            }
            if since.elapsed() > Duration::from_secs(4) {
                return Err(Why::WrongChat);
            }
        }
    }
    fn buttons(&self) -> Vec<Thing> {
        self.all(&self.root, SEND, false, &[UIA_ButtonControlTypeId])
    }

    fn has_keyboard(&self, t: &Thing) -> bool {
        wins::foreground() == self.window && unsafe { self.ui.GetFocusedElement() }.is_ok_and(|f| self.same(&f, t))
    }
    fn focus(&self, t: &Thing) -> Result<(), Why> {
        self.in_front()?;
        let _ = unsafe { t.SetFocus() };
        for _ in 0..10 {
            rest(100);
            if self.has_keyboard(t) {
                return Ok(());
            }
        }
        Err(Why::Moved)
    }
    /// Type it, as long as nothing else gets the keyboard.
    fn write(&self, me: u32, into: &Thing, text: &str) -> Result<(), Why> {
        let all: Vec<char> = text.chars().collect();
        for some in all.chunks(AT_ONCE) {
            go_on(me)?;
            if !self.has_keyboard(into) || keys::busy() || !keys::write(&some.iter().collect::<String>()) {
                return Err(Why::Moved);
            }
            rest(25);
        }
        Ok(())
    }
}

fn kind(t: &Thing) -> Option<UIA_CONTROLTYPE_ID> {
    unsafe { t.CurrentControlType() }.ok()
}
fn place(t: &Thing) -> Place {
    let r: RECT = unsafe { t.CurrentBoundingRectangle() }.unwrap_or_default();
    (r.left, r.top, r.right, r.bottom)
}
fn press(t: &Thing) -> bool {
    unsafe { t.GetCurrentPatternAs::<IUIAutomationInvokePattern>(UIA_InvokePatternId).and_then(|p| p.Invoke()) }.is_ok()
}
/// What stands in a box.
fn value(t: &Thing) -> Option<String> {
    unsafe {
        if let Ok(v) = t.GetCurrentPatternAs::<IUIAutomationValuePattern>(UIA_ValuePatternId).and_then(|p| p.CurrentValue()) {
            return Some(v.to_string());
        }
        t.GetCurrentPatternAs::<IUIAutomationTextPattern>(UIA_TextPatternId).and_then(|p| p.DocumentRange()).and_then(|r| r.GetText(-1)).ok().map(|v| v.to_string())
    }
}
fn empty(t: &Thing) {
    let _ = unsafe { t.GetCurrentPatternAs::<IUIAutomationValuePattern>(UIA_ValuePatternId).and_then(|p| p.SetValue(&BSTR::new())) };
}
/// Windows compares the names, and only what fits comes here.
fn find(ui: &IUIAutomation, inside: &Thing, name: &str, part: bool, kinds: &[UIA_CONTROLTYPE_ID]) -> Vec<Thing> {
    let how = if part { PropertyConditionFlags_MatchSubstring } else { PropertyConditionFlags_IgnoreCase };
    let found = || unsafe {
        let mut only = ui.CreatePropertyConditionEx(UIA_NamePropertyId, &VARIANT::from(BSTR::from(name)), how)?;
        let mut kind: Option<IUIAutomationCondition> = None;
        for k in kinds {
            let this = ui.CreatePropertyCondition(UIA_ControlTypePropertyId, &VARIANT::from(k.0))?;
            kind = Some(match kind {
                Some(k) => ui.CreateOrCondition(&k, &this)?,
                None => this,
            });
        }
        if let Some(k) = kind {
            only = ui.CreateAndCondition(&k, &only)?;
        }
        inside.FindAll(TreeScope_Descendants, &only)
    };
    let Ok(found) = found() else { return vec![] };
    (0..unsafe { found.Length() }.unwrap_or(0)).filter_map(|i| unsafe { found.GetElement(i) }.ok()).collect()
}
/// The page in this window, if it is WhatsApp by its address.
fn document(ui: &IUIAutomation, window: isize) -> Option<Thing> {
    unsafe {
        let only = ui.CreatePropertyCondition(UIA_ControlTypePropertyId, &VARIANT::from(UIA_DocumentControlTypeId.0)).ok()?;
        let found = ui.ElementFromHandle(hwnd(window)).and_then(|w| w.FindAll(TreeScope_Descendants, &only)).ok()?;
        // Only the page of the tab itself: what is shown inside another page does not count, whatever its address.
        let walker = ui.ControlViewWalker().ok()?;
        let inside = |d: &Thing| {
            let mut at = d.clone();
            for _ in 0..40 {
                match walker.GetParentElement(&at) {
                    Ok(p) if kind(&p) == Some(UIA_DocumentControlTypeId) => return true,
                    Ok(p) => at = p,
                    Err(_) => return false,
                }
            }
            true
        };
        let page = |d: &Thing| d.GetCurrentPatternAs::<IUIAutomationValuePattern>(UIA_ValuePatternId).and_then(|p| p.CurrentValue()).is_ok_and(|u| is_whatsapp(&u.to_string()));
        (0..found.Length().unwrap_or(0)).filter_map(|i| found.GetElement(i).ok()).find(|d| !inside(d) && page(d))
    }
}
/// The tab of WhatsApp in this window. The names of the other tabs are not asked for.
fn tab(ui: &IUIAutomation, window: isize) -> Option<Thing> {
    let root = unsafe { ui.ElementFromHandle(hwnd(window)) }.ok()?;
    find(ui, &root, "WhatsApp", true, &[UIA_TabItemControlTypeId]).into_iter().find(|t| unsafe { t.CurrentName() }.is_ok_and(|n| is_tab(&n.to_string())))
}
/// The windows of this program that can be seen.
fn windows_of(exe: &str) -> Vec<isize> {
    unsafe extern "system" fn add(h: HWND, l: LPARAM) -> BOOL {
        unsafe {
            if IsWindowVisible(h).as_bool() {
                (*(l.0 as *mut Vec<isize>)).push(util::id(h));
            }
            true.into()
        }
    }
    let mut v: Vec<isize> = vec![];
    unsafe {
        let _ = EnumWindows(Some(add), LPARAM(&mut v as *mut _ as isize));
    }
    v.retain(|h| process_path(wins::pid(hwnd(*h))).is_some_and(|p| p.eq_ignore_ascii_case(exe)));
    v
}

/// Which parts of the page are found, for trying this out. It opens, types and presses nothing, and tells no name and no text.
pub fn look(browser: &str) -> Vec<String> {
    let exe = match program(browser, util::browser, util::usual_browser) {
        Ok(e) => e,
        Err(Why::OtherBrowser) => return vec!["it cannot work in this browser".into()],
        Err(_) => return vec!["the browser is not there".into()],
    };
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
    }
    let seen = || -> Option<Vec<String>> {
        let ui: IUIAutomation = unsafe { CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER) }.ok()?;
        let there = || windows_of(&exe).into_iter().find_map(|w| Some((w, document(&ui, w)?)));
        // The first look is what makes the browser tell.
        let _ = there();
        rest(1500);
        let (window, root) = there()?;
        let page = Page { ui, window, root };
        let (chat, text) = page.chat("\u{1}");
        let count = |n: &str, c: usize| format!("{n}: {c}");
        Some(vec![
            count("search box", usize::from(page.search_box().is_some())),
            count("lists of results", page.all(&page.root, RESULTS, true, Page::LISTS).len()),
            count("boxes for a text", chat.boxes),
            count("boxes that can be read", usize::from(text.is_some())),
            count("pictures at the head", chat.heads),
            count("called a group", usize::from(chat.group)),
            count("send buttons", page.buttons().len()),
        ])
    };
    let v = seen().unwrap_or(vec!["WhatsApp is not the tab in front in any window of it".into()]);
    unsafe { CoUninitialize() };
    v
}

#[cfg(test)]
mod tests {
    use super::{program, Why};

    #[test]
    fn it_takes_the_browser_of_windows_and_only_one_it_can_work_in() {
        let named = |n: &str| match n {
            "Brave" => Some(r"C:\B\brave.exe".to_string()),
            "Firefox" => Some(r"C:\F\firefox.exe".to_string()),
            _ => None,
        };
        let with = |name: &str, usual: Option<&str>| program(name, named, || usual.map(String::from));
        // Nobody has chosen one: what Windows opens pages with, and never another one that is there too.
        for exe in [r"C:\C\chrome.exe", r"C:\E\msedge.exe", r"C:\B\brave.exe", r"C:\V\Vivaldi.EXE", r"C:\O\opera.exe", r"C:\X\chromium.exe"] {
            assert_eq!(with("", Some(exe)), Ok(exe.to_string()));
            assert_eq!(with("  ", Some(exe)), Ok(exe.to_string()));
        }
        for exe in [r"C:\F\firefox.exe", r"C:\Windows\System32\OpenWith.exe", r"C:\C\chrome.exe\notes.exe", r"C:\P\mychrome.exe"] {
            assert_eq!(with("", Some(exe)), Err(Why::OtherBrowser), "{exe}");
        }
        assert_eq!(with("", None), Err(Why::NoBrowser));
        // One that was chosen is the one, whatever Windows says.
        assert_eq!(with(" Brave ", Some(r"C:\F\firefox.exe")), Ok(r"C:\B\brave.exe".to_string()));
        assert_eq!(with("Firefox", Some(r"C:\C\chrome.exe")), Err(Why::OtherBrowser));
        assert_eq!(with("Chrome", Some(r"C:\C\chrome.exe")), Err(Why::NoBrowser), "not there, and nothing else instead");
        // It looks before it opens anything, and opens it in that one alone.
        let code = include_str!("whatsapp.rs").split("mod tests").next().unwrap();
        assert!(code.find("program(browser, util::browser, util::usual_browser)?").unwrap() < code.find("Page::open(me, &exe)?").unwrap());
        assert!(!code.contains("open_web(") && code.contains("Command::new(exe).arg(PAGE)"));
    }
    /// The button is pressed in one place, once, behind the last look. No key ends a line anywhere.
    #[test]
    fn one_way_out() {
        let code = include_str!("whatsapp.rs").split("mod tests").next().unwrap();
        let deliver = &code[code.find("fn deliver(").unwrap()..code.find("struct Page").unwrap()];
        assert_eq!(deliver.matches(".Invoke()").count(), 1);
        let at = |t: &str| deliver.find(t).unwrap_or_else(|| panic!("{t}"));
        assert!(at("page.one_person(") < at("page.write(") && at("page.still()") < at("page.write(") && deliver[..at(".Invoke()")].matches("page.still()").count() == 2);
        assert!(at("may_type(&page.chat(") < at("page.write(") && at("page.write(") < at("may_send(") && at("may_send(") < at(".Invoke()"));
        assert!(!deliver[at(".Invoke()")..].contains("write(") && !deliver[at(".Invoke()")..].contains("press"));
        assert!(!code.contains("VK_") && !code.contains("clipboard::") && !code.contains("println!"));
        assert_eq!(code.matches("page.buttons()").count(), 2, "to send, and to be counted by `look`");
    }
}
