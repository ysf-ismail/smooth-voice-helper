//! The program: one thread that waits, hears what happened, changes the state and repaints
//! what the change touched. Between events it sleeps.
use crate::icons::FACE;
use crate::jobs::{self, Link, Loader, Msg};
use crate::overlay::{in_the_middle, Overlay, Panel, Scene, Shown, Side, Slot};
use crate::state::*;
use crate::surface::{Place, Poke, LEAP};
use crate::update::Answer;
use crate::views::topic;
use crate::win::{self, Call, Ev};
use smooth_compose::{Bitmap, Gfx};
use smooth_core::agents::{Agent, Phase};
use smooth_core::claude::{self, Chat};
use smooth_core::color::{Color, Palette};
use smooth_core::config::{Agents, Behind, Config, Edge, Glass, Hide, Island, Lang, MotionSpeed, MotionStyle, Seat, Theme};
use smooth_core::edit::TextBox;
use smooth_core::i18n::tr;
use smooth_core::line::Kind;
use smooth_core::release::{Memory, News, Version};
use smooth_core::stash::{Stash, StashKind};
use smooth_core::store::{self, KeptTimer};
use smooth_core::tray_menu::{self, Foreground, MenuFocus};
use smooth_core::usage::{self, Turn};
use smooth_core::{rect, Rect};
use smooth_motion::{Motion, Speed, Style};
use smooth_platform as os;
use smooth_platform::{audio, horizon, keys, media, net, notify, power, taskbar, tray, util, wins};
use std::collections::HashMap;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::atomic::Ordering::Relaxed;
use std::sync::mpsc::{Receiver, Sender};
use std::time::{Duration, Instant};
use windows::core::Result;
use windows::Win32::System::WinRT::*;
use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_MENU};
use windows::Win32::UI::WindowsAndMessaging::*;

/// How long a light under a program waits for its window.
const LIGHT: Duration = Duration::from_secs(8);

/// Things that happen at a time.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tick {
    Minute,
    Second,
    /// Whether the program is there that was opened to work in it.
    Pilot,
    Stats,
    /// Something the pill shows has run out.
    Pill,
    Windows,
    /// Is anything covering a screen?
    Look,
    /// Which colours has the window that stands on the bar?
    Horizon,
    Cover,
    Tip,
    /// The pointer left a preview.
    Unhover,
    /// Nothing has come of what was started.
    Passing,
    /// Put what was chosen where the user was writing.
    Paste,
    /// The picture of a screenshot reaches the pill.
    Land,
    /// The small island has had its title or its greeting long enough.
    Turn,
    /// What is being dragged hangs straight again.
    Level,
    Reveal,
    /// The pointer has rested on the line that the pill at the top has shrunk to.
    Peek,
    /// Is the pointer still on the pill that has grown under it?
    Swell,
    /// Something that is being dragged has rested on an app.
    Spring,
    /// Is the window on the pointer still wanted there?
    Haul,
    /// The time of a reminder has come.
    Alarm,
    /// It has rung for long enough.
    Ring,
    /// Is the picture of the screen ready?
    Shoot,
    /// Icons of what is being started hop again.
    Hop,
    /// Whatever has not shown a window by now does not have to be waited for.
    Started,
    /// Fetch a few more pictures of apps before anybody asks for them.
    Early,
    /// Which language does the keyboard write now?
    Keyboard,
    /// Do the cards on the desktop still lie on it? Asked twice more after another window came to the front.
    Desk,
    DeskLate,
    /// Has nobody touched anything for long enough? And the seconds of the away screen.
    Away,
    AwaySecond,
    /// The microphone was let go a while ago. `watch_call` looks at it after every round.
    CallGone,
    Switcher,
    Apps,
    Files,
    /// What was asked for by voice opens now.
    Ask,
    /// The microphone was closed a while ago.
    Mic,
    /// The last word was said a moment ago.
    Mouth,
    /// Whether what was just done really happened.
    Seen,
    Towns,
    Rescan,
    Weather,
    Calendars,
    Github,
    Limits,
    Agents,
    /// The chats of Claude, while they are on show.
    Claude,
    /// Is there still a guard?
    Guard,
    /// Is there a new version?
    Update,
    /// What an update has left behind can go.
    Clean,
    Save,
    Restyle,
    Display,
    Trim,
    /// The second click of a double click on a tray icon did not come.
    TrayClick,
    /// Give a tray app time to take focus or finish exiting.
    TrayMenu,
    /// The talk is over, and the orb goes.
    Orb,
    /// A card has been there long enough.
    Card,
    /// The next photo.
    Slide,
    /// What has faded away can be destroyed.
    Gone,
    /// The tick of a download has stood long enough.
    Downloaded,
}

struct TrayMenu {
    window: isize,
    pid: u32,
    input: isize,
    focus: MenuFocus,
}

/// After this many failures the taskbar comes back while we keep trying.
const GIVE_BACK: u32 = 3;
/// How long a login code is offered.
const CODE: Duration = Duration::from_secs(45);
/// How often to look for a new version, in milliseconds.
const LOOK: u64 = 6 * 60 * 60_000;

/// What must be written to disk.
#[derive(Default)]
pub struct Unsaved {
    pub config: bool,
    pub todos: bool,
    pub reminders: bool,
    pub own: bool,
    pub stash: bool,
    pub screen: bool,
}

/// Something is being started. Until its window comes, the keyboard stays where it was, and that may be
/// with us. Windows lets the new window have it only sometimes: not after the next key, and that is
/// already the release of Enter; and not if a program hands the work to a copy that is running, as browsers do.
struct Passing {
    /// Who had the keyboard at the start, and who gets it back if nothing comes.
    holder: isize,
    before: isize,
    /// The windows that were open then.
    known: Vec<isize>,
}

pub struct Services {
    pub audio: Sender<audio::Cmd>,
    pub media: Sender<media::Cmd>,
    pub net: Sender<net::Cmd>,
    pub notes: Sender<notify::Cmd>,
    pub light: Sender<power::Cmd>,
    pub horizon: Sender<horizon::Ask>,
    pub stats: Sender<Option<bool>>,
    pub clips: Sender<()>,
    pub loader: Loader,
}

/// How it was started.
#[derive(Clone, Copy, Default)]
pub struct Run {
    /// Beside the Windows taskbar: no keys taken, nothing hidden.
    pub trial: bool,
    /// Never take the keyboard; for automatic checks.
    pub hands_off: bool,
    /// Only on these screens: the first is bit 0. None of them means whatever the settings say.
    pub screens: u32,
    /// So many pixels to the left of where the screens are, for looking at it while somebody uses them. Only with `hands_off`.
    pub aside: i32,
}

pub struct App {
    pub gfx: Rc<Gfx>,
    pub st: State,
    pub motion: Motion,
    pub run: Run,
    pub link: Link,
    rx: Receiver<Msg>,
    host: isize,
    pub to: Services,
    pub screens: Vec<Overlay>,
    pub shown: Shown,
    pub dirty: u32,
    timers: Vec<(Tick, Instant)>,
    pub unsaved: Unsaved,
    lister: wins::Lister,
    walls: HashMap<isize, Rc<Bitmap>>,
    /// The wallpaper for the round corners of windows, by screen.
    corners: HashMap<isize, [Rc<Bitmap>; 4]>,
    /// How full each limit was at the last look: account, limit, length.
    used_up: HashMap<(String, String, i64), f32>,
    /// When T3 Code last wrote something.
    agents_at: Option<(u64, std::time::SystemTime)>,
    /// The chats of Claude as they were read, those that are not shown included. `None` before the first look.
    chats: Option<Vec<Chat>>,
    // The pointer and the keyboard.
    pub hover: Option<(isize, Slot, Option<Place>)>,
    /// Where it is, on which input window.
    pub pointer: Option<(isize, f32, f32)>,
    /// Where the last event had it, on the desktop.
    pub last: (i32, i32),
    /// Cursor position when the switcher opened; hover selection waits until it moves.
    pub switch_cursor: Option<(i32, i32)>,
    /// The wheel over the sound and over a program.
    pub loud: smooth_core::wheel::Loud,
    pub leaf: smooth_core::wheel::Leaf,
    pub grab: crate::input::Grab,
    pub focus_tray: bool,
    pub focus: Option<(isize, Slot, Place)>,
    /// What the place with the focus is called.
    pub focus_name: String,
    /// The panel was opened by pointing, so it leaves with the pointer and never takes the keyboard.
    pub soft: bool,
    /// Whose keyboard it was before a panel took it.
    pub before: isize,
    active: bool,
    tray_menu: Option<TrayMenu>,
    passing: Option<Passing>,
    // The world outside.
    /// The screen where the pointer has called the pill at the top back, and those where a window lies under it.
    pub peek: Option<isize>,
    /// Since when the pointer has been off the pill that has grown under it.
    left: Option<Instant>,
    /// The app in the bar that something is being dragged over.
    pub aimed: Option<String>,
    pub crowned: Vec<isize>,
    /// Which light his wallpaper was put in last. The inner one is empty when that is switched off.
    light: Option<Option<smooth_core::evening::Light>>,
    /// Screens covered by something that is full screen, and those where a window reaches the bar.
    pub covered: Vec<isize>,
    reached: Vec<isize>,
    /// How long to wait before the next looks at the window that stands on the bar, the next one last.
    looks: Vec<u64>,
    /// The screen where the pointer called the bar back.
    pub revealed: Option<isize>,
    pub game: bool,
    /// A game covers a screen, whether the bar steps aside for that or not.
    pub playing: bool,
    pub visible: bool,
    /// The session is locked. `visible` does not say that: the screen may be on.
    pub locked: bool,
    listening: bool,
    pub ears: crate::hear::Ears,
    pub downloading: crate::downloads::Downloading,
    /// While a program is on a call.
    pub mic: Option<smooth_platform::mic::Mic>,
    /// Since when no other program has the microphone.
    pub call_gone: Option<Instant>,
    pub bell: crate::remind::Bell,
    pub missed: crate::remind::Missed,
    /// What was asked of Claude, and what came before it.
    pub mind: crate::acts::claude::Mind,
    pub reads: crate::planner::Reads,
    pub sends: crate::whatsapp::Sends,
    pub mouth: crate::aloud::Mouth,
    /// The orb, the cards and the photos; see `looks`.
    pub bigger: crate::looks::Looks,
    /// The brightness was asked for in words: the number of the last such order. It is answered when so many are carried out.
    pub bright: Option<u32>,
    /// Radios that were switched on and have not answered: which, the number of the order, and whether it was in words.
    pub radios: Vec<(smooth_core::deed::Radio, u32, bool)>,
    pub powers: u32,
    /// Pictures of the screen that are being taken. The file, or why there is none.
    pub shooting: Vec<Receiver<std::result::Result<String, String>>>,
    used: (String, i64),
    /// The last notification shown, and when.
    said: (String, Instant),
    /// What the pill has to say.
    pub row: crate::row::Row,
    /// What was said about the battery since the plug is out: down to which mark, and the number of that message.
    low: Option<(u8, u64)>,
    /// The list of windows was there at the last look, but nobody held Alt.
    alt_up: bool,
    /// How many times in a row the screens could not be set up.
    failed: u32,
    /// The taskbar and the keys are still with Windows, only because there is no guard yet.
    unguarded: bool,
    /// How many looks ago there was a guard.
    no_guard: u32,
    pub tray_click: Option<(usize, Instant)>,
    /// Apps being started, how many windows each had before, and how many hops are left.
    starting: Vec<(String, usize, u32)>,
    pub switch_all: Vec<isize>,
    /// The windows as he was in them, the latest first, and the last switch of Alt+Tab: from, to, when.
    pub recent_windows: Vec<isize>,
    pub switched: Option<(isize, isize, Instant)>,
    // What was copied; see `clips`.
    pub pasting: Option<crate::clips::Pasting>,
    pub flight: Option<crate::clips::Flight>,
    pub shots: smooth_core::stash::ShotOffers,
    /// The last version of a screenshot that is being drawn on.
    pub sketch: Option<u64>,
    /// What is being dragged into another program.
    pub taking: Option<crate::clips::Taking>,
    /// Bring what is selected into view after the next painting.
    pub reveal: bool,
    apps_at: Option<Instant>,
    /// How long to wait before each further look at them, the next one last.
    apps_again: Vec<u64>,
    /// About updates, from one run to the next.
    memory: Memory,
    /// The pins the order of the apps was made for.
    pins_were: Vec<String>,
    quit: bool,
}

pub fn file(name: &str) -> PathBuf {
    util::data_dir().join(name)
}

