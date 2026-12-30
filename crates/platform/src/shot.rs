//! Pictures of the screen, written into the folder where Windows keeps its own.
use crate::image::{from_hbitmap, save_png, Pixels};
use crate::util::{self, hwnd};
use crate::wins;
use smooth_core::i18n::tr;
use smooth_core::place::{clip, part, Area, Spot};
use std::path::{Path, PathBuf};
use windows::core::BOOL;
use windows::Win32::Foundation::{HWND, RECT};
use windows::Win32::Graphics::Dwm::{DwmGetWindowAttribute, DWMWA_EXTENDED_FRAME_BOUNDS};
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::Com::{CoInitializeEx, COINIT_MULTITHREADED};
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;

/// Takes the picture and saves it as a PNG. `monitor` as in `util::monitor_at`, for all but `Area::Window`. Slow, so not on
/// the thread of the interface; our own panel has to be gone. Putting it on the clipboard is left to the shell, because that
/// takes a window. The error is for the second line of a message, and in the language of the screen already.
pub fn take(area: Area, monitor: isize) -> Result<PathBuf, String> {
    let p = grab(area, monitor)?;
    save(&p, &folder().ok_or(tr("The folder for screenshots was not found"))?, util::local_now())
}

/// The pixels of that part of the screen, as it is at this moment.
pub fn grab(area: Area, monitor: isize) -> Result<Pixels, String> {
    let place = match area {
        // Windows does that one, with its own window.
        Area::Choose => None,
        Area::Window => window(),
        a => screen(monitor).or_else(|| screen(util::monitor_at(util::cursor().0, util::cursor().1))).map(|m| part(a, m)),
    };
    let mut p = place.and_then(read).ok_or(tr("There was nothing to take a picture of"))?;
    if !opaque(&mut p) {
        return Err(tr("Windows gave only a black picture").into());
    }
    Ok(p)
}
fn screen(monitor: isize) -> Option<Spot> {
    let mut i = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
    unsafe { GetMonitorInfoW(HMONITOR(monitor as _), &mut i) }.as_bool().then(|| spot(i.rcMonitor))
}
fn spot(r: RECT) -> Spot {
    Spot::corners(r.left, r.top, r.right, r.bottom)
}
/// What is seen of the window in front: without its invisible edges, and without what hangs over the screen.
fn window() -> Option<Spot> {
    let ours = std::process::id();
    let list = wins::Lister::default().list();
    let shown = |h: isize| !wins::behind_desktop(h) && wins::pid(hwnd(h)) != ours;
    // The one with the keyboard, which may be a dialog that is not on the taskbar. If that is our bar or the desktop, the
    // first of the others.
    let front = wins::foreground();
    let root = wins::root_owner(front);
    let h = if front != 0 && shown(front) && list.iter().any(|w| w.hwnd == root && !w.minimized) { front } else { list.iter().find(|w| !w.minimized && shown(w.hwnd))?.hwnd };
    unsafe {
        let mut r = RECT::default();
        if DwmGetWindowAttribute(hwnd(h), DWMWA_EXTENDED_FRAME_BOUNDS, &mut r as *mut _ as _, size_of::<RECT>() as u32).is_err() {
            GetWindowRect(hwnd(h), &mut r).ok()?;
        }
        // A maximised one hangs over into the next monitor, where nobody wants to see its edge. Others may lie on two.
        let all = if IsZoomed(hwnd(h)).as_bool() {
            screen(MonitorFromWindow(hwnd(h), MONITOR_DEFAULTTONEAREST).0 as isize)?
        } else {
            let [x, y, w, h] = [SM_XVIRTUALSCREEN, SM_YVIRTUALSCREEN, SM_CXVIRTUALSCREEN, SM_CYVIRTUALSCREEN].map(|m| GetSystemMetrics(m));
            Spot::new(x, y, w, h)
        };
        clip(spot(r), all)
    }
}
fn read(s: Spot) -> Option<Pixels> {
    // More than any screen has, so a number that makes no sense does not ask for all the memory.
    if s.w <= 0 || s.h <= 0 || s.w > 32_768 || s.h > 32_768 || s.w as i64 * s.h as i64 > 130_000_000 {
        return None;
    }
    unsafe {
        let dc = GetDC(None);
        if dc.is_invalid() {
            return None;
        }
        let mem = CreateCompatibleDC(Some(dc));
        let map = CreateCompatibleBitmap(dc, s.w, s.h);
        let mut done = false;
        if !mem.is_invalid() && !map.is_invalid() {
            let old = SelectObject(mem, map.into());
            done = BitBlt(mem, 0, 0, s.w, s.h, Some(dc), s.x, s.y, SRCCOPY).is_ok();
            SelectObject(mem, old);
        }
        let p = done.then(|| from_hbitmap(map)).flatten();
        let _ = DeleteObject(map.into());
        let _ = DeleteDC(mem);
        ReleaseDC(None, dc);
        p
    }
}
windows_core::link!("user32.dll" "system" fn PrintWindow(window: HWND, dc: HDC, flags: u32) -> BOOL);
/// A picture of this window alone, not wider than this. The window draws it itself, so nothing that lies over it, behind it or beside
/// it can be on it. Nothing is written to the disk.
pub fn of_window(window: isize, most: u32) -> Option<Pixels> {
    // All of it, also what is drawn by the graphics card.
    const FULL: u32 = 2;
    if crate::wins::hung(window) {
        return None;
    }
    let mut r = RECT::default();
    unsafe { GetWindowRect(hwnd(window), &mut r) }.ok()?;
    let (w, h) = (r.right - r.left, r.bottom - r.top);
    if w < 8 || h < 8 || w > 16_384 || h > 16_384 {
        return None;
    }
    let mut p = unsafe {
        let dc = GetDC(None);
        let mem = CreateCompatibleDC(Some(dc));
        let map = CreateCompatibleBitmap(dc, w, h);
        let old = SelectObject(mem, map.into());
        let done = PrintWindow(hwnd(window), mem, FULL).as_bool();
        SelectObject(mem, old);
        let p = done.then(|| from_hbitmap(map)).flatten();
        let _ = DeleteObject(map.into());
        let _ = DeleteDC(mem);
        ReleaseDC(None, dc);
        p?
    };
    opaque(&mut p).then_some(())?;
    Some(if p.w > most { p.shrink(most, (p.h * most / p.w).max(1)) } else { p })
}
/// The screen has no transparency, and leaves nonsense where a picture has it. Says whether there is anything but black in
/// it: that is what comes of a game that has the screen to itself.
fn opaque(p: &mut Pixels) -> bool {
    let mut any = false;
    for q in p.bgra.as_chunks_mut::<4>().0 {
        any |= q[..3] != [0; 3];
        q[3] = 255;
    }
    any
}

