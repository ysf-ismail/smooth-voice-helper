//! The cells of Excel, through what Excel itself offers to other programs. A cell that is set in the way of a screen reader is forgotten
//! again, and one that is typed into keeps the keyboard until somebody ends it. This way it is written at once, and read back.
//!
//! Always the workbook of that very window, and never another one that is open too. Nothing here decides whether it may be done.
use super::act::Did;
use crate::util::{hwnd, id};
use smooth_core::pilot::{at_cell as place, Thing};
use std::collections::HashMap;
use std::mem::ManuallyDrop;
use std::time::{Duration, Instant};
use windows::core::{Interface, BSTR, GUID, HSTRING, PCWSTR};
use windows::Win32::System::Com::*;
use windows::Win32::System::Ole::{GetActiveObject, SafeArrayGetElement};
use windows::Win32::System::Ole::DISPID_PROPERTYPUT;
use windows::Win32::System::Variant::{VARIANT, VT_ARRAY};
use windows::Win32::UI::Accessibility::AccessibleObjectFromWindow;
use windows::Win32::UI::WindowsAndMessaging::{FindWindowExW, IsWindowVisible};

pub const EDITED: &str = "not done: a cell is being edited there, or a question of Excel is open";
const UNKNOWN: &str = "not done: it was not known what stands in this cell. Look at the newest list";
const ELSEWHERE: &str = "not done, another sheet is in front";
const NO_ANSWER: &str = "not done: Excel does not let its cells be reached";
const REFUSED: &str = "not done: Excel does not take that there";
/// What Excel answers while a cell is edited or a dialog is open: call rejected, try later, and its own word for it.
const BUSY: [u32; 3] = [0x8001_0001, 0x8001_010A, 0x800A_C472];
/// Its names are the English ones for this language, whatever his Windows speaks.
const ENGLISH: u32 = 0x0409;
/// More cells at once are not asked for.
const CELLS: usize = 20_000;

type Answer<T> = Result<T, &'static str>;

fn why(code: u32) -> &'static str {
    if BUSY.contains(&code) { EDITED } else { REFUSED }
}
fn ask(d: &IDispatch, name: &str, how: DISPATCH_FLAGS, mut args: Vec<VARIANT>) -> Answer<VARIANT> {
    args.reverse();
    let name = HSTRING::from(name);
    let (names, mut n, mut put) = ([PCWSTR(name.as_ptr())], 0, DISPID_PROPERTYPUT);
    let puts = how == DISPATCH_PROPERTYPUT;
    let p = DISPPARAMS { rgvarg: args.as_mut_ptr(), rgdispidNamedArgs: if puts { &mut put } else { std::ptr::null_mut() }, cArgs: args.len() as u32, cNamedArgs: u32::from(puts) };
    let mut last = 0;
    // For a moment it is busy by itself too.
    for turn in 0..4 {
        if turn > 0 {
            std::thread::sleep(Duration::from_millis(80));
        }
        let (mut out, mut ex) = (VARIANT::default(), EXCEPINFO::default());
        let r = unsafe { d.GetIDsOfNames(&GUID::zeroed(), names.as_ptr(), 1, ENGLISH, &mut n).and_then(|()| d.Invoke(n, &GUID::zeroed(), ENGLISH, how, &p, Some(&mut out), Some(&mut ex), None)) };
        unsafe {
            for text in [&mut ex.bstrSource, &mut ex.bstrDescription, &mut ex.bstrHelpFile] {
                ManuallyDrop::drop(text);
            }
        }
        let Err(e) = r else { return Ok(out) };
        // The true reason stands in what comes along.
        last = if BUSY.contains(&(ex.scode as u32)) { ex.scode as u32 } else { e.code().0 as u32 };
        if !BUSY.contains(&last) {
            break;
        }
    }
    Err(why(last))
}
fn get(d: &IDispatch, name: &str) -> Answer<VARIANT> {
    ask(d, name, DISPATCH_PROPERTYGET, vec![])
}
fn part(d: &IDispatch, name: &str) -> Answer<IDispatch> {
    IDispatch::try_from(&get(d, name)?).map_err(|_| NO_ANSWER)
}
fn yes(d: &IDispatch, name: &str) -> Answer<bool> {
    bool::try_from(&get(d, name)?).map_err(|_| NO_ANSWER)
}
fn text(v: &VARIANT) -> String {
    BSTR::try_from(v).map(|b| b.to_string()).unwrap_or_default()
}
fn range(sheet: &IDispatch, address: &str) -> Answer<IDispatch> {
    IDispatch::try_from(&ask(sheet, "Range", DISPATCH_PROPERTYGET, vec![VARIANT::from(address)])?).map_err(|_| NO_ANSWER)
}
/// What Excel calls a window, of this very one.
fn book(window: isize) -> Answer<IDispatch> {
    unsafe {
        let child = |of, class: &str| FindWindowExW(Some(of), None, &HSTRING::from(class), PCWSTR::null()).ok();
        if let Some(grid) = child(hwnd(window), "XLDESK").and_then(|d| child(d, "EXCEL7")).filter(|g| IsWindowVisible(*g).as_bool()) {
            // `OBJID_NATIVEOM`: what a program offers of its own.
            let mut out = std::ptr::null_mut();
            if AccessibleObjectFromWindow(grid, 0xFFFF_FFF0, &IDispatch::IID, &mut out).is_ok() && !out.is_null() {
                return Ok(IDispatch::from_raw(out));
            }
        }
        // The one that has said that it is there. Only if it is the one in question.
        let class = CLSIDFromProgID(&HSTRING::from("Excel.Application")).map_err(|_| NO_ANSWER)?;
        let mut app = None;
        GetActiveObject(&class, None, &mut app).map_err(|_| NO_ANSWER)?;
        let app = app.ok_or(NO_ANSWER)?.cast::<IDispatch>().map_err(|_| NO_ANSWER)?;
        let its = i32::try_from(&get(&app, "Hwnd")?).map_err(|_| NO_ANSWER)?;
        if its != window as i32 || id(hwnd(window)) != window { Err(NO_ANSWER) } else { part(&app, "ActiveWindow") }
    }
}

