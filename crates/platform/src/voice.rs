//! Hears "open Chrome": the speech engine that comes with Windows, in a helper process that lives only while it listens.
//!
//! The helper is this same program with `--listen`. The memory of the engine goes with it, and so do its faults. It gets
//! the names through its input, answers in short lines, and ends by itself: when its input closes and after `LIMIT`. It
//! can hear nothing but an opening word and one of these names. The sound is neither kept nor sent.
//!
//! Where `ears.txt` lies next to the program, `ears.py` is started instead: it understands any sentence, on this computer
//! too, and speaks the same lines. When it cannot be had, the engine of Windows steps in. It is also what waits for "Hey
//! Claude" (or whatever `smooth_core::who` says), if that was switched on, and what tells whose voice it was.
use crate::util::thread;
use crate::Post;
use smooth_core::ask::{sayable, OPENING};
use smooth_core::who;
use std::io::{BufRead, BufReader, Read, Write};
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};
use std::sync::atomic::{AtomicU32, Ordering::SeqCst};
use std::sync::{Condvar, Mutex, OnceLock};
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Win32::Foundation::E_FAIL;
use windows::Win32::Media::Speech::*;
use windows::Win32::System::Com::*;
use windows::Win32::System::Threading::{GetCurrentProcess, TerminateProcess, CREATE_NO_WINDOW};

