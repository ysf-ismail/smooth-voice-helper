//! The microphone while another program has it: whether anything is heard, and Windows' own mute. A level is read, no
//! sound is taken and nothing is recorded.
use crate::Post;
use std::cell::Cell;
use std::sync::mpsc::{channel, RecvTimeoutError, Sender};
use std::time::{Duration, Instant};
use windows::core::{Interface, Result};
use windows::Win32::Media::Audio::Endpoints::{IAudioEndpointVolume, IAudioMeterInformation};
use windows::Win32::Media::Audio::*;
use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_ALL};

/// Above this somebody is talking.
const HEARD: f32 = 0.02;
/// So long it still counts as talking after the last sound, so that the light does not flicker between words.
const HOLD: Duration = Duration::from_millis(700);

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Level {
    /// Open, and nothing is heard.
    Quiet,
    Talking,
    Muted,
}

/// Listens to the level while it is kept. When it goes, a mute of ours goes with it.
pub struct Mic {
    tell: Option<Sender<bool>>,
    thread: Option<std::thread::JoinHandle<()>>,
    asked: Cell<bool>,
}
impl Mic {
    pub fn mute(&self, on: bool) {
        self.asked.set(on);
        if let Some(t) = &self.tell {
            let _ = t.send(on);
        }
    }
    /// He muted it here and has not opened it here again.
    pub fn asked(&self) -> bool {
        self.asked.get()
    }
}
impl Drop for Mic {
    fn drop(&mut self) {
        self.tell = None;
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

/// One microphone that is plugged in.
struct Device {
    id: String,
    volume: IAudioEndpointVolume,
    meter: IAudioMeterInformation,
    /// A program is taking sound from it.
    used: bool,
    /// The one Windows gives to calls.
    calls: bool,
}

/// Every one of them: a program may have chosen another than the usual one.
fn devices() -> Result<Vec<Device>> {
    unsafe {
        let e: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
        let calls = e.GetDefaultAudioEndpoint(eCapture, eCommunications).and_then(|d| d.GetId()).map(crate::util::take).unwrap_or_default();
        let all = e.EnumAudioEndpoints(eCapture, DEVICE_STATE_ACTIVE)?;
        let mut out = vec![];
        for i in 0..all.GetCount()? {
            let d = all.Item(i)?;
            let id = crate::util::take(d.GetId()?);
            out.push(Device { used: used(&d).unwrap_or(true), calls: id == calls, id, volume: d.Activate(CLSCTX_ALL, None)?, meter: d.Activate(CLSCTX_ALL, None)? });
        }
        Ok(out)
    }
}
fn used(d: &IMMDevice) -> Result<bool> {
    unsafe {
        let m: IAudioSessionManager2 = d.Activate(CLSCTX_ALL, None)?;
        let all = m.GetSessionEnumerator()?;
        for i in 0..all.GetCount()? {
            if all.GetSession(i)?.GetState()? == AudioSessionStateActive {
                return Ok(true);
            }
        }
        Ok(false)
    }
}
/// The programs that take sound from a microphone at this moment, by their paths. Windows' own list of them (`privacy`)
/// leaves many out.
pub fn takers() -> Vec<String> {
    let ask = || -> Result<Vec<String>> {
        let mut out = vec![];
        unsafe {
            let e: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
            let all = e.EnumAudioEndpoints(eCapture, DEVICE_STATE_ACTIVE)?;
            for i in 0..all.GetCount()? {
                let m: IAudioSessionManager2 = all.Item(i)?.Activate(CLSCTX_ALL, None)?;
                let list = m.GetSessionEnumerator()?;
                for n in 0..list.GetCount()? {
                    let c = list.GetSession(n)?;
                    if c.GetState()? == AudioSessionStateActive {
                        out.extend(c.cast::<IAudioSessionControl2>()?.GetProcessId().ok().and_then(crate::util::process_path));
                    }
                }
            }
        }
        Ok(out)
    };
    ask().unwrap_or_default()
}
fn muted(v: &IAudioEndpointVolume) -> bool {
    unsafe { v.GetMute() }.is_ok_and(|m| m.as_bool())
}

/// Whether this one is to be muted now. One that was muted before and is open again was opened by somebody on purpose.
fn wants_mute(asked: bool, muted: bool, done: bool) -> bool {
    asked && !muted && !done
}
/// What the light says, from (used, muted) of each microphone. Muted only if every one that is in use is; when nothing
/// can be read, it counts as open.
fn level(all: &[(bool, bool)], talking: bool) -> Level {
    let some = all.iter().any(|d| d.0);
    let mut heard_from = all.iter().filter(|d| d.0 || !some).peekable();
    if heard_from.peek().is_some() && heard_from.all(|d| d.1) {
        Level::Muted
    } else if talking {
        Level::Talking
    } else {
        Level::Quiet
    }
}

pub fn watch(post: Post<Level>) -> Mic {
    let (tell, told) = channel::<bool>();
    let thread = std::thread::Builder::new().name("mic".into()).spawn(move || unsafe {
        let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED);
        let (mut all, mut since) = (devices().unwrap_or_default(), Instant::now());
        let mut asked = false;
        // Muted by us, so ours to undo.
        let mut ours: Vec<(String, IAudioEndpointVolume)> = vec![];
        let (mut heard, mut last) = (None::<Instant>, None);
        loop {
            // Ten times a second.
            let new = match told.recv_timeout(Duration::from_millis(100)) {
                Ok(on) => {
                    asked = on;
                    if !on {
                        let mine = std::mem::take(&mut ours);
                        if mine.is_empty() {
                            // Muted somewhere else, and he opens it here: the one for calls, no other.
                            for d in all.iter().filter(|d| d.calls) {
                                let _ = d.volume.SetMute(false, std::ptr::null());
                            }
                        }
                        for (_, v) in mine {
                            let _ = v.SetMute(false, std::ptr::null());
                        }
                    }
                    true
                }
                Err(RecvTimeoutError::Disconnected) => break,
                Err(RecvTimeoutError::Timeout) => false,
            };
            // One may have been plugged in, or another may be in use now.
            if new || since.elapsed() > Duration::from_secs(1) {
                (all, since) = (devices().unwrap_or_default(), Instant::now());
            }
            for d in &all {
                if wants_mute(asked, muted(&d.volume), ours.iter().any(|o| o.0 == d.id)) && d.volume.SetMute(true, std::ptr::null()).is_ok() {
                    ours.push((d.id.clone(), d.volume.clone()));
                }
            }
            if all.iter().any(|d| d.meter.GetPeakValue().is_ok_and(|p| p > HEARD)) {
                heard = Some(Instant::now());
            }
            let seen: Vec<(bool, bool)> = all.iter().map(|d| (d.used, muted(&d.volume))).collect();
            let now = level(&seen, heard.is_some_and(|t| t.elapsed() < HOLD));
            if last != Some(now) {
                last = Some(now);
                post(now);
            }
        }
        for (_, v) in ours {
            let _ = v.SetMute(false, std::ptr::null());
        }
    });
    Mic { tell: Some(tell), thread: thread.ok(), asked: Cell::new(false) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn muted_is_only_said_when_every_microphone_in_use_is() {
        assert_eq!(level(&[(true, true), (false, false)], false), Level::Muted);
        // The usual one is muted, the call takes the other.
        assert_eq!(level(&[(false, true), (true, false)], true), Level::Talking);
        assert_eq!(level(&[(true, true), (true, false)], false), Level::Quiet);
        // Nobody knows which is in use: all of them count.
        assert_eq!(level(&[(false, true), (false, false)], false), Level::Quiet);
        assert_eq!(level(&[(false, true)], true), Level::Muted);
        assert_eq!(level(&[], false), Level::Quiet, "nothing could be read");
    }
    #[test]
    fn a_new_microphone_is_muted_too_and_one_that_was_opened_again_stays_open() {
        assert!(wants_mute(true, false, false));
        assert!(!wants_mute(true, false, true));
        assert!(!wants_mute(true, true, false), "muted by somebody else, so not ours to undo");
        assert!(!wants_mute(false, false, false));
    }
}
