//! Draws any view into a file, without touching the screen: `smooth --render home out.png`.
//! Used to look at the interface while working on it, and for the pictures in the docs.
use crate::state::*;
use crate::ui::*;
use crate::{layout, look, views};
use smooth_compose::{Bitmap, Gfx, Painter, Skin};
use smooth_core::agents::{Agent, Phase};
use smooth_core::color::{rgb, Color, Palette};
use smooth_core::config::{Agents, Config, Island, Maker};
use smooth_core::date::Date;
use smooth_core::edit::TextBox;
use smooth_core::feeds::{Sky, Town, Weather};
use smooth_core::i18n::tr;
use smooth_core::ics::Event;
use smooth_core::release::{Note, Release, Version};
use smooth_core::removal::{Entry, Remove};
use smooth_core::stash::{Picture, Sort, StashKind};
use smooth_core::store::{OwnEvent, Todo};
use smooth_core::tasks::Task;
use smooth_core::usage::{Plan, Window};
use smooth_core::{rect, Rect};
use smooth_platform as os;
use smooth_platform::image::Pixels;
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};
use windows::core::Result;
use windows::Win32::System::WinRT::*;

/// `what out.png [light] [pl] [gemini] [ar] [down=400] [scale=1.5] [wall=picture.jpg] [accent=#rrggbb]`; with an accent the
/// picture is used as it is, so that several views can be put back into one scene.
pub fn run(args: &[String]) -> Result<()> {
    unsafe {
        RoInitialize(RO_INIT_SINGLETHREADED)?;
        let _queue = CreateDispatcherQueueController(DispatcherQueueOptions { dwSize: size_of::<DispatcherQueueOptions>() as u32, threadType: DQTYPE_THREAD_CURRENT, apartmentType: DQTAT_COM_STA })?;
        let has = |f: &str| args.iter().any(|a| a == f);
        let val = |f: &str| args.iter().find_map(|a| a.strip_prefix(f)?.strip_prefix('='));
        smooth_core::i18n::set_polish(has("pl"));
        smooth_core::who::set(if has("gemini") { Maker::Gemini } else { Maker::Claude });
        let gfx = Gfx::new()?;
        let scale: f32 = val("scale").and_then(|s| s.parse().ok()).unwrap_or(1.0);
        let mut st = demo(!has("light"), val("wall"), val("accent").and_then(Color::parse));
        st.cfg.ai.maker = smooth_core::who::maker();
        let name = args.first().map_or("bar", |s| s.as_str());
        if name == "layers" {
            let dir = std::path::PathBuf::from(args.get(1).map_or(".", |s| s.as_str()));
            let names: Vec<_> = args[2.min(args.len())..].iter().filter(|a| *a != "light" && *a != "pl" && !a.contains('=')).collect();
            // Sharp enough to be seen from up close.
            crate::icons::SIZE.store(256, std::sync::atomic::Ordering::Relaxed);
            let picture = |f: &str| val(f).and_then(|p| os::image::load(p, 512).ok()).map(|p| Bitmap::new(p.w, p.h, p.bgra));
            let mut icons = std::collections::HashMap::from([("Notes".to_string(), picture("icon"))]);
            icons.insert(format!("{}{}", crate::icons::FACE, val("face").unwrap_or("")), picture("face"));
            let staged = || {
                let mut st = demo(!has("light"), None, val("accent").and_then(Color::parse));
                st.notes[0].face = val("face").map(|f| smooth_core::toast::Face { path: f.into(), round: true });
                if let Some(p) = val("cover").and_then(|p| os::image::load(p, 640).ok()) {
                    let tint = smooth_core::color::accent(&p.rgba());
                    st.cover = Some((Arc::new(p.clone()), Bitmap::new(p.w, p.h, p.bgra), tint));
                }
                st
            };
            return layers(&gfx, staged, icons, &dir, &names, scale);
        }
        let Some(list) = pick(&mut st, name) else {
            eprintln!("unknown view: {name}");
            std::process::exit(2);
        };
        if has("ar") {
            arabic(&mut st);
            match name {
                "ask-results" => ask(&mut st, "افتحلي الكروم لو سمحت"),
                "ask-question" => ask(&mut st, "ازاي اعمل فاتورة لعميل جديد"),
                _ => {}
            }
        }
        if has("five") {
            // The bar as it is to begin with, with music in the pill.
            st.cfg.bar.order = Config::default().bar.order;
            st.code = None;
        }
        let out = args.get(1).cloned().unwrap_or("out.png".into());
        // What is seen through the glass, as the bar itself makes it.
        let soft = val("wall").filter(|_| val("accent").is_none()).and_then(|f| os::image::load(f, 1920).ok()).map(|p| {
            let mut p = p.shrink(480, 270);
            p.behind_glass(!has("light"));
            Bitmap::new(p.w, p.h, p.bgra)
        });
        // The first pass finds out which pictures are needed.
        for _ in 0..2 {
            // How far a long page is scrolled down.
            let down = val("down").and_then(|s| s.parse().ok()).unwrap_or(0.0);
            let (w, h, px) = paint(&gfx, &st, soft.as_deref(), &list, scale, down)?;
            let wanted: Vec<String> = st.wanted.borrow_mut().drain().collect();
            for k in wanted {
                let i = crate::icons::load(&k).map(|p| Bitmap::new(p.w, p.h, p.bgra));
                st.icons.borrow_mut().insert(k, i);
            }
            os::image::save_png(std::path::Path::new(&out), &Pixels { w, h, bgra: px })?;
        }
        Ok(())
    }
}

/// The same, for somebody who writes Arabic.
fn arabic(st: &mut State) {
    if let Some(t) = &mut st.track {
        (t.title, t.artist) = ("ألف ليلة وليلة".into(), "أم كلثوم".into());
    }
    for (n, (title, body)) in st.notes.iter_mut().zip([("أحمد", "هنتقابل بكرة الساعة 5؟ هجيب معايا الـ laptop."), ("اجتماع الفريق", "يبدأ بعد 15 دقيقة في القاعة الصغيرة")]) {
        (n.title, n.body) = (title.into(), body.into());
    }
    for (t, text) in st.todos.iter_mut().zip(["إرسال الفاتورة", "مراجعة ملف Excel قبل الاجتماع.", "حجز تذاكر القطار"]) {
        t.text = text.into();
    }
    for (w, title) in st.wins.iter_mut().zip(["الصور", "خطة العمل 2027 - Word", "~/projects"]) {
        w.title = title.into();
    }
    for f in [Field::Search, Field::Clips] {
        if st.drafts.contains_key(&f) {
            // The middle word is marked, and the caret stands at its end.
            st.drafts.insert(f, TextBox { text: "مكتبة صور iPhone ".into(), caret: 9, anchor: 6 });
        }
    }
}

