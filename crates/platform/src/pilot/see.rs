//! Looks at one window, the way a screen reader does, and makes a `core::pilot::Look` of it. The whole tree comes in one piece
//! (a cache request), so a big window is read in a moment. What stands in a field is asked for afterwards, one by one, and never
//! of a field for a password.
//!
//! What a file really is, and where a window with files is, is asked of the shell and the disk, not of what is shown.
use crate::util::{hwnd, id, process_path};
use crate::{clipboard, wins};
use smooth_core::pilot::list::{both, secret_name, together};
use smooth_core::pilot::{door, drive, empty_tab, hides, in_excel, own_page, pictured, Clip, Does, Door, Kind, Look, Own, Real, Thing};
use std::cell::Cell;
use std::collections::HashMap;
use std::path::Path;
use std::time::{Duration, Instant};
use windows::core::{Interface, Result, BOOL};
use windows::Win32::Foundation::{HWND, LPARAM, POINT, RECT};
use windows::Win32::System::Com::*;
use windows::Win32::System::Ole::{SafeArrayDestroy, SafeArrayGetElement, SafeArrayGetLBound, SafeArrayGetUBound};
use windows::Win32::System::Variant::VARIANT;
use windows::Win32::UI::Accessibility::*;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;

/// So much of a value is read. More than that is said to be more.
const VALUE: usize = 4000;
/// The values of so many fields are asked for, and for so long.
const FIELDS: usize = 300;
const PATIENCE: Duration = Duration::from_millis(1500);
/// More things than this are no window that one can work in.
const MOST: usize = 6000;
const DIALOGS: usize = 8;
/// So many files of a folder are compared with what is shown.
const FILES: i32 = 3000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Blind {
    /// The window is gone.
    Gone,
    /// It does not answer.
    Hangs,
    /// It is one that is never read. Nothing of it was asked for.
    Shut(Own),
    /// Windows gives nothing of it.
    Nothing,
}

/// A look, and what is needed to do something with what is on it.
pub struct Seen {
    pub look: Look,
    pub window: isize,
    /// The window itself and what belongs to it, by layer.
    pub roots: Vec<isize>,
    things: HashMap<Vec<i32>, IUIAutomationElement>,
}
impl Seen {
    pub fn element(&self, t: &Thing) -> Option<&IUIAutomationElement> {
        self.things.get(&t.id)
    }
    /// Whether a click at this point of the screen is for one of `of`, by what Windows says is there now. Where nothing that could
    /// be used was known, nothing of that kind may be there either. `on`: what it has to be a part of, if that is known.
    pub fn meant(&self, eyes: &Eyes, (x, y): (i32, i32), of: &[Vec<i32>], on: &[i32]) -> bool {
        // From the one that was hit outwards. So deep nothing lies, and what cannot be told is not it.
        const DEEP: usize = 40;
        let Ok(walker) = (unsafe { eyes.ui.ControlViewWalker() }) else { return false };
        let Ok(mut e) = (unsafe { eyes.ui.ElementFromPoint(POINT { x, y }) }) else { return false };
        let mut way = vec![];
        for _ in 0..DEEP {
            let (id, usable) = now(&e);
            // It is in a part of the page that was not read.
            if self.look.unread.iter().any(|u| u.id == id) {
                return false;
            }
            way.push((id, usable));
            if usable {
                break;
            }
            match unsafe { walker.GetParentElement(&e) } {
                Ok(p) => e = p,
                // There is no more, which comes back as nothing and no error.
                Err(x) => return x.code().is_ok() && hits(&way, of, on),
            }
        }
        way.last().is_some_and(|(_, usable)| *usable) && hits(&way, of, on)
    }
    /// The same when nothing on it has changed.
    pub fn sign(&self) -> u64 {
        use std::hash::{Hash, Hasher};
        let mut h = std::hash::DefaultHasher::new();
        let l = &self.look;
        (&l.title, &l.pages, &l.dialogs).hash(&mut h);
        for t in &l.things {
            (t.kind.word(), &t.name, &t.value, &t.shown, t.on, t.focused, t.layer).hash(&mut h);
        }
        h.finish()
    }
}

pub struct Eyes {
    pub ui: IUIAutomation,
    all: IUIAutomationCacheRequest,
    links: IUIAutomationCacheRequest,
    a_link: IUIAutomationCondition,
    /// The last look found a page that says no address. While one is loading that is so for a moment.
    nowhere: Cell<bool>,
}

/// What the tree says of one element.
#[derive(Clone, Debug, Default)]
struct Raw {
    kind: i32,
    name: String,
    class: String,
    engine: String,
    role: String,
    sort: String,
    place: (i32, i32, i32, i32),
    enabled: bool,
    focused: bool,
    secret: bool,
    invoke: bool,
    toggle: Option<i32>,
    selects: bool,
    chosen: bool,
    expands: bool,
    value: bool,
    text: bool,
    grid: bool,
    window: isize,
    id: Vec<i32>,
}

/// All that was found on the way through the tree.
#[derive(Default)]
struct Found {
    all: Vec<(Raw, IUIAutomationElement, u32, bool)>,
    /// A part of it was not read.
    dark: bool,
    /// There is a page, and it does not say which one.
    nowhere: bool,
    /// The parts that were left out because they do not say whose they are.
    unread: Vec<Thing>,
    /// What could be the canvas, and whether it says so itself.
    canvases: Vec<(Thing, bool)>,
    /// It is in the part of Paint in which the canvas lies.
    around: bool,
    /// The window itself was looked at. What comes now are the little windows that belong to it, like what opens under an address line.
    behind: bool,
}

impl Eyes {
    pub fn new() -> Result<Eyes> {
        unsafe {
            let ui: IUIAutomation = CoCreateInstance(&CUIAutomation8, None, CLSCTX_INPROC_SERVER)?;
            if let Ok(u) = ui.cast::<IUIAutomation2>() {
                // A program that does not answer must not hold all of this up.
                let _ = u.SetConnectionTimeout(2000);
                let _ = u.SetTransactionTimeout(4000);
                // Nothing gets the keyboard only because it was looked at.
                let _ = u.SetAutoSetFocus(false);
            }
            let is = |p: UIA_PROPERTY_ID, v: VARIANT| ui.CreatePropertyCondition(p, &v);
            let seen = ui.CreateAndCondition(&ui.ControlViewCondition()?, &is(UIA_IsOffscreenPropertyId, VARIANT::from(false))?)?;
            let a_link = is(UIA_ControlTypePropertyId, VARIANT::from(UIA_HyperlinkControlTypeId.0))?;
            let all = ui.CreateCacheRequest()?;
            for p in [
                UIA_NamePropertyId, UIA_ControlTypePropertyId, UIA_BoundingRectanglePropertyId, UIA_IsEnabledPropertyId, UIA_HasKeyboardFocusPropertyId, UIA_IsPasswordPropertyId, UIA_ClassNamePropertyId, UIA_FrameworkIdPropertyId, UIA_AriaRolePropertyId, UIA_ItemTypePropertyId, UIA_NativeWindowHandlePropertyId,
                UIA_RuntimeIdPropertyId, UIA_IsInvokePatternAvailablePropertyId, UIA_IsTogglePatternAvailablePropertyId, UIA_ToggleToggleStatePropertyId, UIA_IsSelectionItemPatternAvailablePropertyId, UIA_SelectionItemIsSelectedPropertyId, UIA_IsExpandCollapsePatternAvailablePropertyId,
                UIA_ExpandCollapseExpandCollapseStatePropertyId, UIA_IsValuePatternAvailablePropertyId, UIA_IsTextPatternAvailablePropertyId, UIA_IsGridItemPatternAvailablePropertyId,
            ] {
                all.AddProperty(p)?;
            }
            all.SetTreeScope(TreeScope_Subtree)?;
            all.SetTreeFilter(&seen)?;
            // Where a link leads is the only value that comes along, and a link is no field.
            let links = ui.CreateCacheRequest()?;
            links.AddProperty(UIA_ValueValuePropertyId)?;
            links.AddProperty(UIA_RuntimeIdPropertyId)?;
            links.SetTreeFilter(&seen)?;
            Ok(Eyes { ui, all, links, a_link, nowhere: Cell::new(false) })
        }
    }