#[derive(Clone, Debug, PartialEq)]
pub enum Heard {
    /// The microphone is open, and it was not a moment ago.
    On,
    /// How loud it is, 0–1.
    Level(f32),
    /// Somebody said the wake word. All that follows belongs to the turn that comes with it.
    Wake,
    /// Only the name was said, and nobody has gone on. The microphone stays open. Comes once at the most, and never where the
    /// name did not sound like him. Whoever wants to say something now asks with `hold`.
    Alone,
    /// He speaks while the bar greets him: it is to be still. What he says is heard.
    Over,
    /// The sentence is over, and it is being read.
    Wait,
    /// The free ears could not. From here on it is the engine of Windows, which only knows the names. No helper says this.
    Names,
    /// What it sounds like so far.
    Words(String),
    /// It may just as well have been this, in the other language. Comes before `Said`.
    Else(String),
    /// The voice was compared, and it is his. Comes before `Said`. Nobody says this where his voice was not learned, or where it
    /// is not sure whose it was.
    His,
    /// Somebody spoke, but said none of the names clearly enough.
    Missed,
    /// What was said, and whether that is certain enough to do it at once.
    Said(String, bool),
    End(Why),
}
impl Heard {
    /// Nothing comes after this, and the microphone is closed. An order that is not certain is one of them: it waits for
    /// the hand, and what is said meanwhile must not become another.
    pub fn last(&self) -> bool {
        matches!(self, Heard::Said(..) | Heard::End(_))
    }
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Why {
    /// Nobody said anything.
    Quiet,
    /// It has listened for as long as it may.
    Time,
    Microphone,
    Engine,
    /// Somebody else was speaking.
    Other,
}
/// No longer than this in all, and no longer than that without a word.
const LIMIT: Duration = Duration::from_secs(12);
/// The free ears close the microphone after 20 seconds themselves, and may then read what was said for 20 more.
const LIMIT_FREE: Duration = Duration::from_secs(42);
/// So much longer where it was called by its name: the greeting, during which it hears nothing, and the second before.
const GREETS: Duration = Duration::from_secs(8);
const QUIET: Duration = Duration::from_secs(8);
/// A microphone that has not begun by then is not going to.
const PATIENCE: Duration = Duration::from_secs(4);
/// An order begins with the sound of the voice, about 100 ms after it. Later than this, in milliseconds, it was said in
/// the middle of something else: "we need to start working" is not "start Word".
const FIRST: u64 = 400;

// The side of the taskbar.

static TURN: AtomicU32 = AtomicU32::new(0);
static HELPER: Mutex<Option<(u32, Child)>> = Mutex::new(None);
/// Which waiting for the wake word is going on, and who does it.
static WATCH: AtomicU32 = AtomicU32::new(0);
static WATCHER: Mutex<Option<(u32, Child)>> = Mutex::new(None);

/// The input of the helper that was called by its name. When it goes, the helper goes.
static INPUT: Mutex<Option<(u32, ChildStdin)>> = Mutex::new(None);
/// What it answers to "hold": whether it hears nothing from now on.
static HOLDS: (Mutex<Option<bool>>, Condvar) = (Mutex::new(None), Condvar::new());

/// The helper as it was when this program was built. Another one is not started.
const EARS: &str = include_str!("../../../ears/ears.py");
/// A whole path on a drive with a letter: nothing from the folder it runs in, and nothing from the network. Even asking
/// whether a file on another computer exists sends it our name.
pub(crate) fn local(p: &Path) -> bool {
    use std::path::{Component, Prefix};
    p.has_root() && matches!(p.components().next(), Some(Component::Prefix(x)) if matches!(x.kind(), Prefix::Disk(_))) && !p.components().any(|c| c == Component::ParentDir)
}
/// What `ears.txt` says: where Python is, the folder with the wake word, and the folder with what it takes to read on the
/// graphics card. The second and the third may be missing.
struct Free {
    python: PathBuf,
    script: PathBuf,
    wake: Option<PathBuf>,
    card: Option<PathBuf>,
    /// His voice was learned, so whoever calls has to be him.
    his: bool,
}
fn free() -> Option<Free> {
    let here = std::env::current_exe().ok()?.parent()?.to_path_buf();
    let text = std::fs::read_to_string(here.join("ears.txt")).ok()?;
    let mut l = text.lines().map(|l| l.trim_start_matches('\u{feff}').trim());
    let python = PathBuf::from(l.next()?);
    if !local(&python) || !python.file_name().is_some_and(|n| n.eq_ignore_ascii_case("python.exe")) || !python.is_file() {
        return None;
    }
    let script = here.join("ears.py");
    if std::fs::read_to_string(&script).ok()?.replace('\r', "") != EARS.replace('\r', "") {
        return None;
    }
    let mut folder = |files: &[&str]| l.next().map(PathBuf::from).filter(|p| local(p) && files.iter().all(|f| p.join(f).is_file()));
    let wake = folder(&[who::model(), "melspectrogram.onnx", "embedding_model.onnx"]);
    let his = wake.as_ref().is_some_and(|w| w.join("his.npz").is_file());
    Some(Free { python, script, wake, his, card: folder(&["bin/cublas64_12.dll", "best/model.bin"]) })
}
impl Free {
    fn command(&self) -> Command {
        let mut c = Command::new(&self.python);
        // Nothing from the folder it is started in, and nothing from the settings of Python.
        c.args(["-I", "-X", "utf8"]).arg(&self.script);
        if let Some(card) = &self.card {
            c.arg("--card").arg(card);
        }
        c
    }
}
/// Where Python is, and whether there is a wake word. Looked up once: this is asked many times a second. Whenever a helper
/// is really started, all of it is looked at again.
fn known() -> Option<&'static (String, bool)> {
    // One for each of the two names it may have.
    static KNOWN: [OnceLock<(String, bool)>; 2] = [const { OnceLock::new() }; 2];
    let known = &KNOWN[who::maker() as usize];
    if let Some(k) = known.get() {
        return Some(k);
    }
    // Not remembered while it is not there: it may come later.
    free().map(|f| known.get_or_init(|| (f.python.to_string_lossy().into_owned(), f.wake.is_some())))
}
/// Whether his voice was learned. Asked anew: it decides what may be done without a hand, and counts from the moment on in
/// which the file is there.
pub fn knows_him() -> bool {
    free().is_some_and(|f| f.his)
}
/// The program that has the microphone while the free ears listen.
pub fn listener() -> Option<String> {
    known().map(|k| k.0.clone())
}
/// Whether there is somebody who can wait for the wake word.
pub fn can_wake() -> bool {
    known().is_some_and(|k| k.1)
}

