//! The bar on its strip in every state it can be in, as it is drawn on the screen. Nothing may stick out of its island.
//! With SMOOTH_PICTURES set to a folder the test also saves what it drew, for looking at it; SMOOTH_ICONS is a folder with
//! `1.png` and so on for the programs and `cover.png` for the song.
use super::*;
use smooth_core::claude::Chat;
use smooth_core::config::{Dress, Size};
use smooth_core::remind::Reminder;
use std::path::Path;

const GREEN: Color = rgb(0x4ade80);
/// What is to be seen of the window above the strip.
const ABOVE: f32 = 18.0;

fn his() -> State {
    let mut st = demo(true, None, Some(GREEN));
    (st.cfg.general.size, st.cfg.search.wake) = (Size::Small, true);
    st.cfg.bar.order = vec![Island::Claude, Island::Apps, Island::Pill, Island::Status, Island::Memory];
    (st.look.h24, st.now, st.day) = (false, Date::new(2026, 12, 26).at(15 * 60 + 5), Date::new(2026, 12, 26));
    let t = os::util::now();
    st.chats = (0..3).map(|i| Chat { id: format!("{i}"), title: "Notes".into(), folder: "Notes".into(), phase: Phase::Working, since: t, updated: t }).collect();
    st.battery = Some(os::power::Battery { percent: 100, charging: true, plugged: true, saver: false, minutes: None });
    st.stats.mem_used = st.stats.mem_total / 100 * 83;
    (st.code, st.events, st.own) = (None, vec![], vec![]);
    st.attention.clear();
    // Without the weather in the picture.
    (st.weather, st.net.bars, st.sound.volume) = (None, 4, 0.7);
    programs(&mut st, 6);
    for i in [0, 2, 5] {
        st.tasks[i].windows = vec![100 + i as isize];
    }
    st.tasks[1].windows = vec![21];
    st
}
fn programs(st: &mut State, n: usize) {
    st.apps = (1..=n).map(|i| os::apps::App { id: format!("app{i}"), name: format!("{} Program", (b'A' + i as u8 - 1) as char), ..Default::default() }).collect();
    st.tasks = (1..=n).map(|i| Task { id: format!("app{i}"), windows: vec![], pinned: i <= 6 }).collect();
}

/// Nine states, a program that is starting and what the assistant says in the pill, and the island the pointer is on.
fn states() -> Vec<(&'static str, State, Option<Island>)> {
    let with = |name, lit, change: &dyn Fn(&mut State)| {
        let mut st = his();
        change(&mut st);
        (name, st, lit)
    };
    let soon = Instant::now() + Duration::from_secs(600);
    vec![
        with("1 at rest with music", None, &|_| {}),
        with("2 no music", None, &|st| st.track = None),
        with("3 pointing", Some(Island::Status), &|_| {}),
        with("4 something wanted", None, &|st| {
            st.chats[0].phase = Phase::Approval;
            st.attention.insert(102);
        }),
        with("5 a message", None, &|st| {
            st.notes[0].aumid = "app6".into();
            st.toast = Some(Toast { no: 1, note: st.notes[0].clone(), until: soon, to: To::Sender });
        }),
        with("6 microphone off", None, &|st| st.cfg.search.wake = false),
        with("7 ten open programs", None, &|st| {
            programs(st, 16);
            st.tasks[6..].iter_mut().enumerate().for_each(|(i, t)| t.windows = vec![200 + i as isize; 1 + i % 2]);
            st.tasks[1].windows = vec![21];
        }),
        with("8 size Normal", None, &|st| st.cfg.general.size = Size::Normal),
        with("9 Arabic song", None, &|st| {
            let t = st.track.as_mut().unwrap();
            (t.title, t.artist) = ("أغنية الصباح الجميل".into(), "فرقة البيت".into());
        }),
        with("10 a program starts", None, &|st| st.starting = vec![("app4".into(), soon)]),
        with("11 the assistant works", None, &|st| {
            st.work = vec![Job { id: 1, said: "read the list".into(), since: Instant::now(), step: "Reading the list of ferries".into(), answer: None, seen: false }];
        }),
        with("12 the microphone is off", None, &|st| (st.cfg.search.wake, st.mic_until) = (false, Some(soon))),
        with("13 a reminder", None, &|st| {
            st.reminders = vec![Reminder { id: 1, text: "Call the plumber".into(), at: st.now - 30, wake: false, told: false }];
            st.due = vec![1];
        }),
    ]
}

