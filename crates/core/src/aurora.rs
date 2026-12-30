//! What lies behind the bar while a window stands on it: the window runs on down to the edge of the screen, and soft
//! light rises there. Colours are sRGB, 0–255.
use smooth_shapes::color::Color;
use std::f32::consts::TAU;

/// Into how many parts the row above the bar is divided.
pub const PARTS: usize = 128;
type Rgb = [f32; 3];

/// The colour most of each part has, from `h` rows of `w` BGRA pixels. A letter or an icon there does not show in it,
/// as it would in the average.
pub fn row(bgra: &[u8], w: usize, h: usize) -> Vec<[u8; 3]> {
    if w < PARTS || h == 0 || bgra.len() < w * h * 4 {
        return vec![];
    }
    let mut seen: [Vec<u8>; 3] = Default::default();
    (0..PARTS)
        .map(|i| {
            seen.iter_mut().for_each(Vec::clear);
            for y in 0..h {
                for x in i * w / PARTS..(i + 1) * w / PARTS {
                    let q = &bgra[(y * w + x) * 4..][..3];
                    (0..3).for_each(|c| seen[c].push(q[2 - c]));
                }
            }
            [0, 1, 2].map(|c| {
                let v = &mut seen[c];
                let m = v.len() / 2;
                *v.select_nth_unstable(m).1
            })
        })
        .collect()
}

/// How far apart two colours are, where they differ most.
fn off(a: &[u8; 3], b: &[u8; 3]) -> u8 {
    (0..3).map(|c| a[c].abs_diff(b[c])).max().unwrap_or(0)
}
/// Letters, a button or a picture that stand at the foot of a window are not its colour: what is short and has the same
/// colour on both sides goes. A side bar reaches the edge of the screen, so it stays.
pub fn calm(row: &mut [[u8; 3]]) {
    const SHORT: usize = 12;
    let n = row.len();
    for len in 1..=SHORT.min(n.saturating_sub(2)) {
        for i in 1..n - len {
            let (a, b) = (row[i - 1], row[i + len]);
            if off(&a, &b) <= 16 && row[i..i + len].iter().all(|q| off(q, &a) > 16) {
                row[i..i + len].fill(a);
            }
        }
    }
}

/// The thickest frame that is looked for, in rows.
pub const FRAME: usize = 12;
/// Some programs draw a thin frame of their own around what they show, and it ends in a line right above the bar. `bgra` are
/// all rows from the bar on, `w`×`h`; with `top` the bar is above them. Its colour if there is one: both ends of every row have it.
pub fn framed(bgra: &[u8], w: usize, h: usize) -> Option<[u8; 3]> {
    if w < PARTS || h == 0 || bgra.len() < w * h * 4 {
        return None;
    }
    let at = |x: usize, y: usize| {
        let q = &bgra[(y * w + x) * 4..][..3];
        [q[2], q[1], q[0]]
    };
    let k = at(1, 0);
    (0..h).all(|y| [0, 1, 2, w - 3, w - 2, w - 1].iter().all(|x| off(&at(*x, y), &k) <= 6)).then_some(k)
}
/// How many rows that line has. The shadows of the islands may lie on it, so not all of it has to be the same.
pub fn frame(bgra: &[u8], w: usize, h: usize, top: bool) -> Option<usize> {
    let k = framed(bgra, w, h)?;
    let like = |d: usize| {
        let y = if top { d } else { h - 1 - d };
        let all: Vec<usize> = (0..w).step_by(8).collect();
        let n = all.iter().filter(|x| {
            let q = &bgra[(y * w + **x) * 4..][..3];
            off(&[q[2], q[1], q[0]], &k) <= 8
        });
        n.count() as f32 / all.len() as f32
    };
    let n = (0..h).take_while(|d| like(*d) > 0.55).count();
    // Black all the way up is a black window, not a frame.
    ((2..=FRAME).contains(&n) && n < h && like(n) < 0.5).then_some(n)
}

