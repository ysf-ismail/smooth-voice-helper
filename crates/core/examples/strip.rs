//! The strip behind the bar as a picture, for looking at it without the bar:
//! `strip <rows.bgra> <width> <rows> <height> <#accent> <out.bgra>`.
use smooth_core::aurora::*;
use smooth_core::color::Color;

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let n = |i: usize| a[i].parse::<usize>().unwrap();
    let (w, rows, h) = (n(1), n(2), n(3));
    let row = row(&std::fs::read(&a[0]).unwrap(), w, rows);
    let g = ground(&row, &[]).unwrap();
    let (floor, k) = (floor(&g, h, false), strength(bright(&g)));
    let lights = [0, 1].map(|i| light(Color::parse(&a[4]).unwrap(), i, w / 4, h, false));
    let mut out = Vec::with_capacity(w * h * 4);
    for y in 0..h {
        for x in 0..w {
            let mut q = [0, 1, 2].map(|c| floor[(y * PARTS + x * PARTS / w) * 4 + c] as f32);
            for (l, at) in lights.iter().zip([0.12, 0.62]) {
                let p = &l[(y * (w / 4) + (x / 4 + (at * w as f32 / 4.0) as usize) % (w / 4)) * 4..][..4];
                (0..3).for_each(|c| q[c] = q[c] * (1.0 - k * p[3] as f32 / 255.0) + k * p[c] as f32);
            }
            out.extend([q[0] as u8, q[1] as u8, q[2] as u8, 255]);
        }
    }
    std::fs::write(&a[5], out).unwrap();
}