/// A window that stands on the strip. `y` is counted from the top of what is to be seen of it.
#[derive(Clone, Copy)]
enum Over {
    Dark,
    Light,
    /// Bright and dark things of every colour next to each other.
    Busy,
}
impl Over {
    const ALL: [(&'static str, Over); 3] = [("dark", Over::Dark), ("light", Over::Light), ("busy", Over::Busy)];
    fn at(self, x: f32, y: f32) -> Color {
        const ALL: [u32; 8] = [0xe07a3f, 0xf4f4f0, 0x2a9d8f, 0xf2c14e, 0x22333b, 0x3a7bd5, 0xc8453b, 0x7cb342];
        match self {
            Over::Dark => rgb(0x191a19),
            Over::Light => rgb(0xf6f7f6),
            Over::Busy => rgb(ALL[((x / TILE).floor() as i32 + 3 * (y / STEP).floor() as i32).rem_euclid(8) as usize]),
        }
    }
}
const TILE: f32 = 37.0;
const STEP: f32 = 9.0;

/// What the compositor sees behind the glass: the window above and the strip, far out of focus and with a little more
/// colour, as `Glass` asks for it. One pixel for four units is enough for that.
fn haze(w: f32, h: f32, over: Over, strip: Color) -> Rc<Bitmap> {
    const CELL: f32 = 4.0;
    let (nw, nh, reach) = ((w / CELL).ceil() as i32, (h / CELL).ceil() as i32, 30.0 / Size::Small.factor() / CELL);
    let far = (reach * 2.5) as i32;
    let weigh = |q: i32| (-0.5 * (q as f32 / reach).powi(2)).exp();
    let all: f32 = (-far..=far).map(weigh).sum();
    let sum = |get: &dyn Fn(i32) -> [f32; 3]| (-far..=far).fold([0.0; 3], |s, q| [0, 1, 2].map(|i| s[i] + get(q)[i] * weigh(q) / all));
    let scene = |x: i32, y: i32| {
        let (x, y) = ((x.clamp(0, nw - 1) as f32 + 0.5) * CELL, (y.min(nh - 1) as f32 + 0.5) * CELL);
        let c = if y < ABOVE { over.at(x, y) } else { strip };
        [c.r, c.g, c.b]
    };
    let down: Vec<[f32; 3]> = (0..nh).flat_map(|y| (0..nw).map(move |x| (x, y))).map(|(x, y)| sum(&|q| scene(x, y + q))).collect();
    let mut px = vec![];
    for y in 0..nh {
        for x in 0..nw {
            let c = sum(&|q| down[(y * nw + (x + q).clamp(0, nw - 1)) as usize]);
            let grey = c[0] * 0.2126 + c[1] * 0.7152 + c[2] * 0.0722;
            let c = c.map(|v| ((grey + (v - grey) * 1.55).clamp(0.0, 1.0) * 255.0).round() as u8);
            px.extend([c[2], c[1], c[0], 255]);
        }
    }
    Bitmap::new(nw as u32, nh as u32, px)
}

/// The shadow of an island, as `GlassStyle` makes it for the screen.
fn shade(p: &Painter, r: Rect, col: Color, scale: f32) {
    let (reach, corner) = (34.0, 22.0_f32.min(r.h / 2.0));
    let a = rect(r.x - reach, r.y - reach + reach * 0.18, r.w + 2.0 * reach, r.h + 2.0 * reach);
    let (w, h) = ((a.w * scale) as u32, (a.h * scale) as u32);
    let mut px = Vec::with_capacity((w * h * 4) as usize);
    for y in 0..h {
        for x in 0..w {
            let far = |at: u32, all: f32, side: f32| ((at as f32 + 0.5) / scale - all / 2.0).abs() - side / 2.0 + corner;
            let (qx, qy) = (far(x, a.w, r.w), far(y, a.h, r.h));
            let d = qx.max(0.0).hypot(qy.max(0.0)) + qx.max(qy).min(0.0) - corner;
            let v = (smooth_compose::glass::shadow_at(d, reach) * 0.85).min(1.0) * col.a;
            px.extend([col.b * v, col.g * v, col.r * v, v].map(|v| (v * 255.0).round() as u8));
        }
    }
    p.image(&Bitmap::new(w, h, px), a, 0.0, 1.0);
}

fn draw(gfx: &Rc<Gfx>, st: &State, lit: Option<Island>, over: Over, zoom: f32) -> Pixels {
    let k = st.cfg.general.size.factor();
    let (sh, scale) = (&gfx.shared, k * zoom);
    let mut ctx = Ctx { apps: 0, monitor: 1, w: 1920.0 / k, h: 1080.0 / k };
    let mut all = layout::islands(st, sh, &mut ctx, None);
    all.retain(|i| i.0 != Island::Desktop);
    let (left, right) = (all[0].1.x - 24.0, all[all.len() - 1].1.right() + 24.0);
    let (w, h) = (right - left, ABOVE + layout::STRIP);
    // The strip as it is painted for the screen.
    let own = smooth_core::aurora::dark(1, 51, false);
    let at = |y: usize| Color { r: own[y * 4 + 2] as f32 / 255.0, g: own[y * 4 + 1] as f32 / 255.0, b: own[y * 4] as f32 / 255.0, a: 1.0 };
    let (line, ground) = (at(0), at(25));
    let soft = haze(w, h, over, ground);
    let (pw, ph) = ((w * scale) as u32, (h * scale) as u32);
    let bgra = gfx
        .offscreen(pw, ph, scale, |p| {
            let screen = p.area();
            // All of it at once first, so that no seams are to be seen.
            p.fill(screen, 0.0, over.at(0.0, 0.0));
            for y in 0..(ABOVE / STEP) as i32 {
                for x in 0..=(w / TILE) as i32 {
                    let (x, y) = (x as f32 * TILE, y as f32 * STEP);
                    p.fill(rect(x, y, TILE, STEP), 0.0, over.at(x + 1.0, y + 1.0));
                }
            }
            p.fill(rect(0.0, ABOVE, w, layout::STRIP), 0.0, ground);
            p.fill(rect(0.0, ABOVE, w, 1.0 / k), 0.0, line);
            for (i, r) in &all {
                let (what, on) = (What::Island(*i), lit == Some(*i));
                let mut r = r.offset(-left, ABOVE + layout::STRIP - ctx.h);
                if on {
                    r.y -= look::of(st).rise;
                }
                let skin = look::skin(st, &what, on);
                if skin.shade.a > 0.0 {
                    shade(p, r, skin.shade, scale);
                }
                glass(p, &Skin { shade: Color::BLACK.alpha(0.0), ..skin }, true, Some(&*soft), screen, r, views::radius(&what, r.h));
                // The light lies under everything else, so it has to be known before that is drawn.
                p.clip(rect(0.0, 0.0, 0.0, 0.0));
                let lights = view(p, st, ctx, &what, r).pulses;
                p.unclip();
                for (_, q, c) in lights {
                    let q = q.offset(r.x, r.y);
                    p.clip(r);
                    for n in 1..=16 {
                        let k = n as f32 / 16.0;
                        p.fill(q.center(q.w * k, q.h * k), q.h, c.alpha(0.055));
                    }
                    p.unclip();
                }
                let out = view(p, st, ctx, &what, r);
                // Everything that can be clicked, and every picture that moves on its own, has its place on the glass.
                let inside = |q: &Rect| q.x >= -0.5 && q.y >= -0.5 && q.right() <= r.w + 0.5 && q.bottom() <= r.h + 0.5;
                assert!(out.spots.iter().all(|s| inside(&s.r)) && out.sprites.iter().all(|s| inside(&s.r)), "{i:?} {r:?}");
                assert!(r.y >= ABOVE && r.bottom() <= ABOVE + layout::STRIP, "{i:?} {r:?}");
            }
        })
        .unwrap();
    Pixels { w: pw, h: ph, bgra }
}

/// An error in one of these would look like a graphics card that went away.
#[test]
fn the_light_under_a_program_can_be_made() {
    tests::drawing(|gfx| {
        for still in [false, true] {
            let p = smooth_compose::parts::Pulse::new(&gfx, rect(0.0, 0.0, 40.0, 28.0), GREEN, still).unwrap();
            p.place(rect(5.0, 5.0, 40.0, 28.0)).unwrap();
        }
    });
}

#[test]
fn every_state_of_the_bar_stays_on_its_strip() {
    tests::drawing(|gfx| {
        let var = |n: &str| std::env::var(n).ok().filter(|v| !v.is_empty());
        let (out, icons) = (var("SMOOTH_PICTURES"), var("SMOOTH_ICONS"));
        let picture = |n: String| {
            let p = icons.as_ref().and_then(|d| os::image::load(&format!("{d}/{n}.png"), 128).ok())?;
            Some(Bitmap::new(p.w, p.h, p.bgra))
        };
        let looks = [(1, Dress::Clear), (3, Dress::Heart)];
        for ((look, dress), (name, mut st, lit)) in looks.into_iter().flat_map(|l| states().into_iter().map(move |s| (l, s))) {
            st.cfg.bar.look = dress;
            for j in &mut st.work {
                j.since = Instant::now().checked_sub(Duration::from_secs(80)).unwrap_or(j.since);
            }
            for i in 1..=16 {
                st.icons.borrow_mut().insert(format!("app{i}"), picture(format!("{}", (i - 1) % 6 + 1)));
            }
            if let (Some(b), Some(k)) = (picture("cover".into()), &mut st.cover) {
                k.1 = b;
            }
            let Some(out) = &out else {
                draw(&gfx, &st, lit, Over::Dark, 1.0);
                continue;
            };
            for (over, window) in Over::ALL {
                for zoom in [1.0, 2.0, 3.0] {
                    let p = draw(&gfx, &st, lit, window, zoom);
                    os::image::save_png(&Path::new(out).join(format!("{look} {name}, {over}, {zoom}.png")), &p).unwrap();
                }
            }
        }
    });
}