fn pick(st: &mut State, name: &str) -> Option<Vec<What>> {
    let page = |s: &str| Page::ALL.into_iter().find(|p| format!("{p:?}").to_lowercase() == s);
    let island = |s: &str| Island::ALL.iter().copied().find(|i| format!("{i:?}").to_lowercase() == s);
    Some(vec![match name {
        "bar" => return Some(vec![]),
        "home" => What::Home,
        "month" => {
            st.month = true;
            st.tab = Tab::Todo;
            What::Home
        }
        "notes" => {
            st.tab = Tab::Notes;
            What::Home
        }
        "start" => What::Start,
        "search" => {
            st.drafts.insert(Field::Search, TextBox::new("no"));
            st.field = Some(Field::Search);
            st.results = crate::search::results(st, "no");
            What::Start
        }
        "ask" | "ask-listening" | "ask-results" | "ask-opening" | "ask-unsure" | "ask-question" | "ask-task" => {
            if name == "ask-task" {
                st.apps.push(os::apps::App { id: "SpotifyAB.SpotifyMusic_zpdnekdrzrea0!Spotify".into(), name: "Spotify".into(), ..Default::default() });
            }
            ask(
                st,
                match name {
                    "ask-task" => "Open spotify and play Through the wire by kanye west.",
                    "ask-results" | "ask-opening" | "ask-unsure" => "open chrome",
                    "ask-question" => "how do I make an invoice for a new customer?",
                    _ => "",
                },
            );
            st.ear = match name {
                "ask-listening" => Ear::On,
                "ask-opening" => Ear::Got("Google Chrome".into()),
                "ask-unsure" => Ear::Unsure,
                _ => Ear::Off,
            };
            What::Ask
        }
        "code" => What::Code,
        "update" | "updating" | "updated" | "stuck" => {
            st.update = new_version(name != "updated");
            match name {
                "updating" => st.update.stage = Stage::Fetching(0.46),
                "stuck" => st.update.stage = Stage::Failed(tr("What arrived is not what was published").into()),
                _ => {}
            }
            What::Update
        }
        "clips" | "clips-pictures" | "clips-search" | "clips-empty" | "shot" | "pill-shot" => {
            copy(st);
            if name.ends_with("pictures") {
                st.sort = Sort::Pictures;
            }
            if name.ends_with("search") {
                st.drafts.insert(Field::Clips, TextBox::new("the"));
            }
            if name.ends_with("empty") {
                st.stash = Default::default();
            }
            st.field = Some(Field::Clips);
            st.clips = st.stash.find(st.draft(Field::Clips), st.sort);
            st.selected = st.newest();
            match name {
                "shot" => What::Shot,
                "pill-shot" => {
                    (st.track, st.code) = (None, None);
                    What::Island(Island::Pill)
                }
                _ => What::Clips,
            }
        }
        "about" => {
            st.update = new_version(true);
            What::Settings(Page::About)
        }
        "newer" => {
            st.update = new_version(true);
            What::Home
        }
        "switcher" => What::Switcher,
        "windows" => What::Windows("Notes".into()),
        "carried" => What::Carried(61),
        "quick" => What::Quick(Quick::Main),
        "wifi" => What::Quick(Quick::Wifi),
        "bluetooth" => What::Quick(Quick::Bluetooth),
        "sound" => What::Quick(Quick::Sound),
        "power" => What::Quick(Quick::Power),
        "power-held" => {
            (st.saver, st.mode) = (true, Some(os::power::Mode::Performance));
            What::Quick(Quick::Power)
        }
        "weather" => What::Weather,
        "menu" => What::Menu(Menu::App("Notes".into())),
        "menu-start" => What::Menu(Menu::StartApp("Notes".into())),
        "menu-uninstall" => What::Menu(Menu::Uninstall("Notes".into())),
        "menu-leave" => What::Menu(Menu::Leave(Session::ShutDown)),
        "menu-end" => What::Menu(Menu::End("Notes".into())),
        "tip" => What::Tip("Visual Studio Code".into()),
        "welcome0" => What::Welcome(0),
        "welcome1" => What::Welcome(1),
        "welcome2" => What::Welcome(2),
        _ => match name.split_once('-') {
            Some(("settings", p)) => What::Settings(page(p)?),
            Some(("widget", i)) => What::Widget(island(i)?),
            Some(("pill", mode)) => {
                if mode != "music" {
                    st.track = None;
                }
                let soon = Instant::now() + Duration::from_secs(60);
                match mode {
                    "toast" => st.toast = st.notes.first().map(|n| Toast { no: 1, note: n.clone(), until: soon, to: To::Sender }),
                    "agent" => st.agents = Some(vec![agent("Dark theme for the settings", Phase::Question)]),
                    "agents" => st.agents = Some(vec![agent("Dark theme for the settings", Phase::Working), agent("Release notes", Phase::Working)]),
                    "code" => {}
                    "volume" => st.volume_until = Some(soon),
                    "timer" => st.timer = Some(Timer { total: 1500, ends: Instant::now() + Duration::from_secs(1112), paused: None, focus: true }),
                    _ => {}
                }
                st.cfg.alerts.agents = Agents::All;
                if mode != "code" {
                    st.code = None;
                }
                if mode == "next" {
                    st.events[0].start = st.now + 720;
                }
                What::Island(Island::Pill)
            }
            _ => return None,
        },
    }])
}

/// Something is written in Ask.
fn ask(st: &mut State, text: &str) {
    for (id, name) in [("Chrome", "Google Chrome"), ("Claude_pzs8sxrjxfjjc!Claude", "Claude")] {
        if st.app(id).is_none() {
            st.apps.push(os::apps::App { id: id.into(), name: name.into(), ..Default::default() });
        }
    }
    st.drafts.insert(Field::Search, TextBox::new(text));
    st.field = Some(Field::Search);
    (st.results, st.selected) = (crate::search::asked(st, text).0, 0);
}

