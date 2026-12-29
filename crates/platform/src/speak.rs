//! Says something out loud. What is said is decided in `smooth_core::speech`.
//!
//! Two can make the sound. The helper, `speak.py`, has it made by the speech service of Microsoft: THE TEXT LEAVES THE LAPTOP
//! then. The voices that come with Windows make it here, and nothing leaves. They also step in where the helper cannot: once,
//! for that sentence, and for as long as this program runs if the package it needs is not there.
//!
//! Playing is separate from making and has a handle of its own, so that neither the alarm of a reminder nor this ends the
//! other. One thread does all of it. It goes when nothing was said for a minute, and takes the synthesizer along.
use crate::brain::Trouble;
use crate::util::{give_back, thread};
use crate::voice::{self, local};
use crate::Post;
use smooth_core::speech::{in_arabic, kept, request, runs, spoken, Fault, Run, KEPT};
use smooth_core::store::write_atomic;
use std::cell::Cell;
use std::io::{Read, Write};
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::SeqCst};
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError, Sender};
use std::sync::Mutex;
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Media::SpeechSynthesis::{SpeechAppendedSilence, SpeechSynthesizer, VoiceInformation};
use windows::Storage::Streams::DataReader;
use windows::Win32::Foundation::{CloseHandle, HANDLE};
use windows::Win32::Media::Audio::*;
use windows::Win32::System::Threading::{CreateEventW, WaitForSingleObject, CREATE_NO_WINDOW};

/// Who makes the sound.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Engine {
    /// The voices of Windows. Nothing leaves the laptop.
    #[default]
    Windows,
    /// `speak.py`. The sentence goes to the speech service of Microsoft.
    Helper,
}
/// What the settings say. A voice that one of the two does not have is no mistake: it takes its usual one.
#[derive(Clone, Debug, PartialEq)]
pub struct How {
    pub engine: Engine,
    /// "George", or "en-GB-RyanNeural" for the helper.
    pub voice: String,
    /// "Hoda", or "ar-EG-ShakirNeural".
    pub voice_ar: String,
    /// Faster or slower than the helper speaks by itself, in percent. A voice of Windows that steps in follows only what
    /// differs from `RATE`: it has a pace of its own.
    pub rate: i32,
    /// Higher or lower, in hertz. Only for the helper: the voices of Windows do not get better by it.
    pub pitch: i32,
    /// 0 to 1, on top of the volume of Windows.
    pub volume: f32,
}
impl Default for How {
    fn default() -> Self {
        How { engine: Engine::Windows, voice: String::new(), voice_ar: String::new(), rate: RATE, pitch: PITCH, volume: 1.0 }
    }
}
#[derive(Clone, Debug, PartialEq)]
pub enum Spoken {
    /// It can be heard from now on, for so many seconds.
    Began(u32, f32),
    /// Exactly once for each number, whatever has happened, also where nothing was ever heard.
    Ended(u32),
}
/// A voice that is installed in Windows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Voice {
    /// "George", without the name of the maker.
    pub name: String,
    /// "en-GB".
    pub language: String,
}

/// The default, together with the two voices below: slower and lower than they are by themselves.
pub const RATE: i32 = -8;
pub const PITCH: i32 = -12;
/// The voices of the helper, unless the settings name others.
const NEURAL: [&str; 2] = ["en-US-AvaMultilingualNeural", "en-US-AvaMultilingualNeural"];
/// The voices of Windows, unless the settings name others that are there.
const USUAL: [(&str, &str); 2] = [("George", "en"), ("Hoda", "ar")];
/// The voices of Windows speak slowly by themselves.
const BRISK: f64 = 1.05;
fn pace(rate: i32) -> f64 {
    BRISK * (1.0 + f64::from(rate.clamp(-50, 50) - RATE) / 100.0)
}
/// Longer than this nobody waits for the helper.
const PATIENCE: Duration = Duration::from_secs(25);
/// After so long without a word the thread goes, and all that was loaded with it.
const REST: Duration = Duration::from_secs(60);
/// How often it is looked whether somebody wants silence.
const LOOK: Duration = Duration::from_millis(15);
/// A greeting that is not there by then is none: he is speaking already.
const AT_ONCE: Duration = Duration::from_millis(450);
/// So long the helper that listens has for its answer.
const HOLDS: Duration = Duration::from_millis(300);
/// No greeting is longer, in seconds. After 6 the helper hears everything again, us too.
const GREETING: f32 = 5.0;
/// Whoever writes his name in the settings changes it with every letter.
const SETTLES: Duration = Duration::from_secs(2);
/// No sound of ours is longer than this many bytes: three minutes.
const MOST: u64 = 10_000_000;

// What the bar calls.

static DESK: Desk = Desk::new(REST);
/// A helper that has loaded everything and waits for its sentence. It goes by itself after a while (see `speak.py`).
static SHOE: Mutex<Option<Shoe>> = Mutex::new(None);
struct Shoe(Child, Instant);
impl Shoe {
    /// Whether it is still there, and will be for a moment.
    fn fits(&mut self) -> bool {
        self.1.elapsed() < WAITS && matches!(self.0.try_wait(), Ok(None))
    }
}
impl Drop for Shoe {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}
/// Shorter than what the helper itself allows.
const WAITS: Duration = Duration::from_secs(100);
/// The helper has said that its package is not there. It is not asked again.
static LACKING: AtomicBool = AtomicBool::new(false);