impl App {
    pub fn new(run: Run) -> Result<App> {
        let _ = std::fs::create_dir_all(util::data_dir());
        let cfg = Config::load(&file("config.toml"));
        smooth_core::who::set(cfg.ai.maker);
        let look = util::system_look();
        win::register()?;
        let host = win::host()?;
        let (link, rx) = Link::new(host);
        let gfx = Gfx::new()?;
        gfx.shared.set_family(&cfg.look.font);
        let mut st = State::new(cfg, look);
        st.user = util::user_name();
        st.todos = store::load(&file("todos.json"));
        st.own = store::load(&file("events.json"));
        // What an earlier start could not read goes now; what this one cannot read stays until the next.
        // Without a list, the one that was made from the pictures was never saved. Then it is made again.
        if file("stash.json").exists() {
            let _ = std::fs::remove_file(file("stash.bad"));
        }
        let all = store::load::<Stash>(&file("stash.json"));
        st.stash = all.kept();
        let lost = file("stash.bad").exists();
        if lost {
            crate::clips::recover(&mut st.stash);
        }
        // An earlier version wrote everything down. What was not pinned goes at once.
        let unsaved = (lost || st.stash.items.len() != all.items.len()) && store::save(&file("stash.json"), &st.stash).is_err();
        crate::clips::sweep(&st.stash);
        st.screen = store::load(&file("screen.json"));
        st.battery = power::battery();
        st.claude_ready = crate::install::claude_ready();
        st.autostart = crate::install::autostart();
        let to = Services {
            audio: audio::start(link.post(Msg::Sound)),
            media: media::start(link.post(Msg::Track)),
            net: net::start(link.post(Msg::Net)),
            notes: notify::start(link.post(Msg::Notes)),
            light: power::brightness(link.post(Msg::Screens)),
            horizon: horizon::watch(link.post(Msg::Horizon)),
            stats: jobs::stats(&link),
            clips: jobs::clips(&link),
            loader: Loader::new(&link),
        };
        let mut a = App {
            gfx,
            st,
            motion: Motion::default(),
            run,
            link,
            rx,
            host,
            to,
            screens: vec![],
            shown: Shown::default(),
            dirty: topic::ALL,
            timers: vec![],
            unsaved: Unsaved { stash: unsaved, ..Default::default() },
            lister: wins::Lister::default(),
            walls: HashMap::new(),
            corners: HashMap::new(),
            used_up: HashMap::new(),
            agents_at: None,
            chats: None,
            hover: None,
            pointer: None,
            last: (0, 0),
            switch_cursor: None,
            loud: Default::default(),
            leaf: Default::default(),
            grab: crate::input::Grab::None,
            focus_tray: false,
            focus: None,
            focus_name: String::new(),
            soft: false,
            before: 0,
            passing: None,
            active: false,
            tray_menu: None,
            peek: None,
            left: None,
            aimed: None,
            crowned: vec![],
            light: None,
            covered: vec![],
            reached: vec![],
            looks: vec![],
            revealed: None,
            game: false,
            playing: false,
            visible: true,
            locked: win::locked().unwrap_or(false),
            listening: false,
            ears: Default::default(),
            downloading: Default::default(),
            mic: None,
            call_gone: None,
            bell: Default::default(),
            missed: Default::default(),
            mind: Default::default(),
            reads: Default::default(),
            sends: Default::default(),
            mouth: Default::default(),
            bigger: Default::default(),
            bright: None,
            radios: vec![],
            powers: 0,
            shooting: vec![],
            used: (String::new(), util::now()),
            said: (String::new(), Instant::now()),
            row: Default::default(),
            low: None,
            failed: 0,
            unguarded: false,
            no_guard: 0,
            alt_up: false,
            tray_click: None,
            starting: vec![],
            switch_all: vec![],
            recent_windows: vec![],
            switched: None,
            pasting: None,
            flight: None,
            shots: Default::default(),
            sketch: None,
            taking: None,
            reveal: false,
            apps_at: None,
            apps_again: vec![],
            memory: store::load(&crate::update::memory_file()),
            pins_were: vec![],
            quit: false,
        };
        if a.unsaved.stash {
            a.after(Tick::Save, 30_000);
        }
        a.tidy();
        a.look();
        a.windows();
        a.build()?;
        a.take_over();
        // Everything else arrives while the bar is already there.
        wins::watch(a.link.post(Msg::Windows));
        os::privacy::watch(a.link.post(Msg::InUse));
        os::apps::watch(a.link.post(|()| Msg::AppsChanged));
        a.refresh_apps();
        if a.st.cfg.search.recent {
            // Start should have its size from the first time on.
            jobs::recent(&a.link);
        }
        a.wallpaper();
        a.power();
        let now = Instant::now();
        for t in [Tick::Minute, Tick::Weather, Tick::Calendars, Tick::Github, Tick::Limits, Tick::Agents, Tick::Claude, Tick::Look] {
            a.at(t, now);
        }
        a.arrived();
        a.first_reminders();
        if !a.st.cfg.general.welcomed && !run.hands_off {
            a.open(What::Welcome(0), None, None);
        }
        Ok(a)
    }

    // Time.

    /// Do this at `when`; an earlier appointment is kept.
    pub fn at(&mut self, t: Tick, when: Instant) {
        match self.timers.iter_mut().find(|x| x.0 == t) {
            Some(x) => x.1 = x.1.min(when),
            None => self.timers.push((t, when)),
        }
    }
    pub fn after(&mut self, t: Tick, ms: u64) {
        self.at(t, Instant::now() + Duration::from_millis(ms));
    }
    /// Do this `ms` from now, however often it was asked for before.
    pub fn later(&mut self, t: Tick, ms: u64) {
        self.cancel(t);
        self.after(t, ms);
    }
    pub fn cancel(&mut self, t: Tick) {
        self.timers.retain(|x| x.0 != t);
    }
    pub fn waiting(&self, t: Tick) -> bool {
        self.timers.iter().any(|x| x.0 == t)
    }

    pub fn main_loop(&mut self) {
        while !self.quit {
            let next = self.settle();
            // The compositor sends what was changed from inside `GetMessageW`. Waiting in any
            // other way, however similar, leaves its changes lying around until something else happens.
            unsafe {
                let mut m = MSG::default();
                let due = next.is_some_and(|t| t <= Instant::now());
                if !due {
                    let ms = next.map_or(60_000, |t| t.saturating_duration_since(Instant::now()).as_millis().min(60_000) as u32 + 1);
                    SetTimer(Some(util::hwnd(self.host)), 1, ms, None);
                    if !GetMessageW(&mut m, None, 0, 0).as_bool() {
                        self.quit = true;
                    }
                    // Without this the key that wakes us up types nothing.
                    let _ = TranslateMessage(&m);
                    DispatchMessageW(&m);
                }
                while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() {
                    if m.message == WM_QUIT {
                        self.quit = true;
                    }
                    let _ = TranslateMessage(&m);
                    DispatchMessageW(&m);
                }
            }
            while let Some(e) = win::next() {
                self.event(e);
            }
            self.link.awake();
            while let Ok(m) = self.rx.try_recv() {
                self.message(m);
            }
            let now = Instant::now();
            let due: Vec<Tick> = self.timers.iter().filter(|t| t.1 <= now).map(|t| t.0).collect();
            for t in due {
                self.cancel(t);
                self.tick(t);
            }
        }
        self.leave();
    }

    /// Repaint what changed and find out when something happens next.
    fn settle(&mut self) -> Option<Instant> {
        if self.st.downloads.is_empty() {
            self.st.put_away.clear();
        }
        self.turns();
        self.watch_downloads();
        self.watch_call();
        if self.dirty != 0 {
            self.aside();
            let dirty = std::mem::take(&mut self.dirty);
            let since = Instant::now();
            self.refresh(dirty);
            if self.run.hands_off && since.elapsed().as_millis() > 3 {
                // For checks: how long the hand had to wait.
                eprintln!("painted {:.1} ms, topics {dirty:x}", since.elapsed().as_secs_f32() * 1000.0);
            }
        }
        self.looks_sync();
        let now = Instant::now();
        let mut next = None::<Instant>;
        for s in &mut self.screens {
            if let Some(t) = s.tick(now) {
                next = Some(next.map_or(t, |n| n.min(t)));
            }
        }
        self.timers.iter().map(|t| t.1).chain(next).min()
    }

    fn refresh(&mut self, dirty: u32) {
        let mut failed = false;
        for s in &mut self.screens {
            failed |= s.refresh(&self.st, self.motion, &self.shown, dirty).is_err();
        }
        // The graphics device can be taken away at any time: a driver update, a crash, sleep.
        if failed && self.gfx.recover() {
            self.restyle();
            for s in &mut self.screens {
                let _ = s.refresh(&self.st, self.motion, &self.shown, topic::ALL);
            }
        }
        let wanted: Vec<String> = self.st.wanted.borrow_mut().drain().collect();
        self.take_off();
        if std::mem::take(&mut self.reveal) {
            if let Some((n, slot)) = self.front() {
                let _ = self.screens[n].with(&self.st, self.motion, slot, |cx, s| {
                    let what = s.what.clone();
                    s.page.reveal(cx, &what)
                });
            }
        }
        if !wanted.is_empty() {
            self.thin_out();
        }
        for k in wanted {
            // Remember that it is on its way, or it would be asked for with every repaint.
            if self.st.icons.borrow_mut().insert(k.clone(), None).is_none() {
                self.to.loader.load(k);
            }
        }
        self.check_focus();
        self.message_painted();
        self.demand();
        self.reminder_painted();
        self.answer_painted();
        crate::uia::publish(self);
    }

    /// Start and stop whatever costs something, depending on what is on show.
    fn demand(&mut self) {
        let bar = self.visible && !self.game && self.screens.iter().any(|s| s.side == Side::Here);
        let widget = match self.shown.panel.as_ref().map(|p| &p.what) {
            Some(What::Widget(i)) => Some(*i),
            _ => None,
        };
        let measured = |i: &Island| matches!(i, Island::Memory | Island::Cpu | Island::Disk | Island::Network);
        let stats = widget.is_some_and(|i| measured(&i)) || bar && self.st.cfg.bar.order.iter().any(measured);
        if stats && !self.waiting(Tick::Stats) {
            // Real numbers as soon as possible: the processor's load needs two looks.
            self.after(
                Tick::Stats,
                if self.st.cpu.len() < 2 {
                    250
                } else if widget.is_some() {
                    1000
                } else {
                    2000
                },
            );
        } else if !stats {
            self.cancel(Tick::Stats);
        }
        let chats = self.visible && widget == Some(Island::Claude) || bar && self.st.cfg.bar.order.contains(&Island::Claude);
        if chats {
            // Unless it is due already.
            self.after(Tick::Claude, 2000);
        } else {
            self.cancel(Tick::Claude);
        }
        // The second hand: a running timer, or a song that is being looked at.
        let card = self.st.cfg.bar.island && self.st.swollen.is_some();
        let home = card || self.shown.panel.as_ref().is_some_and(|p| p.what == What::Home);
        let playing = self.st.track.as_ref().is_some_and(|t| t.playing);
        let running = self.st.timer.as_ref().filter(|t| t.paused.is_none()).map(|t| t.left());
        if let Some(left) = running {
            let ms = left.subsec_millis() as u64 + 2;
            self.after(Tick::Second, if ms > 990 || left.is_zero() { 1 } else { ms });
        } else if home && playing || bar && self.st.flight.is_some() || bar && self.st.pill() == Pill::Work && self.st.job().is_some_and(|j| j.answer.is_none() && !j.step.is_empty()) {
            self.after(Tick::Second, 1000);
        }
        self.runs_out();
        // The microphone is never open where nobody can see it. While it is, the bars belong to the voice.
        if !self.visible || self.locked || self.game || self.panel() != Some(&What::Ask) {
            self.hush();
        }
        self.wait_for_word();
        let dance = self.ears.turn.is_none() && self.visible && !self.game && playing && !self.motion.reduced && self.screens.iter().any(|s| s.has_wave());
        if dance != self.listening {
            self.listening = dance;
            if dance {
                audio::listen(self.link.post(Msg::Levels));
            } else {
                audio::stop_listening();
                for s in &self.screens {
                    s.levels(&[0.0; 5], Duration::from_millis(250));
                }
            }
        }
    }

    /// When does what the pill shows run out? A message that nobody can see does not.
    pub fn runs_out(&mut self) {
        let now = Instant::now();
        let ends = [self.st.volume_until, self.st.mic_until, self.row.line.until(), self.st.code.as_ref().map(|c| c.until), self.st.shot.map(|s| s.until)];
        if let Some(t) = ends.into_iter().flatten().filter(|t| *t > now).min() {
            self.cancel(Tick::Pill);
            self.at(Tick::Pill, t);
        }
    }