/// Start listening for these names, as they are written on the screen. What comes back carries the number that is
/// returned, so that an answer to an earlier question can be told from one to this.
pub fn listen(names: Vec<String>, post: Post<(u32, Heard)>) -> u32 {
    begin(None, names, post)
}
/// Without the wake word, and still only for his voice: for his yes, and for what he says after a reply.
pub fn listen_his(names: Vec<String>, post: Post<(u32, Heard)>) -> u32 {
    HIS.store(true, SeqCst);
    begin(None, names, post)
}
/// The same with the sound of a file, for checks.
pub fn listen_to(file: &str, names: Vec<String>, post: Post<(u32, Heard)>) -> u32 {
    begin(Some(file.into()), names, post)
}
static HIS: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
fn begin(file: Option<String>, names: Vec<String>, post: Post<(u32, Heard)>) -> u32 {
    stop();
    let his = HIS.swap(false, SeqCst);
    let me = TURN.fetch_add(1, SeqCst) + 1;
    thread("voice", move || {
        let free = free().is_some_and(|f| ask(me, Some(&f), file.as_deref(), his, &names, &post).unwrap_or(false));
        // The voice of Windows cannot tell who speaks, so it does not take over here.
        if !free && his {
            post((me, Heard::End(Why::Engine)));
            return end(me);
        }
        if !free {
            post((me, Heard::Names));
        }
        if !free && !ask(me, None, file.as_deref(), false, &names, &post).unwrap_or(false) {
            // It went without a last word, or was never there.
            post((me, Heard::End(Why::Engine)));
        }
        end(me);
    });
    me
}
/// Whether that listening is still the newest one.
pub fn current(turn: u32) -> bool {
    TURN.load(SeqCst) == turn
}
/// Close the microphone. Nothing that comes after this belongs to anybody.
pub fn stop() {
    TURN.fetch_add(1, SeqCst);
    if let Some((_, c)) = HELPER.lock().unwrap().as_mut() {
        let _ = c.kill();
    }
}
/// Say something to the helper of this turn. Whether it is there to hear it.
fn tell(turn: u32, line: &str) -> bool {
    let mut to = INPUT.lock().unwrap();
    to.as_mut().filter(|t| t.0 == turn).is_some_and(|t| t.1.write_all(line.as_bytes()).is_ok())
}
/// The bar is about to say `says`, with the sound in the file `sound`, and that is not to be taken for a sentence. `true`:
/// nothing of it is heard as one, until `go_on`, or for 6 seconds if that never comes. With the file the helper knows its own
/// voice from his, and says `Over` when he speaks into it. `false`: somebody has begun to speak in this very moment, or nobody answers
/// within `most`. Then nothing is to be heard from the bar. It waits, so not from the window.
pub fn hold(turn: u32, most: Duration, sound: &Path, says: &str) -> bool {
    let (answer, news) = &HOLDS;
    *answer.lock().unwrap() = None;
    if !current(turn) || !tell(turn, &format!("hold\t{}\t{says}\n", sound.display())) {
        return false;
    }
    let mut a = news.wait_timeout_while(answer.lock().unwrap(), most, |a| a.is_none()).unwrap().0;
    let holds = a.take() == Some(true);
    drop(a);
    if !holds {
        // It may still do it, only later.
        go_on(turn);
    }
    holds
}
/// It is quiet again, and what is said now counts. All its clocks begin anew.
pub fn go_on(turn: u32) {
    tell(turn, "go on\n");
}
/// The answer to "hold", if this line is one.
fn holds(l: &str) -> Option<bool> {
    match l.trim_end() {
        "held" => Some(true),
        "busy" => Some(false),
        _ => None,
    }
}
fn end(me: u32) {
    let helper = HELPER.lock().unwrap().take_if(|h| h.0 == me);
    if let Some((_, mut c)) = helper {
        let _ = c.kill();
        let _ = c.wait();
    }
}
fn start(mut c: Command) -> std::io::Result<(Child, ChildStdin, ChildStdout)> {
    let mut c = c.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).creation_flags(CREATE_NO_WINDOW.0).spawn()?;
    match (c.stdin.take(), c.stdout.take()) {
        (Some(to), Some(from)) => Ok((c, to, from)),
        _ => {
            let _ = c.kill();
            Err(std::io::ErrorKind::BrokenPipe.into())
        }
    }
}
/// Whether it was heard out to the end, or nobody wants to know any more. The free ears may say that they cannot: that is
/// not told to anybody, because somebody else is asked then.
fn ask(me: u32, free: Option<&Free>, file: Option<&str>, his: bool, names: &[String], post: &Post<(u32, Heard)>) -> std::io::Result<bool> {
    let c = match free {
        Some(f) => {
            let mut c = f.command();
            c.args(file.iter().flat_map(|f| ["--file", f]));
            if let Some(folder) = f.wake.as_ref().filter(|_| his) {
                c.arg("--whose").arg(folder);
            }
            c
        }
        None => {
            let mut c = Command::new(std::env::current_exe()?);
            c.arg("--listen").args(file);
            c
        }
    };
    let (mut c, mut to, from) = start(c)?;
    {
        let mut h = HELPER.lock().unwrap();
        if TURN.load(SeqCst) != me {
            let _ = c.kill();
            return Ok(true);
        }
        *h = Some((me, c));
    }
    let by_hand = free.is_none();
    // It has a clock of its own. This one is for a helper that hangs.
    thread("voice end", move || {
        std::thread::sleep(if by_hand { LIMIT } else { LIMIT_FREE } + Duration::from_secs(1));
        end(me);
    });
    // The free ears know no names: those are put right when the sentence is there.
    let names = if by_hand { sayable(names) } else { vec![] };
    to.write_all((names.join("\n") + "\n\n").as_bytes())?;
    let heard = follow(me, BufReader::new(from).lines(), !by_hand, post);
    // `to` is open until here: when it closes, the helper goes.
    drop(to);
    heard
}
/// Pass on what a helper says, until it has said the last of it.
fn follow(me: u32, lines: impl Iterator<Item = std::io::Result<String>>, free: bool, post: &Post<(u32, Heard)>) -> std::io::Result<bool> {
    for l in lines {
        let l = l?;
        if let Some(h) = holds(&l) {
            *HOLDS.0.lock().unwrap() = Some(h);
            HOLDS.1.notify_all();
        }
        let Some(h) = parse(&l) else { continue };
        if TURN.load(SeqCst) != me {
            return Ok(true);
        }
        if free && h == Heard::End(Why::Engine) {
            return Ok(false);
        }
        let last = h.last();
        post((me, h));
        if last {
            return Ok(true);
        }
    }
    Ok(TURN.load(SeqCst) != me)
}