/// Say it. What was still being said ends at once. The number that comes back is the one in the news.
pub fn say(text: &str, how: &How, post: Post<Spoken>) -> u32 {
    DESK.say(text, how, None, post, Lips::default)
}
/// The same to somebody who has only called and waits, in the middle of the listening `turn`. It comes at once or not at all,
/// and not over his own words. `dir`: where `keep_greeting` has put it.
pub fn greet(text: &str, how: &How, turn: u32, dir: &Path, post: Post<Spoken>) -> u32 {
    let file = dir.join(file_of(text, how));
    let (same, says) = (file.clone(), text.to_string());
    let open = Open {
        since: Instant::now(),
        ready: Box::new(move || wav(&std::fs::read(&file).ok()?)),
        // Where there is no file, the helper cannot tell its own voice from his, and hears it out.
        hold: Box::new(move || voice::hold(turn, HOLDS, &same, &says)),
        go_on: Box::new(move || voice::go_on(turn)),
    };
    DESK.say(text, how, Some(open), post, Lips::default)
}
/// Has the greeting made and puts it into `dir`, if it is not there yet. The one before goes. Does not wait.
pub fn keep_greeting(text: &str, how: &How, dir: &Path) {
    static WISH: AtomicU32 = AtomicU32::new(0);
    let wish = WISH.fetch_add(1, SeqCst) + 1;
    let (text, how, dir) = (text.to_string(), how.clone(), dir.to_path_buf());
    thread("greeting", move || {
        std::thread::sleep(SETTLES);
        let on = || WISH.load(SeqCst) == wish;
        let name = file_of(&text, &how);
        if on() && !dir.join(&name).exists() {
            let sound = if by(&how) == Engine::Helper {
                // Another voice under this name would stay. So there is none, and it is tried again when one was wanted.
                by_helper(&text, &how, &on).map_err(note).ok()
            } else {
                Lips::default().by_windows(&text, &how, &on).ok().flatten()
            };
            if let Some(s) = sound.filter(|_| on()) {
                put(&s, &dir, &name);
            }
        }
    });
}
fn put(s: &Sound, dir: &Path, name: &str) {
    if write_atomic(&dir.join(name), &s.file()).is_err() {
        return;
    }
    for f in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let n = f.file_name().to_string_lossy().into_owned();
        if n.starts_with(KEPT) && n != name {
            let _ = std::fs::remove_file(f.path());
        }
    }
}
/// Who makes it: the chosen one, also while it cannot.
fn by(how: &How) -> Engine {
    how.engine
}
/// Why the last sentence had no voice, for whoever looks: one line, and no word of what was to be said.
fn note(no: No) {
    if no == No::Missing {
        LACKING.store(true, SeqCst);
    }
    if let Some(local) = std::env::var_os("LOCALAPPDATA") {
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |t| t.as_secs());
        let why = if no == No::Missing { "missing" } else { "failed" };
        let _ = std::fs::write(PathBuf::from(local).join("Smooth").join("voice.txt"), format!("{why} {now}\n"));
    }
}
fn file_of(text: &str, how: &How) -> String {
    kept(text, &[if by(how) == Engine::Helper { "helper, film" } else { "windows" }, &how.voice, &how.voice_ar], how.rate, how.pitch)
}
/// Somebody begins to speak, so an answer may be wanted soon. The helper takes seconds to load what it needs, and that can
/// happen while he is still speaking. Nothing goes out before there is a sentence. Does not wait.
pub fn warm() {
    if LACKING.load(SeqCst) || SHOE.lock().unwrap().as_mut().is_some_and(Shoe::fits) {
        return;
    }
    thread("speech warm", || {
        let Some((python, script)) = helper() else { return };
        let mut c = Command::new(&python);
        c.args(["-I", "-X", "utf8"]).arg(&script);
        if let Ok(c) = start(&mut c) {
            // The one before it goes here, if there was one.
            *SHOE.lock().unwrap() = Some(Shoe(c, Instant::now()));
        }
    });
}
/// The helper that waits is not needed any more: the bar ends, or a game wants the memory.
pub fn cool() {
    SHOE.lock().unwrap().take();
}
/// Silence, within 50 ms. Can be called at any time, and does not wait.
pub fn hush() {
    DESK.now.store(0, SeqCst);
}
/// The voices of Windows. Not for the thread of the interface: the first time it takes a moment.
pub fn voices() -> Vec<Voice> {
    installed().into_iter().map(|v| v.0).collect()
}
/// Whether the helper is there, as far as can be told without starting it. Looks at two files.
pub fn can_help() -> bool {
    !LACKING.load(SeqCst) && helper().is_some()
}
/// What is said about it when Claude did not answer.
pub fn fault(t: Trouble) -> Fault {
    match t {
        Trouble::Missing => Fault::Missing,
        Trouble::SignedOut => Fault::SignedOut,
        Trouble::Offline => Fault::Offline,
        Trouble::Limit => Fault::Limit,
        Trouble::Slow => Fault::Slow,
        Trouble::Nonsense => Fault::Nonsense,
        Trouble::Memory => Fault::Memory,
        Trouble::Stopped => Fault::Stopped,
        Trouble::Nobody => Fault::Nobody,
        Trouble::Changed => Fault::Changed,
        Trouble::Elsewhere => Fault::Elsewhere,
        Trouble::Other => Fault::Other,
    }
}
/// Only the sound of it, for checks. Takes as long as it takes, and plays nothing.
pub fn make(text: &str, how: &How) -> Option<Sound> {
    Lips::default().make(text, how, &|| true)
}

// Who speaks when.

