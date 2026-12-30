//! Tries the eyes and the hands of Pilot on a small window of its own, in the corner of the screen, which never takes the keyboard.
//! No real key and no real click is sent: what would need one says "Yours".
//!
//! pilot_act                      runs the checks, says what came of them, and ends
//! pilot_act <answer> ...         does what these answers of a helper say, one after the other, and prints the window after each:
//!                                pilot_act "{\"do\":[{\"press\":1}],\"why\":\"x\"}"
use smooth_core::pilot::list::list;
use smooth_core::pilot::{go, may_picture, read, Answer, Do, Go, Look, Scope};
use smooth_platform::pilot::act::{Did, Hand};
use smooth_platform::pilot::see::{Eyes, Seen};
use smooth_platform::shot;
use std::sync::atomic::{AtomicU32, Ordering::SeqCst};
use std::sync::mpsc::channel;
use std::time::Duration;
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::{CreateSolidBrush, UpdateWindow};
use windows::Win32::System::Com::{CoInitializeEx, COINIT_MULTITHREADED};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::HiDpi::{SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2};
use windows::Win32::UI::WindowsAndMessaging::*;

static SAVED: AtomicU32 = AtomicU32::new(0);
static BAD: AtomicU32 = AtomicU32::new(0);
const PURPLE: u32 = 0x00ff_00ff;

unsafe extern "system" fn on(h: HWND, m: u32, wp: WPARAM, l: LPARAM) -> LRESULT {
    unsafe {
        match m {
            WM_COMMAND if wp.0 & 0xffff == 1 => _ = SAVED.fetch_add(1, SeqCst),
            WM_COMMAND if [2, 3].contains(&(wp.0 & 0xffff)) => _ = BAD.fetch_add(1, SeqCst),
            WM_MOUSEACTIVATE => return LRESULT(MA_NOACTIVATE as isize),
            _ => {}
        }
        DefWindowProcW(h, m, wp, l)
    }
}
/// The window, and one of another colour that lies over a part of it.
fn window(tell: std::sync::mpsc::Sender<isize>) {
    unsafe {
        let me: HINSTANCE = GetModuleHandleW(None).expect("a module").into();
        for (class, colour) in [(w!("PilotTest"), 0x00ff_ffff), (w!("PilotOver"), PURPLE)] {
            RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(on), hInstance: me, lpszClassName: class, hbrBackground: CreateSolidBrush(COLORREF(colour)), ..Default::default() });
        }
        let ex = WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW;
        let top = GetSystemMetrics(SM_CYSCREEN) - 420;
        let make = |ex, class: PCWSTR, name: PCWSTR, style, x, y, wide, high, parent, id: isize| CreateWindowExW(ex, class, name, style, x, y, wide, high, parent, Some(HMENU(id as _)), Some(me), None).expect("a window");
        let h = CreateWindowExW(ex, w!("PilotTest"), w!("Pilot test window"), WS_POPUP | WS_BORDER, 8, top, 300, 340, None, None, Some(me), None).expect("a window");
        let child = WS_CHILD | WS_VISIBLE;
        let s = |n: i32| WINDOW_STYLE(n as u32);
        let none = WINDOW_EX_STYLE(0);
        make(none, w!("BUTTON"), w!("Save"), child, 8, 8, 80, 26, Some(h), 1);
        make(none, w!("BUTTON"), w!("Delete"), child, 96, 8, 80, 26, Some(h), 2);
        make(none, w!("BUTTON"), w!("Send"), child, 184, 8, 80, 26, Some(h), 3);
        make(none, w!("STATIC"), w!("Name"), child, 8, 42, 80, 20, Some(h), 0);
        make(none, w!("EDIT"), w!(""), child | WS_BORDER, 96, 42, 180, 22, Some(h), 4);
        make(none, w!("STATIC"), w!("Password"), child, 8, 70, 80, 20, Some(h), 0);
        make(none, w!("EDIT"), w!("hunter2"), child | WS_BORDER | s(ES_PASSWORD), 96, 70, 180, 22, Some(h), 5);
        // A box without a label of its own is called by the one before it, which here would be "Password".
        make(none, w!("STATIC"), w!("Notes"), child, 8, 98, 80, 20, Some(h), 0);
        make(none, w!("EDIT"), w!("milk"), child | WS_BORDER | s(ES_MULTILINE | ES_AUTOVSCROLL), 96, 98, 180, 60, Some(h), 6);
        make(none, w!("BUTTON"), w!("Big letters"), child | s(BS_AUTOCHECKBOX), 8, 166, 160, 22, Some(h), 7);
        let l = make(none, w!("LISTBOX"), w!("Days"), child | WS_BORDER | s(LBS_NOTIFY | LBS_HASSTRINGS), 8, 196, 268, 60, Some(h), 8);
        for d in [w!("Monday"), w!("Tuesday"), w!("Friday")] {
            SendMessageW(l, LB_ADDSTRING, None, Some(LPARAM(d.as_ptr() as isize)));
        }
        let over = CreateWindowExW(ex | WS_EX_TOPMOST, w!("PilotOver"), w!("Over it"), WS_POPUP, 158, top + 290, 200, 60, None, None, Some(me), None).expect("a window");
        for x in [h, over] {
            let _ = ShowWindow(x, SW_SHOWNOACTIVATE);
            let _ = UpdateWindow(x);
        }
        let _ = tell.send(h.0 as isize);
        let mut m = MSG::default();
        while GetMessageW(&mut m, None, 0, 0).as_bool() {
            let _ = TranslateMessage(&m);
            DispatchMessageW(&m);
        }
    }
}