/// What the ground is painted from. `hidden`: where something of ours was in front, from 0 to 1 along the row; what is
/// there is filled in from both sides. `None` when nothing could be seen at all.
pub fn ground(row: &[[u8; 3]], hidden: &[(f32, f32)]) -> Option<Vec<Rgb>> {
    let n = row.len();
    let k = n as f32;
    let seen: Vec<usize> = (0..n).filter(|i| !hidden.iter().any(|h| h.0 * k < *i as f32 + 1.0 && h.1 * k > *i as f32)).collect();
    if seen.is_empty() {
        return None;
    }
    let of = |i: usize| row[i].map(f32::from);
    let full: Vec<Rgb> = (0..n)
        .map(|i| {
            let at = seen.partition_point(|s| *s < i);
            match (at.checked_sub(1).map(|a| seen[a]), seen.get(at)) {
                (_, Some(b)) if *b == i => of(i),
                (Some(a), Some(b)) => {
                    let t = (i - a) as f32 / (b - a) as f32;
                    let (p, q) = (of(a), of(*b));
                    [0, 1, 2].map(|c| p[c] + (q[c] - p[c]) * t)
                }
                (Some(a), None) => of(a),
                (None, Some(b)) => of(*b),
                (None, None) => unreachable!(),
            }
        })
        .collect();
    // Neighbours run into each other.
    const SOFT: [f32; 4] = [0.30, 0.22, 0.10, 0.03];
    Some(
        (0..n)
            .map(|i| {
                [0, 1, 2].map(|c| {
                    let v = |d: isize| full[(i as isize + d).clamp(0, n as isize - 1) as usize][c];
                    SOFT[0] * v(0) + (1..4).map(|d| SOFT[d as usize] * (v(d) + v(-d))).sum::<f32>()
                })
            })
            .collect(),
    )
}

/// How far two of them are apart, where they differ most.
pub fn apart(a: &[Rgb], b: &[Rgb]) -> f32 {
    if a.len() != b.len() {
        return f32::MAX;
    }
    a.iter().zip(b).flat_map(|(p, q)| (0..3).map(move |c| (p[c] - q[c]).abs())).fold(0.0, f32::max)
}

fn smooth(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}
/// A little unevenness, always the same, so that slow changes of colour show no steps.
fn grain(x: usize, y: usize) -> f32 {
    let n = (x as u32).wrapping_mul(374_761_393) ^ (y as u32).wrapping_mul(668_265_263);
    let n = (n ^ (n >> 13)).wrapping_mul(1_274_126_177);
    (n >> 24) as f32 / 255.0 - 0.5
}

/// The ground as a picture, one point wide for each part and `h` high; BGRA. Its first row, the last one with `top`,
/// has exactly the colours of the window, so there is no edge.
pub fn floor(g: &[Rgb], h: usize, top: bool) -> Vec<u8> {
    let deep = if dead(g) { 0.25 } else { 0.0 };
    let mut out = Vec::with_capacity(g.len() * h * 4);
    for y in 0..h {
        let d = if top { h - 1 - y } else { y } as f32 / (h.max(2) - 1) as f32;
        let k = 1.0 - deep * smooth(d);
        for (x, q) in g.iter().enumerate() {
            let n = if d == 0.0 { 0.0 } else { grain(x, y) };
            let v = |c: usize| (q[c] * k + n).round().clamp(0.0, 255.0) as u8;
            out.extend([v(2), v(1), v(0), 255]);
        }
    }
    out
}

/// The dark strip: nearly black, and a line a little lighter where the window above it ends. `w`×`h`, BGRA.
pub fn dark(w: usize, h: usize, top: bool) -> Vec<u8> {
    let edge = if top { h - 1 } else { 0 };
    (0..h).flat_map(|y| std::iter::repeat_n(if y == edge { [36, 39, 37, 255] } else { [12, 14, 12, 255] }, w)).flatten().collect()
}

