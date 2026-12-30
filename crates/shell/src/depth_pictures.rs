//! Alt+Tab in depth, drawn by the test itself: the panel as it is painted, and on it the cards where the compositor would
//! have them, with made-up windows in place of the live pictures. With SMOOTH_PICTURES set to a folder they are saved.
use super::*;
use crate::look;
use crate::render::{glass, tests, view};
use crate::state::*;
use crate::views;
use smooth_compose::stage::paint_face;
use smooth_compose::{Bitmap, Gfx};
use smooth_core::color::{rgb, Palette};
use smooth_core::config::{MotionStyle, SwitcherLook};
use smooth_core::stack::{matrix, Look, LIT, SEEN, SHADE};
use smooth_core::rect;
use std::rc::Rc;
use windows::core::w;
use windows::Win32::UI::WindowsAndMessaging::{CreateWindowExW, DestroyWindow, WS_POPUP};

const CTX: Ctx = Ctx { apps: 10, monitor: 1, w: 1920.0, h: 1080.0 };
const ROOM: f32 = 26.0;

/// `n` windows of several shapes, every fifth one minimised.
fn open(st: &mut State, n: usize) {
    let like = st.wins.clone();
    let owner = st.owner.clone();
    st.wins = (0..n)
        .map(|i| {
            let mut w = like[i % like.len()].clone();
            let of = owner.get(&w.hwnd).cloned().unwrap_or_default();
            w.hwnd = 1000 + i as isize;
            w.minimized = i % 5 == 3;
            st.owner.insert(w.hwnd, of);
            w
        })
        .collect();
    st.switch = st.wins.iter().map(|w| w.hwnd).collect();
    st.shapes = st.wins.iter().enumerate().filter(|(_, w)| !w.minimized).map(|(i, w)| (w.hwnd, [(1920.0, 1032.0), (1100.0, 800.0), (760.0, 940.0), (1600.0, 900.0), (480.0, 620.0), (2200.0, 700.0)][i % 6])).collect();
}

fn made(dark: bool, how: SwitcherLook, n: usize, chosen: usize) -> State {
    let mut st = crate::render::demo(dark, None, Some(rgb(0x4ade80)));
    st.cfg.look.alt_tab = how;
    st.pal = Palette::new(dark, st.accent, st.cfg.look.tint);
    open(&mut st, n);
    st.selected = chosen;
    st
}

/// What a card carries, flat, with room around it for the shadow.
fn flat(gfx: &Rc<Gfx>, st: &State, window: isize, (w, h): (f32, f32), app: &str, lit: f32, shade: f32, zoom: f32) -> Rc<Bitmap> {
    let (fw, fh) = (w + 2.0 * ROOM, h + 2.0 * ROOM);
    let (pw, ph) = ((fw * zoom).ceil() as u32, (fh * zoom).ceil() as u32);
    let (ground, edge, rim) = colours(st);
    let px = gfx
        .offscreen(pw, ph, zoom, |p| {
            let card = rect(ROOM, ROOM, w, h);
            paint_face(p, card, RADIUS, ground);
            if window == 0 {
                let side = 96.0_f32.min(h * 0.5).min(w * 0.5);
                icon(st, app, p, card.center(side, side));
            } else {
                // A made-up window: a title bar and some lines, different for each.
                let n = window as u32;
                p.fill(card, RADIUS, rgb([0xf4f5f7, 0x1e1f26, 0xffffff, 0x10233a, 0xfbf7ef, 0x202124][n as usize % 6]));
                p.fill(rect(card.x, card.y, w, 34.0), RADIUS, rgb([0xdadde3, 0x2c2e38, 0xe8eaed, 0x1b3655, 0xefe6d4, 0x2f3033][n as usize % 6]));
                for i in 0..((h - 70.0) / 26.0) as u32 {
                    let wide = w * (0.25 + 0.55 * (((n * 7 + i * 13) % 11) as f32 / 11.0));
                    p.fill(rect(card.x + 28.0, card.y + 56.0 + i as f32 * 26.0, wide, 9.0), 4.5, rgb(0x8a8f9a).alpha(0.55));
                }
            }
            if shade > 0.0 {
                p.fill(card, RADIUS, Color::BLACK.alpha(shade));
            }
            p.stroke(card.inset(0.5, 0.5), RADIUS, 1.0, edge);
            if lit > 0.0 {
                p.stroke(card.inset(-1.0, -1.0), RADIUS + 1.0, 2.0, rim.alpha(lit));
            }
        })
        .unwrap();
    Bitmap::new(pw, ph, px)
}

