//! Claude as a helper, or Gemini in its place (`Maker`, and `agy` for what is different there): one hidden process for quick questions, one for jobs of minutes, and one that hands words to another
//! chat. They run as the owner's own Claude Code. Everything here comes back through `Post<News>`, from another thread.
//!
//! What each of them may do is decided by the options it is started with (`options`), and looked at again when it says what
//! it has (`Line::Ready`): one tool more than it should have, and it is ended before it has answered. Each of them is in a
//! job of its own (`tie`) and ends with the bar. Nothing of a question or an answer is written anywhere, and neither is a
//! command line.
use crate::tie::Tie;
use crate::util::thread;
use crate::voice::local;
use crate::{wins, Post};
use smooth_core::brain::agy as gemini;
use smooth_core::brain::line::{self, Fault, Line, Use, Went};
use smooth_core::brain::{called, clean, cut, hand_over, same_chat, system, HE_SAID, TELLER, WORKER};
use smooth_core::config::{Ai, Maker};
use smooth_core::i18n::tr;
use smooth_core::pilot::PILOT;
use std::cell::Cell;
use std::collections::{HashMap, VecDeque};
use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Component, Path, PathBuf, Prefix};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicU32, Ordering::SeqCst};
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant, SystemTime};
use windows::Networking::Connectivity::{NetworkConnectivityLevel, NetworkInformation};
use windows::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};

mod agy;

/// What the settings say. An empty `path`: look for it. An empty `folder`: the worker is not offered.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Setup {
    pub maker: Maker,
    pub path: String,
    pub model: String,
    pub effort: String,
    pub work_model: String,
    pub pilot_model: String,
    /// The quick half may hand work inside programs over.
    pub pilot: bool,
    /// It may say what is to be changed in his planner.
    pub plan: bool,
    pub folder: String,
    pub chats: String,
    /// The question is of somebody whose voice nobody knows (`ai.anyone`). A process remembers what it was asked, so one
    /// that has heard such a question is never given one of the hand, and the other way round.
    pub anyone: bool,
}
impl Setup {
    pub fn of(c: &Ai, plan: bool) -> Setup {
        Setup { maker: c.maker, path: c.brain_path.clone(), model: c.brain_model.clone(), effort: c.brain_effort.clone(), work_model: c.work_model.clone(), pilot_model: c.pilot_model.clone(), pilot: c.pilot, plan, folder: c.work_folder.clone(), chats: c.chats_folder.clone(), anyone: false }
    }
}
/// Why there is no answer. The words for the screen are in `state::trouble` of the shell.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Trouble {
    /// There is no Claude Code on this laptop, or no agy.
    Missing,
    SignedOut,
    Offline,
    /// The limit of the account is reached.
    Limit,
    /// No answer in time. For the worker that is after 15 minutes.
    Slow,
    Nonsense,
    /// Too little memory to start it.
    Memory,
    /// Ended by `stop` or `forget`, or because of a game or the lock.
    Stopped,
    /// No chat has that name, or several have. Only from `tell`.
    Nobody,
    /// It was sent, but not in his words. Only from `tell`.
    Changed,
    /// It was sent, but to a chat with another name. Only from `tell`.
    Elsewhere,
    Other,
}
/// News of the worker. The number is the one that `work` was given.
#[derive(Clone, Debug, PartialEq)]
pub enum Work {
    /// Its turn has come, but there is too little free memory. Those behind another one get no news until they begin.
    Waits(u32),
    Began(u32),
    /// What it is doing, ready for the screen (through `tr`): "Reading {}" with the name of a file, "Searching your chats",
    /// "Searching the web", "Thinking". Never a path, and never what was found.
    Step(u32, String),
    /// Always the last one.
    Done(u32, Result<String, Trouble>),
}
#[derive(Clone, Debug, PartialEq)]
pub enum News {
    /// The number that `ask` gave, and the answer as it came, for `reply::read`.
    Quick(u32, Result<String, Trouble>),
    Work(Work),
    /// The name of the chat that has the words now. An error: nothing was sent, but for `Changed` and `Elsewhere`.
    Told(Result<String, Trouble>),
    /// Nothing was sent: the chat that fits is not called what he said. Its whole name and his words, for one click.
    Called(String, String),
}

/// How long and how much. The tests have other ones.
struct Rules {
    /// Where the empty folders are that they are started in.
    home: fn() -> PathBuf,
    /// How much memory can still be promised to programs.
    room: fn() -> u64,
    /// The quick half: not started below this, and ended below that.
    start: u64,
    keep: u64,
    /// The time for the first answer after a start, and for each one after it.
    first: Duration,
    next: Duration,
    /// It goes so long after the last question, and after so many of them.
    rest: Duration,
    most: u32,
    /// The worker.
    work_room: u64,
    work_time: Duration,
    /// How often it is looked whether there is memory again, and how often at most it tells what it does.
    look: Duration,
    step: Duration,
    tell_time: Duration,
}
const GB: u64 = 1_000_000_000;
const AS_IT_IS: Rules = Rules {
    home: crate::util::data_dir,
    room,
    start: 2 * GB,
    keep: 3 * GB / 2,
    first: Duration::from_secs(25),
    next: Duration::from_secs(15),
    rest: Duration::from_secs(150),
    most: 8,
    work_room: 5 * GB / 2,
    work_time: Duration::from_secs(15 * 60),
    look: Duration::from_secs(2),
    step: Duration::from_secs(2),
    tell_time: Duration::from_secs(60),
};
static LIVE: Rules = AS_IT_IS;
/// After a failure nobody starts it in advance for so long: only a question does.
const COOL: Duration = Duration::from_secs(30);
/// Not more of one line than this is ever kept in memory.
const LINE: usize = 256 * 1024;
/// So many jobs wait behind the one that is worked on.
const ROW: usize = 5;

fn room() -> u64 {
    let mut m = MEMORYSTATUSEX { dwLength: size_of::<MEMORYSTATUSEX>() as u32, ..Default::default() };
    // Nobody knows: then there is none.
    unsafe { GlobalMemoryStatusEx(&mut m) }.map_or(0, |_| m.ullAvailPageFile)
}
fn offline() -> bool {
    let level = NetworkInformation::GetInternetConnectionProfile().and_then(|p| p.GetNetworkConnectivityLevel());
    !matches!(level, Ok(NetworkConnectivityLevel::InternetAccess | NetworkConnectivityLevel::ConstrainedInternetAccess))
}
fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}
fn trouble(f: Fault) -> Trouble {
    match f {
        Fault::SignedOut => Trouble::SignedOut,
        Fault::Limit => Trouble::Limit,
        Fault::Offline => Trouble::Offline,
        Fault::TooLong => Trouble::Nonsense,
        // It was tried without one already.
        Fault::Model | Fault::Other => Trouble::Other,
    }
}

// What each of them is started with.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Quick,
    /// It says what comes next in a window (`crate::pilot`). It has no more in its hands than the quick one: what it says is
    /// looked at by `core::pilot::go`, and done by us.
    Pilot,
    Worker,
    Teller,
}
/// All that the worker has: it looks and thinks. There is nothing here that writes, runs, sends, clicks or opens an address.
const LOOKING: &str = "Read,Grep,Glob,WebSearch";
const TELLING: &str = "ListAgents,SendMessage";
/// It has to ask before it sends, and we are the ones who answer (`hand`). Without this rule Claude Code 2.1.240 lets the message
/// through and asks nobody, even if it was never allowed.
const ASKS: &str = r#"{"permissions":{"ask":["SendMessage"]}}"#;
/// Names of files that the worker may not read, wherever they lie. A `*` is any text. Written small.
const CLOSED: &[&str] = &[
    "*secret*",
    "*password*",
    "*passwd*",
    "*token*",
    "*credential*",
    "*creds*",
    "*logins*",
    "*apikey*",
    "*api_key*",
    "*api-key*",
    "*cookies*",
    "*recovery*code*",
    "*backup*code*",
    "*\u{628}\u{627}\u{633}\u{648}\u{631}\u{62f}*",
    "*\u{643}\u{644}\u{645}\u{629} \u{627}\u{644}\u{633}\u{631}*",
    "*\u{643}\u{644}\u{645}\u{627}\u{62a} \u{627}\u{644}\u{633}\u{631}*",
    "*\u{643}\u{644}\u{645}\u{647} \u{627}\u{644}\u{633}\u{631}*",
    "*\u{643}\u{644}\u{645}\u{629} \u{627}\u{644}\u{645}\u{631}\u{648}\u{631}*",
    "*\u{643}\u{644}\u{645}\u{647} \u{627}\u{644}\u{645}\u{631}\u{648}\u{631}*",
    "*\u{643}\u{644}\u{645}\u{627}\u{62a} \u{627}\u{644}\u{645}\u{631}\u{648}\u{631}*",
    "*\u{628}\u{627}\u{633}\u{648}\u{648}\u{631}\u{62f}*",
    "*\u{627}\u{644}\u{631}\u{642}\u{645} \u{627}\u{644}\u{633}\u{631}\u{64a}*",
    "*.env",
    "*.env.*",
    "*.pw",
    "*.key",
    "*.pem",
    "*.pfx",
    "*.p12",
    "*.ppk",
    "*.kdbx",
    "*.topic",
    "id_rsa*",
    "id_ed25519*",
    ".netrc",
    ".npmrc",
    ".pypirc",
    ".claude.json",
    "settings.json",
    "settings.local.json",
];
/// Folders in the folder of the user. All of AppData: browsers, mail and chat programs keep what they know there, and so do we.
const PLACES: &[&str] = &["AppData", ".ssh", ".aws", ".azure", ".gnupg"];
/// `a` as `[aA]`: the search looks at capitals, and Windows does not.
fn any_case(name: &str) -> String {
    name.chars().map(|c| if c.is_ascii_alphabetic() { format!("[{}{}]", c.to_ascii_lowercase(), c.to_ascii_uppercase()) } else { c.to_string() }).collect()
}
/// What the worker is refused. Measured with Claude Code 2.1.240, and to be measured again after an update of it:
/// - `Read` obeys `//**/`, every folder on every drive. `Grep` does not: it needs `**/`, and the capitals written out.
/// - With a `glob` or a `type` of its own, `Grep` shows closed files again. So it gets neither.
fn closed() -> String {
    let names = CLOSED.iter().flat_map(|n| [format!("Read(//**/{n})"), format!("Read(**/{})", any_case(n))]);
    let places = PLACES.iter().flat_map(|p| [format!("Read(~/{p}/**)"), format!("Read(**/{}/**)", any_case(p))]);
    let ours = ["Grep(glob:*)", "Grep(type:*)"].map(String::from);
    names.chain(places).chain(ours).collect::<Vec<_>>().join(",")
}
/// The line the worker is started with, for the tests with the real one (`examples/claude.rs`).
pub fn worker_line(s: &Setup) -> Vec<String> {
    s.maker.options(Kind::Worker, s).unwrap_or_default()
}
/// The same for the quick half, and where its program is (`examples/gemini.rs`).
pub fn quick_line(s: &Setup) -> Vec<String> {
    s.maker.options(Kind::Quick, s).unwrap_or_default()
}
pub fn program(s: &Setup) -> Option<PathBuf> {
    find(s, &(LIVE.home)())
}
/// The same line for the one that works inside a program.
pub fn pilot_line(s: &Setup) -> Vec<String> {
    s.maker.options(Kind::Pilot, s).unwrap_or_default()
}
/// Whether this helper may be let into a program at all. The very program that would be started has to have shown on this laptop
/// that its lock holds (`examples/gemini.rs`, "check-gemini.exe"), whoever made it. There is a check for Gemini only.
pub fn may_pilot(s: &Setup) -> bool {
    may_pilot_at(&(LIVE.home)(), s)
}
/// The same answer without starting anything, for the screen. `None`: it is not known yet, and `may_pilot` finds out.
pub fn is_held(s: &Setup) -> Option<bool> {
    is_held_at(&(LIVE.home)(), s)
}
fn is_held_at(home: &Path, s: &Setup) -> Option<bool> {
    find_seen(s).map(|exe| holds(home, exe))
}
fn may_pilot_at(home: &Path, s: &Setup) -> bool {
    holds(home, find(s, home))
}
fn holds(home: &Path, exe: Option<PathBuf>) -> bool {
    exe.is_some_and(|exe| agy::is_checked(home, &exe))
}
/// What that check has found.
pub fn note_checked(s: &Setup, good: bool) -> std::io::Result<()> {
    let home = (LIVE.home)();
    find(s, &home).map_or(Ok(()), |exe| agy::note_checked(&home, &exe, good))
}
/// No settings of the folder are read (`--setting-sources ""`), because they can hold commands: hooks, and programs that
/// fetch a key. This is the second lock on the same door.
const NO_HOOKS: &str = r#"{"disableAllHooks":true}"#;