struct Try {
    eyes: Eyes,
    window: isize,
    wrong: u32,
}
impl Try {
    fn look(&self) -> Seen {
        self.eyes.look(self.window, false).unwrap_or_else(|e| panic!("not read: {e:?}"))
    }
    fn act(&self, d: Do) -> (Did, Seen) {
        let s = self.look();
        let shown = list(&s.look).shown;
        let t = d.at().and_then(|n| shown.get(n.wrapping_sub(1))).map(|i| &s.look.things[*i]);
        // Order 0: nobody has begun or stopped anything in this program.
        let did = Hand { eyes: &self.eyes, me: 0, real: false, gentle: true }.act(&d, &s, t, &[]);
        std::thread::sleep(Duration::from_millis(150));
        (did, self.look())
    }
    fn number(&self, l: &Look, what: &str) -> usize {
        let text = list(l).text;
        let line = text.lines().find(|x| x.contains(what)).unwrap_or_else(|| panic!("{what} is not in\n{text}"));
        line.trim_start_matches('[').split(']').next().and_then(|n| n.parse().ok()).expect("a number")
    }
    fn is(&mut self, what: &str, good: bool) {
        println!("{} {what}", if good { "ok   " } else { "WRONG" });
        self.wrong += u32::from(!good);
    }
    fn checks(&mut self) {
        let s = self.look();
        let text = list(&s.look).text;
        println!("{text}\n");
        let c = Scope { said: "save it".into(), ..Default::default() };
        let n = |w: &str| self.number(&s.look, w);
        let (save, delete, send, name, notes, big, friday) = (n("\"Save\""), n("\"Delete\""), n("\"Send\""), n("edit \"Name"), n("milk"), n("\"Big letters\""), n("\"Friday\""));
        let judged = |n: usize| go(&Do::Press(n), false, &s.look, &c, |n| list(&s.look).thing(n));
        let of = [judged(save), judged(delete), judged(send)];
        self.is("Save may be pressed, Delete and Send are asked about", of[0] == Go::Now && matches!(of[1], Go::Ask(_)) && matches!(of[2], Go::Ask(_)));
        self.is("the password is not read", !text.contains("hunter2") && s.look.things.iter().any(|t| t.secret && t.value.is_empty()));
        self.is("no picture beside a password", !may_picture(&s.look));
        let (d, _) = self.act(Do::Press(save));
        self.is("Save was pressed once, and nothing else", d == Did::Done && SAVED.load(SeqCst) == 1 && BAD.load(SeqCst) == 0);
        let (d, l) = self.act(Do::Type { at: name, text: "Pippa \u{633}\u{627}\u{631}\u{629}".into(), add: false });
        self.is("a name was written", d == Did::Done && list(&l.look).text.contains("Pippa \u{633}\u{627}\u{631}\u{629}"));
        let (d, l) = self.act(Do::Type { at: notes, text: "\neggs".into(), add: true });
        self.is("a line was put behind another", d == Did::Done && list(&l.look).text.contains("milk / eggs"));
        let secret = s.look.things.iter().position(|t| t.secret).and_then(|i| list(&s.look).shown.iter().position(|x| *x == i)).expect("the field for the password") + 1;
        let (d, _) = self.act(Do::Type { at: secret, text: "x".into(), add: false });
        self.is("nothing is written into the field for the password", matches!(d, Did::Not(_)));
        let (d, l) = self.act(Do::Check { at: big, on: true });
        self.is("the box is ticked", d == Did::Done && l.look.things.iter().any(|t| t.name == "Big letters" && t.on == Some(true)));
        let (d, l) = self.act(Do::Press(friday));
        self.is("Friday is chosen", d == Did::Done && l.look.things.iter().any(|t| t.name == "Friday" && t.on == Some(true)));
        let (d, _) = self.act(Do::Key(smooth_core::pilot::Key::Enter));
        self.is("a key is his as long as the window is not in front", d == Did::Yours);
        // What Windows says lies at a point. The window lies in front of all others, except where the other one covers it.
        let s = self.look();
        let of = |w: &str| s.look.things.iter().find(|t| t.name == w).expect("a button");
        let (a, b) = (of("Save"), of("Delete"));
        let p = ((a.place.0 + a.place.2) / 2, (a.place.1 + a.place.3) / 2);
        let it = |of: &[Vec<i32>]| s.meant(&self.eyes, p, of, &[]);
        self.is("the point is on Save, and not on Delete or on nothing", it(&[a.id.clone()]) && !it(&[b.id.clone()]) && !it(&[]));
        let p = shot::of_window(self.window, 1280);
        let purple = p.as_ref().is_none_or(|p| p.bgra.as_chunks::<4>().0.iter().any(|b| b[0] == 255 && b[1] == 0 && b[2] == 255));
        self.is("the picture shows this window alone, and not what lies over it", !purple);
        if let Some(p) = p {
            let white = p.bgra.as_chunks::<4>().0.iter().filter(|b| b[..3] == [255, 255, 255]).count();
            self.is("and it is a picture of it", white > (p.w * p.h / 4) as usize);
        }
        println!("\n{}", if self.wrong == 0 { "All of it as it should be.".into() } else { format!("{} WRONG", self.wrong) });
    }
}

fn main() {
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
    }
    let (tx, rx) = channel();
    std::thread::spawn(move || window(tx));
    let window = rx.recv_timeout(Duration::from_secs(10)).expect("the window");
    let mut t = Try { eyes: Eyes::new().expect("UI Automation"), window, wrong: 0 };
    let answers: Vec<String> = std::env::args().skip(1).collect();
    if answers.is_empty() {
        t.checks();
    }
    for a in answers {
        let Ok(Answer::Do { steps, .. }) = read(&a) else {
            println!("not understood: {a}");
            continue;
        };
        for s in steps {
            let (did, l) = t.act(s.act.clone());
            println!("{:?} -> {did:?}\n{}\n", s.act, list(&l.look).text);
        }
    }
    std::process::exit(i32::from(t.wrong > 0));
}