#[derive(Clone, Copy)]
enum Over {
    Dark,
    Light,
    Busy,
}

/// The panel with its cards, `after` seconds after Tab took it one further (none: at rest).
fn draw(gfx: &Rc<Gfx>, st: &mut State, over: Over, zoom: f32, after: Option<f64>) -> (u32, u32, Vec<u8>) {
    let what = What::Switcher;
    let (w, h) = views::switcher::size(st, CTX);
    let panel = rect(30.0, 30.0, w, h);
    let (pw, ph) = (((w + 60.0) * zoom) as u32, ((h + 60.0) * zoom) as u32);
    let mut deck = Deck::default();
    let px = gfx
        .offscreen(pw, ph, zoom, |p| {
            let screen = p.area();
            match over {
                Over::Dark => p.fill(screen, 0.0, rgb(0x15171c)),
                Over::Light => p.fill(screen, 0.0, rgb(0xeef0f3)),
                Over::Busy => {
                    for y in 0..(screen.h / 61.0) as i32 + 1 {
                        for x in 0..(screen.w / 97.0) as i32 + 1 {
                            let c = [0xe07a3f, 0xf4f4f0, 0x2a9d8f, 0xf2c14e, 0x22333b, 0x3a7bd5, 0xc8453b, 0x7cb342][(x + 3 * y) as usize % 8];
                            p.fill(rect(x as f32 * 97.0, y as f32 * 61.0, 97.0, 61.0), 0.0, rgb(c));
                        }
                    }
                }
            }
            glass(p, &look::skin(st, &what, false), st.pal.dark, None, screen, panel, views::radius(&what, panel.h));
            let out = view(p, st, CTX, &what, panel);
            // All that can be clicked is inside the panel.
            assert!(out.spots.iter().all(|s| s.r.x >= -1.0 && s.r.y >= -1.0 && s.r.right() <= panel.w + 1.0 && s.r.bottom() <= panel.h + 1.0), "{:?}", out.spots.iter().map(|s| s.r).collect::<Vec<_>>());
            let Some(depth) = out.stage else { return };
            let (corner, stage) = pixels(panel, depth, CTX, 1.0);
            deal(&mut deck, st, depth, stage, 1.0);
            let mut time = 10.0;
            if let Some(after) = after {
                st.selected = (st.selected + 1) % st.switch.len();
                deal(&mut deck, st, depth, stage, 10.0);
                time += after;
            }
            for c in &deck.cards {
                let (window, size, app) = face(st, stage, c);
                let pose = c.pose(time);
                if pose[SEEN] <= 0.01 {
                    continue;
                }
                let pic = flat(gfx, st, window, size, &app, pose[LIT], pose[SHADE], zoom);
                // Its corner is that of the card, so the room around it is taken back before it is laid down.
                let mut m = matrix(stage, size, &pose);
                for i in 0..4 {
                    m[3][i] -= ROOM * m[0][i] + ROOM * m[1][i];
                }
                for i in 0..4 {
                    m[i][0] += m[i][3] * corner.0;
                    m[i][1] += m[i][3] * corner.1;
                }
                // Flat cards have no depth of their own; D2D wants a matrix it could turn back.
                m[2][2] = 1.0;
                p.leaning(&pic, (size.0 + 2.0 * ROOM, size.1 + 2.0 * ROOM), m, pose[SEEN]);
            }
        })
        .unwrap();
    (pw, ph, px)
}

