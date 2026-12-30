//! Settings. Each page is a list of rows; every change applies at once.
use super::bar::{limit, utc};
use super::welcome::mark;
use crate::looks::Card;
use crate::state::*;
use crate::ui::*;
use smooth_core::config::*;
use smooth_core::i18n::{plural, tr};
use smooth_core::release::Version;
use smooth_core::usage::seats;
use smooth_core::{rect, who, Rect};
use std::rc::Rc;

pub const W: f32 = 880.0;
pub const H: f32 = 620.0;
const NAV: f32 = 216.0;
const ROW_PAD: f32 = 16.0;
const ROW_RADIUS: f32 = 14.0;

fn page(p: Page) -> (char, &'static str) {
    match p {
        Page::General => (g::SETTINGS, tr("General")),
        Page::Look => (g::BRUSH, tr("Appearance")),
        Page::Bar => (g::APPS, tr("Bar")),
        Page::Home => (g::HOME, tr("Home panel")),
        Page::Search => (g::SEARCH, tr("Start and search")),
        Page::Alerts => (g::BELL, tr("Notifications")),
        Page::Keys => (g::KEYBOARD, tr("Shortcuts")),
        Page::Ai => (g::BOLT, tr("AI limits")),
        Page::Feeds => (g::GLOBE, tr("Weather and accounts")),
        Page::Privacy => (g::SHIELD, tr("Privacy")),
        Page::About => (g::INFO, tr("About")),
    }
}

pub fn draw(ui: &mut Ui, p: Page) {
    let c = ui.c;
    let mut a = ui.p.area();
    let mut nav = a.cut_left(NAV).inset(12.0, 14.0);
    let mut top = nav.cut_top(46.0);
    top.cut_left(8.0);
    mark(ui, top.cut_left(22.0).center(20.0, 20.0));
    top.cut_left(10.0);
    ui.text(smooth_core::APP, top, 15.0, 600, c.text);
    nav.cut_top(6.0);
    for x in Page::ALL {
        let r = nav.cut_top(40.0).inset(0.0, 1.5);
        let on = x == p;
        let (gl, name) = page(x);
        if on {
            ui.out.ring = Some((r, 12.0));
        }
        ui.spot(r, name, 12.0, Act::Open(What::Settings(x))).role = Role::Radio(on);
        let mut q = r.inset(11.0, 0.0);
        ui.p.icon(gl, q.cut_left(18.0), 15.0, if on { c.accent } else { c.dim });
        q.cut_left(11.0);
        ui.text(name, q, 13.0, if on { 600 } else { 400 }, c.text);
        if x == Page::About && ui.st.update.newer().is_some() {
            ui.p.circle(r.right() - 14.0, r.cy(), 3.5, c.accent);
        }
    }
    ui.p.fill(rect(a.x, a.y + 16.0, 1.0, a.h - 32.0), 0.0, c.line);
    let mut a = a.inset(26.0, 16.0);
    let mut head = a.cut_top(42.0);
    ui.icon_button(head.cut_right(34.0).center(32.0, 32.0), g::CLOSE, tr("Close"), Act::Close);
    ui.text(page(p).1, head, 20.0, 600, c.text);
    a.cut_top(8.0);
    // Measure the page by laying it out without painting.
    let h = {
        let mut l = List { ui, a: rect(0.0, 0.0, a.w, 1e5), dry: true };
        rows(&mut l, p);
        1e5 - l.a.h
    };
    ui.out.body = Some((a, h + 12.0));
}

pub fn body(ui: &mut Ui, p: Page) {
    let a = ui.p.area();
    rows(&mut List { ui, a, dry: false }, p);
}

struct List<'u, 'a, 'p> {
    ui: &'u mut Ui<'a, 'p>,
    a: Rect,
    dry: bool,
}

type Pick<'x> = (&'x str, bool, Change);