/// Wait for the wake word from now on, with the microphone open all the time. When it was said, `Wake` comes with the
/// number of a new turn, and that listening goes on in the same breath. Then the waiting is over. With a sound file, that is
/// listened to in place of the microphone, for checks. `names` as in `listen`, in case the engine of Windows has to do it.
pub fn stand_by(file: Option<String>, names: Vec<String>, post: Post<(u32, Heard)>) {
    stand_down();
    let watch = WATCH.fetch_add(1, SeqCst) + 1;
    thread("wake word", move || {
        // After a fault it tries again, and each time it takes longer before it does. A microphone that was unplugged for
        // an hour is found again.
        let mut faults = 0;
        while WATCH.load(SeqCst) == watch {
            let since = Instant::now();
            let after = watched(watch, file.as_deref(), &names, &post).unwrap_or(After::Fault);
            if after == After::Over || file.is_some() {
                return;
            }
            if after == After::Stranger {
                continue;
            }
            if since.elapsed() > Duration::from_secs(60) {
                faults = 0;
            }
            std::thread::sleep(Duration::from_secs([2, 10, 60, 300][faults.min(3)]));
            faults += 1;
        }
    });
}
/// Close that microphone.
pub fn stand_down() {
    WATCH.fetch_add(1, SeqCst);
    if let Some((_, mut c)) = WATCHER.lock().unwrap().take() {
        let _ = c.kill();
        let _ = c.wait();
    }
}
/// What the helper says when the wake word did not sound like the owner of this laptop: how much it did, 0-100.
fn maybe(l: &str) -> Option<u8> {
    l.trim_end().strip_prefix("maybe ")?.parse().ok().filter(|n| *n <= 100)
}
/// Below this it was somebody else, if nothing else could be heard: of 111 voices, two came above it with the wake word.
const SOMEBODY: u8 = 22;
/// Whether it goes on after the wake word. Music and films hide a voice, so while something plays the sentence decides:
/// for that the sound is turned down.
fn goes_on(like: u8, playing: impl Fn() -> bool) -> bool {
    like >= SOMEBODY || playing()
}
/// How a waiting for the wake word was over.
#[derive(PartialEq)]
enum After {
    /// There is no need to wait again: it was said, or nobody wants to know any more.
    Over,
    /// Somebody else said it. It waits again, and at once.
    Stranger,
    /// The microphone or the helper went.
    Fault,
}
fn watched(watch: u32, file: Option<&str>, names: &[String], post: &Post<(u32, Heard)>) -> std::io::Result<After> {
    let Some(f) = free() else { return Ok(After::Over) };
    let Some(folder) = &f.wake else { return Ok(After::Over) };
    let mut c = f.command();
    c.arg("--wake").arg(folder).args(["--name", who::model(), "--greet"]).args(file.iter().flat_map(|f| ["--file", f]));
    let (mut c, to, from) = start(c)?;
    {
        let mut w = WATCHER.lock().unwrap();
        if WATCH.load(SeqCst) != watch {
            let _ = c.kill();
            return Ok(After::Over);
        }
        *w = Some((watch, c));
    }
    let mut lines = BufReader::new(from).lines();
    let mut after = After::Fault;
    while let Some(l) = lines.next() {
        let l = l?;
        match maybe(&l) {
            Some(n) if goes_on(n, crate::audio::playing) => {}
            // Somebody else. Nothing is shown.
            Some(_) => {
                after = After::Stranger;
                break;
            }
            None if parse(&l) == Some(Heard::Wake) => {}
            None => continue,
        }
        // From here on it is the helper of a turn like any other.
        let Some((_, mut c)) = WATCHER.lock().unwrap().take_if(|w| w.0 == watch) else { return Ok(After::Over) };
        stop();
        let me = TURN.fetch_add(1, SeqCst) + 1;
        {
            // Somebody may have pressed the button in between.
            let mut h = HELPER.lock().unwrap();
            if TURN.load(SeqCst) != me {
                let _ = c.kill();
                return Ok(After::Over);
            }
            *h = Some((me, c));
        }
        thread("voice end", move || {
            std::thread::sleep(LIMIT_FREE + GREETS + Duration::from_secs(1));
            end(me);
        });
        *INPUT.lock().unwrap() = Some((me, to));
        post((me, Heard::Wake));
        let heard = follow(me, lines, true, post).unwrap_or(false);
        // The one after this may have begun already.
        INPUT.lock().unwrap().take_if(|t| t.0 == me);
        if !heard {
            end(me);
            post((me, Heard::Names));
            if !ask(me, None, file, false, names, post).unwrap_or(false) {
                post((me, Heard::End(Why::Engine)));
            }
        }
        end(me);
        return Ok(After::Over);
    }
    drop(to);
    if let Some((_, mut c)) = WATCHER.lock().unwrap().take_if(|w| w.0 == watch) {
        let _ = c.kill();
        let _ = c.wait();
    }
    // It was sent away from here, or it went by itself.
    Ok(if WATCH.load(SeqCst) != watch { After::Over } else { after })
}