    fn tick(&mut self, t: Tick) {
        match t {
            // Seen to when all is settled, as after anything else that happens.
            Tick::Turn => {}
            Tick::Minute => {
                // In case Windows never said that somebody has signed in.
                if self.locked {
                    self.is_locked();
                }
                self.st.now = util::local_now();
                self.dirty |= topic::CLOCK | topic::AGENDA;
                self.power();
                self.screen_time();
                self.keep_work();
                self.alarm();
                self.planner_minute();
                self.evening();
                self.after(Tick::Minute, (60 - self.st.now.rem_euclid(60)) as u64 * 1000 + 20);
            }
            Tick::Second => {
                if self.st.timer.as_ref().is_some_and(|t| t.paused.is_none() && t.left().is_zero()) {
                    self.timer_done();
                }
                let song = self.st.cfg.bar.island && self.st.swollen.is_some() || self.shown.panel.as_ref().is_some_and(|p| p.what == What::Home);
                self.dirty |= topic::TIMER | if song { topic::MEDIA } else { 0 };
            }
            Tick::Stats => {
                let top = match self.shown.panel.as_ref().map(|p| &p.what) {
                    Some(What::Widget(Island::Memory)) => Some(true),
                    Some(What::Widget(Island::Cpu)) => Some(false),
                    _ => None,
                };
                let _ = self.to.stats.send(top);
            }
            Tick::Pill => {
                // The next message comes with the painting.
                let now = Instant::now();
                if self.st.code.as_ref().is_some_and(|c| c.until <= now) {
                    self.st.code = None;
                    if self.soft && self.panel() == Some(&What::Code) {
                        self.close(false);
                    }
                }
                self.shot_expires();
                self.dirty |= topic::PILL | topic::NOTES;
            }
            Tick::Alarm => self.alarm(),
            Tick::Ring => self.end_ring(),
            Tick::Shoot => self.shot_taken(),
            Tick::Pilot => self.pilot_comes(),
            Tick::Ask => self.open_chosen(),
            Tick::Mouth => self.mouth_rests(),
            Tick::Seen => self.look_again(),
            Tick::Mic => {
                self.show_use();
                self.wait_for_word();
            }
            Tick::Paste => self.go_on_pasting(),
            Tick::Land => self.land(),
            Tick::Level => self.level(),
            Tick::Horizon => self.look_down(),
            Tick::Windows => {
                self.windows();
                self.look_around();
            }
            Tick::Passing => {
                if let Some(p) = self.passing.take() {
                    let ours = self.screens.iter().any(|s| s.input == p.holder);
                    if ours && wins::foreground() == p.holder && self.shown.panel.is_none() && wins::exists(p.before) {
                        wins::activate(p.before);
                    }
                }
            }
            Tick::Haul => self.haul(),
            Tick::Look => {
                self.look_around();
                // Alt was let go where nobody could hear it: on the lock screen, or in a question of Windows.
                let left = self.panel() == Some(&What::Switcher) && unsafe { GetAsyncKeyState(VK_MENU.0 as i32) } >= 0;
                if left && std::mem::replace(&mut self.alt_up, left) {
                    self.end_switch();
                }
                self.alt_up = left;
                self.after(Tick::Look, 2000);
            }
            Tick::Cover => taskbar::cover(),
            Tick::Guard => {
                crate::guard::keep();
                self.after(Tick::Guard, 5000);
                let watched = crate::guard::watched();
                self.no_guard = if watched { 0 } else { self.no_guard + 1 };
                // It was only slow to start. Or there has been none for half a minute, and then everything goes back.
                // What was given back for another reason stays where it is.
                if self.failed < GIVE_BACK && if self.unguarded { watched } else { self.no_guard == 6 } {
                    self.take_over();
                }
            }
            Tick::Tip => self.show_tip(),
            Tick::Unhover => {
                if self.soft {
                    self.close(false);
                }
            }
            Tick::Reveal => {
                if let Some(s) = self.screens.iter().find(|s| s.side != Side::Here && !self.covered.contains(&s.m.id) && self.at_edge(s)) {
                    self.revealed = Some(s.m.id);
                    self.look_around();
                }
            }
            Tick::Peek => {
                if let Some(n) = self.on_top_pill() {
                    let (id, scale, thin) = (self.screens[n].m.id, self.screens[n].scale, self.screens[n].thin);
                    if !self.barred(n) && (!self.st.cfg.bar.island || crate::views::card::may_open(&self.st, crate::views::bar::talk(&self.st).is_some())) {
                        self.st.card = Default::default();
                        self.st.swollen = Some(Swollen { monitor: id, orb: smooth_core::orb::large(scale) });
                        self.left = None;
                        self.dirty |= topic::PILL;
                    }
                    if thin {
                        self.peek = Some(id);
                        self.look_around();
                    } else {
                        self.crowd(n);
                    }
                }
            }
            Tick::Swell => {
                if let Some(n) = self.st.swollen.and_then(|s| self.screens.iter().position(|x| x.m.id == s.monitor)) {
                    self.crowd(n);
                }
            }
            Tick::Spring => self.spring(),
            Tick::Hop => self.hop(),
            Tick::Started => self.started(),
            Tick::Early => self.early(),
            Tick::Switcher => self.open_switcher(),
            Tick::Apps => {
                self.apps_at = None;
                self.refresh_apps();
                if let Some(ms) = self.apps_again.pop() {
                    self.after(Tick::Apps, ms);
                }
            }
            Tick::Files => {
                let q = self.wanted();
                if self.st.cfg.search.files && q.chars().count() >= 2 {
                    jobs::files(&self.link, q);
                }
                if self.panel() == Some(&What::Ask) {
                    self.warm();
                }
            }
            Tick::Towns => {
                let q = self.st.draft(Field::Town).trim().to_string();
                if q.chars().count() >= 2 {
                    jobs::towns(&self.link, &q);
                }
            }
            Tick::Rescan => {
                if matches!(self.panel(), Some(What::Quick(Quick::Wifi | Quick::Bluetooth))) {
                    let _ = self.to.net.send(net::Cmd::Scan);
                    self.after(Tick::Rescan, 10_000);
                }
            }
            Tick::Weather => {
                if let Some(t) = &self.st.cfg.weather.town {
                    jobs::weather(&self.link, t);
                    self.after(Tick::Weather, 30 * 60_000);
                }
            }
            Tick::Calendars => {
                let urls = self.st.cfg.feeds.calendars.clone();
                if !urls.is_empty() {
                    jobs::calendars(&self.link, urls);
                    self.after(Tick::Calendars, 30 * 60_000);
                }
            }
            Tick::Github => {
                if !self.st.cfg.feeds.github.is_empty() {
                    jobs::github(&self.link, &self.st.cfg.feeds.github);
                    self.after(Tick::Github, 60 * 60_000);
                }
            }
            Tick::Limits => {
                jobs::limits(&self.link, &self.st.cfg.ai);
                self.after(Tick::Limits, if self.st.cfg.bar.order.contains(&Island::Ai) { 60_000 } else { 600_000 });
            }
            Tick::Agents if self.st.cfg.alerts.agents != Agents::Off => {
                let now = smooth_platform::agents::root().and_then(|r| smooth_platform::agents::stamp(&r));
                if now != self.agents_at {
                    self.agents_at = now;
                    jobs::agents(&self.link);
                }
                self.after(Tick::Agents, 2000);
            }
            Tick::Agents => {
                (self.agents_at, self.st.agents) = (None, None);
                self.dirty |= topic::APPS | topic::PILL;
            }
            Tick::Claude => {
                jobs::claude(&self.link);
                // Time alone changes something too: a chat that has been silent for hours.
                self.chats(false);
                // `demand` ends this when nobody can see it.
                self.after(Tick::Claude, 2000);
            }
            Tick::Update => {
                if self.st.cfg.general.updates && !self.st.update.busy() {
                    crate::update::look(&self.link);
                    self.after(Tick::Update, LOOK);
                }
            }
            Tick::Clean if self.st.update.busy() => {}
            Tick::Clean => crate::update::clean(),
            Tick::Keyboard => self.keyboard_language(),
            Tick::Desk | Tick::DeskLate => self.pins_order(),
            Tick::Away => self.away_due(),
            Tick::AwaySecond => self.away_second(),
            Tick::CallGone => {}
            Tick::Save => self.save(),
            Tick::Restyle => self.restyle(),
            Tick::Display => self.rebuild(),
            Tick::Trim => {
                if self.shown.panel.is_none() {
                    crate::search::forget_names();
                    self.thin_out();
                    self.st.icons.borrow().values().flatten().for_each(|b| b.rest());
                    self.gfx.trim();
                    util::give_back();
                }
            }
            Tick::TrayClick => self.tray_click = None,
            Tick::TrayMenu => self.tray_foreground(true),
            Tick::Orb | Tick::Card | Tick::Slide | Tick::Gone => self.looks_tick(t),
            Tick::Downloaded => self.tell_downloads(),
        }
    }

    // What the system says.

    fn event(&mut self, e: Ev) {
        if self.looks_event(&e) {
            return;
        }
        match e {
            Ev::Active(h, on) => {
                if !self.screens.iter().any(|s| s.input == h) {
                    return;
                }
                self.active = on;
                if self.tray_menu.is_some() {
                    self.tray_foreground(false);
                    return;
                }
                // Clicking anywhere else closes what is open.
                if !on && !self.soft && self.shown.panel.is_some() && !matches!(self.panel(), Some(What::Switcher | What::Welcome(_))) {
                    self.close(false);
                } else if !on {
                    self.close_menu();
                }
            }
            Ev::Shell(code, h) => self.shell(code, h),
            Ev::Clipboard => {
                if self.st.cfg.feeds.clipboard {
                    let _ = self.to.clips.send(());
                }
            }
            Ev::Settings(what) => {
                // SPI_SETDESKWALLPAPER
                if what == 0x14 {
                    self.wallpaper();
                }
                let look = util::system_look();
                if look != self.st.look {
                    self.st.look = look;
                    self.look();
                    self.restyle();
                    self.wallpaper();
                }
                self.after(Tick::Display, 400);
            }
            Ev::Display => self.after(Tick::Display, 400),
            Ev::Resumed => {
                self.after(Tick::Display, 800);
                self.after(Tick::Minute, 0);
                self.alarm();
                for t in [Tick::Weather, Tick::Calendars, Tick::Github] {
                    self.later(t, 8000);
                }
                let _ = self.to.net.send(net::Cmd::Refresh);
            }
            Ev::Visible(on) => {
                self.screen_time();
                self.visible = on;
                self.dirty |= topic::CLOCK;
                if !on && self.ears.meek {
                    self.close(false);
                }
                if on {
                    self.after(Tick::Horizon, 200);
                    self.missed_timer();
                }
            }
            // At once, and not with the next round: this is about a microphone.
            Ev::Locked(on) => {
                self.locked = on;
                if on {
                    self.pilot_stop();
                    // Without the keyboard it would be in the way afterwards.
                    if self.ears.meek {
                        self.close(false);
                    }
                    self.hush();
                    self.stop_messages();
                    self.st.confirm = None;
                    self.be_silent();
                    self.wait_for_word();
                    if self.st.cfg.ai.brain {
                        self.forget_claude();
                    }
                } else {
                    // He is here, so nobody has to be woken any more.
                    self.end_ring();
                    self.alarm();
                    self.planner_minute();
                }
                // The time of a message stands still while nobody can see it.
                self.dirty |= topic::PILL;
            }
            Ev::Power => self.power(),
            Ev::Saver(on) => {
                self.st.saver = on;
                self.dirty |= topic::POWER;
            }
            Ev::Explorer => {
                // A new taskbar knows nothing about the old one, nor about our strips.
                if !self.run.trial {
                    taskbar::cover_again();
                }
                for s in &mut self.screens {
                    s.forget_strip();
                }
                self.reserve();
                self.after(Tick::Cover, 1500);
                self.desk_looks();
            }
            Ev::Ending => {
                self.pilot_stop();
                self.screen_time();
                self.keep_work();
                self.save();
                // The pictures go when Windows really ends; somebody may still stop that.
                win::ending(self.st.stash.kept(), self.unsaved.stash);
            }
            Ev::Call(Call::Quit) => self.quit(),
            Ev::Call(Call::Show) => self.open(What::Settings(Page::General), None, None),
            Ev::Drop(h, files, text, own) => self.dropped(h, files, text, own),
            Ev::Drag(h, at, own) => self.dragged(h, at, own),
            Ev::Ask(h, n, a) => self.asked(h, n, a),
            e => self.input(e),
        }
    }

    fn shell(&mut self, code: u32, h: isize) {
        const ACTIVATED: [u32; 2] = [4, 0x8004];
        const FLASH: u32 = 0x8006;
        if code == FLASH && self.pass_to(h) {
            return;
        }
        if code == FLASH {
            if h != self.st.active && self.st.attention.insert(h) {
                self.dirty |= topic::APPS;
                if let Some(id) = self.st.owner.get(&h).cloned() {
                    self.poke(&id, Poke::Hop(LEAP));
                }
            }
            return;
        }
        if ACTIVATED.contains(&code) {
            self.activated();
            for s in &self.screens {
                // A tray app's own popup must be free to appear over Quick settings.
                if !self.tray_menu.as_ref().is_some_and(|menu| menu.input == s.input) {
                    s.raise();
                }
            }
            self.looks_raise();
        }
        self.after(Tick::Windows, 40);
    }
    /// Something is about to be started: its window is to have the keyboard.
    pub fn expect(&mut self) {
        let known = self.st.wins.iter().filter(|w| !w.minimized).map(|w| w.hwnd).collect();
        let holder = wins::foreground();
        self.passing = Some(Passing { holder, before: self.before, known });
        // Started from the bar, the keyboard is with another program, where somebody may go on typing.
        let ours = self.screens.iter().any(|s| s.input == holder);
        self.later(Tick::Passing, if ours { 15_000 } else { 5000 });
        wins::let_forward();
    }
    /// This is the window that was started, or one that wants to come forward and may not.
    fn pass_to(&mut self, h: isize) -> bool {
        let Some(p) = self.passing.take() else { return false };
        self.cancel(Tick::Passing);
        // Somebody else has the keyboard by now, most likely the right one.
        let still = wins::foreground() == p.holder && h != p.holder;
        if still {
            wins::activate(h);
        }
        still
    }
    /// Let the icon of an app feel something, wherever it can be seen.
    pub fn poke(&mut self, id: &str, p: Poke) {
        for s in self.screens.iter_mut().filter(|s| s.side == Side::Here) {
            let _ = s.with(&self.st, self.motion, Slot::Bar(Island::Apps), |cx, s| s.page.poke(cx, id, p));
        }
    }
    /// The icon hops until the app has a new window, or it takes too long.
    pub fn starts(&mut self, id: &str) {
        let had = self.open_windows(id);
        self.starting.retain(|s| s.0 != id);
        // An app that is open already may only come to the front.
        self.starting.push((id.into(), had, if had > 0 { 2 } else { 8 }));
        self.later(Tick::Hop, 0);
        if had == 0 {
            self.st.starting.retain(|s| s.0 != id);
            self.st.starting.push((id.into(), Instant::now() + LIGHT));
            self.started();
        }
    }
    /// The lights under what is starting: those that have shone for long enough go out.
    fn started(&mut self) {
        let now = Instant::now();
        self.st.starting.retain(|s| s.1 > now);
        self.dirty |= topic::APPS;
        self.cancel(Tick::Started);
        if let Some(next) = self.st.starting.iter().map(|s| s.1).min() {
            self.at(Tick::Started, next);
        }
    }
    fn open_windows(&self, id: &str) -> usize {
        self.st.tasks.iter().find(|t| t.id == id).map_or(0, |t| t.windows.len())
    }
    /// Start is full of pictures, and none of them should pop up late. So they are fetched while nothing else goes on, a few
    /// at a time.
    fn early(&mut self) {
        if self.game || self.shown.panel.is_some() {
            return self.after(Tick::Early, 3000);
        }
        // There is only room for so many.
        let room = 350usize.saturating_sub(self.st.icons.borrow().len()).min(4);
        let next: Vec<String> = crate::views::start::pictures(&self.st).into_iter().filter(|k| !self.st.icons.borrow().contains_key(k)).take(room).collect();
        let more = !next.is_empty();
        for k in next {
            self.st.icons.borrow_mut().insert(k.clone(), None);
            self.to.loader.load(k);
        }
        if more {
            self.after(Tick::Early, 150);
        } else {
            // Starting and fetching leave a lot behind.
            self.later(Tick::Trim, 4000);
        }
    }
    fn hop(&mut self) {
        let mut list = std::mem::take(&mut self.starting);
        list.retain_mut(|(id, had, left)| {
            let on = *left > 0 && self.open_windows(id) <= *had;
            if on {
                *left -= 1;
                self.poke(id, Poke::Hop(LEAP));
            }
            on
        });
        self.starting = list;
        let time = self.motion.hop();
        if !self.starting.is_empty() && !time.is_zero() {
            self.after(Tick::Hop, time.as_millis() as u64 + 40);
        }
    }
    /// Another window came to the front.
    fn activated(&mut self) {
        let h = wins::root_owner(wins::foreground());
        if self.screens.iter().any(|s| s.input == h) || h == 0 {
            return;
        }
        // Just after Alt+Tab Windows may still name the window that was left.
        if !self.switched.is_some_and(|s| s.0 == h && s.2.elapsed() < crate::input::SETTLES) {
            smooth_core::switcher::seen(&mut self.recent_windows, h);
        }
        if self.st.active != h {
            self.screen_time();
            self.st.active = h;
            self.st.attention.remove(&h);
            self.dirty |= topic::APPS;
        }
        self.used.0 = self.st.owner.get(&h).cloned().unwrap_or_default();
    }