impl List<'_, '_, '_> {
    fn section(&mut self, s: &str) {
        self.a.cut_top(8.0);
        let r = self.a.cut_top(28.0);
        if !self.dry {
            self.ui.text(s, r.inset(4.0, 0.0), 12.5, 600, self.ui.c.dim);
        }
    }
    /// Inline controls use the padded content area. A switch uses the entire card.
    fn row(&mut self, title: &str, sub: &str, ctl: f32) -> Option<Rect> {
        self.card(title, sub, ctl).map(|r| r.inset(ROW_PAD, 0.0))
    }
    fn card(&mut self, title: &str, sub: &str, ctl: f32) -> Option<Rect> {
        let r = self.a.cut_top(if sub.is_empty() { 50.0 } else { 62.0 }).inset(0.0, 3.0);
        if self.dry {
            return None;
        }
        let c = self.ui.c;
        self.ui.p.fill(r, ROW_RADIUS, c.card);
        let q = r.inset(ROW_PAD, 0.0);
        let w = q.w - ctl - 14.0;
        if sub.is_empty() {
            self.ui.text(title, rect(q.x, q.y, w, q.h), 13.5, 400, c.text);
        } else {
            self.ui.text(title, rect(q.x, q.y + 9.0, w, 20.0), 13.5, 400, c.text);
            self.ui.text(sub, rect(q.x, q.y + 29.0, w, 18.0), 12.0, 400, c.faint);
        }
        Some(r)
    }
    fn toggle(&mut self, title: &str, sub: &str, on: bool, f: fn(&mut Config)) {
        self.switch(title, sub, on, Act::Set(Rc::new(f)));
    }
    fn switch(&mut self, title: &str, sub: &str, on: bool, act: Act) {
        if let Some(r) = self.card(title, sub, 44.0) {
            self.ui.toggle(r, ROW_PAD, ROW_RADIUS, on, title, act);
        }
    }
    fn pick(&mut self, title: &str, sub: &str, items: &[Pick]) {
        let w = items.iter().map(|i| self.ui.p.measure(i.0, 12.5, 600)).fold(0.0, f32::max) + 26.0;
        let w = (w * items.len() as f32).min((self.a.w - 2.0 * ROW_PAD) * 0.62);
        let Some(q) = self.row(title, sub, w) else { return };
        let r = rect(q.right() - w, q.cy() - 17.0, w, 34.0);
        let v: Vec<_> = items.iter().map(|(l, on, f)| (l.to_string(), *on, Act::Set(f.clone()))).collect();
        let from = self.ui.out.spots.len();
        self.ui.segments(r, &v);
        // Whoever cannot see the row hears which one it is.
        self.ui.out.spots[from..].iter_mut().for_each(|s| s.detail = title.into());
    }
    fn button(&mut self, title: &str, sub: &str, label: &str, act: Act) {
        let w = self.ui.p.measure(label, 13.0, 600) + 32.0;
        if let Some(q) = self.row(title, sub, w) {
            self.ui.button(rect(q.right() - w, q.cy() - 16.0, w, 32.0), None, label, Kind::Normal, act).detail =
                [title, sub].iter().filter(|s| !s.is_empty()).map(|s| s.to_string()).collect::<Vec<_>>().join(", ");
        }
    }
    fn field(&mut self, title: &str, sub: &str, f: Field, hint: &str) {
        let w = (self.a.w - 2.0 * ROW_PAD) * 0.36;
        if let Some(q) = self.row(title, sub, w) {
            self.ui.field(rect(q.right() - w, q.cy() - 17.0, w, 34.0), f, hint, None, 13.0);
            if let Some(s) = self.ui.out.spots.last_mut() {
                s.detail = title.into();
            }
        }
    }
    fn note(&mut self, s: &str) {
        let w = self.a.w - 8.0;
        let h = self.ui.p.shared().measure(s, 12.5, 400, Some(w)).1;
        let r = self.a.cut_top(h + 12.0);
        if !self.dry {
            self.ui.para(s, rect(r.x + 4.0, r.y + 4.0, w, h), 12.5, self.ui.c.dim);
        }
    }
}

macro_rules! picks {
    ($cur:expr, $a:ident . $b:ident; $($label:expr => $val:expr),+ $(,)?) => {
        &[$(($label, $cur == $val, Rc::new(|c: &mut Config| c.$a.$b = $val) as Change)),+]
    };
}

/// The orb, the weather card, the planet and the photos: each with its own switch, all off until he turns them on.
fn bigger_looks(l: &mut List) {
    let st = l.ui.st;
    let cfg = &st.cfg;
    l.section(tr("Bigger looks"));
    l.toggle(tr("Full-screen orb"), &tr("After “{}”, while it listens or speaks").replace("{}", smooth_core::who::wake()), cfg.looks.orb, |c| c.looks.orb ^= true);
    l.toggle(tr("Weather card"), tr("When you ask for the weather by voice"), cfg.looks.weather, |c| c.looks.weather ^= true);
    if cfg.looks.weather {
        match cfg.weather.town {
            Some(_) => l.button(tr("See it now"), "", tr("Show"), Act::Look(Card::Weather)),
            None => l.note(tr("Choose a town first, under Weather and accounts. Nothing is fetched until then.")),
        }
    }
    let grows = if cfg.home.pulse { "It grows as you tick today's study blocks, or your to-dos if there are none" } else { "It grows as you tick today's to-dos" };
    l.toggle(tr("Growing planet"), tr(grows), cfg.looks.planet, |c| c.looks.planet ^= true);
    if cfg.looks.planet {
        l.button(tr("See it now"), "", tr("Show"), Act::Look(Card::Planet));
    }
    if cfg.looks.planet || cfg.looks.weather {
        l.toggle(tr("Keep them on the desktop"), tr("The planet and the weather card, behind your windows"), cfg.looks.desktop, |c| c.looks.desktop ^= true);
    }
    let list = if cfg.home.pulse { "Today's study blocks and your to-dos, with round ticks" } else { "Your to-dos, with round ticks" };
    l.toggle(tr("To-do list on the desktop"), tr(list), cfg.looks.todo, |c| c.looks.todo ^= true);
    l.pick(
        tr("Away screen"),
        tr("The time, the month and the weather, after the mouse and keys have rested"),
        picks!(cfg.looks.away, looks.away; tr("Off") => 0, "2 min" => 2, "5 min" => 5, "10 min" => 10, "15 min" => 15),
    );
    if cfg.evening.ready() {
        l.toggle(tr("Evening wallpaper"), tr("The same picture around sunrise and sunset, and at night. Off: yours all day"), cfg.evening.on, |c| c.evening.on ^= true);
    }
    l.toggle(tr("Photo slideshow"), tr("Your own photos out of one folder"), cfg.looks.slideshow, |c| c.looks.slideshow ^= true);
    if cfg.looks.slideshow {
        let folder = cfg.looks.photos.as_str();
        l.button(tr("Photo folder"), if folder.is_empty() { tr("Nothing is read until you choose one") } else { folder }, tr("Choose folder"), Act::ChoosePhotos);
        if !folder.is_empty() {
            l.button(tr("See it now"), "", tr("Show"), Act::Look(Card::Photos));
        }
    }
    l.note(tr("They never cover a game, a full-screen app or a call. A click sends them away."));
}