    /// Everything on this window. A page builds what can be read only after it was asked for once, so with too little on it
    /// `first` waits a moment and looks again.
    pub fn look(&self, window: isize, first: bool) -> std::result::Result<Seen, Blind> {
        let mut s = self.once(window);
        for _ in 0..4 {
            if s.is_ok() || !self.nowhere.get() {
                break;
            }
            std::thread::sleep(Duration::from_millis(400));
            s = self.once(window);
        }
        let s = s?;
        if first && (s.look.few() || !s.look.pages.is_empty() && s.look.things.len() < 40) {
            std::thread::sleep(Duration::from_millis(700));
            return self.once(window);
        }
        Ok(s)
    }
    fn once(&self, window: isize) -> std::result::Result<Seen, Blind> {
        self.nowhere.set(false);
        if !wins::exists(window) {
            return Err(Blind::Gone);
        }
        let mut look = head(window);
        // Asked before a single thing in it is.
        for w in std::iter::once(window).chain(belonging(window)) {
            if let Door::Shut(o) = door(&head(w)) {
                return Err(Blind::Shut(o));
            }
        }
        if wins::hung(window) {
            return Err(Blind::Hangs);
        }
        let mut found = Found::default();
        let mut roots = vec![window];
        self.tree(window, 0, &mut look, &mut found)?;
        let others = belonging(window);
        found.dark |= others.len() > DIALOGS;
        found.behind = true;
        // From the back to the front, so that the front one has the highest number.
        for w in others.into_iter().take(DIALOGS).rev() {
            roots.push(w);
            look.dialogs.push(wins::title(w));
            let layer = look.dialogs.len() as u32;
            found.dark |= self.tree(w, layer, &mut look, &mut found).is_err();
        }
        look.unread = std::mem::take(&mut found.unread);
        look.canvas = canvas(std::mem::take(&mut found.canvases));
        let mut things = HashMap::new();
        let (mut out, mut rest) = (vec![], vec![]);
        let mut labels = Labels::default();
        let cells = if in_excel(&look, &Thing { kind: Kind::Cell, ..Default::default() }) { super::excel::read(window, found.all.iter().filter(|(r, _, layer, _)| *layer == 0 && kind(r) == Some(Kind::Cell)).map(|(r, ..)| r.name.as_str())) } else { None };
        let (since, mut asked) = (Instant::now(), 0);
        for (r, e, layer, page) in found.all {
            let label = labels.of(&r, layer);
            look.others.extend(other(&r).map(|t| Thing { layer, page, ..t }));
            let Some(mut t) = thing(&r, page) else {
                rest.push((r, e, label));
                continue;
            };
            t.layer = layer;
            if in_excel(&look, &t) && !t.secret {
                let has = cells.as_ref().and_then(|c| c.cells.get(&t.name));
                of_table(&mut t, has);
            } else if t.kind.takes_text() && !t.secret && (r.value || r.text) {
                asked += 1;
                // What was not asked for is not empty: nobody knows it.
                t.more = asked > FIELDS || since.elapsed() > PATIENCE;
                if !t.more {
                    self.value(&e, &mut t, &r);
                }
            }
            if t.secret {
                t.value.clear();
            }
            if t.kind.takes_text() {
                // Its value is there already. What `t` says of itself is looked at in `may_picture`, but not the text in front of it.
                found.dark |= dark(&r, &label, || (!t.more).then(|| t.value.clone()));
            } else if t.kind != Kind::Link {
                rest.push((r, e.clone(), label));
            }
            things.insert(t.id.clone(), e);
            out.push(t);
        }
        if out.iter().any(|t| t.kind == Kind::Link) {
            // One that is not among them, or says nothing, stays empty: nobody knows where it leads.
            let to = self.links(&roots);
            for t in out.iter_mut().filter(|t| t.kind == Kind::Link) {
                t.link = to.get(&t.id).cloned().unwrap_or_default();
            }
        }
        on_disk(&mut look, window, &mut out);
        look.things = together(out);
        // Also where nothing could be said of its cells: what is written above them would still go into one of them.
        let table = in_excel(&look, &Thing { kind: Kind::Cell, ..Default::default() });
        look.book = cells.map(|c| c.book).or_else(|| table.then(|| super::excel::which(window)).flatten()).unwrap_or_default();
        // It could be any page, also one that is never read. Only a new tab is known for what it is, by the browser's own line.
        if found.nowhere && !empty_tab(&look) {
            self.nowhere.set(true);
            return Err(Blind::Shut(Own::Closed));
        }
        if found.nowhere {
            look.pages.insert(0, "about:newtab".into());
        }
        look.clip = copied();
        // Only where a picture could be taken it is worth asking for more.
        let few = pictured(&look).is_some();
        look.dark = found.dark
            || rest.iter().any(|(r, e, label)| {
                dark(r, label, || {
                    asked += 1;
                    if few && asked <= FIELDS && since.elapsed() <= PATIENCE * 2 { all_of(e, r) } else { None }
                })
            });
        if look.things.is_empty() && look.title.is_empty() {
            return Err(Blind::Nothing);
        }
        // The pages are known only now.
        if let Door::Shut(o) = door(&look) {
            return Err(Blind::Shut(o));
        }
        Ok(Seen { look, window, roots, things })
    }