fn letters(mut c: u32) -> String {
    let mut out = String::new();
    while c > 0 {
        out.insert(0, char::from(b'A' + ((c - 1) % 26) as u8));
        c = (c - 1) / 26;
    }
    out
}
/// What stands in a cell: the formula where there is one, and else the text as he would type it.
fn stands(formula: String, local: String) -> String {
    if formula.starts_with('=') { formula } else { local }
}
/// Which workbook and which sheet of it this is. One that was never saved has only a name, and that one is its own as long as Excel runs.
fn sheet_of(sheet: &IDispatch) -> Answer<String> {
    let t = |d: &IDispatch, n: &str| get(d, n).map(|v| text(&v));
    Ok(format!("{}\n{}\n{}", t(&part(sheet, "Parent")?, "FullName")?, t(sheet, "CodeName")?, t(sheet, "Name")?))
}
pub fn which(window: isize) -> Option<String> {
    sheet_of(&part(&book(window).ok()?, "ActiveSheet").ok()?).ok()
}
/// `cells`: of each what stands in it, and what it shows where that is a formula.
pub struct Table {
    pub book: String,
    pub cells: HashMap<String, (String, String)>,
}
/// All of them are asked for at once.
pub fn read<'a>(window: isize, names: impl Iterator<Item = &'a str>) -> Option<Table> {
    let since = Instant::now();
    let all: Vec<(&str, (u32, u32))> = names.filter_map(|n| Some((n, place(n)?))).collect();
    let (left, top) = (all.iter().map(|(_, p)| p.0).min()?, all.iter().map(|(_, p)| p.1).min()?);
    let (right, bottom) = (all.iter().map(|(_, p)| p.0).max()?, all.iter().map(|(_, p)| p.1).max()?);
    if (right - left + 1) as usize * (bottom - top + 1) as usize > CELLS {
        return None;
    }
    let sheet = part(&book(window).ok()?, "ActiveSheet").ok()?;
    let book = sheet_of(&sheet).ok()?;
    let area = range(&sheet, &format!("{}{top}:{}{bottom}", letters(left), letters(right))).ok()?;
    let (formula, local) = (get(&area, "Formula").ok()?, get(&area, "FormulaLocal").ok()?);
    let of = |v: &VARIANT, c: u32, r: u32| -> Option<String> {
        unsafe {
            if v.vt().0 & VT_ARRAY.0 == 0 {
                // One cell alone.
                return (left == right && top == bottom).then(|| text(v));
            }
            let mut x = VARIANT::default();
            SafeArrayGetElement(v.Anonymous.Anonymous.Anonymous.parray, [(r - top + 1) as i32, (c - left + 1) as i32].as_ptr(), &mut x as *mut _ as _).ok()?;
            Some(text(&x))
        }
    };
    let mut out = HashMap::new();
    for (name, (c, r)) in all {
        let v = stands(of(&formula, c, r)?, of(&local, c, r)?);
        // Each of these is a question of its own, so only as long as that is quick.
        let shows = v.starts_with('=') && since.elapsed() < Duration::from_millis(500);
        let shown = if shows { range(&sheet, name).and_then(|c| get(&c, "Text")).map_or(String::new(), |t| text(&t)) } else { String::new() };
        out.insert(name.to_string(), (v, shown));
    }
    Some(Table { book, cells: out })
}