/// One band of light: how often it rises and falls along the screen, where it begins, how strong and how high it is.
struct Band {
    waves: (f32, f32, f32),
    phase: f32,
    strong: f32,
    line: f32,
    tone: Color,
}
/// Two layers that pass each other.
fn bands(accent: Color, layer: usize) -> Vec<Band> {
    let (h, s, l) = accent.hsl();
    let deep = Color::from_hsl(h, s, l * 0.76);
    let cool = Color::from_hsl(h + 22.0, s, l * 0.72);
    match layer {
        0 => vec![Band { waves: (1.0, 1.0, 1.0), phase: 0.4, strong: 0.62, line: 0.62, tone: deep }, Band { waves: (3.0, 1.0, 3.0), phase: 4.4, strong: 0.42, line: 0.70, tone: cool }],
        _ => vec![Band { waves: (2.0, 1.0, 2.0), phase: 2.2, strong: 0.5, line: 0.78, tone: accent }],
    }
}
/// The light of one layer, `w`×`h`, premultiplied BGRA. Its right side goes on where its left side begins.
pub fn light(accent: Color, layer: usize, w: usize, h: usize, top: bool) -> Vec<u8> {
    let bands = bands(accent, layer);
    let mut out = Vec::with_capacity(w * h * 4);
    for y in 0..h {
        let d = if top { h - 1 - y } else { y } as f32 / (h.max(2) - 1) as f32;
        for x in 0..w {
            let u = x as f32 / w as f32 * TAU;
            let mut q = [0.0f32; 4];
            for b in &bands {
                let line = b.line - 0.3 * (b.waves.0 * u + b.phase).sin() * (b.waves.1 * u + b.phase).cos();
                let up = smooth((d - line) / 0.75 + 0.45) * smooth(d * 5.0);
                let a = b.strong * up * (0.5 + 0.5 * (b.waves.2 * u + b.phase).sin().powi(2));
                let t = [b.tone.b, b.tone.g, b.tone.r, 1.0];
                (0..4).for_each(|c| q[c] = q[c] * (1.0 - a) + t[c] * a);
            }
            let n = if q[3] < 0.004 { 0.0 } else { grain(x, y) };
            let a = (q[3] * 255.0 + n).round().clamp(0.0, 255.0);
            let v = |c: usize| (q[c] * 255.0 + n).round().clamp(0.0, a) as u8;
            out.extend([v(0), v(1), v(2), a as u8]);
        }
    }
    out
}
/// The dark that goes with the light.
const FIXED: Rgb = [28.0; 3];
/// One look for everything but white: dark, with the light. A dark window keeps its own dark, so
/// that no edge is seen. Any other one gets this one. A white one runs on as it is.
pub fn settled(g: Vec<Rgb>) -> Vec<Rgb> {
    let white = |q: &&Rgb| 0.299 * q[0] + 0.587 * q[1] + 0.114 * q[2] > 140.0;
    if dead(&g) || g.iter().filter(white).count() * 2 > g.len() {
        return g;
    }
    vec![FIXED; g.len()]
}
/// Is it black, or a grey that is nearly black? That is where the light is.
pub fn dead(g: &[Rgb]) -> bool {
    let dead = |q: &&Rgb| {
        let (most, least) = (q.iter().fold(0.0f32, |a, b| a.max(*b)), q.iter().fold(255.0f32, |a, b| a.min(*b)));
        most < 72.0 && most - least < 22.0
    };
    g.iter().filter(dead).count() * 4 > g.len() * 3
}