    fn tree(&self, w: isize, layer: u32, look: &mut Look, out: &mut Found) -> std::result::Result<(), Blind> {
        let root = unsafe { self.ui.ElementFromHandleBuildCache(hwnd(w), &self.all) }.map_err(|e| if e.code().0 as u32 == UIA_E_TIMEOUT { Blind::Hangs } else { Blind::Nothing })?;
        self.walk(&root, layer, false, 0, look, out);
        Ok(())
    }
    fn walk(&self, e: &IUIAutomationElement, mut layer: u32, mut page: bool, deep: u32, look: &mut Look, out: &mut Found) {
        if too_much(deep, out.all.len()) {
            out.dark = true;
            return;
        }
        let r = raw(e);
        let kids = unsafe { e.GetCachedChildren() };
        // Nothing in it comes back as no list and no error.
        out.dark |= kids.as_ref().is_err_and(|e| e.code().is_err());
        let count = kids.as_ref().map_or(0, |k| unsafe { k.Length() }.unwrap_or(0));
        let is = page_of(&r, page, kids.as_ref().map_or_else(|e| e.code().is_ok(), |_| count == 0), || value(e));
        if left_out(&is, page) {
            // Nothing of it is read. Where it is stays known, so that nothing is done there either.
            out.nowhere |= is == Page::Nowhere && !page && !out.behind;
            out.dark = true;
            let t = Thing { place: r.place, id: r.id.clone(), layer, page: true, focused: r.focused || kids.is_ok_and(|k| holds_keys(&k, 0)), ..Default::default() };
            if t.focused || t.place.2 > t.place.0 && t.place.3 > t.place.1 {
                out.unread.push(t);
            }
            return;
        }
        if let Page::At(address) = is {
            // A page. Its value is its address, and what is in it was written by others.
            look.pages.push(address);
            page = true;
        } else if deep > 0 && in_front(&r, &look.class) {
            // A dialog or a menu that is no window of its own.
            look.dialogs.push(if r.kind == UIA_MenuControlTypeId.0 { String::new() } else { r.name.clone() });
            layer = look.dialogs.len() as u32;
        } else {
            for begin in ["Address: ", "العنوان: "] {
                if let (true, Some(at)) = (r.kind == UIA_ToolBarControlTypeId.0 && !page, r.name.strip_prefix(begin)) {
                    look.folder = at.to_string();
                }
            }
            if let Some(named) = could_be_canvas(&r, out.around).filter(|_| layer == 0 && !page) {
                out.canvases.push((Thing { name: r.name.clone(), place: r.place, id: r.id.clone(), ..Default::default() }, named));
            }
            out.all.push((r, e.clone(), layer, page));
        }
        let Ok(kids) = kids else { return };
        let before = out.around;
        out.around |= out.all.last().is_some_and(|(r, ..)| r.class == "MSPaintView");
        for i in 0..count {
            if let Ok(k) = unsafe { kids.GetElement(i) } {
                self.walk(&k, layer, page, deep + 1, look, out);
            }
        }
        out.around = before;
    }
    fn value(&self, e: &IUIAutomationElement, t: &mut Thing, r: &Raw) {
        // It may have become one since.
        if unsafe { e.CurrentIsPassword() }.map_or(true, |p| p.as_bool()) {
            t.secret = true;
            return;
        }
        let text = unsafe { e.GetCurrentPatternAs::<IUIAutomationTextPattern>(UIA_TextPatternId) }.ok();
        let whole = text.as_ref().and_then(|p| unsafe { p.DocumentRange().and_then(|d| d.GetText(VALUE as i32 + 1)) }.ok()).map(|v| v.to_string());
        let v = match (r.value.then(|| value(e)).flatten(), whole) {
            (Some(v), _) => v,
            (None, Some(v)) => v,
            (None, None) => {
                t.more = true;
                return;
            }
        };
        t.more = v.chars().count() > VALUE;
        t.value = v.chars().take(VALUE).collect::<String>().replace("\r\n", "\n").replace('\r', "\n");
        if t.kind != Kind::Combo {
            // An empty document ends with a break of its own.
            t.value = t.value.strip_suffix('\n').unwrap_or(&t.value).into();
        }
        if t.focused {
            t.marked = text.and_then(|p| unsafe {
                let s = p.GetSelection().ok()?;
                let mut any = false;
                for i in 0..s.Length().ok()? {
                    any |= !s.GetElement(i).and_then(|r| r.GetText(2)).ok()?.is_empty();
                }
                Some(any)
            });
        }
    }
    fn links(&self, roots: &[isize]) -> HashMap<Vec<i32>, String> {
        let mut to = HashMap::new();
        for w in roots {
            let found = unsafe { self.ui.ElementFromHandle(hwnd(*w)).and_then(|w| w.FindAllBuildCache(TreeScope_Descendants, &self.a_link, &self.links)) };
            let Ok(found) = found else { continue };
            for i in 0..unsafe { found.Length() }.unwrap_or(0).min(MOST as i32) {
                if let Ok(e) = unsafe { found.GetElement(i) } {
                    to.insert(runtime_id(&e), text_of(&e, UIA_ValueValuePropertyId));
                }
            }
        }
        to
    }
}
/// What the pages of a window say of themselves, for trying this out: how deep, whether they stand in another one, and of their
/// address only its beginning and its host. Nothing of what is on them.
pub fn pages(eyes: &Eyes, window: isize) -> Vec<String> {
    fn go(e: &IUIAutomationElement, inside: bool, deep: u32, out: &mut Vec<String>) {
        let r = raw(e);
        let kids = unsafe { e.GetCachedChildren() }.ok();
        let count = kids.as_ref().map_or(0, |k| unsafe { k.Length() }.unwrap_or(0));
        let mut page = inside;
        if r.kind == UIA_DocumentControlTypeId.0 {
            let v = if r.value { value(e) } else { None };
            let short = v.as_deref().map(|v| v.split(['?', '#']).next().unwrap_or("").splitn(4, '/').take(3).collect::<Vec<_>>().join("/"));
            let is = page_of(&r, inside, count == 0, || v.clone());
            out.push(format!("{deep:>3} {} inside {inside}, can say it {}, says {short:?}, parts {count}, so {}", r.engine, r.value, match &is {
                Page::No => "no page",
                Page::At(_) => "a page",
                Page::Nowhere => "one without an address",
            }));
            page |= matches!(is, Page::At(_));
        }
        for i in 0..count {
            if let Some(k) = kids.as_ref().and_then(|k| unsafe { k.GetElement(i) }.ok()) {
                go(&k, page, deep + 1, out);
            }
        }
    }
    let mut out = vec![];
    if let Ok(root) = unsafe { eyes.ui.ElementFromHandleBuildCache(hwnd(window), &eyes.all) } {
        go(&root, false, 0, &mut out);
    }
    out
}
/// Deeper, or more, is not looked at. Then what is there is not known.
fn too_much(deep: u32, things: usize) -> bool {
    deep > 90 || things > MOST
}
#[derive(Debug, PartialEq)]
enum Page {
    /// It is no page, or a part of the one around it.
    No,
    /// Empty: a tab with nothing in it yet.
    At(String),
    /// It is one, and does not say which.
    Nowhere,
}
/// `inside`: it stands in a page of which the address is known. `empty`: nothing is in it.
fn page_of(r: &Raw, inside: bool, empty: bool, address: impl FnOnce() -> Option<String>) -> Page {
    let web = matches!(r.engine.as_str(), "Chrome" | "Gecko" | "InternetExplorer");
    if r.kind != UIA_DocumentControlTypeId.0 || !web || inside && !r.value {
        return Page::No;
    }
    match if r.value { address() } else { None } {
        Some(a) if !a.trim().is_empty() => Page::At(a),
        Some(_) if empty => Page::At(String::new()),
        _ => Page::Nowhere,
    }
}
/// A part of a page that does not say whose it is, and one of the browser itself. `page`: it stands in a page that is known.
fn left_out(is: &Page, page: bool) -> bool {
    match is {
        Page::Nowhere => true,
        Page::At(a) => own_page(a, page),
        Page::No => false,
    }
}
/// Whether the keyboard is somewhere in there. Only that is asked.
fn holds_keys(kids: &IUIAutomationElementArray, deep: u32) -> bool {
    let count = unsafe { kids.Length() }.unwrap_or(0);
    deep < 60 && (0..count).filter_map(|i| unsafe { kids.GetElement(i) }.ok()).any(|k| yes(&k, UIA_HasKeyboardFocusPropertyId) || unsafe { k.GetCachedChildren() }.is_ok_and(|k| holds_keys(&k, deep + 1)))
}
/// A dialog or a menu that is no window of its own. Not the inner window in which a program from the Store has all that it shows.
fn in_front(r: &Raw, frame: &str) -> bool {
    let whole = frame == "ApplicationFrameWindow" && r.class == "Windows.UI.Core.CoreWindow";
    r.kind == UIA_WindowControlTypeId.0 && !whole || r.kind == UIA_MenuControlTypeId.0 || ["dialog", "alertdialog"].contains(&r.role.as_str())
}
/// The last text of each layer, which is what a field without a name is called: `called` in `core::pilot::list` for what is not in
/// the list too.
#[derive(Default)]
struct Labels(HashMap<u32, String>);
impl Labels {
    /// The label of this one, if it needs one. To be asked of each in its order.
    fn of(&mut self, r: &Raw, layer: u32) -> String {
        if r.kind == UIA_TextControlTypeId.0 {
            if !r.name.trim().is_empty() {
                self.0.insert(layer, r.name.clone());
            }
            return String::new();
        }
        let writes = kind(r).map_or(r.value || r.text, |k| k.takes_text());
        if writes && r.name.trim().is_empty() { self.0.get(&layer).cloned().unwrap_or_default() } else { String::new() }
    }
}
/// Whether this is a reason to take no picture, for what the list does not say: that it is switched off or of no kind that one
/// works with, that there is more in it than its name, or what stands in front of it. All of that can be seen on a picture.
fn dark(r: &Raw, label: &str, value: impl FnOnce() -> Option<String>) -> bool {
    let name = if r.name.trim().is_empty() { label } else { &r.name };
    r.secret || hides(&r.name) || secret_name(name) || (r.value || r.text) && value().is_none_or(|v| hides(&v) || both(name, &v))
}
/// All that stands in it. `None` when that is not known.
fn all_of(e: &IUIAutomationElement, r: &Raw) -> Option<String> {
    let text = || unsafe { e.GetCurrentPatternAs::<IUIAutomationTextPattern>(UIA_TextPatternId).and_then(|p| p.DocumentRange()).and_then(|d| d.GetText(VALUE as i32 + 1)) }.ok().map(|v| v.to_string());
    let v = r.value.then(|| value(e)).flatten().or_else(|| r.text.then(text).flatten())?;
    (v.chars().count() <= VALUE).then_some(v)
}