struct Order {
    id: u32,
    text: String,
    how: How,
    open: Option<Open>,
    post: Post<Spoken>,
}
/// What belongs to a greeting: the microphone is open.
struct Open {
    since: Instant,
    /// The sound, if it lies ready.
    ready: Box<dyn Fn() -> Option<Sound> + Send>,
    /// Asked when the first sound would come: whether nobody has begun to speak, and nothing is heard from now on.
    hold: Box<dyn Fn() -> bool + Send>,
    go_on: Box<dyn Fn() + Send>,
}
/// Wherever an order is lost, the bar hears that it is over: the microphone waits for that.
impl Drop for Order {
    fn drop(&mut self) {
        (self.post)(Spoken::Ended(self.id));
    }
}
trait Mouth {
    fn make(&mut self, text: &str, how: &How, on: &dyn Fn() -> bool) -> Option<Sound>;
    /// `may` is asked once, right before it can be heard.
    fn play(&mut self, s: &Sound, volume: f32, may: &dyn Fn() -> bool, began: &dyn Fn(), on: &dyn Fn() -> bool);
}
struct Desk {
    count: AtomicU32,
    /// The one that may be heard. 0: none.
    now: AtomicU32,
    line: Mutex<Option<Sender<Order>>>,
    rest: Duration,
}
impl Desk {
    const fn new(rest: Duration) -> Desk {
        Desk { count: AtomicU32::new(0), now: AtomicU32::new(0), line: Mutex::new(None), rest }
    }
    fn say<M: Mouth + 'static>(&'static self, text: &str, how: &How, open: Option<Open>, post: Post<Spoken>, mouth: fn() -> M) -> u32 {
        let mut line = self.line.lock().unwrap();
        let id = self.count.fetch_add(1, SeqCst) + 1;
        self.now.store(id, SeqCst);
        let mut order = Order { id, text: text.into(), how: how.clone(), open, post };
        if let Some(l) = line.as_ref() {
            match l.send(order) {
                Ok(()) => return id,
                // The thread fell over something.
                Err(e) => order = e.0,
            }
        }
        let (tx, rx) = channel();
        let _ = tx.send(order);
        *line = Some(tx);
        // If there is no thread to be had, the order ends in there, and whoever hears that may want to say something else.
        drop(line);
        thread("speech", move || self.serve(rx, mouth()));
        id
    }
    fn serve(&self, rx: Receiver<Order>, mut mouth: impl Mouth) {
        loop {
            let order = match rx.recv_timeout(self.rest) {
                Ok(o) => o,
                Err(RecvTimeoutError::Disconnected) => break,
                Err(RecvTimeoutError::Timeout) => {
                    let mut line = self.line.lock().unwrap();
                    // Somebody may have come in this very moment. From here on nobody can.
                    match rx.try_recv() {
                        Ok(o) => o,
                        Err(_) => {
                            *line = None;
                            break;
                        }
                    }
                }
            };
            let on = || self.now.load(SeqCst) == order.id;
            if !on() {
                continue;
            }
            let made = match &order.open {
                None => mouth.make(&order.text, &order.how, &on),
                // The helper takes seconds, and he waits.
                // With the natural voice chosen, a greeting that is not made yet is left out: another voice greeting him
                // sounded like a robot.
                Some(o) => (o.ready)().or_else(|| mouth.make(&order.text, &How { engine: Engine::Windows, ..order.how.clone() }, &on).filter(|_| order.how.engine != Engine::Helper)).filter(|s| o.since.elapsed() < AT_ONCE && s.seconds() < GREETING),
            };
            let holds = Cell::new(false);
            let may = || {
                holds.set(order.open.as_ref().is_some_and(|o| on() && (o.hold)()));
                order.open.is_none() || holds.get()
            };
            if let Some(s) = made.filter(|_| on()) {
                mouth.play(&s, order.how.volume, &may, &|| (order.post)(Spoken::Began(order.id, s.seconds())), &on);
            }
            // Also where it was cut off in the middle.
            if let Some(o) = order.open.as_ref().filter(|_| holds.get()) {
                (o.go_on)();
            }
        }
        drop(mouth);
        give_back();
    }
}

// The sound.

