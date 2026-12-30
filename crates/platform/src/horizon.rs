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
    /// So many of them give the colours: the ones that are furthest from the bar.
    pub far: i32,
    /// The bar is above them.
    pub top: bool,
}
/// The colours along them; empty if they could not be read.
pub struct Row {
    pub monitor: isize,
    pub colours: Vec<[u8; 3]>,
    /// The program has a thin frame of its own there: is it one, and how many rows of it are right at the bar.
    pub framed: bool,
    pub frame: Option<usize>,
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
                let (w, h, far) = (w.max(0) as usize, h.max(0) as usize, a.far.clamp(0, h.max(0)) as usize);
                let p = read(a.rows).unwrap_or_default();
                let part = if a.top { p.get((h - far) * w * 4..) } else { p.get(..far * w * 4) }.unwrap_or_default();
                let mut colours = aurora::row(part, w, far);
                let framed = aurora::framed(part, w, far).is_some();
                if let (true, [a, b, .., y, z]) = (framed, &mut colours[..]) {
                    // The ends are half in the frame.
                    (*a, *z) = (*b, *y);
                }
                aurora::calm(&mut colours);
                post(Row { monitor: a.monitor, colours, framed, frame: aurora::frame(&p, w, h, a.top) });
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
            ask.send(Ask { monitor: m, rows: (0, 0, 0, 0), far: 8, top: false }).unwrap();
        }
        drop(ask);
        let mut got: Vec<_> = rx.iter().collect();
        got.dedup();
        got.sort();
        assert_eq!(got, [1, 2, 3]);
    }
}
