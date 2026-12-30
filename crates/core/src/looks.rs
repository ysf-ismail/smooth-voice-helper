//! The bigger looks: an orb over the whole screen, a weather card, his photos and a planet. Each has its own switch and
//! all of them are off until he turns them on. Here is what decides about them; the drawing is in the shell.
use crate::date::Date;
use crate::feeds::Sky;

/// Everything that keeps a look away, or takes it off the screen again.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Scene {
    /// The screen is off.
    pub hidden: bool,
    pub locked: bool,
    pub game: bool,
    /// Something is shown full screen, on any screen.
    pub full_screen: bool,
    /// Another program has the microphone or the camera: a meeting or a call.
    pub meeting: bool,
    /// On the battery, and it is low or being saved.
    pub low_power: bool,
}
impl Scene {
    pub fn free(self) -> bool {
        !(self.hidden || self.locked || self.game || self.full_screen || self.meeting || self.low_power)
    }
}

/// What is going on between him and the helper.
#[derive(Clone, Copy, Debug, Default)]
pub struct Voice {
    /// This talk began with the name, not with a hand.
    pub by_name: bool,
    /// The panel of Ask is still there. It goes when something was opened for him.
    pub panel: bool,
    pub listens: bool,
    pub thinks: bool,
    pub speaks: bool,
    /// A question waits for his yes: then he has to see the panel.
    pub asks: bool,
}
impl Voice {
    /// Whether the orb belongs on the screen.
    pub fn orb(self) -> bool {
        self.by_name && self.panel && !self.asks && (self.listens || self.thinks || self.speaks)
    }
}

/// Everything that keeps the away screen off the screen, or takes it off again. Rather not than wrongly.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rest {
    pub locked: bool,
    pub screen_off: bool,
    /// Something is full screen, a game runs or a talk is being given.
    pub full_screen: bool,
    /// Another program has the microphone or the camera.
    pub call: bool,
    /// Music or a film is playing: which of the two it is cannot be told.
    pub plays: bool,
    /// A program has asked Windows to leave the screen on.
    pub screen_held: bool,
    /// The helper listens, thinks, speaks or waits for a yes.
    pub helper: bool,
    /// A panel or a menu of the bar is open.
    pub panel: bool,
    /// Energy is being saved.
    pub saver: bool,
}
impl Rest {
    pub fn free(self) -> bool {
        self == Rest::default()
    }
}

/// What lies in the pile of windows, seen from a card on the desktop.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Under {
    /// The desktop itself.
    Desktop,
    /// A window of a program that is seen where the card is.
    App,
    Other,
}
/// What a card on the desktop needs so that it is seen on the desktop and nowhere else.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fix {
    Stay,
    /// The desktop lies over it: "show desktop" raised it, or Explorer started again.
    OverDesktop,
    /// It lies over a window of a program.
    Lower,
}
/// `covered`: the desktop is over the card. `below`: the windows under it, the nearest first.
pub fn desk_fix(covered: bool, below: impl IntoIterator<Item = Under>) -> Fix {
    if covered {
        return Fix::OverDesktop;
    }
    match below.into_iter().find(|u| *u != Under::Other) {
        Some(Under::App) => Fix::Lower,
        _ => Fix::Stay,
    }
}

/// Until this hour a reading from before midnight is still shown: better an old sky than a card that goes away.
const NIGHT: i64 = 6;
/// Whether a reading whose first day is `day` may still be shown at `now`, in local seconds.
pub fn still_good(day: Date, now: i64) -> bool {
    let today = Date::of(now);
    day == today || day == today.add(-1) && now.rem_euclid(86400) / 3600 < NIGHT
}

/// What the sky has to say about the next hours.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Advice {
    RainNow,
    /// Rain from this hour on.
    RainAt(u8),
    Snow,
    Hot,
    Cold,
    /// Nothing to warn of.
    Same,
}
fn wet(sky: Sky) -> bool {
    matches!(sky, Sky::Rain | Sky::Storm)
}
/// `hours`: the hour of the day, degrees Celsius, the sky and the chance of rain in percent, the nearest first.
pub fn advice(now: Sky, hours: &[(u8, f32, Sky, f32)]) -> Advice {
    let next = &hours[..hours.len().min(HOURS)];
    if wet(now) {
        return Advice::RainNow;
    }
    if let Some(h) = next.iter().find(|h| wet(h.2) || h.3 >= 50.0) {
        return Advice::RainAt(h.0);
    }
    if now == Sky::Snow || next.iter().any(|h| h.2 == Sky::Snow) {
        return Advice::Snow;
    }
    if next.iter().any(|h| h.1 >= 35.0) {
        return Advice::Hot;
    }
    if next.iter().any(|h| h.1 <= 14.0) {
        return Advice::Cold;
    }
    Advice::Same
}
/// How many hours the card shows.
pub const HOURS: usize = 6;