pub fn island_name(i: Island) -> &'static str {
    match i {
        Island::Status | Island::Signs => tr("Clock and status"),
        Island::Clock => tr("Clock"),
        Island::Pill => tr("Pill"),
        Island::Apps => tr("Apps"),
        Island::Memory => tr("Memory"),
        Island::Cpu => tr("Processor"),
        Island::Disk => tr("Disks"),
        Island::Network => tr("Network"),
        Island::Ai => tr("AI limits"),
        Island::Github => "GitHub",
        Island::Claude => "Claude",
        Island::ScreenTime => tr("Screen time"),
        Island::Wallpaper => tr("Wallpaper"),
        Island::Desktop => tr("Show desktop"),
    }
}

fn rows(l: &mut List, p: Page) {
    let st = l.ui.st;
    let cfg = &st.cfg;
    match p {
        Page::General => {
            l.section(tr("Basics"));
            l.pick(tr("Language"), "", picks!(cfg.general.language, general.language; tr("Automatic") => Lang::Auto, "English" => Lang::En, "Polski" => Lang::Pl));
            l.field(tr("What to call you"), "", Field::Name, st.user.split(' ').next().unwrap_or(""));
            l.pick(tr("Size"), "", picks!(cfg.general.size, general.size; tr("Extra small") => Size::ExtraSmall, tr("Small") => Size::Small, tr("Normal") => Size::Normal, tr("Large") => Size::Large, tr("Larger") => Size::Larger));
            l.pick(tr("Clock"), "", picks!(cfg.general.clock, general.clock; tr("Automatic") => Clock::Auto, "24 h" => Clock::H24, "12 h" => Clock::H12));
            l.toggle(tr("Week starts on Monday"), "", cfg.general.week_starts_monday, |c| c.general.week_starts_monday ^= true);
            l.section("Windows");
            l.switch(tr("Start with Windows"), "", st.autostart, Act::Autostart(!st.autostart));
            l.toggle(tr("Replace the taskbar"), tr("The Windows taskbar hides while this runs"), cfg.general.replace_taskbar, |c| c.general.replace_taskbar ^= true);
            l.toggle(tr("Step aside for games"), tr("Hides everything and lets go of the keyboard while a game is full screen"), cfg.games.step_aside, |c| c.games.step_aside ^= true);
        }
        Page::Look => {
            l.section(tr("Glass"));
            l.pick(tr("Theme"), "", picks!(cfg.look.theme, look.theme; tr("Dark") => Theme::Dark, tr("Light") => Theme::Light, tr("Like Windows") => Theme::Auto));
            l.pick(
                tr("Background"),
                tr("Live blurs what is behind; wallpaper costs less"),
                picks!(cfg.look.glass, look.glass; tr("Live") => Glass::Live, tr("Wallpaper") => Glass::Wallpaper, tr("Solid") => Glass::Solid),
            );
            if let Some(q) = l.row(tr("Tint"), tr("How strongly the glass is coloured"), 230.0) {
                let r = rect(q.right() - 220.0, q.cy() - 15.0, 220.0, 30.0);
                l.ui.slider(r, (cfg.look.tint - 0.3) / 0.65, None, tr("Tint"), Slide::Tint);
            }
            accent(l);
            l.pick(tr("Look of the bar"), "", picks!(cfg.bar.look, bar.look; tr("Clear glass") => Dress::Clear, tr("Green heart") => Dress::Heart, tr("Mac dock") => Dress::Dock));
            if cfg.bar.look == Dress::Dock && cfg.bar.hide == Hide::Never && cfg.bar.reserve_space {
                l.toggle(tr("Floating windows"), tr("Full-size windows get round corners, with the wallpaper around them"), cfg.bar.float, |c| c.bar.float ^= true);
            }
            if cfg.bar.hide == Hide::Never && cfg.bar.reserve_space {
                l.pick(tr("Behind the bar"), "", picks!(cfg.look.behind, look.behind; tr("Dark") => Behind::Dark, tr("Like the app above") => Behind::Apps, tr("Wallpaper") => Behind::Wallpaper));
            }
            l.field(tr("Typeface"), tr("Name of an installed font; empty for the system one"), Field::Font, "Segoe UI");
            l.section(tr("Motion"));
            l.pick(tr("Character"), "", picks!(cfg.look.style, look.style; tr("Springy") => MotionStyle::Springy, tr("Calm") => MotionStyle::Calm));
            l.pick("Alt+Tab", "", picks!(cfg.look.alt_tab, look.alt_tab; tr("3D stack") => SwitcherLook::Stack, tr("Cover flow") => SwitcherLook::Flow, tr("Grid") => SwitcherLook::Grid));
            l.pick(tr("Speed"), "", picks!(cfg.look.speed, look.speed; tr("Relaxed") => MotionSpeed::Relaxed, tr("Normal") => MotionSpeed::Normal, tr("Snappy") => MotionSpeed::Snappy));
            l.toggle(tr("Scroll long titles"), "", cfg.look.marquee, |c| c.look.marquee ^= true);
            l.toggle(tr("Colour from the album cover"), "", cfg.look.album_colour, |c| c.look.album_colour ^= true);
            if !st.look.animations {
                l.note(tr("Animation effects are switched off in Windows, so everything appears at once here too."));
            }
            bigger_looks(l);
        }
        Page::Bar => {
            l.section(tr("Position"));
            l.pick(tr("Place on the screen"), "", picks!(cfg.bar.edge, bar.edge; tr("Bottom") => Edge::Bottom, tr("Top") => Edge::Top));
            if cfg.bar.edge == Edge::Bottom {
                l.toggle(tr("Pill at the top"), tr("It stands alone, in the middle of the main screen"), cfg.bar.pill_top, |c| c.bar.pill_top ^= true);
                if cfg.bar.pill_top {
                    l.toggle(tr("Island with a card"), tr("Tiny while music plays; point at it and it opens"), cfg.bar.island, |c| c.bar.island ^= true);
                }
                if cfg.bar.pill_top && cfg.bar.look == Dress::Dock {
                    l.toggle(tr("Signs at the top"), tr("Beside the pill, in a strip that windows leave free"), cfg.bar.signs_top, |c| c.bar.signs_top ^= true);
                }
            }
            l.toggle(tr("On every screen"), "", cfg.bar.all_screens, |c| c.bar.all_screens ^= true);
            l.pick(
                tr("Hide by itself"),
                tr("Touch the edge of the screen to bring it back"),
                picks!(cfg.bar.hide, bar.hide; tr("Never") => Hide::Never, tr("When in the way") => Hide::Covered, tr("Always") => Hide::Always),
            );
            match cfg.bar.hide {
                Hide::Never => l.toggle(tr("Keep space for the bar"), tr("Maximised windows end above it"), cfg.bar.reserve_space, |c| c.bar.reserve_space ^= true),
                Hide::Covered => l.note(tr("The bar leaves while a window reaches it. The pill still comes out for notifications, codes and the volume.")),
                Hide::Always => l.note(tr("The pill still comes out for notifications, codes and the volume.")),
            }
            l.section(tr("Islands"));
            l.note(tr("Drag islands along the bar to arrange them."));
            for i in Island::ALL.iter().copied().filter(|i| !i.fixed()) {
                let on = cfg.bar.order.contains(&i);
                l.switch(island_name(i), "", on, Act::Set(Rc::new(move |c| if on { c.bar.order.retain(|x| *x != i) } else { c.bar.order.push(i) })));
            }
            l.section(tr("Apps"));
            l.toggle(tr("Magnify icons"), "", cfg.bar.magnify, |c| c.bar.magnify ^= true);
            l.toggle(tr("Download ring"), "", cfg.bar.download_ring, |c| c.bar.download_ring ^= true);
            l.toggle(tr("Microphone light"), "", cfg.bar.mic_light, |c| c.bar.mic_light ^= true);
            l.toggle(tr("Show names while pointing"), "", cfg.bar.labels, |c| c.bar.labels ^= true);
            for id in &cfg.bar.hidden_apps {
                let k = id.clone();
                l.button(&st.app_name(id), tr("Hidden from the bar"), tr("Show again"), Act::Set(Rc::new(move |c| c.bar.hidden_apps.retain(|x| *x != k))));
            }
        }
        Page::Home => {
            l.section(tr("What the pill opens"));
            l.toggle(tr("Music"), "", cfg.home.media, |c| c.home.media ^= true);
            l.toggle(tr("Timer and focus"), "", cfg.home.timer, |c| c.home.timer ^= true);
            l.toggle(tr("Stash"), tr("Remembers what you copied"), cfg.home.stash, |c| c.home.stash ^= true);
            l.toggle(tr("To do"), "", cfg.home.todo, |c| c.home.todo ^= true);
            l.toggle(tr("Notifications"), "", cfg.home.notifications, |c| c.home.notifications ^= true);
            l.toggle(tr("Calendar"), "", cfg.home.calendar, |c| c.home.calendar ^= true);
            l.toggle(tr("Pulse planner"), tr("Ask about your plan, tick it and change it"), cfg.home.pulse, |c| c.home.pulse ^= true);
            l.note(tr("Pulse is a planner of its own that runs on this laptop: github.com/ysf-ismail/pulse-planner. Without it this does nothing. Anybody in the room can hear your plan and tick in it; a change waits for Enter or a click."));
            l.section(tr("Focus"));
            l.pick(tr("Length"), "", picks!(cfg.home.focus_minutes, home.focus_minutes; "15" => 15, "25" => 25, "45" => 45, "60" => 60, "90" => 90));
        }
        Page::Search => {
            l.section(tr("Search"));
            l.pick(
                tr("Search the web with"),
                "",
                picks!(cfg.search.engine, search.engine; "Google" => Engine::Google, "DuckDuckGo" => Engine::DuckDuckGo, "Bing" => Engine::Bing, "Brave" => Engine::Brave),
            );
            l.field(tr("Open web pages with"), "", Field::Browser, tr("Default browser"));
            if HANDS {
                l.toggle(tr("Send WhatsApp messages"), tr("“Open WhatsApp and tell Juno that I am late”. One person, one message"), cfg.search.whatsapp, |c| c.search.whatsapp ^= true);
                // Before it is switched on, because every word of it has to be read first.
                l.note(tr(WHATSAPP_DOES));
            }
            l.toggle(tr("Find files"), tr("Uses the index Windows already keeps"), cfg.search.files, |c| c.search.files ^= true);
            l.section(tr("Start"));
            l.toggle(tr("Show recent files"), "", cfg.search.recent, |c| c.search.recent ^= true);
            l.toggle(tr("Show all apps"), tr("Without them only the pinned ones; search still finds everything"), cfg.search.all_apps, |c| c.search.all_apps ^= true);
            if smooth_platform::voice::can_wake() {
                l.section(tr("Ask"));
                // What is promised here has to be true with and without Claude.
                let (sub, more) = if cfg.ai.brain {
                    ("", st.named(tr("The microphone then stays open, except in full-screen games, in calls and while the laptop is locked. Nothing is recorded, and the sound never leaves this laptop. A sentence it does not understand can go to Claude as text, because you switched that on")))
                } else {
                    (tr("The microphone then stays open, except in full-screen games, in calls and while the laptop is locked. Nothing is recorded, and the sound never leaves this laptop"), String::new())
                };
                l.toggle(&tr("Listen for “{}”").replace("{}", who::wake()), sub, cfg.search.wake, |c| c.search.wake ^= true);
                if !more.is_empty() {
                    l.note(&more);
                }
                l.toggle(tr("Answer out loud"), tr("Also the answers to what you type, and when a long job is done"), cfg.speech.on, |c| c.speech.on ^= true);
                if cfg.speech.on {
                    l.toggle(tr("Natural voice, over the internet"), "", cfg.speech.natural, |c| c.speech.natural ^= true);
                    l.note(tr(VOICE_GETS));
                    if cfg.speech.natural && !smooth_platform::speak::can_help() {
                        l.note(tr("The natural voice is not installed, so nothing is said"));
                    }
                    l.button(tr("Voice"), "", tr("Try the voice"), Act::TryVoice);
                    l.toggle(&tr("Greet me when I only say “{}”").replace("{}", who::wake()), "", cfg.speech.greet, |c| c.speech.greet ^= true);
                    if cfg.speech.greet {
                        let first = smooth_core::speech::called("", &cfg.general.name);
                        l.field(tr("What the greeting calls you"), "", Field::CallMe, &first);
                    }
                    // Without a learned voice nothing listens without the name.
                    if smooth_platform::voice::knows_him() {
                        l.toggle(tr("Listen again after a reply"), tr("For a moment, without the wake word, and only to your own voice"), cfg.speech.follow_up, |c| c.speech.follow_up ^= true);
                    }
                }
            }
            l.section(tr("Good to know"));
            l.note(tr("Type a sum to calculate it, “timer 10” to start a timer, “yt”, “gh”, “wiki” or “maps” and a few words to search there."));
        }
        Page::Alerts => {
            l.section(tr("Notifications"));
            l.toggle(tr("Do not disturb"), tr("New ones wait quietly in the home panel"), cfg.alerts.do_not_disturb, |c| c.alerts.do_not_disturb ^= true);
            l.toggle(tr("Show in the pill"), "", cfg.alerts.in_pill, |c| c.alerts.in_pill ^= true);
            l.pick(tr("For how long"), "", picks!(cfg.alerts.seconds, alerts.seconds; "4 s" => 4, "6 s" => 6, "10 s" => 10, "20 s" => 20));
            l.toggle(tr("Offer login codes"), tr("A code from a message is one click from the clipboard"), cfg.alerts.codes, |c| c.alerts.codes ^= true);
            l.toggle(tr("Screenshots"), tr("They wait in the pill for a moment, to be dragged where you need them"), cfg.alerts.shots, |c| c.alerts.shots ^= true);
            l.section("T3 Code");
            l.pick(
                tr("Agents"),
                if st.found.t3.is_some() { tr("The pill tells, a click opens the thread") } else { tr("T3 Code is not on this computer") },
                picks!(cfg.alerts.agents, alerts.agents; tr("Off") => Agents::Off, tr("When needed") => Agents::Needed, tr("Also when done") => Agents::All),
            );
            l.section("Claude");
            l.toggle(tr("Also when done"), tr("The pill says which chat waits for you, while Claude is on the bar"), cfg.alerts.chats_done, |c| c.alerts.chats_done ^= true);
            l.section(tr("From other programs"));
            for id in &cfg.alerts.muted {
                let k = id.clone();
                l.button(&st.app_name(id), tr("Muted"), tr("Unmute"), Act::Set(Rc::new(move |c| c.alerts.muted.retain(|x| *x != k))));
            }
            if st.notes_denied {
                l.button(tr("Windows is not sharing notifications"), tr("Allow access in Windows settings"), tr("Open settings"), Act::Url("ms-settings:privacy-notifications".into()));
            }
            l.button(tr("Windows shows its own banners too"), tr("You can switch them off there"), tr("Open settings"), Act::Url("ms-settings:notifications".into()));
        }
        Page::Keys => {
            l.section(tr("Taken over from Windows"));
            l.toggle(tr("Windows key"), tr("Start, Win+1–9, Win+A, Win+B, Win+S"), cfg.general.win_key, |c| c.general.win_key ^= true);
            l.toggle("Alt+Tab", tr("Live window switcher; type to filter, Del closes"), cfg.general.alt_tab, |c| c.general.alt_tab ^= true);
            l.toggle(tr("Volume keys"), tr("The pill shows the volume instead of the Windows bubble"), cfg.general.media_keys, |c| c.general.media_keys ^= true);
            l.toggle(
                "Win+V",
                if cfg.feeds.clipboard { tr("What you copied, with pictures and a search") } else { tr("Needs “Remember what I copy”, under Privacy") },
                cfg.general.clips_key,
                |c| c.general.clips_key ^= true,
            );
            l.section(tr("All shortcuts"));
            for (k, t) in [
                ("Win", tr("Start and search")),
                ("Win + 1…9", tr("Open or switch to an app on the bar")),
                ("Win + Shift + 1…9", tr("New window of that app")),
                ("Win + A", tr("Quick settings")),
                ("Win + B", tr("Apps in the background")),
                ("Win + V", tr("What you copied")),
                ("Alt + Tab", tr("Switch windows")),
                ("Ctrl + ↵", tr("Open a result as administrator")),
                ("Esc", tr("Close")),
            ] {
                if let Some(q) = l.row(t, "", 190.0) {
                    let w = l.ui.p.measure(k, 12.5, 600) + 20.0;
                    let r = rect(q.right() - w, q.cy() - 13.0, w, 26.0);
                    l.ui.p.fill(r, 8.0, l.ui.c.track);
                    l.ui.center(k, r, 12.5, 600, l.ui.c.dim);
                }
            }
            l.note(tr("While a window that runs as administrator is in front, Windows keeps these keys to itself."));
        }
        Page::Ai => {
            l.section(tr("Where the numbers come from"));
            match st.found.t3 {
                Some(n) => {
                    let sub = format!("{} {}", tr("Found:"), plural(n as u64, "account with limits", "accounts with limits", ["konto z limitami", "konta z limitami", "kont z limitami"]));
                    l.toggle("T3 Code", &sub, cfg.ai.t3, |c| c.ai.t3 ^= true)
                }
                None => {
                    l.row("T3 Code", tr("Not on this PC. It knows the limits of all accounts you use in it"), 0.0);
                }
            }
            if st.claude_ready {
                l.row("Claude Code", tr("Connected: limits update while you use it"), 0.0);
            } else {
                l.button("Claude Code", tr("Reads your limits from its status line, never your account"), tr("Connect"), Act::ClaudeSetup);
            }
            l.toggle("Codex", tr("Reads what it writes down on this PC"), cfg.ai.codex, |c| c.ai.codex ^= true);
            for (i, s) in cfg.ai.sources.iter().enumerate() {
                let name = if s.starts_with("https://") { short_url(s) } else { smooth_platform::util::file_stem(s) };
                let sub = match st.found.own.get(i) {
                    Some(0) => tr("No limits in there").to_string(),
                    Some(n) => plural(*n as u64, "account with limits", "accounts with limits", ["konto z limitami", "konta z limitami", "kont z limitami"]),
                    None => String::new(),
                };
                let gone = s.clone();
                l.button(&name, &sub, tr("Remove"), Act::Set(Rc::new(move |c| c.ai.sources.retain(|x| *x != gone))));
            }
            l.field(tr("Something else"), tr("A JSON file or an https:// address"), Field::Limits, "C:\\…\\limits.json");
            l.button(tr("Example of such a file"), tr("Any program or script can write one"), tr("Copy"), Act::Copy(EXAMPLE.into()));
            if !st.accounts.is_empty() {
                l.section(tr("Accounts"));
                for (p, seat) in st.accounts.iter().zip(seats(&cfg.ai, &st.accounts)) {
                    let used = p.main(cfg.ai.number, utc(st)).map_or(String::new(), |w| limit(&cfg.ai, w.used));
                    let sub = if p.maker == p.name { used } else { format!("{}, {used}", p.maker) };
                    let to = |s: Seat| -> Change {
                        let id = p.id.clone();
                        Rc::new(move |c: &mut Config| {
                            c.ai.accounts.insert(id.clone(), s);
                        })
                    };
                    l.pick(&p.name, &sub, &[(tr("On the bar"), Seat::Bar), (tr("In the panel"), Seat::Panel), (tr("Hidden"), Seat::Hidden)].map(|(n, s)| (n, seat == s, to(s))));
                }
            }
            l.section(tr("On the bar"));
            l.pick(
                tr("How much to show"),
                tr("A click always shows everything"),
                picks!(cfg.ai.detail, ai.detail; tr("Only rings") => Detail::Rings, tr("Numbers") => Detail::Numbers, tr("Names too") => Detail::Names),
            );
            l.pick(tr("Numbers and rings show"), "", picks!(cfg.ai.count, ai.count; tr("What is left") => Count::Left, tr("What is used") => Count::Used));
            l.pick(tr("Which limit"), "", picks!(cfg.ai.number, ai.number; tr("The most used") => Number::Fullest, tr("Session") => Number::Session, tr("Week") => Number::Week));
            let on = cfg.bar.order.contains(&Island::Ai);
            l.switch(tr("Show this island"), "", on, Act::Set(Rc::new(move |c| if on { c.bar.order.retain(|x| *x != Island::Ai) } else { c.bar.order.push(Island::Ai) })));
            l.section(tr("Notifications"));
            l.toggle(tr("Tell me about my limits"), tr("When one is nearly used up, and when it is back"), cfg.ai.warn, |c| c.ai.warn ^= true);
            l.section(who::wake());
            l.toggle(&st.named(tr("Let Claude help with what this laptop does not understand")), "", cfg.ai.brain, |c| c.ai.brain ^= true);
            // As a note, because every word of it has to be read before this is switched on.
            l.note(&st.named(tr(CLAUDE_GETS)));
            if cfg.ai.maker == Maker::Gemini {
                let name = tr("Answer anyone who says “{}”").replace("{}", who::wake());
                l.toggle(&name, "", cfg.ai.anyone, |c| c.ai.anyone ^= true);
                l.note(&if smooth_platform::voice::knows_him() { tr(VOICE_LEARNED).to_string() } else { tr(ANYONE_GETS).replace("{}", who::wake()) });
            }
            l.toggle(tr("Let it work on longer jobs"), "", cfg.ai.work, |c| c.ai.work ^= true);
            l.note(tr("It can read the files in the folder you choose. It cannot change, send or delete anything."));
            l.field(tr("Folder it may read"), "", Field::WorkFolder, tr("No folder chosen yet"));
            l.field(tr("Folder with your past chats"), "", Field::ChatsFolder, tr("No folder chosen yet"));
            if HANDS {
                let name = st.named(tr("Let Claude work inside programs"));
                // Where nobody has shown that Gemini is held there is no switch, only the reason. One that is on can be switched off.
                if st.held || cfg.ai.pilot {
                    l.toggle(&name, "", cfg.ai.pilot, |c| c.ai.pilot ^= true);
                } else {
                    l.row(&name, tr("Not possible yet"), 0.0);
                }
                if !st.held {
                    l.note(tr(crate::pilot::unchecked(cfg.ai.maker)));
                }
                l.note(&st.named(tr(PILOT_DOES)));
                if cfg.ai.pilot && cfg.ai.maker != Maker::Gemini {
                    l.pick(tr("Model for it"), "", picks!(cfg.ai.pilot_model, ai.pilot_model; "Haiku" => "haiku".to_string(), "Sonnet" => "sonnet".to_string(), "Opus" => "opus".to_string()));
                }
            }
            memory(l);
            l.toggle(tr("Note what did not work"), tr("One line each, in a file on this laptop"), cfg.ai.missed, |c| c.ai.missed ^= true);
            missed(l);
        }
        Page::Feeds => {
            l.section(tr("Weather"));
            match &cfg.weather.town {
                Some(t) => l.button(&t.name, &t.region, tr("Remove"), Act::Set(Rc::new(|c| c.weather.town = None))),
                None => {
                    l.field(tr("Town"), tr("Weather comes from Open-Meteo once you choose one"), Field::Town, tr("Search for a town"));
                    for t in st.towns.iter().take(6) {
                        l.button(&t.name, &t.region, tr("Choose"), Act::Town(t.clone()));
                    }
                }
            }
            l.pick(tr("Units"), "", picks!(cfg.weather.units, weather.units; "°C" => Units::Celsius, "°F" => Units::Fahrenheit));
            l.section(tr("Calendars"));
            for (i, u) in cfg.feeds.calendars.iter().enumerate() {
                l.button(
                    &short_url(u),
                    tr("Refreshes every half hour"),
                    tr("Remove"),
                    Act::Set(Rc::new(move |c| {
                        if i < c.feeds.calendars.len() {
                            c.feeds.calendars.remove(i);
                        }
                    })),
                );
            }
            l.field(tr("Add a calendar"), tr("Private .ics address from Google, Outlook or Apple"), Field::Calendar, "https://…");
            l.section(tr("Accounts"));
            l.field("GitHub", tr("Shows public contributions of this user"), Field::Github, tr("User name"));
        }
        Page::Privacy => {
            l.section(tr("What stays here"));
            l.note(tr("Smooth has no account of its own and does not track you. Notes, to-dos and screen time live in one folder on this PC; what can leave it is under “What goes online”. Copied texts and login codes stay in memory; copied pictures are files in that folder. What is not pinned is deleted when Smooth is closed or Windows shuts down; after a crash or a forced end, at the next start. A picture you draw on or change in another program is pinned by itself."));
            l.toggle(tr("Remember what I copy"), tr("Until Smooth ends. A password marked as private by its program is skipped"), cfg.feeds.clipboard, |c| c.feeds.clipboard ^= true);
            l.section(tr("What goes online"));
            l.note(tr("A song you ask for on YouTube is looked up at youtube.com. Web searches and links open in your browser."));
            l.note(tr("Only if you set them up: weather and the town search (Open-Meteo), calendars at the addresses you add, public contributions from GitHub, limits from an https address."));
            if cfg.ai.brain {
                l.note(&st.named(tr(CLAUDE_GETS)));
                if cfg.ai.maker == Maker::Gemini {
                    l.note(tr("Gemini is a service of Google, so what goes to it goes to Google."));
                    if !smooth_platform::voice::knows_him() {
                        l.note(&if cfg.ai.anyone { tr(ANYONE_GETS) } else { tr(ENTER_FIRST) }.replace("{}", who::wake()));
                    }
                }
                if cfg.ai.work {
                    l.note(tr("A longer job also sends what it reads in the folders you chose."));
                }
                if cfg.ai.pilot {
                    l.note(&st.named(tr(PILOT_GETS)));
                }
                if cfg.home.pulse {
                    l.note(&st.named(tr(PLAN_GETS)));
                }
            }
            if cfg.search.whatsapp {
                l.note(tr("A WhatsApp message goes to WhatsApp Web in your browser once you have pressed Enter, and to nobody else."));
            }
            if cfg.speech.on && cfg.speech.natural {
                l.note(tr(VOICE_GETS));
            }
            l.button(tr("Your data"), "", tr("Open folder"), Act::Url(smooth_platform::util::data_dir().to_string_lossy().into_owned()));
        }
        Page::About => {
            l.section(smooth_core::APP);
            let title = format!("{} {}", tr("Version"), Version::own());
            l.row(&title, tr("This is your own build. It never replaces itself."), 0.0);
            l.note(tr("Free software under the GPL 3.0 licence. An independent project, not connected with Microsoft."));
            l.button(tr("Quit"), tr("The Windows taskbar comes back at once"), tr("Quit"), Act::Quit);
        }
    }
}

