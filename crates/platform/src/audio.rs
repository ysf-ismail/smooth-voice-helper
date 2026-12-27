//! Volume, outputs, per-app volume, and the live levels behind the music animation.
#![allow(non_snake_case)] // for `IPolicyConfig`, whose names are not ours
use crate::util::{data_dir, process_path, take};
use crate::Post;
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};
use std::sync::mpsc::{channel, RecvTimeoutError, Sender};
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Win32::Devices::Properties::DEVPKEY_Device_FriendlyName;
use windows::Win32::Foundation::PROPERTYKEY;
use windows::Win32::Media::Audio::Endpoints::*;
use windows::Win32::Media::Audio::*;
use windows::Win32::System::Com::*;

#[derive(Clone, Debug, PartialEq, Default)]
pub struct Device {
    pub id: String,
    pub name: String,
    pub headphones: bool,
}
#[derive(Clone, Debug, PartialEq)]
pub struct Session {
    /// Program path, or empty for system sounds.
    pub exe: String,
    pub volume: f32,
    pub muted: bool,
    pub playing: bool,
}
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Sound {
    pub volume: f32,
    pub muted: bool,
    /// Id of the output in use; empty when there is none.
    pub device: String,
    pub devices: Vec<Device>,
    pub sessions: Vec<Session>,
}
#[derive(Clone, Debug)]
pub enum Cmd {
    Refresh,
    Volume(f32),
    /// Change by hundredths.
    Step(i32),
    ToggleMute,
    Muted(bool),
    Device(String),
    Session(String, f32),
    SessionMute(String, bool),
    /// Turn down whatever plays while he speaks to the bar, or give it back.
    Lower(bool),
    /// Keep the per-app list fresh; only while someone is looking at it.
    Watch(bool),
}

#[interface("f8679f50-850a-41cf-9c72-430f290290c8")]
unsafe trait IPolicyConfig: IUnknown {
    fn a(&self) -> HRESULT;
    fn b(&self) -> HRESULT;
    fn c(&self) -> HRESULT;
    fn d(&self) -> HRESULT;
    fn e(&self) -> HRESULT;
    fn f(&self) -> HRESULT;
    fn g(&self) -> HRESULT;
    fn h(&self) -> HRESULT;
    fn i(&self) -> HRESULT;
    fn j(&self) -> HRESULT;
    fn SetDefaultEndpoint(&self, id: PCWSTR, role: ERole) -> HRESULT;
}
const POLICY: GUID = GUID::from_u128(0x870af99c_171d_4f9e_af0d_e63df40c2bc9);

#[implement(IAudioEndpointVolumeCallback, IMMNotificationClient)]
struct Listener(Sender<Cmd>);
impl IAudioEndpointVolumeCallback_Impl for Listener_Impl {
    fn OnNotify(&self, _: *mut AUDIO_VOLUME_NOTIFICATION_DATA) -> Result<()> {
        let _ = self.0.send(Cmd::Refresh);
        Ok(())
    }
}
impl IMMNotificationClient_Impl for Listener_Impl {
    fn OnDeviceStateChanged(&self, _: &PCWSTR, _: DEVICE_STATE) -> Result<()> {
        let _ = self.0.send(Cmd::Refresh);
        Ok(())
    }
    fn OnDeviceAdded(&self, _: &PCWSTR) -> Result<()> {
        Ok(())
    }
    fn OnDeviceRemoved(&self, _: &PCWSTR) -> Result<()> {
        Ok(())
    }
    fn OnDefaultDeviceChanged(&self, _: EDataFlow, _: ERole, _: &PCWSTR) -> Result<()> {
        let _ = self.0.send(Cmd::Refresh);
        Ok(())
    }
    fn OnPropertyValueChanged(&self, _: &PCWSTR, _: &PROPERTYKEY) -> Result<()> {
        Ok(())
    }
}