/// How far the planet is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stage {
    Rock,
    Seas,
    Green,
    Clouds,
    Alive,
}
/// From 0 (bare rock) to 1 (every block of today is ticked).
pub fn grown(done: usize, total: usize) -> f32 {
    if total == 0 {
        0.0
    } else {
        done.min(total) as f32 / total as f32
    }
}
pub fn stage(done: usize, total: usize) -> Stage {
    let g = grown(done, total);
    match g {
        _ if g <= 0.0 => Stage::Rock,
        _ if g >= 1.0 => Stage::Alive,
        _ if g < 0.34 => Stage::Seas,
        _ if g < 0.67 => Stage::Green,
        _ => Stage::Clouds,
    }
}
/// Whether a block was ticked since the last look. Both: the day, and how many were ticked. The first look of a day tells
/// only what was there already.
pub fn ticked(before: Option<(i64, usize)>, now: (i64, usize)) -> bool {
    before.is_some_and(|b| b.0 == now.0 && now.1 > b.1)
}

/// A value from 0 to 1 that belongs to a point of a grid.
fn hash(x: i32, y: i32, z: i32) -> f32 {
    let mut h = (x as u32).wrapping_mul(0x8da6_b343) ^ (y as u32).wrapping_mul(0xd816_3841) ^ (z as u32).wrapping_mul(0xcb1a_b31f);
    h = (h ^ (h >> 13)).wrapping_mul(0x5bd1_e995);
    (h ^ (h >> 15)) as f32 / u32::MAX as f32
}
fn noise(x: f32, y: f32, z: f32) -> f32 {
    let (ix, iy, iz) = (x.floor() as i32, y.floor() as i32, z.floor() as i32);
    let ease = |t: f32| t * t * (3.0 - 2.0 * t);
    let (fx, fy, fz) = (ease(x - x.floor()), ease(y - y.floor()), ease(z - z.floor()));
    let mix = |a: f32, b: f32, t: f32| a + (b - a) * t;
    let layer = |dz: i32| mix(mix(hash(ix, iy, iz + dz), hash(ix + 1, iy, iz + dz), fx), mix(hash(ix, iy + 1, iz + dz), hash(ix + 1, iy + 1, iz + dz), fx), fy);
    mix(layer(0), layer(1), fz)
}
fn rough(x: f32, y: f32, z: f32) -> f32 {
    let (mut v, mut k, mut f) = (0.0, 0.5, 1.0);
    for _ in 0..4 {
        v += k * noise(x * f, y * f, z * f);
        (k, f) = (k * 0.5, f * 2.1);
    }
    v / 0.9375
}