/// Limits from anywhere, in the format of `usage::own`.
const EXAMPLE: &str = r#"{"name": "Budget", "windows": [{"label": "Tokens", "used": 40, "of": 200, "resets_at": "2027-02-01", "minutes": 43200}]}"#;

/// What goes out once Claude helps.
pub(crate) const CLAUDE_GETS: &str = "Your sentence, the last few before it, the time, the names of some programs and what you told it to remember are sent to Claude, under your own account. A question about the weather or the sun also takes your town along, and a job that did not work what failed.";

/// What `ai.anyone` does, and when it does not: only where Gemini helps.
const ANYONE_GETS: &str = "A question or a request heard after “{}” that the bar cannot do itself goes to Gemini at once, whoever said it, and with “Answer out loud” on the answer is spoken. What the answer wants to do still waits for Enter. It sometimes wakes by mistake, so words said in the room can go to Google too.";
const ENTER_FIRST: &str = "A sentence heard after “{}” waits for Enter or a click before it goes. One you say after clicking Ask goes by itself.";
const VOICE_LEARNED: &str = "A voice was learned here, so this does nothing: only that voice goes out without Enter.";
/// What `ai.pilot` does and what goes out for it.
const PILOT_DOES: &str = "It can click, write and choose in the program or the page you name, and open one. For as long as it works, the text that stands in that window goes to Claude; no picture ever does. Anybody in the room can ask for it. So it begins only after Enter or a click, and before that nothing of the window goes out. Every single step is then shown first, with what it does and where, and waits for Enter or a click too. A spoken yes does not count. It never buys, never signs in, never changes security, and never reads or types passwords. Esc or “stop” ends it at once.";
const PILOT_GETS: &str = "While it works inside a program, the text in that window goes to Claude too, and no picture. Passwords, codes and card numbers are left out as far as they can be recognised.";
/// What goes out about the planner.
const PLAN_GETS: &str = "With a question about your planner, or a change of it, what stands in the plan for the next days and your exams go to Claude too.";
/// What `search.whatsapp` does.
const WHATSAPP_DOES: &str = "Anybody in the room can ask for a message. So the name and all of the text are shown first, and nothing is sent before you press Enter or click. A spoken yes does not count. It works in WhatsApp Web in English, in the browser above, or in the one Windows opens pages with. That has to be Chrome, Edge, Brave, Vivaldi, Opera or Chromium; in Firefox it cannot do it. The name has to be exactly as in WhatsApp. No chat is read, nothing is kept, and nothing of it goes to Gemini. If answers are spoken with the natural voice, the name and the message go to that voice service";

