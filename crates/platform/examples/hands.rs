//! Tries pictures and windows on a real desktop, by hand. It moves windows and saves pictures: nothing for a test.
//!
//! hands list
//! hands shot <all | window | topleft | topright | bottomleft | bottomright | left | right | top | bottom> <folder>
//! hands move <front | minimize | maximize | left | right> <part of a window title> [back]
//! hands move beside <part of one title> <part of another> [back]
//! hands move <everything | desktop> [back]
//!
//! With `back` it waits three seconds and puts it back where it was. That is only remembered as long as a program runs, so
//! it has to be in the same line.
use smooth_core::place::{Area, Move, Side};
use smooth_platform::{shot, util, wins};
use std::time::{Duration, Instant};
use windows::Win32::Foundation::RECT;
use windows::Win32::Graphics::Dwm::{DwmGetWindowAttribute, DWMWA_EXTENDED_FRAME_BOUNDS};
use windows::Win32::Graphics::Gdi::{GetMonitorInfoW, HMONITOR, MONITORINFO};
use windows::Win32::UI::HiDpi::{SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2};
use windows::Win32::UI::WindowsAndMessaging::{GetWindowRect, IsZoomed};

fn main() {
    unsafe {
        // As the bar has it in its manifest. Without it Windows tells another size than there is.
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED);
    }
    let a: Vec<String> = std::env::args().skip(1).collect();
    let a: Vec<&str> = a.iter().map(String::as_str).collect();
    let said = match a.as_slice() {
        ["list"] => {
            list();
            "Listed. Nothing was changed.".into()
        }
        ["shot", area, folder] => picture(area, folder),
        ["move", rest @ ..] => {
            let back = rest.last() == Some(&"back");
            order(&rest[..rest.len() - back as usize], back)
        }
        _ => "Not understood, nothing was done. The ways to call it stand at the top of hands.rs.".into(),
    };
    println!("{said}");
}

fn list() {
    for m in util::monitors() {
        let mut i = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
        let _ = unsafe { GetMonitorInfoW(HMONITOR(m.id as _), &mut i) };
        let r = i.rcWork;
        println!("monitor {:x}: at {},{} size {}x{} scale {}{}, for windows {},{} to {},{}", m.id, m.x, m.y, m.w, m.h, m.scale, if m.primary { ", the main one" } else { "" }, r.left, r.top, r.right, r.bottom);
    }
    for w in wins::Lister::default().list() {
        println!("{} | {} | {}", state(w.hwnd, w.minimized), util::file_stem(&w.exe), w.title);
    }
}
fn state(h: isize, minimized: bool) -> String {
    let (mut r, mut q) = (RECT::default(), RECT::default());
    unsafe {
        let _ = GetWindowRect(util::hwnd(h), &mut r);
        let _ = DwmGetWindowAttribute(util::hwnd(h), DWMWA_EXTENDED_FRAME_BOUNDS, &mut q as *mut _ as _, size_of::<RECT>() as u32);
    }
    let what = match (minimized, unsafe { IsZoomed(util::hwnd(h)) }.as_bool()) {
        (true, _) => "minimised",
        (_, true) => "maximised",
        _ if wins::fullscreen(h).is_some() => "full screen",
        _ => "normal",
    };
    let extra = if wins::hung(h) { ", does not answer" } else { "" };
    format!("{what}{extra}, seen {},{} to {},{}, edges {} {} {} {}", q.left, q.top, q.right, q.bottom, q.left - r.left, q.top - r.top, r.right - q.right, r.bottom - q.bottom)
}

fn picture(area: &str, folder: &str) -> String {
    let area = match area {
        "all" => Area::All,
        "window" => Area::Window,
        "topleft" => Area::TopLeft,
        "topright" => Area::TopRight,
        "bottomleft" => Area::BottomLeft,
        "bottomright" => Area::BottomRight,
        "left" => Area::Left,
        "right" => Area::Right,
        "top" => Area::Top,
        "bottom" => Area::Bottom,
        _ => return format!("There is no part of the screen called {area}. No picture was taken."),
    };
    let (x, y) = util::cursor();
    let t = Instant::now();
    match shot::grab(area, util::monitor_at(x, y)).and_then(|p| Ok((shot::save(&p, folder.as_ref(), util::local_now())?, p))) {
        Ok((path, p)) => format!("Took {area:?}, {}x{} pixels, in {} ms, and saved it as {}", p.w, p.h, t.elapsed().as_millis(), path.display()),
        Err(e) => format!("No picture: {e}"),
    }
}

fn order(words: &[&str], back: bool) -> String {
    // The titles stand in for the names of apps: the first window whose title fits gets the title as its app.
    let list = || {
        let mut l = wins::Lister::default().list();
        l.iter_mut().for_each(|w| w.aumid.clear());
        for t in words.iter().skip(1) {
            if let Some(w) = l.iter_mut().find(|w| w.aumid.is_empty() && w.title.to_lowercase().contains(&t.to_lowercase())) {
                w.aumid = t.to_string();
            }
        }
        l
    };
    let m = match words {
        ["front", t] => Move::Front(t.to_string()),
        ["minimize", t] => Move::Minimize(t.to_string()),
        ["maximize", t] => Move::Maximize(t.to_string()),
        ["left", t] => Move::Half(t.to_string(), Side::Left),
        ["right", t] => Move::Half(t.to_string(), Side::Right),
        ["beside", l, r] => Move::Beside(l.to_string(), r.to_string()),
        ["everything"] => Move::MinimizeAll,
        ["desktop"] => Move::Desktop,
        _ => return "Not understood, nothing was moved. The ways to call it stand at the top of hands.rs.".into(),
    };
    let open = list();
    let tell = |when: &str| {
        for w in wins::Lister::default().list().iter().filter(|w| open.iter().any(|o| o.hwnd == w.hwnd && !o.aumid.is_empty())) {
            println!("{when}: {} | {}", state(w.hwnd, w.minimized), w.title);
        }
    };
    tell("before");
    let t = Instant::now();
    let done = wins::place(&m, &open);
    println!("{m:?} took {} ms", t.elapsed().as_millis());
    // It is straightened for a moment afterwards, and that ends with this program.
    std::thread::sleep(Duration::from_millis(1200));
    tell("after");
    let said = match done {
        Ok(()) => format!("Done: {m:?}."),
        Err(e) => format!("Not done, or not all of it: {e}."),
    };
    if !back {
        return said;
    }
    std::thread::sleep(Duration::from_secs(3));
    let r = wins::place(&Move::Back, &list());
    std::thread::sleep(Duration::from_millis(700));
    tell("put back");
    match r {
        Ok(()) => format!("{said} Then it was put back."),
        Err(e) => format!("{said} Putting it back: {e}."),
    }
}