/// The ground of the planet and the lights of its towns, as two flat maps that turn: `around` pixels make one turn, and the
/// first `high` of them are there once more at the end, so that the turn has no seam. Both are premultiplied BGRA of
/// `around + high` by `high`.
pub struct Maps {
    pub ground: Vec<u8>,
    pub lights: Vec<u8>,
}
pub fn planet(grown: f32, around: usize, high: usize) -> Maps {
    let wide = around + high;
    let (mut ground, mut lights) = (vec![0u8; wide * high * 4], vec![0u8; wide * high * 4]);
    let g = grown.clamp(0.0, 1.0);
    // Water first, then green, then clouds and lights. The heights of this noise lie mostly between 0.25 and 0.75, so at
    // its highest the water covers about half.
    let sea = if g > 0.0 { 0.30 + 0.19 * (g * 3.0).min(1.0) } else { 0.0 };
    let green = ((g - 0.2) * 2.6).clamp(0.0, 1.0);
    let cloud = ((g - 0.55) * 2.5).clamp(0.0, 1.0);
    let towns = ((g - 0.6) * 2.5).clamp(0.0, 1.0);
    let mix = |a: [f32; 3], b: [f32; 3], t: f32| [0, 1, 2].map(|i| a[i] + (b[i] - a[i]) * t.clamp(0.0, 1.0));
    for x in 0..around {
        // A circle through the noise: where the map ends it is where it began.
        let turn = x as f32 / around as f32 * std::f32::consts::TAU;
        let r = around as f32 / std::f32::consts::TAU / high as f32 * 3.2;
        let (cx, cz) = (turn.cos() * r, turn.sin() * r);
        for y in 0..high {
            let v = y as f32 / high as f32 * 3.2;
            let height = rough(cx + 7.0, v, cz + 3.0);
            let grain = noise(cx * 9.0, v * 9.0, cz * 9.0);
            let rock = mix([74.0, 62.0, 56.0], [150.0, 132.0, 116.0], (height - 0.3) * 1.8 + (grain - 0.5) * 0.4);
            let under = sea - height;
            let mut col = if under > 0.0 {
                mix([38.0, 122.0, 176.0], [10.0, 44.0, 92.0], under * 5.0)
            } else {
                let lush = mix([52.0, 140.0, 78.0], [28.0, 92.0, 52.0], grain);
                mix(rock, lush, green * (1.0 - (height - 0.62).max(0.0) * 8.0))
            };
            let white = ((rough(cx * 1.7 - 4.0, v * 2.6, cz * 1.7 + 9.0) - 0.52) * 5.0).clamp(0.0, 1.0) * cloud;
            col = mix(col, [236.0, 244.0, 246.0], white * 0.85);
            let dry = under <= 0.0;
            let town = dry && noise(cx * 31.0 + 5.0, v * 31.0, cz * 31.0) > 0.73 && noise(cx * 4.0, v * 4.0 + 11.0, cz * 4.0) > 0.50;
            let lit = if town { towns } else { 0.0 };
            for at in [x].into_iter().chain((x < high).then_some(around + x)) {
                let n = (y * wide + at) * 4;
                ground[n..n + 4].copy_from_slice(&[col[2] as u8, col[1] as u8, col[0] as u8, 255]);
                lights[n..n + 4].copy_from_slice(&[(110.0 * lit) as u8, (206.0 * lit) as u8, (255.0 * lit) as u8, (255.0 * lit) as u8]);
            }
        }
    }
    Maps { ground, lights }
}

