//! The orb on the glass: what it shows right now, and its pictures in the accent colour. The pictures are inside the
//! program (`crates/shell/orb`, see `THIRD-PARTY.md`); which one is shown is decided in `core::orb`.
use crate::state::*;
use smooth_compose::{Bitmap, Painter};
use smooth_core::color::Color;
use smooth_core::i18n::tr;
use smooth_core::orb::{self, Orb, Signs, COLS, FRAMES, SIDE};
use smooth_core::{rect, Rect};
use smooth_platform::image::decode;
use std::cell::RefCell;
use std::rc::Rc;

/// In the order of `core::orb::SHEETS`.
const PICTURES: [&[u8]; 7] = [
    include_bytes!("../orb/idle.png"),
    include_bytes!("../orb/listen.png"),
    include_bytes!("../orb/hard.png"),
    include_bytes!("../orb/tool.png"),
    include_bytes!("../orb/speak.png"),
    include_bytes!("../orb/success.png"),
    include_bytes!("../orb/error.png"),
];

/// What the orb shows.
pub fn state(st: &State) -> Orb {
    let answered = matches!(st.brain, Brain::Answer { done: true, .. });
    let job = |wanted: fn(&Job) -> bool| st.work.iter().any(wanted);
    orb::orb(Signs {
        asks: st.confirm.is_some(),
        speaks: st.speaking.is_some(),
        hears: matches!(st.ear, Ear::Starting | Ear::On | Ear::Missed(_)),
        thinks: matches!(st.brain, Brain::Thinking(_)),
        works: job(|j| j.answer.is_none()) || st.flight.is_some(),
        done: answered || job(|j| !j.seen && matches!(j.answer, Some(Ok(_)))),
        trouble: matches!(st.brain, Brain::Trouble(_)) || job(|j| !j.seen && matches!(j.answer, Some(Err(_)))),
    })
}
/// The words the pill says for what goes on between him and the helper. `None`: it has nothing to add to what it shows.
pub fn says(st: &State) -> Option<String> {
    Some(match state(st) {
        Orb::Yes => tr("Waiting for your yes").into(),
        Orb::Speak => st.speaking.clone()?.replace('\n', " "),
        Orb::Hear => tr("Listening").into(),
        Orb::Think => tr("Thinking").into(),
        Orb::Trouble if matches!(st.brain, Brain::Trouble(_)) => tr("That did not work").into(),
        Orb::Done if matches!(st.brain, Brain::Answer { done: true, .. }) => tr("Done").into(),
        _ => return None,
    })
}
/// Whether nothing is to move: Windows says so, or it would cost battery that is being saved. With the plug in the energy
/// saver may be on as well, and then there is nothing to save.
pub fn calm(st: &State, reduced: bool) -> bool {
    reduced || st.battery.is_some_and(|b| !b.plugged && (st.saver || b.saver || b.percent <= 20))
}