// What is said between the two.

fn line(h: &Heard) -> String {
    match h {
        Heard::On => "on".into(),
        Heard::Level(v) => format!("level {:.0}", v * 100.0),
        Heard::Wake => "wake".into(),
        Heard::Alone => "alone".into(),
        Heard::Over => "over".into(),
        Heard::His => "his".into(),
        Heard::Wait => "wait".into(),
        Heard::Names => String::new(),
        Heard::Words(t) => format!("words {t}"),
        Heard::Else(t) => format!("else {t}"),
        Heard::Missed => "missed".into(),
        Heard::Said(t, true) => format!("said {t}"),
        Heard::Said(t, false) => format!("perhaps {t}"),
        Heard::End(w) => format!("end {}", WHY.iter().find(|x| x.1 == *w).map_or("", |x| x.0)),
    }
}
const WHY: [(&str, Why); 5] = [("quiet", Why::Quiet), ("time", Why::Time), ("microphone", Why::Microphone), ("engine", Why::Engine), ("other", Why::Other)];
/// Anything that is not exactly one of these lines is nothing.
pub fn parse(l: &str) -> Option<Heard> {
    let (what, rest) = l.trim_end().split_once(' ').unwrap_or((l.trim_end(), ""));
    let words = |t: &str| Some(t.trim().to_string()).filter(|t| !t.is_empty());
    Some(match (what, rest) {
        ("on", "") => Heard::On,
        ("level", n) => Heard::Level(n.parse::<u8>().ok().filter(|n| *n <= 100)? as f32 / 100.0),
        ("wake", "") => Heard::Wake,
        ("alone", "") => Heard::Alone,
        ("over", "") => Heard::Over,
        ("his", "") => Heard::His,
        ("wait", "") => Heard::Wait,
        ("words", t) => Heard::Words(words(t)?),
        ("else", t) => Heard::Else(words(t)?),
        ("missed", "") => Heard::Missed,
        ("said", t) => Heard::Said(words(t)?, true),
        ("perhaps", t) => Heard::Said(words(t)?, false),
        ("end", w) => Heard::End(WHY.iter().find(|x| x.0 == w)?.1),
        _ => return None,
    })
}

// The side of the helper.

/// `--listen`: names come in, one in a line, up to an empty one; what was heard goes out. With a file, that is listened to.
pub fn child(file: Option<&str>) {
    // Neither a device nor a driver that hangs may keep the microphone open: these two threads wait for nobody.
    std::thread::spawn(|| {
        std::thread::sleep(LIMIT);
        say(Heard::End(Why::Time));
        die();
    });
    let mut from = BufReader::new(std::io::stdin());
    let names: Vec<String> = from.by_ref().lines().map_while(|l| l.ok().filter(|l| !l.is_empty())).take(1000).collect();
    std::thread::spawn(move || {
        let _ = std::io::copy(&mut from, &mut std::io::sink());
        die();
    });
    say(Heard::End(hear(file, &names, &mut say)));
    die();
}
fn say(h: Heard) {
    let mut o = std::io::stdout().lock();
    if writeln!(o, "{}", line(&h)).and_then(|_| o.flush()).is_err() {
        die();
    }
}
/// At once, whatever the engine is doing. What it may have learned is not saved either.
fn die() {
    let _ = unsafe { TerminateProcess(GetCurrentProcess(), 0) };
}