/// What can be told of a window without looking into it.
fn head(window: isize) -> Look {
    let (exe, class) = wins::whose(window);
    let mut r = RECT::default();
    let _ = unsafe { GetWindowRect(hwnd(window), &mut r) };
    let program = if exe.is_empty() { String::new() } else { wins::describe(&exe) };
    Look { program, exe, class, title: wins::title(window), place: (r.left, r.top, r.right, r.bottom), ..Default::default() }
}
/// Whether this window and all that belongs to it may be read, by what can be told without looking into it.
pub fn open(window: isize) -> bool {
    std::iter::once(window).chain(belonging(window)).all(|w| door(&head(w)) == Door::Open)
}
/// The windows of this program that stand for themselves.
pub fn windows_of(pid: u32) -> Vec<isize> {
    let mut v = visible();
    v.retain(|w| wins::pid(hwnd(*w)) == pid && wins::root_owner(*w) == *w && !small(*w) && !wins::title(*w).is_empty());
    v
}
/// The window that has come in the place of the one that is gone: one that was not there before, and the only one or the one in front.
pub fn successor(before: &[isize], now: &[isize], front: isize) -> Option<isize> {
    let new: Vec<isize> = now.iter().copied().filter(|w| !before.contains(w)).collect();
    match new.as_slice() {
        [one] => Some(*one),
        v => v.contains(&front).then_some(front),
    }
}
/// The dialogs, menus and open lists of this window, the front one first.
pub fn belonging(window: isize) -> Vec<isize> {
    let mut v = visible();
    let pid = wins::pid(hwnd(window));
    v.retain(|w| {
        let menu = || wins::pid(hwnd(*w)) == pid && ["#32768", "ComboLBox", "Xaml_WindowedPopupClass", "Net UI Tool Window", "Net UI Tool Window Layered"].contains(&wins::whose(*w).1.as_str());
        *w != window && (wins::root_owner(*w) == wins::root_owner(window) && !small(*w) || menu())
    });
    v
}
fn visible() -> Vec<isize> {
    unsafe extern "system" fn add(h: HWND, l: LPARAM) -> BOOL {
        unsafe {
            if IsWindowVisible(h).as_bool() {
                (*(l.0 as *mut Vec<isize>)).push(id(h));
            }
            true.into()
        }
    }
    let mut v: Vec<isize> = vec![];
    unsafe {
        let _ = EnumWindows(Some(add), LPARAM(&mut v as *mut _ as isize));
    }
    v
}
/// Hints and shadows.
fn small(w: isize) -> bool {
    let mut r = RECT::default();
    let _ = unsafe { GetWindowRect(hwnd(w), &mut r) };
    r.right - r.left < 24 || r.bottom - r.top < 16 || wins::whose(w).1 == "tooltips_class32"
}

fn property(e: &IUIAutomationElement, p: UIA_PROPERTY_ID) -> Option<VARIANT> {
    unsafe { e.GetCachedPropertyValue(p) }.ok()
}
fn text_of(e: &IUIAutomationElement, p: UIA_PROPERTY_ID) -> String {
    property(e, p).and_then(|v| windows::core::BSTR::try_from(&v).ok()).map(|b| b.to_string()).unwrap_or_default()
}
fn yes(e: &IUIAutomationElement, p: UIA_PROPERTY_ID) -> bool {
    property(e, p).is_some_and(|v| bool::try_from(&v).unwrap_or(false))
}
fn number(e: &IUIAutomationElement, p: UIA_PROPERTY_ID) -> Option<i32> {
    property(e, p).and_then(|v| i32::try_from(&v).ok())
}
pub(super) fn runtime_id(e: &IUIAutomationElement) -> Vec<i32> {
    unsafe {
        let Ok(a) = e.GetRuntimeId() else { return vec![] };
        if a.is_null() {
            return vec![];
        }
        let mut v = vec![];
        if let (Ok(from), Ok(to)) = (SafeArrayGetLBound(a, 1), SafeArrayGetUBound(a, 1)) {
            for i in from..=to.min(from + 63) {
                let mut x = 0i32;
                if SafeArrayGetElement(a, &i, &mut x as *mut _ as _).is_ok() {
                    v.push(x);
                }
            }
        }
        let _ = SafeArrayDestroy(a);
        v
    }
}
fn raw(e: &IUIAutomationElement) -> Raw {
    let r = unsafe { e.CachedBoundingRectangle() }.unwrap_or_default();
    Raw {
        kind: unsafe { e.CachedControlType() }.map_or(0, |k| k.0),
        name: text_of(e, UIA_NamePropertyId),
        class: text_of(e, UIA_ClassNamePropertyId),
        engine: text_of(e, UIA_FrameworkIdPropertyId),
        role: text_of(e, UIA_AriaRolePropertyId),
        sort: text_of(e, UIA_ItemTypePropertyId),
        place: (r.left, r.top, r.right, r.bottom),
        enabled: yes(e, UIA_IsEnabledPropertyId),
        focused: yes(e, UIA_HasKeyboardFocusPropertyId),
        // What cannot be told is one.
        secret: property(e, UIA_IsPasswordPropertyId).is_none_or(|v| bool::try_from(&v).unwrap_or(true)),
        invoke: yes(e, UIA_IsInvokePatternAvailablePropertyId),
        toggle: yes(e, UIA_IsTogglePatternAvailablePropertyId).then(|| number(e, UIA_ToggleToggleStatePropertyId)).flatten(),
        selects: yes(e, UIA_IsSelectionItemPatternAvailablePropertyId),
        chosen: yes(e, UIA_SelectionItemIsSelectedPropertyId),
        expands: yes(e, UIA_IsExpandCollapsePatternAvailablePropertyId) && number(e, UIA_ExpandCollapseExpandCollapseStatePropertyId) != Some(3),
        value: yes(e, UIA_IsValuePatternAvailablePropertyId),
        text: yes(e, UIA_IsTextPatternAvailablePropertyId),
        grid: yes(e, UIA_IsGridItemPatternAvailablePropertyId),
        window: unsafe { e.CachedNativeWindowHandle() }.map_or(0, id),
        id: runtime_id(e),
    }
}
/// Which one it is, and whether a click there is for it, asked right now.
fn now(e: &IUIAutomationElement) -> (Vec<i32>, bool) {
    let is = |p: UIA_PROPERTY_ID| unsafe { e.GetCurrentPropertyValue(p) }.is_ok_and(|v| bool::try_from(&v).unwrap_or(false));
    let state = |p: UIA_PROPERTY_ID| unsafe { e.GetCurrentPropertyValue(p) }.ok().and_then(|v| i32::try_from(&v).ok());
    // What does not say what it is could be anything.
    let r = unsafe { e.CurrentControlType() }.map(|k| Raw {
        kind: k.0,
        invoke: is(UIA_IsInvokePatternAvailablePropertyId),
        toggle: is(UIA_IsTogglePatternAvailablePropertyId).then(|| state(UIA_ToggleToggleStatePropertyId).unwrap_or(0)),
        selects: is(UIA_IsSelectionItemPatternAvailablePropertyId),
        expands: is(UIA_IsExpandCollapsePatternAvailablePropertyId) && state(UIA_ExpandCollapseExpandCollapseStatePropertyId) != Some(3),
        grid: is(UIA_IsGridItemPatternAvailablePropertyId),
        ..Default::default()
    });
    (runtime_id(e), r.map_or(true, |r| takes_a_click(&r)))
}
/// Whether a click ends here and goes no further out: it can be used, or it does something, whatever it says that it is and also
/// without a name.
fn takes_a_click(r: &Raw) -> bool {
    kind(r).is_some_and(Kind::usable) || r.invoke || r.toggle.is_some() || r.selects || r.expands
}
/// One of those that is not in the list, or not as something that can be used.
fn other(r: &Raw) -> Option<Thing> {
    if !takes_a_click(r) || !r.enabled || thing(r, false).is_some_and(|t| t.kind.usable()) {
        return None;
    }
    // Never as something that the list would have had.
    let kind = if kind(r) == Some(Kind::Image) { Kind::Image } else { Kind::Text };
    Some(Thing { kind, name: r.name.clone(), place: r.place, id: r.id.clone(), ..Default::default() })
}
/// The first on the way outwards that can be used gets the click. It has to be one of these, and with none of them there must be
/// none. `on`: this one has to be on the way too.
fn hits(way: &[(Vec<i32>, bool)], of: &[Vec<i32>], on: &[i32]) -> bool {
    let right = match way.iter().find(|(_, usable)| *usable) {
        Some((id, _)) => !id.is_empty() && of.contains(id),
        None => of.is_empty(),
    };
    right && (on.is_empty() || way.iter().any(|(id, _)| id == on))
}
/// Whether this could be what is drawn on, and whether it says so. `around`: it is in the part of Paint for that, where the canvas is
/// a window of its own.
fn could_be_canvas(r: &Raw, around: bool) -> Option<bool> {
    let area = [UIA_PaneControlTypeId, UIA_CustomControlTypeId, UIA_GroupControlTypeId, UIA_ImageControlTypeId].contains(&UIA_CONTROLTYPE_ID(r.kind));
    // "Using Pencil tool on Canvas", and never "Canvas size".
    let name = r.name.trim().to_lowercase();
    let named = name == "canvas" || name.ends_with(" canvas");
    (area && r.enabled && !r.id.is_empty() && r.place.2 > r.place.0 && r.place.3 > r.place.1 && (named || around && r.window != 0)).then_some(named)
}
/// The one of them that it is: the innermost. With two beside each other nobody knows.
fn canvas(all: Vec<(Thing, bool)>) -> Option<Thing> {
    let sure = all.iter().any(|(_, named)| *named);
    let mut v: Vec<Thing> = all.into_iter().filter(|(_, named)| *named == sure).map(|(t, _)| t).collect();
    let within = |a: &Thing, b: &Thing| a.place.0 >= b.place.0 && a.place.1 >= b.place.1 && a.place.2 <= b.place.2 && a.place.3 <= b.place.3;
    let last = v.pop()?;
    v.iter().all(|t| within(&last, t)).then_some(last)
}
/// The value right now, however long it is.
pub fn value(e: &IUIAutomationElement) -> Option<String> {
    unsafe { e.GetCurrentPatternAs::<IUIAutomationValuePattern>(UIA_ValuePatternId).and_then(|p| p.CurrentValue()) }.ok().map(|v| v.to_string())
}