fn enumerator() -> Result<IMMDeviceEnumerator> {
    unsafe { CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL) }
}
fn devices(e: &IMMDeviceEnumerator) -> Result<Vec<Device>> {
    unsafe {
        let c = e.EnumAudioEndpoints(eRender, DEVICE_STATE_ACTIVE)?;
        let mut out = vec![];
        for i in 0..c.GetCount()? {
            let d = c.Item(i)?;
            let p = d.OpenPropertyStore(STGM_READ)?;
            let key = PROPERTYKEY { fmtid: DEVPKEY_Device_FriendlyName.fmtid, pid: DEVPKEY_Device_FriendlyName.pid };
            let form = p.GetValue(&PKEY_AudioEndpoint_FormFactor).ok().and_then(|v| u32::try_from(&v).ok()).unwrap_or(1);
            out.push(Device { id: take(d.GetId()?), name: p.GetValue(&key)?.to_string(), headphones: matches!(form as i32, 3 | 5) });
        }
        Ok(out)
    }
}

/// So much is left of other sound while he speaks. An odd number, so that a volume that was set by hand is hardly ever taken
/// for one of ours.
const LOW: f32 = 0.2037;
/// One program that was turned down: how Windows knows it, how loud it was, and how loud it is meanwhile.
#[derive(Clone, Debug, PartialEq)]
struct Low {
    id: String,
    was: f32,
    now: f32,
}
/// Windows keeps the volume of a program for ever. Should the bar end while it is down, it is found here and given back.
fn low_file() -> std::path::PathBuf {
    data_dir().join("lowered.txt")
}
fn write_low(l: &[Low]) -> String {
    l.iter().map(|l| format!("{}\t{}\t{}\n", l.was, l.now, l.id)).collect()
}
fn read_low(t: &str) -> Vec<Low> {
    let one = |l: &str| {
        let mut p = l.splitn(3, '\t');
        let (was, now) = (p.next()?.parse().ok()?, p.next()?.parse().ok()?);
        Some(Low { id: p.next().filter(|i| !i.is_empty())?.into(), was, now }).filter(|l| (0.0..=1.0).contains(&l.was) && (0.0..=1.0).contains(&l.now))
    };
    t.lines().filter_map(one).collect()
}
/// How loud a program becomes when it is given back: as before, unless a hand has moved it in between. One program can play
/// two things, each with a volume of its own, and Windows knows both by the same name.
fn given_back(down: &[Low], id: &str, found: f32) -> Option<f32> {
    down.iter().find(|l| l.id == id && (found - l.now).abs() < 0.0005).map(|l| l.was)
}
fn lower(d: &IMMDevice, down: &mut Vec<Low>) {
    let mut set = vec![];
    for (c, v, _) in controls(d).unwrap_or_default() {
        unsafe {
            // Not what the bar says itself.
            let plays = c.GetState().is_ok_and(|s| s == AudioSessionStateActive) && c.GetProcessId().is_ok_and(|p| p != std::process::id());
            let (Ok(id), Ok(was)) = (c.GetSessionIdentifier().map(take), v.GetMasterVolume()) else { continue };
            // It is down already.
            let low = given_back(down, &id, was).is_some();
            if plays && !low && was > 0.02 && !v.GetMute().is_ok_and(|m| m.as_bool()) {
                down.push(Low { id, was, now: was * LOW });
                set.push((v, was * LOW));
            }
        }
    }
    if set.is_empty() {
        return;
    }
    // First on paper, then in the room.
    if std::fs::write(low_file(), write_low(down)).is_err() {
        return down.clear();
    }
    for (v, x) in set {
        let _ = unsafe { v.SetMasterVolume(x, std::ptr::null()) };
    }
}
/// A program that has closed in the meantime stays on the list: Windows would open it as quiet as it was.
fn raise(d: &IMMDevice, down: &mut Vec<Low>) {
    if down.is_empty() {
        return;
    }
    let mut seen = vec![];
    for (c, v, _) in controls(d).unwrap_or_default() {
        unsafe {
            let (Ok(id), Ok(found)) = (c.GetSessionIdentifier().map(take), v.GetMasterVolume()) else { continue };
            if let Some(x) = given_back(down, &id, found) {
                let _ = v.SetMasterVolume(x, std::ptr::null());
            }
            seen.push(id);
        }
    }
    down.retain(|l| !seen.contains(&l.id));
    // Nobody closes twenty programs while he says one sentence.
    down.drain(..down.len().saturating_sub(20));
    let _ = if down.is_empty() { std::fs::remove_file(low_file()) } else { std::fs::write(low_file(), write_low(down)) };
}
/// Wait until everything is as loud again as it was, but no longer than that: for the end of the program, when
/// `Cmd::Lower(false)` is only on its way. Where nothing was turned down there is nothing to wait for.
pub fn wait_raised(most: Duration) {
    gone(&low_file(), most);
}
/// Whether that file went, looked at every hundredth of a second.
fn gone(file: &std::path::Path, most: Duration) -> bool {
    let since = Instant::now();
    while file.exists() {
        if since.elapsed() >= most {
            return false;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    true
}
/// Whether anything can be heard from this laptop right now. Takes up to a twentieth of a second, so not from the window.
pub fn playing() -> bool {
    let meter = || -> Result<IAudioMeterInformation> { unsafe { enumerator()?.GetDefaultAudioEndpoint(eRender, eMultimedia)?.Activate(CLSCTX_ALL, None) } };
    let Ok(m) = meter() else { return false };
    (0..5).any(|i| {
        if i > 0 {
            std::thread::sleep(Duration::from_millis(12));
        }
        unsafe { m.GetPeakValue() }.is_ok_and(|p| p > 0.004)
    })
}

type Control = (IAudioSessionControl2, ISimpleAudioVolume, String);
fn controls(d: &IMMDevice) -> Result<Vec<Control>> {
    unsafe {
        let m: IAudioSessionManager2 = d.Activate(CLSCTX_ALL, None)?;
        let l = m.GetSessionEnumerator()?;
        let mut out = vec![];
        for i in 0..l.GetCount()? {
            let c: IAudioSessionControl2 = l.GetSession(i)?.cast()?;
            if c.GetState()? == AudioSessionStateExpired {
                continue;
            }
            let exe = if c.IsSystemSoundsSession().0 == 0 { String::new() } else { c.GetProcessId().ok().and_then(process_path).unwrap_or_default() };
            if exe.is_empty() && c.IsSystemSoundsSession().0 != 0 {
                continue;
            }
            let v = c.cast()?;
            out.push((c, v, exe));
        }
        Ok(out)
    }
}
fn sessions(d: &IMMDevice) -> Vec<Session> {
    let mut out: Vec<Session> = vec![];
    for (c, v, exe) in controls(d).unwrap_or_default() {
        unsafe {
            let s = Session { exe, volume: v.GetMasterVolume().unwrap_or(1.0), muted: v.GetMute().is_ok_and(|m| m.as_bool()), playing: c.GetState().is_ok_and(|s| s == AudioSessionStateActive) };
            match out.iter_mut().find(|o| o.exe == s.exe) {
                Some(o) => o.playing |= s.playing,
                None => out.push(s),
            }
        }
    }
    out.sort_by_key(|s| (s.exe.is_empty(), !s.playing, s.exe.to_lowercase()));
    out
}

/// Runs until the sender is dropped.
pub fn start(post: Post<Sound>) -> Sender<Cmd> {
    let (tx, rx) = channel();
    let own = tx.clone();
    crate::util::thread("sound", move || unsafe {
        let Ok(e) = enumerator() else { return };
        let on_volume: IAudioEndpointVolumeCallback = Listener(own.clone()).into();
        let on_device: IMMNotificationClient = Listener(own.clone()).into();
        let _ = e.RegisterEndpointNotificationCallback(&on_device);
        let mut open: Option<(IMMDevice, IAudioEndpointVolume, String)> = None;
        let mut last = Sound::default();
        let mut watch = false;
        // From a bar that ended while something was turned down.
        let mut down = std::fs::read_to_string(low_file()).map(|t| read_low(&t)).unwrap_or_default();
        let mut next = if down.is_empty() { Cmd::Refresh } else { Cmd::Lower(false) };
        let mut speaks = false;
        // Taken from the queue, but not yet its turn.
        let mut kept = None;
        loop {
            let current = e.GetDefaultAudioEndpoint(eRender, eMultimedia).ok();
            let id = current.as_ref().and_then(|d| d.GetId().ok()).map(take).unwrap_or_default();
            if open.as_ref().map_or("", |o| o.2.as_str()) != id {
                if let Some(o) = open.take() {
                    let _ = o.1.UnregisterControlChangeNotify(&on_volume);
                }
                if let Some(d) = current {
                    if let Ok(v) = d.Activate::<IAudioEndpointVolume>(CLSCTX_ALL, None) {
                        let _ = v.RegisterControlChangeNotify(&on_volume);
                        open = Some((d, v, id.clone()));
                    }
                }
            }
            if let Some((d, v, _)) = &open {
                match &next {
                    Cmd::Volume(x) => {
                        let _ = v.SetMasterVolumeLevelScalar(x.clamp(0.0, 1.0), std::ptr::null());
                        let _ = v.SetMute(*x <= 0.001, std::ptr::null());
                    }
                    Cmd::Step(n) => {
                        let now = v.GetMasterVolumeLevelScalar().unwrap_or(0.0);
                        let x = ((now * 100.0).round() + *n as f32) / 100.0;
                        let _ = v.SetMasterVolumeLevelScalar(x.clamp(0.0, 1.0), std::ptr::null());
                        let _ = v.SetMute(x <= 0.001, std::ptr::null());
                    }
                    Cmd::ToggleMute => {
                        let m = v.GetMute().is_ok_and(|m| m.as_bool());
                        let _ = v.SetMute(!m, std::ptr::null());
                    }
                    Cmd::Muted(m) => {
                        let _ = v.SetMute(*m, std::ptr::null());
                    }
                    Cmd::Session(exe, x) => {
                        for (_, s, _) in controls(d).unwrap_or_default().iter().filter(|c| c.2 == *exe) {
                            let _ = s.SetMasterVolume(x.clamp(0.0, 1.0), std::ptr::null());
                            let _ = s.SetMute(false, std::ptr::null());
                        }
                    }
                    Cmd::Lower(true) => {
                        speaks = true;
                        lower(d, &mut down);
                    }
                    Cmd::Lower(false) => {
                        speaks = false;
                        raise(d, &mut down);
                    }
                    // What was closed while it was down may be there again.
                    Cmd::Refresh if !speaks => raise(d, &mut down),
                    Cmd::SessionMute(exe, m) => {
                        for (_, s, _) in controls(d).unwrap_or_default().iter().filter(|c| c.2 == *exe) {
                            let _ = s.SetMute(*m, std::ptr::null());
                        }
                    }
                    _ => {}
                }
            }
            match &next {
                Cmd::Device(id) => {
                    if let Ok(p) = CoCreateInstance::<_, IPolicyConfig>(&POLICY, None, CLSCTX_ALL) {
                        let id = HSTRING::from(id);
                        for role in [eConsole, eMultimedia, eCommunications] {
                            let _ = p.SetDefaultEndpoint(PCWSTR(id.as_ptr()), role).ok();
                        }
                    }
                }
                Cmd::Watch(w) => watch = *w,
                _ => {}
            }
            let mut now = Sound { device: id, devices: devices(&e).unwrap_or_default(), ..Default::default() };
            if let Some((d, v, _)) = &open {
                now.volume = v.GetMasterVolumeLevelScalar().unwrap_or(0.0);
                now.muted = v.GetMute().is_ok_and(|m| m.as_bool());
                if watch {
                    now.sessions = sessions(d);
                }
            }
            if now != last {
                last = now.clone();
                post(now);
            }
            next = match kept.take() {
                Some(c) => c,
                None => match if watch { rx.recv_timeout(Duration::from_millis(900)) } else { rx.recv().map_err(|_| RecvTimeoutError::Disconnected) } {
                    Ok(c) => c,
                    Err(RecvTimeoutError::Timeout) => Cmd::Refresh,
                    Err(_) => break,
                },
            };
            // A dragged slider sends many values; only the latest matters.
            while let Ok(c) = rx.try_recv() {
                match (&next, &c) {
                    (_, Cmd::Refresh) => {}
                    (Cmd::Refresh, _) | (Cmd::Volume(_), Cmd::Volume(_)) => next = c,
                    (Cmd::Session(a, _), Cmd::Session(b, _)) if a == b => next = c,
                    (Cmd::Step(a), Cmd::Step(b)) => next = Cmd::Step(a + b),
                    _ => {
                        kept = Some(c);
                        break;
                    }
                }
            }
        }
        if let Some((d, ..)) = &open {
            raise(d, &mut down);
        }
        let _ = e.UnregisterEndpointNotificationCallback(&on_device);
    });
    tx
}
pub const BANDS: usize = 5;
static LISTENING: AtomicU32 = AtomicU32::new(0);

/// Listen to what is being played and report how loud each band is, about 30 times a second.
/// Only the loudness leaves this function; the sound itself is thrown away.
pub fn listen(post: Post<[f32; BANDS]>) {
    let me = LISTENING.fetch_add(1, Relaxed) + 1;
    crate::util::thread("levels", move || {
        while LISTENING.load(Relaxed) == me {
            // The output may change or vanish; start over with whatever is there.
            let _ = capture(me, &post);
            std::thread::sleep(Duration::from_millis(500));
        }
    });
}
pub fn stop_listening() {
    LISTENING.fetch_add(1, Relaxed);
}

const N: usize = 1024;
fn capture(me: u32, post: &Post<[f32; BANDS]>) -> Result<()> {
    unsafe {
        let d = enumerator()?.GetDefaultAudioEndpoint(eRender, eMultimedia)?;
        let c: IAudioClient = d.Activate(CLSCTX_ALL, None)?;
        let f = c.GetMixFormat()?;
        let (channels, rate, bits) = ((*f).nChannels as usize, (*f).nSamplesPerSec as f32, (*f).wBitsPerSample);
        let r = c.Initialize(AUDCLNT_SHAREMODE_SHARED, AUDCLNT_STREAMFLAGS_LOOPBACK, 2_000_000, 0, f, None);
        CoTaskMemFree(Some(f as _));
        r?;
        // The shared mix is always 32-bit float.
        if bits != 32 || channels == 0 {
            return Ok(());
        }
        let cap: IAudioCaptureClient = c.GetService()?;
        c.Start()?;
        let mut ring = vec![0f32; N];
        let mut at = 0;
        let mut out = [0f32; BANDS];
        let mut quiet = 0;
        while LISTENING.load(Relaxed) == me {
            std::thread::sleep(Duration::from_millis(33));
            let mut any = false;
            while cap.GetNextPacketSize()? > 0 {
                let (mut p, mut n, mut flags) = (std::ptr::null_mut(), 0u32, 0u32);
                cap.GetBuffer(&mut p, &mut n, &mut flags, None, None)?;
                let silent = flags & AUDCLNT_BUFFERFLAGS_SILENT.0 as u32 != 0 || p.is_null();
                for i in 0..n as usize {
                    let s = if silent { 0.0 } else { (0..channels).map(|k| *(p as *const f32).add(i * channels + k)).sum::<f32>() / channels as f32 };
                    ring[at] = s;
                    at = (at + 1) % N;
                }
                any |= n > 0 && !silent;
                cap.ReleaseBuffer(n)?;
            }
            let now = if any { bands(&ring, at, rate) } else { [0.0; BANDS] };
            for (o, n) in out.iter_mut().zip(now) {
                // Up at once, down gently.
                *o = if n > *o { *o + (n - *o) * 0.65 } else { *o * 0.80 + n * 0.20 };
            }
            quiet = if out.iter().all(|v| *v < 0.01) { quiet + 1 } else { 0 };
            if quiet < 4 {
                post(out);
            }
        }
        c.Stop()
    }
}

/// Loudness of five bands, 0–1, from the last `N` samples.
fn bands(ring: &[f32], at: usize, rate: f32) -> [f32; BANDS] {
    let mut re: Vec<f32> = (0..N).map(|i| ring[(at + i) % N] * (0.5 - 0.5 * (std::f32::consts::TAU * i as f32 / N as f32).cos())).collect();
    let mut im = vec![0f32; N];
    fft(&mut re, &mut im);
    const EDGES: [f32; BANDS + 1] = [50.0, 160.0, 400.0, 1000.0, 3000.0, 10000.0];
    std::array::from_fn(|b| {
        let i = |hz: f32| ((hz * N as f32 / rate) as usize).clamp(1, N / 2 - 1);
        let (lo, hi) = (i(EDGES[b]), i(EDGES[b + 1]).max(i(EDGES[b]) + 1));
        let peak = (lo..hi).map(|k| re[k].hypot(im[k])).fold(0.0, f32::max) / (N as f32 / 4.0);
        // Music gets quieter towards the treble; lift it so that all bars dance.
        let db = 20.0 * (peak * (1.0 + b as f32 * 0.9)).max(1e-6).log10();
        ((db + 52.0) / 46.0).clamp(0.0, 1.0)
    })
}
fn fft(re: &mut [f32], im: &mut [f32]) {
    let n = re.len();
    let mut j = 0;
    for i in 1..n {
        let mut bit = n >> 1;
        while j & bit != 0 {
            j ^= bit;
            bit >>= 1;
        }
        j |= bit;
        if i < j {
            re.swap(i, j);
            im.swap(i, j);
        }
    }
    let mut len = 2;
    while len <= n {
        let (ws, wc) = (-std::f32::consts::TAU / len as f32).sin_cos();
        for s in (0..n).step_by(len) {
            let (mut cr, mut ci) = (1.0f32, 0.0f32);
            for k in s..s + len / 2 {
                let m = k + len / 2;
                let (tr, ti) = (re[m] * cr - im[m] * ci, re[m] * ci + im[m] * cr);
                (re[m], im[m]) = (re[k] - tr, im[k] - ti);
                re[k] += tr;
                im[k] += ti;
                (cr, ci) = (cr * wc - ci * ws, cr * ws + ci * wc);
            }
        }
        len <<= 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn what_was_turned_down_is_found_again() {
        let l = vec![Low { id: "{0.0.0}.{a}|\\Device\\music player.exe%b{0}".into(), was: 0.75, now: 0.15 }, Low { id: "x".into(), was: 1.0, now: 0.2 }];
        assert_eq!(read_low(&write_low(&l)), l);
        for bad in ["", "1\t0.2", "1\t0.2\t", "7\t0.2\tx", "a\tb\tc", "NaN\t0.2\tx"] {
            assert_eq!(read_low(bad), vec![], "{bad:?}");
        }
    }
    #[test]
    fn the_end_waits_for_the_volume_but_not_for_long() {
        let file = std::env::temp_dir().join(format!("smooth-lowered-{}.txt", std::process::id()));
        let since = Instant::now();
        assert!(gone(&file, Duration::from_secs(60)) && since.elapsed() < Duration::from_secs(5), "nothing was turned down");
        // A program that has closed in the meantime stays on the list.
        std::fs::write(&file, "x").unwrap();
        let since = Instant::now();
        assert!(!gone(&file, Duration::from_millis(50)) && since.elapsed() >= Duration::from_millis(50));
        let (path, since) = (file.clone(), Instant::now());
        let t = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(60));
            std::fs::remove_file(path).unwrap();
        });
        assert!(gone(&file, Duration::from_secs(60)) && since.elapsed() < Duration::from_secs(30));
        t.join().unwrap();
    }
    #[test]
    fn a_volume_moved_by_hand_stays() {
        let one = |id: &str, was: f32| Low { id: id.into(), was, now: was * LOW };
        // The browser plays two things, one of them at half the volume.
        let l = [one("x", 0.8), one("y", 1.0), one("y", 0.5)];
        assert_eq!((given_back(&l, "x", 0.8 * LOW), given_back(&l, "x", 0.5), given_back(&l, "x", 0.8), given_back(&l, "z", 0.8 * LOW)), (Some(0.8), None, None, None));
        assert_eq!((given_back(&l, "y", LOW), given_back(&l, "y", 0.5 * LOW), given_back(&l, "y", 0.2)), (Some(1.0), Some(0.5), None));
    }
    #[test]
    fn a_tone_lights_up_its_band() {
        for (hz, band) in [(90.0, 0), (250.0, 1), (700.0, 2), (2000.0, 3), (6000.0, 4)] {
            let ring: Vec<f32> = (0..N).map(|i| (std::f32::consts::TAU * hz * i as f32 / 48000.0).sin() * 0.5).collect();
            let b = bands(&ring, 0, 48000.0);
            let top = (0..BANDS).max_by(|x, y| b[*x].total_cmp(&b[*y])).unwrap();
            assert_eq!(top, band, "{hz} Hz: {b:?}");
        }
        assert_eq!(bands(&vec![0.0; N], 0, 48000.0), [0.0; BANDS]);
    }
}