thread_local! {
    /// The sheets that were asked for, in the colour they were asked for.
    static SHEETS: RefCell<(Color, [Option<Rc<Bitmap>>; 7])> = RefCell::new((Color::WHITE, Default::default()));
}
/// Let go of the sheets. They lie on the graphics card as well, and what belongs to a thread is thrown away only when most of
/// the program is gone already: too late for that.
pub fn forget() {
    SHEETS.with_borrow_mut(|s| s.1 = Default::default());
}
/// The sheet of a state in the accent colour, unpacked when it is first wanted. `None`: it cannot be shown.
pub fn pictures(o: Orb, accent: Color) -> Option<Rc<Bitmap>> {
    let n = orb::sheet(o);
    SHEETS.with_borrow_mut(|(colour, kept)| {
        if *colour != accent {
            (*colour, *kept) = (accent, Default::default());
        }
        if kept[n].is_none() {
            let grey = decode(PICTURES[n], SIDE * COLS).ok()?;
            let rgb = [accent.r, accent.g, accent.b].map(|v| (v * 255.0).round() as u8);
            let bgra = grey.bgra.as_chunks::<4>().0.iter().flat_map(|p| orb::tint(p[1], rgb)).collect();
            kept[n] = Some(Bitmap::new(grey.w, grey.h, bgra));
        }
        kept[n].clone()
    })
}
/// Rounding to whole pixels can leave the place one pixel higher than it is wide. The sheet then covers more than it is
/// meant to, every picture of it is drawn wider than the step from one to the next, and the orb creeps to the side.
pub fn square(r: Rect) -> Rect {
    let s = r.w.max(r.h);
    rect(r.x, r.y, s, s)
}
/// Where the whole sheet lies, so that one picture of it covers `r`.
pub fn whole(r: Rect, picture: u32) -> Rect {
    let (col, row) = (picture % COLS, picture / COLS);
    rect(r.x - col as f32 * r.w, r.y - row as f32 * r.h, COLS as f32 * r.w, (FRAMES / COLS) as f32 * r.h)
}
/// One picture, painted: for where nothing moves by itself.
pub fn paint(p: &mut Painter, r: Rect, o: Orb, accent: Color) {
    if let Some(sheet) = pictures(o, accent) {
        p.image_through(&sheet, whole(r, orb::still(o)), r, 0.0, 1.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Instant;
    fn state_of() -> State {
        let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, polish: false };
        State::new(Default::default(), look)
    }
    #[test]
    fn every_sheet_is_thirty_pictures_and_fits_into_the_program() {
        assert!(PICTURES.iter().map(|p| p.len()).sum::<usize>() < 6_000_000);
        unsafe {
            let _ = windows::Win32::System::WinRT::RoInitialize(windows::Win32::System::WinRT::RO_INIT_MULTITHREADED);
        }
        for p in PICTURES {
            let v = decode(p, SIDE * COLS).unwrap();
            assert_eq!((v.w, v.h), (SIDE * COLS, SIDE * FRAMES / COLS));
            // Nothing reaches the edge of a picture, so that no square is ever seen.
            for n in 0..FRAMES {
                let (x, y) = ((n % COLS) * SIDE, (n / COLS) * SIDE);
                for i in 0..SIDE {
                    for (x, y) in [(x + i, y), (x + i, y + SIDE - 1), (x, y + i), (x + SIDE - 1, y + i)] {
                        assert_eq!(v.bgra[((y * v.w + x) * 4) as usize], 0, "picture {n} at {x} {y}");
                    }
                }
            }
        }
        assert_eq!(PICTURES.len(), orb::SHEETS.len());
    }
    #[test]
    fn a_picture_is_as_wide_as_the_step_to_the_next() {
        for r in [rect(10.0, 6.0, 31.0, 32.0), rect(10.0, 6.0, 32.0, 31.0), rect(0.0, 0.0, 32.0, 32.0)] {
            let s = square(r);
            let w = whole(s, 1);
            assert_eq!((s.w, w.w / COLS as f32, w.h / (FRAMES / COLS) as f32), (s.h, s.w, s.w));
        }
    }
    #[test]
    fn it_shows_what_is_going_on() {
        let mut st = state_of();
        assert_eq!((state(&st), says(&st)), (Orb::Rest, None));
        st.ear = Ear::On;
        assert_eq!(state(&st), Orb::Hear);
        st.brain = Brain::Thinking(Instant::now());
        st.ear = Ear::Off;
        assert_eq!(says(&st).as_deref(), Some("Thinking"));
        st.speaking = Some("Your train goes at 7:45".into());
        assert_eq!(says(&st).as_deref(), Some("Your train goes at 7:45"));
        st.confirm = Some(Confirm { acts: vec![], title: "Restart".into(), by: st.by, voice: None, aloud: true, prior: None, left: None });
        assert_eq!((state(&st), says(&st).as_deref()), (Orb::Yes, Some("Waiting for your yes")));
        assert!(!calm(&st, false) && calm(&st, true));
        st.battery = Some(smooth_platform::power::Battery { percent: 12, charging: false, plugged: false, saver: false, minutes: None });
        assert!(calm(&st, false));
        let power = |plugged| Some(smooth_platform::power::Battery { percent: 90, charging: false, plugged, saver: false, minutes: None });
        (st.saver, st.battery) = (true, power(true));
        assert!(!calm(&st, false), "with the plug in it moves, energy saver or not");
        st.battery = power(false);
        assert!(calm(&st, false));
    }
}