/// 16 bit, one channel.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Sound {
    /// So many a second.
    pub rate: u32,
    pub pcm: Vec<i16>,
}
impl Sound {
    pub fn seconds(&self) -> f32 {
        self.pcm.len() as f32 / self.rate.max(1) as f32
    }
    /// As a WAV file.
    pub fn file(&self) -> Vec<u8> {
        let n = self.pcm.len() as u32 * 2;
        let mut b = Vec::with_capacity(n as usize + 44);
        b.extend(b"RIFF");
        b.extend((36 + n).to_le_bytes());
        b.extend(b"WAVEfmt ");
        b.extend(16u32.to_le_bytes());
        b.extend([1, 0, 1, 0]);
        b.extend(self.rate.to_le_bytes());
        b.extend((self.rate * 2).to_le_bytes());
        b.extend([2, 0, 16, 0]);
        b.extend(b"data");
        b.extend(n.to_le_bytes());
        b.extend(self.pcm.iter().flat_map(|v| v.to_le_bytes()));
        b
    }
    /// Without the silence around it. `None` where there is nothing else.
    fn trimmed(mut self) -> Option<Sound> {
        const QUIET: u16 = 200;
        if self.pcm.iter().all(|v| v.unsigned_abs() < 3 * QUIET) {
            return None;
        }
        let loud = |v: &i16| v.unsigned_abs() > QUIET;
        let (from, to) = (self.pcm.iter().position(loud)?, self.pcm.iter().rposition(loud)?);
        // An "h" at the beginning is hardly louder than nothing, and a word dies away.
        let ms = self.rate as usize / 1000;
        self.pcm.truncate((to + 150 * ms).min(self.pcm.len()));
        self.pcm.drain(..from.saturating_sub(60 * ms));
        Some(self)
    }
}
/// What stands in a WAV, if it is one with 16 bits. The length in it is not believed: whoever writes into a pipe does not
/// know it yet.
fn wav(b: &[u8]) -> Option<Sound> {
    let word = |at: usize| b.get(at..at + 2).map(|x| u16::from_le_bytes([x[0], x[1]]));
    let long = |at: usize| b.get(at..at + 4).map(|x| u32::from_le_bytes([x[0], x[1], x[2], x[3]]));
    if b.get(..4)? != b"RIFF" || b.get(8..12)? != b"WAVE" {
        return None;
    }
    let (mut at, mut form) = (12, None);
    loop {
        let (name, n) = (b.get(at..at + 4)?, long(at + 4)? as usize);
        at += 8;
        if name == b"fmt " {
            let (tag, wide, rate, bits) = (word(at)?, word(at + 2)?, long(at + 4)?, word(at + 14)?);
            // The long form has the real one inside.
            let tag = if tag == 0xfffe { word(at + 24)? } else { tag };
            if tag != 1 || bits != 16 || !(1..=2).contains(&wide) || !(8000..=96_000).contains(&rate) {
                return None;
            }
            form = Some((wide, rate));
        } else if name == b"data" {
            let (wide, rate) = form?;
            let end = if n == 0 { b.len() } else { at.saturating_add(n).min(b.len()) };
            let all: Vec<i16> = b[at..end].as_chunks::<2>().0.iter().map(|x| i16::from_le_bytes(*x)).collect();
            let pcm = if wide == 1 { all } else { all.as_chunks::<2>().0.iter().map(|x| ((i32::from(x[0]) + i32::from(x[1])) / 2) as i16).collect() };
            return Some(Sound { rate, pcm });
        }
        at = at.checked_add(n)?.checked_add(n % 2)?;
    }
}
/// One behind the other, with a short breath in between. Two voices need not have the same rate.
fn joined(parts: Vec<Sound>) -> Option<Sound> {
    let rate = parts.iter().map(|s| s.rate).max()?;
    let mut pcm = vec![];
    for s in parts {
        if !pcm.is_empty() {
            pcm.resize(pcm.len() + rate as usize / 20, 0);
        }
        if s.rate == rate {
            pcm.extend(s.pcm);
            continue;
        }
        let step = f64::from(s.rate) / f64::from(rate);
        let at = |i: usize| f64::from(s.pcm.get(i).or(s.pcm.last()).copied().unwrap_or(0));
        pcm.extend((0..(s.pcm.len() as f64 / step) as usize).map(|i| {
            let x = i as f64 * step;
            (at(x as usize) + (at(x as usize + 1) - at(x as usize)) * x.fract()) as i16
        }));
    }
    Some(Sound { rate, pcm })
}
/// Until its end, or until `on` says no. `may` is asked when all is ready, and `began` is called when it can be heard.
fn play(pcm: &[i16], rate: u32, volume: f32, may: &dyn Fn() -> bool, began: &dyn Fn(), on: &dyn Fn() -> bool) {
    let volume = if volume.is_finite() { volume.clamp(0.0, 1.0) } else { 1.0 };
    // Not `waveOutSetVolume`: that would turn down everything else of this program too.
    let mut data: Vec<i16> = pcm.iter().map(|v| (f32::from(*v) * volume) as i16).collect();
    let form = WAVEFORMATEX { wFormatTag: WAVE_FORMAT_PCM as u16, nChannels: 1, nSamplesPerSec: rate, nAvgBytesPerSec: rate * 2, nBlockAlign: 2, wBitsPerSample: 16, cbSize: 0 };
    let mut head = Box::new(WAVEHDR { lpData: PSTR(data.as_mut_ptr() as _), dwBufferLength: data.len() as u32 * 2, ..Default::default() });
    let size = size_of::<WAVEHDR>() as u32;
    unsafe {
        let Ok(event) = CreateEventW(None, false, false, None) else { return };
        let mut out = HWAVEOUT::default();
        if waveOutOpen(Some(&mut out), WAVE_MAPPER, &form, Some(event.0 as usize), None, CALLBACK_EVENT) == 0 {
            if waveOutPrepareHeader(out, &mut *head, size) == 0 {
                let mut free = false;
                if may() && waveOutWrite(out, &mut *head, size) == 0 {
                    began();
                    free = wait(out, &mut head, event, Duration::from_secs_f32(pcm.len() as f32 / rate.max(1) as f32 + 3.0), on);
                }
                // This stops it, and gives back what was not played.
                let _ = waveOutReset(out);
                for _ in 0..10 {
                    if free || waveOutUnprepareHeader(out, &mut *head, size) != WAVERR_STILLPLAYING {
                        free = true;
                        break;
                    }
                    std::thread::sleep(Duration::from_millis(5));
                }
                if !free {
                    // The driver still has it. Better lost than taken away from under it.
                    std::mem::forget((std::mem::take(&mut data), std::mem::replace(&mut head, Box::new(WAVEHDR::default()))));
                }
            }
            let _ = waveOutClose(out);
        }
        let _ = CloseHandle(event);
    }
}
/// Whether it was played to its end, and the header is free. A device that was unplugged may never say so.
fn wait(out: HWAVEOUT, head: &mut WAVEHDR, event: HANDLE, most: Duration, on: &dyn Fn() -> bool) -> bool {
    let end = Instant::now() + most;
    while on() && Instant::now() < end {
        unsafe {
            WaitForSingleObject(event, LOOK.as_millis() as u32);
            if waveOutUnprepareHeader(out, head, size_of::<WAVEHDR>() as u32) != WAVERR_STILLPLAYING {
                return true;
            }
        }
    }
    false
}

// The two that make it.

#[derive(Default)]
struct Lips {
    /// Made when it is needed.
    windows: Option<(SpeechSynthesizer, Vec<(Voice, VoiceInformation)>)>,
}
impl Mouth for Lips {
    fn make(&mut self, text: &str, how: &How, on: &dyn Fn() -> bool) -> Option<Sound> {
        // The chosen voice or none: one of Windows does not take its place, and the words are on the screen.
        if how.engine == Engine::Helper {
            return by_helper(text, how, on).map_err(note).ok();
        }
        self.by_windows(text, how, on).ok().flatten()
    }
    fn play(&mut self, s: &Sound, volume: f32, may: &dyn Fn() -> bool, began: &dyn Fn(), on: &dyn Fn() -> bool) {
        play(&s.pcm, s.rate, volume, may, began, on);
    }
}
impl Drop for Lips {
    fn drop(&mut self) {
        if let Some((s, _)) = &self.windows {
            let _ = s.Close();
        }
    }
}
impl Lips {
    fn by_windows(&mut self, text: &str, how: &How, on: &dyn Fn() -> bool) -> Result<Option<Sound>> {
        let (synth, all) = match &mut self.windows {
            Some(w) => w,
            none => none.insert((SpeechSynthesizer::new()?, installed())),
        };
        // An older Windows does not have these two. Then it speaks as it likes.
        if let Ok(o) = synth.Options() {
            let _ = o.SetSpeakingRate(pace(how.rate));
            let _ = o.SetAppendedSilence(SpeechAppendedSilence::Min);
        }
        let names: Vec<Voice> = all.iter().map(|v| v.0.clone()).collect();
        let mut parts = vec![];
        for r in runs(text) {
            if !on() {
                return Ok(None);
            }
            match pick(&names, if r.arabic { &how.voice_ar } else { &how.voice }, r.arabic) {
                Some(i) => synth.SetVoice(&all[i].1)?,
                None => synth.SetVoice(&SpeechSynthesizer::DefaultVoice()?)?,
            }
            let said = if r.arabic { r.text } else { spoken(&r.text) };
            let s = synth.SynthesizeTextToStreamAsync(&HSTRING::from(said))?.join()?;
            let n = s.Size()?.min(MOST) as u32;
            let from = DataReader::CreateDataReader(&s.GetInputStreamAt(0)?)?;
            let mut b = vec![0u8; from.LoadAsync(n)?.join()? as usize];
            from.ReadBytes(&mut b)?;
            let _ = (from.Close(), s.Close());
            parts.extend(wav(&b).and_then(Sound::trimmed));
        }
        Ok(joined(parts))
    }
}
fn installed() -> Vec<(Voice, VoiceInformation)> {
    let one = |v: VoiceInformation| {
        let name = v.DisplayName().ok()?.to_string();
        Some((Voice { name: name.trim_start_matches("Microsoft ").into(), language: v.Language().ok()?.to_string() }, v))
    };
    SpeechSynthesizer::AllVoices().map(|l| l.into_iter().filter_map(one).collect()).unwrap_or_default()
}
/// The voice that was chosen, or the usual one for this language, or the first one that speaks it. `None`: nobody does.
fn pick(all: &[Voice], wanted: &str, arabic: bool) -> Option<usize> {
    let (usual, language) = USUAL[usize::from(arabic)];
    let wanted = wanted.trim().trim_start_matches("Microsoft ");
    let speaks = |v: &Voice| v.language.split('-').next().is_some_and(|l| l.eq_ignore_ascii_case(language));
    let find = |f: &dyn Fn(&Voice) -> bool| all.iter().position(f);
    find(&|v| v.name.eq_ignore_ascii_case(wanted)).or_else(|| find(&|v| v.name == usual && speaks(v))).or_else(|| find(&speaks))
}

