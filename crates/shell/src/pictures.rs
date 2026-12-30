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
        with("14 download 42", None, &|st| st.ring = Some(("app2".into(), crate::downloads::Ring::Share(0.42), String::new()))),
        with("15 download unknown", None, &|st| st.ring = Some(("app2".into(), crate::downloads::Ring::Turning, String::new()))),
        with("16 download done", None, &|st| st.ring = Some(("app2".into(), crate::downloads::Ring::Done, String::new()))),
        with("17 talking", None, &|st| st.call = Some(crate::call::Call { program: "chrome.exe".into(), since: Instant::now(), level: smooth_platform::mic::Level::Talking })),
        with("18 quiet", None, &|st| st.call = Some(crate::call::Call { program: "chrome.exe".into(), since: Instant::now(), level: smooth_platform::mic::Level::Quiet })),
        with("19 muted", None, &|st| st.call = Some(crate::call::Call { program: "chrome.exe".into(), since: Instant::now(), level: smooth_platform::mic::Level::Muted })),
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
    let (w, h) = (right - left, ABOVE + layout::strip(st));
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
            p.fill(rect(0.0, ABOVE, w, layout::strip(st)), 0.0, ground);
            p.fill(rect(0.0, ABOVE, w, 1.0 / k), 0.0, line);
            if let (Some((r, lines)), Some(skin)) = (layout::dock(st, ctx, &all), look::dock(st)) {
                let to = |r: Rect| r.offset(-left, ABOVE + layout::strip(st) - ctx.h);
                shade(p, to(r), skin.shade, scale);
                glass(p, &Skin { shade: Color::BLACK.alpha(0.0), ..skin }, true, Some(&*soft), screen, to(r), look::DOCK_ROUND);
                lines.iter().for_each(|x| p.fill(to(rect(*x, r.cy() - 14.0, 1.0 / k, 28.0)), 0.0, Color::WHITE.alpha(0.20)));
            }
            for (i, r) in &all {
                let (what, on) = (What::Island(*i), lit == Some(*i));
                let mut r = r.offset(-left, ABOVE + layout::strip(st) - ctx.h);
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
                assert!(r.y >= ABOVE && r.bottom() <= ABOVE + layout::strip(st), "{i:?} {r:?}");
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
        let looks = [(1, Dress::Clear), (3, Dress::Heart), (4, Dress::Dock)];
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

/// The upper part of a screen with the pill at the top and the rest of the bar at the bottom: `top-rest`, `top-song`,
/// `top-hear`, `top-think`, `top-work`, `top-speak`, `top-done`, `top-trouble`, `top-yes` (with Ask open below), `top-thin`.
fn top(gfx: &Rc<Gfx>, st: &mut State, mut mode: &str, wall: &Bitmap, soft: &Bitmap, scale: f32) -> Pixels {
    // What rests in the pill has to look good in a lower one too: the strip at the top will be 40 high.
    let low = mode.ends_with(" low");
    mode = mode.trim_end_matches(" low");
    (st.cfg.bar.pill_top, st.accent) = (true, rgb(0x4ade80));
    st.pal = Palette::new(st.pal.dark, st.accent, st.cfg.look.tint);
    st.cfg.bar.order = vec![Island::Claude, Island::Apps, Island::Pill, Island::Status, Island::Memory];
    let minute = smooth_core::date::minutes(st.now) as u16;
    let block = |start: u16, end: u16, done, title: &str| smooth_core::day::Block { start, end, done, title: title.into() };
    st.day_blocks = vec![
        block(9 * 60, 11 * 60, true, "History 3"),
        block(11 * 60 + 30, 13 * 60, true, "Biology L6"),
        block(14 * 60, 15 * 60 + 30, true, "Maths"),
        block(minute - 25, minute + 40, false, "Biology L7"),
        block(19 * 60, 20 * 60 + 30, false, "History 4"),
        block(21 * 60, 23 * 60, false, "Maths sheet"),
    ];
    st.cfg.bar.look = Dress::Dock;
    let mut song = st.track.take();
    (st.code, st.toast, st.shot, st.timer) = (None, None, None, None);
    (st.due, st.events, st.agents) = (vec![], vec![], None);
    let job = |answer| Job { id: 1, said: "Compare the two ferries".into(), since: Instant::now(), step: "Opening Spotify".into(), answer, seen: false };
    st.work = vec![];
    if let Some(m) = mode.strip_prefix("large ") {
        st.swollen = Some(Swollen { monitor: 1, orb: smooth_core::orb::large(scale) });
        (st.now, mode) = (st.now.div_euclid(60) * 60 + if m == "greet" { 15 } else { 0 }, m);
    }
    match mode {
        "long" => st.speaking = Some("Your next appointment is the dentist at seven in the evening, and after that there is one more letter to finish before you go to bed tonight".into()),
        "song" => st.track = song.clone().map(|mut t| {
            t.playing = true;
            t
        }),
        "hear" => st.ear = Ear::On,
        "think" => st.brain = Brain::Thinking(Instant::now()),
        "work" => st.work = vec![job(None)],
        "speak" => st.speaking = Some("Your train goes at 7:00".into()),
        "done" => st.work = vec![job(Some(Ok("Done: timer set for 20 minutes".into())))],
        "trouble" => st.work = vec![job(Some(Err(smooth_platform::brain::Trouble::Offline)))],
        "yes" => {
            ask(st, "");
            st.results = vec![Hit { title: "Restart the laptop?".into(), sub: "Say yes, click, or press Enter".into(), icon: IconRef::Glyph(g::POWER), act: Act::None, kind: "Claude", more: vec![], score: 0 }];
            st.confirm = Some(Confirm { acts: vec![], title: "Restart".into(), by: st.by, voice: None, aloud: true, prior: None, left: None });
        }
        _ => {}
    }
    island(st, mode, song.take(), scale);
    let (w, h) = ((1920.0 / scale).round(), (if mode == "yes" { 700.0 } else { 360.0 } / scale).round());
    let mut ctx = Ctx { apps: 10, monitor: 1, w, h: (1080.0 / scale).round() };
        let (pw, ph) = ((w * scale) as u32, (h * scale) as u32);
    let bgra = gfx
        .offscreen(pw, ph, scale, |p| {
            let screen = rect(0.0, 0.0, ctx.w, ctx.h);
            p.image_through(wall, screen, p.area(), 0.0, 1.0);
            let mut places = layout::islands(st, &gfx.shared, &mut ctx, None);
            // The bar belongs to the bottom of the whole screen, of which only the upper part is here.
            places.retain(|i| i.0 == Island::Pill);
            for (i, mut r) in places {
                if low {
                    r.h = 40.0;
                }
                if mode == "thin" {
                    // A window that fills the screen, with its title bar.
                    p.fill(rect(0.0, 0.0, w, h), 0.0, rgb(0xfafafa));
                    p.fill(rect(0.0, 0.0, w, 36.0), 0.0, rgb(0xe6e8eb));
                    let line = rect(((w - crate::overlay::LINE.0) / 2.0).round(), crate::overlay::LINE_TOP, crate::overlay::LINE.0, crate::overlay::LINE.1);
                    glass(p, &look::skin(st, &What::Line, false), st.pal.dark, Some(soft), screen, line, line.h / 2.0);
                    view(p, st, ctx, &What::Line, line);
                    continue;
                }
                let what = What::Island(i);
                let round = look::corner(st, ctx.monitor, &what, r.h);
                glass(p, &look::skin(st, &what, false), st.pal.dark, Some(soft), screen, r, round);
                let out = view(p, st, ctx, &what, r);
                // Everything on it has its place on the glass.
                let inside = |q: &Rect| q.x >= -0.5 && q.y >= -0.5 && q.right() <= r.w + 0.5 && q.bottom() <= r.h + 0.5;
                assert!(out.spots.iter().all(|s| inside(&s.r)) && out.sprites.iter().all(|s| inside(&s.r)), "{mode} {r:?}");
                assert!(out.spots.iter().all(|s| !s.label.is_empty()), "{mode}: a place without a name");
                if mode == "yes" {
                    let s = views::size(st, &gfx.shared, ctx, &What::Ask);
                    let a = layout::above(st, ctx, r, s, 10.0);
                    glass(p, &look::skin(st, &What::Ask, false), st.pal.dark, Some(soft), screen, a, views::radius(&What::Ask, a.h));
                    view(p, st, ctx, &What::Ask, a);
                }
            }
        })
        .unwrap();
    Pixels { w: pw, h: ph, bgra }
}

#[test]
fn the_island_and_the_dock_on_one_screen() {
    tests::drawing(|gfx| {
        let Some(out) = std::env::var("SMOOTH_PICTURES").ok().filter(|v| !v.is_empty()) else { return };
        for (name, colour) in [("dark", [10u8, 52, 36]), ("light", [228, 234, 238]), ("busy", [0, 0, 0])] {
            let (w, h) = (480u32, 270u32);
            let bgra: Vec<u8> = (0..w * h)
                .flat_map(|n| {
                    let (x, y) = (n % w, n / w);
                    let k = ((x as f32 / 55.0).sin() * 24.0 + y as f32) / 21.0;
                    let [r, g, b] = if name == "busy" {
                        const ALL: [[u8; 3]; 6] = [[224, 122, 63], [42, 157, 143], [242, 193, 78], [34, 51, 59], [58, 123, 213], [200, 69, 59]];
                        ALL[((k.floor() as i32 + x as i32 / 40).rem_euclid(6)) as usize]
                    } else {
                        colour.map(|c| (c as f32 * (0.85 + 0.15 * k.sin())) as u8)
                    };
                    [b, g, r, 255]
                })
                .collect();
            let picture = Pixels { w, h, bgra };
            let mut soft = picture.clone();
            soft.behind_glass(true);
            let (wall, soft) = (Bitmap::new(w, h, picture.bgra), Bitmap::new(soft.w, soft.h, soft.bgra));
            for scale in [1.0_f32, 1.5] {
                let mut st = demo(true, None, Some(GREEN));
                st.wallpaper = Some(wall.clone());
                st.cfg.bar.pill_top = true;
                st.cfg.bar.look = Dress::Dock;
                st.pal = Palette::new(true, GREEN, st.cfg.look.tint);
                st.cfg.bar.order = vec![Island::Claude, Island::Apps, Island::Pill, Island::Status, Island::Memory];
                st.day_blocks = vec![smooth_core::day::Block { start: 19 * 60, end: 20 * 60 + 30, done: false, title: "History 4".into() }];
                (st.code, st.toast, st.shot, st.timer) = (None, None, None, None);
                let song = st.track.take();
                island(&mut st, "card", song, scale);
                let mut ctx = Ctx { apps: 8, monitor: 1, w: (1920.0 / scale).round(), h: (1080.0 / scale).round() };
                let (pw, ph) = ((ctx.w * scale) as u32, (ctx.h * scale) as u32);
                let bgra = gfx
                    .offscreen(pw, ph, scale, |p| {
                        let screen = rect(0.0, 0.0, ctx.w, ctx.h);
                        p.image_through(&wall, screen, p.area(), 0.0, 1.0);
                        let all = layout::islands(&st, &gfx.shared, &mut ctx, None);
                        if let (Some((r, lines)), Some(skin)) = (layout::dock(&st, ctx, &all), look::dock(&st)) {
                            glass(p, &skin, true, Some(&*soft), screen, r, look::DOCK_ROUND);
                            lines.iter().for_each(|x| p.fill(rect(*x, r.cy() - 14.0, 1.0, 28.0), 0.0, Color::WHITE.alpha(0.20)));
                        }
                        for (i, r) in &all {
                            let what = What::Island(*i);
                            let round = look::corner(&st, ctx.monitor, &what, r.h);
                            glass(p, &look::skin(&st, &what, false), true, Some(&*soft), screen, *r, round);
                            view(p, &st, ctx, &what, *r);
                        }
                    })
                    .unwrap();
                let file = format!("screen, {name}, {}.png", (scale * 100.0) as u32);
                os::image::save_png(&Path::new(&out).join(file), &Pixels { w: pw, h: ph, bgra }).unwrap();
            }
        }
    });
}

/// The whole screen with the signs at the top. `full`: a window of that colour fills the room between the strip and the dock.
fn whole(gfx: &Rc<Gfx>, st: &State, full: Option<Color>, wall: &Bitmap, soft: &Bitmap, scale: f32, height: f32) -> Pixels {
    let mut ctx = Ctx { apps: 0, monitor: 1, w: (1920.0 / scale).round(), h: (height / scale).round() };
    let bgra = gfx
        .offscreen(1920, height as u32, scale, |p| {
            let screen = rect(0.0, 0.0, ctx.w, ctx.h);
            p.image_through(wall, screen, p.area(), 0.0, 1.0);
            let all = layout::islands(st, &gfx.shared, &mut ctx, None);
            if let Some(c) = full {
                let gap = smooth_core::float::GAP;
                p.fill(rect(gap, layout::CROWN, ctx.w - 2.0 * gap, ctx.h - layout::CROWN - layout::strip(st)), 14.0, c);
            }
            if let (Some((r, lines)), Some(skin)) = (layout::dock(st, ctx, &all), look::dock(st)) {
                glass(p, &skin, true, Some(soft), screen, r, look::DOCK_ROUND);
                lines.iter().for_each(|x| p.fill(rect(*x, r.cy() - 14.0, 1.0, 28.0), 0.0, Color::WHITE.alpha(0.20)));
            }
            for (i, r) in all {
                let what = What::Island(i);
                glass(p, &look::skin(st, &what, false), st.pal.dark, Some(soft), screen, r, views::radius(&what, r.h));
                let out = view(p, st, ctx, &what, r);
                let inside = |q: &Rect| q.x >= -0.5 && q.y >= -0.5 && q.right() <= r.w + 0.5 && q.bottom() <= r.h + 0.5;
                assert!(out.spots.iter().all(|s| inside(&s.r)) && out.sprites.iter().all(|s| inside(&s.r)), "{i:?} {r:?}");
            }
        })
        .unwrap();
    Pixels { w: 1920, h: height as u32, bgra }
}

/// Every state of the bar with the signs at the top: over the wallpaper, and with a light and a dark window that fills the screen.
#[test]
fn the_strip_at_the_top_can_be_looked_at() {
    tests::drawing(|gfx| {
        let out = std::env::var("SMOOTH_PICTURES").ok().filter(|v| !v.is_empty());
        let (w, h) = (480u32, 270u32);
        let bgra: Vec<u8> = (0..w * h)
            .flat_map(|n| {
                let k = ((((n % w) as f32 / 70.0).sin() * 30.0 + (n / w) as f32) / 18.0).sin() * 0.5 + 0.5;
                [(22.0 + 60.0 * k) as u8, (30.0 + 90.0 * k) as u8, 4, 255]
            })
            .collect();
        let picture = Pixels { w, h, bgra };
        let mut soft = picture.clone();
        soft.behind_glass(true);
        let (wall, soft) = (Bitmap::new(picture.w, picture.h, picture.bgra), Bitmap::new(soft.w, soft.h, soft.bgra));
        for (name, mut st, _) in states() {
            (st.cfg.bar.look, st.cfg.bar.pill_top, st.cfg.bar.signs_top) = (Dress::Dock, true, true);
            for (over, full) in [("wallpaper", None), ("white", Some(rgb(0xfafafa))), ("black", Some(rgb(0x101312)))] {
                for scale in [0.88_f32, 1.32] {
                    let p = whole(&gfx, &st, full, &wall, &soft, scale, 1080.0);
                    let Some(out) = &out else { continue };
                    os::image::save_png(&Path::new(out).join(format!("strip {name}, {over}, {}.png", (scale * 100.0) as u32)), &p).unwrap();
                }
            }
        }
    });
}

const TOP_MODES: [&str; 39] = [
    "rest", "song", "hear", "think", "work", "speak", "done", "trouble", "yes", "thin", "large rest", "large greet", "large song", "large hear", "large work", "large speak", "large long",
    "tiny", "tiny paused", "tiny title", "tiny greeting", "card", "card paused", "card idle", "card idle long", "card hear", "card speak", "card timer", "card no timer", "card stash", "card todo", "card notes", "card nothing", "card arabic",
    "card download", "told download", "told download unknown", "told message", "told ended",
];

/// The states of the island: tiny with music, the card and its signs, a download.
fn island(st: &mut State, mode: &str, song: Option<os::media::Track>, scale: f32) {
    let Some(what) = mode.strip_prefix("tiny").or_else(|| mode.strip_prefix("card")).or_else(|| mode.strip_prefix("told")) else { return };
    let cover: Vec<u8> = (0..96 * 96u32)
        .flat_map(|n| {
            let (x, y) = ((n % 96) as f32 / 96.0, (n / 96) as f32 / 96.0);
            let sun = if (x - 0.68).hypot(y - 0.34) < 0.17 { 1.0 } else { 0.0 };
            let hill = if y > 0.66 + 0.1 * (x * 7.0).sin() { 1.0 } else { 0.0 };
            let c = |a: f32, b: f32| ((a + (b - a) * y) * (1.0 - hill * 0.7) + sun * 120.0).min(255.0) as u8;
            [c(120.0, 60.0), c(90.0, 130.0), c(30.0, 220.0), 255]
        })
        .collect();
    let art = Pixels { w: 96, h: 96, bgra: cover };
    st.cover = Some((std::sync::Arc::new(art.clone()), Bitmap::new(96, 96, art.bgra), None));
    let song = |playing| {
        song.clone().map(|mut t| {
            (t.playing, t.can_next, t.can_prev, t.can_seek, t.position, t.duration) = (playing, true, true, true, 62.0, 214.0);
            t
        })
    };
    let paused = what.contains("paused");
    st.track = song(!paused);
    st.sound.volume = 0.65;
    let soon = Instant::now() + Duration::from_secs(600);
    if mode.starts_with("card") {
        st.swollen = Some(Swollen { monitor: 1, orb: smooth_core::orb::large(scale) });
    }
    match what.trim() {
        "idle" | "idle long" => {
            st.track = None;
            if what.contains("long") {
                st.cfg.general.name = "Wilhelmina Thistlewood".into();
            }
        }
        "hear" => st.ear = Ear::On,
        "speak" => st.speaking = Some("Your next block is History 4 at seven in the evening, and after that there is one more sheet of Maths".into()),
        "title" => st.turn = Turn::Title,
        "greeting" => st.turn = Turn::Greeting,
        "timer" if mode.starts_with("told") => st.timer = Some(Timer { total: 1500, ends: Instant::now() + Duration::from_secs(754), paused: None, focus: false }),
        "timer" => (st.card, st.timer) = (CardTab::Timer, Some(Timer { total: 1500, ends: Instant::now() + Duration::from_secs(754), paused: None, focus: true })),
        "no timer" => st.card = CardTab::Timer,
        "stash" => st.card = CardTab::Stash,
        "todo" => st.card = CardTab::Todo,
        "notes" => st.card = CardTab::Notes,
        "nothing" => {
            (st.card, st.day_blocks, st.events, st.own) = (CardTab::Notes, vec![], vec![], vec![]);
            st.notes.clear();
        }
        "arabic" => {
            if let Some(t) = &mut st.track {
                (t.title, t.artist) = ("أغنية الصباح الجميل في الحديقة".into(), "فرقة البيت".into());
            }
            for (b, title) in st.day_blocks.iter_mut().rev().zip(["مراجعة الرياضة", "محاضرة التاريخ"]) {
                b.title = title.into();
            }
        }
        "download" | "download unknown" => {
            st.downloads = vec![Download { name: "holiday-pictures-summer.zip".into(), share: (!what.contains("unknown")).then_some(0.42) }];
        }
        "message" => st.toast = Some(Toast { no: 1, note: st.notes[0].clone(), until: soon, to: To::Sender }),
        "volume" => st.volume_until = Some(soon),
        "due" => {
            st.reminders = vec![smooth_core::remind::Reminder { id: 1, at: st.now, text: "Call the dentist".into(), wake: false, told: false }];
            st.due = vec![1];
        }
        "ended" => {
            let note = os::notify::Note { id: 0, app: smooth_core::APP.into(), aumid: String::new(), title: "Time is up".into(), body: "25 min".into(), at: 0, face: None, link: None };
            st.toast = Some(Toast { no: 1, note, until: soon, to: To::Sender });
        }
        _ => {}
    }
}

/// The pill at the top over a dark and a light wallpaper, at 100 % and 150 %. It is drawn without SMOOTH_PICTURES too, so
/// that nothing in it can break unseen; only then it is not saved.
#[test]
fn the_pill_at_the_top_can_be_looked_at() {
    tests::drawing(|gfx| {
        let out = std::env::var("SMOOTH_PICTURES").ok().filter(|v| !v.is_empty());
        let paper = |colour: &dyn Fn(u32, u32) -> [u8; 3]| {
            let (w, h) = (480u32, 270u32);
            let bgra: Vec<u8> = (0..w * h)
                .flat_map(|n| {
                    let [r, g, b] = colour(n % w, n / w);
                    [b, g, r, 255]
                })
                .collect();
            Pixels { w, h, bgra }
        };
        // Dark green waves, and nearly white: the worst that can lie behind it.
        let dark = paper(&|x, y| {
            let k = (((x as f32 / 70.0).sin() * 30.0 + y as f32) / 18.0).sin() * 0.5 + 0.5;
            [4, (30.0 + 90.0 * k) as u8, (22.0 + 60.0 * k) as u8]
        });
        let light = paper(&|_, y| [236, 240, 244 - (y / 30) as u8]);
        // Every colour next to every other one.
        let busy = paper(&|x, y| {
            const ALL: [[u8; 3]; 8] = [[224, 122, 63], [244, 244, 240], [42, 157, 143], [242, 193, 78], [34, 51, 59], [58, 123, 213], [200, 69, 59], [124, 179, 66]];
            ALL[((x / 11 + 3 * (y / 5)) % 8) as usize]
        });
        for (name, picture) in [("dark", dark), ("light", light), ("busy", busy)] {
            let mut soft = picture.clone();
            soft.behind_glass(true);
            let (wall, soft) = (Bitmap::new(picture.w, picture.h, picture.bgra), Bitmap::new(soft.w, soft.h, soft.bgra));
            for scale in [1.0_f32, 1.5] {
                let low = ["tiny", "tiny title", "tiny greeting", "rest", "hear", "speak", "work", "done", "card timer", "told download unknown", "told message", "told ended"];
                let low = low.into_iter().filter(|m| !m.starts_with("card")).chain(["told volume", "told timer", "told due"]).map(|m| format!("{m} low"));
                for mode in TOP_MODES.map(String::from).into_iter().chain(low) {
                    let mode = mode.as_str();
                    let mut st = demo(true, None, Some(GREEN));
                    st.wallpaper = Some(wall.clone());
                    let p = top(&gfx, &mut st, mode, &wall, &soft, scale);
                    let Some(out) = &out else { continue };
                    let file = format!("{mode}, {name}, {}.png", (scale * 100.0) as u32);
                    os::image::save_png(&Path::new(out).join(file), &p).unwrap();
                }
            }
        }
    });
}
