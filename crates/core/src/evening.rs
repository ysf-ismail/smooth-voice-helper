//! One wallpaper in three lights: as it is by day, with a low sun in the morning and the evening, and at night. Which of them it is time for.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Light {
    Day,
    /// The sun is low: around sunrise, and around sunset.
    Sunset,
    Night,
}

/// Where the forecast has no sun for today.
pub const SUN: (u16, u16) = (6 * 60 + 30, 17 * 60 + 30);
/// So long before the sun is down the sky begins to turn, and so long after it is dark. Longer than outside, for
/// these colours are what it is there for.
const BEFORE: u16 = 75;
const AFTER: u16 = 75;
/// It gets light again so long before the sun is up, and so long after that the colours stay.
const DAWN: u16 = 50;
const MORNING: u16 = 75;

/// All in minutes of the day: `now`, and when the sun comes up and goes down.
pub fn light(now: u16, (up, down): (u16, u16)) -> Light {
    let (up, down) = if up < down { (up, down) } else { SUN };
    if now + DAWN < up || now >= down.saturating_add(AFTER) {
        Light::Night
    } else if now + BEFORE >= down || now < up.saturating_add(MORNING) {
        Light::Sunset
    } else {
        Light::Day
    }
}

/// The picture to put up, if there is one to put up. Another wallpaper than these three was chosen by hand and stays.
/// `light`: `None` when it has been switched off, and then his own picture comes back.
pub fn picture<'a>(shown: &str, light: Option<Light>, pictures: [&'a str; 3]) -> Option<&'a str> {
    let same = |a: &str, b: &str| a.replace('/', "\\").eq_ignore_ascii_case(&b.replace('/', "\\"));
    if pictures.iter().any(|p| p.is_empty()) || !pictures.iter().any(|p| same(p, shown)) {
        return None;
    }
    let want = pictures[light.unwrap_or(Light::Day) as usize];
    (!same(want, shown)).then_some(want)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SUNNY: (u16, u16) = (6 * 60 + 47, 17 * 60 + 4);

    #[test]
    fn the_day_has_three_lights() {
        let at = |h: u16, m: u16| light(h * 60 + m, SUNNY);
        for (h, m, want) in [
            (0, 0, Light::Night),
            (5, 20, Light::Night),
            (5, 56, Light::Night),
            (5, 57, Light::Sunset),
            (8, 1, Light::Sunset),
            (8, 2, Light::Day),
            (12, 0, Light::Day),
            (15, 48, Light::Day),
            (15, 49, Light::Sunset),
            (18, 18, Light::Sunset),
            (18, 19, Light::Night),
            (23, 59, Light::Night),
        ] {
            assert_eq!(at(h, m), want, "{h}:{m}");
        }
        // Nonsense from outside is not believed.
        assert_eq!(light(12 * 60, (0, 0)), Light::Day);
        assert_eq!(light(23 * 60, (900, 100)), Light::Night);
        assert_eq!(light(1439, (0, u16::MAX)), Light::Day);
    }
    #[test]
    fn only_his_picture_is_changed_and_it_comes_back() {
        let p = ["C:\\a\\Ghost.jpeg", "C:\\a\\sunset.png", "C:\\a\\night.png"];
        assert_eq!(picture("c:/A/ghost.jpeg", Some(Light::Night), p), Some(p[2]));
        assert_eq!(picture(p[2], Some(Light::Night), p), None);
        assert_eq!(picture(p[2], Some(Light::Day), p), Some(p[0]));
        // Switched off, and already as it was.
        assert_eq!(picture(p[1], None, p), Some(p[0]));
        assert_eq!(picture(p[0], None, p), None);
        // Another one was chosen, or one of the three is missing.
        assert_eq!(picture("C:\\other.jpg", Some(Light::Night), p), None);
        assert_eq!(picture("", Some(Light::Night), ["", "", ""]), None);
        assert_eq!(picture(p[0], Some(Light::Night), [p[0], "", p[2]]), None);
    }
}