/// The helper as it was when this program was built. Another one is not started.
const SPEAK: &str = include_str!("../../../ears/speak.py");
/// Python and the script, by the same rules as the helper that listens (`voice::free`).
/// The Python that `ears.txt` names, if it is a `python.exe` on a drive of this laptop.
pub(crate) fn python() -> Option<PathBuf> {
    let here = std::env::current_exe().ok()?.parent()?.to_path_buf();
    let text = std::fs::read_to_string(here.join("ears.txt")).ok()?;
    let python = PathBuf::from(text.lines().next()?.trim_start_matches('\u{feff}').trim());
    let right = local(&python) && python.file_name().is_some_and(|n| n.eq_ignore_ascii_case("python.exe")) && python.is_file();
    right.then_some(python)
}
fn helper() -> Option<(PathBuf, PathBuf)> {
    let python = python()?;
    let script = std::env::current_exe().ok()?.parent()?.join("speak.py");
    (std::fs::read_to_string(&script).ok()?.replace('\r', "") == SPEAK.replace('\r', "")).then_some((python, script))
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum No {
    /// The package is not there, and will not be there for the next sentence either.
    Missing,
    /// No internet, no answer in time, silence, or nobody wants to know any more.
    Failed,
}
fn by_helper(text: &str, how: &How, on: &dyn Fn() -> bool) -> std::result::Result<Sound, No> {
    let (python, script) = helper().ok_or(No::Failed)?;
    let one = |r: Run| {
        let mut c = Command::new(&python);
        // Nothing from the folder it is started in, and nothing from the settings of Python.
        c.args(["-I", "-X", "utf8"]).arg(&script);
        let voice = neural(if r.arabic { &how.voice_ar } else { &how.voice }, r.arabic);
        (c, request(&r.text, if r.arabic { voice } else { quick(voice) }, how.rate, how.pitch))
    };
    let ready = SHOE.lock().unwrap().take().and_then(|mut s| s.fits().then_some(s));
    let said = answers(pieces(text).into_iter().map(one).collect(), ready, PATIENCE, on)?;
    LACKING.store(false, SeqCst);
    // Silence is no answer.
    let parts: Option<Vec<Sound>> = said.iter().map(|b| wav(b).and_then(Sound::trimmed)).collect();
    parts.and_then(joined).ok_or(No::Failed)
}
/// Each piece takes a process, and they all run at once. The Arabic voice can read English as well, so more than three
/// pieces are only one.
fn pieces(text: &str) -> Vec<Run> {
    let r = runs(text);
    if r.len() > 3 {
        return vec![Run { arabic: in_arabic(text) || r.iter().any(|r| r.arabic), text: text.into() }];
    }
    r
}
/// A voice that speaks many languages takes three times as long as the one of the same person that only speaks English.
/// What is not in Arabic letters does not need it.
fn quick(name: &str) -> &str {
    match name {
        "en-US-AvaMultilingualNeural" => "en-US-AvaNeural",
        n => n,
    }
}
fn neural(name: &str, arabic: bool) -> &str {
    let fits = name.ends_with("Neural") && name.chars().all(|c| c.is_ascii_alphabetic() || c == '-');
    if fits {
        name
    } else {
        NEURAL[usize::from(arabic)]
    }
}
/// They go when we do: each has only a few seconds to live, and this ends them before that.
struct Children(Vec<Child>);
impl Drop for Children {
    fn drop(&mut self) {
        for c in &mut self.0 {
            let _ = c.kill();
            let _ = c.wait();
        }
    }
}
fn start(c: &mut Command) -> std::io::Result<Child> {
    c.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).creation_flags(CREATE_NO_WINDOW.0).spawn()
}
/// Give each of these programs its line, and wait for the sound of all of them. `ready` has begun already and takes the
/// first line.
fn answers(jobs: Vec<(Command, String)>, mut ready: Option<Shoe>, patience: Duration, on: &dyn Fn() -> bool) -> std::result::Result<Vec<Vec<u8>>, No> {
    let end = Instant::now() + patience;
    let (tx, rx) = channel();
    let mut out: Vec<Option<Vec<u8>>> = vec![None; jobs.len()];
    let mut running = Children(vec![]);
    for (i, (mut c, line)) in jobs.into_iter().enumerate() {
        // One that waits is ended together with the others when this is over.
        let mut new = if i > 0 || ready.is_none() { Some(start(&mut c).map_err(|_| No::Failed)?) } else { None };
        let (to, from) = match (&mut new, &mut ready) {
            (Some(c), _) | (None, Some(Shoe(c, _))) => (c.stdin.take(), c.stdout.take()),
            (None, None) => (None, None),
        };
        running.0.extend(new);
        let (Some(mut to), Some(from)) = (to, from) else { return Err(No::Failed) };
        // One that is gone already says why.
        let _ = to.write_all((line + "\n").as_bytes());
        let tx = tx.clone();
        thread("speech helper", move || {
            let mut b = vec![];
            let _ = from.take(MOST).read_to_end(&mut b);
            let _ = tx.send((i, b));
        });
    }
    while out.iter().any(Option::is_none) {
        if !on() || Instant::now() >= end {
            return Err(No::Failed);
        }
        if let Ok((i, b)) = rx.recv_timeout(LOOK) {
            if b.starts_with(b"missing") {
                return Err(No::Missing);
            }
            if !b.starts_with(b"RIFF") {
                return Err(No::Failed);
            }
            out[i] = Some(b);
        }
    }
    Ok(out.into_iter().flatten().collect())
}