/// Listen until something was said, and tell why it ended otherwise. For a file: until its end.
pub fn hear(file: Option<&str>, names: &[String], say: &mut dyn FnMut(Heard)) -> Why {
    let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
    let Ok((r, c, g)) = engine(names) else { return Why::Engine };
    attend(&r, &c, &g, file, say).unwrap_or(Why::Microphone)
}
const RULE: u32 = 1;
/// The engine with the one sentence it knows. The microphone is not open yet.
fn engine(names: &[String]) -> Result<(ISpRecognizer, ISpRecoContext, ISpRecoGrammar)> {
    unsafe {
        let all: ISpObjectTokenCategory = CoCreateInstance(&SpObjectTokenCategory, None, CLSCTX_ALL)?;
        all.SetId(SPCAT_RECOGNIZERS, false)?;
        let find = |attribute: PCWSTR| {
            let mut t = None;
            all.EnumTokens(attribute, PCWSTR::null()).and_then(|e| e.Next(1, &mut t, None)).ok().and(t)
        };
        // American, or else British.
        let us = find(w!("Language=409")).map(|t| (t, 0x409));
        let (token, language) = us.or_else(|| find(w!("Language=809")).map(|t| (t, 0x809))).ok_or(E_FAIL)?;
        let r: ISpRecognizer = CoCreateInstance(&SpInprocRecognizer, None, CLSCTX_ALL)?;
        r.SetRecognizer(&token)?;
        // It is not to learn from whoever speaks.
        for p in [SPPROP_ADAPTATION_ON, SPPROP_PERSISTED_BACKGROUND_ADAPTATION] {
            let _ = r.SetPropertyNum(p, 0);
        }
        let c = r.CreateRecoContext()?;
        let g = c.CreateGrammar(1)?;
        g.ResetGrammar(language)?;
        let (mut start, mut middle) = (SPSTATEHANDLE::default(), SPSTATEHANDLE::default());
        g.GetRule(w!("open"), RULE, (SPRAF_TopLevel.0 | SPRAF_Active.0) as u32, true, &mut start)?;
        g.CreateNewState(start, &mut middle)?;
        let add = |from, to, t: &str| g.AddWordTransition(from, to, &HSTRING::from(t), w!(" "), SPWT_LEXICAL, 1.0, std::ptr::null()).is_ok();
        // A word it cannot take is left out, and all the others stay.
        let words = OPENING.iter().filter(|w| w.is_ascii() && add(start, middle, w)).count();
        let names = names.iter().filter(|n| !n.trim().is_empty() && add(middle, SPSTATEHANDLE::default(), n)).count();
        if words == 0 || names == 0 {
            return Err(E_FAIL.into());
        }
        g.Commit(0)?;
        Ok((r, c, g))
    }
}
/// The bits for these events. Without the two that are always there the engine refuses.
fn interest(events: &[SPEVENTENUM]) -> u64 {
    [SPEI_RESERVED1, SPEI_RESERVED2].iter().chain(events).fold(0, |all, e| all | 1 << e.0)
}
fn attend(r: &ISpRecognizer, c: &ISpRecoContext, g: &ISpRecoGrammar, file: Option<&str>, say: &mut dyn FnMut(Heard)) -> Result<Why> {
    unsafe {
        let what = interest(&[SPEI_START_SR_STREAM, SPEI_END_SR_STREAM, SPEI_SOUND_START, SPEI_SR_AUDIO_LEVEL, SPEI_HYPOTHESIS, SPEI_RECOGNITION, SPEI_FALSE_RECOGNITION]);
        c.SetNotifyWin32Event()?;
        c.SetInterest(what, what)?;
        match file {
            Some(f) => {
                let s: ISpStream = CoCreateInstance(&SpStream, None, CLSCTX_ALL)?;
                s.BindToFile(&HSTRING::from(f), SPFM_OPEN_READONLY, None, None, 0)?;
                r.SetInput(&s, true)?;
            }
            // Without this Windows says that all is well and hears nothing.
            None => r.SetInput(&microphone()?, true)?,
        }
        g.SetRuleIdState(RULE, SPRS_ACTIVE)?;
        let asked = Instant::now();
        let mut last = None::<Instant>;
        // Where in the stream the voice began.
        let mut voice = None::<u64>;
        loop {
            c.WaitForNotifyEvent(200)?;
            loop {
                let (mut e, mut n) = (SPEVENT::default(), 0);
                c.GetEvents(1, &mut e, &mut n)?;
                if n == 0 {
                    break;
                }
                let is = |x: SPEVENTENUM| e._bitfield & 0xffff == x.0;
                // What comes with these is ours to give back.
                let phrase = (is(SPEI_HYPOTHESIS) || is(SPEI_RECOGNITION) || is(SPEI_FALSE_RECOGNITION)).then(|| (e.lParam.0 != 0).then(|| ISpRecoResult::from_raw(e.lParam.0 as _))).flatten();
                if phrase.is_some() || is(SPEI_START_SR_STREAM) {
                    last = Some(Instant::now());
                }
                if is(SPEI_START_SR_STREAM) {
                    say(Heard::On);
                } else if is(SPEI_SOUND_START) {
                    voice = Some(e.ullAudioStreamOffset);
                } else if is(SPEI_SR_AUDIO_LEVEL) {
                    say(Heard::Level(e.wParam.0.min(100) as f32 / 100.0));
                } else if is(SPEI_END_SR_STREAM) {
                    return Ok(if file.is_some() { Why::Quiet } else { Why::Microphone });
                } else if is(SPEI_HYPOTHESIS) {
                    if let Some(t) = phrase.and_then(|p| text(&p).ok()) {
                        say(Heard::Words(t));
                    }
                } else if is(SPEI_RECOGNITION) || is(SPEI_FALSE_RECOGNITION) {
                    let said = phrase.filter(|_| is(SPEI_RECOGNITION)).and_then(|p| order(&p, voice.take()).ok().flatten());
                    let h = said.map_or(Heard::Missed, |(t, c)| Heard::Said(t, c));
                    let last = h.last();
                    say(h);
                    // Of a file, all of it.
                    if last && file.is_none() {
                        return Ok(Why::Quiet);
                    }
                }
            }
            match last {
                None if asked.elapsed() > PATIENCE => return Ok(Why::Microphone),
                Some(t) if t.elapsed() > QUIET => return Ok(Why::Quiet),
                _ => {}
            }
        }
    }
}
/// The one that is chosen in the settings of Windows.
fn microphone() -> Result<ISpObjectToken> {
    unsafe {
        let all: ISpObjectTokenCategory = CoCreateInstance(&SpObjectTokenCategory, None, CLSCTX_ALL)?;
        all.SetId(SPCAT_AUDIOIN, false)?;
        let id = all.GetDefaultTokenId()?;
        let t: ISpObjectToken = CoCreateInstance(&SpObjectToken, None, CLSCTX_ALL)?;
        let r = t.SetId(PCWSTR::null(), id, false);
        CoTaskMemFree(Some(id.0 as _));
        r.map(|_| t)
    }
}
fn text(p: &ISpRecoResult) -> Result<String> {
    unsafe {
        let mut t = PWSTR::null();
        // From the first word to the last.
        p.GetText(u32::MAX, u32::MAX, true, &mut t, None)?;
        Ok(crate::util::take(t))
    }
}
/// What was said, if it was clear enough, and whether it was said for itself. `voice`: where in the stream that began.
fn order(p: &ISpRecoResult, voice: Option<u64>) -> Result<Option<(String, bool)>> {
    let t = text(p)?;
    unsafe {
        let f = p.GetPhrase()?;
        let b = &(*f).Base;
        // One clear "start" outweighs a name that was not said at all, so each word of the name has to do.
        let name = opening(&t)..b.Rule.ulCountOfElements as usize;
        let clear = b.Rule.Confidence as i32 > SP_LOW_CONFIDENCE && !name.is_empty() && name.into_iter().all(|i| (*b.pElements.add(i)).ActualConfidence as i32 > SP_LOW_CONFIDENCE);
        // Time comes in steps of 100 ns.
        let ms = |bytes: u64| bytes * b.ulAudioSizeTime as u64 / 10_000 / b.ulAudioSizeBytes.max(1) as u64;
        let first = voice.is_some_and(|v| ms(b.ullAudioStreamPosition.saturating_sub(v)) < FIRST);
        CoTaskMemFree(Some(f as _));
        Ok(clear.then_some((t, first)))
    }
}
/// How many words the order begins with before the name comes.
fn opening(t: &str) -> usize {
    OPENING.iter().filter(|w| t.strip_prefix(**w).is_some_and(|r| r.starts_with(' '))).map(|w| w.split(' ').count()).max().unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn lines_are_understood_and_broken_ones_are_nothing() {
        for h in [
            Heard::On,
            Heard::Level(0.0),
            Heard::Level(0.37),
            Heard::Level(1.0),
            Heard::Wake,
            Heard::Alone,
            Heard::Over,
            Heard::His,
            Heard::Wait,
            Heard::Words("open google".into()),
            Heard::Words("شغل تملي معاك".into()),
            Heard::Else("Play Halo.".into()),
            Heard::Missed,
            Heard::Said("open google chrome".into(), true),
            Heard::Said("go to downloads".into(), false),
            Heard::End(Why::Quiet),
            Heard::End(Why::Time),
            Heard::End(Why::Microphone),
            Heard::End(Why::Engine),
            Heard::End(Why::Other),
        ] {
            assert_eq!(parse(&line(&h)), Some(h.clone()), "{h:?}");
            assert_eq!(parse(&(line(&h) + "\r")), Some(h));
        }
        for l in [
            "", " ", "o", "on fire", "On", "level", "level x", "level -1", "level 101", "level 3 4", "words", "words  ", "missed it", "said", "said  ", "saidopen chrome", "perhaps", "perhaps ", "end",
            "end soon", "open chrome", "\u{feff}on", "wake up", "wait for it", "else", "else ", "ready", "his voice", "end others", "alone here", "over there", "held", "busy",
        ] {
            assert_eq!(parse(l), None, "{l:?}");
        }
    }
    #[test]
    fn python_has_to_be_on_this_computer() {
        for (p, good) in [
            (r"C:\Python\python.exe", true),
            (r"D:\a b\python.exe", true),
            (r"\\server\share\python.exe", false),
            (r"\\?\UNC\server\share\python.exe", false),
            (r"\\.\pipe\python.exe", false),
            (r"C:python.exe", false),
            (r"\Python\python.exe", false),
            (r"C:\Python\..\python.exe", false),
            ("python.exe", false),
            ("", false),
        ] {
            assert_eq!(local(Path::new(p)), good, "{p}");
        }
    }
    #[test]
    fn it_listens_until_an_order_was_understood() {
        for h in [Heard::Said("open word".into(), true), Heard::Said("open word".into(), false), Heard::End(Why::Quiet)] {
            assert!(h.last(), "{h:?}");
        }
        assert_eq!((maybe("maybe 31"), maybe("maybe 0\r"), maybe("maybe"), maybe("maybe 101"), maybe("maybe -3"), maybe("wake")), (Some(31), Some(0), None, None, None, None));
        // In a quiet room a stranger is left standing. With music it may be him, and the sentence tells.
        assert!(goes_on(SOMEBODY, || false) && !goes_on(SOMEBODY - 1, || false) && goes_on(0, || true));
        for h in [Heard::On, Heard::Level(0.5), Heard::Words("open".into()), Heard::Missed, Heard::Wake, Heard::Alone, Heard::Over, Heard::His, Heard::Wait, Heard::Else("open".into())] {
            assert!(!h.last(), "{h:?}");
        }
    }
    #[test]
    fn nobody_is_greeted_where_nobody_listens() {
        assert_eq!((holds("held"), holds("busy\r"), holds("held up"), holds("hold"), holds("")), (Some(true), Some(false), None, None, None));
        // There is no helper, so nothing is said, and at once.
        let t = Instant::now();
        assert!(!hold(TURN.load(SeqCst), Duration::from_secs(20), Path::new("greeting.wav"), "Hey") && t.elapsed() < Duration::from_secs(5));
        // The words are the same on both sides, and the bar leaves it more time than the helper takes.
        let py = |name: &str| EARS.lines().find_map(|l| l.strip_prefix(&format!("{name} = "))?.split([' ', '#']).next()?.parse::<f32>().ok()).unwrap_or_else(|| panic!("{name}"));
        assert!(GREETS.as_secs_f32() > py("GREET") + py("HELD") && LIMIT_FREE.as_secs_f32() > 40.0);
        for word in ["'hold'", "'go on'", "'hold\\t'", "say('held')", "say('busy')", "say('alone')", "say('over')"] {
            assert!(EARS.contains(word), "{word}");
        }
        assert!(EARS.contains("MODELS = 'hey_claude.npz', 'hey_gemini.npz'"));
    }
    #[test]
    fn where_the_name_begins() {
        for (t, n) in [("open chrome", 1), ("open up claude", 2), ("show word", 1), ("show me word", 2), ("go to you tube", 2), ("open", 0), ("opening chrome", 0), ("", 0)] {
            assert_eq!(opening(t), n, "{t}");
        }
    }
    #[test]
    fn the_two_bits_that_are_always_there() {
        assert_eq!(interest(&[]), 1 << 30 | 1 << 33);
        assert_eq!(interest(&[SPEI_RECOGNITION, SPEI_SR_AUDIO_LEVEL]), 1 << 30 | 1 << 33 | 1 << 38 | 1 << 50);
    }
}