    pub fn message(&mut self, m: Msg) {
        let st = &mut self.st;
        match m {
            Msg::Key(k) => self.key(k),
            Msg::Track(t) => {
                let new = t.as_ref().and_then(|t| t.cover.clone());
                match new {
                    Some(p) => {
                        if !st.cover.as_ref().is_some_and(|c| std::sync::Arc::ptr_eq(&c.0, &p)) {
                            let tint = smooth_core::color::accent(&p.rgba());
                            st.cover = Some((p.clone(), Bitmap::new(p.w, p.h, p.bgra.clone()), tint));
                        }
                    }
                    None => st.cover = None,
                }
                // Another song shows its name at once.
                if t.as_ref().map(|t| (&t.title, &t.artist)) != st.track.as_ref().map(|t| (&t.title, &t.artist)) {
                    st.turn_since = Instant::now();
                }
                st.track = t;
                self.dirty |= topic::MEDIA;
            }
            Msg::Levels(v) => {
                st.levels = v;
                for s in self.screens.iter().filter(|s| s.has_wave()) {
                    s.levels(&v, Duration::from_millis(60));
                }
            }
            Msg::Sound(s) => {
                // While a slider is being dragged it knows better.
                let mine = matches!(&self.grab, crate::input::Grab::Slide(Slide::Volume | Slide::App(_), ..));
                if !mine && st.sound != s {
                    let new = st.plugged_in(&s).map(String::from);
                    st.sound = s;
                    self.dirty |= topic::SOUND;
                    if let Some(name) = new {
                        self.say_for(Kind::Mine, own_note(&name, tr("Connected")), To::Sender, 3);
                    }
                }
            }
            Msg::Net(n) => {
                if st.net != n {
                    let new = n.joined.clone().filter(|j| st.net.joined.as_ref() != Some(j));
                    st.net = n;
                    self.dirty |= topic::NET;
                    if let Some((name, _)) = new {
                        self.say_for(Kind::Mine, own_note(&name, tr("Connected")), To::Sender, 3);
                    }
                }
                self.radios_answered();
            }
            Msg::Screens(v) => {
                if !matches!(&self.grab, crate::input::Grab::Slide(Slide::Brightness(_), ..)) {
                    st.screens = v;
                    self.dirty |= topic::SOUND;
                }
                self.brightness_answered();
            }
            Msg::Horizon(r) => {
                let near = self.screens.iter().any(|s| s.m.id == r.monitor && self.near(s));
                let (st, motion) = (&self.st, self.motion);
                let again = self.screens.iter_mut().find(|s| s.m.id == r.monitor).and_then(|s| s.colours(st, motion, &r, near).ok().flatten());
                if let Some(t) = again {
                    self.at(Tick::Horizon, t);
                }
            }
            Msg::Mic(level) => self.mic_level(level),
            Msg::Downloads(seen) => self.downloads_seen(seen),
            Msg::Progress(window, p) => self.progress_said(window, p),
            Msg::InUse(v) => {
                self.ears.in_use = v;
                self.show_use();
                self.wait_for_word();
            }
            Msg::Voice(v) => self.heard(v),
            Msg::Brain(n) => self.brain_news(n),
            Msg::Planner(wrote, line) => self.planner_news(wrote, line),
            Msg::PlanNews(rev) => self.planner_changed(rev),
            Msg::Held(is) => {
                self.st.held = is;
                self.dirty |= topic::VIEW;
            }
            Msg::Pilot(n) => self.pilot_news(n),
            Msg::WhatsApp(r) => self.message_done(r),
            Msg::Spoken(s) => self.spoken(s),
            Msg::Notes(e) => self.notes(e),
            Msg::Tray(e) => self.tray(e),
            Msg::Windows(wins::Change::List) => {
                self.after(Tick::Windows, 40);
                self.desk_looks();
            }
            Msg::Windows(wins::Change::Foreground) => {
                self.tray_foreground(false);
                self.desk_looks();
            }
            Msg::Windows(wins::Change::Moved) => self.after(Tick::Look, 60),
            Msg::Windows(wins::Change::Taskbar) => {
                if !self.run.trial {
                    taskbar::cover();
                    self.after(Tick::Cover, 300);
                }
            }
            Msg::Stats(s, top) => {
                st.cpu.push_back(s.cpu);
                st.traffic.push_back((s.down as f32, s.up as f32));
                while st.cpu.len() > 60 {
                    st.cpu.pop_front();
                }
                while st.traffic.len() > 60 {
                    st.traffic.pop_front();
                }
                st.stats = s;
                if let Some(t) = top {
                    st.top = t;
                }
                self.dirty |= topic::STATS;
            }
            Msg::Copied(c) => self.copied(c),
            Msg::Dragged => self.drag_on(),
            Msg::Taken(yes) => self.taken(yes),
            Msg::Icon(k, p) => {
                // Whatever is still in use will be asked for again.
                if st.icons.borrow().len() > 500 {
                    st.icons.borrow_mut().retain(|k, _| k.starts_with("tray:"));
                }
                st.icons.borrow_mut().insert(k, p.map(|p| Bitmap::new(p.w, p.h, p.bgra)));
                self.dirty |= topic::ICONS;
            }
            Msg::Apps(v) => {
                if st.apps == v {
                    return;
                }
                let gone: Vec<String> = st.apps.iter().map(|a| a.id.clone()).filter(|id| !v.iter().any(|a| a.id == *id)).collect();
                if !gone.is_empty() {
                    let mut icons = st.icons.borrow_mut();
                    for id in &gone {
                        icons.remove(id);
                    }
                    self.dirty |= topic::ICONS;
                }
                let renamed = crate::search::renamed(&st.apps, &v);
                st.apps = v;
                if renamed {
                    self.new_names();
                }
                self.mend_pins();
                self.windows();
                self.refresh_search();
                self.dirty |= topic::APPS | topic::SEARCH;
                self.after(Tick::Early, 1500);
            }
            Msg::AppsChanged => {
                self.apps_changed(1200);
            }
            Msg::Uninstalled(_, name, Err(e)) => self.say(&format!("{}: {name}", tr("That did not work")), &e),
            Msg::Uninstalled(id, name, Ok(())) => {
                st.apps.retain(|a| a.id != id);
                st.icons.borrow_mut().remove(&id);
                let start = st.cfg.bar.start_pins.clone().filter(|v| v.contains(&id));
                let bar = Some(st.pins().to_vec()).filter(|v| v.contains(&id));
                if start.is_some() || bar.is_some() {
                    let without = |v: Vec<String>| v.into_iter().filter(|p| *p != id).collect::<Vec<_>>();
                    let (start, bar) = (start.map(without), bar.map(without));
                    self.set(|c| {
                        c.bar.start_pins = start.or(c.bar.start_pins.take());
                        c.bar.pins = bar.or(c.bar.pins.take());
                    });
                }
                self.windows();
                self.refresh_search();
                self.dirty |= topic::APPS | topic::SEARCH | topic::ICONS;
                // Its shortcut may go a moment later, so rescan once it has settled.
                self.apps_changed(2000);
                self.say(&tr("{} is uninstalled").replace("{}", &name), "");
            }
            Msg::Pins(v) => {
                st.taskbar_pins = v.iter().map(|p| p.id.clone()).collect();
                st.shortcuts = v;
                self.mend_pins();
                self.windows();
            }
            Msg::Name(exe, name) => {
                st.names.insert(exe, name);
                self.dirty |= topic::APPS | topic::STATS;
            }
            Msg::Recent(v) => {
                if st.recent != v {
                    st.recent = v;
                    self.dirty |= topic::SEARCH;
                    self.after(Tick::Early, 1500);
                }
            }
            Msg::Files(q, v) if self.shown.panel.as_ref().is_some_and(|p| p.what == What::Ask) => {
                if self.ears.turn.is_none() && self.wanted() == q {
                    if let Some(new) = crate::search::asked_files(&self.st.results, self.st.selected, &v) {
                        (self.st.results, self.st.selected) = new;
                        self.dirty |= topic::SEARCH;
                    }
                }
            }
            Msg::Files(q, v) => {
                if st.draft(Field::Search).trim() == q {
                    st.results.retain(|h| !matches!(h.icon, IconRef::File(_)));
                    st.results.extend(v.iter().map(crate::search::file_hit));
                    crate::search::sort(&mut st.results);
                    self.dirty |= topic::SEARCH;
                }
            }
            Msg::Weather(w) => match w {
                Some(w) => {
                    st.weather = Some(w);
                    self.dirty |= topic::WEATHER;
                }
                // Perhaps there is no network yet.
                None => self.later(Tick::Weather, 60_000),
            },
            Msg::Towns(v) => {
                st.towns = v;
                self.dirty |= topic::VIEW;
            }
            Msg::Events(v) => {
                st.events = v;
                self.dirty |= topic::AGENDA;
            }
            Msg::Github(v) => {
                st.github = v;
                self.dirty |= topic::GITHUB;
            }
            Msg::Limits(accounts, found) => {
                if st.accounts != accounts || st.found != found {
                    (st.accounts, st.found) = (accounts, found);
                    self.dirty |= topic::LIMITS;
                }
                self.limits();
            }
            Msg::Release(a) => self.newest(a),
            Msg::Fetched(v) => {
                if st.update.busy() {
                    st.update.stage = Stage::Fetching(v);
                    self.dirty |= topic::UPDATE;
                }
            }
            Msg::Updated(Ok(())) => {
                st.update.stage = Stage::Ready;
                self.dirty |= topic::UPDATE;
                self.keep_timer();
                self.quit();
            }
            Msg::Updated(Err(e)) => {
                if self.panel() != Some(&What::Update) {
                    self.say(tr("That did not work"), &e);
                }
                self.st.update.stage = Stage::Failed(e);
                self.dirty |= topic::UPDATE;
            }
            Msg::Agents(now) => {
                if now != st.agents {
                    self.agents(now);
                }
            }
            Msg::Claude(v) => {
                // Whoever was waiting before this copy came is no news.
                let first = self.chats.replace(v).is_none();
                self.chats(first);
            }
            Msg::Wallpaper(small, accent, blurred, corners) => {
                self.corners = corners.into_iter().map(|(id, c)| (id, c.map(|b| Bitmap::new(b.len().div_euclid(4).isqrt() as u32, b.len().div_euclid(4).isqrt() as u32, b)))).collect();
                st.wallpaper = Some(Bitmap::new(small.w, small.h, small.bgra));
                self.walls = blurred.into_iter().map(|(id, p)| (id, Bitmap::new(p.w, p.h, p.bgra))).collect();
                let accent = accent.unwrap_or(smooth_core::color::rgb(0x4ade80));
                let glass = !self.walls.is_empty() || !self.corners.is_empty();
                if accent != st.accent || glass {
                    st.accent = accent;
                    self.look();
                    self.restyle();
                }
                self.dirty |= topic::WALL;
            }
            Msg::Wallpapers(v) => {
                st.wallpapers = v;
                self.dirty |= topic::WALL;
            }
            Msg::ChosenIcon(id, path) => self.set(move |c| {
                c.bar.icons.insert(id.clone(), path.clone());
            }),
            Msg::Picked(p) => self.picked(p),
            Msg::PhotoFolder(folder) => {
                self.set(|c| c.looks.photos = folder);
                // The dialog has taken the settings away: show what was chosen.
                self.open(What::Settings(Page::Look), None, None);
            }
            Msg::Album(turn, files, width) => self.album_read(turn, files, width),
            Msg::Photo(turn, found) => self.photo_read(turn, found),
        }
    }

    // The desktop around.

    /// Everything about how it looks: language, colours, motion.
    pub fn look(&mut self) {
        // Behind live glass there can be anything, a white page too.
        // A share of what is left, so that the slider does something all the way.
        let more = if self.solid() || self.wallpaper_glass() { 0.0 } else { (0.95 - self.st.cfg.look.tint).max(0.0) * 0.42 };
        let (cfg, sys) = (&self.st.cfg, self.st.look);
        smooth_core::i18n::set_polish(match cfg.general.language {
            Lang::Auto => sys.polish,
            Lang::En => false,
            Lang::Pl => true,
        });
        let dark = match cfg.look.theme {
            Theme::Dark => true,
            Theme::Light => false,
            Theme::Auto => sys.dark,
        };
        let accent = Color::parse(&cfg.look.accent).unwrap_or(self.st.accent);
        self.motion = Motion {
            style: if cfg.look.style == MotionStyle::Calm { Style::Calm } else { Style::Springy },
            speed: match cfg.look.speed {
                MotionSpeed::Relaxed => Speed::Relaxed,
                MotionSpeed::Normal => Speed::Normal,
                MotionSpeed::Snappy => Speed::Snappy,
            },
            reduced: !sys.animations,
        };
        self.st.pal = Palette::new(dark, accent, cfg.look.tint + more);
    }
    /// Without transparency in Windows there is nothing to blur.
    fn solid(&self) -> bool {
        !self.st.look.transparency || self.st.cfg.look.glass == Glass::Solid
    }
    fn wallpaper_glass(&self) -> bool {
        self.st.cfg.look.glass == Glass::Wallpaper || (self.st.cfg.look.glass == Glass::Live && !util::win11())
    }
    pub fn restyle(&mut self) {
        let solid = self.solid();
        let use_wall = self.wallpaper_glass();
        for s in &mut self.screens {
            let wall = self.walls.get(&s.m.id).filter(|_| use_wall);
            let _ = s.restyle(&self.st, self.motion, solid, wall);
            let _ = s.corners(&self.st, self.corners.get(&s.m.id));
        }
        self.after(Tick::Horizon, 0);
        self.dirty = topic::ALL;
    }
    /// Another light on his wallpaper, when the hour for it has come or the switch was turned. Only then: a picture that he
    /// chooses in between stays.
    fn evening(&mut self) {
        let e = &self.st.cfg.evening;
        if !e.ready() || self.game || self.locked {
            return;
        }
        let today = self.st.today();
        let sun = self.st.weather.as_ref().and_then(|w| w.sun.iter().find(|s| s.0 == today)).map_or(smooth_core::evening::SUN, |s| (s.1, s.2));
        let light = e.on.then(|| smooth_core::evening::light(smooth_core::date::minutes(self.st.now) as u16, sun));
        // One after the other, so that the last word wins; and what did not work is tried again a minute later.
        static ONE: std::sync::Mutex<()> = std::sync::Mutex::new(());
        static MISSED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
        let again = MISSED.swap(false, std::sync::atomic::Ordering::SeqCst);
        if !again && (self.light == Some(light) || (self.light.is_none() && !e.on)) {
            return;
        }
        self.light = Some(light);
        let e = e.clone();
        util::thread("evening", move || {
            let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
            if !os::wallpaper::exchange(|shown| smooth_core::evening::picture(shown, light, e.pictures()).map(String::from)) {
                MISSED.store(true, std::sync::atomic::Ordering::SeqCst);
            }
        });
    }
    pub fn wallpaper(&self) {
        let v = if self.wallpaper_glass() { self.screens.iter().map(|s| (s.m.id, s.m.x, s.m.y, s.m.w, s.m.h)).collect() } else { vec![] };
        let main = self.screens.first().map_or((0, 0), |s| (s.m.x + s.m.w / 2, s.m.y + s.m.h / 2));
        let rooms = self.screens.iter().filter_map(|s| Some((s.m.id, s.m.x, s.m.y, s.m.w, s.m.h, s.room(&self.st)?))).collect();
        jobs::wallpaper(&self.link, main, v, rooms, self.st.pal.dark);
    }