/// Somebody has been copying for a while; the pictures are the ones Windows comes with.
fn copy(st: &mut State) {
    let utc = os::util::now();
    let mut put = |k, ago, p| {
        st.stash.push(k, utc - ago, p);
    };
    let mut at = 86400 * 3;
    for (i, name) in [
        "Screen\\img105",
        "Wallpaper\\ThemeB\\img25",
        "Wallpaper\\ThemeC\\img30",
        "Screen\\img104",
        "Wallpaper\\ThemeD\\img33",
        "Wallpaper\\ThemeA\\img21",
        "Wallpaper\\Windows\\img19",
        "Screen\\img101",
    ]
    .into_iter()
    .enumerate()
    {
        let path = format!("C:\\Windows\\Web\\{name}.jpg");
        if let Ok(Pixels { w, h, .. }) = os::image::load(&path, 4096) {
            let bytes = std::fs::metadata(&path).map_or(0, |m| m.len());
            put(StashKind::Image(path), at, Some(Picture { w, h, bytes, shot: i % 2 == 1 }));
            at /= 3;
        }
    }
    put(StashKind::Text("#2f7cf6".into()), 400, None);
    put(
        StashKind::Text("The harbour office opens at eight. Bring the blue folder and both sets of keys, and ask for the tide table at the desk.\n\nThe boat leaves from the second pier.".into()),
        200,
        None,
    );
    put(StashKind::Files(vec![r"C:\Windows\notepad.exe".into(), r"C:\Windows\win.ini".into()]), 120, None);
    put(StashKind::Text("https://www.rust-lang.org/learn".into()), 50, None);
    if let Some(i) = st.stash.items.iter().find(|i| i.shot()) {
        st.shot = Some(Shot { id: i.id, until: Instant::now() + Duration::from_secs(60), away: false });
    }
}

/// The parts of views, each in a file of its own and without the glass, for putting them together elsewhere.
/// `layers.json` says where everything goes. A view can have a value: `pill-volume:0.4`, `search:timer 10`.
fn layers(gfx: &Rc<Gfx>, demo: impl Fn() -> State, mut icons: std::collections::HashMap<String, Option<Rc<Bitmap>>>, dir: &std::path::Path, names: &[&String], scale: f32) -> Result<()> {
    let _ = std::fs::create_dir_all(dir);
    let sh = &gfx.shared;
    let four = |r: Rect| serde_json::json!([r.x, r.y, r.w, r.h]);
    let hex = |c: Color| serde_json::json!([c.r, c.g, c.b, c.a]);
    let mut all = serde_json::Map::new();
    for (n, full) in names.iter().enumerate() {
        let (name, value) = full.split_once(':').unwrap_or((full, ""));
        let mut st = demo();
        let Some(list) = pick(&mut st, name) else {
            eprintln!("unknown view: {name}");
            continue;
        };
        let number = value.parse::<f32>().ok();
        match (name, number) {
            ("pill-volume", Some(v)) => st.sound.volume = v,
            ("pill-timer", Some(v)) => st.timer = Some(Timer { total: 600, ends: Instant::now(), paused: None, focus: false }).map(|t| Timer { ends: t.ends + Duration::from_secs_f32(v), ..t }),
            ("switcher", Some(v)) => {
                st.selected = v as usize;
                st.switch.truncate(6);
            }
            ("search", _) if !value.is_empty() => {
                st.drafts.insert(Field::Search, TextBox::new(value));
                st.results = crate::search::results(&st, value);
                st.selected = 0;
            }
            _ => {}
        }
        let mut ctx = Ctx { apps: 10, monitor: 1, w: 1920.0, h: 1080.0 };
        let whole = list.is_empty();
        let parts: Vec<(What, Rect)> = if whole {
            layout::islands(&st, sh, &mut ctx, None).into_iter().map(|(i, r)| (What::Island(i), r)).collect()
        } else {
            let s = views::size(&st, sh, ctx, &list[0]);
            vec![(list[0].clone(), rect(0.0, 0.0, s.0, s.1))]
        };
        for (what, r) in parts {
            let key = match &what {
                What::Island(i) if whole => format!("{full}/{}", format!("{i:?}").to_lowercase()),
                _ => full.to_string(),
            };
            let file = |k: &str| format!("{n}{}{k}.png", if whole { key.rsplit('/').next().unwrap_or("") } else { "" });
            let mut out = Out::default();
            // Twice: the first time finds out which pictures are needed.
            for _ in 0..2 {
                st.icons.borrow_mut().extend(icons.clone());
                let (w, h) = ((r.w * scale).ceil() as u32, (r.h * scale).ceil() as u32);
                let bgra = gfx.offscreen(w, h, scale, |p| {
                    p.inner(rect(0.0, 0.0, r.w, r.h), |p| {
                        let mut ui = Ui::new(p, &st, ctx);
                        views::draw(&mut ui, &what);
                        out = ui.out;
                    });
                    if let Some((a, h)) = out.body {
                        p.clip(a);
                        p.inner(rect(a.x, a.y, a.w, h), |p| views::body(&mut Ui::new(p, &st, ctx), &what));
                        p.unclip();
                    }
                })?;
                os::image::save_png(&dir.join(file("")), &Pixels { w, h, bgra })?;
                for k in st.wanted.borrow_mut().drain() {
                    icons.entry(k.clone()).or_insert_with(|| crate::icons::load(&k).map(|p| Bitmap::new(p.w, p.h, p.bgra)));
                }
            }
            let mut sprites = vec![];
            for (i, s) in out.sprites.iter().enumerate() {
                let (w, h) = ((s.r.w * scale * 1.5).ceil() as u32, (s.r.h * scale * 1.5).ceil() as u32);
                let bgra = gfx.offscreen(w, h, scale * 1.5, |p| draw_sprite(p, &st.pal, &s.draw, p.area()))?;
                let name = file(&format!("-{i}"));
                os::image::save_png(&dir.join(&name), &Pixels { w, h, bgra })?;
                sprites.push(serde_json::json!({ "key": s.key, "at": four(s.r), "file": name }));
            }
            let view = serde_json::json!({
                "file": file(""), "at": four(r), "radius": views::radius(&what, r.h), "sprites": sprites,
                "ring": out.ring.map(|(r, q)| serde_json::json!([r.x, r.y, r.w, r.h, q])),
                "wave": out.wave.map(|(r, c)| serde_json::json!({ "at": four(r), "colour": hex(c) })),
                "glow": out.glow.map(|(r, c)| serde_json::json!({ "at": four(r), "colour": hex(c) })),
                "caret": out.caret.map(four),
                "windows": out.thumbs.iter().map(|(h, r)| serde_json::json!({ "id": h, "at": four(*r) })).collect::<Vec<_>>(),
                "spots": out.spots.iter().map(|s| serde_json::json!({ "name": s.label, "at": four(s.r) })).collect::<Vec<_>>(),
            });
            all.insert(key, view);
        }
        let p = &st.pal;
        all.insert("palette".into(), serde_json::json!({ "accent": hex(p.accent), "text": hex(p.text), "dim": hex(p.dim), "rim": hex(p.rim), "top": hex(p.tint.0), "bottom": hex(p.tint.1) }));
    }
    let _ = std::fs::write(dir.join("layers.json"), serde_json::Value::Object(all).to_string());
    Ok(())
}

