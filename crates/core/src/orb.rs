//! The orb: which of its states is shown, how that one is played, and what a grey pixel of its pictures turns into.
//! The pictures were drawn beforehand (`crates/shell/orb`); see `THIRD-PARTY.md`.

/// The side of one picture, how many a sheet holds, and how many of them stand beside each other.
pub const SIDE: u32 = 160;
pub const FRAMES: u32 = 72;
pub const COLS: u32 = 9;

/// How large the picture is while the pill at the top is pointed at, in units of the interface. Around the orb itself it has a
/// soft edge, so what is seen of it is smaller.
pub const LARGE: f32 = 160.0;
/// The same on a screen where a unit is `scale` pixels: never more pixels than a picture has, or it would get soft. A hair
/// less, so that rounding its two edges cannot add one.
pub fn large(scale: f32) -> f32 {
    LARGE.min((SIDE as f32 - 0.02) / scale.max(0.1))
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Orb {
    #[default]
    Rest,
    Hear,
    Think,
    Work,
    Speak,
    Done,
    /// Something is shown and waits for his yes.
    Yes,
    Trouble,
}

/// What is going on.
#[derive(Clone, Copy, Debug, Default)]
pub struct Signs {
    pub asks: bool,
    pub hears: bool,
    pub speaks: bool,
    pub thinks: bool,
    pub works: bool,
    pub done: bool,
    pub trouble: bool,
}

/// What waits for him comes first, then the two voices, and only then what has come of it all.
pub fn orb(s: Signs) -> Orb {
    match s {
        _ if s.asks => Orb::Yes,
        _ if s.speaks => Orb::Speak,
        _ if s.hears => Orb::Hear,
        _ if s.thinks => Orb::Think,
        _ if s.works => Orb::Work,
        _ if s.trouble => Orb::Trouble,
        _ if s.done => Orb::Done,
        _ => Orb::Rest,
    }
}

/// How a state is played: which sheet, so many pictures a second, and how often; `None`: for as long as it lasts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Play {
    pub sheet: usize,
    pub fps: u32,
    pub times: Option<u32>,
}
/// The sheets, in the order of `Play::sheet`.
pub const SHEETS: [&str; 7] = ["idle", "listen", "hard", "tool", "speak", "success", "error"];

/// It is never quite still: at rest it breathes slowly.
pub fn play(o: Orb) -> Option<Play> {
    let p = |sheet, fps, times| Some(Play { sheet, fps, times });
    match o {
        Orb::Rest => p(0, 20, None),
        Orb::Hear => p(1, 30, None),
        Orb::Think => p(2, 30, None),
        Orb::Work => p(3, 30, None),
        Orb::Speak => p(4, 30, None),
        // The voice that asks, slowed down.
        Orb::Yes => p(4, 16, None),
        Orb::Done => p(5, 30, Some(1)),
        Orb::Trouble => p(6, 30, Some(2)),
    }
}
/// The sheet of a state.
pub fn sheet(o: Orb) -> usize {
    play(o).map_or(0, |p| p.sheet)
}
/// The picture that stands there while nothing moves: the last one of what is played once, else the first.
pub fn still(o: Orb) -> u32 {
    if o == Orb::Done {
        FRAMES - 1
    } else {
        0
    }
}
/// Whether it moves at all. `calm`: Windows wants no movement, or the battery is low.
pub fn moves(o: Orb, calm: bool) -> Option<Play> {
    play(o).filter(|_| !calm)
}

/// One grey pixel of a sheet as a pixel in the accent colour (`r, g, b`), premultiplied, in the order `b, g, r, a`:
/// black is nothing at all, the middle is the colour, and the brightest goes over into white.
pub fn tint(grey: u8, accent: [u8; 3]) -> [u8; 4] {
    let v = grey as f32;
    let a = (v / 150.0).min(1.0);
    let white = ((v - 135.0) / 110.0).clamp(0.0, 1.0);
    let c = |k: u8| ((k as f32 + (255.0 - k as f32) * white) * a).round() as u8;
    [c(accent[2]), c(accent[1]), c(accent[0]), (a * 255.0).round() as u8]
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_large_orb_never_needs_more_pixels_than_there_are() {
        for scale in [0.76_f32, 0.88, 1.0, 1.1, 1.25, 1.32, 1.5, 1.76, 2.0, 2.5, 3.0] {
            let w = large(scale);
            assert!(w <= LARGE);
            // Wherever it stands, its edges are rounded to whole pixels.
            for x in 0..200 {
                let x = x as f32 * 0.37;
                let pixels = ((x + w) * scale).round() - (x * scale).round();
                assert!(pixels <= SIDE as f32 && pixels >= (SIDE as f32 - 1.0).min(LARGE * scale - 1.0), "{pixels} at {scale}");
            }
        }
    }
    #[test]
    fn a_question_wins_over_everything() {
        let all = Signs { asks: true, hears: true, speaks: true, thinks: true, works: true, done: true, trouble: true };
        assert_eq!(orb(all), Orb::Yes);
        assert_eq!(orb(Signs { asks: false, ..all }), Orb::Speak);
        assert_eq!(orb(Signs { asks: false, speaks: false, ..all }), Orb::Hear);
        assert_eq!(orb(Signs { thinks: true, done: true, ..Default::default() }), Orb::Think);
        assert_eq!(orb(Signs { done: true, trouble: true, ..Default::default() }), Orb::Trouble);
        assert_eq!(orb(Signs::default()), Orb::Rest);
    }
    #[test]
    fn it_always_moves_and_slower_at_rest() {
        assert!(moves(Orb::Rest, false).unwrap().fps < moves(Orb::Hear, false).unwrap().fps);
        for o in [Orb::Rest, Orb::Hear, Orb::Think, Orb::Work, Orb::Speak, Orb::Done, Orb::Yes, Orb::Trouble] {
            let p = moves(o, false).unwrap();
            assert!(p.fps <= 30 && p.sheet < SHEETS.len(), "{o:?}");
            assert_eq!(moves(o, true), None, "{o:?}");
        }
        // Waiting is the speaking one, slowed down.
        assert_eq!(sheet(Orb::Yes), sheet(Orb::Speak));
        assert!(play(Orb::Yes).unwrap().fps < play(Orb::Speak).unwrap().fps);
    }
    #[test]
    fn black_is_not_seen_and_the_brightest_is_white() {
        let green = [0x4a, 0xde, 0x80];
        assert_eq!(tint(0, green), [0; 4]);
        assert_eq!(tint(252, green), [255; 4]);
        let [b, g, r, a] = tint(75, green);
        assert!(a == 128 && g > b && b > r, "{b} {g} {r} {a}");
        for v in 0..=255 {
            let p = tint(v, green);
            assert!(p[..3].iter().all(|c| *c <= p[3]), "premultiplied at {v}");
        }
    }
}