    fn monitors(&self) -> Vec<util::Monitor> {
        let mut all = util::monitors();
        all.iter_mut().for_each(|m| m.x -= self.run.aside);
        match self.run.screens {
            0 if self.st.cfg.bar.all_screens => all,
            0 => all.into_iter().take(1).collect(),
            bits => all.into_iter().enumerate().filter(|(n, _)| bits >> n & 1 == 1).map(|m| m.1).collect(),
        }
    }
    fn build(&mut self) -> Result<()> {
        self.screens.clear();
        for m in self.monitors() {
            self.screens.push(Overlay::new(&self.gfx, &self.st, &m)?);
        }
        for s in &self.screens {
            crate::drop::accept(s.input);
        }
        self.st.monitor = self.screens.first().map_or(0, |s| s.m.id);
        self.st.main_screen = self.st.monitor;
        let px = if self.screens.iter().any(|s| s.scale > 1.55) { 96 } else { 64 };
        if crate::icons::SIZE.swap(px, Relaxed) != px {
            self.st.icons.borrow_mut().retain(|k, _| k.starts_with("tray:"));
            self.after(Tick::Early, 1500);
        }
        self.restyle();
        self.reserve();
        Ok(())
    }
    /// Screens came, went or changed size.
    fn rebuild(&mut self) {
        let same = {
            let now = self.monitors();
            now.len() == self.screens.len() && now.iter().zip(&self.screens).all(|(a, b)| *a == b.m)
        };
        if same {
            if self.gfx.recover() {
                self.restyle();
                self.pins_stale();
            }
            return;
        }
        self.start_over();
        let _ = self.to.light.send(power::Cmd::Refresh);
    }
    pub fn start_over(&mut self) {
        (self.shown, self.hover, self.pointer, self.focus, self.switch_cursor) = (Shown::default(), None, None, None, None);
        self.grab = crate::input::Grab::None;
        self.st.swollen = None;
        self.looks_close();
        self.gfx.recover();
        self.pins_stale();
        if self.build().is_ok() {
            if self.failed >= GIVE_BACK {
                self.take_over();
            }
            self.failed = 0;
        } else {
            self.after(Tick::Display, 2000);
            self.failed += 1;
            if self.failed == GIVE_BACK && !self.run.trial {
                // Nothing to show, so nobody should have to do without the real one.
                keys::stop();
                tray::stop();
                taskbar::give_back(Duration::ZERO);
            }
        }
        self.wallpaper();
        self.look_around();
    }

    /// Hide the taskbar, take the keys: whatever the settings say.
    pub fn take_over(&mut self) {
        let g = &self.st.cfg.general;
        let (bar, win_key, alt_tab, media_keys) = (g.replace_taskbar, g.win_key, g.alt_tab, g.media_keys);
        // The list of Windows does the job when ours has nothing to show.
        let clips = g.clips_key && self.st.cfg.feeds.clipboard;
        let any_key = win_key || alt_tab || media_keys || clips;
        let wanted = !self.run.trial && (bar || any_key);
        // Nobody would give them back if this process hangs or goes away. So there has to be somebody first.
        let on = wanted && {
            crate::guard::keep();
            crate::guard::ready()
        };
        (self.unguarded, self.no_guard) = (wanted && !on, 0);
        if self.unguarded {
            self.say_as(Kind::Reminder, tr("The Windows taskbar stays"), tr("The guard that brings it back did not start."), To::Sender, 0);
        }
        if wanted {
            self.after(Tick::Guard, 5000);
        }
        keys::WIN.store(on && win_key, Relaxed);
        keys::ALT_TAB.store(on && alt_tab, Relaxed);
        keys::VOLUME.store(on && media_keys, Relaxed);
        keys::CLIPS.store(on && clips, Relaxed);
        if on && !self.game && any_key {
            keys::start(self.link.post(Msg::Key));
        } else if self.st.flight.is_none() {
            keys::stop();
        }
        if on && bar {
            taskbar::hide();
            self.after(Tick::Cover, 500);
            // Better before there is a tray host of ours in between, but not at any price.
            taskbar::finish(Duration::from_millis(300));
            tray::start(self.link.post(Msg::Tray));
        } else if !self.run.trial {
            tray::stop();
            taskbar::give_back(Duration::ZERO);
            self.st.tray.clear();
        }
        self.reserve();
    }
    fn reserving(&self) -> bool {
        let c = &self.st.cfg;
        c.bar.reserve_space && c.bar.hide == Hide::Never && c.general.replace_taskbar && !self.run.trial
    }
    /// Keep maximised windows off the bar, or keep an eye on whether they reach it.
    fn reserve(&mut self) {
        let c = &self.st.cfg;
        let on = self.reserving();
        wins::FOLLOW.store(c.bar.hide == Hide::Covered || on && (c.look.behind == Behind::Apps || crate::look::floats(&self.st)), Relaxed);
        for s in &mut self.screens {
            s.reserve(&self.st, on);
        }
    }

    pub fn refresh_apps(&mut self) {
        if self.apps_at.is_none_or(|t| t.elapsed().as_secs() > 600) {
            self.apps_at = Some(Instant::now());
            jobs::apps(&self.link);
        }
    }
    /// Look at the apps again in `ms`, and twice more: Windows takes some seconds to put a new shortcut into its own
    /// list, or to drop one, and does not say when it has.
    fn apps_changed(&mut self, ms: u64) {
        self.apps_at = None;
        self.apps_again = vec![10_000, 4000];
        self.later(Tick::Apps, ms);
    }
    /// What to look for among the files: in Ask the name alone, without "open" and "please".
    fn wanted(&self) -> String {
        let q = self.st.draft(Field::Search).trim();
        if self.panel() == Some(&What::Ask) {
            crate::search::wanted(&self.st, q)
        } else {
            q.to_string()
        }
    }
    pub fn refresh_search(&mut self) {
        let ask = self.panel() == Some(&What::Ask);
        if !ask && self.panel() != Some(&What::Start) {
            return;
        }
        let q = self.st.draft(Field::Search).to_string();
        // With nothing on the line of Ask there may be an answer of the worker.
        if !ask && q.trim().is_empty() {
            return;
        }
        if ask {
            (self.st.results, self.st.selected) = crate::search::asked_again(&self.st, &q, &self.st.results, self.st.selected);
            return;
        }
        self.st.results = crate::search::refresh(&self.st, &q, &self.st.results);
        self.st.selected = self.st.selected.min(self.st.results.len().saturating_sub(1));
    }

    /// Exchange pins that cannot be started for the apps they stand for.
    fn mend_pins(&mut self) {
        let st = &mut self.st;
        let apps: Vec<(&str, &str)> = st.apps.iter().map(|a| (a.id.as_str(), a.target.as_str())).collect();
        let mend = |v: &[String]| smooth_core::tasks::mend(v, &st.shortcuts, &apps);
        let (bar, start) = (st.cfg.bar.pins.as_deref().map(mend), st.cfg.bar.start_pins.as_deref().map(mend));
        st.taskbar_pins = mend(&st.taskbar_pins);
        self.set(|c| (c.bar.pins, c.bar.start_pins) = (bar, start));
    }

    /// Read the list of windows and match them with apps.
    pub fn windows(&mut self) {
        let list = self.lister.list();
        let st = &mut self.st;
        let apps: Vec<(&str, &str)> = st.apps.iter().map(|a| (a.id.as_str(), a.target.as_str())).collect();
        let mut owner = HashMap::new();
        for w in &list {
            let own = smooth_core::tasks::own_shortcut(&w.aumid, &st.shortcuts, &apps).map(str::to_string);
            let app = || smooth_core::tasks::match_app(&w.aumid, &w.exe, &apps).map(|i| st.apps[i].id.clone());
            let id = own.or_else(app).unwrap_or_else(|| {
                // A pinned program that is not in the app list goes by its path.
                if !w.exe.is_empty() {
                    w.exe.clone()
                } else {
                    w.aumid.clone()
                }
            });
            owner.insert(w.hwnd, id);
        }
        let pairs: Vec<(isize, String)> = list.iter().map(|w| (w.hwnd, owner[&w.hwnd].clone())).collect();
        let pins = st.pins().to_vec();
        if st.cfg.bar.pins.is_none() && self.pins_were != pins {
            // The taskbar's pins arrive after the first look at the windows, and again with better ids. An arrangement
            // of one's own is in the settings.
            smooth_core::tasks::pins_first(&mut st.order, &pins);
            self.pins_were.clone_from(&pins);
        }
        let tasks = smooth_core::tasks::arrange(&mut st.order, &pins, &pairs, &st.cfg.bar.hidden_apps);
        for id in owner.values() {
            if id.contains(":\\") && !st.apps.iter().any(|a| a.id == *id) && !st.names.contains_key(id) {
                st.names.insert(id.clone(), util::file_stem(id));
                jobs::describe(&self.link, id.clone());
            }
        }
        if tasks != st.tasks || list != st.wins {
            self.dirty |= topic::APPS;
        }
        st.attention.retain(|h| owner.contains_key(h));
        // It has arrived. If its window is closed again soon, the light must not come back.
        st.starting.retain(|s| !tasks.iter().any(|t| t.id == s.0 && !t.windows.is_empty()));
        (st.wins, st.owner, st.tasks) = (list, owner, tasks);
        self.activated();
        if let Some(p) = &self.passing {
            if let Some(h) = self.st.wins.iter().find(|w| !w.minimized && !p.known.contains(&w.hwnd)).map(|w| w.hwnd) {
                self.pass_to(h);
            }
        }
    }