fn new_version(newer: bool) -> Update {
    let own = Version::own();
    let item = |t: &str| Note::Item(t.into());
    let notes = vec![
        Note::Head("New".into()),
        item("Smooth updates itself: the pill tells when there is a new version, one click brings it."),
        item("Windows can be moved to another screen by dragging their preview."),
        Note::Head("Better".into()),
        item("Alt+Tab lays windows out wider than tall."),
        item("Notifications show the picture of whoever wrote."),
    ];
    let version = if newer { Version(own.0, own.1 + 1, 0) } else { own };
    let release = Release { version, notes, url: String::new(), api: String::new(), size: 1, sum: String::new(), page: String::new() };
    Update { release: Some(release), stage: Stage::Rest, looked: Some(Date::new(2026, 5, 14).at(16 * 60)) }
}

fn agent(title: &str, phase: Phase) -> Agent {
    Agent { id: title.into(), title: title.into(), project: "Notes".into(), run: String::new(), phase }
}

pub fn glass(p: &mut Painter, k: &Skin, dark: bool, soft: Option<&Bitmap>, screen: Rect, r: Rect, radius: f32) {
    for i in (1..=14).rev() {
        let g = i as f32 * 1.6;
        p.fill(rect(r.x - g, r.y - g + 5.0, r.w + 2.0 * g, r.h + 2.0 * g), radius + g, k.shade.alpha(k.shade.a * if dark { 0.015 } else { 0.007 }));
    }
    if let Some(b) = soft.filter(|_| k.clear) {
        p.image_through(b, screen, r, radius, 1.0);
    }
    p.fill_gradient(r, radius, &[(0.0, k.body[0]), (1.0, k.body[1])], false);
    // Its edge gets weaker from the top to the bottom.
    for i in 0..8 {
        let part = r.h / 8.0;
        p.clip(rect(r.x, r.y + i as f32 * part, r.w, part));
        p.stroke(r, radius, 1.0, k.rim[0].mix(k.rim[1], (i as f32 + 0.5) / 8.0));
        p.unclip();
    }
}

/// One view the way the compositor would show it.
pub fn view(p: &mut Painter, st: &State, ctx: Ctx, w: &What, r: Rect) -> Out {
    scrolled(p, st, ctx, w, r, 0.0)
}
fn scrolled(p: &mut Painter, st: &State, ctx: Ctx, w: &What, r: Rect, down: f32) -> Out {
    let mut out = Out::default();
    p.inner(r, |p| {
        let mut ui = Ui::new(p, st, ctx);
        views::draw(&mut ui, w);
        out = ui.out;
        if let Some((r, c)) = out.glow {
            for i in 1..=12 {
                p.circle(r.cx(), r.cy(), r.w / 24.0 * i as f32, c.alpha(c.a * 0.07));
            }
        }
        if let Some((r, q)) = out.ring {
            p.stroke(r, q, 2.0, st.pal.accent);
        }
        for s in &out.sprites {
            draw_sprite(p, &st.pal, &s.draw, s.r);
        }
        if let Some((r, o, c)) = out.orb {
            crate::orb::paint(p, r, o, c);
        }
        if let Some((r, c)) = out.wave {
            // With the music paused they stand as low as they are wide.
            let paused = st.track.as_ref().is_some_and(|t| !t.playing) && !matches!(w, What::Ask);
            for i in 0..5 {
                let h = if paused { 3.4 } else { r.h * [0.45, 0.8, 1.0, 0.6, 0.3][i] };
                p.fill(rect(r.x + i as f32 * 5.6, r.cy() - h / 2.0, 3.4, h), 1.7, c);
            }
        }
        if let Some((r, t, s)) = &out.marquee {
            p.text(t, *r, *s);
        }
        if let Some(r) = out.caret {
            p.fill(r, 0.8, st.pal.accent);
        }
        for (_, r) in &out.thumbs {
            p.fill_gradient(*r, 9.0, &[(0.0, rgb(0x2b3350)), (1.0, rgb(0x10131f))], false);
        }
        if let Some((r, h)) = out.body {
            p.clip(r);
            p.inner(rect(r.x, r.y - down.min(h - r.h).max(0.0), r.w, h), |p| {
                let mut ui = Ui::new(p, st, ctx);
                views::body(&mut ui, w);
                let o = ui.out;
                if let Some((r, q)) = o.ring {
                    p.stroke(r, q, 2.0, st.pal.accent);
                }
                if let Some(c) = o.caret {
                    p.fill(c, 0.8, st.pal.accent);
                }
            });
            p.unclip();
        }
    });
    out
}
fn paint(gfx: &Rc<Gfx>, st: &State, soft: Option<&Bitmap>, list: &[What], scale: f32, down: f32) -> Result<(u32, u32, Vec<u8>)> {
    let sh = &gfx.shared;
    let mut ctx = Ctx { apps: 10, monitor: 1, w: 1920.0, h: 1080.0 };
    let (w, h) = match list.first() {
        None => (1920.0, 130.0),
        Some(x) => {
            let s = views::size(st, sh, ctx, x);
            (s.0 + 80.0, s.1 + 80.0)
        }
    };
    let (pw, ph) = ((w * scale) as u32, (h * scale) as u32);
    let px = gfx.offscreen(pw, ph, scale, |p| {
        // The part of the screen where it would be: in the middle of the lower edge.
        let screen = if soft.is_some() { rect((w - ctx.w) / 2.0, h - ctx.h, ctx.w, ctx.h) } else { p.area() };
        match &st.wallpaper {
            Some(b) => p.image_through(b, screen, p.area(), 0.0, 1.0),
            None => p.fill_gradient(p.area(), 0.0, &[(0.0, rgb(0x3a4a7a)), (1.0, rgb(0xb0688c))], true),
        }
        match list.first() {
            None => {
                let all = layout::islands(st, sh, &mut ctx, None);
                for (i, r) in all {
                    let r = r.offset(0.0, h - ctx.h);
                    let what = What::Island(i);
                    glass(p, &look::skin(st, &what, false), st.pal.dark, soft, screen, r, views::radius(&what, r.h));
                    view(p, st, ctx, &what, r);
                }
            }
            Some(x) => {
                let r = rect(40.0, 40.0, w - 80.0, h - 80.0);
                glass(p, &look::skin(st, x, false), st.pal.dark, soft, screen, r, views::radius(x, r.h));
                scrolled(p, st, ctx, x, r, down);
            }
        }
    })?;
    Ok((pw, ph, px))
}