#[cfg(test)]
mod tests {
    //! None of these plays a sound, starts one of the two that make it, or goes on the internet.
    use super::*;
    use std::sync::Arc;

    /// Half a second of a tone, in the middle of a second of silence.
    fn beep(rate: u32) -> Sound {
        let quarter = rate as usize / 4;
        let mut pcm = vec![0i16; quarter * 4];
        for (i, v) in pcm[quarter..3 * quarter].iter_mut().enumerate() {
            *v = if i / 20 % 2 == 0 { 8000 } else { -8000 };
        }
        Sound { rate, pcm }
    }
    #[test]
    fn a_wav_is_read() {
        let s = beep(16_000);
        let b = s.file();
        assert_eq!((b.len(), wav(&b)), (44 + 32_000, Some(s.clone())));
        // A length that was not known when it was written.
        for n in [0u32, u32::MAX, 0x7fff_ffff] {
            let mut b = b.clone();
            b[40..44].copy_from_slice(&n.to_le_bytes());
            assert_eq!(wav(&b), Some(s.clone()), "{n}");
        }
        // Something else in front of the sound.
        let mut c = b[..36].to_vec();
        c.extend(b"LIST\x03\x00\x00\x00abc\x00");
        c.extend(&b[36..]);
        assert_eq!(wav(&c), Some(s.clone()));
        // Two channels become one.
        let mut two = Sound { rate: 16_000, pcm: vec![100, 300, -5, -5] }.file();
        two[22] = 2;
        assert_eq!(wav(&two), Some(Sound { rate: 16_000, pcm: vec![200, -5] }));
    }
    #[test]
    fn what_is_no_wav_is_nothing() {
        let b = beep(8000).file();
        for n in 0..44 {
            assert!(wav(&b[..n]).is_none_or(|s| s.pcm.is_empty()), "{n}");
        }
        for (at, v) in [(0, b'X'), (8, b'X'), (20, 3), (22, 9), (34, 8), (25, 0), (12, b'X'), (36, b'X'), (16, 0xff), (19, 0xff)] {
            let mut b = b.clone();
            b[at] = v;
            assert!(wav(&b).is_none_or(|s| s.rate >= 8000), "{at}");
        }
        assert_eq!((wav(b"missing\n"), wav(b"")), (None, None));
    }
    #[test]
    fn silence_is_cut_off_and_is_no_sound() {
        let s = beep(16_000).trimmed().unwrap();
        assert!((0.70..0.72).contains(&s.seconds()), "{}", s.seconds());
        assert_eq!(Sound { rate: 16_000, pcm: vec![0; 16_000] }.trimmed(), None);
        assert_eq!(Sound { rate: 16_000, pcm: vec![-150; 16_000] }.trimmed(), None);
        assert_eq!(Sound { rate: 16_000, pcm: vec![] }.trimmed(), None);
        // The loudest there is has no positive twin.
        assert_eq!(Sound { rate: 16_000, pcm: vec![i16::MIN] }.trimmed().unwrap().pcm.len(), 1);
    }
    #[test]
    fn two_voices_in_one_sentence() {
        let s = joined(vec![beep(16_000), beep(24_000), beep(16_000)]).unwrap();
        assert_eq!((s.rate, s.pcm.len()), (24_000, 3 * 24_000 + 2 * 1200));
        assert_eq!(joined(vec![beep(16_000)]), Some(beep(16_000)));
        assert_eq!(joined(vec![]), None);
        let up = joined(vec![Sound { rate: 8000, pcm: vec![0, 100, 200] }, Sound { rate: 16_000, pcm: vec![] }]).unwrap();
        assert_eq!(up.pcm[..6], [0, 50, 100, 150, 200, 200]);
    }
    #[test]
    fn who_says_it() {
        let v = |n: &str, l: &str| Voice { name: n.into(), language: l.into() };
        let all = [v("David", "en-US"), v("Hazel", "en-GB"), v("George", "en-GB"), v("Hoda", "ar-EG"), v("Paulina", "pl-PL")];
        for (wanted, arabic, i) in [("Hazel", false, 1), ("hazel", false, 1), ("Microsoft Hazel", false, 1), ("", false, 2), ("en-GB-RyanNeural", false, 2), ("Nobody", false, 2), ("Hoda", true, 3), ("", true, 3), ("ar-EG-ShakirNeural", true, 3), ("Paulina", false, 4)] {
            assert_eq!(pick(&all, wanted, arabic), Some(i), "{wanted}");
        }
        assert_eq!(pick(&all[..2], "George", false), Some(0));
        assert_eq!(pick(&[v("Naayf", "ar-SA")], "Hoda", true), Some(0));
        assert_eq!((pick(&all[..2], "", true), pick(&[], "George", false)), (None, None));
        assert_eq!((neural("en-GB-ThomasNeural", false), neural("George", false), neural("", true), neural("x\"Neural", true)), ("en-GB-ThomasNeural", NEURAL[0], NEURAL[1], NEURAL[1]));
    }
    #[test]
    fn at_what_pace() {
        assert_eq!(pace(How::default().rate), 1.05);
        assert!(pace(0) > 1.05 && pace(-20) < 1.05);
        // Windows takes 0.5 to 6.
        assert!([i32::MIN, -50, 50, i32::MAX].iter().all(|r| (0.5..2.0).contains(&pace(*r))));
    }
    #[test]
    fn not_a_process_for_every_word() {
        assert_eq!(pieces("Twenty past four.").len(), 1);
        assert_eq!(pieces("Your meeting with سلام is at five.").len(), 3);
        let one = pieces("That is بحر وسما, by فرقة المركب.");
        assert_eq!((one.len(), one[0].arabic), (1, true));
        assert!(pieces("").is_empty());
    }