    /// Every window may write in another language.
    fn keyboard_language(&mut self) {
        let now = if keys::languages() > 1 { keys::language() } else { 0 };
        // Between two windows nobody has the keyboard.
        if now != self.st.keyboard && (now != 0 || keys::languages() < 2) {
            self.st.keyboard = now;
            self.dirty |= topic::KEYBOARD;
        }
    }
    /// Step aside on screens where something covers everything; let go of the keys during games.
    pub fn look_around(&mut self) {
        self.keyboard_language();
        self.pins_order();
        let front = wins::foreground();
        let mut covered: Vec<isize> = vec![];
        self.reached.clear();
        self.crowned.clear();
        for s in &self.screens {
            if let Some(crown) = s.crown(&self.st) {
                if self.st.wins.iter().any(|w| !w.minimized && !crate::overlay::films(&w.exe) && wins::reaches(w.hwnd, s.m.id, crown) && !wins::behind_desktop(w.hwnd)) {
                    self.crowned.push(s.m.id);
                }
            }
            let reaches = |w: &wins::Win| !w.minimized && wins::reaches(w.hwnd, s.m.id, s.area(&self.st)) && !wins::behind_desktop(w.hwnd);
            if self.st.cfg.bar.hide == Hide::Covered && self.st.wins.iter().any(reaches) {
                self.reached.push(s.m.id);
            }
            // What is in front on that screen decides, not only what has the keyboard.
            let top = self.st.wins.iter().find(|w| w.monitor == s.m.id && !w.minimized).map(|w| w.hwnd);
            if self.run.aside == 0 && [Some(front), top].into_iter().flatten().any(|h| wins::fullscreen(h) == Some(s.m.id) && !wins::behind_desktop(h)) {
                covered.push(s.m.id);
            }
        }
        let playing = !covered.is_empty() && {
            let exe = self.st.wins.iter().find(|w| w.hwnd == front).map(|w| w.exe.to_lowercase()).unwrap_or_default();
            let known = exe.contains("\\steamapps\\common\\") || self.st.cfg.games.exes.iter().any(|e| exe.ends_with(&e.to_lowercase())) || wins::listed_game(&exe);
            wins::fullscreen(front).is_some() && known || wins::game_running()
        };
        let other = playing != self.playing || covered != self.covered;
        if playing != self.playing {
            self.playing = playing;
            self.wait_for_word();
            if playing {
                self.pilot_stop();
                // Nothing that was heard before starts by itself now.
                self.wait();
                // A yes that was waited for is not waited for any more.
                self.stop_messages();
                (self.st.confirm, self.ears.then) = (None, None);
                self.be_silent();
                smooth_platform::speak::cool();
                self.end_ring();
                // It holds memory that a game wants.
                if self.st.cfg.ai.brain {
                    self.forget_claude();
                }
            }
        }
        let game = self.st.cfg.games.step_aside && playing;
        if game != self.game {
            self.game = game;
            if game {
                self.close(false);
                keys::stop();
            } else {
                self.take_over();
            }
            for s in &self.screens {
                s.vanish(game);
            }
            self.dirty |= topic::CLOCK;
        }
        if let Some(m) = self.revealed {
            // Shown by the pointer at the edge; hidden again once the pointer is elsewhere.
            let near = !covered.contains(&m) && self.screens.iter().any(|s| s.m.id == m && self.near(s));
            let busy = self.shown.panel.is_some() || self.shown.menu.is_some() || !matches!(self.grab, crate::input::Grab::None);
            if !near && !busy {
                self.revealed = None;
            } else {
                self.after(Tick::Look, 400);
            }
        }
        self.covered = covered;
        if other {
            // A reminder may have waited for the end of it.
            self.alarm();
        }
        self.aside();
        self.horizon();
    }
    /// Does a window stand on the bar? Then what lies behind the bar takes on its colours.
    fn horizon(&mut self) {
        let behind = self.st.cfg.look.behind;
        let on = self.reserving() && !self.game;
        let top = self.st.cfg.bar.edge == Edge::Top;
        let mut other = false;
        for s in &mut self.screens {
            let free = on && s.side == Side::Here && !self.covered.contains(&s.m.id);
            let _ = s.dark(&self.st, self.motion, free && behind == Behind::Dark);
            let (apps, floats) = (free && behind == Behind::Apps, free && crate::look::floats(&self.st));
            let all = self.st.wins.iter().filter(|w| !w.minimized).map(|w| w.hwnd);
            let window = (apps || floats).then(|| wins::stands(all, s.m.id, s.kept(&self.st), top)).flatten().filter(|h| !wins::behind_desktop(*h));
            let _ = s.rounded(floats && window.is_some(), window.is_some_and(wins::zoomed));
            other |= s.back(&self.st, self.motion, window.filter(|_| apps));
        }
        if other {
            // It may still be growing, and some programs paint a little later.
            self.looks = vec![650, 330, 150];
            self.later(Tick::Horizon, 30);
        } else if self.screens.iter().any(|s| s.backed()) {
            self.after(Tick::Horizon, 1000);
        }
    }
    /// Look at the foot of the windows that stand on the bar, now and again.
    fn look_down(&mut self) {
        if !self.visible || self.game {
            return;
        }
        let mut any = false;
        for s in self.screens.iter().filter(|s| s.backed()) {
            any = true;
            let _ = self.to.horizon.send(s.foot(&self.st));
        }
        if any {
            // What is in a window changes too: another page, another tab.
            let plugged = self.st.battery.is_none_or(|b| b.plugged);
            let ms = self.looks.pop().unwrap_or(if plugged { 1000 } else { 2500 });
            self.after(Tick::Horizon, ms);
        }
    }
    /// Show as much of the bar on each screen as is wanted there.
    pub fn aside(&mut self) {
        self.next_message();
        for n in 0..self.screens.len() {
            let id = self.screens[n].m.id;
            let full = self.covered.contains(&id);
            self.screens[n].keep_off(&self.st, full);
            let s = &self.screens[n];
            let away = full || self.st.cfg.bar.hide == Hide::Always || self.reached.contains(&id);
            // It does not leave from under the pointer, except for something that is full screen.
            if away && !full && s.side == Side::Here && self.revealed.is_none() && self.near(s) {
                self.revealed = Some(id);
                self.after(Tick::Look, 400);
            }
            let s = &self.screens[n];
            let panel = self.shown.panel.as_ref().filter(|p| p.monitor == id).map(|p| in_the_middle(&p.what));
            let cargo = self.shown.cargo.as_ref().is_some_and(|c| s.concerns(c)) || self.taking.as_ref().is_some_and(|t| s.touches(t.size, t.at));
            let menu = self.shown.menu.as_ref().is_some_and(|p| p.monitor == id);
            // The card of a screenshot is the pill still, and the rest of the bar stays away.
            let shot = panel.is_some() && self.panel() == Some(&What::Shot);
            // Nor does the pill, while it is pointed at.
            let pointed = s.side == Side::Pill && matches!(self.hover, Some((w, Slot::Bar(Island::Pill), _)) if w == s.input);
            let side = Side::of(Scene {
                away,
                revealed: self.revealed == Some(id),
                used: panel == Some(false) && !shot || panel.is_none() && menu,
                middle: panel == Some(true) || cargo || self.shown.picker.as_ref().is_some_and(|p| p.monitor == id),
                news: pointed || shot || self.news(full),
            });
            if s.side != side {
                let from = self.along(&self.screens[n]);
                self.screens[n].step_aside(&self.st, self.motion, side, from);
                self.dirty |= topic::CLOCK;
            }
            if pointed {
                self.after(Tick::Look, 400);
            }
            self.crowd(n);
        }
    }
    /// The screen where the pointer is on the pill at the top, or on the line that is left of it.
    pub fn on_top_pill(&self) -> Option<usize> {
        let Some((w, Slot::Bar(Island::Pill), _)) = self.hover else { return None };
        self.screens.iter().position(|s| s.input == w && crate::layout::pill_on_top(&self.st, s.m.id))
    }
    /// Whether the pill at the top may not grow there: something of it is open below, the picture of a screenshot has its
    /// place in the small one, or the screen belongs to a game or a film.
    fn barred(&self, n: usize) -> bool {
        let s = &self.screens[n];
        self.game
            || self.playing
            || self.covered.contains(&s.m.id)
            || !s.side.shows(Island::Pill)
            || self.shown.panel.as_ref().is_some_and(|p| p.monitor == s.m.id)
            || self.shown.cargo.is_some()
            || self.taking.is_some()
            || self.st.pill() == Pill::Shot
            // The card gives way to what has to be clicked.
            || self.st.cfg.bar.island && matches!(self.st.pill(), Pill::Due | Pill::Code)
    }
    /// The pill that has grown under the pointer stays until that has left it. And one that could not grow may do so now.
    fn swell(&mut self, n: usize) {
        let s = &self.screens[n];
        let id = s.m.id;
        let on = self.on_top_pill() == Some(n) && s.island(Island::Pill).zip(self.depth_from_top(s)).is_some_and(|(r, at)| crate::overlay::within(r, at));
        let barred = self.barred(n);
        if self.st.swollen.is_none_or(|w| w.monitor != id) {
            if on && !barred && matches!(self.grab, crate::input::Grab::None) && self.shown.menu.is_none() {
                self.after(Tick::Peek, 150);
            }
            return;
        }
        let held = !matches!(self.grab, crate::input::Grab::None) || self.shown.menu.as_ref().is_some_and(|p| p.monitor == id);
        let card = self.st.cfg.bar.island;
        let (stays, left) = crate::overlay::stays(crate::overlay::Touching { over: on, held, barred, card }, self.left, Instant::now());
        self.left = left;
        self.cancel(Tick::Swell);
        if !stays {
            self.st.swollen = None;
            self.dirty |= topic::PILL;
        } else if let Some(since) = left {
            self.at(Tick::Swell, since + crate::overlay::linger(card));
        } else {
            self.after(Tick::Swell, crate::overlay::WATCH);
        }
    }
    /// Is the pill at the top of that screen all there, or only a line?
    pub fn crowd(&mut self, n: usize) {
        self.swell(n);
        let s = &self.screens[n];
        let id = s.m.id;
        // Called back, it stays until the pointer has left it.
        if self.peek == Some(id) {
            let near = self.depth_from_top(s).is_some_and(|(x, y)| y < 80.0 && x.abs() < 220.0);
            if near {
                self.after(Tick::Look, 400);
            } else {
                self.peek = None;
            }
        }
        let st = &self.st;
        let used = st.swollen.is_some_and(|w| w.monitor == id)
            || self.ears.turn.is_some()
            || st.speaking.is_some()
            || st.confirm.is_some()
            || self.shown.panel.as_ref().is_some_and(|p| p.monitor == id)
            || self.shown.menu.as_ref().is_some_and(|p| p.monitor == id);
        let told = matches!(st.pill(), Pill::Volume | Pill::Mic | Pill::Toast | Pill::Shot | Pill::Code | Pill::Due);
        let thin = crate::overlay::thin(crate::overlay::Crowd { under: self.crowned.contains(&id), peeked: self.peek == Some(id), told, used });
        if self.screens[n].thin != thin {
            self.screens[n].thin = thin;
            self.dirty |= topic::VIEW;
        }
    }
    /// The pointer from the middle of the top edge of that screen, in units of the interface.
    fn depth_from_top(&self, s: &Overlay) -> Option<(f32, f32)> {
        let (x, y) = self.pointer();
        (util::monitor_at(x, y) == s.m.id).then(|| ((x - s.m.x - s.m.w / 2) as f32 / s.scale, (y - s.m.y) as f32 / s.scale))
    }
    /// Has the pill something to say that is worth coming out for? Over a video only the volume is, and an alarm that
    /// rings: nobody should have to look for the way to end it.
    fn news(&self, full: bool) -> bool {
        let (st, now) = (&self.st, Instant::now());
        let secs = Duration::from_secs(st.cfg.alerts.seconds as u64);
        // A code is offered for longer than anyone wants the pill in the way.
        let code = st.code.as_ref().is_some_and(|c| c.until > now && (c.copied || c.until - now + secs > CODE));
        let shot = st.shot.is_some_and(|s| s.until > now);
        let due = !st.due.is_empty();
        let soon = |t: Option<Instant>| t.is_some_and(|t| t > now);
        soon(st.volume_until) || due && self.rings() || !full && (shot || soon(st.toast.as_ref().map(|t| t.until)) || code || due || soon(st.mic_until))
    }
    /// Where the pointer is on the desktop. Automatic checks only pretend to have one.
    pub fn pointer(&self) -> (i32, i32) {
        if self.run.hands_off {
            self.last
        } else {
            util::cursor()
        }
    }
    /// How far the pointer is from the edge the bar is at, if it is on that screen.
    pub fn depth(&self, s: &Overlay) -> Option<i32> {
        let (x, y) = self.pointer();
        (util::monitor_at(x, y) == s.m.id).then_some(if self.st.cfg.bar.edge == Edge::Bottom { s.m.y + s.m.h - y } else { y - s.m.y })
    }
    /// Where along the bar the pointer is, if it is on that screen.
    fn along(&self, s: &Overlay) -> Option<f32> {
        let (x, y) = self.pointer();
        (util::monitor_at(x, y) == s.m.id).then(|| s.point(x - s.m.x, 0).0)
    }
    pub fn at_edge(&self, s: &Overlay) -> bool {
        self.depth(s).is_some_and(|d| (d as f32) <= (6.0 * s.scale).max(4.0))
    }
    fn near(&self, s: &Overlay) -> bool {
        self.depth(s).is_some_and(|d| (d as f32) < 80.0 * s.scale)
    }

    fn power(&mut self) {
        let b = power::battery();
        if b != self.st.battery {
            self.st.battery = b;
            self.dirty |= topic::POWER;
        }
        let Some(b) = b else { return };
        if b.plugged {
            if self.low.take().is_some_and(|(_, id)| self.row.line.gone(id)) {
                self.dirty |= topic::PILL | topic::NOTES;
            }
            return;
        }
        // Where nobody can see it, it waits for a later minute and then says what is left by then.
        if !self.visible || self.locked || self.game || self.screens.iter().all(|s| self.covered.contains(&s.m.id)) {
            return;
        }
        let Some(mark) = smooth_core::plug::low(b.percent, self.low.map(|l| l.0)) else { return };
        if let Some((title, body, _)) = crate::replies::battery(&self.st) {
            if let Some((_, id)) = self.low {
                self.row.line.gone(id);
            }
            self.say_as(Kind::Reminder, &title, &body, To::Sender, 0);
            self.low = Some((mark, self.row.line.last()));
        }
    }
    /// Give the time since the last look to the app that was in front, unless nobody was there.
    fn screen_time(&mut self) {
        let now = util::now();
        let secs = now - self.used.1;
        self.used.1 = now;
        if self.visible && (1..=300).contains(&secs) && util::idle_seconds() < 180 && !self.used.0.is_empty() {
            let id = self.used.0.clone();
            self.st.screen.add(self.st.today(), &id, secs);
            self.unsaved.screen = true;
            self.after(Tick::Save, 60_000);
            self.dirty |= topic::SCREEN;
        }
    }

    // Panels.

    pub fn panel(&self) -> Option<&What> {
        self.shown.panel.as_ref().map(|p| &p.what)
    }
    /// The screen to open something on when nobody said which.
    pub fn here(&self) -> isize {
        let (x, y) = util::cursor();
        let m = util::monitor_at(x, y);
        if self.screens.iter().any(|s| s.m.id == m) {
            m
        } else {
            self.st.monitor
        }
    }
    pub fn screen(&self, id: isize) -> Option<&Overlay> {
        self.screens.iter().find(|s| s.m.id == id)
    }

    /// Open a panel. `from`: what it belongs to; found out when not given.
    pub fn open(&mut self, what: What, monitor: Option<isize>, from: Option<Rect>) {
        self.clear_tray_menu();
        self.close_menu();
        self.cancel(Tick::Unhover);
        // A screen that has just lost its bar cannot show anything.
        let monitor = monitor.filter(|m| self.screen(*m).is_some()).unwrap_or_else(|| match &self.shown.panel {
            Some(p) => p.monitor,
            None => self.here(),
        });
        let island = match &what {
            What::Widget(i) => *i,
            What::Weather | What::Quick(_) => Island::Status,
            What::Windows(_) => Island::Apps,
            _ => Island::Pill,
        };
        let from = from.or_else(|| {
            let s = self.screen(monitor)?;
            let island = if island == Island::Status && s.island(island).is_none() { Island::Signs } else { island };
            s.island(island).or_else(|| s.island(Island::Pill))
        });
        let fresh = self.panel() != Some(&what);
        let was = std::mem::take(&mut self.soft);
        self.ears.meek = self.called(&what) || self.ears.unasked;
        if !self.ears.meek {
            self.stay();
        }
        self.shown.panel = Some(Panel { what: what.clone(), monitor, from: from.unwrap_or(rect(0.0, 0.0, 0.0, 0.0)) });
        self.passing = None;
        self.shown.tip = None;
        self.st.monitor = monitor;
        self.focus = None;
        self.set_field(None);
        if fresh {
            self.panel_left();
            self.switch_cursor = matches!(what, What::Switcher).then(|| self.pointer());
        }
        if fresh || was {
            self.prepare(&what);
        }
        self.dirty |= topic::VIEW;
        // Called by its name, it waits until something is said: somebody may be typing elsewhere.
        if what != What::Switcher && !self.ears.meek {
            self.take_keyboard(monitor);
        }
    }
    pub fn take_keyboard(&mut self, monitor: isize) {
        if self.run.hands_off {
            return;
        }
        if let Some(h) = self.screen(monitor).map(|s| s.input) {
            let front = wins::foreground();
            if front != h {
                if !self.screens.iter().any(|s| s.input == front) {
                    self.before = front;
                }
                win::focus(h);
            }
        }
    }
    /// Open by pointing: no keyboard, and it leaves with the pointer.
    pub fn open_soft(&mut self, what: What, monitor: isize, from: Rect) {
        self.shown.panel = Some(Panel { what, monitor, from });
        self.shown.tip = None;
        self.soft = true;
        self.ears.meek = false;
        self.dirty |= topic::VIEW;
    }
    /// Have ready what a panel is going to show.
    pub fn prepare(&mut self, w: &What) {
        let watch = matches!(w, What::Quick(Quick::Sound));
        let _ = self.to.audio.send(audio::Cmd::Watch(watch));
        match w {
            What::Start | What::Ask => {
                self.st.drafts.insert(Field::Search, TextBox::default());
                (self.st.results, self.st.selected) = (vec![], 0);
                self.set_field(Some(Field::Search));
                self.refresh_apps();
                if *w == What::Ask {
                    self.line_changed();
                    self.refresh_search();
                    self.pilot_shown();
                    self.look_held();
                    self.listen_at_once();
                } else if self.st.cfg.search.recent {
                    jobs::recent(&self.link);
                }
            }
            What::Clips => self.open_clips(),
            What::Home => {
                self.st.day = self.st.today();
                self.st.now = util::local_now();
            }
            What::Quick(q) => {
                self.st.mode = power::mode();
                self.st.plans = power::plans();
                let _ = self.to.light.send(power::Cmd::Refresh);
                match q {
                    Quick::Wifi | Quick::Bluetooth => {
                        self.forget_password();
                        self.after(Tick::Rescan, 0);
                    }
                    Quick::Main => {
                        let _ = self.to.net.send(net::Cmd::Refresh);
                    }
                    _ => {}
                }
            }
            What::Update if self.st.update.release.is_none() => self.look_for_update(),
            What::Widget(Island::Wallpaper) => jobs::wallpapers(&self.link),
            What::Widget(Island::Ai) => self.after(Tick::Limits, 0),
            What::Widget(Island::ScreenTime) => {
                self.st.screen_day = 0;
                self.screen_time();
            }
            What::Widget(Island::Memory | Island::Cpu | Island::Disk | Island::Network) => {
                self.st.top.clear();
                self.later(Tick::Stats, 0);
            }
            What::Settings(_) => {
                let c = &self.st.cfg;
                for (f, t) in [(Field::Name, &c.general.name), (Field::CallMe, &c.speech.call_me), (Field::Font, &c.look.font), (Field::Github, &c.feeds.github), (Field::Browser, &c.search.browser), (Field::WorkFolder, &c.ai.work_folder), (Field::ChatsFolder, &c.ai.chats_folder)] {
                    self.st.drafts.insert(f, TextBox::new(t));
                }
                self.st.autostart = crate::install::autostart();
                self.st.claude_ready = crate::install::claude_ready();
                self.look_held();
            }
            _ => {}
        }
    }
    /// Close what is open. `back`: return the keyboard to whoever had it.
    pub fn close(&mut self, back: bool) {
        self.clear_tray_menu();
        self.close_menu();
        self.shown.tip = None;
        let Some(p) = self.shown.panel.take() else { return };
        self.ears.meek = false;
        self.hush();
        self.panel_left();
        self.commit_field();
        self.set_field(None);
        self.forget_password();
        if matches!(p.what, What::Welcome(_)) && !self.st.cfg.general.welcomed {
            self.set(|c| c.general.welcomed = true);
        }
        let _ = self.to.audio.send(audio::Cmd::Watch(false));
        self.focus = None;
        self.soft = false;
        self.switch_cursor = None;
        self.dirty |= topic::VIEW;
        self.later(Tick::Trim, 5000);
        let mine = wins::foreground();
        if back && self.before != 0 && self.screens.iter().any(|s| s.input == mine) && wins::exists(self.before) {
            wins::activate(self.before);
        }
        self.before = 0;
    }
    pub fn forget_password(&mut self) {
        (self.st.wifi_ask, self.st.wifi_open) = (None, None);
        self.st.drafts.remove(&Field::WifiPassword);
    }
    pub fn close_menu(&mut self) {
        if self.shown.menu.take().is_some() {
            self.focus = None;
            self.dirty |= topic::VIEW;
        }
    }
    pub fn open_menu(&mut self, what: What, monitor: isize, x: f32, y: f32) {
        self.wait();
        self.stay();
        self.shown.tip = None;
        self.cancel(Tick::Tip);
        self.focus = None;
        self.shown.menu = Some(Panel { what, monitor, from: rect(x, y, 0.0, 0.0) });
        self.dirty |= topic::VIEW;
        if !self.run.hands_off {
            if let Some(h) = self.screen(monitor).map(|s| s.input) {
                if wins::foreground() != h {
                    self.before = wins::foreground();
                    win::focus(h);
                }
            }
        }
    }
    /// Whether this is already open, in any of its variants.
    pub fn is_open(&self, w: &What, monitor: isize) -> bool {
        self.shown.panel.as_ref().is_some_and(|p| p.monitor == monitor && (p.what == *w || matches!((&p.what, w), (What::Quick(_), What::Quick(_)))))
    }