/// Where Windows itself puts its screenshots, also if he moved that folder.
pub fn folder() -> Option<PathBuf> {
    let known = |id, how| unsafe { SHGetKnownFolderPath(id, how, None).ok().map(util::take).filter(|p| !p.is_empty()).map(PathBuf::from) };
    known(&FOLDERID_Screenshots, KF_FLAG_CREATE).or_else(|| Some(known(&FOLDERID_Pictures, KF_FLAG_DEFAULT)?.join("Screenshots")))
}
/// Writes it into that folder, with the moment in its name. `at` in seconds of local time.
pub fn save(p: &Pixels, folder: &Path, at: i64) -> Result<PathBuf, String> {
    let failed = || tr("It could not be saved").to_string();
    std::fs::create_dir_all(folder).map_err(|_| failed())?;
    let to = free(folder, at).ok_or_else(failed)?;
    // Under another name first: a folder that is copied to the internet should not find half a picture.
    let half = to.with_extension("tmp");
    // Whoever has it already keeps it as it is.
    let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
    if save_png(&half, p).is_err() || std::fs::rename(&half, &to).is_err() {
        let _ = std::fs::remove_file(&half);
        return Err(failed());
    }
    Ok(to)
}
/// `Screenshot 2026-12-26 143210.png`, as Windows calls its own, and with a number if there is one of this second.
fn free(folder: &Path, at: i64) -> Option<PathBuf> {
    let name = format!("Screenshot {}", smooth_core::date::stamp(at));
    (1..100).map(|n| folder.join(if n == 1 { format!("{name}.png") } else { format!("{name} ({n}).png") })).find(|p| !p.exists() && !p.with_extension("tmp").exists())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn made_up(w: u32, h: u32) -> Pixels {
        Pixels { w, h, bgra: (0..w * h).flat_map(|i| [i as u8, (i / w) as u8, 90, 0]).collect() }
    }
    fn empty(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("smooth-shot-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        d
    }
    #[test]
    fn a_picture_comes_back_as_it_was_and_none_is_written_over() {
        let dir = empty("saved");
        let mut p = made_up(37, 21);
        assert!(opaque(&mut p));
        // 26 Dec 2026, 14:32:10. The folder is made as well.
        let at = smooth_core::date::Date::new(2026, 12, 26).at(14 * 60 + 32) + 10;
        let (a, b) = (save(&p, &dir.join("new"), at).unwrap(), save(&p, &dir.join("new"), at).unwrap());
        assert_eq!(a.file_name().unwrap(), "Screenshot 2026-12-26 143210.png");
        assert_eq!(b.file_name().unwrap(), "Screenshot 2026-12-26 143210 (2).png");
        assert!(std::fs::read(&a).unwrap().starts_with(b"\x89PNG\r\n\x1a\n"));
        let back = crate::image::load(&b.to_string_lossy(), 0).unwrap();
        assert!(back == p, "every pixel");
        assert_eq!(std::fs::read_dir(dir.join("new")).unwrap().count(), 2, "nothing half is left behind");
        let _ = std::fs::remove_dir_all(&dir);
    }
    #[test]
    fn a_folder_that_cannot_be_one_is_said_and_leaves_nothing() {
        let dir = empty("refused");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("file"), "x").unwrap();
        assert!(save(&made_up(4, 4), &dir.join("file"), 0).is_err());
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 1);
        let _ = std::fs::remove_dir_all(&dir);
    }
    #[test]
    fn a_black_picture_is_none() {
        let mut p = Pixels { w: 3, h: 2, bgra: [0, 0, 0, 255].repeat(6) };
        assert!(!opaque(&mut p));
        p.bgra[17] = 1;
        assert!(opaque(&mut p) && p.bgra.as_chunks::<4>().0.iter().all(|q| q[3] == 255));
    }
    #[test]
    fn nonsense_is_not_read() {
        for s in [Spot::new(0, 0, 0, 8), Spot::new(0, 0, 8, -1), Spot::new(0, 0, 40_000, 8), Spot::new(0, 0, 32_000, 32_000)] {
            assert!(read(s).is_none());
        }
        assert!(grab(Area::Choose, 0).is_err(), "Windows asks for that one itself");
    }
}