#[allow(non_upper_case_globals)]
fn kind(r: &Raw) -> Option<Kind> {
    Some(match UIA_CONTROLTYPE_ID(r.kind) {
        UIA_ButtonControlTypeId | UIA_SplitButtonControlTypeId | UIA_HeaderItemControlTypeId => Kind::Button,
        UIA_HyperlinkControlTypeId => Kind::Link,
        UIA_EditControlTypeId | UIA_SpinnerControlTypeId => Kind::Edit,
        UIA_DocumentControlTypeId => Kind::Document,
        UIA_CheckBoxControlTypeId => Kind::Checkbox,
        UIA_RadioButtonControlTypeId => Kind::Radio,
        UIA_TabItemControlTypeId => Kind::Tab,
        UIA_MenuItemControlTypeId => Kind::MenuItem,
        UIA_ListItemControlTypeId => Kind::ListItem,
        UIA_TreeItemControlTypeId => Kind::TreeItem,
        UIA_ComboBoxControlTypeId => Kind::Combo,
        UIA_SliderControlTypeId => Kind::Slider,
        UIA_DataItemControlTypeId => Kind::Cell,
        UIA_ImageControlTypeId => Kind::Image,
        UIA_TextControlTypeId => Kind::Text,
        // A program that says of its own parts only that they are some.
        _ if r.grid => Kind::Cell,
        _ if r.invoke && !r.name.trim().is_empty() => Kind::Button,
        _ => return None,
    })
}
fn thing(r: &Raw, page: bool) -> Option<Thing> {
    let kind = kind(r)?;
    if !r.enabled || r.place.2 <= r.place.0 || r.place.3 <= r.place.1 {
        return None;
    }
    // What has no name cannot be judged and cannot be spoken of. A field is known by what is in it.
    if r.name.trim().is_empty() && !kind.takes_text() {
        return None;
    }
    let chooses = matches!(kind, Kind::ListItem | Kind::TreeItem | Kind::Tab | Kind::Radio | Kind::Cell);
    let does = match () {
        _ if r.selects && chooses => Does::Selects,
        _ if r.expands => Does::Opens,
        _ => Does::Unknown,
    };
    let on = match r.toggle {
        Some(s) => Some(s == 1),
        None if r.selects && chooses => Some(r.chosen),
        None => None,
    };
    let lines = !page && (kind == Kind::Document || kind == Kind::Edit && r.window != 0 && r.class.to_lowercase().contains("edit") && unsafe { GetWindowLongW(hwnd(r.window), GWL_STYLE) } & 4 != 0);
    Some(Thing { kind, name: r.name.clone(), on, secret: r.secret, focused: r.focused, sort: r.sort.clone(), place: r.place, page, does, lines, id: r.id.clone(), ..Default::default() })
}

// The disk.