/// What goes out with the natural voice.
const VOICE_GETS: &str = "The sentence it speaks goes to the speech service of Microsoft. With a voice of Windows nothing leaves this laptop";

/// What it was told to remember: a file to look into, and to throw away.
fn memory(l: &mut List) {
    let there = crate::app::file(smooth_core::brain::MEMORY).exists();
    let (open, clear) = (tr("Open"), tr("Clear everything"));
    let wide = |s: &str| l.ui.p.measure(s, 13.0, 600) + 32.0;
    let (w, x) = (wide(open), if there { wide(clear) } else { 0.0 });
    let title = tr("What it remembers");
    let Some(q) = l.row(title, tr("Only what you told it to remember, in a file on this laptop"), w + x + 8.0) else { return };
    l.ui.button(rect(q.right() - w, q.cy() - 16.0, w, 32.0), None, open, Kind::Normal, Act::Memory(true)).detail = title.into();
    if there {
        l.ui.button(rect(q.right() - w - 8.0 - x, q.cy() - 16.0, x, 32.0), None, clear, Kind::Quiet, Act::Memory(false)).detail = title.into();
    }
}

/// What did not work: a file to look into, and to throw away.
fn missed(l: &mut List) {
    let there = crate::app::file(smooth_core::missed::FILE).exists();
    let (open, clear) = (tr("Open"), tr("Clear everything"));
    let wide = |s: &str| l.ui.p.measure(s, 13.0, 600) + 32.0;
    let (w, x) = (wide(open), if there { wide(clear) } else { 0.0 });
    let title = tr("What did not work");
    let Some(q) = l.row(title, tr("It is not sent anywhere"), w + x + 8.0) else { return };
    l.ui.button(rect(q.right() - w, q.cy() - 16.0, w, 32.0), None, open, Kind::Normal, Act::Missed(true)).detail = title.into();
    if there {
        l.ui.button(rect(q.right() - w - 8.0 - x, q.cy() - 16.0, x, 32.0), None, clear, Kind::Quiet, Act::Missed(false)).detail = title.into();
    }
}