fn keep(name: &str, (w, h, px): (u32, u32, Vec<u8>)) {
    if let Some(dir) = std::env::var("SMOOTH_PICTURES").ok().filter(|v| !v.is_empty()) {
        let _ = std::fs::create_dir_all(&dir);
        let p = smooth_platform::image::Pixels { w, h, bgra: px };
        smooth_platform::image::save_png(&std::path::Path::new(&dir).join(format!("{name}.png")), &p).unwrap();
    }
}

#[test]
fn alt_tab_in_depth_can_be_looked_at() {
    tests::drawing(|gfx| {
        for (look, how) in [("stack", SwitcherLook::Stack), ("flow", SwitcherLook::Flow)] {
            for (name, over, dark) in [("dark", Over::Dark, true), ("light", Over::Light, false), ("busy", Over::Busy, true)] {
                for zoom in [1.0, 1.5] {
                    let mut st = made(dark, how, 7, 1);
                    keep(&format!("{look}-{name}-{}", (zoom * 100.0) as u32), draw(&gfx, &mut st, over, zoom, None));
                }
            }
            for n in [1, 2, 3, 60] {
                let mut st = made(true, how, n, 0);
                keep(&format!("{look}-{n}-windows"), draw(&gfx, &mut st, Over::Busy, 1.0, None));
            }
            let mut st = made(true, how, 9, 3);
            keep(&format!("{look}-minimised"), draw(&gfx, &mut st, Over::Dark, 1.0, None));
            for after in [0.05, 0.11] {
                let mut st = made(true, how, 7, 1);
                keep(&format!("{look}-moving-{}", (after * 1000.0) as u32), draw(&gfx, &mut st, Over::Dark, 1.0, Some(after)));
            }
        }
        let mut st = made(true, SwitcherLook::Stack, 0, 0);
        st.drafts.entry(Field::Filter).or_default().insert("zzz");
        keep("stack-nothing", draw(&gfx, &mut st, Over::Dark, 1.0, None));
    });
}

#[test]
fn only_no_animations_keep_the_grid() {
    let mut st = made(true, SwitcherLook::Stack, 4, 0);
    assert_eq!(views::switcher::depth(&st), Some(Look::Stack));
    st.cfg.look.style = MotionStyle::Calm;
    assert_eq!(views::switcher::depth(&st), Some(Look::Stack));
    st.cfg.look.style = MotionStyle::Springy;
    st.look.animations = false;
    assert_eq!(views::switcher::depth(&st), None);
    (st.look.animations, st.cfg.look.alt_tab) = (true, SwitcherLook::Grid);
    assert_eq!(views::switcher::depth(&st), None);
}

/// Every call the compositor gets, on a window that is never shown. A live picture needs a real window on the screen.
#[test]
fn the_compositor_takes_the_cards() {
    tests::drawing(|gfx| {
        let window = unsafe { CreateWindowExW(Default::default(), w!("Static"), None, WS_POPUP, 0, 0, 1600, 900, None, None, None, None) }.unwrap();
        let mut thumbs = Thumbs::new(&gfx, window.0 as isize);
        let mut deck = Deck::default();
        for (how, look) in [(SwitcherLook::Stack, Look::Stack), (SwitcherLook::Flow, Look::Flow)] {
            let st = &mut made(true, how, 9, 0);
            // None of these windows is real: they all come with their icons.
            let at = Depth { at: rect(16.0, 50.0, 1460.0, 700.0), look };
            for k in [1.0, 1.5] {
                for chosen in [0, 1, 2, 8, 0, 4] {
                    st.selected = chosen;
                    show(&mut thumbs, &mut deck, st, CTX, Some((rect(20.0, 20.0, 1500.0, 860.0), at)), k).unwrap();
                    assert!(thumbs.staged());
                }
            }
            show(&mut thumbs, &mut deck, st, CTX, None, 1.0).unwrap();
            assert!(!thumbs.staged() && deck.cards.is_empty());
        }
        drop(thumbs);
        let _ = unsafe { DestroyWindow(window) };
    });
}