/// A made-up day, so that every view has something to show.
pub(crate) fn demo(dark: bool, wall: Option<&str>, accent: Option<Color>) -> State {
    let mut cfg = Config::default();
    cfg.general.name = "Ada".into();
    cfg.bar.order = vec![Island::Wallpaper, Island::Github, Island::Cpu, Island::Memory, Island::Status, Island::Pill, Island::Apps, Island::Claude, Island::Ai, Island::Disk];
    cfg.weather.town = Some(Town { name: "Kraków".into(), region: "Małopolskie, Polska".into(), lat: 50.0, lon: 20.0 });
    cfg.feeds.github = "ada".into();
    cfg.bar.hidden_apps = vec!["Hidden".into()];
    let mut st = State::new(cfg, os::util::SystemLook { dark, transparency: true, animations: true, h24: true, polish: false });
    let day = Date::new(2026, 5, 14);
    (st.now, st.day) = (day.at(16 * 60 + 29), day);
    st.user = "Ada Nowak".into();
    let picture = match wall {
        Some(f) => os::image::load(f, if accent.is_some() { 4096 } else { 1920 }).ok(),
        None => None,
    };
    if let (None, Some(a)) = (&picture, accent) {
        st.accent = a;
        st.cfg.bar.order.retain(|i| *i != Island::Wallpaper);
    }
    if let Some(p) = picture {
        match accent {
            Some(a) => {
                st.accent = a;
                st.cfg.bar.order.retain(|i| *i != Island::Wallpaper);
            }
            None => {
                st.accent = smooth_core::color::accent(&p.shrink(320, 180).rgba()).unwrap_or(st.accent);
            }
        }
        st.wallpaper = Some(Bitmap::new(p.w, p.h, p.bgra));
    }
    st.pal = Palette::new(dark, st.accent, st.cfg.look.tint);
    let app = |id: &str, name: &str, t: &str| os::apps::App { id: id.into(), name: name.into(), target: t.into(), ..Default::default() };
    st.apps = vec![
        app("Microsoft.Windows.Explorer", "Explorer", ""),
        app("Microsoft.WindowsNotepad_8wekyb3d8bbwe!App", "Notepad", ""),
        app("Microsoft.WindowsCalculator_8wekyb3d8bbwe!App", "Calculator", ""),
        app("Microsoft.Paint_8wekyb3d8bbwe!App", "Paint", ""),
        app("Microsoft.WindowsTerminal_8wekyb3d8bbwe!App", "Terminal", ""),
        app("MSEdge", "Microsoft Edge", ""),
        app("Notes", "Notes", ""),
        app("windows.immersivecontrolpanel_cw5n1h2txyewy!microsoft.windows.immersivecontrolpanel", "Settings", ""),
    ];
    let notes = &mut st.apps[6];
    (notes.target, notes.remove) = (r"C:\Program Files\Notes\notes.exe".into(), Remove::Entry(Entry { name: "Notes".into(), ..Default::default() }));
    let ids: Vec<String> = st.apps.iter().map(|a| a.id.clone()).collect();
    st.taskbar_pins = ids[..5].to_vec();
    st.tasks = ids
        .iter()
        .enumerate()
        .map(|(i, id)| Task { id: id.clone(), windows: if i % 2 == 0 { (0..1 + i as isize / 3).map(|k| (i * 10) as isize + k + 1).collect() } else { vec![] }, pinned: i < 5 })
        .collect();
    for t in &st.tasks {
        for w in &t.windows {
            st.owner.insert(*w, t.id.clone());
            let title = match w {
                1 => "Pictures",
                21 => "Calculator",
                41 => "cargo build",
                42 => "~/projects",
                61 => "Packing list",
                62 => "Recipes",
                _ => "Ideas for the garden",
            };
            st.wins.push(os::wins::Win { hwnd: *w, title: title.into(), aumid: t.id.clone(), exe: String::new(), pid: 1, minimized: w % 4 == 3, monitor: 1 });
        }
    }
    st.active = 21;
    st.attention.insert(61);
    st.switch = st.wins.iter().map(|w| w.hwnd).collect();
    st.selected = 1;
    let mut cover = vec![];
    for y in 0..96u32 {
        for x in 0..96u32 {
            let d = ((x as f32 - 60.0).hypot(y as f32 - 38.0) / 26.0).min(1.0);
            cover.extend_from_slice(&[(150.0 - 70.0 * d) as u8, (120.0 + 60.0 * (1.0 - d)) as u8, (240.0 - 60.0 * d - y as f32 * 0.6) as u8, 255]);
        }
    }
    let cover = Arc::new(Pixels { w: 96, h: 96, bgra: cover });
    let tint = smooth_core::color::accent(&cover.rgba());
    st.cover = Some((cover.clone(), Bitmap::new(96, 96, cover.bgra.clone()), tint));
    st.track = Some(os::media::Track {
        app: "MSEdge".into(),
        title: "Northern Lights".into(),
        artist: "The Quiet Hours".into(),
        cover: Some(cover),
        playing: true,
        position: 83.0,
        duration: 214.0,
        at: Instant::now(),
        can_next: true,
        can_prev: true,
        can_seek: true,
        sources: 2,
    });
    let dev = |id: &str, name: &str, h| os::audio::Device { id: id.into(), name: name.into(), headphones: h };
    let ses = |exe: &str, volume, muted| os::audio::Session { exe: exe.into(), volume, muted, playing: true };
    st.sound = os::audio::Sound {
        volume: 0.62,
        muted: false,
        device: "a".into(),
        devices: vec![dev("a", "Headphones", true), dev("b", "Desk speakers", false)],
        sessions: vec![ses(r"C:\Windows\explorer.exe", 0.8, false), ses(r"C:\Windows\notepad.exe", 0.4, true), ses("", 0.5, false)],
    };
    let wifi = |s: &str, signal, secure, known, connected| os::net::Wifi { ssid: s.into(), signal, secure, known, connected, profile: s.into(), auto: known };
    let bt = |n: &str, connected, battery| os::net::Bluetooth { name: n.into(), connected, battery };
    st.keyboard = 0x0409;
    let t = os::util::now();
    let chat = |id: &str, title: &str, folder: &str, phase, ago| smooth_core::claude::Chat { id: id.into(), title: title.into(), folder: folder.into(), phase, since: t - ago, updated: t - ago };
    st.chats = vec![
        chat("1", "Release notes for spring", "Website", Phase::Approval, 130),
        chat("2", "Dark theme for the settings", "Notes", Phase::Working, 400),
        chat("3", "ترتيب ملفات الموقع", "Website", Phase::Working, 1500),
        chat("4", "Rename the photos", "Pictures", Phase::Done, 7300),
        chat("5", "", "Garden", Phase::Idle, 30_000),
    ];
    st.net = os::net::Net {
        online: true,
        name: "Lighthouse".into(),
        wireless: true,
        bars: 3,
        wifi: Some(true),
        bluetooth: Some(true),
        networks: vec![wifi("Lighthouse", 90, true, true, true), wifi("Harbour Guest", 70, false, false, false), wifi("Library", 40, true, false, false)],
        blocked: false,
        failed: Some("Harbour Guest".into()),
        joining: None,
        joined: None,
        vpn: false,
        devices: vec![bt("Headphones", true, Some(80)), bt("Keyboard", false, None)],
    };
    st.wifi_open = Some("Lighthouse".into());
    st.wifi_ask = Some("Library".into());
    st.battery = Some(os::power::Battery { percent: 78, charging: false, plugged: false, saver: false, minutes: Some(312) });
    st.screens = vec![os::power::Screen { monitor: 1, level: 0.7 }];
    st.mode = Some(os::power::Mode::Balanced);
    st.plans = vec![os::power::Plan { id: 1, name: "Balanced".into(), active: true }, os::power::Plan { id: 2, name: "High performance".into(), active: false }];
    const GB: u64 = 1 << 30;
    let disk = |letter, label: &str, free, total| os::stats::Disk { letter, label: label.into(), free: free * GB, total: total * GB };
    st.stats = os::stats::Stats { cpu: 0.41, mem_used: 27 * GB, mem_total: 32 * GB, disks: vec![disk('C', "", 296, 953), disk('D', "Games", 120, 1862)], down: 1.4e6, up: 9.2e4 };
    st.cpu = (0..60).map(|i| 0.25 + 0.2 * (i as f32 * 0.35).sin().abs() + if i % 13 == 0 { 0.25 } else { 0.0 }).collect();
    st.traffic = (0..60).map(|i| (6e5 + 5e5 * (i as f32 * 0.3).sin(), 1e5 + 8e4 * (i as f32 * 0.5).cos())).collect();
    st.top = [("explorer", 0.12, 900), ("notepad", 0.06, 420), ("regedit", 0.02, 300), ("write", 0.01, 210), ("hh", 0.01, 120), ("splwow64", 0.0, 80)]
        .iter()
        .map(|p| os::stats::Process { exe: format!(r"C:\Windows\{}.exe", p.0), cpu: p.1, memory: p.2 << 20 })
        .collect();
    let utc = os::util::now();
    let note = |id, app: &str, aumid: &str, title: &str, body: &str, ago| os::notify::Note {
        id,
        app: app.into(),
        aumid: aumid.into(),
        title: title.into(),
        body: body.into(),
        at: utc - ago,
        face: None,
        link: None,
    };
    st.notes = vec![
        note(1, "Mail", "MSEdge", "Olek Kowal", "Are we still on for tomorrow? I can bring the prints.", 240),
        note(2, "Calendar", "Microsoft.WindowsNotepad_8wekyb3d8bbwe!App", "Design review", "Starts in 15 minutes in the small room", 3000),
    ];
    st.code = Some(Code { digits: "482913".into(), from: "Messages".into(), copied: false, until: Instant::now() + Duration::from_secs(60) });
    for (t, k) in [
        (500, StashKind::Text("https://www.rust-lang.org/learn".into())),
        (90, StashKind::Files(vec![r"C:\Windows\notepad.exe".into(), "b".into()])),
        (40, StashKind::Text("Meet at the north entrance, 13:00".into())),
        (5, StashKind::Code { code: "482913".into(), from: "Messages".into() }),
    ] {
        st.stash.push(k, utc - t, None);
    }
    st.stash.items[1].pinned = true;
    st.todos = [("Send the invoice", false), ("Water the plants", false), ("Book train tickets", true)].iter().map(|t| Todo { text: t.0.into(), done: t.1, day }).collect();
    let ev = |t: &str, place: &str, d: i64, m: i64, len: i64| Event { title: t.into(), place: place.into(), start: day.add(d).at(m), end: day.add(d).at(m + len), all_day: false };
    st.events = vec![ev("Design review", "Small room", 0, 990, 45), ev("Dinner with Ola", "", 0, 1140, 90), ev("Dentist", "", 2, 600, 30), ev("Release day", "", 4, 540, 60)];
    st.own = vec![OwnEvent { title: "Call the bank".into(), start: day.at(17 * 60 + 30) }];
    st.weather = Some(Weather { sun: vec![],
        temp: 17.0,
        feels: 15.4,
        wind: 14.0,
        humidity: 62.0,
        sky: Sky::Partly,
        day: true,
        hours: (0..24).map(|i| (((16 + i) % 24) as u8, 17.0 - i as f32 * 0.4, if i % 5 == 3 { Sky::Rain } else { Sky::Partly }, i as f32 * 7.0 % 60.0)).collect(),
        days: (0..7).map(|i| (day.add(i), 6.0 + i as f32, 15.0 + (i % 3) as f32 * 2.0, [Sky::Partly, Sky::Rain, Sky::Clear][i as usize % 3])).collect(),
    });
    let win = |label: &str, used, left, length| Window { label: label.into(), used, resets_at: utc + left, length };
    let plan = |id: &str, name: &str, maker: &str, windows, ago| Plan { id: id.into(), name: name.into(), maker: maker.into(), windows, seen: utc - ago, spare: 0 };
    st.accounts = vec![
        plan("claude", "Claude", "Claude", vec![win("", 58.0, 7200, 18000), win("", 34.0, 4 * 86400, 7 * 86400)], 0),
        plan("codex", "Codex", "Codex", vec![win("", 81.0, 9000, 18000), win("", 61.0, 2 * 86400, 7 * 86400)], 4000),
    ];
    st.found = crate::jobs::Found { t3: Some(2), own: vec![] };
    st.github = (0..200).map(|i| (day.add(i - 199), [0, 2, 1, 3, 4, 0, 1][(i * i) as usize % 7], (i * i) as u32 % 7 * 2)).map(|(d, l, n)| (d, l, if l == 0 { 0 } else { n.max(1) })).collect();
    for d in 0..7 {
        for (i, a) in ids.iter().enumerate().take(5) {
            st.screen.add(day.add(-d), a, 900 * (5 - i as i64) + d * 700);
        }
    }
    st.recent = vec![("notepad.exe".into(), r"C:\Windows\notepad.exe".into()), ("win.ini".into(), r"C:\Windows\win.ini".into())];
    st.wallpapers = os::wallpaper::choices(12);
    st.towns = vec![];
    st
}