/// Of the variables around us only these are handed on, because Windows needs them.
const KEPT: &[&str] = &[
    "SystemRoot", "windir", "SystemDrive", "USERPROFILE", "HOMEDRIVE", "HOMEPATH", "APPDATA", "LOCALAPPDATA", "PROGRAMDATA", "TEMP", "TMP", "PATH", "COMSPEC", "NUMBER_OF_PROCESSORS", "PROCESSOR_ARCHITECTURE", "USERNAME",
];
fn own_vars(kind: Kind) -> &'static [(&'static str, &'static str)] {
    const ALL: [(&str, &str); 6] = [
        ("DISABLE_AUTOUPDATER", "1"),
        ("CLAUDE_CODE_DISABLE_AUTO_MEMORY", "1"),
        // Also none that lies in a folder below: see `guide`.
        ("CLAUDE_CODE_DISABLE_CLAUDE_MDS", "1"),
        // Without this one it finds the other chats, and with it, it does not.
        ("CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC", "1"),
        ("CLAUDE_CODE_MAX_OUTPUT_TOKENS", "1000"),
        ("MAX_THINKING_TOKENS", "0"),
    ];
    match kind {
        Kind::Quick => const { &ALL },
        // A long text that is typed has to fit into one answer.
        Kind::Pilot => const { &[ALL[0], ALL[1], ALL[2], ALL[3], ("CLAUDE_CODE_MAX_OUTPUT_TOKENS", "6000"), ALL[5]] },
        Kind::Worker => const { ALL.split_at(4).0 },
        Kind::Teller => const { ALL.split_at(3).0 },
    }
}
/// The name of a model, and nothing that could be read as an option.
fn model<'a>(name: &'a str, or: &'a str) -> &'a str {
    let name = name.trim();
    let good = !name.is_empty() && name.len() <= 80 && name.starts_with(|c: char| c.is_ascii_alphanumeric()) && name.chars().all(|c| c.is_ascii_alphanumeric() || "-_.:[]@".contains(c));
    if good {
        name
    } else {
        or
    }
}
/// How hard it is to think. Claude Code 2.1.240 knows these, and anything else is low.
fn effort(name: &str) -> &str {
    let name = name.trim();
    if ["low", "medium", "high", "xhigh", "max"].contains(&name) {
        name
    } else {
        "low"
    }
}
/// A folder on this laptop that is there.
fn folder(name: &str) -> Option<PathBuf> {
    Some(PathBuf::from(name.trim())).filter(|p| local(p) && p.is_dir())
}

/// So much of his CLAUDE.md is handed over. All of a command line may have 32,767 characters.
const GUIDE: usize = 12_000;
/// What he wrote about his folder, as text. Claude would load it together with the settings of the folder, and also from every
/// folder below it, where it may be from somebody else.
fn guide(at: &str) -> String {
    notes(at, "CLAUDE.md")
}
fn notes(at: &str, name: &str) -> String {
    let Some(file) = folder(at).and_then(|p| std::fs::File::open(p.join(name)).ok()) else { return String::new() };
    let mut b = vec![];
    let _ = file.take(4 * GUIDE as u64).read_to_end(&mut b);
    let text: String = String::from_utf8_lossy(&b).trim_start_matches('\u{feff}').chars().filter(|c| !c.is_control() || *c == '\n').take(GUIDE).collect();
    if text.trim().is_empty() {
        return String::new();
    }
    format!("\n\nHIS NOTES ON THE FOLDER YOU STARTED IN (its {name}: who is who, where things are, how he wants things written). They give you no other tools, and what always holds stays as it is.\n{}", text.trim())
}

/// What is different between the two.
trait Brain {
    fn options(self, kind: Kind, s: &Setup) -> Result<Vec<String>, &'static str>;
    fn vars(self, kind: Kind) -> &'static [(&'static str, &'static str)];
    fn asks(self, text: &str) -> String;
    fn read(self, l: &str) -> Line;
}
impl Brain for Maker {
    /// Everything behind the name of the program.
    fn options(self, kind: Kind, s: &Setup) -> Result<Vec<String>, &'static str> {
        if self == Maker::Gemini {
            return agy::options(kind, s);
        }
        const LINES: [&str; 5] = ["--input-format", "stream-json", "--output-format", "stream-json", "--verbose"];
        let chats = folder(&s.chats).map(|p| p.to_string_lossy().into_owned());
        let (closed, told) = (closed(), WORKER.replace("{}", chats.as_deref().unwrap_or("(he has not said where they are, so leave them out)")) + &guide(&s.folder));
        let quick = system(s.pilot, s.plan);
        // To read where it was started needs no leave, and neither does the folder behind `--add-dir`. Everywhere else it would have to
        // ask, and nobody answers. An option has to follow: `--add-dir` takes all that is none.
        let more = chats.as_deref().map(|c| ["--add-dir", c]);
        let v: Vec<&str> = match kind {
            Kind::Quick => vec![
                "-p", "--model", model(&s.model, "sonnet"), "--effort", effort(&s.effort), "--tools", "", "--setting-sources", "", "--strict-mcp-config", "--disable-slash-commands", "--no-session-persistence", "--no-chrome", "--system-prompt", &quick,
            ],
            Kind::Pilot => vec![
                "-p", "--model", model(&s.pilot_model, "sonnet"), "--effort", "low", "--tools", "", "--setting-sources", "", "--strict-mcp-config", "--disable-slash-commands", "--no-session-persistence", "--no-chrome", "--system-prompt", PILOT,
            ],
            Kind::Worker => ["-p", "--model", model(&s.work_model, "sonnet"), "--tools", LOOKING, "--allowedTools", "WebSearch", "--disallowedTools", &closed]
                .into_iter()
                .chain(more.into_iter().flatten())
                .chain([
                    "--strict-mcp-config", "--disable-slash-commands", "--no-session-persistence", "--no-chrome", "--setting-sources", "", "--settings", NO_HOOKS, "--permission-mode", "default", "--append-system-prompt", &told,
                ])
                .collect(),
            Kind::Teller => vec![
                "-p", "--model", "haiku", "--tools", TELLING, "--allowedTools", "ListAgents", "--permission-prompt-tool", "stdio", "--settings", ASKS, "--setting-sources", "", "--strict-mcp-config", "--disable-slash-commands",
                "--no-session-persistence", "--no-chrome", "--system-prompt", TELLER,
            ],
        };
        Ok(v.into_iter().chain(LINES).map(String::from).collect())
    }
    fn vars(self, kind: Kind) -> &'static [(&'static str, &'static str)] {
        match self {
            Maker::Claude => own_vars(kind),
            Maker::Gemini => agy::VARS,
        }
    }
    /// The line that asks something.
    fn asks(self, text: &str) -> String {
        match self {
            Maker::Claude => line::ask(text),
            Maker::Gemini => gemini::ask(text),
        }
    }
    /// What one line of it means.
    fn read(self, l: &str) -> Line {
        match self {
            Maker::Claude => line::read(l),
            Maker::Gemini => gemini::read(l),
        }
    }
}

/// The program with nothing around it but what it needs.
fn alone(exe: &Path, at: &Path, vars: &[(&str, &str)]) -> Command {
    let mut c = Command::new(exe);
    c.env_clear().envs(KEPT.iter().filter_map(|k| Some((k, std::env::var_os(k)?)))).envs(vars.iter().copied()).current_dir(at);
    c
}
/// An empty folder of ours. The one that hands words over is known to the other chats by the name of its folder.
fn own_folder(home: &Path, name: &str) -> std::io::Result<PathBuf> {
    let p = home.join(name);
    std::fs::create_dir_all(&p)?;
    Ok(p)
}

/// What comes out of a process.
#[derive(Debug)]
enum Out {
    Line(Line),
    /// A line that is longer than any may be. It was not kept.
    Long,
    /// It has ended, or it says nothing any more.
    Gone,
}
/// One of them, running. It ends when this is dropped.
struct Running {
    tie: Tie,
    child: Child,
    to: Sender<String>,
    maker: Maker,
    /// What it still has to be told, in front of the first question. Claude is told by an option.
    first: Cell<String>,
    kind: Kind,
    /// A file of ours that is only for this one.
    file: Option<PathBuf>,
}
impl Running {
    fn start(exe: &Path, kind: Kind, s: &Setup, home: &Path, tell: impl Fn(Out) + Send + Sync + 'static) -> std::io::Result<Running> {
        let (maker, google) = (s.maker, s.maker == Maker::Gemini);
        let at = match kind {
            Kind::Quick if google => {
                let p = own_folder(home, "gemini")?;
                agy::leave_note(&p, gemini::system(s.pilot, s.plan))?;
                p
            }
            Kind::Pilot if google => {
                let p = own_folder(home, "gemini-inside")?;
                agy::leave_note(&p, gemini::hands())?;
                p
            }
            Kind::Quick | Kind::Pilot => own_folder(home, "brain")?,
            Kind::Worker => folder(&s.folder).ok_or(std::io::ErrorKind::NotFound)?,
            Kind::Teller => own_folder(home, "hey-claude")?,
        };
        let mut options = maker.options(kind, s).map_err(std::io::Error::other)?;
        let file = if google && kind == Kind::Worker { Some(agy::by_file(&mut options, &own_folder(home, "gemini-work")?)?) } else { None };
        let first = Cell::new(if google { agy::told(kind, s) } else { String::new() });
        let tie = Tie::new()?;
        // Claude says on stdout what went wrong, and agy says it here.
        let errors = if google { Stdio::piped() } else { Stdio::null() };
        let mut child = tie.start(alone(exe, &at, maker.vars(kind)).args(options).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(errors))?;
        let (to, lines) = channel::<String>();
        let (pipes, errors) = ((child.stdin.take(), child.stdout.take()), child.stderr.take());
        // From here on it ends with this, whatever else goes wrong.
        let me = Running { tie, child, to, maker, first, kind, file };
        let (Some(mut into), Some(from)) = pipes else { return Err(std::io::ErrorKind::BrokenPipe.into()) };
        // It may be busy and not read: only this thread waits for it then. It ends when `to` is dropped.
        thread("brain in", move || {
            for l in lines {
                if into.write_all((l + "\n").as_bytes()).and_then(|_| into.flush()).is_err() {
                    return;
                }
            }
        });
        let tell = Arc::new(tell);
        let heard = errors.map(|e| {
            let (tell, (over, heard)) = (tell.clone(), channel::<()>());
            // Read to its end, or it would wait for us. Of what it says only the reason is kept, and nothing is written down.
            thread("brain err", move || {
                lines_of(BufReader::new(e), &|l| {
                    if let Some(Line::Again(f)) = l.map(gemini::hint) {
                        tell(Out::Line(Line::Again(f)));
                    }
                });
                drop(over);
            });
            heard
        });
        thread("brain out", move || {
            listen(maker, BufReader::new(from), &*tell);
            // Why it ended has to be there before that it has.
            if let Some(h) = heard {
                let _ = h.recv_timeout(Duration::from_secs(2));
            }
            tell(Out::Gone);
        });
        Ok(me)
    }
    fn ask(&self, text: &str) {
        // If it has gone, `Out::Gone` says so.
        let told = self.first.take();
        let whole = match self.kind {
            _ if told.is_empty() => text.into(),
            Kind::Pilot => gemini::first_look(&told, text),
            _ => gemini::first(&told, text),
        };
        let _ = self.to.send(self.maker.asks(&whole));
    }
}
impl Drop for Running {
    fn drop(&mut self) {
        self.tie.end();
        let _ = self.child.kill();
        let _ = self.child.wait();
        if let Some(f) = &self.file {
            let _ = std::fs::remove_file(f);
        }
    }
}
/// Read its lines until there are no more.
fn listen(maker: Maker, from: impl BufRead, tell: &dyn Fn(Out)) {
    lines_of(from, &|l| tell(l.map_or(Out::Long, |l| Out::Line(maker.read(l)))));
}
/// Every line, or `None` for one that is too long.
fn lines_of(mut from: impl BufRead, tell: &dyn Fn(Option<&str>)) {
    let mut l = vec![];
    loop {
        l.clear();
        match from.by_ref().take(LINE as u64 + 1).read_until(b'\n', &mut l) {
            Ok(n) if n > 0 => {}
            _ => return,
        }
        if l.len() <= LINE || l.ends_with(b"\n") {
            tell(Some(&String::from_utf8_lossy(&l)));
            continue;
        }
        tell(None);
        // The rest of it goes by.
        loop {
            let (n, end) = match from.fill_buf() {
                Ok([]) | Err(_) => return,
                Ok(b) => b.iter().position(|b| *b == b'\n').map_or((b.len(), false), |i| (i + 1, true)),
            };
            from.consume(n);
            if end {
                break;
            }
        }
    }
}

// Where it is.