/// Whether a file of the folder is a photo that can be shown.
pub fn is_photo(name: &str) -> bool {
    let ext = name.rsplit_once('.').map_or("", |x| x.1);
    !name.starts_with('.') && ["jpg", "jpeg", "png", "bmp", "gif", "webp"].iter().any(|e| ext.eq_ignore_ascii_case(e))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_thing_alone_keeps_a_look_away() {
        assert!(Scene::default().free());
        let all = [
            Scene { hidden: true, ..Default::default() },
            Scene { locked: true, ..Default::default() },
            Scene { game: true, ..Default::default() },
            Scene { full_screen: true, ..Default::default() },
            Scene { meeting: true, ..Default::default() },
            Scene { low_power: true, ..Default::default() },
        ];
        assert!(all.iter().all(|s| !s.free()));
    }
    #[test]
    fn the_orb_is_there_while_it_listens_or_speaks_after_its_name() {
        let on = Voice { by_name: true, panel: true, listens: true, ..Default::default() };
        assert!(on.orb());
        assert!(Voice { listens: false, speaks: true, ..on }.orb());
        assert!(Voice { listens: false, thinks: true, ..on }.orb());
        for off in [Voice { by_name: false, ..on }, Voice { panel: false, ..on }, Voice { listens: false, ..on }, Voice { asks: true, ..on }] {
            assert!(!off.orb(), "{off:?}");
        }
    }
    #[test]
    fn the_advice_is_about_the_hours_that_are_shown() {
        let hour = |h: u8, t: f32, sky: Sky, rain: f32| (h, t, sky, rain);
        let dry: Vec<_> = (0..8).map(|h| hour(h, 24.0, Sky::Clear, 0.0)).collect();
        assert_eq!(advice(Sky::Clear, &dry), Advice::Same);
        assert_eq!(advice(Sky::Rain, &dry), Advice::RainNow);
        let mut v = dry.clone();
        v[3] = hour(21, 20.0, Sky::Rain, 80.0);
        assert_eq!(advice(Sky::Clear, &v), Advice::RainAt(21));
        v[3] = hour(21, 20.0, Sky::Cloudy, 60.0);
        assert_eq!(advice(Sky::Clear, &v), Advice::RainAt(21));
        let mut v = dry.clone();
        v[7] = hour(9, 5.0, Sky::Rain, 90.0);
        assert_eq!(advice(Sky::Clear, &v), Advice::Same, "later than what is shown");
        v[0] = hour(1, 12.0, Sky::Clear, 0.0);
        assert_eq!(advice(Sky::Clear, &v), Advice::Cold);
        v[1] = hour(2, 36.0, Sky::Clear, 0.0);
        assert_eq!(advice(Sky::Clear, &v), Advice::Hot);
        assert_eq!(advice(Sky::Snow, &dry), Advice::Snow);
        assert_eq!(advice(Sky::Clear, &[]), Advice::Same);
    }
    #[test]
    fn the_planet_grows_with_the_todos_of_the_day() {
        assert_eq!(stage(0, 0), Stage::Rock);
        assert_eq!(stage(0, 5), Stage::Rock);
        assert_eq!(stage(1, 5), Stage::Seas);
        assert_eq!(stage(2, 4), Stage::Green);
        assert_eq!(stage(3, 4), Stage::Clouds);
        assert_eq!(stage(4, 4), Stage::Alive);
        assert_eq!(stage(9, 4), Stage::Alive);
        assert!(ticked(Some((5, 1)), (5, 2)));
        assert!(!ticked(None, (5, 2)) && !ticked(Some((4, 1)), (5, 2)) && !ticked(Some((5, 2)), (5, 2)) && !ticked(Some((5, 2)), (5, 1)));
    }
    #[test]
    fn the_map_turns_without_a_seam_and_has_lights_only_when_it_is_far() {
        let (around, high) = (96, 32);
        let (rock, alive) = (planet(0.0, around, high), planet(1.0, around, high));
        for m in [&rock, &alive] {
            assert_eq!((m.ground.len(), m.lights.len()), ((around + high) * high * 4, (around + high) * high * 4));
            for y in 0..high {
                let row = &m.ground[y * (around + high) * 4..(y + 1) * (around + high) * 4];
                assert_eq!(row[..high * 4], row[around * 4..]);
            }
        }
        assert!(rock.lights.iter().all(|b| *b == 0));
        assert!(alive.lights.iter().any(|b| *b != 0));
        let blue = |m: &Maps| m.ground.as_chunks::<4>().0.iter().filter(|p| p[0] > p[2].saturating_add(30)).count();
        assert_eq!(blue(&rock), 0);
        assert!(blue(&planet(0.34, around, high)) > around * high / 20);
    }
    #[test]
    fn only_photos_are_shown() {
        assert!(is_photo("a.JPG") && is_photo("b.png") && is_photo("c d.jpeg"));
        assert!(!is_photo("a.mp4") && !is_photo("jpg") && !is_photo("._a.jpg") && !is_photo("a.jpg.txt"));
    }
    #[test]
    fn any_one_thing_keeps_the_away_screen_off() {
        let free = Rest::default();
        assert!(free.free());
        for r in [
            Rest { locked: true, ..free },
            Rest { screen_off: true, ..free },
            Rest { full_screen: true, ..free },
            Rest { call: true, ..free },
            Rest { plays: true, ..free },
            Rest { screen_held: true, ..free },
            Rest { helper: true, ..free },
            Rest { panel: true, ..free },
            Rest { saver: true, ..free },
        ] {
            assert!(!r.free(), "{r:?}");
        }
    }
    #[test]
    fn a_card_is_moved_only_when_it_is_not_on_the_desktop() {
        use Under::{App, Desktop, Other};
        // "Show desktop": the desktop is over it.
        assert_eq!(desk_fix(true, []), Fix::OverDesktop);
        assert_eq!(desk_fix(true, [App]), Fix::OverDesktop);
        // Where it belongs: nothing but the desktop under it, so it is left alone and cannot blink.
        for below in [vec![], vec![Desktop], vec![Other, Other, Desktop], vec![Desktop, App]] {
            assert_eq!(desk_fix(false, below.clone()), Fix::Stay, "{below:?}");
        }
        // The windows came back and it was left over one of them.
        assert_eq!(desk_fix(false, [Other, App, Desktop]), Fix::Lower);
    }
    #[test]
    fn a_reading_of_last_evening_is_good_until_the_morning() {
        let day = Date { y: 2026, m: 12, d: 31 };
        assert!(still_good(day, day.at(0)) && still_good(day, day.at(23 * 60 + 59)));
        let next = Date { y: 2027, m: 1, d: 1 };
        assert!(still_good(day, next.at(5 * 60 + 59)));
        assert!(!still_good(day, next.at(6 * 60)) && !still_good(day, day.add(-1).at(60)));
    }
}