/// What this path really is.
pub fn real(path: &str) -> Option<Real> {
    let p = Path::new(path);
    // Links are followed: what counts is where it leads.
    let m = std::fs::metadata(p).ok()?;
    if m.is_dir() {
        let at = std::fs::canonicalize(p).map(|c| c.to_string_lossy().trim_start_matches(r"\\?\").to_string()).unwrap_or_default();
        return Some(Real::Folder(at));
    }
    let name = p.file_name()?.to_string_lossy().into_owned();
    let name = name.trim_end_matches(['.', ' ']);
    Some(Real::File(name.rsplit_once('.').map_or(String::new(), |(_, e)| e.to_lowercase())))
}
fn on_disk(look: &mut Look, window: isize, things: &mut [Thing]) {
    // A path that somebody has written, only where it is on one of the drives here: asking another computer would tell it of us.
    let ask = |t: &Thing| t.kind.takes_text() && !t.secret && !t.more && !t.page && t.focused | (t.layer > 0) && drive(t.value.trim());
    for t in things.iter_mut().filter(|t| ask(t)) {
        t.real = real(t.value.trim());
    }
    let explorer = look.exe.to_lowercase().ends_with(r"\explorer.exe") && look.class == "CabinetWClass";
    if !explorer {
        return;
    }
    let Some((folder, files, count)) = shown_files(window) else { return };
    (look.folder, look.marked) = (folder, count);
    let mut rows: Vec<Thing> = vec![];
    let mut marked = Marked::None;
    for t in things.iter_mut().filter(|t| t.layer == 0 && t.kind == Kind::ListItem) {
        // Two that are shown the same, and are not: then it is not known which one this is.
        let same: Vec<&String> = files.iter().filter(|(n, _)| *n == t.name).map(|(_, p)| p).collect();
        let is: Vec<Option<Real>> = same.iter().map(|p| real(p)).collect();
        t.real = match is.as_slice() {
            [] => None,
            [one] => one.clone(),
            [Some(Real::File(a)), rest @ ..] if rest.iter().all(|r| *r == Some(Real::File(a.clone()))) => is[0].clone(),
            _ => None,
        };
        if t.on == Some(true) {
            marked = marked.and(&t.real);
        }
        rows.push(t.clone());
    }
    for t in things.iter_mut().filter(|t| t.layer == 0 && t.kind == Kind::Edit && !t.focused && !t.more) {
        t.real = of_row(t, &rows);
    }
    marked = marked.of(count);
    let items: Vec<Thing> = things.iter().filter(|t| t.layer == 0 && t.kind == Kind::ListItem).cloned().collect();
    for t in things.iter_mut().filter(|t| t.layer == 0 && t.kind == Kind::Edit && t.focused && t.real.is_none()) {
        t.real = named_by(t, &items, &marked, || {
            let mut same = files.iter().filter(|(n, _)| *n == t.value);
            match (same.next(), same.next()) {
                (Some((_, p)), None) => real(p),
                _ => None,
            }
        });
    }
}
/// What stands in a cell of Excel, and what it shows. What it shows alone says nothing of a formula, so without the rest nothing of it is
/// known.
fn of_table(t: &mut Thing, has: Option<&(String, String)>) {
    let short = |v: &str| v.chars().take(VALUE).collect::<String>();
    (t.value, t.more, t.shown) = has.map_or((String::new(), true, String::new()), |(v, s)| (short(v), v.chars().count() > VALUE, short(s)));
}
/// What a name belongs to that stands in the row of one of the files: the one row that it lies in, if that is called the same.
fn of_row(t: &Thing, rows: &[Thing]) -> Option<Real> {
    let within = |a: &Thing, b: &Thing| a.place.0 >= b.place.0 && a.place.1 >= b.place.1 && a.place.2 <= b.place.2 && a.place.3 <= b.place.3;
    let mut it = rows.iter().filter(|r| within(t, r));
    match (it.next(), it.next()) {
        (Some(r), None) if r.name == t.value && !t.value.is_empty() => r.real.clone(),
        _ => None,
    }
}
/// What is marked among the files.
#[derive(Clone, Debug, PartialEq)]
enum Marked {
    None,
    Known(Real),
    /// One, and nobody knows what it is.
    Unknown,
    Several,
}
impl Marked {
    /// One more is marked.
    fn and(self, real: &Option<Real>) -> Marked {
        match (self, real) {
            (Marked::None, Some(r)) => Marked::Known(r.clone()),
            (Marked::None, None) => Marked::Unknown,
            _ => Marked::Several,
        }
    }
    /// The shell knows of those too that are not in sight. Where it does not say how many there are, it can be any number.
    fn of(self, count: Option<usize>) -> Marked {
        match count {
            Some(0) => self,
            Some(1) if self != Marked::None => self,
            _ => Marked::Several,
        }
    }
}
/// What gets its name in this field: the one thing that is marked. Only where nothing is marked it is what lies under the field, or the
/// one that is called what stands in it still. With several of them all get the name, and then nobody knows.
fn named_by(t: &Thing, items: &[Thing], marked: &Marked, called: impl FnOnce() -> Option<Real>) -> Option<Real> {
    let (x, y) = ((t.place.0 + t.place.2) / 2, (t.place.1 + t.place.3) / 2);
    let under: Vec<&Thing> = items.iter().filter(|i| (i.place.0..i.place.2).contains(&x) && (i.place.1..i.place.3).contains(&y)).collect();
    match (marked, under.as_slice()) {
        (Marked::Several | Marked::Unknown, _) => None,
        // The field lies over another one than the one that is marked.
        (Marked::Known(_), [i]) if i.on != Some(true) => None,
        (Marked::Known(r), _) => Some(r.clone()),
        (Marked::None, [i]) => i.real.clone(),
        (Marked::None, []) => called(),
        (Marked::None, _) => None,
    }
}
/// The folder in this window, the name and path of all that is in it, and how many of them are marked, from the shell.
fn shown_files(window: isize) -> Shown {
    // `GetWindow` of another program is refused (0x8001010D) in the apartment that Pilot works in, so this has a thread of its own.
    let own = std::thread::Builder::new().name("shown files".into()).spawn(move || unsafe {
        CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok().ok()?;
        let out = shown_here(window);
        CoUninitialize();
        out
    });
    own.ok()?.join().ok()?
}
type Shown = Option<(String, Vec<(String, String)>, Option<usize>)>;
fn shown_here(window: isize) -> Shown {
    unsafe {
        let all: IShellWindows = CoCreateInstance(&ShellWindows, None, CLSCTX_ALL).ok()?;
        let mut views = vec![];
        for i in 0..all.Count().ok()?.min(64) {
            let Ok(b) = all.Item(&VARIANT::from(i)).and_then(|d| d.cast::<IServiceProvider>()).and_then(|s| s.QueryService::<IShellBrowser>(&SID_STopLevelBrowser)) else { continue };
            // Every tab is one. Only the one in front can be seen.
            let Ok(tab) = b.GetWindow() else { continue };
            if id(GetAncestor(tab, GA_ROOT)) == window && IsWindowVisible(tab).as_bool() {
                views.push(b.QueryActiveShellView().ok()?);
            }
        }
        let [view] = views.as_slice() else { return None };
        let view: IFolderView = view.cast().ok()?;
        let list = view.GetFolder::<IPersistFolder2>().ok()?.GetCurFolder().ok()?;
        let mut b = [0u16; 1024];
        let there = SHGetPathFromIDListEx(list, &mut b, GPFIDL_DEFAULT).as_bool();
        CoTaskMemFree(Some(list as _));
        let folder = if there { crate::util::text(&b) } else { String::new() };
        let marked = view.ItemCount(SVGIO_SELECTION).ok().and_then(|n| usize::try_from(n).ok());
        if view.ItemCount(SVGIO_ALLVIEW).ok()? > FILES {
            return Some((folder, vec![], marked));
        }
        let mut files = vec![];
        if let Ok(items) = view.Items::<IShellItemArray>(SVGIO_ALLVIEW) {
            for i in 0..items.GetCount().unwrap_or(0) {
                let Ok(item) = items.GetItemAt(i) else { continue };
                let name = item.GetDisplayName(SIGDN_NORMALDISPLAY).map(crate::util::take);
                // Something without a path is no file, and stays unknown.
                let path = item.GetDisplayName(SIGDN_FILESYSPATH).map(crate::util::take).unwrap_or_default();
                if let Ok(name) = name {
                    files.push((name, path));
                }
            }
        }
        Some((folder, files, marked))
    }
}

// What was copied.

thread_local! {
    static COPIED: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
}
/// A key of ours was to copy something in this window. `before`: the number of the clipboard right before that key. Only when
/// there is something new on it, and from that very program, it is ours. Else it is his, and pasting it is asked about.
pub fn copied_now(before: u32, window: isize) {
    let after = clipboard::turn();
    let from = wins::pid(hwnd(clipboard::owner()));
    COPIED.set(if clipboard::turn() == after { ours(before, after, from, wins::pid(hwnd(window))) } else { 0 });
}
fn ours(before: u32, after: u32, from: u32, program: u32) -> u32 {
    if before != 0 && after != 0 && after != before && from != 0 && from == program { after } else { 0 }
}
fn copied() -> Option<Clip> {
    (COPIED.get() != 0 && COPIED.get() == clipboard::turn()).then(|| {
        let (text, more) = clipboard::plain();
        Clip { text, more }
    })
}

/// The window with this title in front of all others that have it, for trying this out.
pub fn titled(part: &str) -> Option<isize> {
    let low = part.to_lowercase();
    wins::Lister::default().list().into_iter().find(|w| w.title.to_lowercase().contains(&low)).map(|w| w.hwnd)
}
/// The program behind this window, by its path.
pub fn exe(window: isize) -> String {
    process_path(wins::pid(hwnd(window))).unwrap_or_default()
}


#[cfg(test)]
mod tests {
    use super::*;

    fn a(kind: UIA_CONTROLTYPE_ID, name: &str) -> Raw {
        Raw { kind: kind.0, name: name.into(), place: (0, 0, 10, 10), enabled: true, ..Default::default() }
    }
    #[test]
    fn only_what_can_be_used() {
        assert!(thing(&a(UIA_ButtonControlTypeId, "Save"), false).is_some());
        assert!(thing(&a(UIA_ButtonControlTypeId, " "), false).is_none(), "nobody can judge it");
        assert!(thing(&a(UIA_EditControlTypeId, ""), false).is_some());
        assert!(thing(&Raw { enabled: false, ..a(UIA_ButtonControlTypeId, "Save") }, false).is_none());
        assert!(thing(&Raw { place: (0, 0, 0, 0), ..a(UIA_ButtonControlTypeId, "Save") }, false).is_none());
        assert!(thing(&a(UIA_PaneControlTypeId, "x"), false).is_none());
        assert_eq!(thing(&Raw { invoke: true, ..a(UIA_CustomControlTypeId, "x") }, false).unwrap().kind, Kind::Button);
    }
    #[test]
    fn a_part_that_is_left_out() {
        // Whether the whole window is shut for it is decided by where it is.
        for inside in [false, true] {
            assert!(left_out(&Page::Nowhere, inside) && !left_out(&Page::No, inside) && !left_out(&Page::At("https://a.com/".into()), inside));
        }
        assert!(left_out(&Page::At("chrome-untrusted://new-tab-takeover/".into()), true) && !left_out(&Page::At("chrome://settings/".into()), false));
    }
    #[test]
    fn the_inner_window_of_a_program_is_no_dialog() {
        let r = |kind, class: &str| Raw { class: class.into(), ..a(kind, "Settings") };
        assert!(!in_front(&r(UIA_WindowControlTypeId, "Windows.UI.Core.CoreWindow"), "ApplicationFrameWindow"));
        assert!(in_front(&r(UIA_WindowControlTypeId, "Popup"), "ApplicationFrameWindow") && in_front(&r(UIA_WindowControlTypeId, "Windows.UI.Core.CoreWindow"), "x"));
        assert!(in_front(&r(UIA_MenuControlTypeId, ""), "x") && !in_front(&r(UIA_PaneControlTypeId, ""), "x"));
        assert!(in_front(&Raw { role: "alertdialog".into(), ..r(UIA_PaneControlTypeId, "") }, "x"));
    }
    #[test]
    fn what_the_box_for_a_name_belongs_to() {
        let txt = || Some(Real::File("txt".into()));
        let folder = || Some(Real::Folder("C:\\x\\New folder".into()));
        let field = Thing { place: (10, 10, 50, 20), kind: Kind::Edit, ..Default::default() };
        let item = |x: i32, on: bool, real: Option<Real>| Thing { place: (x, 0, x + 60, 30), kind: Kind::ListItem, on: Some(on), real, ..Default::default() };
        let all = |of: &[Thing]| of.iter().filter(|t| t.on == Some(true)).fold(Marked::None, |m, t| m.and(&t.real));
        let by = |of: &[Thing]| named_by(&field, of, &all(of), txt);
        // The one that is marked, wherever it is said to be.
        assert_eq!(by(&[item(0, true, folder())]), folder());
        assert_eq!(by(&[item(500, true, folder())]), folder());
        assert_eq!(by(&[item(0, false, txt()), item(500, true, folder())]), None, "it lies over another one");
        // Nothing is marked: what lies under it, and else what is called so.
        assert_eq!((by(&[item(0, false, folder())]), by(&[item(0, false, None)]), by(&[item(500, false, folder())]), by(&[])), (folder(), None, txt(), txt()));
        // Several are marked, or one that nobody knows: neither its place nor its name says it then.
        assert_eq!(by(&[item(0, true, folder()), item(500, true, txt())]), None);
        assert_eq!(by(&[item(0, true, folder()), item(500, true, None)]), None);
        assert_eq!((by(&[item(0, true, None)]), by(&[item(500, true, None)])), (None, None));
        assert_eq!(named_by(&field, &[item(0, false, folder())], &Marked::Several, txt), None);
        // The shell knows better how many there are, and where it does not say so nobody does.
        let one = || Marked::Known(Real::File("txt".into()));
        assert_eq!((one().of(Some(1)), one().of(Some(2)), one().of(None)), (one(), Marked::Several, Marked::Several));
        assert_eq!((Marked::None.of(Some(0)), Marked::None.of(Some(1)), Marked::None.of(None), Marked::Unknown.of(Some(1))), (Marked::None, Marked::Several, Marked::Several, Marked::Unknown));
        // A window that could not be asked says so.
        assert_eq!(Look::default().marked, None);
    }
    #[test]
    fn a_page_that_does_not_say_which_one() {
        let d = Raw { engine: "Chrome".into(), value: true, ..a(UIA_DocumentControlTypeId, "x") };
        let at = |r: &Raw, inside, empty, v: Option<&str>| page_of(r, inside, empty, || v.map(String::from));
        assert_eq!(at(&d, false, false, Some("https://a.com/")), Page::At("https://a.com/".into()));
        for inside in [false, true] {
            assert_eq!(at(&d, inside, false, None), Page::Nowhere);
            assert_eq!(at(&d, inside, true, None), Page::Nowhere);
            assert_eq!(at(&d, inside, false, Some(" ")), Page::Nowhere, "there is something in it");
            assert_eq!(at(&d, inside, true, Some("")), Page::At(String::new()), "a blank tab");
        }
        // One that cannot even be asked. Inside of a page it is a part of that.
        let mute = Raw { value: false, ..d.clone() };
        assert_eq!((at(&mute, false, false, None), at(&mute, true, false, None)), (Page::Nowhere, Page::No));
        assert_eq!(at(&Raw { engine: "Win32".into(), ..d.clone() }, false, false, None), Page::No, "Notepad");
        assert_eq!(at(&Raw { kind: UIA_PaneControlTypeId.0, ..d }, false, false, None), Page::No);
    }
    #[test]
    fn what_is_not_in_the_list_can_still_be_seen() {
        let card = "4111 1111 1111 1111";
        let pane = a(UIA_PaneControlTypeId, "x");
        let no = |r: &Raw| dark(r, "", || panic!("it has none"));
        assert!(!no(&pane));
        for r in [Raw { secret: true, enabled: false, ..a(UIA_EditControlTypeId, "") }, Raw { secret: true, ..pane.clone() }, Raw { enabled: false, ..a(UIA_EditControlTypeId, "PIN") }, a(UIA_GroupControlTypeId, card), a(UIA_CustomControlTypeId, "Your login code is 482913")] {
            assert!(thing(&Raw { invoke: false, ..r.clone() }, false).is_none() && no(&r), "{r:?}");
        }
        for r in [Raw { value: true, enabled: false, ..a(UIA_EditControlTypeId, "Your code") }, Raw { text: true, name: "Your code".into(), ..pane }] {
            assert!(!dark(&r, "", || Some("milk".into())));
            for v in [None, Some(card), Some("482913")] {
                assert!(dark(&r, "", || v.map(String::from)), "{v:?}");
            }
        }
        // One that is in the list, and has more in it than the list says: a text and a row of a list.
        for k in [UIA_TextControlTypeId, UIA_ListItemControlTypeId] {
            for r in [Raw { value: true, ..a(k, "Card") }, Raw { text: true, ..a(k, "Card") }] {
                assert!(thing(&r, false).is_some_and(|t| !t.more && t.value.is_empty() && !t.kind.takes_text()));
                assert!(dark(&r, "", || Some(card.into())) && dark(&r, "", || None) && !dark(&r, "", || Some("Card".into())), "{r:?}");
            }
        }
        // They are all asked, but for the links, whose value is only where they lead.
        let look = include_str!("see.rs").split("fn once(").nth(1).unwrap().split("fn tree(").next().unwrap();
        assert!(look.contains("} else if t.kind != Kind::Link {\n                rest.push((r, e.clone(), label));") && look.contains("found.dark |= dark(&r, &label,"));
        // Where the walk through the window ends, it is not known what comes.
        assert!(!too_much(90, MOST) && too_much(91, 0) && too_much(0, MOST + 1));
    }
    #[test]
    fn a_click_is_for_what_windows_says_is_there() {
        let (text, button, list, pane) = ((vec![1], false), (vec![2], true), (vec![3], true), (vec![4], false));
        let way = [text.clone(), button, list.clone(), pane.clone()];
        let hits = |way: &[(Vec<i32>, bool)], of: &[Vec<i32>]| super::hits(way, of, &[]);
        assert!(hits(&way, &[vec![2]]) && hits(&way, &[vec![9], vec![2]]));
        // The one around it, another one, or nothing at all was judged.
        assert!(!hits(&way, &[vec![3]]) && !hits(&way, &[vec![9]]) && !hits(&way, &[]) && !hits(&way, &[vec![1]]));
        assert!(hits(&[text.clone(), pane.clone()], &[]) && !hits(&[text.clone(), pane.clone()], &[vec![2]]));
        // For a drag it has to be the canvas, and not only nothing that can be used.
        assert!(super::hits(&[text.clone(), pane.clone()], &[], &[4]) && !super::hits(&[text.clone(), pane.clone()], &[], &[5]) && !super::hits(&way, &[], &[4]));
        // What does something is where it ends, though it says that it is a picture or has no name. It is not the one around it.
        let some = |r: Raw, id: i32| (vec![id], takes_a_click(&r));
        let item = || some(a(UIA_ListItemControlTypeId, "Milk"), 5);
        for r in [
            Raw { invoke: true, ..a(UIA_ImageControlTypeId, "Remove") },
            Raw { invoke: true, ..a(UIA_GroupControlTypeId, "") },
            Raw { toggle: Some(0), ..a(UIA_TextControlTypeId, "") },
            Raw { selects: true, ..a(UIA_PaneControlTypeId, "") },
            Raw { expands: true, ..a(UIA_CustomControlTypeId, "") },
        ] {
            assert!(!hits(&[some(r.clone(), 6), item()], &[vec![5]]), "{r:?}");
            // And it was known before, so that he was asked about that one.
            assert_eq!(other(&r).unwrap().name, r.name);
        }
        assert!(hits(&[some(a(UIA_ImageControlTypeId, "Milk"), 6), some(a(UIA_GroupControlTypeId, ""), 7), item()], &[vec![5]]));
        assert!(other(&a(UIA_ImageControlTypeId, "Milk")).is_none() && other(&a(UIA_ListItemControlTypeId, "Milk")).is_none());
        assert!(other(&a(UIA_ButtonControlTypeId, " ")).is_some(), "a button without a name");
        // One that does not say which one it is is never the right one.
        assert!(!hits(&[(vec![], true)], &[vec![]]) && !hits(&[(vec![], true), list], &[vec![3]]));
    }
    #[test]
    fn a_cell_of_which_only_the_screen_is_known_is_not_known() {
        let mut t = Thing { value: "10".into(), ..Default::default() };
        of_table(&mut t, None);
        assert_eq!((t.value.as_str(), t.more), ("", true));
        of_table(&mut t, Some(&("=B1*2".into(), "10".into())));
        assert_eq!((t.value.as_str(), t.more, t.shown.as_str()), ("=B1*2", false, "10"));
        // And the way of a screen reader is never asked for it.
        let look = include_str!("see.rs").split("fn once(").nth(1).unwrap().split("fn tree(").next().unwrap();
        assert!(look.find("of_table(&mut t,").unwrap() < look.find("self.value(&e, &mut t, &r)").unwrap());
    }
    #[test]
    fn a_name_belongs_to_the_row_it_lies_in() {
        let row = |n: &str, y: i32| Thing { name: n.into(), place: (0, y, 100, y + 10), real: Some(Real::Folder(n.into())), ..Default::default() };
        let rows = [row("Work", 0), row("New folder", 10)];
        let name = |v: &str, y: i32| Thing { value: v.into(), place: (2, y + 1, 50, y + 9), ..Default::default() };
        assert_eq!(of_row(&name("New folder", 10), &rows), Some(Real::Folder("New folder".into())));
        // It says something else than the row, it lies in none or over two of them, or two rows lie over each other.
        assert_eq!((of_row(&name("New folder", 0), &rows), of_row(&name("Work", 30), &rows), of_row(&name("Work", 5), &rows)), (None, None, None));
        assert_eq!(of_row(&name("Work", 0), &[row("Work", 0), row("Work", 0)]), None);
        assert_eq!(of_row(&name("", 0), &[row("", 0)]), None);
    }
    #[test]
    fn the_window_that_comes_after_one() {
        assert_eq!((successor(&[1, 2], &[2, 3], 9), successor(&[1, 2], &[2, 3, 4], 4)), (Some(3), Some(4)));
        // An older one of his is never gone to, also where it is the one in front.
        assert_eq!((successor(&[1, 2], &[2], 2), successor(&[1, 2], &[2, 3, 4], 2), successor(&[1], &[], 0)), (None, None, None));
    }
    #[test]
    fn the_canvas_is_told_from_the_rest() {
        let area = |id: i32, name: &str, class: &str, place| Raw { id: vec![id], class: class.into(), window: 5, place, ..a(UIA_PaneControlTypeId, name) };
        let (view, inner) = (area(1, "", "MSPaintView", (0, 0, 100, 100)), area(2, "", "Afx:1", (5, 5, 60, 60)));
        assert_eq!((could_be_canvas(&inner, true), could_be_canvas(&inner, false), could_be_canvas(&view, false)), (Some(false), None, None));
        let named = |n: &str| could_be_canvas(&area(3, n, "", (0, 0, 9, 9)), false);
        assert_eq!((named("Using Pencil tool on Canvas"), named("Canvas"), named("Canvas size 100 x 100px"), named("Canvases")), (Some(true), Some(true), None, None));
        assert_eq!((could_be_canvas(&Raw { window: 5, id: vec![1], ..a(UIA_ScrollBarControlTypeId, "") }, true), could_be_canvas(&Raw { id: vec![], ..inner.clone() }, true)), (None, None));
        assert_eq!(could_be_canvas(&Raw { id: vec![1], ..a(UIA_ButtonControlTypeId, "Canvas") }, true), None, "a button of that name");
        let t = |id: i32, place| Thing { id: vec![id], place, ..Default::default() };
        let (big, small, beside) = (t(1, (0, 0, 90, 90)), t(2, (5, 5, 60, 60)), t(3, (61, 5, 80, 60)));
        assert_eq!(canvas(vec![(big.clone(), false), (small.clone(), false)]), Some(small.clone()));
        assert_eq!(canvas(vec![(small.clone(), false), (beside.clone(), false)]), None, "two of them, and nobody knows which");
        assert_eq!((canvas(vec![(small.clone(), true), (beside, false)]), canvas(vec![])), (Some(small), None));
    }
    #[test]
    fn a_field_without_a_name_is_called_by_the_text_before_it() {
        let off = Raw { value: true, enabled: false, ..a(UIA_EditControlTypeId, "") };
        let text = |t: &str, enabled| Raw { enabled, ..a(UIA_TextControlTypeId, t) };
        for enabled in [true, false] {
            let mut l = Labels::default();
            assert_eq!(l.of(&text("Your code", enabled), 1), "");
            // Something in between that has no words changes nothing, and another layer has its own.
            assert_eq!((l.of(&a(UIA_GroupControlTypeId, ""), 1), l.of(&off, 0)), (String::new(), String::new()));
            let label = l.of(&off, 1);
            assert_eq!(label, "Your code");
            assert!(dark(&off, &label, || Some("482913".into())) && !dark(&off, &label, || Some("milk".into())) && !dark(&off, "", || Some("482913".into())));
            // One with a name of its own is called that.
            assert_eq!(l.of(&Raw { name: "Town".into(), ..off.clone() }, 1), "");
            l.of(&text("PIN", enabled), 1);
            assert!(dark(&off, &l.of(&off, 1), || Some(String::new())));
        }
    }
    #[test]
    fn what_was_copied_by_a_key_of_ours() {
        assert_eq!(ours(7, 9, 100, 100), 9);
        assert_eq!(ours(7, 7, 100, 100), 0, "nothing was copied");
        assert_eq!((ours(0, 9, 100, 100), ours(7, 0, 100, 100)), (0, 0), "it could not be told");
        assert_eq!((ours(7, 9, 200, 100), ours(7, 9, 0, 0)), (0, 0), "somebody else, or nobody knows who");
    }
    #[test]
    fn what_a_press_does() {
        let t = |r: Raw| thing(&r, false).unwrap();
        let s = Raw { selects: true, chosen: true, ..a(UIA_ListItemControlTypeId, "x") };
        assert_eq!((t(s.clone()).does, t(s).on), (Does::Selects, Some(true)));
        // A button says it of itself in vain: only what is there to be chosen from counts.
        assert_eq!(t(Raw { selects: true, ..a(UIA_ButtonControlTypeId, "x") }).does, Does::Unknown);
        assert_eq!(t(Raw { expands: true, ..a(UIA_MenuItemControlTypeId, "File") }).does, Does::Opens);
        assert_eq!(t(Raw { toggle: Some(1), ..a(UIA_CheckBoxControlTypeId, "x") }).on, Some(true));
        assert_eq!(t(a(UIA_ButtonControlTypeId, "x")).does, Does::Unknown);
        assert!(t(a(UIA_DocumentControlTypeId, "x")).lines && !thing(&a(UIA_DocumentControlTypeId, "x"), true).unwrap().lines && !t(a(UIA_EditControlTypeId, "x")).lines);
    }
    #[test]
    fn what_is_on_the_disk() {
        let d = std::env::temp_dir().join(format!("smooth pilot {}", std::process::id()));
        std::fs::create_dir_all(d.join("x.exe")).unwrap();
        std::fs::write(d.join("invoice.pdf.EXE"), "").unwrap();
        std::fs::write(d.join("plain"), "").unwrap();
        let r = |n: &str| real(&d.join(n).to_string_lossy());
        assert_eq!(r("invoice.pdf.EXE"), Some(Real::File("exe".into())));
        assert_eq!(r("plain"), Some(Real::File(String::new())));
        assert!(matches!(r("x.exe"), Some(Real::Folder(p)) if p.ends_with("x.exe") && !p.starts_with(r"\\")));
        assert_eq!(r("missing"), None);
        assert_eq!(real(r"C:\Windows\System32\cmd"), None, "a program without its ending is no folder");
        std::fs::remove_dir_all(&d).unwrap();
    }
}