#[cfg(test)]
#[path = "pictures.rs"]
mod pictures;
#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use smooth_compose::parts::{Glow, Wave};
    use smooth_core::config::Edge;
    /// On a thread like the one of the interface. Nothing is shown.
    pub fn drawing(f: impl FnOnce(Rc<Gfx>) + Send + 'static) {
        std::thread::spawn(|| unsafe {
            RoInitialize(RO_INIT_SINGLETHREADED).unwrap();
            let how = DispatcherQueueOptions { dwSize: size_of::<DispatcherQueueOptions>() as u32, threadType: DQTYPE_THREAD_CURRENT, apartmentType: DQTAT_COM_STA };
            let _queue = CreateDispatcherQueueController(how).unwrap();
            f(Gfx::new().unwrap());
        })
        .join()
        .unwrap();
    }
    #[test]
    fn the_orb_leaves_nothing_on_the_graphics_card() {
        use smooth_core::orb::{Orb, COLS, FRAMES};
        drawing(|gfx| {
            let sheet = crate::orb::pictures(Orb::Hear, Color::WHITE).unwrap();
            let reel = smooth_compose::parts::Reel::new(&gfx, rect(0.0, 0.0, 28.0, 28.0), &sheet, FRAMES, COLS, 0, Some((30, None))).unwrap();
            drop(reel);
            assert_eq!(Rc::strong_count(&sheet), 2, "one here, one kept for the next time");
            crate::orb::forget();
            assert_eq!(Rc::strong_count(&sheet), 1);
        });
    }
    /// The large pill has the buttons of the small one, and all of them are on it.
    #[test]
    fn the_large_pill_keeps_the_buttons_for_the_music() {
        drawing(|gfx| {
            let mut st = demo(true, None, None);
            let ctx = Ctx { apps: 0, monitor: 1, w: 1920.0, h: 1080.0 };
            (st.cfg.bar.pill_top, st.code, st.toast, st.shot, st.timer) = (true, None, None, None, None);
            // The large pill of those who switched the card off.
            st.cfg.bar.island = false;
            (st.due, st.events, st.work, st.agents) = (vec![], vec![], vec![], None);
            let what = What::Island(Island::Pill);
            let drawn = |st: &State| {
                let (w, h) = views::size(st, &gfx.shared, ctx, &what);
                let mut out = Out::default();
                gfx.offscreen(w as u32, h as u32, 1.0, |p| out = view(p, st, ctx, &what, rect(0.0, 0.0, w, h))).unwrap();
                assert!(out.spots.iter().all(|s| s.r.x >= 0.0 && s.r.y >= 0.0 && s.r.right() <= w && s.r.bottom() <= h));
                (out, w)
            };
            let labels = |o: &Out| o.spots.iter().map(|s| s.label.clone()).collect::<Vec<_>>();
            let small = drawn(&st).0;
            assert_eq!(small.spots.len(), 4, "the pill and three buttons: {:?}", labels(&small));
            st.swollen = Some(Swollen { monitor: 1, orb: 160.0 });
            let (large, w) = drawn(&st);
            assert_eq!(labels(&large), labels(&small));
            let orb = large.orb.unwrap().0;
            assert!(orb.w == 160.0 && (orb.cx() - w / 2.0).abs() < 1.0);
            // They stand under the orb, not on it.
            assert!(large.spots[1..].iter().all(|s| s.r.y > orb.bottom() - 14.0), "{orb:?}");
        });
    }
    #[test]
    fn the_orb_can_travel() {
        use smooth_core::orb::{Orb, COLS, FRAMES};
        drawing(|gfx| {
            let sheet = crate::orb::pictures(Orb::Hear, Color::WHITE).unwrap();
            let (small, large) = (rect(6.0, 5.0, 38.0, 38.0), rect(90.0, 0.0, 160.0, 160.0));
            let reel = smooth_compose::parts::Reel::new(&gfx, large, &sheet, FRAMES, COLS, 0, Some((30, None))).unwrap();
            for on in [smooth_motion::Motion::default().panel(), None] {
                reel.travel(large, small, large, on).unwrap();
                reel.swell(0.5).unwrap();
            }
            reel.place(large).unwrap();
        });
    }
    /// An error in one of these would look like a graphics card that went away.
    #[test]
    fn the_light_and_the_bars_can_be_made() {
        drawing(|gfx| {
            let w = Wave::new(&gfx, rect(8.0, 8.0, 39.0, 30.0), Color::WHITE).unwrap();
            w.set(&[0.0, 0.2, 1.0, 0.4, 2.0], Duration::from_millis(90)).unwrap();
            w.place(rect(9.0, 9.0, 39.0, 30.0)).unwrap();
            let g = Glow::new(&gfx, rect(0.0, 0.0, 126.0, 126.0), Color::WHITE.alpha(0.5)).unwrap();
            g.place(rect(5.0, 5.0, 126.0, 126.0)).unwrap();
        });
    }
    /// The middle button mutes there, so it must not reach over what is beside it.
    #[test]
    fn the_sign_of_the_sound_has_its_own_place() {
        drawing(|gfx| {
            let mut st = demo(true, None, None);
            let ctx = Ctx { apps: 0, monitor: 1, w: 1920.0, h: 1080.0 };
            let what = What::Island(Island::Status);
            for (battery, microphone) in [(st.battery, vec![]), (None, vec!["a".to_string()])] {
                (st.battery, st.in_use.microphone) = (battery, microphone);
                let (w, h) = views::size(&st, &gfx.shared, ctx, &what);
                let mut out = Out::default();
                gfx.offscreen(w as u32, h as u32, 1.0, |p| out = view(p, &st, ctx, &what, rect(0.0, 0.0, w, h))).unwrap();
                let (from, to) = out.sound.unwrap();
                let quick = out.spots.iter().find(|s| matches!(s.act, Act::Toggle(What::Quick(_)))).unwrap().r;
                assert_eq!(to - from, 28.0);
                // The sign of the network is on its left, and the battery on its right if there is one.
                assert!(from > quick.x + 16.0 && if battery.is_some() { to + 19.0 < quick.right() } else { to <= quick.right() + 0.5 }, "{from} {to} {quick:?}");
            }
        });
    }
    #[test]
    fn who_listens_has_a_line_of_its_own() {
        drawing(|gfx| {
            let mut st = demo(true, None, None);
            let ctx = Ctx { apps: 0, monitor: 1, w: 1920.0, h: 1080.0 };
            let what = What::Quick(Quick::Main);
            // The rows of the picture, from top to bottom. It can be saved like those in `pictures`.
            let out = std::env::var("SMOOTH_PICTURES").ok().filter(|v| !v.is_empty());
            let drawn = |st: &State| -> Vec<Vec<u8>> {
                let (w, h) = views::size(st, &gfx.shared, ctx, &what);
                let p = gfx.offscreen(w as u32, h as u32, 1.0, |p| _ = view(p, st, ctx, &what, rect(0.0, 0.0, w, h))).unwrap();
                if let Some(out) = &out {
                    let name = format!("{out}/quick settings, battery {}, listening {}.png", st.battery.is_some(), !st.in_use.microphone.is_empty());
                    os::image::save_png(name.as_ref(), &Pixels { w: w as u32, h: h as u32, bgra: p.clone() }).unwrap();
                }
                p.chunks(w as usize * 4).map(<[u8]>::to_vec).collect()
            };
            for battery in [st.battery, None] {
                (st.battery, st.in_use.microphone) = (battery, vec![]);
                let quiet = drawn(&st);
                st.in_use.microphone = vec!["Notes".into()];
                let loud = drawn(&st);
                // One line more, and everything above and below it, the battery too, is as it was.
                let (line, foot) = (loud.len() - quiet.len(), 16 + 36);
                let above = quiet.len() - foot;
                assert_eq!(line, 28);
                assert!(loud[..above] == quiet[..above] && loud[above + line..] == quiet[above..]);
                assert!(loud[above..above + line].iter().flatten().any(|b| *b > 100), "nothing is written there");
            }
        });
    }
    #[test]
    fn names_are_shown_while_pointing_if_they_are_wanted() {
        drawing(|gfx| {
            let mut st = demo(true, None, None);
            let ctx = Ctx { apps: 5, monitor: 1, w: 1920.0, h: 1080.0 };
            let what = What::Island(Island::Apps);
            let tips = |st: &State| {
                let (w, h) = views::size(st, &gfx.shared, ctx, &what);
                let mut out = Out::default();
                gfx.offscreen(w as u32, h as u32, 1.0, |p| out = view(p, st, ctx, &what, rect(0.0, 0.0, w, h))).unwrap();
                // Those who cannot see it are told the name in any case.
                let apps: Vec<_> = out.spots.iter().filter(|s| matches!(s.act, Act::App(_))).collect();
                assert!(apps.len() == 5 && apps.iter().all(|s| !s.label.is_empty()));
                apps.iter().filter(|s| s.tip.is_some()).count()
            };
            assert!(st.cfg.bar.labels, "it is on to begin with");
            assert_eq!(tips(&st), 5);
            st.cfg.bar.labels = false;
            assert_eq!(tips(&st), 0);
        });
    }
    #[test]
    fn a_purple_cover_leaves_the_bar_green() {
        let mut st = demo(true, None, None);
        let mut cover = |hex: u32| {
            let px = [hex as u8, (hex >> 8) as u8, (hex >> 16) as u8, 255].repeat(64);
            let p = Pixels { w: 8, h: 8, bgra: px };
            let tint = smooth_core::color::accent(&p.rgba());
            st.cover = Some((Arc::new(p.clone()), Bitmap::new(8, 8, p.bgra), tint));
            views::bar::music_color(&st).hex()
        };
        assert_eq!(cover(0x6d28d9), "#4ade80");
        assert_ne!(cover(0xc02020), "#4ade80", "any other colour comes from the cover");
        // One that was typed in stays, purple or not.
        let c = Config::parse("[look]\naccent = \"#a78bfa\"\n");
        assert_eq!(c.look.accent, "#a78bfa");
        st.pal = Palette::new(true, Color::parse(&c.look.accent).unwrap(), 0.5);
        assert_eq!(st.pal.accent.hex(), "#a78bfa");
    }
    #[test]
    fn ask_holds_still_and_shows_when_it_listens() {
        drawing(|gfx| {
            let look = os::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, polish: false };
            let mut st = State::new(Default::default(), look);
            let ctx = Ctx { apps: 0, monitor: 1, w: 1920.0, h: 1080.0 };
            let drawn = |st: &State| {
                let (w, h) = views::size(st, &gfx.shared, ctx, &What::Ask);
                let mut out = Out::default();
                gfx.offscreen(w as u32, h as u32, 1.0, |p| out = view(p, st, ctx, &What::Ask, rect(0.0, 0.0, w, h))).unwrap();
                out
            };
            ask(&mut st, "open chrome");
            // Files come a moment after a letter and go with the next one. What Enter opens stays where it is meanwhile.
            for edge in [Edge::Top, Edge::Bottom] {
                st.cfg.bar.edge = edge;
                let places: Vec<Rect> = (1..=4)
                    .map(|n| {
                        st.results = vec![st.results[0].clone(); n];
                        drawn(&st).ring.unwrap().0
                    })
                    .collect();
                assert!(places.iter().all(|p| *p == places[0]), "{edge:?}: {places:?}");
            }
            // The light and the bars say that the microphone is open, so they have to be right.
            let got = Ear::Got("Chrome".into());
            for (ear, open) in [(Ear::Off, false), (Ear::Starting, false), (Ear::On, true), (Ear::Missed(true), true), (Ear::Unsure, false), (got, false), (Ear::NoMic, false)] {
                st.ear = ear;
                let out = drawn(&st);
                assert!(out.glow.is_some() == open && out.wave.is_some() == open);
            }
        });
    }
}
