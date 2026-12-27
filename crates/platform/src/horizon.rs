//! Looks at a few rows of the screen: the foot of the window that stands on the bar. What was read becomes a handful of
//! colours at once, and the picture itself is never kept or passed on.
use crate::Post;
use smooth_core::aurora;
use std::sync::mpsc::{channel, Sender};
use windows::Win32::Graphics::Gdi::*;

/// The rows to look at: whose screen it is, and `left, top, width, height`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ask {
    pub monitor: isize,
    pub rows: (i32, i32, i32, i32),
}
/// The colours along them; empty if they could not be read.
pub struct Row {
    pub monitor: isize,
    pub colours: Vec<[u8; 3]>,
}

/// Waits to be asked, on a thread of its own: reading the screen can take as long as a frame.
pub fn watch(post: Post<Row>) -> Sender<Ask> {
    let (tx, rx) = channel::<Ask>();
    crate::util::thread("horizon", move || {
        while let Ok(a) = rx.recv() {
            // Of several questions about one screen only the last one still matters.
            let mut all = vec![a];
            for a in rx.try_iter() {
                all.retain(|b| b.monitor != a.monitor);
                all.push(a);
            }
            for a in all {
                let (.., w, h) = a.rows;
                let colours = read(a.rows).map(|p| aurora::row(&p, w as usize, h as usize)).unwrap_or_default();
                post(Row { monitor: a.monitor, colours });
            }
        }
    });
    tx
}

/// BGRA pixels of a part of the desktop.
fn read((x, y, w, h): (i32, i32, i32, i32)) -> Option<Vec<u8>> {
    if w <= 0 || h <= 0 || w > 16_384 || h > 64 {
        return None;
    }
    unsafe {
        let screen = GetDC(None);
        if screen.is_invalid() {
            return None;
        }
        let mem = CreateCompatibleDC(Some(screen));
        let info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: w, biHeight: -h, biPlanes: 1, biBitCount: 32, ..Default::default() },
            ..Default::default()
        };
        let mut bits = std::ptr::null_mut();
        let out = CreateDIBSection(Some(screen), &info, DIB_RGB_COLORS, &mut bits, None, 0).ok().and_then(|b| {
            let old = SelectObject(mem, b.into());
            let done = BitBlt(mem, 0, 0, w, h, Some(screen), x, y, SRCCOPY).is_ok() && !bits.is_null();
            let _ = GdiFlush();
            let p = done.then(|| std::slice::from_raw_parts(bits as *const u8, w as usize * h as usize * 4).to_vec());
            SelectObject(mem, old);
            let _ = DeleteObject(b.into());
            p
        });
        let _ = DeleteDC(mem);
        ReleaseDC(None, screen);
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn nonsense_is_not_read() {
        for r in [(0, 0, 0, 8), (0, 0, 100, 0), (0, 0, -5, 8), (0, 0, 1920, 1080), (0, 0, 1 << 20, 8)] {
            assert!(read(r).is_none());
        }
    }
    #[test]
    fn every_question_about_another_screen_gets_an_answer() {
        let (tx, rx) = channel();
        let tx = std::sync::Mutex::new(tx);
        let ask = watch(std::sync::Arc::new(move |r: Row| {
            let _ = tx.lock().unwrap().send(r.monitor);
        }));
        for m in [1, 2, 2, 3] {
            ask.send(Ask { monitor: m, rows: (0, 0, 0, 0) }).unwrap();
        }
        drop(ask);
        let mut got: Vec<_> = rx.iter().collect();
        got.dedup();
        got.sort();
        assert_eq!(got, [1, 2, 3]);
    }
}
