//! Windows that fill the screen float over the wallpaper. Windows itself draws them with square corners, so the wallpaper is
//! laid over what sticks out of a round one.

/// How far such a window is from the edges of the screen, and how round it is, in units of the interface.
pub const GAP: f32 = 9.0;
pub const ROUND: f32 = 13.0;

/// How much of a pixel lies outside a quarter circle of radius `r` around the inner corner of its square.
fn outside(x: usize, y: usize, r: usize) -> f32 {
    const N: usize = 4;
    let at = |i: usize, k: usize| r as f32 - (i as f32 + (k as f32 + 0.5) / N as f32);
    let out = (0..N * N).filter(|k| at(x, k % N).hypot(at(y, k / N)) > r as f32).count();
    out as f32 / (N * N) as f32
}

/// The four pieces of wallpaper, each `r` pixels wide: left and right at the top, then at the bottom. `area` is the window:
/// `left, top, right, bottom` on a screen of `w` by `h`, whose picture is `bgra`. They come back premultiplied.
pub fn corners(bgra: &[u8], (w, h): (usize, usize), (l, t, right, b): (usize, usize, usize, usize), r: usize) -> Option<[Vec<u8>; 4]> {
    if bgra.len() != w * h * 4 || r == 0 || right > w || b > h || right < l + 2 * r || b < t + 2 * r {
        return None;
    }
    Some([(false, false), (true, false), (false, true), (true, true)].map(|(far, low)| {
        let (x0, y0) = (if far { right - r } else { l }, if low { b - r } else { t });
        let mut out = Vec::with_capacity(r * r * 4);
        for y in 0..r {
            for x in 0..r {
                let k = outside(if far { r - 1 - x } else { x }, if low { r - 1 - y } else { y }, r);
                let at = ((y0 + y) * w + x0 + x) * 4;
                out.extend(bgra[at..at + 3].iter().map(|c| (*c as f32 * k).round() as u8));
                out.push((255.0 * k).round() as u8);
            }
        }
        out
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_what_is_outside_of_a_round_corner_is_covered() {
        let (w, h, r) = (60, 40, 10);
        // Every pixel says where it is.
        let all: Vec<u8> = (0..w * h).flat_map(|i| [(i % w) as u8, (i / w) as u8, 200, 255]).collect();
        let c = corners(&all, (w, h), (5, 5, 55, 33), r).unwrap();
        let px = |i: usize, x: usize, y: usize| &c[i][(y * r + x) * 4..][..4];
        assert_eq!((px(0, 0, 0), px(1, 9, 0), px(2, 0, 9), px(3, 9, 9)), (&[5, 5, 200, 255][..], &[54, 5, 200, 255][..], &[5, 32, 200, 255][..], &[54, 32, 200, 255][..]));
        for (i, (x, y)) in [(9, 9), (0, 9), (9, 0), (0, 0)].into_iter().enumerate() {
            assert_eq!(px(i, x, y), [0; 4], "the inner side of corner {i} is the window's own");
        }
        for one in &c {
            let area: f32 = one.chunks_exact(4).map(|p| p[3] as f32 / 255.0).sum();
            let real = (r * r) as f32 * (1.0 - std::f32::consts::FRAC_PI_4);
            assert!((area - real).abs() < 0.8, "{area} {real}");
            assert!(one.chunks_exact(4).all(|p| p[..3].iter().all(|c| *c <= p[3])), "premultiplied");
        }
        // Mirrored, they are the same shape.
        assert!((0..r * r).all(|i| c[0][i * 4 + 3] == c[1][(i / r * r + r - 1 - i % r) * 4 + 3]));
    }
    #[test]
    fn what_does_not_fit_gets_none() {
        let all = vec![255u8; 40 * 40 * 4];
        for (area, r) in [((0, 0, 41, 40), 5), ((0, 0, 40, 41), 5), ((10, 0, 15, 40), 5), ((0, 38, 40, 40), 5), ((0, 0, 40, 40), 0)] {
            assert!(corners(&all, (40, 40), area, r).is_none(), "{area:?} {r}");
        }
        assert!(corners(&all[4..], (40, 40), (0, 0, 40, 40), 5).is_none() && corners(&all, (40, 40), (0, 0, 40, 40), 5).is_some());
    }
}
