//! Settings. One TOML file; anything missing or wrong falls back to its default.
use crate::color::Color;
use crate::feeds::Town;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::Path;

macro_rules! choice {
    ($(#[$m:meta])* $n:ident { $($v:ident),+ }) => {
        $(#[$m])*
        #[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
        #[serde(rename_all = "kebab-case")]
        pub enum $n { #[default] $($v),+ }
        impl $n { pub const ALL: &'static [$n] = &[$($n::$v),+]; }
    };
}

choice!(Edge { Bottom, Top });
choice!(
    /// When the bar leaves by itself.
    Hide { Never, Covered, Always }
);
choice!(
    /// Which limit of an account stands for all of them.
    Number { Fullest, Session, Week }
);
choice!(
    /// What the numbers and rings of the AI limits stand for.
    Count { Left, Used }
);
choice!(
    /// How much of the AI limits the bar shows: only rings, one inside the other, or also words.
    Detail { Rings, Numbers, Names }
);
choice!(
    /// Which news of the agents in T3 Code the pill tells: none, only when one cannot go on alone, or also when one is done.
    Agents { Off, Needed, All }
);
choice!(
    /// Where an AI account is shown.
    Seat { Bar, Panel, Hidden }
);
choice!(Glass { Live, Wallpaper, Solid });
choice!(
    /// The look of the bar: glass all along, or a green pill in the middle from which everything else steps back.
    Dress { Clear, Heart, Dock }
);
choice!(Theme { Dark, Light, Auto });
choice!(MotionStyle { Springy, Calm });
choice!(
    /// How Alt+Tab shows the windows. Without animations it is always the grid.
    SwitcherLook { Stack, Flow, Grid }
);
choice!(MotionSpeed { Normal, Relaxed, Snappy });
choice!(Clock { Auto, H24, H12 });
choice!(Units { Celsius, Fahrenheit });
choice!(Lang { Auto, En, Pl });
choice!(Size { Normal, Small, Large, Larger, ExtraSmall });
choice!(Engine { Google, DuckDuckGo, Bing, Brave });

impl Size {
    pub fn factor(self) -> f32 {
        match self {
            Size::ExtraSmall => 0.76,
            Size::Small => 0.88,
            Size::Normal => 1.0,
            Size::Large => 1.14,
            Size::Larger => 1.3,
        }
    }
}

impl Engine {
    pub fn url(self, q: &str) -> String {
        let base = match self {
            Engine::Google => "https://www.google.com/search?q=",
            Engine::DuckDuckGo => "https://duckduckgo.com/?q=",
            Engine::Bing => "https://www.bing.com/search?q=",
            Engine::Brave => "https://search.brave.com/search?q=",
        };
        format!("{base}{}", crate::search::encode(q))
    }
    pub fn name(self) -> &'static str {
        match self {
            Engine::Google => "Google",
            Engine::DuckDuckGo => "DuckDuckGo",
            Engine::Bing => "Bing",
            Engine::Brave => "Brave",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Island {
    Status,
    Pill,
    Apps,
    Memory,
    Cpu,
    Disk,
    Network,
    Ai,
    Github,
    ScreenTime,
    Wallpaper,
    /// The chats of Claude Code and of the Claude app. After the others, because they count on their places.
    Claude,
    /// The corner that shows the desktop. It has a place of its own and never stands in the row.
    Desktop,
    /// What Status falls apart into while the signs are at the top: the signs with the day up there, and the time, which
    /// takes the place of Status in the row. Neither is ever in the order that he can change.
    Signs,
    Clock,
}

impl Island {
    pub const ALL: &'static [Island] = &[
        Island::Status,
        Island::Pill,
        Island::Apps,
        Island::Memory,
        Island::Cpu,
        Island::Disk,
        Island::Network,
        Island::Ai,
        Island::Github,
        Island::ScreenTime,
        Island::Wallpaper,
        Island::Claude,
        Island::Desktop,
    ];
    /// The pill and the apps are the bar itself; the rest can be switched off.
    pub fn fixed(self) -> bool {
        matches!(self, Island::Pill | Island::Apps | Island::Status | Island::Desktop | Island::Signs | Island::Clock)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub general: General,
    pub look: Look,
    pub bar: Bar,
    pub home: Home,
    pub weather: WeatherCfg,
    pub search: SearchCfg,
    pub speech: Speech,
    pub alerts: Alerts,
    pub games: Games,
    pub feeds: Feeds,
    pub ai: Ai,
    pub looks: Looks,
    pub evening: Evening,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct General {
    pub language: Lang,
    pub name: String,
    pub size: Size,
    pub replace_taskbar: bool,
    pub win_key: bool,
    pub alt_tab: bool,
    pub media_keys: bool,
    /// Win+V opens our list of copied things.
    pub clips_key: bool,
    pub clock: Clock,
    pub week_starts_monday: bool,
    pub welcomed: bool,
    /// Ask GitHub for new versions.
    pub updates: bool,
}

/// What lies behind the bar while it keeps its place.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Behind {
    /// One dark strip, always the same.
    Dark,
    /// The colours of the window above go on, with a soft light.
    Apps,
    Wallpaper,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Look {
    pub theme: Theme,
    pub glass: Glass,
    /// 0.3 (clear) – 0.95 (nearly solid).
    pub tint: f32,
    /// `#rrggbb`; empty follows the wallpaper.
    pub accent: String,
    pub font: String,
    pub style: MotionStyle,
    pub alt_tab: SwitcherLook,
    pub speed: MotionSpeed,
    pub marquee: bool,
    pub album_colour: bool,
    /// What the strip kept free for the bar looks like.
    pub behind: Behind,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Bar {
    pub edge: Edge,
    /// The pill leaves the bar and stands alone at the top of the main screen.
    pub pill_top: bool,
    /// The pill at the top is tiny with music, and opens into a card under the pointer.
    pub island: bool,
    /// With that, and with the dock: a strip at the top that windows leave free, with the pill in the middle and the signs
    /// at its right end. Only the time stays in the bar.
    pub signs_top: bool,
    pub look: Dress,
    pub order: Vec<Island>,
    pub all_screens: bool,
    pub hide: Hide,
    /// Only while the bar never hides.
    pub reserve_space: bool,
    /// With the dock: windows that fill the screen float over the wallpaper, with round corners.
    pub float: bool,
    pub magnify: bool,
    /// A ring around the browser in the dock while it downloads.
    pub download_ring: bool,
    /// A light beside the microphone sign while a program is on a call.
    pub mic_light: bool,
    pub labels: bool,
    /// App ids. `None` until the first change: then the taskbar's own pins are used.
    pub pins: Option<Vec<String>>,
    pub hidden_apps: Vec<String>,
    pub icons: BTreeMap<String, String>,
    pub start_pins: Option<Vec<String>>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Home {
    pub media: bool,
    pub timer: bool,
    pub stash: bool,
    pub todo: bool,
    pub notifications: bool,
    pub calendar: bool,
    pub focus_minutes: i64,
    /// His own planner (Pulse): its questions are answered here, and today's blocks stand in the pill at the top.
    pub pulse: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct WeatherCfg {
    pub town: Option<Town>,
    pub units: Units,
}

/// His wallpaper in the light of the hour: his own picture by day, and the same one at sunset and at night.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Evening {
    pub on: bool,
    /// Full paths. While one of them is missing nothing happens.
    pub day: String,
    pub sunset: String,
    pub night: String,
}
impl Evening {
    pub fn pictures(&self) -> [&str; 3] {
        [&self.day, &self.sunset, &self.night]
    }
    pub fn ready(&self) -> bool {
        self.pictures().iter().all(|p| !p.is_empty())
    }
}

/// The bigger looks. Every one of them is off until he turns it on.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Looks {
    /// The orb over the whole screen while it listens or speaks, after its name was said.
    pub orb: bool,
    /// A card with the next hours when the weather is asked for. Only with a town.
    pub weather: bool,
    /// His photos out of `photos`. Nothing is read until a folder is chosen.
    pub slideshow: bool,
    pub photos: String,
    /// A planet that grows with the study blocks of the day.
    pub planet: bool,
    /// The planet and the weather card stay on the desktop, below every window.
    pub desktop: bool,
    /// Today's study blocks and his to-dos as a list on the desktop.
    pub todo: bool,
    /// After so many minutes without the mouse or a key the away screen comes; 0 for never.
    pub away: u32,
    /// How far he pulled the cards on the desktop down from where they begin, in units.
    pub down: u32,
    /// Nothing is on the desktop: no cards of ours and no icons of Windows, until he wants them back.
    pub clear: bool,
}
/// Work inside programs and WhatsApp messages. With `false` here neither can be switched on, and the settings show neither.
pub const HANDS: bool = true;

/// What is new is off in a file that does not have it, so an update changes no look and no habit. What a new installation
/// begins with is written into its file by the setup.
impl Default for Looks {
    fn default() -> Self {
        Looks { orb: false, weather: false, slideshow: false, photos: String::new(), planet: false, desktop: false, todo: false, away: 0, down: 0, clear: false }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SearchCfg {
    pub engine: Engine,
    pub files: bool,
    pub recent: bool,
    /// Every app below the pins in Start; without it the search still finds them.
    pub all_apps: bool,
    /// "Hey Claude" opens Ask. The microphone is open all the time then, so this is never on by itself.
    pub wake: bool,
    /// The name of the program that web pages open in; empty: the one that Windows uses.
    pub browser: String,
    /// "Open WhatsApp and tell ...": one message to one person, after his yes. Off until he switches it on.
    pub whatsapp: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Alerts {
    pub do_not_disturb: bool,
    pub in_pill: bool,
    pub codes: bool,
    pub seconds: u32,
    pub agents: Agents,
    /// The pill also tells that a chat of Claude has finished, not only that one waits.
    pub chats_done: bool,
    /// Screenshots wait in the pill for a moment, to be dragged somewhere.
    pub shots: bool,
    pub muted: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Games {
    pub step_aside: bool,
    pub exes: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Feeds {
    pub github: String,
    pub calendars: Vec<String>,
    pub clipboard: bool,
}

/// Who helps: Claude Code of Anthropic, or the Antigravity CLI of Google with Gemini.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Maker {
    #[default]
    Claude,
    Gemini,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Ai {
    /// Read what T3 Code knows.
    pub t3: bool,
    pub codex: bool,
    /// Files and https addresses with numbers of one's own.
    pub sources: Vec<String>,
    pub number: Number,
    pub count: Count,
    pub detail: Detail,
    pub warn: bool,
    /// By account. For the others see `usage::seats`.
    pub accounts: BTreeMap<String, Seat>,
    /// Whose helper it is: its name, the word it is called by, and the program that is asked.
    pub maker: Maker,
    /// Sentences this laptop does not understand may go to Claude.
    pub brain: bool,
    /// With Gemini and no learned voice: a question heard behind the name goes out without Enter, whoever said it. See
    /// `brain::anyone`.
    pub anyone: bool,
    /// Claude may work on jobs of minutes. Only with a `work_folder`.
    pub work: bool,
    /// The `claude.exe` to use; empty: look for it.
    pub brain_path: String,
    pub brain_model: String,
    /// How hard the quick half thinks: low, medium, high, xhigh or max. Anything else is low.
    pub brain_effort: String,
    pub work_model: String,
    /// The helper may work inside programs (`pilot`). What it may do there is not decided by a setting, and neither is that every
    /// step waits for Enter or a click.
    pub pilot: bool,
    pub pilot_model: String,
    /// What did not work is written down in `missed.txt`.
    pub missed: bool,
    /// The folder the worker may read in.
    pub work_folder: String,
    /// Where the past chats lie; empty: they are not looked at.
    pub chats_folder: String,
}

impl Default for General {
    fn default() -> Self {
        Self {
            language: Lang::Auto,
            name: String::new(),
            size: Size::Normal,
            replace_taskbar: true,
            win_key: true,
            alt_tab: true,
            media_keys: true,
            clips_key: true,
            clock: Clock::Auto,
            week_starts_monday: true,
            welcomed: false,
            // Our own build never replaces itself. See OUR-CHANGES.md.
            updates: false,
        }
    }
}
impl Default for Look {
    fn default() -> Self {
        Self {
            theme: Theme::Auto,
            // The wallpaper shines through whatever lies in between, so the bar always looks the same.
            glass: Glass::Wallpaper,
            tint: 0.48,
            accent: String::new(),
            font: String::new(),
            style: MotionStyle::Springy,
            alt_tab: SwitcherLook::Grid,
            speed: MotionSpeed::Normal,
            marquee: true,
            album_colour: true,
            behind: Behind::Dark,
        }
    }
}
impl Default for Bar {
    fn default() -> Self {
        use Island::*;
        Self {
            edge: Edge::Bottom,
            pill_top: false,
            island: false,
            signs_top: false,
            look: Dress::Clear,
            order: vec![Cpu, Status, Pill, Apps, Claude],
            all_screens: true,
            hide: Hide::Never,
            reserve_space: true,
            float: true,
            magnify: true,
            download_ring: false,
            mic_light: false,
            labels: true,
            pins: None,
            hidden_apps: vec![],
            icons: BTreeMap::new(),
            start_pins: None,
        }
    }
}
impl Default for Home {
    fn default() -> Self {
        Self { media: true, timer: true, stash: true, todo: true, notifications: true, calendar: true, focus_minutes: 25, pulse: false }
    }
}
impl Default for WeatherCfg {
    fn default() -> Self {
        Self { town: None, units: Units::Celsius }
    }
}
impl Default for SearchCfg {
    fn default() -> Self {
        Self { engine: Engine::Google, files: true, recent: true, all_apps: true, wake: false, browser: String::new(), whatsapp: false }
    }
}
/// Answers out loud. Off in a new installation, and then with the voices of Windows, where nothing leaves the laptop.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Speech {
    pub on: bool,
    /// The voices of Microsoft's speech service: the sentence goes there.
    pub natural: bool,
    pub voice: String,
    pub voice_ar: String,
    /// Percent and hertz, as in `platform::speak::How`.
    pub rate: i32,
    pub pitch: i32,
    /// Whoever only says the name and waits is asked what it can do.
    pub greet: bool,
    /// The name in that greeting. Empty: the first of `general.name` that is not a title.
    pub call_me: String,
    /// After a spoken reply the microphone stays open for a moment, without the wake word, for his voice only.
    pub follow_up: bool,
}
impl Default for Speech {
    fn default() -> Self {
        // Ava, for both languages: it speaks Arabic too.
        Self { on: false, natural: false, voice: "en-US-AvaMultilingualNeural".into(), voice_ar: "en-US-AvaMultilingualNeural".into(), rate: 4, pitch: 0, greet: true, call_me: String::new(), follow_up: true }
    }
}
impl Default for Alerts {
    fn default() -> Self {
        Self { do_not_disturb: false, in_pill: true, codes: true, seconds: 6, agents: Agents::Off, chats_done: false, shots: true, muted: vec![] }
    }
}
impl Default for Games {
    fn default() -> Self {
        // Minecraft: Java and the one from the Store.
        Self { step_aside: true, exes: ["javaw.exe", "java.exe", "minecraft.windows.exe"].map(String::from).to_vec() }
    }
}
impl Default for Feeds {
    fn default() -> Self {
        Self { github: String::new(), calendars: vec![], clipboard: true }
    }
}

impl Default for Ai {
    fn default() -> Self {
        Self {
            t3: true,
            codex: true,
            sources: vec![],
            number: Number::Fullest,
            count: Count::Left,
            detail: Detail::Rings,
            warn: true,
            accounts: BTreeMap::new(),
            maker: Maker::Claude,
            brain: false,
            anyone: false,
            work: false,
            brain_path: String::new(),
            brain_model: "sonnet".into(),
            brain_effort: "low".into(),
            work_model: "sonnet".into(),
            pilot: false,
            pilot_model: "sonnet".into(),
            missed: true,
            work_folder: String::new(),
            chats_folder: String::new(),
        }
    }
}
impl Ai {
    /// What to show for a limit of which this share, 0–1, is used.
    pub fn shown(&self, used: f32) -> f32 {
        match self.count {
            Count::Left => 1.0 - used,
            Count::Used => used,
        }
    }
}
impl Config {
    /// One bad value must not throw away the whole file, so each section is read on its own.
    pub fn parse(text: &str) -> Config {
        let Ok(t) = text.parse::<toml::Table>() else { return Config::default() };
        fn section<T: for<'a> Deserialize<'a> + Default + Serialize>(t: &toml::Table, k: &str) -> T {
            let Some(v) = t.get(k) else { return T::default() };
            if let Ok(x) = v.clone().try_into() {
                return x;
            }
            // Drop the keys that do not parse, keep the rest.
            let mut good = toml::Table::new();
            for (key, val) in v.as_table().into_iter().flatten() {
                let mut one = toml::Table::new();
                one.insert(key.clone(), val.clone());
                if toml::Value::Table(one).try_into::<T>().is_ok() {
                    good.insert(key.clone(), val.clone());
                }
            }
            toml::Value::Table(good).try_into().unwrap_or_default()
        }
        let mut c = Config {
            general: section(&t, "general"),
            look: section(&t, "look"),
            bar: section(&t, "bar"),
            home: section(&t, "home"),
            weather: section(&t, "weather"),
            search: section(&t, "search"),
            speech: section(&t, "speech"),
            alerts: section(&t, "alerts"),
            games: section(&t, "games"),
            feeds: section(&t, "feeds"),
            ai: section(&t, "ai"),
            looks: section(&t, "looks"),
            evening: section(&t, "evening"),
        };
        // A file from before `brain_effort` holds the old defaults as if he had chosen them.
        if t.get("ai").and_then(|a| a.as_table()).is_some_and(|a| !a.contains_key("brain_effort")) {
            c.new_defaults();
        }
        c.repair();
        c
    }
    /// What was a default then becomes the default of now. Whatever he has changed stays.
    fn new_defaults(&mut self) {
        let (ai, speech) = (Ai::default(), Speech::default());
        if self.ai.brain_model == "haiku" {
            self.ai.brain_model = ai.brain_model;
        }
        if self.speech.voice == "en-GB-RyanNeural" {
            self.speech.voice = speech.voice;
        }
        if self.speech.voice_ar == "ar-EG-ShakirNeural" {
            self.speech.voice_ar = speech.voice_ar;
        }
        if self.speech.rate == -8 {
            self.speech.rate = speech.rate;
        }
        if self.speech.pitch == -12 {
            self.speech.pitch = speech.pitch;
        }
    }
    pub fn repair(&mut self) {
        let mut seen = std::collections::HashSet::new();
        self.bar.order.retain(|i| !matches!(i, Island::Desktop | Island::Signs | Island::Clock) && seen.insert(*i));
        for (must, at) in [(Island::Pill, self.bar.order.len() / 2), (Island::Status, 0), (Island::Apps, usize::MAX)] {
            if !self.bar.order.contains(&must) {
                self.bar.order.insert(at.min(self.bar.order.len()), must);
            }
        }
        self.ai.pilot &= HANDS;
        self.search.whatsapp &= HANDS;
        self.look.tint = if self.look.tint.is_finite() { self.look.tint.clamp(0.3, 0.95) } else { 0.48 };
        if !self.look.accent.is_empty() && Color::parse(&self.look.accent).is_none() {
            self.look.accent.clear();
        }
        self.alerts.seconds = self.alerts.seconds.clamp(2, 60);
        self.home.focus_minutes = self.home.focus_minutes.clamp(1, 240);
    }
    pub fn load(path: &Path) -> Config {
        let Some(t) = crate::store::read(path) else { return Config::default() };
        if t.parse::<toml::Table>().is_err() {
            // A slip made by hand would otherwise be lost for good with the next change.
            let _ = std::fs::copy(path, path.with_extension("broken.toml"));
        }
        Config::parse(&t)
    }
    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        let text = toml::to_string_pretty(self).map_err(std::io::Error::other)?;
        crate::store::write_atomic(path, text.as_bytes())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn round_trip() {
        let mut c = Config::default();
        c.bar.icons.insert("app".into(), "C:\\x.png".into());
        c.weather.town = Some(Town { name: "Łódź".into(), region: "PL".into(), lat: 51.7, lon: 19.4 });
        c.bar.pins = Some(vec!["a".into()]);
        c.looks = Looks { orb: true, weather: true, slideshow: true, photos: "D:/Photos".into(), planet: true, desktop: true, todo: false, away: 0, down: 90, clear: true };
        assert_eq!(Config::parse(&toml::to_string_pretty(&c).unwrap()), c);
    }
    #[test]
    fn one_bad_value_costs_one_value() {
        let c = Config::parse("[look]\ntint = \"lots\"\nglass = \"solid\"\n[general]\nname = \"Ola\"\nsize = \"gigantic\"\n[bar]\norder = [\"cpu\", \"cpu\"]\n");
        assert_eq!((c.look.glass, c.look.tint, c.general.name.as_str(), c.general.size), (Glass::Solid, 0.48, "Ola", Size::Normal));
        for must in [Island::Pill, Island::Apps, Island::Status] {
            assert_eq!(c.bar.order.iter().filter(|i| **i == must).count(), 1);
        }
        assert_eq!(Config::parse("not toml ["), Config::default());
    }
    #[test]
    fn a_look_nobody_knows_is_the_usual_one() {
        let look = |s: &str| Config::parse(&format!("[bar]\n{s}\nmagnify = false\n")).bar;
        for (written, meant) in [("", Dress::Clear), ("look = \"clear\"", Dress::Clear), ("look = \"heart\"", Dress::Heart), ("look = \"dock\"", Dress::Dock), ("look = \"tiles\"", Dress::Clear), ("look = 3", Dress::Clear)] {
            assert_eq!((look(written).look, look(written).magnify), (meant, false), "{written}");
        }
    }
    /// The file of the version before knows none of these. Whoever updates sees what was there before.
    #[test]
    fn an_older_file_keeps_its_look_and_gets_no_hands() {
        let old = Config::parse("[general]\nname = \"Ola\"\n[look]\ntint = 0.6\n[bar]\npill_top = true\nlook = \"dock\"\n[looks]\nplanet = true\n[search]\nwake = true\n[ai]\nmaker = \"gemini\"\nbrain = true\nanyone = true\n[home]\ntodo = true\n");
        assert_eq!(old.look.alt_tab, SwitcherLook::Grid);
        assert!(!old.bar.island && !old.bar.signs_top && !old.bar.download_ring && !old.bar.mic_light);
        assert!(!old.looks.desktop && !old.looks.todo && old.looks.away == 0 && !old.looks.clear && !old.evening.on);
        assert!(!old.ai.pilot && !old.search.whatsapp && !old.home.pulse);
        assert!(old.bar.pill_top && old.looks.planet && old.search.wake && old.ai.brain && old.ai.anyone && old.look.tint == 0.6);
        // Switched on by hand they are kept, as long as this build has them at all.
        let on = Config::parse("[ai]\npilot = true\n[search]\nwhatsapp = true\n");
        assert_eq!((on.ai.pilot, on.search.whatsapp), (HANDS, HANDS));
    }
    #[test]
    fn limits_count_down_unless_told_otherwise() {
        let ai = |s: &str| Config::parse(s).ai;
        assert_eq!((ai("").shown(0.25), ai("[ai]\ncount = \"used\"\n").shown(0.25)), (0.75, 0.25));
    }
    #[test]
    fn nothing_goes_to_claude_until_it_is_switched_on() {
        let mut c = Config::parse("[search]\nwake = true\n[ai]\nwarn = false\n");
        assert!(!c.ai.brain && !c.ai.anyone && !c.ai.work && c.ai.work_folder.is_empty() && c.search.browser.is_empty() && !c.search.whatsapp);
        assert_eq!((c.ai.brain_model.as_str(), c.ai.work_model.as_str(), c.ai.brain_effort.as_str(), c.ai.missed), ("sonnet", "sonnet", "low", true));
        assert_eq!((c.speech.voice.as_str(), c.speech.voice_ar.as_str(), c.speech.rate, c.speech.pitch, c.speech.follow_up), ("en-US-AvaMultilingualNeural", "en-US-AvaMultilingualNeural", 4, 0, true));
        // What stands behind the accounts in the file is not lost.
        c.ai.accounts.insert("work".into(), Seat::Panel);
        c.ai.brain = true;
        assert_eq!(Config::parse(&toml::to_string_pretty(&c).unwrap()), c);
    }
    #[test]
    fn the_old_defaults_of_a_stored_file_become_the_new_ones() {
        let old = "[speech]\non = true\nnatural = true\nvoice = \"en-GB-RyanNeural\"\nvoice_ar = \"ar-EG-ShakirNeural\"\nrate = -8\npitch = -12\n[ai]\nbrain = true\nbrain_model = \"haiku\"\nwork_model = \"sonnet\"\n";
        let c = Config::parse(old);
        let ava = "en-US-AvaMultilingualNeural";
        assert_eq!((c.ai.brain_model.as_str(), c.speech.voice.as_str(), c.speech.voice_ar.as_str(), c.speech.rate, c.speech.pitch), ("sonnet", ava, ava, 4, 0));
        assert!(c.ai.brain && c.speech.on && c.speech.natural);
        // What he had chosen himself stays.
        let c = Config::parse(&old.replace("haiku", "opus").replace("en-GB-RyanNeural", "en-US-EmmaNeural").replace("rate = -8", "rate = 2"));
        assert_eq!((c.ai.brain_model.as_str(), c.speech.voice.as_str(), c.speech.rate), ("opus", "en-US-EmmaNeural", 2));
        // Once only: a file that has been written since keeps what it says.
        let c = Config::parse(&format!("{old}brain_effort = \"low\"\n"));
        assert_eq!((c.ai.brain_model.as_str(), c.speech.voice.as_str(), c.speech.rate), ("haiku", "en-GB-RyanNeural", -8));
    }
    #[test]
    fn settings_from_before_a_switch_are_kept() {
        let c = Config::parse("[alerts]\nseconds = 10\nagents = \"all\"\nshots = false\nmuted = [\"x\"]\n").alerts;
        assert_eq!((c.chats_done, c.seconds, c.agents, c.shots, c.muted), (false, 10, Agents::All, false, vec!["x".to_string()]));
        assert!(Config::parse("[alerts]\nchats_done = true\n").alerts.chats_done);
    }
    #[test]
    fn it_greets_unless_told_otherwise() {
        let c = |s: &str| Config::parse(&format!("[speech]\non = true\nrate = -3\n{s}\n")).speech;
        assert_eq!([c(""), c("greet = false"), c("greet = \"loud\"")].map(|c| (c.on, c.rate, c.greet)), [(true, -3, true), (true, -3, false), (true, -3, true)]);
        assert_eq!((c("").call_me.as_str(), c("call_me = \"Ada\"").call_me.as_str()), ("", "Ada"));
    }
    #[test]
    fn a_broken_file_is_kept() {
        let p = std::env::temp_dir().join(format!("smooth-{}.toml", std::process::id()));
        std::fs::write(&p, "[look\ntint = 0.5").unwrap();
        assert_eq!(Config::load(&p), Config::default());
        let copy = p.with_extension("broken.toml");
        assert_eq!(std::fs::read_to_string(&copy).unwrap(), "[look\ntint = 0.5");
        let _ = (std::fs::remove_file(p), std::fs::remove_file(copy));
    }
    #[test]
    fn values_are_clamped() {
        let c = Config::parse("[look]\ntint = 9.0\naccent = \"red\"\n[alerts]\nseconds = 0\n");
        assert_eq!((c.look.tint, c.look.accent.as_str(), c.alerts.seconds), (0.95, "", 2));
    }
}