fn accent(l: &mut List) {
    let st = l.ui.st;
    let cur = st.cfg.look.accent.clone();
    let Some(q) = l.row(tr("Accent"), tr("Automatic follows the wallpaper"), 290.0) else { return };
    let c = l.ui.c;
    let choices = ["", "#7aa2f7", "#f472b6", "#fb7185", "#fb923c", "#facc15", "#4ade80", "#2dd4bf"];
    let mut x = q.right();
    for hex in choices.iter().rev() {
        let r = rect(x - 28.0, q.cy() - 13.0, 26.0, 26.0);
        x -= 31.0;
        let col = smooth_core::color::Color::parse(hex).unwrap_or(st.accent);
        l.ui.p.circle(r.cx(), r.cy(), 10.0, col);
        if hex.is_empty() {
            l.ui.center("A", r, 11.0, 600, smooth_core::color::rgb(0x101014));
        }
        if *hex == cur {
            l.ui.p.ring(r.cx(), r.cy(), 12.6, 1.8, 1.0, c.text, c.text);
        }
        let v = hex.to_string();
        let name = if hex.is_empty() { tr("Automatic") } else { hex };
        l.ui.spot(r, name, 13.0, Act::Set(Rc::new(move |c| c.look.accent = v.clone()))).role = Role::Radio(*hex == cur);
    }
}

fn short_url(u: &str) -> String {
    let host = u.split("//").nth(1).unwrap_or(u).split('/').next().unwrap_or(u);
    format!("{host}/…")
}