    /// Says nothing, and writes down what it would have said.
    struct Dumb;
    static HEARD: Mutex<Vec<String>> = Mutex::new(vec![]);
    impl Mouth for Dumb {
        fn make(&mut self, text: &str, _: &How, on: &dyn Fn() -> bool) -> Option<Sound> {
            assert!(!text.contains("fall over"));
            std::thread::sleep(Duration::from_millis(if text.contains("late") { 600 } else { 5 }));
            on().then(|| Sound { rate: 1000, pcm: vec![1; if text.contains("long") { 60_000 } else { 20 }] }).filter(|_| !text.contains("impossible"))
        }
        fn play(&mut self, s: &Sound, _: f32, may: &dyn Fn() -> bool, began: &dyn Fn(), on: &dyn Fn() -> bool) {
            if !may() {
                return;
            }
            HEARD.lock().unwrap().push(format!("{}", s.pcm.len()));
            began();
            let end = Instant::now() + Duration::from_secs_f32(s.seconds());
            while on() && Instant::now() < end {
                std::thread::sleep(Duration::from_millis(2));
            }
        }
    }
    fn desk(rest: u64) -> (&'static Desk, Post<Spoken>, Receiver<Spoken>) {
        let (tx, rx) = channel();
        let tx = Mutex::new(tx);
        let post: Post<Spoken> = Arc::new(move |s| {
            let _ = tx.lock().unwrap().send(s);
        });
        (Box::leak(Box::new(Desk::new(Duration::from_millis(rest)))), post, rx)
    }
    fn news(rx: &Receiver<Spoken>) -> Spoken {
        rx.recv_timeout(Duration::from_secs(20)).expect("nothing came")
    }
    #[test]
    fn it_begins_and_ends() {
        let (d, post, rx) = desk(60_000);
        let id = d.say("short", &How::default(), None, post.clone(), || Dumb);
        assert_eq!((news(&rx), news(&rx)), (Spoken::Began(id, 0.02), Spoken::Ended(id)));
        // What cannot be made ends all the same.
        let id = d.say("impossible", &How::default(), None, post, || Dumb);
        assert_eq!(news(&rx), Spoken::Ended(id));
    }
    #[test]
    fn a_new_one_ends_the_one_before() {
        let (d, post, rx) = desk(60_000);
        let a = d.say("a long one", &How::default(), None, post.clone(), || Dumb);
        assert_eq!(news(&rx), Spoken::Began(a, 60.0));
        let b = d.say("another long one", &How::default(), None, post.clone(), || Dumb);
        let c = d.say("short", &How::default(), None, post, || Dumb);
        assert!(a < b && b < c);
        let rest: Vec<Spoken> = (0..4).map(|_| news(&rx)).filter(|n| !matches!(n, Spoken::Began(x, _) if *x == b)).collect();
        assert_eq!(rest[..3], [Spoken::Ended(a), Spoken::Ended(b), Spoken::Began(c, 0.02)]);
    }
    #[test]
    fn silence_when_it_is_wanted() {
        let (d, post, rx) = desk(60_000);
        let id = d.say("a long one", &How::default(), None, post, || Dumb);
        assert_eq!(news(&rx), Spoken::Began(id, 60.0));
        d.now.store(0, SeqCst);
        assert_eq!(news(&rx), Spoken::Ended(id));
    }
    #[test]
    fn it_goes_when_there_is_nothing_to_say_and_comes_back() {
        let (d, post, rx) = desk(30);
        for _ in 0..3 {
            let id = d.say("short", &How::default(), None, post.clone(), || Dumb);
            assert_eq!((news(&rx), news(&rx)), (Spoken::Began(id, 0.02), Spoken::Ended(id)));
            let t = Instant::now();
            while d.line.lock().unwrap().is_some() {
                assert!(t.elapsed() < Duration::from_secs(20));
                std::thread::sleep(Duration::from_millis(5));
            }
        }
    }
    #[test]
    fn a_fall_is_not_the_end_of_it() {
        let (d, post, rx) = desk(60_000);
        let a = d.say("fall over", &How::default(), None, post.clone(), || Dumb);
        assert_eq!(news(&rx), Spoken::Ended(a));
        // The thread may take a moment to be gone. Whatever is said meanwhile ends too, and then somebody speaks again.
        let t = Instant::now();
        loop {
            let id = d.say("short", &How::default(), None, post.clone(), || Dumb);
            if news(&rx) == Spoken::Began(id, 0.02) {
                break assert_eq!(news(&rx), Spoken::Ended(id));
            }
            assert!(t.elapsed() < Duration::from_secs(20));
        }
    }