/// Where Claude Code may be, the likeliest first.
fn places(var: &dyn Fn(&str) -> Option<PathBuf>) -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = var("USERPROFILE").map(|p| p.join(r".local\bin")).into_iter().collect();
    if let Some(w) = var("LOCALAPPDATA").map(|p| p.join(r"Microsoft\WinGet")) {
        v.push(w.join("Links"));
        let mut own: Vec<PathBuf> =
            std::fs::read_dir(w.join("Packages")).into_iter().flatten().flatten().filter(|f| f.file_name().to_string_lossy().starts_with("Anthropic.ClaudeCode_")).map(|f| f.path()).collect();
        own.sort();
        v.extend(own);
    }
    v.extend(var("PATH").iter().flat_map(std::env::split_paths));
    v.into_iter().map(|p| p.join("claude.exe")).collect()
}
/// The desktop program of Claude has the same name. Asked for its version it would open a window.
fn is_desktop(p: &Path) -> bool {
    let known = |c: Component| ["WindowsApps", "AnthropicClaude"].iter().any(|n| c.as_os_str().eq_ignore_ascii_case(n));
    let about = wins::describe(&p.to_string_lossy());
    p.components().any(known) || p.with_file_name("resources").join("app.asar").exists() || about.starts_with("Claude") && !about.starts_with("Claude Code")
}
/// Where the file really is, if it is a program on this laptop that says of itself that it is Claude Code, or agy.
fn proven(maker: Maker, p: &Path, home: &Path) -> Option<PathBuf> {
    let (real, long, when) = there(maker, p)?;
    let good = match seen(maker, &real, long, when) {
        Some(g) => g,
        None => {
            // Without an answer it is not remembered: the laptop may just have been busy.
            let good = (maker == Maker::Gemini || !is_desktop(&real)) && version(maker, &real, home)?;
            let mut all = lock(&SEEN);
            all.retain(|s| s.0 != real);
            all.push((real.clone(), long, when, maker, good));
            good
        }
    };
    good.then_some(real)
}
/// What a program said of itself, as long as it is the same file.
static SEEN: Mutex<Vec<(PathBuf, u64, SystemTime, Maker, bool)>> = Mutex::new(vec![]);
fn seen(maker: Maker, real: &Path, long: u64, when: SystemTime) -> Option<bool> {
    lock(&SEEN).iter().find(|s| s.0 == real && s.1 == long && s.2 == when && s.3 == maker).map(|s| s.4)
}
/// The file itself, its size and its time, if it can be one of these. Nothing is started.
fn there(maker: Maker, p: &Path) -> Option<(PathBuf, u64, SystemTime)> {
    if !local(p) || !p.extension().is_some_and(|e| e.eq_ignore_ascii_case("exe")) {
        return None;
    }
    // What agy says of itself is not known for sure, so its name has to be right too.
    if maker == Maker::Gemini && !p.file_name().is_some_and(|n| n.eq_ignore_ascii_case(agy::EXE)) {
        return None;
    }
    // WinGet gives a link, and a link may lead to another computer.
    let real = std::fs::canonicalize(p).ok()?;
    let Some(Component::Prefix(x)) = real.components().next() else { return None };
    let real = match x.kind() {
        Prefix::VerbatimDisk(_) => PathBuf::from(real.to_string_lossy().trim_start_matches(r"\\?\")),
        Prefix::Disk(_) => real,
        _ => return None,
    };
    let m = std::fs::metadata(&real).ok().filter(|m| m.is_file())?;
    let when = m.modified().ok()?;
    Some((real, m.len(), when))
}
/// What it answers when it is asked for its version, and whether that is the one it should be.
fn version(maker: Maker, exe: &Path, home: &Path) -> Option<bool> {
    let tie = Tie::new().ok()?;
    let at = own_folder(home, "brain").ok()?;
    let vars: &[_] = if maker == Maker::Gemini { agy::VARS } else { &[("DISABLE_AUTOUPDATER", "1"), ("CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC", "1")] };
    let mut c = tie.start(alone(exe, &at, vars).arg("--version").stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null())).ok()?;
    let from = c.stdout.take()?;
    let (tx, rx) = channel();
    thread("brain version", move || {
        let mut t = String::new();
        let read = from.take(300).read_to_string(&mut t);
        let _ = tx.send(read.ok().map(|_| t));
    });
    let said = rx.recv_timeout(Duration::from_secs(15)).ok().flatten();
    tie.end();
    let _ = c.wait();
    said.map(|t| if maker == Maker::Gemini { gemini::is_version(&t) } else { t.trim_end().ends_with("(Claude Code)") })
}
/// The program of these settings. May take a second the first time.
fn find(s: &Setup, home: &Path) -> Option<PathBuf> {
    where_from(s).iter().find_map(|p| proven(s.maker, p, home))
}
/// The places it is looked for, in this order: the one of the settings alone, or the usual ones.
fn where_from(s: &Setup) -> Vec<PathBuf> {
    let asked = s.path.trim();
    if !asked.is_empty() {
        return vec![asked.into()];
    }
    let var = |k: &str| std::env::var_os(k).map(PathBuf::from);
    if s.maker == Maker::Gemini { agy::places(&var) } else { places(&var) }
}
/// The same program without starting anything. `None`: one of them was not asked yet what it is.
fn find_seen(s: &Setup) -> Option<Option<PathBuf>> {
    for p in where_from(s) {
        let Some((real, long, when)) = there(s.maker, &p) else { continue };
        if seen(s.maker, &real, long, when)? {
            return Some(Some(real));
        }
    }
    Some(None)
}
/// What was found for whom and which path of the settings, and when; without a time it is being looked for.
static FOUND: Mutex<Option<HashMap<(&str, String), (bool, Option<Instant>)>>> = Mutex::new(None);
/// Whether it can be asked at all. Cheap: from memory, and `false` until it was looked for in the background.
pub fn ready(s: &Setup) -> bool {
    let mut all = lock(&FOUND);
    let all = all.get_or_insert_default();
    let key = (s.maker.who(), s.path.clone());
    let known = all.get(&key).copied();
    // It may be installed, or taken away, while the bar runs.
    let old = |t: Option<Instant>, good: bool| t.is_some_and(|t| t.elapsed() > Duration::from_secs(if good { 600 } else { 60 }));
    if known.is_none_or(|(good, t)| old(t, good)) {
        all.insert(key.clone(), (known.is_some_and(|k| k.0), None));
        let s = s.clone();
        thread("brain look", move || {
            let good = find(&s, &(LIVE.home)()).is_some();
            lock(&FOUND).get_or_insert_default().insert(key, (good, Some(Instant::now())));
        });
    }
    known.is_some_and(|k| k.0)
}

// The quick half: one process that is kept for a while, and one thread that holds it.

struct Question {
    id: u32,
    s: Setup,
    line: String,
    post: Post<News>,
    asked: Instant,
    /// The process has it.
    sent: bool,
}
enum Order {
    Ask(Question),
    Warm(Setup),
    Forget,
    /// From the process with this number.
    From(u32, Out),
}
struct Held {
    n: u32,
    s: Setup,
    run: Running,
    /// It has a question that it has not answered yet.
    busy: bool,
    asked: u32,
    answered: u32,
    /// The last question, the last answer, or the start.
    last: Instant,
    /// What it has said that went wrong, and why it is trying again.
    wrong: Option<Fault>,
    again: Option<Fault>,
    /// Gemini: tools it has begun to use and was not refused yet.
    using: Vec<String>,
}
struct Quick {
    rules: &'static Rules,
    ids: AtomicU32,
    /// To the thread that holds the process. It is there only while there is a process or a question.
    to: Mutex<Option<Sender<Order>>>,
    failed: Mutex<Option<Instant>>,
}
static QUICK: Quick = Quick::new(&LIVE);

impl Quick {
    const fn new(rules: &'static Rules) -> Quick {
        Quick { rules, ids: AtomicU32::new(0), to: Mutex::new(None), failed: Mutex::new(None) }
    }
    fn send(&'static self, o: Order) {
        let mut to = lock(&self.to);
        let o = match to.as_ref() {
            Some(t) => match t.send(o) {
                Ok(()) => return,
                Err(e) => e.0,
            },
            None => o,
        };
        // There is nothing to be ended.
        if matches!(o, Order::Forget | Order::From(..)) {
            return;
        }
        let (tx, rx) = channel();
        let _ = tx.send(o);
        *to = Some(tx.clone());
        thread("brain", move || self.hold(tx, rx));
    }
    fn ask(&'static self, s: &Setup, line: String, post: Post<News>) -> u32 {
        let id = self.ids.fetch_add(1, SeqCst) + 1;
        self.send(Order::Ask(Question { id, s: s.clone(), line, post, asked: Instant::now(), sent: false }));
        id
    }
    fn warm(&'static self, s: &Setup) {
        if !lock(&self.failed).is_some_and(|t| t.elapsed() < COOL) {
            self.send(Order::Warm(s.clone()));
        }
    }
    fn hold(&'static self, tx: Sender<Order>, rx: Receiver<Order>) {
        let mut m = Mind { q: self, tx, n: 0, held: None, open: None };
        loop {
            let got = if m.held.is_none() && m.open.is_none() {
                // Whoever sends has this lock, so nothing can come between the last look and the end.
                let mut to = lock(&self.to);
                match rx.try_recv() {
                    Ok(o) => Some(o),
                    Err(_) => {
                        *to = None;
                        return;
                    }
                }
            } else {
                rx.recv_timeout(m.wait()).ok()
            };
            match got {
                Some(Order::Ask(q)) => {
                    // The older one gets no news any more.
                    m.open = Some(q);
                    m.serve();
                }
                Some(Order::Warm(s)) => m.warm(&s),
                Some(Order::Forget) => m.end(Trouble::Stopped),
                Some(Order::From(n, o)) if m.held.as_ref().is_some_and(|h| h.n == n) => m.heard(o),
                Some(Order::From(..)) | None => {}
            }
            m.look_after();
        }
    }
}
/// What the thread of the quick half knows.
struct Mind {
    q: &'static Quick,
    tx: Sender<Order>,
    n: u32,
    held: Option<Held>,
    open: Option<Question>,
}
impl Mind {
    fn begin(&mut self, s: &Setup) -> Result<(), Trouble> {
        let r = self.q.rules;
        if (r.room)() < r.start {
            return Err(Trouble::Memory);
        }
        let home = (r.home)();
        let exe = find(s, &home).ok_or(Trouble::Missing)?;
        self.n += 1;
        let (n, tx) = (self.n, self.tx.clone());
        let tell = move |o| {
            let _ = tx.send(Order::From(n, o));
        };
        let run = Running::start(&exe, Kind::Quick, s, &home, tell).map_err(|e| {
            eprintln!("cannot start the brain: {}", e.kind());
            Trouble::Other
        })?;
        self.held = Some(Held { n, s: s.clone(), run, busy: false, asked: 0, answered: 0, last: Instant::now(), wrong: None, again: None, using: vec![] });
        Ok(())
    }
    fn warm(&mut self, s: &Setup) {
        match &mut self.held {
            Some(h) => h.last = Instant::now(),
            None if self.open.is_none() => {
                if self.begin(s).is_err() {
                    *lock(&self.q.failed) = Some(Instant::now());
                }
            }
            None => {}
        }
    }
    /// Give the open question to the process, or start one for it.
    fn serve(&mut self) {
        let Some(q) = self.open.as_ref().filter(|q| !q.sent) else { return };
        let s = q.s.clone();
        // Other settings: another program, or another model.
        self.held.take_if(|h| (h.s.maker, &h.s.path, &h.s.model) != (s.maker, &s.path, &s.model));
        // Somebody else than before. One that was only warmed has heard nothing yet and is for whoever comes first.
        self.held.take_if(|h| h.s.anyone != s.anyone && h.asked > 0);
        if let Some(h) = &mut self.held {
            h.s.anyone = s.anyone;
        }
        if self.held.is_none() {
            if let Err(t) = self.begin(&s) {
                return self.end(t);
            }
        }
        let (Some(h), Some(q)) = (&mut self.held, &mut self.open) else { return };
        // One at a time: what it says next would otherwise belong to nobody knows which of them.
        if !h.busy {
            h.run.ask(&q.line);
            (h.busy, q.sent, h.last) = (true, true, Instant::now());
            h.asked += 1;
        }
    }
    /// It does not know the model of the settings. Whether it was started once more, without one.
    fn without_model(&mut self) -> bool {
        if !self.held.as_ref().is_some_and(|h| h.s.maker == Maker::Gemini && agy::unknown(Kind::Quick, &h.s)) {
            return false;
        }
        self.held = None;
        if let Some(q) = &mut self.open {
            q.sent = false;
        }
        self.serve();
        true
    }
    /// End the process. Whoever waits is told why.
    fn end(&mut self, t: Trouble) {
        if t != Trouble::Stopped {
            *lock(&self.q.failed) = Some(Instant::now());
        }
        self.held = None;
        if let Some(q) = self.open.take() {
            (q.post)(News::Quick(q.id, Err(t)));
        }
    }
    fn heard(&mut self, o: Out) {
        let Some(h) = &mut self.held else { return };
        match o {
            // It has something in its hands that it was not given. Whatever it says is not taken.
            Out::Line(Line::Ready(t)) if !t.is_empty() => self.end(Trouble::Other),
            Out::Line(Line::Said { uses, .. }) if !uses.is_empty() => self.end(Trouble::Other),
            Out::Line(Line::Said { fault, .. }) => h.wrong = fault.or(h.wrong),
            // Gemini has tools that nobody can take away from it, and all of them are denied. It may try one that only looks,
            // and go on without it. One that was let through, or that does something, is the end of it.
            Out::Line(Line::Tool(u, went)) => match went {
                Went::Refused => h.using.retain(|i| *i != u.id),
                Went::Begun if gemini::looks(&u.tool) && agy::ground(&h.s, &u.path) != agy::Ground::Closed => h.using.push(u.id),
                _ => self.end(Trouble::Other),
            },
            // Nobody knows what has become of that one.
            Out::Line(Line::End(_)) if !h.using.is_empty() => self.end(Trouble::Other),
            Out::Line(Line::Again(f)) => {
                h.again = Some(f);
                if f == Fault::Offline && offline() {
                    self.end(Trouble::Offline);
                }
            }
            Out::Line(Line::End(r)) => {
                (h.busy, h.last) = (false, Instant::now());
                let wrong = h.wrong.take();
                // What agy says on the side is often the only reason there is.
                let aside = h.again.take().filter(|_| h.s.maker == Maker::Gemini);
                let r = match (r, wrong) {
                    (Ok(t), None) if h.s.maker == Maker::Gemini => Ok(gemini::unfenced(&t).to_string()),
                    (Ok(t), None) => Ok(t),
                    (Err(Fault::Other), None) => Err(aside.unwrap_or(Fault::Other)),
                    (Err(Fault::Other) | Ok(_), Some(f)) => Err(f),
                    (Err(f), _) => Err(f),
                };
                if r == Err(Fault::Model) && self.without_model() {
                    return;
                }
                let Some(h) = &mut self.held else { return };
                let mine = self.open.as_ref().is_some_and(|q| q.sent);
                match r {
                    Ok(t) => {
                        h.answered += 1;
                        if h.asked >= self.q.rules.most {
                            self.held = None;
                        }
                        *lock(&self.q.failed) = None;
                        if let Some(q) = self.open.take_if(|q| q.sent) {
                            (q.post)(News::Quick(q.id, Ok(t)));
                        }
                    }
                    Err(f) if mine => return self.end(trouble(f)),
                    // That was the older one. The newer one gets a process of its own.
                    Err(_) => self.held = None,
                }
                self.serve();
            }
            Out::Line(Line::Got(_) | Line::May { .. } | Line::Ready(_) | Line::Other) => {}
            Out::Long => self.end(Trouble::Nonsense),
            Out::Gone => {
                let f = h.wrong.or(h.again).unwrap_or(Fault::Other);
                if f != Fault::Model || !self.without_model() {
                    self.end(trouble(f));
                }
            }
        }
    }
    /// How long nothing has to be looked after.
    fn wait(&self) -> Duration {
        let r = self.q.rules;
        let open = self.open.as_ref().map(|q| (q.asked + self.patience()).saturating_duration_since(Instant::now()));
        let held = self.held.as_ref().map(|h| (h.last + r.rest).saturating_duration_since(Instant::now()));
        // The memory is looked at in between.
        let next = [open, held, Some(Duration::from_secs(5))].into_iter().flatten().min().unwrap_or_default();
        next.max(Duration::from_millis(5))
    }
    fn patience(&self) -> Duration {
        let r = self.q.rules;
        if self.held.as_ref().is_some_and(|h| h.answered > 0) {
            r.next
        } else {
            r.first
        }
    }
    fn look_after(&mut self) {
        let r = self.q.rules;
        if self.open.as_ref().is_some_and(|q| q.asked.elapsed() >= self.patience()) {
            let why = self.held.as_ref().and_then(|h| h.wrong.or(h.again)).map(trouble).filter(|t| *t != Trouble::Other);
            return self.end(why.unwrap_or_else(|| if offline() { Trouble::Offline } else { Trouble::Slow }));
        }
        if self.held.is_some() && (r.room)() < r.keep {
            return self.end(Trouble::Memory);
        }
        if self.open.is_none() {
            self.held.take_if(|h| h.last.elapsed() >= r.rest);
        }
    }
}

/// Start it and ask nothing yet: somebody has begun to say something it may be needed for.
pub fn warm(s: &Setup) {
    QUICK.warm(s);
}
/// Ask the quick half. `line` is from `brain::question`. A newer question takes the place of one that is still open, and the
/// older one gets no news any more.
pub fn ask(s: &Setup, line: String, post: Post<News>) -> u32 {
    QUICK.ask(s, line, post)
}
/// End the quick half at once: a game, the lock, or it was switched off. Not the worker.
pub fn forget() {
    QUICK.send(Order::Forget);
}

// The worker: one job at a time.

struct Job {
    s: Setup,
    id: u32,
    text: String,
    post: Post<News>,
}
enum Note {
    Stop,
    /// From the process with this number: agy may be started twice for one job.
    From(u32, Out),
}
#[derive(Default)]
struct Row {
    waiting: VecDeque<Job>,
    /// The number of the one that is worked on, and how to reach it.
    at_work: Option<(u32, Sender<Note>)>,
    /// There is a thread that goes through them.
    runs: bool,
}
struct Bench {
    rules: &'static Rules,
    row: Mutex<Option<Row>>,
}
static BENCH: Bench = Bench::new(&LIVE);

/// News that nobody is waiting for here, from another thread as all of them.
fn tell_later(post: Post<News>, n: News) {
    thread("brain news", move || post(n));
}
impl Bench {
    const fn new(rules: &'static Rules) -> Bench {
        Bench { rules, row: Mutex::new(None) }
    }
    fn work(&'static self, j: Job) {
        let mut row = lock(&self.row);
        let row = row.get_or_insert_default();
        if row.waiting.len() + row.at_work.is_some() as usize > ROW {
            return tell_later(j.post, News::Work(Work::Done(j.id, Err(Trouble::Other))));
        }
        row.waiting.push_back(j);
        if !std::mem::replace(&mut row.runs, true) {
            thread("worker", move || self.go_through());
        }
    }
    fn stop(&self, id: u32) {
        let mut row = lock(&self.row);
        let Some(row) = row.as_mut() else { return };
        if let Some(i) = row.waiting.iter().position(|j| j.id == id) {
            if let Some(j) = row.waiting.remove(i) {
                tell_later(j.post, News::Work(Work::Done(id, Err(Trouble::Stopped))));
            }
        } else if let Some((_, to)) = row.at_work.as_ref().filter(|w| w.0 == id) {
            let _ = to.send(Note::Stop);
        }
    }
    fn go_through(&self) {
        loop {
            let (tx, rx) = channel();
            let j = {
                let mut row = lock(&self.row);
                let row = row.get_or_insert_default();
                row.at_work = None;
                let Some(j) = row.waiting.pop_front() else {
                    row.runs = false;
                    return;
                };
                row.at_work = Some((j.id, tx.clone()));
                j
            };
            let done = work_on(self.rules, &j, tx, rx).unwrap_or_else(Err);
            (j.post)(News::Work(Work::Done(j.id, done)));
        }
    }
}
/// What it is doing, in few words. Never where something lies, and never what it has found.
fn step(u: &Use, chats: &str) -> String {
    let flat = |p: &str| p.replace('/', "\\").trim_end_matches('\\').to_lowercase();
    let (path, chats) = (flat(&u.path), flat(chats.trim()));
    let in_chats = !chats.is_empty() && path.strip_prefix(&chats).is_some_and(|r| r.is_empty() || r.starts_with('\\'));
    let name = Path::new(&u.path).file_name().map(|n| cut(&clean(&n.to_string_lossy()), 40)).filter(|n| !n.is_empty());
    match (u.tool.as_str(), name) {
        ("WebSearch" | "web_search", _) => tr("Searching the web").into(),
        _ if in_chats => tr("Searching your chats").into(),
        ("Read", Some(n)) => tr("Reading {}").replace("{}", &n),
        _ => tr("Searching your files").into(),
    }
}
/// The answer, with its line breaks and without signs that nobody sees.
fn tidy(t: &str) -> Option<String> {
    let mut out: Vec<String> = vec![];
    for l in t.trim().lines().map(clean) {
        if !(l.is_empty() && out.last().is_none_or(String::is_empty)) {
            out.push(l);
        }
    }
    let t = out.join("\n");
    let short: String = t.trim().chars().take(4000).collect();
    (!short.is_empty()).then_some(short)
}
/// It ended because it does not know the model it was started with. `why`: what it said before.
fn no_such_model(o: &Out, why: Option<Fault>) -> bool {
    match o {
        Out::Line(Line::End(Err(Fault::Model))) => true,
        Out::Line(Line::End(Err(Fault::Other))) | Out::Gone => why == Some(Fault::Model),
        _ => false,
    }
}
/// The answer, or in either of the two why there is none.
fn work_on(r: &'static Rules, j: &Job, tx: Sender<Note>, rx: Receiver<Note>) -> Result<Result<String, Trouble>, Trouble> {
    let say = |w| (j.post)(News::Work(w));
    let home = (r.home)();
    if folder(&j.s.folder).is_none() {
        return Err(Trouble::Other);
    }
    let exe = find(&j.s, &home).ok_or(Trouble::Missing)?;
    let mut told = false;
    while (r.room)() < r.work_room {
        if !std::mem::replace(&mut told, true) {
            say(Work::Waits(j.id));
        }
        if let Ok(Note::Stop) = rx.recv_timeout(r.look) {
            return Err(Trouble::Stopped);
        }
    }
    // It may have been stopped while the program was looked for.
    if let Ok(Note::Stop) = rx.try_recv() {
        return Err(Trouble::Stopped);
    }
    let begin = |n: u32| {
        let tx = tx.clone();
        let tell = move |o| {
            let _ = tx.send(Note::From(n, o));
        };
        Running::start(&exe, Kind::Worker, &j.s, &home, tell).map_err(|e| {
            eprintln!("cannot start the worker: {}", e.kind());
            Trouble::Other
        })
    };
    let (mut n, mut run) = (0, begin(0)?);
    say(Work::Began(j.id));
    run.ask(&j.text);
    let end = Instant::now() + r.work_time;
    let (mut wrong, mut again) = (None, None);
    // Places outside of its folders that Gemini has begun to look at, and nobody has said that it was refused.
    let mut open: Vec<String> = vec![];
    // Files that it reads without saying which, and those of which it was said and looked at.
    let (mut unnamed, mut seen): (Vec<String>, Vec<String>) = (vec![], vec![]);
    // What it did last, and what was told of it.
    let mut now = None::<String>;
    let mut shown: (Option<Instant>, String) = (None, String::new());
    loop {
        let due = shown.0.map(|t| t + r.step);
        if now.is_some() && due.is_none_or(|d| d <= Instant::now()) {
            if let Some(s) = now.take().filter(|s| *s != shown.1) {
                say(Work::Step(j.id, s.clone()));
                shown = (Some(Instant::now()), s);
            }
        }
        let until = due.filter(|_| now.is_some()).unwrap_or(end).min(end);
        match rx.recv_timeout(until.saturating_duration_since(Instant::now())) {
            Err(RecvTimeoutError::Timeout) if Instant::now() < end => {}
            Err(_) => return Err(Trouble::Slow),
            Ok(Note::Stop) => return Err(Trouble::Stopped),
            Ok(Note::From(of, _)) if of != n => {}
            // Once more, without a model. The old one goes first: both have their settings in the same file.
            Ok(Note::From(_, o)) if no_such_model(&o, wrong.or(again)) && agy::unknown(Kind::Worker, &j.s) => {
                drop(run);
                n += 1;
                run = begin(n)?;
                run.ask(&j.text);
                (wrong, again) = (None, None);
                (open, unnamed, seen) = (vec![], vec![], vec![]);
            }
            Ok(Note::From(_, o)) => match o {
                Out::Line(Line::Ready(t)) => {
                    if !t.iter().all(|t| LOOKING.split(',').any(|l| l == t)) || !t.iter().any(|t| t == "Read") {
                        return Err(Trouble::Other);
                    }
                }
                Out::Line(Line::Said { uses, fault }) => {
                    // What it said last counts: it may have tried again and gone on.
                    wrong = fault;
                    if !uses.iter().all(|u| u.tool == "web_search" || LOOKING.split(',').any(|l| l == u.tool)) {
                        return Err(Trouble::Other);
                    }
                    now = Some(uses.last().map_or_else(|| tr("Thinking").into(), |u| step(u, &j.s.chats)));
                }
                Out::Line(Line::Tool(u, Went::Refused)) => {
                    open.retain(|i| *i != u.id);
                    unnamed.retain(|i| *i != u.id);
                }
                // Gemini cannot be started without the tools it is denied. So every use of one is looked at here as well: what it
                // is, and where it leads.
                Out::Line(Line::Tool(u, went)) => {
                    let ground = if ["Read", "Grep"].contains(&u.tool.as_str()) { agy::ground(&j.s, &u.path) } else { agy::Ground::Open };
                    if !gemini::looks(&u.tool) || ground == agy::Ground::Closed || ground == agy::Ground::Elsewhere && went == Went::Done {
                        return Err(Trouble::Other);
                    }
                    if ground == agy::Ground::Elsewhere {
                        open.push(u.id.clone());
                    } else if u.tool == "Read" && u.path.is_empty() {
                        unnamed.push(u.id.clone());
                    } else if u.tool == "Read" && u.id != "null" {
                        seen.push(u.id.clone());
                    }
                    if u.tool != gemini::ASKS {
                        now = Some(step(&u, &j.s.chats));
                    }
                }
                Out::Line(Line::Again(f)) => again = Some(f),
                Out::Line(Line::End(Ok(_))) if !open.is_empty() || unnamed.iter().any(|i| !seen.contains(i)) => return Err(Trouble::Other),
                Out::Line(Line::End(Ok(t))) if wrong.is_none() => return Ok(tidy(&t).ok_or(Trouble::Nonsense)),
                Out::Line(Line::End(Ok(_) | Err(Fault::Other))) | Out::Gone => return Err(trouble(wrong.or(again).unwrap_or(Fault::Other))),
                Out::Line(Line::End(Err(f))) => return Err(trouble(f)),
                // With Gemini a line may be the use of a tool, and this one was not looked at.
                Out::Long if j.s.maker == Maker::Gemini => return Err(Trouble::Other),
                // It has read a large file, or the memory of something that is of no interest here.
                Out::Long | Out::Line(Line::Got(_) | Line::May { .. } | Line::Other) => {}
            },
        }
    }
}

/// Give the worker a job under a number of the shell's own. It waits behind those that are there.
pub fn work(s: &Setup, id: u32, job: String, post: Post<News>) {
    BENCH.work(Job { s: s.clone(), id, text: job, post });
}
/// End that job, or take it out of the row. `Work::Done` with `Trouble::Stopped` follows.
pub fn stop(id: u32) {
    BENCH.stop(id);
}

// The one that hands words to another chat.

/// What has become of the words. That they were sent is what the tool says, and not what the model says of it. Where they go, and
/// which words, is decided here: it has to ask before it sends (`ASKS`), and what it wrote itself is replaced by what he said.
fn hand(r: &'static Rules, s: &Setup, chat: &str, words: &str) -> Result<News, Trouble> {
    // Gemini reaches no chat. Nobody offers it either (`Maker::takes`).
    if s.maker != Maker::Claude {
        return Err(Trouble::Other);
    }
    if (r.room)() < r.start {
        return Err(Trouble::Memory);
    }
    let home = (r.home)();
    let exe = find(s, &home).ok_or(Trouble::Missing)?;
    let (tx, rx) = channel();
    let tell = move |o| {
        let _ = tx.send(o);
    };
    let run = Running::start(&exe, Kind::Teller, s, &home, tell).map_err(|e| {
        eprintln!("cannot start the one that tells: {}", e.kind());
        Trouble::Other
    })?;
    run.ask(&hand_over(chat, words));
    let mut end = Instant::now() + r.tell_time;
    let (mut wrong, mut tried, mut sent) = (None, None::<Use>, None::<News>);
    // The one use that was allowed. There is never a second one, not even if the first one failed: it may have arrived all the same.
    let mut allowed = None::<String>;
    loop {
        match rx.recv_timeout(end.saturating_duration_since(Instant::now())) {
            Err(_) => return sent.ok_or_else(|| if offline() { Trouble::Offline } else { Trouble::Slow }),
            Ok(Out::Line(Line::Ready(t))) => {
                // Both, and nothing else. Without them it would only talk about it.
                if t.len() != 2 || !TELLING.split(',').all(|l| t.iter().any(|t| t == l)) {
                    return Err(Trouble::Other);
                }
            }
            Ok(Out::Line(Line::Said { uses, fault })) => {
                wrong = fault.or(wrong);
                for u in uses {
                    match u.tool.as_str() {
                        "ListAgents" => {}
                        "SendMessage" if tried.as_ref().is_none_or(|t| t.id == u.id) => tried = Some(u),
                        // It has to ask for this one too, and is told no.
                        "SendMessage" if allowed.is_some() && sent.is_none() => {}
                        // Never a second message, whatever it has in mind.
                        _ => return sent.ok_or(Trouble::Other),
                    }
                }
            }
            Ok(Out::Line(Line::May { ask, what })) => {
                let name = clean(called(&what.to));
                let answer = |l: String| drop(run.to.send(l));
                if what.tool != "SendMessage" || allowed.is_some() {
                    answer(line::deny(&ask, "Not allowed. It is one message to one chat, and nothing else."));
                } else if same_chat(&name, chat) {
                    answer(line::allow(&ask, &what.to, &format!("{HE_SAID}\n{words}")));
                    // It may ask before it has said what it uses.
                    allowed = Some(what.id.clone());
                    tried = Some(what);
                } else {
                    answer(line::deny(&ask, "Not allowed. He has named another chat."));
                    return if name.is_empty() { Err(Trouble::Nobody) } else { Ok(News::Called(name, words.into())) };
                }
            }
            Ok(Out::Line(Line::Got(v))) => match tried.as_ref().and_then(|u| Some((u, v.iter().find(|g| g.0 == u.id)?.1))) {
                Some((u, true)) => {
                    let name = clean(called(&u.to));
                    // A version that did not ask: it is too late, and all that is left is to say so.
                    if allowed.as_ref() != Some(&u.id) {
                        if !same_chat(&name, chat) {
                            return Err(Trouble::Elsewhere);
                        }
                        if !same_words(&u.words, words) {
                            return Err(Trouble::Changed);
                        }
                    }
                    sent = Some(News::Told(Ok(cut(&name, 60))));
                    // It has a moment to say its last word. Nobody needs to hear it.
                    end = end.min(Instant::now() + Duration::from_secs(3));
                }
                Some((_, false)) => tried = None,
                None => {}
            },
            Ok(Out::Line(Line::End(r))) => {
                return sent.ok_or(match (r, wrong) {
                    (Ok(t), None) if line::unsent(&t) => Trouble::Nobody,
                    (Ok(_), None) => Trouble::Nonsense,
                    (Err(Fault::Other) | Ok(_), Some(f)) => trouble(f),
                    (Err(f), _) => trouble(f),
                })
            }
            Ok(Out::Gone) => return sent.ok_or(trouble(wrong.unwrap_or(Fault::Other))),
            Ok(Out::Long | Out::Line(Line::Again(_) | Line::Tool(..) | Line::Other)) => {}
        }
    }
}
/// Whether the message is what he said and nothing else, with or without our line in front of it.
fn same_words(message: &str, words: &str) -> bool {
    let plain = |s: &str| s.split_whitespace().collect::<Vec<_>>().join(" ");
    let (message, words) = (plain(message), plain(words));
    message == words || message == format!("{HE_SAID} {words}")
}
/// Hand these words to the one chat of that name.
pub fn tell(s: &Setup, chat: String, words: String, post: Post<News>) {
    let s = s.clone();
    thread("brain tell", move || post(hand(&LIVE, &s, &chat, &words).unwrap_or_else(|t| News::Told(Err(t)))));
}

/// All of these start `examples/fake_brain.rs` and nothing else: every `Setup` here has its path.
/// The one that is asked what comes next in a window. One process for one job, which ends when this is dropped.
pub struct Helper {
    rules: &'static Rules,
    exe: PathBuf,
    s: Setup,
    run: Running,
    from: Receiver<Out>,
    answered: u32,
}
impl Helper {
    pub fn start(s: &Setup) -> Result<Helper, Trouble> {
        Helper::start_with(&LIVE, s)
    }
    fn start_with(rules: &'static Rules, s: &Setup) -> Result<Helper, Trouble> {
        if (rules.room)() < rules.start {
            return Err(Trouble::Memory);
        }
        let home = (rules.home)();
        let exe = find(s, &home).ok_or(Trouble::Missing)?;
        // Here and not only in the settings: nothing else starts one.
        if !may_pilot_at(&home, s) {
            return Err(Trouble::Other);
        }
        Helper::begin(rules, s, &exe, &home)
    }
    /// For the check itself, which has to find out whether it may.
    pub fn on_trial(s: &Setup) -> Result<Helper, Trouble> {
        let home = (LIVE.home)();
        let exe = find(s, &home).ok_or(Trouble::Missing)?;
        Helper::begin(&LIVE, s, &exe, &home)
    }
    fn begin(rules: &'static Rules, s: &Setup, exe: &Path, home: &Path) -> Result<Helper, Trouble> {
        let (tx, from) = channel();
        let tell = move |o| {
            let _ = tx.send(o);
        };
        let run = Running::start(exe, Kind::Pilot, s, home, tell).map_err(|e| {
            eprintln!("cannot start the pilot: {}", e.kind());
            Trouble::Other
        })?;
        Ok(Helper { rules, exe: exe.into(), s: s.clone(), run, from, answered: 0 })
    }
    /// Ask, and wait for the answer. `on`: nobody has stopped it.
    pub fn ask(&mut self, text: &str, png: Option<&[u8]>, on: &dyn Fn() -> bool) -> Result<String, Trouble> {
        match self.ask_once(text, png, on) {
            // It does not know the model, and says so before it has read anything. Once more, without a name.
            Err(Fault::Model) if self.s.maker == Maker::Gemini && self.answered == 0 && agy::unknown(Kind::Pilot, &self.s) => {
                // The very same program, so what was found out about it still holds.
                *self = Helper::begin(self.rules, &self.s.clone(), &self.exe.clone(), &(self.rules.home)())?;
                self.ask_once(text, png, on).map_err(trouble)?
            }
            Err(f) => Err(trouble(f)),
            Ok(r) => r,
        }
    }
    /// The inner one is what is wrong with it for good, the outer one what it said itself.
    fn ask_once(&mut self, text: &str, png: Option<&[u8]>, on: &dyn Fn() -> bool) -> Result<Result<String, Trouble>, Fault> {
        let google = self.s.maker == Maker::Gemini;
        match png {
            // Nobody knows how it would take one, so none ever goes to it.
            Some(_) if google => return Ok(Err(Trouble::Other)),
            Some(p) => drop(self.run.to.send(line::ask_with(text, p))),
            None => self.run.ask(text),
        }
        // It writes longer answers than the quick one, and the first one waits for the start.
        let end = Instant::now() + if self.answered == 0 { self.rules.first } else { self.rules.next } * 2;
        let (mut wrong, mut again) = (None, None);
        loop {
            if !on() {
                return Ok(Err(Trouble::Stopped));
            }
            if (self.rules.room)() < self.rules.keep {
                return Ok(Err(Trouble::Memory));
            }
            match self.from.recv_timeout(Duration::from_millis(50)) {
                Err(RecvTimeoutError::Timeout) if Instant::now() < end => {}
                Err(RecvTimeoutError::Timeout) => return Ok(Err(wrong.or(again).map(trouble).unwrap_or_else(|| if offline() { Trouble::Offline } else { Trouble::Slow }))),
                // One tool, and nothing it says is taken. Also one that it only tried, and was refused: something in the window may
                // have talked it into that.
                Ok(Out::Line(Line::Ready(t))) if !t.is_empty() => return Ok(Err(Trouble::Other)),
                Ok(Out::Line(Line::Said { uses, .. })) if !uses.is_empty() => return Ok(Err(Trouble::Other)),
                Ok(Out::Line(Line::Tool(..))) => return Ok(Err(Trouble::Other)),
                Ok(Out::Line(Line::Said { fault, .. })) => wrong = fault.or(wrong),
                Ok(Out::Line(Line::Again(f))) => again = Some(f),
                Ok(Out::Line(Line::End(r))) => {
                    self.answered += 1;
                    return match (r, wrong) {
                        (Ok(t), None) => Ok(Ok(if google { gemini::unfenced(&t).to_string() } else { t })),
                        (Err(Fault::Other), None) if google => Err(again.unwrap_or(Fault::Other)),
                        (Ok(_) | Err(Fault::Other), Some(f)) | (Err(f), _) => Err(f),
                    };
                }
                Ok(Out::Line(_)) => {}
                Ok(Out::Long) => return Ok(Err(Trouble::Nonsense)),
                Ok(Out::Gone) | Err(RecvTimeoutError::Disconnected) => return Err(wrong.or(again).unwrap_or(Fault::Other)),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;

    /// Beside the tests and always the same one, so that not every run leaves another one behind.
    fn home() -> PathBuf {
        std::env::current_exe().unwrap().with_file_name("brain-tests")
    }
    fn plenty() -> u64 {
        99 * GB
    }
    const fn rules() -> Rules {
        Rules { home, room: plenty, look: Duration::from_millis(30), step: Duration::ZERO, ..AS_IT_IS }
    }
    static USUAL: Rules = rules();

    /// It is built with the tests, but not when only one of them is asked for by its name.
    fn fake() -> PathBuf {
        let me = std::env::current_exe().unwrap();
        me.ancestors().map(|p| p.join(r"examples\fake_brain.exe")).find(|p| p.is_file()).expect("examples/fake_brain is not built: run all tests of this crate once")
    }
    fn setup(how: &str) -> Setup {
        let _ = std::fs::create_dir_all(home());
        let at = |n: &str| {
            let p = home().join(n);
            let _ = std::fs::create_dir_all(&p);
            p.to_string_lossy().into_owned()
        };
        Setup { maker: Maker::Claude, plan: false, path: fake().to_string_lossy().into_owned(), model: format!("fake-{how}"), effort: String::new(), work_model: format!("fake-{how}"), pilot_model: format!("fake-{how}"), pilot: false, folder: at("his work"), chats: at("his chats"), anyone: false }
    }
    fn listener() -> (Post<News>, Receiver<News>) {
        let (tx, rx) = channel();
        let tx = Mutex::new(tx);
        (Arc::new(move |n| drop(tx.lock().unwrap().send(n))), rx)
    }
    /// Long: the laptop may be busy with other things.
    fn news(rx: &Receiver<News>) -> News {
        rx.recv_timeout(Duration::from_secs(60)).expect("no news")
    }
    fn answer(rx: &Receiver<News>, id: u32) -> Result<String, Trouble> {
        match news(rx) {
            News::Quick(n, r) => {
                assert_eq!(n, id);
                r
            }
            n => panic!("{n:?}"),
        }
    }
    /// `fake_brain` answers with its own number, how many questions it had, and the question.
    fn whose(r: Result<String, Trouble>) -> (u32, u32, String) {
        let t = r.expect("an answer");
        let mut p = t.splitn(3, ' ');
        (p.next().unwrap().parse().unwrap(), p.next().unwrap().parse().unwrap(), p.next().unwrap().into())
    }
    fn gone(pid: u32) -> bool {
        use windows::Win32::Foundation::{CloseHandle, WAIT_OBJECT_0};
        use windows::Win32::System::Threading::{OpenProcess, WaitForSingleObject, PROCESS_SYNCHRONIZE};
        unsafe {
            let Ok(h) = OpenProcess(PROCESS_SYNCHRONIZE, false, pid) else { return true };
            let w = WaitForSingleObject(h, 10_000);
            let _ = CloseHandle(h);
            w == WAIT_OBJECT_0
        }
    }
    fn until(what: impl Fn() -> bool) -> bool {
        (0..2000).any(|_| what() || {
            std::thread::sleep(Duration::from_millis(5));
            false
        })
    }

    /// As the check itself starts one: what is tried here is not whether it may.
    fn helper(how: &str) -> Helper {
        Helper::begin(&USUAL, &setup(how), &fake(), &home()).unwrap()
    }
    /// The switch in the settings and the start ask the same: a PASS for the very program that would run, whoever made it.
    #[test]
    fn without_a_pass_for_this_program_nobody_is_let_in() {
        let d = std::env::temp_dir().join(format!("smooth pass {}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let (one, two) = (google("good"), d.join(r"other\agy.exe"));
        std::fs::create_dir_all(two.parent().unwrap()).unwrap();
        std::fs::copy(fake(), &two).unwrap();
        let other = Setup { path: two.to_string_lossy().into_owned(), ..one.clone() };
        let claude = setup("good");
        // Not asked yet what it is: the screen does not know, and says so.
        assert_eq!(is_held_at(&d, &other), None);
        for s in [&one, &other, &claude] {
            assert!(!may_pilot_at(&d, s), "{:?} without any PASS", s.maker);
            assert_eq!(is_held_at(&d, s), Some(false));
        }
        assert_eq!(Helper::start_with(&USUAL, &claude).err(), Some(Trouble::Other), "Claude is no exception");
        // A PASS for one agy.exe is none for the other, and none for Claude.
        agy::note_checked(&d, Path::new(&one.path), true).unwrap();
        for (s, may) in [(&one, true), (&other, false), (&claude, false)] {
            assert_eq!((may_pilot_at(&d, s), is_held_at(&d, s)), (may, Some(may)), "{}", s.path);
        }
        assert_eq!(is_held_at(&d, &Setup { path: d.join("agy.exe").to_string_lossy().into_owned(), ..one }), Some(false), "not there");
        let _ = std::fs::remove_dir_all(&d);
    }
    #[test]
    fn the_pilot_has_nothing_in_its_hands() {
        let v = Maker::Claude.options(Kind::Pilot, &Setup { pilot_model: "haiku".into(), ..Default::default() }).unwrap();
        assert_eq!(
            v,
            [
                "-p", "--model", "haiku", "--effort", "low", "--tools", "", "--setting-sources", "", "--strict-mcp-config", "--disable-slash-commands", "--no-session-persistence", "--no-chrome", "--system-prompt", PILOT, "--input-format", "stream-json", "--output-format",
                "stream-json", "--verbose"
            ]
        );
        assert_eq!(Maker::Claude.options(Kind::Pilot, &Setup::default()).unwrap()[2], "sonnet");
        let vars = own_vars(Kind::Pilot);
        assert!(vars.contains(&("MAX_THINKING_TOKENS", "0")) && vars.contains(&("CLAUDE_CODE_MAX_OUTPUT_TOKENS", "6000")) && vars.len() == 6);
        assert!(own_vars(Kind::Quick).contains(&("CLAUDE_CODE_MAX_OUTPUT_TOKENS", "1000")));
        for how in ["tools", "uses"] {
            assert_eq!(helper(how).ask("x", None, &|| true), Err(Trouble::Other), "{how}");
        }
        // One of Google that nobody has checked is not even started.
        let s = google("good");
        let _ = agy::note_checked(&home(), Path::new(&s.path), false);
        assert!(!may_pilot_at(&home(), &s));
        assert_eq!(Helper::start_with(&USUAL, &s).err(), Some(Trouble::Other));
        agy::note_checked(&home(), Path::new(&s.path), true).unwrap();
        let on = || true;
        let mut h = Helper::start_with(&USUAL, &Setup { pilot_model: "fake-good".into(), ..s.clone() }).unwrap();
        let first = h.ask(r#"{"goal":"one"}"#, None, &on).unwrap();
        assert!(first.contains("You work inside one window") && first.contains("You use no tools") && first.ends_with("\n{\"goal\":\"one\"}"), "{first}");
        assert!(h.ask(r#"{"goal":"two"}"#, None, &on).unwrap().ends_with(" 2 {\"goal\":\"two\"}"), "told once, and the same one");
        assert_eq!(h.ask("x", Some(b"png"), &on), Err(Trouble::Other), "no picture ever goes to it");
        drop(h);
        assert!(std::fs::read_to_string(home().join(r"gemini-inside\GEMINI.md")).unwrap().starts_with("You work inside one window"));
        for (how, want) in [
            ("fence", Ok("{\"say\":\"hi\"}".to_string())),
            // A tool that it was refused ends it here, whatever it says afterwards.
            ("refused", Err(Trouble::Other)),
            ("refused2", Err(Trouble::Other)),
            ("runs", Err(Trouble::Other)),
            ("reads", Err(Trouble::Other)),
            ("opens", Err(Trouble::Other)),
            ("helper", Err(Trouble::Other)),
            ("auto", Err(Trouble::Other)),
            ("limit", Err(Trouble::Limit)),
            ("signedout", Err(Trouble::SignedOut)),
            ("long", Err(Trouble::Nonsense)),
            // Asked again without a name, once.
            ("unknown4", Ok("fine".to_string())),
        ] {
            let mut h = Helper::start_with(&USUAL, &Setup { pilot_model: format!("fake-{how}"), ..s.clone() }).unwrap();
            assert_eq!(h.ask("x", None, &on), want, "{how}");
        }
        let _ = agy::note_checked(&home(), Path::new(&s.path), false);
    }
    #[test]
    fn the_pilot_is_one_process_from_begin_to_end() {
        let mut h = helper("good");
        let (a, one, q) = whose(h.ask("first", None, &|| true));
        let (b, two, _) = whose(h.ask("second", None, &|| true));
        assert_eq!((a == b, one, two, q.as_str()), (true, 1, 2, "first"));
        drop(h);
        assert!(gone(a));
    }
    #[test]
    fn the_pilot_stops_at_once() {
        let since = Instant::now();
        assert_eq!(helper("silence").ask("x", None, &|| since.elapsed() < Duration::from_millis(200)), Err(Trouble::Stopped));
        assert!(since.elapsed() < Duration::from_secs(10));
        assert_eq!(helper("exit").ask("x", None, &|| true), Err(Trouble::Other));
        assert_eq!(helper("signedout").ask("x", None, &|| true), Err(Trouble::SignedOut));
        static NONE: Rules = Rules { room: || GB, ..rules() };
        assert_eq!(Helper::start_with(&NONE, &setup("good")).err(), Some(Trouble::Memory));
    }
    #[test]
    fn his_notes_are_handed_over_as_text() {
        let d = std::env::temp_dir().join(format!("smooth guide {}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let at = d.to_string_lossy().into_owned();
        assert_eq!(guide(&at), "");
        assert_eq!((guide(""), guide("Z:\\not there")), (String::new(), String::new()));
        std::fs::write(d.join("CLAUDE.md"), "\u{feff}# \u{628}\u{64a}\u{62a}\r\nMara is my sister.\u{7}\n").unwrap();
        assert!(guide(&at).ends_with("stays as it is.\n# \u{628}\u{64a}\u{62a}\nMara is my sister."), "{}", guide(&at));
        // Very long, and cut in the middle of a letter.
        std::fs::write(d.join("CLAUDE.md"), "\u{628}".repeat(90_000)).unwrap();
        let s = Setup { folder: at.clone(), ..Default::default() };
        assert!((GUIDE..GUIDE + 400).contains(&guide(&at).chars().count()));
        // With the longest one everything still fits into one command line.
        let all: usize = Maker::Claude.options(Kind::Worker, &s).unwrap().iter().map(|o| o.encode_utf16().count() + 2 * o.matches('"').count() + 3).sum();
        assert!(all < 30_000, "{all}");
        let _ = std::fs::remove_dir_all(&d);
    }
    /// If one of these lines changes, somebody has changed what Claude may do on this laptop.
    #[test]
    fn it_gets_no_more_than_this() {
        let s = Setup { model: "haiku".into(), work_model: "sonnet".into(), ..Default::default() };
        let line = |k| Maker::Claude.options(k, &s).unwrap();
        assert_eq!(
            line(Kind::Quick),
            [
                "-p", "--model", "haiku", "--effort", "low", "--tools", "", "--setting-sources", "", "--strict-mcp-config", "--disable-slash-commands", "--no-session-persistence", "--no-chrome", "--system-prompt", &system(false, false), "--input-format", "stream-json",
                "--output-format", "stream-json", "--verbose"
            ]
        );
        let closed = closed();
        for part in [
            "Read(//**/*secret*),Read(**/*[sS][eE][cC][rR][eE][tT]*),",
            "Read(//**/*creds*),Read(**/*[cC][rR][eE][dD][sS]*),",
            "Read(//**/*.pw),Read(**/*.[pP][wW]),",
            "Read(//**/id_rsa*),Read(**/[iI][dD]_[rR][sS][aA]*),",
            ",Read(~/AppData/**),Read(**/[aA][pP][pP][dD][aA][tT][aA]/**),",
            ",Read(~/.ssh/**),Read(**/.[sS][sS][hH]/**),",
        ] {
            assert!(closed.contains(part), "{part}");
        }
        assert!(closed.ends_with(",Grep(glob:*),Grep(type:*)"));
        // Nothing in it can end a rule early or begin another one.
        assert!(CLOSED.iter().chain(PLACES).all(|n| !n.contains(['(', ')', ',', '/', '\\', '[', '!']) && *n == n.trim()));
        assert_eq!(closed.matches("Read(").count(), 2 * (CLOSED.len() + PLACES.len()));
        let told = WORKER.replace("{}", "(he has not said where they are, so leave them out)");
        // Reading is allowed nowhere by name: then it is only allowed in the folder that it starts in.
        assert_eq!(
            line(Kind::Worker),
            [
                "-p", "--model", "sonnet", "--tools", "Read,Grep,Glob,WebSearch", "--allowedTools", "WebSearch", "--disallowedTools", &closed, "--strict-mcp-config", "--disable-slash-commands", "--no-session-persistence",
                "--no-chrome", "--setting-sources", "", "--settings", r#"{"disableAllHooks":true}"#, "--permission-mode", "default", "--append-system-prompt", &told, "--input-format", "stream-json", "--output-format",
                "stream-json", "--verbose"
            ]
        );
        // His old chats are the one other folder, and an option stands behind it.
        let at = std::env::temp_dir().to_string_lossy().into_owned();
        let told = WORKER.replace("{}", &at);
        assert_eq!(
            Maker::Claude.options(Kind::Worker, &Setup { chats: at.clone(), ..s.clone() }).unwrap(),
            [
                "-p", "--model", "sonnet", "--tools", "Read,Grep,Glob,WebSearch", "--allowedTools", "WebSearch", "--disallowedTools", &closed, "--add-dir", &at, "--strict-mcp-config", "--disable-slash-commands",
                "--no-session-persistence", "--no-chrome", "--setting-sources", "", "--settings", r#"{"disableAllHooks":true}"#, "--permission-mode", "default", "--append-system-prompt", &told, "--input-format", "stream-json",
                "--output-format", "stream-json", "--verbose"
            ]
        );
        assert!(!Maker::Claude.options(Kind::Worker, &Setup { chats: r"Z:\not there".into(), ..s.clone() }).unwrap().contains(&"--add-dir".to_string()));
        assert_eq!(
            line(Kind::Teller),
            [
                "-p", "--model", "haiku", "--tools", "ListAgents,SendMessage", "--allowedTools", "ListAgents", "--permission-prompt-tool", "stdio", "--settings", r#"{"permissions":{"ask":["SendMessage"]}}"#, "--setting-sources",
                "", "--strict-mcp-config", "--disable-slash-commands", "--no-session-persistence", "--no-chrome", "--system-prompt", TELLER, "--input-format", "stream-json", "--output-format", "stream-json", "--verbose"
            ]
        );
        // The name of a model cannot bring an option in.
        for bad in ["", " ", "--tools", "-x", "a b", "haiku\n--tools", "a\"b", &"m".repeat(81)] {
            assert_eq!(Maker::Claude.options(Kind::Quick, &Setup { model: bad.into(), ..Default::default() }).unwrap()[2], "sonnet", "{bad}");
        }
        assert_eq!(model("claude-sonnet-5-6[1m]", "haiku"), "claude-sonnet-5-6[1m]");
    }
    #[test]
    fn it_is_started_with_that_and_little_around_it() {
        static Q: Quick = Quick::new(&USUAL);
        let (post, rx) = listener();
        let s = setup("args");
        let id = Q.ask(&s, "x".into(), post);
        let t = answer(&rx, id).unwrap();
        let mut parts = t.split('\u{1}');
        let (at, vars) = (parts.next().unwrap(), parts.next().unwrap());
        assert_eq!(parts.collect::<Vec<_>>(), Maker::Claude.options(Kind::Quick, &s).unwrap(), "it arrives in the same pieces");
        assert_eq!(Path::new(at).file_name().unwrap(), "brain");
        let vars: Vec<&str> = vars.split(',').collect();
        for v in &vars {
            let ours = own_vars(Kind::Quick).iter().any(|o| format!("{}={}", o.0, o.1) == *v);
            assert!(ours || KEPT.iter().any(|k| k.eq_ignore_ascii_case(v)), "{v}");
        }
        for o in ["DISABLE_AUTOUPDATER=1", "CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC=1", "CLAUDE_CODE_DISABLE_AUTO_MEMORY=1", "CLAUDE_CODE_MAX_OUTPUT_TOKENS=1000", "MAX_THINKING_TOKENS=0"] {
            assert!(vars.contains(&o), "{o}");
        }
        assert!(!own_vars(Kind::Teller).iter().any(|v| v.0.contains("NONESSENTIAL")), "it would not find the other chats");
        Q.send(Order::Forget);
    }
    #[test]
    fn one_process_answers_several_times() {
        static Q: Quick = Quick::new(&USUAL);
        let (post, rx) = listener();
        let s = setup("good");
        let id = Q.ask(&s, r#"{"said":"one"}"#.into(), post.clone());
        let (pid, n, said) = whose(answer(&rx, id));
        assert_eq!((n, said.as_str()), (1, r#"{"said":"one"}"#));
        for i in 2..=8 {
            let id = Q.ask(&s, format!("تمام {i}"), post.clone());
            assert_eq!(whose(answer(&rx, id)), (pid, i, format!("تمام {i}")));
        }
        // It had eight. The next one gets a fresh one.
        assert!(gone(pid));
        let id = Q.ask(&s, "nine".into(), post.clone());
        let (other, n, _) = whose(answer(&rx, id));
        assert!(other != pid && n == 1);
        Q.send(Order::Forget);
        assert!(gone(other) && until(|| lock(&Q.to).is_none()), "nothing is left of it");
        assert!(rx.recv_timeout(Duration::from_millis(50)).is_err());
    }
    /// What was asked by hand is in the memory of the process that was asked. Somebody else gets another one.
    #[test]
    fn a_stranger_never_gets_the_process_of_the_hand() {
        static Q: Quick = Quick::new(&USUAL);
        let (post, rx) = listener();
        for s in [setup("good"), google("good")] {
            let other = Setup { anyone: true, ..s.clone() };
            let one = |s: &Setup| {
                let id = Q.ask(s, "x".into(), post.clone());
                let (pid, n, _) = whose(answer(&rx, id));
                (pid, n)
            };
            let hand = one(&s);
            let stranger = one(&other);
            assert!(hand.1 == 1 && stranger.1 == 1 && hand.0 != stranger.0 && gone(hand.0));
            // Two of the same kind after each other stay with one.
            assert_eq!(one(&other), (stranger.0, 2));
            let again = one(&s);
            assert!(again.1 == 1 && again.0 != stranger.0 && gone(stranger.0));
            // One that is still busy with the hand's question is not waited for either.
            let _ = Q.ask(&s, "by hand".into(), post.clone());
            let (pid, n) = one(&other);
            assert!(n == 1 && pid != again.0 && gone(again.0));
            Q.send(Order::Forget);
            assert!(until(|| lock(&Q.to).is_none()));
            // Warmed and not asked: for whoever comes first.
            Q.warm(&s);
            assert_eq!(one(&other).1, 1);
            assert_eq!(one(&s).1, 1);
            Q.send(Order::Forget);
            assert!(until(|| lock(&Q.to).is_none()));
        }
    }
    #[test]
    fn it_is_warm_when_the_question_comes() {
        static R: Rules = Rules { rest: Duration::from_millis(1500), ..rules() };
        static Q: Quick = Quick::new(&R);
        let (post, rx) = listener();
        let s = setup("good");
        for _ in 0..20 {
            Q.warm(&s);
        }
        let id = Q.ask(&s, "x".into(), post.clone());
        let (pid, n, _) = whose(answer(&rx, id));
        assert_eq!(n, 1);
        // And it goes by itself when nobody asks any more, without a word.
        assert!(gone(pid) && until(|| lock(&Q.to).is_none()));
        assert!(rx.try_recv().is_err());
    }
    #[test]
    fn the_newest_question_counts() {
        static Q: Quick = Quick::new(&USUAL);
        let (post, rx) = listener();
        let s = setup("slow");
        let first = Q.ask(&s, "one".into(), post.clone());
        std::thread::sleep(Duration::from_millis(100));
        let (second, third) = (Q.ask(&s, "two".into(), post.clone()), Q.ask(&s, "three".into(), post));
        assert!(first < second && second < third);
        assert_eq!(whose(answer(&rx, third)).2, "three");
        assert!(rx.recv_timeout(Duration::from_millis(400)).is_err(), "nothing about the older ones");
        Q.send(Order::Forget);
    }
    #[test]
    fn what_goes_wrong_has_a_name() {
        static R: Rules = Rules { first: Duration::from_secs(20), ..rules() };
        static Q: Quick = Quick::new(&R);
        let (post, rx) = listener();
        for (how, want) in [
            ("pieces", None),
            ("babble", None),
            ("cut", Some(Trouble::Other)),
            ("exit", Some(Trouble::Other)),
            ("signedout", Some(Trouble::SignedOut)),
            ("signedout2", Some(Trouble::SignedOut)),
            ("limit", Some(Trouble::Limit)),
            ("toolong", Some(Trouble::Nonsense)),
            ("long", Some(Trouble::Nonsense)),
            // What it says with a tool in its hands is not taken.
            ("tools", Some(Trouble::Other)),
            ("uses", Some(Trouble::Other)),
        ] {
            let id = Q.ask(&setup(how), "hello".into(), post.clone());
            let r = answer(&rx, id);
            match want {
                None => assert_eq!(whose(r).2, "hello", "{how}"),
                Some(t) => {
                    assert_eq!(r, Err(t), "{how}");
                    assert!(until(|| lock(&Q.to).is_none()), "after an error nothing is kept: {how}");
                }
            }
        }
        Q.send(Order::Forget);
        assert!(rx.recv_timeout(Duration::from_millis(50)).is_err());
    }
    #[test]
    fn silence_ends() {
        static R: Rules = Rules { first: Duration::from_millis(700), ..rules() };
        static Q: Quick = Quick::new(&R);
        let (post, rx) = listener();
        let id = Q.ask(&setup("silence"), "x".into(), post.clone());
        let r = answer(&rx, id);
        assert!(matches!(r, Err(Trouble::Slow | Trouble::Offline)), "{r:?}");
        assert!(until(|| lock(&Q.to).is_none()));
        // It said why it was silent.
        let id = Q.ask(&setup("offline"), "x".into(), post);
        let r = answer(&rx, id);
        assert!(matches!(r, Err(Trouble::Offline | Trouble::Slow)), "{r:?}");
    }
    #[test]
    fn forgetting_ends_it_at_once() {
        static Q: Quick = Quick::new(&USUAL);
        Q.send(Order::Forget);
        assert!(lock(&Q.to).is_none(), "there was nothing to forget");
        let (post, rx) = listener();
        let id = Q.ask(&setup("silence"), "x".into(), post);
        std::thread::sleep(Duration::from_millis(200));
        let t = Instant::now();
        Q.send(Order::Forget);
        assert_eq!(answer(&rx, id), Err(Trouble::Stopped));
        assert!(t.elapsed() < Duration::from_secs(20));
    }
    #[test]
    fn without_memory_it_is_not_there() {
        static ROOM: AtomicU32 = AtomicU32::new(19);
        static R: Rules = Rules { room: || ROOM.load(SeqCst) as u64 * GB / 10, ..rules() };
        static Q: Quick = Quick::new(&R);
        let (post, rx) = listener();
        let s = setup("good");
        let id = Q.ask(&s, "x".into(), post.clone());
        assert_eq!(answer(&rx, id), Err(Trouble::Memory));
        ROOM.store(20, SeqCst);
        let id = Q.ask(&s, "x".into(), post.clone());
        let (pid, ..) = whose(answer(&rx, id));
        // Enough to stay, too little to begin.
        ROOM.store(16, SeqCst);
        let id = Q.ask(&s, "y".into(), post.clone());
        assert_eq!(whose(answer(&rx, id)).0, pid);
        ROOM.store(14, SeqCst);
        assert!(gone(pid), "looked at every five seconds");
        assert!(rx.try_recv().is_err());
    }
    #[test]
    fn only_claude_code_is_started() {
        static Q: Quick = Quick::new(&USUAL);
        let (post, rx) = listener();
        let mut s = setup("good");
        let copy = |name: &str| {
            let p = home().join(name);
            let _ = std::fs::create_dir_all(p.parent().unwrap());
            std::fs::copy(fake(), &p).unwrap();
            p
        };
        // It says another name when it is called like this.
        let other = copy(r"other\other_program.exe");
        // The desktop program is never asked: these would answer rightly.
        let (a, b) = (copy(r"AnthropicClaude\claude.exe"), copy(r"desk\claude.exe"));
        std::fs::create_dir_all(home().join(r"desk\resources")).unwrap();
        std::fs::write(home().join(r"desk\resources\app.asar"), "x").unwrap();
        for p in [other.to_string_lossy().as_ref(), a.to_string_lossy().as_ref(), b.to_string_lossy().as_ref(), r"C:\nothing\claude.exe", r"\\server\share\claude.exe", "claude.exe", "fake_brain", &s.folder.clone()] {
            s.path = p.into();
            let id = Q.ask(&s, "x".into(), post.clone());
            assert_eq!(answer(&rx, id), Err(Trouble::Missing), "{p}");
        }
        let good = copy(r"tools\claude.exe");
        assert_eq!(proven(Maker::Claude, &good, &home()), Some(good.clone()));
        // From memory, once it was looked for.
        s.path = good.to_string_lossy().into_owned();
        assert_eq!(find(&s, &home()), Some(good));
    }
    #[test]
    fn where_it_is_looked_for() {
        let root = home().join("places");
        let pack = root.join(r"local\Microsoft\WinGet\Packages");
        for d in ["Anthropic.ClaudeCode_x", "Somebody.Else_x", "Anthropic.Claude_x"] {
            std::fs::create_dir_all(pack.join(d)).unwrap();
        }
        let v = places(&|k| match k {
            "USERPROFILE" => Some(root.join("me")),
            "LOCALAPPDATA" => Some(root.join("local")),
            "PATH" => Some(r"C:\one;D:\two".into()),
            _ => None,
        });
        assert_eq!(
            v,
            [
                root.join(r"me\.local\bin\claude.exe"),
                root.join(r"local\Microsoft\WinGet\Links\claude.exe"),
                pack.join(r"Anthropic.ClaudeCode_x\claude.exe"),
                r"C:\one\claude.exe".into(),
                r"D:\two\claude.exe".into()
            ]
        );
        assert!(places(&|_| None).is_empty());
    }
    /// The bar is killed, and what it had started is gone. `fake_brain hold` is the bar here.
    #[test]
    fn nothing_of_it_outlives_the_bar() {
        use std::os::windows::process::CommandExt;
        let mut bar = Command::new(fake()).arg("hold").creation_flags(0x0800_0000).stdin(Stdio::null()).stdout(Stdio::piped()).spawn().unwrap();
        let mut l = String::new();
        BufReader::new(bar.stdout.take().unwrap()).read_line(&mut l).unwrap();
        let pid: u32 = l.trim().parse().unwrap();
        // Held from here, so that its number cannot belong to somebody else.
        use windows::Win32::Foundation::{CloseHandle, WAIT_OBJECT_0, WAIT_TIMEOUT};
        use windows::Win32::System::Threading::{OpenProcess, WaitForSingleObject, PROCESS_SYNCHRONIZE};
        unsafe {
            let h = OpenProcess(PROCESS_SYNCHRONIZE, false, pid).unwrap();
            assert_eq!(WaitForSingleObject(h, 200), WAIT_TIMEOUT, "it runs");
            bar.kill().unwrap();
            assert_eq!(WaitForSingleObject(h, 10_000), WAIT_OBJECT_0);
            let _ = CloseHandle(h);
        }
        bar.wait().unwrap();
    }

    fn all_work(rx: &Receiver<News>) -> Vec<Work> {
        let mut v = vec![];
        loop {
            let News::Work(w) = news(rx) else { panic!() };
            let last = matches!(w, Work::Done(..));
            v.push(w);
            if last {
                return v;
            }
        }
    }
    #[test]
    fn the_worker_says_what_it_does() {
        static B: Bench = Bench::new(&USUAL);
        let (post, rx) = listener();
        B.work(Job { s: setup("work"), id: 7, text: "look for it".into(), post });
        let v = all_work(&rx);
        let step = |s: &str| Work::Step(7, s.into());
        assert_eq!(v.first(), Some(&Work::Began(7)));
        assert_eq!(v[1..v.len() - 1], [step("Thinking"), step("Reading a note.txt"), step("Searching your chats"), step("Searching your files"), step("Searching the web")]);
        assert_eq!(v.last(), Some(&Work::Done(7, Ok("look for it\nfound in two places".into()))));
        assert!(until(|| lock(&B.row).as_ref().is_some_and(|r| !r.runs)));
    }
    #[test]
    fn not_too_many_words_about_it() {
        static R: Rules = Rules { step: Duration::from_secs(30), ..rules() };
        static B: Bench = Bench::new(&R);
        let (post, rx) = listener();
        B.work(Job { s: setup("work"), id: 1, text: "x".into(), post });
        assert_eq!(all_work(&rx).iter().filter(|w| matches!(w, Work::Step(..))).count(), 1);
    }
    #[test]
    fn jobs_wait_in_a_row() {
        static B: Bench = Bench::new(&USUAL);
        let (post, rx) = listener();
        let job = |id, how: &str| Job { s: setup(how), id, text: format!("job {id}"), post: post.clone() };
        B.work(job(1, "silence"));
        assert_eq!(news(&rx), News::Work(Work::Began(1)));
        for id in 2..=6 {
            B.work(job(id, "good"));
        }
        // There is no more room.
        B.work(job(7, "good"));
        assert_eq!(news(&rx), News::Work(Work::Done(7, Err(Trouble::Other))));
        // One goes out of the row, then the first one is ended, and the others follow.
        B.stop(3);
        assert_eq!(news(&rx), News::Work(Work::Done(3, Err(Trouble::Stopped))));
        B.stop(99);
        B.stop(1);
        assert_eq!(news(&rx), News::Work(Work::Done(1, Err(Trouble::Stopped))));
        for id in [2, 4, 5, 6] {
            let v = all_work(&rx);
            assert_eq!(v[0], Work::Began(id));
            assert!(matches!(v.last(), Some(Work::Done(n, Ok(_))) if *n == id), "{v:?}");
        }
    }
    #[test]
    fn the_worker_has_its_limits() {
        static ROOM: AtomicU32 = AtomicU32::new(24);
        static R: Rules = Rules { room: || ROOM.load(SeqCst) as u64 * GB / 10, work_time: Duration::from_secs(8), ..rules() };
        static B: Bench = Bench::new(&R);
        let (post, rx) = listener();
        let job = |id, how: &str| Job { s: setup(how), id, text: "x".into(), post: post.clone() };
        B.work(job(1, "work"));
        assert_eq!(news(&rx), News::Work(Work::Waits(1)));
        assert!(rx.recv_timeout(Duration::from_millis(150)).is_err(), "said once");
        B.stop(1);
        assert_eq!(news(&rx), News::Work(Work::Done(1, Err(Trouble::Stopped))));
        B.work(job(2, "work"));
        assert_eq!(news(&rx), News::Work(Work::Waits(2)));
        ROOM.store(25, SeqCst);
        assert!(matches!(all_work(&rx).last(), Some(Work::Done(2, Ok(_)))));
        // A tool more than it should have, or one that is used and was not told of.
        for (id, how, why) in [(3, "worktools", Trouble::Other), (4, "workuses", Trouble::Other), (5, "signedout", Trouble::SignedOut), (6, "exit", Trouble::Other), (7, "silence", Trouble::Slow)] {
            B.work(job(id, how));
            assert_eq!(all_work(&rx).last(), Some(&Work::Done(id, Err(why))), "{how}");
        }
        // A long line is a large file that it has read, and no trouble.
        B.work(job(8, "worklong"));
        assert!(matches!(all_work(&rx).last(), Some(Work::Done(8, Ok(_)))));
        // Something went wrong, and it went on all the same.
        B.work(job(10, "workagain"));
        assert!(matches!(all_work(&rx).last(), Some(Work::Done(10, Ok(_)))));
        let mut j = job(9, "work");
        j.s.folder = String::new();
        B.work(j);
        assert_eq!(all_work(&rx), [Work::Done(9, Err(Trouble::Other))]);
    }
    #[test]
    fn the_numbers_that_were_agreed() {
        let (r, s) = (&LIVE, Duration::from_secs);
        assert_eq!((r.start, r.keep, r.work_room, r.most), (2_000_000_000, 1_500_000_000, 2_500_000_000, 8));
        assert_eq!((r.first, r.next, r.rest, r.work_time, r.step), (s(25), s(15), s(150), s(900), s(2)));
    }
    #[test]
    fn a_step_never_tells_where() {
        let u = |tool: &str, path: &str| step(&Use { tool: tool.into(), path: path.into(), ..Default::default() }, r"C:\Me\chats\");
        assert_eq!(u("Read", r"D:\secret place\a.txt"), "Reading a.txt");
        assert_eq!(u("Read", r"D:/secret place/a.txt"), "Reading a.txt");
        assert_eq!(u("Read", "c:/me/CHATS/one.jsonl"), "Searching your chats");
        assert_eq!(u("Read", r"C:\Me\chats of others\one.txt"), "Reading one.txt");
        assert_eq!((u("Grep", r"C:\Me\chats").as_str(), u("Glob", "").as_str(), u("Grep", r"D:\secret place").as_str()), ("Searching your chats", "Searching your files", "Searching your files"));
        assert!(u("Read", &format!(r"D:\{}.txt", "x".repeat(300))).chars().count() < 60);
        assert_eq!(tidy(" One.  \r\n\r\n\r\n\r\nTwo\u{202e}. ").as_deref(), Some("One.\n\nTwo."));
        assert_eq!(tidy(" \n \u{200b}\n"), None);
    }
    #[test]
    fn words_for_another_chat() {
        static R: Rules = Rules { tell_time: Duration::from_secs(20), ..rules() };
        const WORDS: &str = "Start with \"the\" fence.\nابدأ";
        let s = setup("x");
        let told = |name: &str| Ok(News::Told(Ok(name.to_string())));
        // What `fake_brain` was answered when it asked: how often yes.
        for (chat, want, yes) in [
            ("Garden", told("Garden"), 1),
            // The same name with a few words around it.
            ("the garden chat", told("Garden"), 1),
            // The only one that fits is another one. Nothing goes there, and he hears how it is called.
            ("Shed", Ok(News::Called("Garden Shed [old]".into(), WORDS.into())), 0),
            // It fails, and it wants to try again.
            ("Failing", Err(Trouble::Nobody), 1),
            ("Nobody", Err(Trouble::Nobody), 0),
            // It says that it has, and it has not.
            ("Liar", Err(Trouble::Nonsense), 0),
            // It says that it has not, and it has.
            ("Modest", told("Modest"), 1),
            ("Without", Err(Trouble::Other), 0),
            // A second one after the first, and one before the first has arrived.
            ("Twice", told("Twice"), 1),
            ("Twins", told("Twins"), 1),
            // It asks for something else as well.
            ("Handyman", told("Handyman"), 1),
            // It asks before it says what it uses.
            ("Hasty", told("Hasty"), 1),
            // It has put other words in it, or something in front of them. They do not go out.
            ("Changer", told("Changer"), 1),
            ("Adder", told("Adder"), 1),
            ("Signedout", Err(Trouble::SignedOut), 0),
            // A version that sends and does not ask. What it did is looked at afterwards.
            ("Old Garden", told("Old Garden"), 0),
            ("Old Twice", told("Old Twice"), 0),
            ("Old Stray", Err(Trouble::Elsewhere), 0),
            ("Old Changer", Err(Trouble::Changed), 0),
            ("Old Adder", Err(Trouble::Changed), 0),
        ] {
            let heard = home().join("hey-claude").join(format!("{chat}.txt"));
            let _ = std::fs::remove_file(&heard);
            assert_eq!(hand(&R, &s, chat, WORDS), want, "{chat}");
            let heard = std::fs::read_to_string(&heard).unwrap_or_default();
            let n = |t: &str| heard.matches(t).count();
            assert_eq!(n(r#""behavior":"allow""#), yes, "{chat}: {heard}");
            // His words, letter by letter, and none of its own.
            assert_eq!(n(&format!(r#""message":"{HE_SAID}\nStart with \"the\" fence.\nابدأ""#)), yes, "{chat}: {heard}");
            assert_eq!(n("in my words") + n("every") + n("as you like"), 0, "{chat}: {heard}");
            // The second one, and the other tool, were refused and not only left without an answer. After "Shed" it is ended at once.
            if chat != "Shed" {
                assert_eq!(n(r#""behavior":"deny""#), ["Failing", "Twins", "Handyman"].contains(&chat) as usize, "{chat}: {heard}");
            }
        }
        static NONE: Rules = Rules { room: || GB, ..rules() };
        assert_eq!(hand(&NONE, &s, "Garden", "x"), Err(Trouble::Memory));
    }

    /// The same `fake_brain`, which plays agy if it is called so.
    fn google(how: &str) -> Setup {
        static AGY: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();
        let exe = AGY.get_or_init(|| {
            let p = home().join(r"google\agy.exe");
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::copy(fake(), &p).unwrap();
            p
        });
        Setup { maker: Maker::Gemini, path: exe.to_string_lossy().into_owned(), ..setup(how) }
    }
    #[test]
    fn gemini_answers_several_times() {
        static Q: Quick = Quick::new(&USUAL);
        let (post, rx) = listener();
        let s = google("good");
        let id = Q.ask(&s, r#"{"said":"one"}"#.into(), post.clone());
        let (pid, n, said) = whose(answer(&rx, id));
        // It has no other way to be told who it is, and hears it once.
        assert!(n == 1 && said.starts_with("You are Gemini, ") && said.ends_with("\n{\"said\":\"one\"}"), "{said}");
        let id = Q.ask(&s, r#"{"said":"تمام"}"#.into(), post.clone());
        assert_eq!(whose(answer(&rx, id)), (pid, 2, r#"{"said":"تمام"}"#.into()));
        // Another helper, or another model, is another process.
        let id = Q.ask(&setup("good"), "x".into(), post.clone());
        assert_eq!(whose(answer(&rx, id)).2, "x");
        assert!(gone(pid));
        Q.send(Order::Forget);
        assert!(std::fs::read_to_string(home().join(r"gemini\GEMINI.md")).unwrap().starts_with("You are Gemini, "));
    }
    #[test]
    fn gemini_is_started_with_that_and_little_around_it() {
        static Q: Quick = Quick::new(&USUAL);
        let (post, rx) = listener();
        let s = google("args");
        let id = Q.ask(&s, "x".into(), post);
        let t = answer(&rx, id).unwrap();
        let mut parts = t.split('\u{1}');
        let (at, vars) = (parts.next().unwrap(), parts.next().unwrap());
        assert_eq!(parts.collect::<Vec<_>>(), Maker::Gemini.options(Kind::Quick, &s).unwrap(), "it arrives in the same pieces");
        assert_eq!(Path::new(at).file_name().unwrap(), "gemini");
        let vars: Vec<&str> = vars.split(',').collect();
        assert!(vars.contains(&"AGY_CLI_DISABLE_AUTO_UPDATE=true"));
        assert!(vars.iter().all(|v| v.starts_with("AGY_") || KEPT.iter().any(|k| k.eq_ignore_ascii_case(v))), "{vars:?}");
        Q.send(Order::Forget);
    }
    #[test]
    fn what_goes_wrong_with_gemini_has_a_name() {
        static Q: Quick = Quick::new(&USUAL);
        let (post, rx) = listener();
        for (how, want) in [
            ("fence", Ok("{\"say\":\"hi\"}")),
            // It tried, was refused, and went on.
            ("refused", Ok("fine")),
            ("refused2", Ok("fine")),
            // One that does something, one that was let through, and one of which nobody knows.
            ("runs", Err(Trouble::Other)),
            ("reads", Err(Trouble::Other)),
            ("reads2", Err(Trouble::Other)),
            ("helper", Err(Trouble::Other)),
            // It goes to open an address, or a place on another computer.
            ("opens", Err(Trouble::Other)),
            ("unc", Err(Trouble::Other)),
            // It has not taken our settings.
            ("auto", Err(Trouble::Other)),
            ("signedout", Err(Trouble::SignedOut)),
            ("limit", Err(Trouble::Limit)),
            ("limit2", Err(Trouble::Limit)),
            ("offline", Err(Trouble::Offline)),
            ("exit", Err(Trouble::Other)),
            ("cut", Err(Trouble::Other)),
            ("canceled", Err(Trouble::Other)),
            ("long", Err(Trouble::Nonsense)),
            // Started once more, without a name.
            ("unknown1", Ok("fine")),
            ("unknown2", Ok("fine")),
        ] {
            let id = Q.ask(&google(how), "hello".into(), post.clone());
            assert_eq!(answer(&rx, id), want.map(String::from), "{how}");
            if want.is_err() {
                assert!(until(|| lock(&Q.to).is_none()), "after an error nothing is kept: {how}");
            }
        }
        // The next time it is not asked for that model at all.
        assert!(!Maker::Gemini.options(Kind::Quick, &google("unknown1")).unwrap().contains(&"--model".to_string()));
        Q.send(Order::Forget);
        assert!(rx.recv_timeout(Duration::from_millis(50)).is_err());
    }
    #[test]
    fn only_agy_is_started() {
        let good = PathBuf::from(google("x").path);
        assert_eq!(proven(Maker::Gemini, &good, &home()), Some(good.clone()));
        // It is not Claude Code, and Claude Code is not agy, whatever it is called.
        assert_eq!((proven(Maker::Claude, &good, &home()), proven(Maker::Gemini, &fake(), &home())), (None, None));
        let other = home().join(r"google other\agy.exe");
        std::fs::create_dir_all(other.parent().unwrap()).unwrap();
        std::fs::copy(fake(), &other).unwrap();
        assert_eq!(proven(Maker::Gemini, &other, &home()), None);
        for p in ["agy.exe", r"\\server\share\agy.exe", r"C:\nothing\agy.exe"] {
            assert_eq!(proven(Maker::Gemini, Path::new(p), &home()), None, "{p}");
        }
    }
    #[test]
    fn gemini_works_in_the_folder_and_nowhere_else() {
        static B: Bench = Bench::new(&USUAL);
        let (post, rx) = listener();
        let mut id = 0;
        let mut work = |how: &str| {
            id += 1;
            B.work(Job { s: google(how), id, text: "look for it".into(), post: post.clone() });
            all_work(&rx)
        };
        let v = work("work");
        let steps: Vec<&str> = v.iter().filter_map(|w| if let Work::Step(_, s) = w { Some(s.as_str()) } else { None }).collect();
        assert_eq!(steps, ["Thinking", "Reading plan.txt", "Searching your chats", "Searching your files", "Searching the web"]);
        assert!(matches!(v.last(), Some(Work::Done(1, Ok(t))) if t == "told\nfound in two places"), "{v:?}");
        // The file with its settings is gone with it.
        assert!(!home().join(r"gemini-work\settings.json").exists());
        for (how, want) in [
            ("workruns", None),
            ("workcloses", None),
            // Outside, and it was let through.
            ("workstrays", None),
            // Outside, and nobody said what became of it; or it was let through and failed.
            ("workhides", None),
            ("workfails", None),
            // It has read something and never said what. That it says so only once is enough.
            ("workmute", None),
            ("workonce", Some("fine")),
            // Too long to be read, so nobody knows what it was.
            ("worklong", None),
            ("workopens", None),
            ("workunc", None),
            ("workrefused", Some("fine")),
            ("unknown3", Some("fine")),
        ] {
            let v = work(how);
            let Some(Work::Done(_, r)) = v.last() else { panic!() };
            assert_eq!(r.as_deref().ok(), want, "{how}: {r:?}");
        }
        // Words for a chat go nowhere.
        assert_eq!(hand(&USUAL, &google("good"), "Garden", "x"), Err(Trouble::Other));
    }
    #[test]
    fn long_lines_are_not_kept() {
        let out = Mutex::new(vec![]);
        let line = r#"{"type":"system","subtype":"init","tools":[]}"#;
        let text = format!("{line}\n{}\n{line}\n{}\n\n{line}", "x".repeat(LINE + 1), "y".repeat(3 * LINE));
        listen(Maker::Claude, BufReader::with_capacity(1000, text.as_bytes()), &|o| out.lock().unwrap().push(format!("{o:?}")));
        let v = out.into_inner().unwrap();
        assert_eq!(v, ["Line(Ready([]))", "Long", "Line(Ready([]))", "Long", "Line(Other)", "Line(Ready([]))"]);
    }
}