    // Things that happen to the user.

    fn notes(&mut self, e: notify::Event) {
        match e {
            notify::Event::Denied => self.st.notes_denied = true,
            notify::Event::All(v, new) => {
                self.st.notes_denied = false;
                self.st.notes = v;
                // Pictures of people go when their messages do.
                let notes = &self.st.notes;
                self.st.icons.borrow_mut().retain(|k, _| k.strip_prefix(FACE).is_none_or(|p| notes.iter().any(|n| n.face.as_ref().is_some_and(|f| f.path == p))));
                let fresh: Vec<_> = self.st.notes.iter().filter(|n| new.contains(&n.id) && !self.st.cfg.alerts.muted.contains(&n.aumid)).cloned().collect();
                // What was dismissed in Windows does not have to be told any more.
                self.row.line.only(|s| s.what.note.id == 0 || notes.iter().any(|n| n.id == s.what.note.id));
                for n in fresh.into_iter().rev() {
                    self.toast(n);
                }
            }
        }
        self.dirty |= topic::NOTES;
    }
    pub fn quiet(&self) -> bool {
        self.st.cfg.alerts.do_not_disturb || self.st.timer.as_ref().is_some_and(|t| t.focus && t.paused.is_none())
    }
    /// Let the pill say what another program has to say.
    pub fn toast(&mut self, n: notify::Note) {
        // The same thing said twice: by a program and by the phone, or as a balloon that Windows
        // turns into a notification.
        let text = format!("{}\n{}", n.title, n.body);
        let again = self.said.0 == text && self.said.1.elapsed() < Duration::from_secs(4);
        self.said = (text, Instant::now());
        if again || self.told_by_shot(&n.aumid) {
            return;
        }
        // The agents of T3 Code are told about by `agents`, which knows the thread.
        if self.st.cfg.alerts.agents != Agents::Off && self.st.t3().is_some_and(|a| a.id == self.st.sender(&n)) {
            return;
        }
        let secs = Duration::from_secs(self.st.cfg.alerts.seconds as u64);
        // Claude writes about code and login pages all day and never sends one.
        let claude = from_claude(&n);
        // Which chat waits is told by `chat_news`. As long as somebody looks at the chats, this is the same once more.
        if claude && self.waiting(Tick::Claude) && (claude::named(&self.st.chats, &self.said.0) || self.row.line.find(|s| matches!(s.what.to, To::Chats(..))).is_some()) {
            return;
        }
        if self.st.cfg.alerts.codes && !claude {
            if let Some(d) = smooth_core::codes::find(&format!("{}\n{}", n.title, n.body)) {
                let from = if n.title.is_empty() { n.app.clone() } else { n.title.clone() };
                self.keep(StashKind::Code { code: d.clone(), from: from.clone() });
                self.st.code = Some(Code { digits: d, from, copied: false, until: Instant::now() + CODE });
                self.dirty |= topic::PILL;
                return;
            }
        }
        if self.st.cfg.alerts.in_pill && !self.quiet() {
            self.row.line.push(Kind::Other, secs, Message { note: n, to: To::Sender }, Instant::now());
            self.dirty |= topic::NOTES;
        }
    }
    /// A message of our own: the answer to something he has just done.
    pub fn say(&mut self, title: &str, body: &str) {
        self.say_as(Kind::Mine, title, body, To::Sender, 0);
    }
    /// The same, with somewhere for a click to lead, and so many seconds longer to do it.
    pub fn say_and(&mut self, title: &str, body: &str, to: To, longer: u64) {
        self.say_as(Kind::Offer, title, body, to, longer);
    }
    /// The same for what nobody has asked for. It waits for its turn.
    pub fn say_as(&mut self, kind: Kind, title: &str, body: &str, to: To, longer: u64) {
        self.say_for(kind, own_note(title, body), to, self.st.cfg.alerts.seconds as u64 + longer);
    }
    fn say_for(&mut self, kind: Kind, note: notify::Note, to: To, secs: u64) {
        crate::uia::announce(self, &format!("{} {}", note.title, note.body));
        self.row.line.push(kind, Duration::from_secs(secs), Message { note, to }, Instant::now());
        self.dirty |= topic::NOTES;
    }
    /// A tray app can only take focus for its menu if the foreground app grants it.
    pub fn begin_tray_menu(&mut self, input: isize, window: isize, pid: u32) {
        if pid == 0 || self.run.hands_off {
            return;
        }
        if wins::foreground() != input {
            win::focus(input);
        }
        self.tray_menu = Some(TrayMenu { window, pid, input, focus: MenuFocus::Waiting });
        self.after(Tick::TrayMenu, 500);
    }

    pub fn resume_tray_input(&mut self, input: isize) {
        if !self.run.hands_off && self.tray_menu.as_ref().is_some_and(|menu| menu.input == input) && wins::foreground() != input {
            win::focus(input);
        }
    }

    fn clear_tray_menu(&mut self) {
        self.tray_menu = None;
        self.cancel(Tick::TrayMenu);
    }

    fn tray_foreground(&mut self, settled: bool) {
        let Some(menu) = &mut self.tray_menu else { return };
        let front = wins::foreground();
        let foreground = if front == menu.input {
            Foreground::Panel
        } else if wins::pid(util::hwnd(front)) == menu.pid {
            Foreground::Owner
        } else {
            Foreground::Elsewhere
        };
        match menu.focus.change(foreground, settled, wins::exists(menu.window)) {
            tray_menu::Action::KeepWaiting => {}
            tray_menu::Action::TrackOwner => {
                menu.focus = MenuFocus::App;
                self.cancel(Tick::TrayMenu);
            }
            tray_menu::Action::WaitForExit => self.later(Tick::TrayMenu, 120),
            tray_menu::Action::Clear => self.clear_tray_menu(),
            tray_menu::Action::Close => self.close(false),
            tray_menu::Action::Restore => {
                let input = menu.input;
                self.clear_tray_menu();
                win::focus(input);
            }
        }
    }

    fn tray(&mut self, e: tray::Event) {
        match e {
            tray::Event::Icons(v) => {
                let mut icons = self.st.icons.borrow_mut();
                icons.retain(|k, _| !k.starts_with("tray:"));
                for (i, t) in v.iter().enumerate() {
                    let b = t.image.as_ref().map(|p| Bitmap::new(p.w, p.h, p.bgra.clone()));
                    icons.insert(format!("tray:{i}"), b);
                }
                drop(icons);
                self.st.tray = v;
                self.dirty |= topic::TRAY;
            }
            tray::Event::Balloon { hwnd, title, body } => {
                let exe = self.st.tray.iter().find(|i| i.hwnd == hwnd).and_then(|i| util::process_path(tray::owner_pid(i))).unwrap_or_default();
                let id = self.st.apps.iter().find(|a| a.target.eq_ignore_ascii_case(&exe)).map_or(exe, |a| a.id.clone());
                if !self.st.cfg.alerts.muted.contains(&id) {
                    let app = self.st.app_name(&id);
                    self.toast(notify::Note { id: 0, app, aumid: id, title, body, at: util::now(), face: None, link: None });
                }
            }
        }
    }
    /// Say when a limit is nearly used up, and when it is back.
    fn limits(&mut self) {
        let now = util::now();
        let seats = usage::seats(&self.st.cfg.ai, &self.st.accounts);
        let mut news = vec![];
        for (p, seat) in self.st.accounts.iter().zip(seats) {
            for w in &p.windows {
                let is = w.current(now);
                let was = self.used_up.insert((p.id.clone(), w.label.clone(), w.length), is.used);
                if let Some(t) = was.and_then(|was| usage::turn(was, is.used)).filter(|_| seat != Seat::Hidden) {
                    news.push((p.name.clone(), t, is));
                }
            }
        }
        if self.st.cfg.ai.warn && !self.quiet() {
            for (name, t, w) in news {
                let what = crate::views::widgets::window_name(&w);
                let limit = |used| crate::views::bar::limit(&self.st.cfg.ai, used);
                let (title, body) = match t {
                    Turn::NearlyOut if w.resets_at > now => (tr("limit nearly used up"), format!("{what}: {}, {} {}", limit(w.used), tr("resets in"), smooth_core::date::span(w.resets_at - now))),
                    Turn::NearlyOut => (tr("limit nearly used up"), format!("{what}: {}", limit(w.used))),
                    Turn::Fresh => (tr("limit is back"), what.to_string()),
                };
                // What was said about the same limit before is over.
                let about = format!("{name}: ");
                self.row.line.without(|s| s.what.note.title.starts_with(&about) && s.what.note.body.starts_with(&*what));
                self.say_as(Kind::Other, &(about + title), &body, To::Sender, 0);
            }
        }
    }
    /// Agents have moved on. What matters most is told, unless the user is looking at T3 Code anyway.
    fn agents(&mut self, now: Option<Vec<Agent>>) {
        let was = std::mem::replace(&mut self.st.agents, now);
        self.dirty |= topic::APPS | topic::PILL;
        let (Some(was), Some(now)) = (was, &self.st.agents) else { return };
        let mut news = smooth_core::agents::news(&was, now);
        news.retain(|a| a.phase.wanted(self.st.cfg.alerts.agents));
        let Some(a) = news.into_iter().max_by_key(|a| (a.phase.waits(), a.phase == Phase::Failed)).cloned() else { return };
        let app = self.st.t3().map_or(String::new(), |a| a.id.clone());
        let looking = !app.is_empty() && self.st.owner.get(&self.st.active) == Some(&app);
        if looking || self.quiet() {
            return;
        }
        let body = [crate::views::bar::doing(a.phase), a.project.as_str()].into_iter().filter(|t| !t.is_empty()).collect::<Vec<_>>().join(" · ");
        // What the same thread had to say before is over.
        let to = To::Thread(a.id);
        self.row.line.without(|s| s.what.to == to);
        let note = notify::Note { app: "T3 Code".into(), aumid: app, ..own_note(&a.title, &body) };
        self.say_for(Kind::Other, note, to, self.st.cfg.alerts.seconds as u64);
    }
    /// Show the chats of Claude as they are now.
    fn chats(&mut self, first: bool) {
        let now = claude::shown(self.chats.as_deref().unwrap_or_default(), util::now());
        if now == self.st.chats {
            return;
        }
        let was = std::mem::replace(&mut self.st.chats, now);
        // A sign of life alone changes nothing on the bar.
        if claude::count(&was) != claude::count(&self.st.chats) || self.panel() == Some(&What::Widget(Island::Claude)) {
            self.dirty |= topic::CLAUDE;
        }
        if claude::asks(&was, &self.st.chats) && !self.quiet() {
            for s in self.screens.iter_mut().filter(|s| s.side == Side::Here) {
                let _ = s.with(&self.st, self.motion, Slot::Bar(Island::Claude), |cx, s| s.page.poke(cx, crate::views::bar::MASCOT, Poke::Hop(LEAP)));
            }
        }
        if !first {
            self.chat_news(&was);
        }
    }
    /// Chats that have begun to wait since then, or have finished. Several are one message. Nothing is said while he is looking
    /// at Claude anyway. The names go into the pill and nowhere else.
    fn chat_news(&mut self, was: &[Chat]) {
        let (st, alerts) = (&self.st, &self.st.cfg.alerts);
        let news = claude::news(was, &st.chats);
        let app = st.apps.iter().find(|a| a.name == "Claude").map_or(String::new(), |a| a.id.clone());
        if news.is_empty() || !alerts.in_pill || alerts.muted.contains(&app) || self.quiet() || st.in_claude() {
            return;
        }
        let mut say = vec![];
        for done in [false, true].into_iter().take(1 + alerts.chats_done as usize) {
            if !news.iter().any(|c| claude::still(c, done)) {
                continue;
            }
            let before = match self.row.line.find(|s| matches!(s.what.to, To::Chats(_, d) if d == done)).map(|s| &s.what.to) {
                Some(To::Chats(ids, _)) => ids.as_slice(),
                _ => &[],
            };
            let about = claude::together(&st.chats, before, &news, done);
            say.push((crate::views::bar::chat_news(&about, done), To::Chats(about.iter().map(|c| c.id.clone()).collect(), done)));
        }
        for ((title, body), to) in say {
            // The one before is in it. What Claude itself has just said through Windows was the same.
            self.row.line.without(|s| matches!((&s.what.to, &to), (To::Chats(_, a), To::Chats(_, b)) if a == b) || s.what.to == To::Sender && from_claude(&s.what.note));
            let note = notify::Note { app: "Claude".into(), aumid: app.clone(), ..own_note(&title, &body) };
            self.say_for(Kind::Other, note, to, self.st.cfg.alerts.seconds as u64);
        }
    }