    /// What a greeting asks for and says, in this order. `free`: nobody has begun to speak.
    fn open(ready: Option<Sound>, free: bool) -> (Open, Arc<Mutex<Vec<&'static str>>>) {
        let all = Arc::new(Mutex::new(vec![]));
        let (a, b) = (all.clone(), all.clone());
        let hold = Box::new(move || {
            a.lock().unwrap().push("hold");
            free
        });
        (Open { since: Instant::now(), ready: Box::new(move || ready.clone()), hold, go_on: Box::new(move || b.lock().unwrap().push("go on")) }, all)
    }
    #[test]
    fn a_greeting_is_not_said_over_him() {
        let (d, post, rx) = desk(60_000);
        let greet = |text: &str, o| d.say(text, &How { engine: Engine::Helper, ..How::default() }, Some(o), post.clone(), || Dumb);
        let ready = || Some(Sound { rate: 1000, pcm: vec![1; 30] });
        // It lies ready. Nothing is heard by the other one until it is over, and the news that it is over comes after that.
        let (o, all) = open(ready(), true);
        let id = greet("short", o);
        assert_eq!((news(&rx), news(&rx)), (Spoken::Began(id, 0.03), Spoken::Ended(id)));
        assert_eq!(*all.lock().unwrap(), ["hold", "go on"]);
        // He speaks: nothing is to be heard. (`voice::hold` has let go already.)
        let (o, all) = open(ready(), false);
        let id = greet("short", o);
        assert_eq!((news(&rx), all.lock().unwrap().clone()), (Spoken::Ended(id), vec!["hold"]));
        // There is no file, and his is the voice of the helper: no other one greets him, and nobody is even asked.
        let (o, all) = open(None, true);
        let id = greet("short", o);
        assert_eq!((news(&rx), all.lock().unwrap().len()), (Spoken::Ended(id), 0));
        // With a voice of Windows chosen, it is made now, if that is quick, and otherwise nobody is even asked.
        let plain = |text: &str, o| d.say(text, &How::default(), Some(o), post.clone(), || Dumb);
        let (o, all) = open(None, true);
        let id = plain("short", o);
        assert_eq!((news(&rx), news(&rx)), (Spoken::Began(id, 0.02), Spoken::Ended(id)));
        assert_eq!(all.lock().unwrap().len(), 2);
        for text in ["late", "impossible"] {
            let (o, all) = open(None, true);
            let id = plain(text, o);
            assert_eq!((news(&rx), all.lock().unwrap().len()), (Spoken::Ended(id), 0), "{text}");
        }
        // Nor one that would still be speaking when it is heard again.
        let (o, all) = open(Some(Sound { rate: 1000, pcm: vec![1; 5000] }), true);
        let id = greet("short", o);
        assert_eq!((news(&rx), all.lock().unwrap().len()), (Spoken::Ended(id), 0));
    }
    #[test]
    fn a_greeting_that_is_cut_off_lets_go() {
        let (d, post, rx) = desk(60_000);
        let (o, all) = open(Some(Sound { rate: 1000, pcm: vec![1; 4000] }), true);
        let id = d.say("short", &How::default(), Some(o), post, || Dumb);
        assert_eq!(news(&rx), Spoken::Began(id, 4.0));
        let t = Instant::now();
        d.now.store(0, SeqCst);
        assert_eq!(news(&rx), Spoken::Ended(id));
        assert!(t.elapsed() < Duration::from_secs(3) && *all.lock().unwrap() == ["hold", "go on"]);
    }
    #[test]
    fn the_greeting_before_goes() {
        let dir = std::env::temp_dir().join(format!("smooth greeting {}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("todos.json"), "[]").unwrap();
        let how = How::default();
        let (a, b) = (file_of("Hey Ada, how may I help you?", &how), file_of("Hey Eva, how may I help you?", &how));
        put(&beep(16_000), &dir, &a);
        put(&beep(24_000), &dir, &b);
        let mut all: Vec<String> = std::fs::read_dir(&dir).unwrap().map(|f| f.unwrap().file_name().to_string_lossy().into_owned()).collect();
        all.sort();
        assert_eq!(all, [b.clone(), "todos.json".into()]);
        assert_eq!(wav(&std::fs::read(dir.join(&b)).unwrap()), Some(beep(24_000)));
        // Another voice of the same maker is another file.
        assert_ne!(file_of("Hey Eva, how may I help you?", &How { voice: "Hazel".into(), ..how }), b);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Something that stands in for Python.
    fn shell(line: &str) -> (Command, String) {
        let mut c = Command::new("cmd.exe");
        c.raw_arg("/d /c ").raw_arg(line);
        (c, "{}".into())
    }
    #[test]
    fn the_helper_is_heard_out() {
        let file = std::env::temp_dir().join(format!("smooth speak {}.wav", std::process::id()));
        std::fs::write(&file, beep(24_000).file()).unwrap();
        let tone = || shell(&format!("\"type \"{}\"\"", file.display()));
        let long = Duration::from_secs(20);
        assert_eq!(answers(vec![tone(), tone()], None, long, &|| true).map(|v| v.iter().map(|b| wav(b)).collect::<Vec<_>>()), Ok(vec![Some(beep(24_000)); 2]));
        for (l, no) in [("echo missing", No::Missing), ("echo failed", No::Failed), ("rem", No::Failed), ("exit 3", No::Failed)] {
            assert_eq!(answers(vec![tone(), shell(l)], None, long, &|| true), Err(no), "{l}");
        }
        assert_eq!(answers(vec![(Command::new("Z:\\there is no such program.exe"), String::new())], None, long, &|| true), Err(No::Failed));
        let _ = std::fs::remove_file(&file);
    }
    #[test]
    fn one_that_waits_takes_the_first_line() {
        // It gives back what it was told, if that is a file: so it can be seen who got which line.
        let file = std::env::temp_dir().join(format!("smooth warm {}.wav", std::process::id()));
        std::fs::write(&file, beep(16_000).file()).unwrap();
        let waits = || {
            let mut c = Command::new("cmd.exe");
            c.raw_arg("/d /v:on /c ").raw_arg("\"set /p x=& type \"!x!\"\"");
            start(&mut c).unwrap()
        };
        let nobody = || (Command::new("Z:\\there is no such program.exe"), file.display().to_string());
        let long = Duration::from_secs(20);
        let mut s = Shoe(waits(), Instant::now());
        assert!(s.fits());
        // The program of the first job is not even started.
        assert_eq!(answers(vec![nobody()], Some(s), long, &|| true).map(|v| wav(&v[0])), Ok(Some(beep(16_000))));
        // One that is gone, and one that is too old, do not fit.
        let mut gone = Shoe(waits(), Instant::now());
        let (_, _) = (gone.0.kill(), gone.0.wait());
        assert!(!gone.fits() && !Shoe(waits(), Instant::now() - WAITS).fits());
        let _ = std::fs::remove_file(&file);
    }
    #[test]
    fn nobody_waits_for_a_helper_that_hangs() {
        // It counts to twenty, a second each, and never leaves this laptop.
        let slow = || {
            let mut c = Command::new("ping.exe");
            c.args(["-n", "20", "127.0.0.1"]);
            (c, String::new())
        };
        let t = Instant::now();
        assert_eq!(answers(vec![slow()], None, Duration::from_millis(300), &|| true), Err(No::Failed));
        let since = Instant::now();
        assert_eq!(answers(vec![slow()], None, Duration::from_secs(20), &|| since.elapsed() < Duration::from_millis(300)), Err(No::Failed));
        assert!(t.elapsed() < Duration::from_secs(10), "{:?}", t.elapsed());
    }
}