/// How much of the light there is.
pub fn strength(dead: bool) -> f32 {
    if dead {
        0.9
    } else {
        0.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use smooth_shapes::color::rgb;

    fn page(w: usize, h: usize, f: impl Fn(usize, usize) -> [u8; 3]) -> Vec<u8> {
        (0..h).flat_map(|y| (0..w).map(move |x| (x, y))).flat_map(|(x, y)| [f(x, y)[2], f(x, y)[1], f(x, y)[0], 255]).collect()
    }

    #[test]
    fn the_dark_strip_is_dark_and_has_one_line() {
        for top in [false, true] {
            let p = dark(4, 58, top);
            assert_eq!(p.len(), 4 * 58 * 4);
            let of = |y: usize| p[y * 16];
            let lines: Vec<usize> = (0..58).filter(|y| of(*y) > 30).collect();
            assert_eq!(lines, [if top { 57 } else { 0 }]);
            assert!(p.chunks(4).all(|q| q[3] == 255 && q[..3].iter().all(|v| *v < 40)));
        }
    }
    #[test]
    fn letters_at_the_foot_of_a_page_do_not_show() {
        // Black letters on white cover a third of it.
        let p = page(1920, 8, |x, _| if x % 9 < 3 { [0; 3] } else { [255; 3] });
        let r = row(&p, 1920, 8);
        assert_eq!(r.len(), PARTS);
        assert!(r.iter().all(|q| *q == [255; 3]));
        assert!(row(&p, 1920, 9).is_empty(), "less was read than asked for");
        assert!(row(&[], 0, 0).is_empty());
    }
    #[test]
    fn two_windows_side_by_side_keep_their_colours() {
        let p = page(1920, 8, |x, _| if x < 960 { [20, 20, 20] } else { [250, 240, 230] });
        let g = ground(&row(&p, 1920, 8), &[]).unwrap();
        assert!(apart(&g[..8], &[[20.0; 3]; 8]) < 0.6);
        assert!(apart(&g[120..], &[[250.0, 240.0, 230.0]; 8]) < 3.0);
        assert!(dead(&g[..60]) && !dead(&g[68..]));
    }
    #[test]
    fn what_is_ours_is_filled_in_from_both_sides() {
        let mut r = vec![[40u8; 3]; PARTS];
        r[50..70].fill([255, 0, 255]);
        r[100..].fill([80; 3]);
        let g = ground(&r, &[(50.0 / 128.0, 70.0 / 128.0)]).unwrap();
        assert!(g[40..80].iter().all(|q| q[0] < 41.0 && q[1] > 39.0), "nothing of the pink is left");
        // Half a part is enough to leave it out.
        assert!(ground(&r, &[(49.5 / 128.0, 69.2 / 128.0)]).unwrap()[60][1] > 39.0);
        assert!(ground(&r, &[(0.0, 1.0)]).is_none());
        let g = ground(&r, &[(-0.1, 0.9)]).unwrap();
        assert!((g[0][0] - 80.0).abs() < 1.5, "only the right end was seen");
        assert!(ground(&[], &[]).is_none());
    }
    #[test]
    fn there_is_no_edge_where_the_window_ends() {
        let g = vec![[25.0, 26.0, 27.0]; PARTS];
        for top in [false, true] {
            let (h, f) = (58, floor(&g, 58, top));
            assert_eq!(f.len(), PARTS * h * 4);
            let seam = if top { h - 1 } else { 0 };
            assert!(f[seam * PARTS * 4..][..PARTS * 4].chunks(4).all(|q| q == [27, 26, 25, 255]));
            for layer in 0..2 {
                let l = light(rgb(0x4ade80), layer, 480, h, top);
                assert!(l[seam * 480 * 4..][..480 * 4].iter().all(|v| *v == 0), "nor does the light begin with one");
                let far = if top { 0 } else { h - 1 };
                let row = &l[far * 480 * 4..][..480 * 4];
                assert!(row.chunks(4).any(|q| q[3] > 60), "and at the edge of the screen there is some");
            }
        }
    }
    #[test]
    fn the_light_goes_round_without_a_seam_and_is_premultiplied() {
        for layer in 0..2 {
            let (w, h) = (480, 58);
            let l = light(rgb(0x4ade80), layer, w, h, false);
            for y in 0..h {
                let q = |x: usize| &l[(y * w + x) * 4..][..4];
                assert!((0..4).all(|c| q(0)[c].abs_diff(q(w - 1)[c]) <= 4), "row {y}");
                assert!((0..w).all(|x| q(x)[..3].iter().all(|v| *v <= q(x)[3])));
            }
        }
    }
    #[test]
    fn everything_but_white_has_the_same_look() {
        for (q, light) in [([0.0; 3], true), ([24.0, 24.0, 28.0], true), ([60.0; 3], true), ([102.0, 0.0, 0.0], true), ([20.0, 40.0, 90.0], true), ([0.0, 122.0, 204.0], true), ([128.0; 3], true), ([255.0; 3], false), ([225.0, 230.0, 240.0], false)] {
            let g = settled(vec![q; PARTS]);
            assert_eq!((dead(&g), strength(dead(&g)) > 0.0), (light, light), "{q:?}");
            // A dark window and a white one keep their own colour, so no edge is seen there.
            let own = q.iter().all(|c| *c < 72.0) && q[2] - q[0] < 22.0 && q[0] < 72.0 || !light;
            assert_eq!(g[0] == q, own, "{q:?}");
            assert!(own || g.iter().all(|p| *p == FIXED), "{q:?}");
            let last = floor(&g, 58, false)[57 * PARTS * 4 + 2] as f32;
            assert!(light || (last - q[0]).abs() <= 1.0, "no shade on white: {q:?} {last}");
        }
        // A white window beside a black one goes by the larger one.
        let half = |n: usize| {
            let mut g = vec![[20.0; 3]; PARTS];
            g[..n].fill([250.0; 3]);
            settled(g)
        };
        assert!(half(50) == vec![FIXED; PARTS] && half(80)[..80] == vec![[250.0; 3]; 80] && !dead(&half(80)));
    }
    #[test]
    fn big_letters_do_not_colour_the_strip_and_a_side_bar_stays() {
        let mut r = vec![[102u8, 0, 0]; PARTS];
        r[..4].fill([20; 3]);
        for i in [30, 31, 33, 34, 35, 60, 61, 62, 63, 64] {
            r[i] = [255, 190, 180];
        }
        r[100..].fill([240; 3]);
        calm(&mut r);
        assert!(r[..4].iter().all(|q| *q == [20; 3]) && r[4..100].iter().all(|q| *q == [102, 0, 0]) && r[100..].iter().all(|q| *q == [240; 3]));
        calm(&mut []);
        calm(&mut [[1; 3]; 2]);
    }
    #[test]
    fn the_frame_of_a_program_is_found() {
        // Like Spotify: seven black rows below a red page, black on both sides, and letters in the page.
        let spotify = |x: usize, y: usize| if y >= 14 || !(7..1913).contains(&x) { [0, 0, 0] } else if x % 90 < 30 { [255, 190, 180] } else { [102, 0, 0] };
        assert_eq!(frame(&page(1920, 21, spotify), 1920, 21, false), Some(7));
        assert_eq!(framed(&page(1920, 21, spotify), 1920, 21), Some([0; 3]));
        assert_eq!(frame(&page(1920, 21, |x, y| spotify(x, 20 - y)), 1920, 21, true), Some(7));
        // The shadows of the islands on a grey one.
        let grey = |x: usize, y: usize| if y >= 14 || !(7..1913).contains(&x) { if (540..1380).contains(&x) { [30; 3] } else { [48; 3] } } else { [102, 0, 0] };
        assert_eq!(frame(&page(1920, 21, grey), 1920, 21, false), Some(7));
        // A black window, a page with a line at its foot, a status bar, white, and nothing.
        assert_eq!(frame(&page(1920, 21, |_, _| [0; 3]), 1920, 21, false), None);
        assert_eq!(frame(&page(1920, 21, |_, y| if y >= 14 { [0; 3] } else { [250; 3] }), 1920, 21, false), None);
        assert_eq!(frame(&page(1920, 21, |x, y| if y >= 3 || !(7..1913).contains(&x) { [0; 3] } else { [250; 3] }), 1920, 21, false), None);
        assert_eq!(frame(&[], 1920, 21, false), None);
    }
    #[test]
    fn green_stays_green() {
        for layer in 0..2 {
            for q in light(rgb(0x4ade80), layer, 240, 58, false).chunks(4).filter(|q| q[3] > 30) {
                assert!(q[1] > q[0] && q[1] > q[2], "{q:?}");
            }
        }
    }
}