    // New versions.

    /// The first moments of this copy. If it is an update, or one that had to be taken back, that is worth a word.
    fn arrived(&mut self) {
        let kept = file("timer.json");
        let mut ended = None;
        if kept.exists() {
            // It stays on the disk until it is over: this copy may end without a word as well.
            let t: KeptTimer = store::load(&kept);
            self.st.timer = Timer::again(&t, util::now());
            if self.st.timer.is_none() {
                ended = t.ended(util::now()).map(util::to_local);
                self.keep_timer();
            }
        }
        let was = self.memory.clone();
        let own = Version::own();
        let news = self.memory.begin(own);
        if self.memory != was {
            crate::install::refresh();
            let _ = store::save(&crate::update::memory_file(), &self.memory);
        }
        // Whoever has just updated may ask at once what is new. Otherwise there is no hurry, and maybe no network yet.
        self.after(Tick::Update, if news == Some(News::Updated) { 1000 } else { 40_000 });
        self.keep_greeting();
        // By then the old copy has seen that this one is well.
        self.after(Tick::Clean, 40_000);
        let own = own.to_string();
        match news {
            Some(News::Updated) => self.say_and(&tr("Smooth is now {}").replace("{}", &own), tr("Click to see what is new"), To::Update, 6),
            Some(News::Failed(v)) => self.say_and(&tr("Smooth {} did not start").replace("{}", &v), &tr("So this is {} again").replace("{}", &own), To::Update, 6),
            None => {}
        }
        // Somebody may still be waiting for it, so of the two this is what he has to know.
        if let Some(at) = ended {
            self.say_ended(at);
        }
    }
    /// A timer ended then, and nobody could see it.
    pub fn say_ended(&mut self, at: i64) {
        let when = if smooth_core::date::Date::of(at) == self.st.today() { self.st.clock(at.rem_euclid(smooth_core::date::DAY) / 60) } else { self.st.day_and_time(at) };
        self.say_as(Kind::Reminder, tr("Time is up"), &tr("It ended at {}").replace("{}", &when), To::Sender, 0);
    }
    pub fn look_for_update(&mut self) {
        if !self.st.update.busy() {
            self.st.update.stage = Stage::Looking;
            self.dirty |= topic::UPDATE;
            crate::update::look(&self.link);
        }
    }
    fn newest(&mut self, a: Answer) {
        let u = &mut self.st.update;
        if u.busy() {
            return;
        }
        let asked = u.stage == Stage::Looking;
        u.stage = Stage::Rest;
        match a {
            Answer::Newest(r) => (u.release, u.looked) = (Some(r), Some(util::local_now())),
            Answer::Nothing => u.looked = Some(util::local_now()),
            Answer::Silence => {
                if asked {
                    u.stage = Stage::Failed(tr("GitHub does not answer").into());
                }
                self.later(Tick::Update, 30 * 60_000);
            }
        }
        self.dirty |= topic::UPDATE;
        // Told once for each version, and not while somebody wants quiet. A later look tells it then.
        let Some(v) = self.st.update.newer().map(|r| r.version) else { return };
        let looking = asked || matches!(self.panel(), Some(What::Update));
        if (looking || !self.quiet() && !self.game) && self.memory.tell(v) {
            let _ = store::save(&crate::update::memory_file(), &self.memory);
            if looking {
                return;
            }
            self.say_as(Kind::Other, &tr("Smooth {} is here").replace("{}", &v.to_string()), tr("Click to see what is new"), To::Update, 6);
        }
    }
    /// A timer goes on in the next copy, also where this one ended without a word. Without a timer there is nothing to keep.
    pub fn keep_timer(&self) {
        match &self.st.timer {
            Some(t) => drop(store::save(&file("timer.json"), &t.kept(util::now()))),
            None => drop(std::fs::remove_file(file("timer.json"))),
        }
    }

    fn timer_done(&mut self) {
        let Some(t) = self.st.timer.take() else { return };
        // What follows is over in a few seconds. A laptop that was asleep notices late that it ended.
        let unseen = self.unseen();
        // If nobody can see it, it stays on the disk until it was told: the bar or Windows may start again before that.
        if !unseen {
            self.keep_timer();
        }
        self.missed.ended(util::local_now() - t.ends.elapsed().as_secs() as i64, unseen);
        if !self.run.hands_off {
            beep();
        }
        let (title, len) = (if t.focus { tr("Focus is over") } else { tr("Time is up") }, smooth_core::date::exact(t.total));
        if unseen {
            // He is told when he is back, with the time at which it ended. Until then it can only be heard.
            crate::uia::announce(self, &format!("{title} {len}"));
        } else {
            self.say_as(Kind::Reminder, title, &len, To::Sender, 0);
        }
        self.dirty |= topic::TIMER;
        // A reminder may have waited for the end of the quiet time.
        self.alarm();
    }

    // Settings and files.

    /// Change the settings and do whatever follows from the change.
    pub fn set(&mut self, f: impl FnOnce(&mut Config)) {
        let was = self.st.cfg.clone();
        f(&mut self.st.cfg);
        self.st.cfg.repair();
        let now = self.st.cfg.clone();
        if was == now {
            return;
        }
        self.unsaved.config = true;
        self.after(Tick::Save, 400);
        smooth_core::who::set(now.ai.maker);
        self.mind.settings_changed(&was, &now);
        if was.evening != now.evening {
            self.evening();
        }
        if was.look != now.look || was.general.language != now.general.language {
            if was.look.font != now.look.font {
                self.gfx.shared.set_family(&now.look.font);
            }
            self.look();
            if was.look.glass != now.look.glass || was.look.theme != now.look.theme {
                self.wallpaper();
            }
            self.after(Tick::Restyle, 25);
        }
        // The dock is higher, and windows make room for it.
        let dock = |c: &Config| (c.bar.look == smooth_core::config::Dress::Dock).then_some(c.bar.float);
        if was.general.size != now.general.size || was.bar.edge != now.bar.edge || was.bar.pill_top != now.bar.pill_top || was.bar.signs_top != now.bar.signs_top || was.bar.all_screens != now.bar.all_screens || dock(&was) != dock(&now) {
            let open = self.shown.panel.clone();
            self.start_over();
            // Stay in the settings while trying things out.
            if let Some(p) = open {
                self.open(p.what, Some(p.monitor), None);
            }
        }
        let g = |c: &Config| {
            let g = &c.general;
            (g.replace_taskbar, g.win_key, g.alt_tab, g.media_keys, g.clips_key && c.feeds.clipboard, c.bar.reserve_space, c.bar.hide)
        };
        if was.look.behind != now.look.behind {
            self.reserve();
            self.look_around();
        }
        if g(&was) != g(&now) {
            self.take_over();
            self.look_around();
        }
        if !now.alerts.shots || !now.feeds.clipboard {
            self.drop_shot();
        }
        if was.weather.town != now.weather.town {
            self.st.weather = None;
            self.st.towns.clear();
            self.later(Tick::Weather, 0);
        }
        if was.feeds.calendars != now.feeds.calendars {
            self.st.events.clear();
            self.later(Tick::Calendars, 0);
        }
        if was.alerts != now.alerts {
            // A program that was silenced just now may still have something in the row.
            let a = &now.alerts;
            self.row.line.without(|s| !s.what.note.aumid.is_empty() && (!a.in_pill || a.muted.contains(&s.what.note.aumid)));
        }
        if was.alerts.agents != now.alerts.agents {
            self.after(Tick::Agents, 0);
        }
        if was.ai != now.ai {
            self.after(Tick::Limits, 0);
        }
        if was.ai.maker != now.ai.maker {
            // It waits for another name.
            self.new_names();
        }
        if (&was.speech, &was.general.name, was.search.wake) != (&now.speech, &now.general.name, now.search.wake) {
            self.keep_greeting();
        }
        if was.search.wake != now.search.wake {
            // The pill says so in words: a small sign alone was misunderstood.
            self.st.mic_until = Some(Instant::now() + Duration::from_secs(4));
        }
        if was.search.whatsapp && !now.search.whatsapp {
            self.stop_messages();
        }
        let flies = |c: &Config| c.ai.pilot && c.ai.brain;
        if flies(&was) && (!flies(&now) || was.ai.maker != now.ai.maker) {
            self.pilot_stop();
        }
        // What it was told at the start says whether it may give work inside programs back.
        if was.ai.brain && !now.ai.brain || was.ai.pilot != now.ai.pilot || was.home.pulse != now.home.pulse {
            self.forget_claude();
        }
        if was.ai.work && !now.ai.work {
            self.stop_all_work();
        }
        if now.general.updates && !was.general.updates {
            self.look_for_update();
        }
        if was.feeds.github != now.feeds.github {
            self.st.github.clear();
            self.later(Tick::Github, 0);
        }
        if was.bar.pins != now.bar.pins || was.bar.hidden_apps != now.bar.hidden_apps {
            self.windows();
        }
        if was.bar.pins != now.bar.pins || was.bar.start_pins != now.bar.start_pins {
            crate::search::pins_changed(&mut self.st);
        }
        if was.bar.icons != now.bar.icons || was.bar.magnify != now.bar.magnify || was.bar.look != now.bar.look {
            self.after(Tick::Restyle, 0);
        }
        self.dirty = topic::ALL;
    }

    pub fn save(&mut self) {
        let u = std::mem::take(&mut self.unsaved);
        let st = &self.st;
        let mut ok = true;
        if u.config {
            ok &= st.cfg.save(&file("config.toml")).is_ok();
        }
        if u.todos {
            ok &= store::save(&file("todos.json"), &st.todos).is_ok();
        }
        if u.reminders {
            ok &= store::save(&file("reminders.json"), &st.reminders).is_ok();
        }
        if u.own {
            ok &= store::save(&file("events.json"), &st.own).is_ok();
        }
        if u.stash {
            ok &= store::save(&file("stash.json"), &st.stash.kept()).is_ok();
        }
        if u.screen {
            ok &= store::save(&file("screen.json"), &st.screen).is_ok();
        }
        if !ok {
            // The disk may be full or busy; what is not written yet is not forgotten.
            self.unsaved = u;
            self.later(Tick::Save, 30_000);
        }
    }

    pub fn quit(&mut self) {
        self.pilot_stop();
        crate::guard::goodbye();
        self.quit = true;
    }
    fn leave(&mut self) {
        // Takes a mute of ours back.
        self.mic = None;
        smooth_platform::pilot::stop();
        // What follows can take seconds, and nobody sees any more that the microphone is open.
        smooth_platform::voice::stand_down();
        smooth_platform::voice::stop();
        smooth_platform::speak::hush();
        // That it is quiet now is not heard any more, so what plays is given back from here. Its thread ends with the program.
        self.quieter(false);
        audio::wait_raised(Duration::from_millis(300));
        smooth_platform::speak::cool();
        self.screen_time();
        self.keep_work();
        self.save();
        crate::clips::sweep(&self.st.stash.kept());
        // On a full disk, what has just gone made room for what could not be written. Does nothing if all is saved.
        self.save();
        audio::stop_listening();
        keys::stop();
        tray::stop();
        self.screens.clear();
        // Before the graphics card is let go, or the program ends with a crash.
        self.looks_close();
        self.bigger.pins = Default::default();
        crate::orb::forget();
        if !self.run.trial {
            wins::desktop_icons(true, false);
            taskbar::give_back(Duration::from_secs(2));
        }
    }

    // For the parts of the program that live in other files.

    pub fn link_host(&self) -> isize {
        self.host
    }
    /// Whose keyboard it was before a panel took it, or 0.
    pub fn before(&self) -> isize {
        self.before
    }
}

fn from_claude(n: &notify::Note) -> bool {
    [&n.app, &n.aumid].iter().any(|s| s.to_lowercase().contains("claude"))
}
fn own_note(title: &str, body: &str) -> notify::Note {
    notify::Note { id: 0, app: smooth_core::APP.into(), aumid: String::new(), title: title.into(), body: body.into(), at: util::now(), face: None, link: None }
}

/// The short sound of Windows for something one should know.
pub fn beep() {
    unsafe {
        let _ = windows::Win32::System::Diagnostics::Debug::MessageBeep(MB_ICONASTERISK);
    }
}

/// For tests: the text of one method, where it cannot be tried without a window.
#[cfg(test)]
pub fn body<'a>(code: &'a str, head: &str) -> &'a str {
    let from = code.find(head).unwrap_or_else(|| panic!("{head}"));
    &code[from..from + code[from..].find("\n    }").unwrap()]
}

/// Start the interface and stay in it until the end.
pub fn start(run: Run) -> Result<()> {
    unsafe { RoInitialize(RO_INIT_SINGLETHREADED)? };
    // Animations need it for as long as the thread runs.
    let _queue =
        unsafe { CreateDispatcherQueueController(DispatcherQueueOptions { dwSize: size_of::<DispatcherQueueOptions>() as u32, threadType: DQTYPE_THREAD_CURRENT, apartmentType: DQTAT_COM_STA })? };
    // For dragging things onto the bar.
    unsafe { windows::Win32::System::Ole::OleInitialize(None)? };
    App::new(run)?.main_loop();
    Ok(())
}
