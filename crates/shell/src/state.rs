//! Everything the interface can show, and everything it can ask for.
use smooth_compose::Bitmap;
use smooth_core::agents::{Agent, Phase};
use smooth_core::brain::By;
use smooth_core::claude::Chat;
use smooth_core::color::{Color, Palette};
use smooth_core::config::{Agents, Config, Island};
use smooth_core::date::Date;
use smooth_core::deed::Radio;
use smooth_core::edit::TextBox;
use smooth_core::feeds::{Town, Weather};
use smooth_core::i18n::tr;
use smooth_core::ics::Event;
use smooth_core::place::{Area, Move};
use smooth_core::release::{Release, Version};
use smooth_core::remind::Reminder;
use smooth_core::reply::Answer;
use smooth_core::stash::{Sort, Stash};
use smooth_core::store::{KeptTimer, OwnEvent, ScreenTime, Todo};
use smooth_core::tasks::Task;
use smooth_core::usage::Plan;
use smooth_core::when::When;
use smooth_platform as os;
use smooth_platform::brain::Trouble;
use smooth_platform::image::Pixels;
use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

/// Something that can be shown in a piece of glass.
#[derive(Clone, Debug, PartialEq)]
pub enum What {
    Island(Island),
    /// What is left of the pill at the top while a window lies under it.
    Line,
    Home,
    Start,
    /// "Good evening": say or type what to open.
    Ask,
    Code,
    /// What was copied, to choose from.
    Clips,
    /// The screenshot that was just taken.
    Shot,
    /// A new version, and what is new in it.
    Update,
    Switcher,
    Quick(Quick),
    Widget(Island),
    Weather,
    /// The windows of one app.
    Windows(String),
    /// One of them, taken from there by the pointer.
    Carried(isize),
    Menu(Menu),
    Tip(String),
    Settings(Page),
    Welcome(u8),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Quick {
    Main,
    Wifi,
    Bluetooth,
    Sound,
    Power,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Menu {
    App(String),
    StartApp(String),
    /// Asks first: many uninstallers do not.
    Uninstall(String),
    File(String),
    Bar,
    Power,
    /// The program that is on a call, and Windows' mute.
    Mic,
    /// A card on the desktop.
    Desk,
    Stash(u64),
    /// A program that may have nothing but its icon in the notification area.
    Tray(u32),
    /// Asks first: everything that is open goes.
    Leave(Session),
    /// Asks first: what was not saved is lost.
    End(String),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Page {
    General,
    Look,
    Bar,
    Home,
    Search,
    Alerts,
    Keys,
    Ai,
    Feeds,
    Privacy,
    About,
}
impl Page {
    pub const ALL: [Page; 11] = [Page::General, Page::Look, Page::Bar, Page::Home, Page::Search, Page::Alerts, Page::Keys, Page::Ai, Page::Feeds, Page::Privacy, Page::About];
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tab {
    #[default]
    Stash,
    Todo,
    Notes,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Field {
    Search,
    Todo,
    Agenda,
    Timer,
    WifiPassword,
    Town,
    Github,
    Calendar,
    /// A file or address with limits.
    Limits,
    Name,
    /// What the greeting calls him.
    CallMe,
    Font,
    Filter,
    /// The search in what was copied.
    Clips,
    /// The program for web pages, and the folders for the worker.
    Browser,
    WorkFolder,
    ChatsFolder,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Slide {
    Volume,
    Brightness(isize),
    App(String),
    Seek,
    Tint,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Session {
    Lock,
    Sleep,
    SignOut,
    Restart,
    ShutDown,
}

/// What waits for a yes: exactly what will happen, and the words for it.
#[derive(Clone)]
pub struct Confirm {
    pub acts: Vec<Act>,
    /// Said by the acts themselves (`acts::check::words`), all of it.
    pub title: String,
    /// How the order was heard: what a later round goes by, whatever the yes sounded like.
    pub by: smooth_core::brain::By,
    pub voice: Option<bool>,
    /// Whether a spoken yes counts. Only where a voice was learned; else it waits for Enter or a click.
    pub aloud: bool,
    /// The trial it came out of, so that the rounds do not begin again.
    pub prior: Option<crate::acts::check::Trial>,
    /// What of the same answer will not be done, as he is told it.
    pub left: Option<String>,
}

/// A change to the settings.
pub type Change = Rc<dyn Fn(&mut Config)>;

/// What happens when something is clicked.
#[derive(Clone)]
pub enum Act {
    None,
    Open(What),
    Toggle(What),
    Close,
    /// All windows out of the way, and back again.
    Desktop,
    App(String),
    Windows(String),
    Launch(String),
    /// Bring it forward, or start it. Never puts it away.
    Show(String),
    Admin(String),
    NewWindow(String),
    Pin(String),
    Unpin(String),
    StartPin(String, bool),
    Uninstall(String),
    HideApp(String),
    ChooseIcon(String),
    ResetIcon(String),
    CloseApp(String),
    EndTask(String),
    EndProcess(u32),
    Window(isize),
    CloseWindow(isize),
    Media(os::media::Cmd),
    Timer(i64),
    /// Several things that were asked for in one sentence, done in their order once the panel is gone. What switches something off or is sent is only among
    /// them after his yes (`acts::check::needs_yes`).
    Do(Vec<Act>),
    /// Make what plays go on, or stop.
    Playing(bool),
    /// Go on in Spotify, and open it where something else plays or nothing does.
    ResumeSpotify,
    /// The loudness in hundredths, a change of it, and silence.
    Volume(u8),
    Louder(i32),
    Muted(bool),
    /// A song, and where it is to be played.
    Play(String, smooth_core::deed::On),
    /// What plays, from its beginning.
    Replay,
    /// The brightness in hundredths, and a change of it.
    Bright(u8),
    Brighter(i32),
    /// Switch it on. Says so when Windows has really done it.
    RadioOn(Radio),
    RadioOff(Radio),
    /// Ask the program to close its windows, as `WM_CLOSE` does. It is never ended by force.
    AskClose(String),
    /// His yes to what is shown.
    Yes,
    /// Tick (`true`) or untick in his planner: the changes as Pulse takes them, and their names.
    Planner(bool, String, Vec<String>),
    /// Change his planner: something new, moved, gone, or the last change taken back.
    Planned(smooth_core::pulse::edit::Edits),
    /// One WhatsApp message. Doing it only asks; it is sent after his yes, see `whatsapp`.
    WhatsApp(smooth_core::whatsapp::Note),
    /// Open the list of what did not work, or throw it away.
    Missed(bool),
    /// Seconds more for the timer that runs.
    MoreTime(i64),
    /// What, when, and whether it is to wake somebody.
    Remind(String, When, bool),
    Todo(String, Date),
    /// It is taken away: by its cross, or taken back at once.
    ReminderGone(u64),
    /// The one in the pill was looked at.
    ReminderSeen(u64),
    /// "Talk now": opens the panel and listens, whatever else has the microphone, or stops.
    Talk,
    /// A picture of the screen, when our own panel is gone.
    Shot(Area),
    /// Move windows. The names in it are ids of apps. (`Window` goes to one window.)
    Arrange(Move),
    /// The memory file: open it, or clear it.
    Memory(bool),
    /// Let him hear the voice that was chosen.
    TryVoice,
    /// Send this sentence to the quick half of Claude, and show here what comes back.
    AskHere(String),
    /// Give the worker this job, stop that one, and that answer was looked at.
    Work(String),
    WorkStop(u32),
    WorkSeen(u32),
    /// Something to be done inside a program, see `pilot`.
    Pilot(crate::pilot::Wish),
    /// His yes to the question of the one with this number, and his no. The first only ever stands in `Confirm`.
    PilotYes(u32),
    PilotNo,
    /// What he answers, "go on", and the end of it.
    PilotSays(String),
    PilotGo,
    PilotStop,
    /// Which of his chats, and the words for it.
    Tell(String, String),
    /// One sentence for the memory.
    Keep(String),
    Focus,
    TimerPause,
    TimerStop,
    Tab(Tab),
    /// Another side of the card under the pointer.
    Card(CardTab),
    /// The download in the pill is put away. It goes on all the same.
    DownloadHide,
    /// Windows' own mute of the microphone.
    MicMute(bool),
    /// Everything away from the desktop, or back onto it: our cards and the icons of Windows.
    DeskClear(bool),
    /// Copy it and put it where the user was writing.
    Paste(u64),
    StashCopy(u64),
    StashPin(u64),
    StashDelete(u64),
    StashClear,
    Sort(Sort),
    /// Draw on a picture.
    Edit(String),
    TodoDone(usize),
    TodoDelete(usize),
    NoteOpen(u32),
    /// Show a thread of T3 Code.
    Agent(String),
    /// Bring the window of Claude to the front. All its chats are in there.
    Claude,
    /// Put one of the bigger looks on the screen.
    Look(crate::looks::Card),
    /// Ask him for the folder of his photos.
    ChoosePhotos,
    NoteDismiss(u32),
    NotesClear,
    CopyCode,
    Day(Date),
    Month,
    EventDelete(usize),
    Field(Field),
    Submit(Field),
    Slide(Slide),
    Result(usize),
    /// The microphone of Ask: open it, or close it.
    Listen,
    Session(Session),
    Wifi(bool),
    Bluetooth(bool),
    Connect(String, bool),
    Disconnect,
    /// Show what can be done with this network, or put it away.
    Network(String),
    /// By the name of its profile.
    AutoJoin(String, bool),
    Forget(String),
    Output(String),
    Mute,
    NextKeyboard,
    MuteApp(String, bool),
    Mode(os::power::Mode),
    Plan(u128),
    Tray(usize),
    TrayMenu(usize),
    Wallpaper(String),
    ScreenDay(i64),
    Url(String),
    Reveal(String),
    Copy(String),
    Town(Town),
    Set(Change),
    Autostart(bool),
    ClaudeSetup,
    Update,
    ColorPicker,
    Quit,
    RestartExplorer,
}

#[derive(Clone, Debug, PartialEq)]
pub enum IconRef {
    Glyph(char),
    App(String),
    File(String),
}

#[derive(Clone)]
pub struct Hit {
    pub title: String,
    pub sub: String,
    pub icon: IconRef,
    pub act: Act,
    pub kind: &'static str,
    /// Further things to do: glyph, name, action.
    pub more: Vec<(char, &'static str, Act)>,
    pub score: i32,
}

#[derive(Clone, Debug)]
pub struct Timer {
    pub total: i64,
    pub ends: Instant,
    pub paused: Option<Duration>,
    pub focus: bool,
}
impl Timer {
    pub fn left(&self) -> Duration {
        self.paused.unwrap_or_else(|| self.ends.saturating_duration_since(Instant::now()))
    }
    /// As it is written to the disk at this moment, in seconds since 1970.
    pub fn kept(&self, utc: i64) -> KeptTimer {
        KeptTimer { total: self.total, left: self.left().as_millis() as i64, at: utc, paused: self.paused.is_some(), focus: self.focus }
    }
    /// The one that was written there, if it is not over by now.
    pub fn again(k: &KeptTimer, utc: i64) -> Option<Timer> {
        let left = Duration::from_millis(k.now(utc)? as u64);
        Some(Timer { total: k.total, ends: Instant::now() + left, paused: k.paused.then_some(left), focus: k.focus })
    }
    /// So much longer, also while it rests. Never more than a day in all.
    pub fn more(&mut self, secs: i64) {
        let room = (smooth_core::date::DAY - self.left().as_secs() as i64).max(0);
        let secs = secs.clamp(0, room);
        let by = Duration::from_secs(secs as u64);
        self.total += secs;
        match &mut self.paused {
            Some(left) => *left += by,
            None => self.ends += by,
        }
    }
}

/// Something the pill says for a few seconds.
#[derive(Clone, Debug)]
pub struct Toast {
    /// Its number in the row, so that two that say the same are not one.
    pub no: u64,
    pub note: os::notify::Note,
    pub until: Instant,
    /// Where a click leads.
    pub to: To,
}
/// The same while it stands in the row.
#[derive(Clone, Debug)]
pub struct Message {
    pub note: os::notify::Note,
    pub to: To,
}
#[derive(Clone, Debug, PartialEq)]
pub enum To {
    /// Whoever sent it.
    Sender,
    /// A thread of T3 Code.
    Thread(String),
    Update,
    /// Takes back the reminder of that number.
    Undo(u64),
    /// Shows a file in its folder.
    File(String),
    /// The panel with the answer of that job.
    Work(u32),
    /// Hands the words to the chat of exactly this name.
    Tell(String, String),
    /// Claude, because these chats wait for him, or because they are done.
    Chats(Vec<String>, bool),
}

/// What the quick half of Claude is doing. `app` writes it, the rows of Ask are made from it, and only while the line still
/// says what was asked (`State::brain_said`).
#[derive(Clone, Debug, Default, PartialEq)]
pub enum Brain {
    #[default]
    Rest,
    /// Since when.
    Thinking(Instant),
    Answer {
        answer: Answer,
        /// Our own code has done what was in it, or there was nothing to do: only then may be shown what it says.
        done: bool,
    },
    Trouble(Trouble),
}
/// Something the worker does, or has done.
#[derive(Clone, Debug, PartialEq)]
pub struct Job {
    pub id: u32,
    /// In his words.
    pub said: String,
    pub since: Instant,
    /// What it is doing just now, ready for the screen. Empty: it waits behind another one.
    pub step: String,
    pub answer: Option<Result<String, Trouble>>,
    /// The answer was on the screen. Then it goes with the panel.
    pub seen: bool,
}
/// Why Claude has not answered, in words. For the screen it goes through `State::named`.
pub fn trouble(t: Trouble) -> &'static str {
    match t {
        Trouble::Missing => tr("Claude Code was not found on this computer"),
        Trouble::SignedOut => tr("Claude is signed out. Open a terminal and type: claude auth login"),
        Trouble::Offline => tr("There is no internet, so Claude cannot be asked"),
        Trouble::Limit => tr("The limit of your Claude account is reached"),
        Trouble::Slow => tr("Claude did not answer in time"),
        Trouble::Nonsense => tr("That answer made no sense, so nothing was done"),
        Trouble::Memory => tr("There is too little free memory for Claude right now"),
        Trouble::Stopped => tr("Stopped"),
        Trouble::Nobody => tr("Nothing was sent: no chat has that name, or several have"),
        Trouble::Changed => tr("It was sent, but not in your exact words. Look in that chat"),
        Trouble::Elsewhere => tr("It was sent, but to a chat with another name"),
        Trouble::Other => tr("Claude could not be asked"),
    }
}

/// What is known about new versions.
#[derive(Clone, Debug, Default)]
pub struct Update {
    /// The newest one, which may be the one that is running.
    pub release: Option<Release>,
    pub stage: Stage,
    /// When GitHub answered last, in local time.
    #[allow(dead_code)]
    pub looked: Option<i64>,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub enum Stage {
    #[default]
    Rest,
    Looking,
    Fetching(f32),
    /// In place; this copy is about to end.
    Ready,
    Failed(String),
}
impl Update {
    /// A version newer than this one.
    pub fn newer(&self) -> Option<&Release> {
        self.release.as_ref().filter(|r| r.version > Version::own())
    }
    pub fn busy(&self) -> bool {
        matches!(self.stage, Stage::Fetching(_) | Stage::Ready)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Code {
    pub digits: String,
    pub from: String,
    pub copied: bool,
    pub until: Instant,
}

/// A screenshot the pill has on offer.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shot {
    pub id: u64,
    pub until: Instant,
    /// Its picture is still on the way there.
    pub away: bool,
}

/// The pill at the top while the pointer is on it: it has grown, and the orb is what it shows first.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Swollen {
    pub monitor: isize,
    /// How large the picture of the orb is, in units of the interface.
    pub orb: f32,
}

/// A file that is on its way to the disk. `share`: how much of it is there, where the whole size is known.
/// Whoever watches the downloads fills `State::downloads`, and marks the pill as changed. The name is for the screen only.
#[derive(Clone, Debug, PartialEq)]
pub struct Download {
    pub name: String,
    pub share: Option<f32>,
}

/// Which side of the card under the pointer is on show.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CardTab {
    #[default]
    Music,
    Timer,
    Stash,
    Todo,
    Notes,
}

/// Which of the three the small island shows while music plays.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Turn {
    #[default]
    Tiny,
    Title,
    Greeting,
}

/// What the pill is showing while closed; the first that applies.
#[derive(Clone, Debug, PartialEq)]
pub enum Pill {
    /// Agents that wait or work, when there is nothing else to tell.
    Agents,
    Volume,
    /// The wake word was switched on or off just now.
    Mic,
    Toast,
    Shot,
    Code,
    /// A reminder whose time has come. Until it is clicked.
    Due,
    Timer,
    /// The worker, or its answer that nobody has looked at.
    Work,
    /// Something is being downloaded.
    Download { name: String, share: Option<f32> },
    Media,
    Next(usize),
    Idle,
}

/// What the microphone of Ask is doing.
#[derive(Clone, Debug, PartialEq)]
pub enum Ear {
    Off,
    Starting,
    On,
    /// It is still on, but what was said was none of the names. Whether the glass has grown for words by then.
    Missed(bool),
    /// It is closed again, and what is on the line may be what was said.
    Unsure,
    /// This is about to open.
    Got(String),
    NoMic,
    NoSpeech,
}

pub fn is_claude(w: &os::wins::Win) -> bool {
    w.exe.to_ascii_lowercase().ends_with(r"\claude.exe")
}

pub struct State {
    pub cfg: Config,
    pub look: os::util::SystemLook,
    pub pal: Palette,
    /// Taken from the wallpaper.
    pub accent: Color,
    /// Local time in seconds.
    pub now: i64,
    pub user: String,

    pub apps: Vec<os::apps::App>,
    pub wins: Vec<os::wins::Win>,
    /// Window → app id.
    pub owner: HashMap<isize, String>,
    pub names: HashMap<String, String>,
    pub active: isize,
    pub attention: HashSet<isize>,
    /// Programs that were started and have no window yet, and how long to wait for one.
    pub starting: Vec<(String, Instant)>,
    pub tasks: Vec<Task>,
    pub order: Vec<String>,
    pub taskbar_pins: Vec<String>,
    /// The same pins as Windows keeps them.
    pub shortcuts: Vec<smooth_core::tasks::Shortcut>,
    pub icons: RefCell<HashMap<String, Option<Rc<Bitmap>>>>,
    pub wanted: RefCell<HashSet<String>>,

    pub track: Option<os::media::Track>,
    pub cover: Option<(Arc<Pixels>, Rc<Bitmap>, Option<Color>)>,
    pub levels: [f32; os::audio::BANDS],
    pub sound: os::audio::Sound,
    pub net: os::net::Net,
    /// The language the keyboard writes; 0 when there is only one.
    pub keyboard: u16,
    pub battery: Option<os::power::Battery>,
    pub screens: Vec<os::power::Screen>,
    pub mode: Option<os::power::Mode>,
    /// Windows saves energy, whatever mode was chosen.
    pub saver: bool,
    pub plans: Vec<os::power::Plan>,
    pub in_use: os::privacy::InUse,
    pub ear: Ear,
    /// What is being said out loud at this moment.
    pub speaking: Option<String>,
    /// Only `App::crowd` and the timer it waits for write it.
    pub swollen: Option<Swollen>,
    pub downloads: Vec<Download>,
    /// The ring in the dock: around which program, what it shows, and what its name says besides.
    pub ring: Option<(String, crate::downloads::Ring, String)>,
    pub call: Option<crate::call::Call>,
    /// The names of those that were put away with the cross.
    pub put_away: Vec<String>,
    /// The side of the card under the pointer.
    pub card: CardTab,
    pub turn: Turn,
    /// When the song on show began, for the turns.
    pub turn_since: Instant,
    /// Today's blocks of study, for the line in the pill at the top and for what stands beside the orb.
    pub day_blocks: Vec<smooth_core::day::Block>,
    /// What was last read of his planner.
    pub plan: crate::planner::Plan,
    /// It understands any sentence, not only "open" and a name.
    pub free: bool,

    pub stats: os::stats::Stats,
    pub cpu: VecDeque<f32>,
    pub traffic: VecDeque<(f32, f32)>,
    pub top: Vec<os::stats::Process>,

    pub notes: Vec<os::notify::Note>,
    pub notes_denied: bool,
    /// The message in the pill, the first of the row. Only `App::next_message` writes it.
    pub toast: Option<Toast>,
    /// The threads of T3 Code, once they are known.
    pub agents: Option<Vec<Agent>>,
    /// The chats of Claude, in the order they are listed.
    pub chats: Vec<Chat>,
    pub code: Option<Code>,
    pub shot: Option<Shot>,
    pub volume_until: Option<Instant>,
    /// Until when the pill says whether it listens for its name.
    pub mic_until: Option<Instant>,
    pub tray: Vec<os::tray::Icon>,

    pub weather: Option<Weather>,
    pub towns: Vec<Town>,
    pub events: Vec<Event>,
    pub own: Vec<OwnEvent>,
    pub todos: Vec<Todo>,
    pub stash: Stash,
    pub screen: ScreenTime,
    pub accounts: Vec<Plan>,
    pub found: crate::jobs::Found,
    pub github: Vec<(Date, u8, u32)>,
    pub update: Update,
    pub wallpaper: Option<Rc<Bitmap>>,
    pub wallpapers: Vec<String>,
    pub recent: Vec<(String, String)>,
    pub timer: Option<Timer>,
    pub reminders: Vec<Reminder>,
    /// The ids of those that are in the pill now, the oldest first. They stay until they are clicked.
    pub due: Vec<u64>,
    pub brain: Brain,
    /// The sentence that `brain` is about, as it stands on the line, without spaces around it.
    pub brain_said: String,
    /// Shown and asked about, and not done before his yes.
    pub confirm: Option<Confirm>,
    /// It failed twice in a row, and is not asked before this moment.
    pub brain_rests: Option<Instant>,
    /// How the panel was opened that is open now.
    pub by: By,
    /// Whether the voice that was heard is his. Nobody checks that yet: `None`.
    pub voice: Option<bool>,
    /// The jobs of the worker, the oldest first.
    pub work: Vec<Job>,
    /// What is being done inside a program just now, and the last ones that are over.
    pub flight: Option<crate::pilot::Flight>,
    pub flown: std::collections::VecDeque<crate::pilot::Flown>,

    // The interface itself.
    pub tab: Tab,
    pub day: Date,
    pub month: bool,
    pub drafts: BTreeMap<Field, TextBox>,
    pub field: Option<Field>,
    pub results: Vec<Hit>,
    /// What the list of copied things shows, and which part of them.
    pub clips: Vec<u64>,
    pub sort: Sort,
    /// Which of them, in search, in that list and in the switcher.
    pub selected: usize,
    pub screen_day: i64,
    pub wifi_ask: Option<String>,
    /// The network whose choices are open.
    pub wifi_open: Option<String>,
    pub switch: Vec<isize>,
    /// How large those windows are, for their cards in depth.
    pub shapes: std::collections::HashMap<isize, (f32, f32)>,
    pub monitor: isize,
    /// The main screen; 0 until the screens are known.
    pub main_screen: isize,
    pub claude_ready: bool,
    /// The helper has shown on this laptop that it keeps its hands off everything, so it may be let into a program.
    pub held: bool,
    pub autostart: bool,
}

impl State {
    /// Today's to-dos: how many are ticked, and how many there are.
    pub fn done_today(&self) -> (usize, usize) {
        let today = self.today();
        let all = || self.todos.iter().filter(|t| t.day == today);
        (all().filter(|t| t.done).count(), all().count())
    }
    pub fn new(cfg: Config, look: os::util::SystemLook) -> State {
        let accent = smooth_core::color::rgb(0x4ade80);
        let now = os::util::local_now();
        State {
            pal: Palette::new(true, accent, cfg.look.tint),
            cfg,
            look,
            accent,
            now,
            user: String::new(),
            apps: vec![],
            wins: vec![],
            owner: Default::default(),
            names: Default::default(),
            active: 0,
            attention: Default::default(),
            starting: vec![],
            agents: None,
            chats: vec![],
            tasks: vec![],
            order: vec![],
            taskbar_pins: vec![],
            shortcuts: vec![],
            icons: Default::default(),
            wanted: Default::default(),
            track: None,
            cover: None,
            levels: Default::default(),
            sound: Default::default(),
            net: Default::default(),
            keyboard: 0,
            battery: None,
            screens: vec![],
            mode: None,
            saver: false,
            plans: vec![],
            in_use: Default::default(),
            ear: Ear::Off,
            speaking: None,
            swollen: None,
            downloads: vec![],
            ring: None,
            call: None,
            put_away: vec![],
            card: Default::default(),
            turn: Default::default(),
            turn_since: Instant::now(),
            day_blocks: vec![],
            plan: Default::default(),
            free: false,
            stats: Default::default(),
            cpu: Default::default(),
            traffic: Default::default(),
            top: vec![],
            notes: vec![],
            notes_denied: false,
            toast: None,
            code: None,
            shot: None,
            volume_until: None,
            mic_until: None,
            tray: vec![],
            weather: None,
            towns: vec![],
            events: vec![],
            own: vec![],
            todos: vec![],
            stash: Default::default(),
            screen: Default::default(),
            accounts: vec![],
            found: Default::default(),
            github: vec![],
            update: Update::default(),
            wallpaper: None,
            wallpapers: vec![],
            recent: vec![],
            timer: None,
            reminders: vec![],
            due: vec![],
            brain: Brain::Rest,
            brain_said: String::new(),
            confirm: None,
            brain_rests: None,
            by: By::Hand,
            voice: None,
            work: vec![],
            flight: None,
            flown: Default::default(),
            tab: Tab::Stash,
            day: Date::of(now),
            month: false,
            drafts: Default::default(),
            field: None,
            results: vec![],
            clips: vec![],
            sort: Sort::All,
            selected: 0,
            screen_day: 0,
            wifi_ask: None,
            wifi_open: None,
            switch: vec![],
            shapes: Default::default(),
            monitor: 0,
            main_screen: 0,
            claude_ready: false,
            held: false,
            autostart: false,
        }
    }
    pub fn today(&self) -> Date {
        Date::of(self.now)
    }
    pub fn h24(&self) -> bool {
        use smooth_core::config::Clock;
        match self.cfg.general.clock {
            Clock::Auto => self.look.h24,
            Clock::H24 => true,
            Clock::H12 => false,
        }
    }
    pub fn clock(&self, minutes: i64) -> String {
        smooth_core::date::clock(minutes, self.h24())
    }
    pub fn draft(&self, f: Field) -> &str {
        self.drafts.get(&f).map_or("", |t| t.text.as_str())
    }
    /// Which of the listed clips to begin with: the one copied last. Those kept for good stand above
    /// it. In a search the best is always the first.
    pub fn newest(&self) -> usize {
        let kept = |id: &u64| self.stash.get(*id).is_some_and(|i| i.pinned);
        self.clips.iter().position(|id| !kept(id)).filter(|_| self.draft(Field::Clips).trim().is_empty()).unwrap_or(0)
    }
    /// The picture for an app or file, or nothing yet; a missing one is asked for.
    pub fn icon(&self, key: &str) -> Option<Rc<Bitmap>> {
        let icons = self.icons.borrow();
        match icons.get(key) {
            Some(i) => i.clone(),
            None => {
                self.wanted.borrow_mut().insert(key.to_string());
                None
            }
        }
    }
    /// The app behind a notification. Some programs send theirs under a name of their own.
    pub fn sender(&self, n: &os::notify::Note) -> String {
        let (id, name) = (&n.aumid, &n.app);
        let under = |a: &str| id.strip_prefix(a).is_some_and(|r| r.starts_with('.'));
        let app = self.apps.iter().find(|a| a.id == *id).or_else(|| self.apps.iter().filter(|a| under(&a.id)).max_by_key(|a| a.id.len()));
        app.or_else(|| self.apps.iter().find(|a| !name.is_empty() && a.name == *name)).map_or(id, |a| &a.id).clone()
    }
    /// Headphones or a speaker that were not there before. Of several the one that is heard now.
    pub fn plugged_in<'a>(&self, now: &'a os::audio::Sound) -> Option<&'a str> {
        let new = smooth_core::plug::new(&self.sound.devices, &now.devices, |d| &d.id);
        new.into_iter().max_by_key(|d| (d.id == now.device, d.headphones)).map(|d| d.name.as_str())
    }
    /// A text about Claude as a helper, with the name of whoever helps here.
    pub fn named(&self, text: &str) -> String {
        self.cfg.ai.maker.named(text)
    }
    /// Claude's own window is in front.
    pub fn in_claude(&self) -> bool {
        self.wins.iter().any(|w| w.hwnd == self.active && is_claude(w))
    }
    pub fn app_name(&self, id: &str) -> String {
        if let Some(a) = self.app(id) {
            return a.name.clone();
        }
        self.names.get(id).cloned().unwrap_or_else(|| os::util::file_stem(id))
    }
    pub fn app(&self, id: &str) -> Option<&os::apps::App> {
        self.apps.iter().find(|a| a.id == id)
    }
    pub fn pins(&self) -> &[String] {
        self.cfg.bar.pins.as_deref().unwrap_or(&self.taskbar_pins)
    }
    pub fn pill(&self) -> Pill {
        let now = Instant::now();
        let toast = self.toast.as_ref().map(|t| t.until).filter(|t| *t > now);
        let shot = self.shot.map(|s| s.until).filter(|t| *t > now);
        if self.volume_until.is_some_and(|t| t > now) {
            Pill::Volume
        } else if self.mic_until.is_some_and(|t| t > now) {
            Pill::Mic
        } else if shot.is_some() && shot > toast {
            // Of these two whichever came last.
            Pill::Shot
        } else if toast.is_some() {
            Pill::Toast
        } else if self.code.as_ref().is_some_and(|c| c.until > now) {
            Pill::Code
        } else if self.flight.is_some() {
            // Its stop button is there for as long as it works.
            Pill::Work
        } else if !self.due.is_empty() {
            Pill::Due
        } else if self.timer.is_some() {
            Pill::Timer
        } else if self.job().is_some() {
            Pill::Work
        } else if let Some(d) = self.download() {
            d
        } else if self.track.as_ref().is_some_and(|t| t.playing) {
            Pill::Media
        } else if let Some(i) = self.next_event() {
            Pill::Next(i)
        } else if !self.busy_agents().is_empty() {
            Pill::Agents
        } else if self.track.is_some() {
            Pill::Media
        } else {
            Pill::Idle
        }
    }
    /// What the pill says about the downloads. Of several only their number: no share is made up for them together.
    pub fn download(&self) -> Option<Pill> {
        if self.downloads.iter().all(|d| self.put_away.contains(&d.name)) {
            return None;
        }
        match &self.downloads[..] {
            [] => None,
            [d] => Some(Pill::Download { name: d.name.clone(), share: d.share.map(|v| v.clamp(0.0, 1.0)) }),
            all => Some(Pill::Download { name: tr("{} downloads").replace("{}", &all.len().to_string()), share: None }),
        }
    }
    /// The job of the worker that the pill tells about: the one it is doing, or else the first whose answer nobody has
    /// looked at.
    pub fn job(&self) -> Option<&Job> {
        self.work.iter().find(|j| j.answer.is_none()).or_else(|| self.work.iter().find(|j| !j.seen))
    }
    /// T3 Code, if it is installed.
    pub fn t3(&self) -> Option<&os::apps::App> {
        self.apps.iter().find(|a| a.name.starts_with("T3 Code"))
    }
    /// The agents that wait for the user, or else those at work, if that is of interest.
    pub fn busy_agents(&self) -> Vec<&Agent> {
        let all = || self.agents.iter().flatten();
        let waiting: Vec<_> = all().filter(|a| a.phase.waits()).collect();
        if waiting.is_empty() && self.cfg.alerts.agents == Agents::All {
            all().filter(|a| a.phase == Phase::Working).collect()
        } else {
            waiting
        }
    }
    /// Is a program on its way that has nothing to show yet?
    pub fn starts(&self, t: &Task) -> bool {
        t.windows.is_empty() && self.starting.iter().any(|s| s.0 == t.id && s.1 > Instant::now())
    }
    /// Does a program want the user?
    pub fn alert(&self, t: &Task) -> bool {
        t.windows.iter().any(|w| self.attention.contains(w)) || !t.windows.is_empty() && self.t3().is_some_and(|a| a.id == t.id) && self.agents.iter().flatten().any(|a| a.phase.waits())
    }
    /// An event starting within the hour.
    fn next_event(&self) -> Option<usize> {
        self.events.iter().position(|e| !e.all_day && e.start >= self.now - 300 && e.start <= self.now + 3600)
    }
    /// Events of one day, own ones included, in order: start, end, title, place, index of an own event.
    pub fn agenda(&self, day: Date) -> Vec<(i64, i64, String, String, Option<usize>)> {
        let (a, b) = (day.at(0), day.add(1).at(0));
        let mut v: Vec<_> = self
            .events
            .iter()
            .filter(|e| e.start < b && e.end.max(e.start + 1) > a)
            .map(|e| (if e.all_day { a } else { e.start }, if e.all_day { b } else { e.end }, e.title.clone(), e.place.clone(), None))
            .collect();
        v.extend(self.own.iter().enumerate().filter(|(_, e)| e.start >= a && e.start < b).map(|(i, e)| (e.start, e.start, e.title.clone(), String::new(), Some(i))));
        v.sort_by(|a, b| a.0.cmp(&b.0).then(a.2.cmp(&b.2)));
        v
    }
    pub fn unread(&self) -> usize {
        self.notes.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_holiday_lasts_all_day() {
        let mut st = State::new(Config::default(), os::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, polish: false });
        let d = Date::new(2026, 12, 24);
        st.events = vec![Event { title: "Holiday".into(), place: String::new(), start: d.at(0), end: d.add(2).at(0), all_day: true }];
        for day in [d, d.add(1)] {
            let v = st.agenda(day);
            assert_eq!((v.len(), v[0].0, v[0].1), (1, day.at(0), day.add(1).at(0)));
        }
        assert!(st.agenda(d.add(2)).is_empty());
    }
    fn state() -> State {
        State::new(Config::default(), os::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, polish: false })
    }
    fn note() -> os::notify::Note {
        os::notify::Note { id: 0, app: String::new(), aumid: String::new(), title: String::new(), body: String::new(), at: 0, face: None, link: None }
    }
    /// Everything is there at once, and goes one after the other.
    #[test]
    fn the_pill_keeps_its_order() {
        let mut st = state();
        let soon = Instant::now() + Duration::from_secs(60);
        let track = |playing| os::media::Track {
            app: String::new(),
            title: "Song".into(),
            artist: String::new(),
            cover: None,
            playing,
            position: 0.0,
            duration: 0.0,
            at: Instant::now(),
            can_next: false,
            can_prev: false,
            can_seek: false,
            sources: 1,
        };
        (st.volume_until, st.mic_until) = (Some(soon), Some(soon));
        st.shot = Some(Shot { id: 1, until: soon + Duration::from_secs(1), away: false });
        st.toast = Some(Toast { no: 1, note: note(), until: soon, to: To::Sender });
        st.code = Some(Code { digits: "123456".into(), from: String::new(), copied: false, until: soon });
        st.due = vec![4];
        st.timer = Some(Timer { total: 60, ends: soon, paused: None, focus: false });
        st.work = vec![Job { id: 1, said: "x".into(), since: soon, step: String::new(), answer: None, seen: false }];
        st.track = Some(track(true));
        st.downloads = vec![Download { name: "map.zip".into(), share: Some(0.4) }];
        st.events = vec![Event { title: "Tea".into(), place: String::new(), start: st.now + 60, end: st.now + 120, all_day: false }];
        st.cfg.alerts.agents = Agents::All;
        st.agents = Some(vec![Agent { id: "1".into(), title: "Notes".into(), project: String::new(), run: String::new(), phase: Phase::Working }]);
        type Gone = fn(&mut State);
        let order: [(Pill, Gone); 14] = [
            (Pill::Volume, |s| s.volume_until = None),
            (Pill::Mic, |s| s.mic_until = None),
            (Pill::Shot, |s| s.shot = None),
            (Pill::Toast, |s| s.toast = None),
            (Pill::Code, |s| s.code = None),
            (Pill::Due, |s| s.due.clear()),
            (Pill::Timer, |s| s.timer = None),
            (Pill::Work, |s| s.work.clear()),
            (Pill::Download { name: "map.zip".into(), share: Some(0.4) }, |s| s.put_away = vec!["map.zip".into()]),
            (Pill::Media, |s| s.track.as_mut().unwrap().playing = false),
            (Pill::Next(0), |s| s.events.clear()),
            (Pill::Agents, |s| s.agents = None),
            (Pill::Media, |s| s.track = None),
            (Pill::Idle, |_| {}),
        ];
        for (want, gone) in order {
            assert_eq!(st.pill(), want);
            gone(&mut st);
        }
        // Of these two the last one goes first.
        st.toast = Some(Toast { no: 1, note: note(), until: soon + Duration::from_secs(9), to: To::Sender });
        st.shot = Some(Shot { id: 1, until: soon, away: false });
        assert_eq!(st.pill(), Pill::Toast);
    }
    #[test]
    fn a_timer_outlives_a_crash() {
        let path = std::env::temp_dir().join(format!("smooth-timer-{}.json", std::process::id()));
        let t = Timer { total: 600, ends: Instant::now() + Duration::from_secs(600), paused: None, focus: true };
        smooth_core::store::save(&path, &t.kept(1000)).unwrap();
        // The bar ends without a word, twice, and nobody writes anything in between.
        for (now, left) in [(1100, 500), (1590, 10)] {
            let k: KeptTimer = smooth_core::store::load(&path);
            let t = Timer::again(&k, now).unwrap();
            assert!((left - 1..=left).contains(&(t.left().as_secs() as i64)) && t.total == 600 && t.focus && t.paused.is_none());
        }
        let k: KeptTimer = smooth_core::store::load(&path);
        assert_eq!((Timer::again(&k, 1600).is_none(), k.ended(1600).map(|t| t.abs_diff(1600) <= 1)), (true, Some(true)));
        // One that rests goes on resting, for as long as it takes.
        let t = Timer { paused: Some(Duration::from_secs(90)), ..t };
        let t = Timer::again(&t.kept(1000), 900_000).unwrap();
        assert_eq!(t.paused, Some(Duration::from_secs(90)));
        let _ = std::fs::remove_file(&path);
        // Written down with every change, and taken away only when it is over.
        let acts = include_str!("acts.rs");
        assert!(acts.split("pub fn timer_changed").nth(1).unwrap().split("fn ").next().unwrap().contains("self.keep_timer();"));
        assert!(!acts.contains("st.timer = None"));
    }
    #[test]
    fn a_timer_can_get_more_time() {
        let mut t = Timer { total: 60, ends: Instant::now() + Duration::from_secs(60), paused: None, focus: false };
        t.more(300);
        assert!(t.total == 360 && (359..=360).contains(&t.left().as_secs()));
        t.paused = Some(t.left());
        t.more(60);
        assert!(t.total == 420 && (419..=420).contains(&t.left().as_secs()));
        t.more(-50);
        assert_eq!(t.total, 420, "less is not more");
        t.more(9 * smooth_core::date::DAY);
        assert!(t.left().as_secs() as i64 <= smooth_core::date::DAY + 1);
        t.more(60);
        assert!(t.left().as_secs() as i64 <= smooth_core::date::DAY + 1, "a day is a day");
    }
}