/// What is needed of one cell, so that the way of writing can be tried without Excel.
trait Cell {
    /// The workbook and the sheet, as in `Look::book`.
    fn whose(&self) -> Answer<String>;
    fn ready(&self) -> Answer<bool>;
    /// The file can only be read, and what is written is lost.
    fn read_only(&self) -> Answer<bool>;
    /// The sheet is protected, and this cell with it.
    fn locked(&self) -> Answer<bool>;
    /// Its formula, the same as he would type it, and what is seen in it.
    fn has(&self) -> Answer<[String; 3]>;
    /// `local`: read as if he had typed it, so that a date is the one he means.
    fn set(&self, text: &str, local: bool) -> Answer<()>;
}
struct Real {
    book: IDispatch,
    sheet: IDispatch,
    cell: IDispatch,
}
impl Cell for Real {
    fn whose(&self) -> Answer<String> {
        sheet_of(&self.sheet)
    }
    fn ready(&self) -> Answer<bool> {
        yes(&part(&self.book, "Application")?, "Ready")
    }
    fn read_only(&self) -> Answer<bool> {
        yes(&part(&self.sheet, "Parent")?, "ReadOnly")
    }
    fn locked(&self) -> Answer<bool> {
        // Where some of it is locked and some not it says neither.
        Ok(yes(&self.sheet, "ProtectContents")? && yes(&self.cell, "Locked").unwrap_or(true))
    }
    fn has(&self) -> Answer<[String; 3]> {
        let t = |n: &str| get(&self.cell, n).map(|v| text(&v));
        Ok([t("Formula")?, t("FormulaLocal")?, t("Text")?])
    }
    fn set(&self, text: &str, local: bool) -> Answer<()> {
        ask(&self.cell, if local { "FormulaLocal" } else { "Formula" }, DISPATCH_PROPERTYPUT, vec![VARIANT::from(text)]).map(|_| ())
    }
}
/// Whether two texts are the same to a table: `=sum(a1:a3)` and `=SUM(A1:A3)`, `1,000` and `1000`, `05/01` and `5/1`.
fn same(a: &str, b: &str) -> bool {
    let plain = |t: &str| {
        let t: Vec<char> = t.to_lowercase().chars().filter(|c| !c.is_whitespace() && !matches!(c, ',' | '\'')).collect();
        let mut out = String::new();
        for (i, c) in t.iter().enumerate() {
            let begins = i == 0 || !t[i - 1].is_ascii_digit() && t[i - 1] != '.';
            if *c == '0' && (begins || out.is_empty()) && t.get(i + 1).is_some_and(char::is_ascii_digit) {
                continue;
            }
            out.push(*c);
        }
        out
    };
    plain(a) == plain(b)
}
/// `was`: the cell as it was judged, in the sheet `of`. It is written only if that is what still stands there, and done only if it can be
/// read back.
fn put(cell: &impl Cell, of: &str, was: &Thing, new: &str, add: bool) -> Answer<()> {
    if !cell.ready()? {
        return Err(EDITED);
    }
    if of.is_empty() || cell.whose()? != of {
        return Err(ELSEWHERE);
    }
    if cell.read_only()? {
        return Err("not done: this file is open for reading only");
    }
    if cell.locked()? {
        return Err("not done: this sheet is protected");
    }
    let [formula, local, _] = cell.has()?;
    let now = stands(formula, local);
    if was.more {
        // Of a long text the beginning is enough. Of a formula all has to have been seen, and of a cell that was not known at all nothing
        // may be in it.
        let begins = !was.value.is_empty() && !now.starts_with('=') && now.starts_with(was.value.as_str());
        if !begins && !now.is_empty() {
            return Err(UNKNOWN);
        }
    } else if now != was.value {
        return Err("not done: something else stands in this cell now");
    }
    let whole = if add { format!("{now}{new}") } else { new.to_string() };
    cell.set(&whole, !whole.trim_start().starts_with('='))?;
    let [formula, local, shown] = cell.has()?;
    if ![&formula, &local, &shown].into_iter().any(|t| same(t, &whole)) {
        return Err("Excel has made something else of it: see what stands in the cell");
    }
    // A column that is too narrow shows nothing but these.
    if formula.starts_with('=') && shown.starts_with('#') && !shown.chars().all(|c| c == '#') {
        return Err("the formula stands there, but it shows an error");
    }
    Ok(())
}
/// Write into this cell of the sheet that is seen in this window.
pub fn write(window: isize, of: &str, t: &Thing, new: &str, add: bool) -> Did {
    let go = || {
        place(&t.name).ok_or("not done: it is not known which cell this is")?;
        let book = book(window)?;
        let sheet = part(&book, "ActiveSheet")?;
        let cell = range(&sheet, t.name.trim())?;
        put(&Real { book, sheet, cell }, of, t, new, add)
    };
    go().map_or_else(Did::Not, |()| Did::Done)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    #[derive(Default)]
    struct Fake {
        now: RefCell<[String; 3]>,
        whose: Option<&'static str>,
        busy: bool,
        read_only: bool,
        locked: bool,
        /// What Excel makes of the next text, if not that.
        makes: Option<[&'static str; 3]>,
        set: RefCell<Vec<(String, bool)>>,
    }
    fn put(f: &Fake, was: &Thing, new: &str, add: bool) -> Answer<()> {
        super::put(f, "a", was, new, add)
    }
    impl Cell for Fake {
        fn whose(&self) -> Answer<String> {
            Ok(self.whose.unwrap_or("a").into())
        }
        fn ready(&self) -> Answer<bool> {
            Ok(!self.busy)
        }
        fn read_only(&self) -> Answer<bool> {
            Ok(self.read_only)
        }
        fn locked(&self) -> Answer<bool> {
            Ok(self.locked)
        }
        fn has(&self) -> Answer<[String; 3]> {
            Ok(self.now.borrow().clone())
        }
        fn set(&self, text: &str, local: bool) -> Answer<()> {
            self.set.borrow_mut().push((text.into(), local));
            *self.now.borrow_mut() = self.makes.map_or_else(|| [text.into(), text.into(), text.into()], |m| m.map(String::from));
            Ok(())
        }
    }
    fn was(v: &str) -> Thing {
        Thing { value: v.into(), ..Default::default() }
    }
    fn holds(v: [&str; 3]) -> Fake {
        Fake { now: RefCell::new(v.map(String::from)), ..Default::default() }
    }

    #[test]
    fn a_cell_is_done_only_when_it_can_be_read_back() {
        let f = Fake::default();
        assert_eq!((put(&f, &was(""), "10", false), f.set.take()), (Ok(()), vec![("10".to_string(), true)]));
        let f = Fake { makes: Some(["=SUM(A1:A3)", "=SUM(A1:A3)", "60"]), ..Default::default() };
        assert_eq!((put(&f, &was(""), "=sum(a1:a3)", false), f.set.take()), (Ok(()), vec![("=sum(a1:a3)".to_string(), false)]));
        // It took it and forgot it, or made something else of it.
        for makes in [["", "", ""], ["46023", "3/1/2026", "3/1/2026"]] {
            assert!(put(&Fake { makes: Some(makes), ..Default::default() }, &was(""), "5/1/2026", false).is_err());
        }
        assert!(put(&Fake { makes: Some(["=A1/0", "=A1/0", "#DIV/0!"]), ..Default::default() }, &was(""), "=A1/0", false).is_err_and(|e| e.contains("shows an error")));
        assert_eq!(put(&Fake { makes: Some(["=A1*9", "=A1*9", "####"]), ..Default::default() }, &was(""), "=A1*9", false), Ok(()), "the column is only too narrow");
    }
    #[test]
    fn nothing_is_written_where_it_cannot_be() {
        for (f, says) in [
            (Fake { busy: true, ..Default::default() }, "being edited"),
            (Fake { read_only: true, ..Default::default() }, "reading only"),
            (Fake { locked: true, ..Default::default() }, "protected"),
            (holds(["5", "5", "5"]), "something else"),
            // A formula of his of which only the number was seen, and a date in another way than it stands there.
            (holds(["=B1*2", "=B1*2", "10"]), "something else"),
            (holds(["10", "10,0", "10"]), "something else"),
            (Fake { whose: Some("b"), ..Default::default() }, "another sheet"),
        ] {
            let seen = if says == "something else" && f.now.borrow()[2] == "10" { "10" } else { "" };
            assert!(put(&f, &was(seen), "7", false).is_err_and(|e| e.contains(says)), "{says}");
            assert!(f.set.take().is_empty(), "{says}");
        }
    }
    #[test]
    fn behind_what_is_there() {
        let f = holds(["=A1", "=A1", "4"]);
        assert_eq!((put(&f, &was("=A1"), "+1", true), f.set.take()), (Ok(()), vec![("=A1+1".to_string(), false)]));
        // A date, which stands there as a number.
        assert_eq!(put(&holds(["46023", "1/1/2026", "01-Jan-26"]), &was("1/1/2026"), "x", false), Ok(()));
    }
    #[test]
    fn what_was_not_known_is_not_written_over() {
        let part = |v: &str| Thing { more: true, ..was(v) };
        let long = || holds(["milk and eggs", "milk and eggs", "milk and eggs"]);
        assert_eq!((put(&long(), &part("milk"), " x", true), put(&Fake::default(), &part(""), "7", false)), (Ok(()), Ok(())));
        // Nothing of it was known, or not all of a formula.
        for (f, seen) in [(long(), ""), (holds(["=B1*2", "=B1*2", "10"]), ""), (holds(["=B1*2", "=B1*2", "10"]), "=B1"), (long(), "eggs")] {
            assert_eq!((put(&f, &part(seen), "7", false), f.set.take().len()), (Err(UNKNOWN), 0), "{seen}");
        }
        assert_eq!(super::put(&Fake::default(), "", &was(""), "7", false), Err(ELSEWHERE), "it is not known which sheet was looked at");
    }
    #[test]
    fn what_excel_says_when_it_is_busy() {
        assert_eq!((why(0x8001_0001), why(0x8001_010A), why(0x800A_C472), why(0x800A_03EC)), (EDITED, EDITED, EDITED, REFUSED));
    }
    #[test]
    fn a_cell_by_its_name() {
        assert_eq!((place("A1"), place("B12"), place("AA3"), place("XFD1048576")), (Some((1, 1)), Some((2, 12)), Some((27, 3)), Some((16_384, 1_048_576))));
        for n in ["", "A", "1", "A0", "a1", "A1:B2", "Sheet2!A1", "XFE1", "A1048577", "$A$1", "Name Box", "A1 x"] {
            assert_eq!(place(n), None, "{n}");
        }
        for c in [1, 26, 27, 702, 703, 16_384] {
            assert_eq!(place(&format!("{}1", letters(c))), Some((c, 1)));
        }
    }
    #[test]
    fn the_same_to_a_table() {
        assert!(same("1,000", "1000") && same("=sum( a1 )", "=SUM(A1)") && same("05/01/2026", "5/1/2026") && same("0", "0") && same("0.05", "0.05") && same("'007", "7"));
        assert!(!same("1005", "15") && !same("10", "1") && !same("", "0") && !same("0.05", "0.5") && !same("5/1/2026", "1/5/2026"));
    }
}
