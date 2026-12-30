//! A second, tiny process that waits for the first one to end. However that happens, the
//! Windows taskbar comes back.
use crate::win;
use smooth_platform::{taskbar, util};
use std::os::windows::process::CommandExt;
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::time::Duration;
use windows::core::HSTRING;
use windows::Win32::Foundation::*;
use windows::Win32::System::Threading::*;

/// What a program that has panicked ends with.
pub const PANIC: u32 = 101;
/// How often it was started again after a crash. Handed on from one copy to the next.
const AGAIN: &str = "SMOOTH_AGAIN";
/// More often than that something is wrong for good, and the taskbar of Windows is the better one.
const MOST: u32 = 3;
/// A copy that lived for so long was fine. In seconds.
const FINE: i64 = 3600;

fn spawn(how: &str, pid: u32) {
    if let Ok(exe) = std::env::current_exe() {
        // Its own process group, so closing a console does not take it along.
        let _ = Command::new(exe).args([how, &pid.to_string()]).creation_flags(CREATE_NEW_PROCESS_GROUP.0 | DETACHED_PROCESS.0).spawn();
    }
}
pub fn start() {
    spawn("--guard", std::process::id());
}
/// Is somebody watching this process? Without that the taskbar must not be hidden.
pub fn watched() -> bool {
    exists(&watcher(std::process::id()))
}
/// The same, but give a guard that has just been started the time it needs.
pub fn ready() -> bool {
    (0..150).any(|_| {
        let there = watched();
        if !there {
            std::thread::sleep(Duration::from_millis(20));
        }
        there
    })
}
/// Start another guard if the last one is gone. Cheap enough to be asked all the time.
pub fn keep() {
    static LAST: AtomicU64 = AtomicU64::new(0);
    let now = unsafe { windows::Win32::System::SystemInformation::GetTickCount64() };
    if !watched() && now.saturating_sub(LAST.load(Relaxed)) > 10_000 {
        LAST.store(now, Relaxed);
        start();
    }
}
/// The guard is started by a process that ends at once. That way it belongs to nobody, and
/// "End process tree" in Task Manager does not reach it.
pub fn detach(pid: u32) {
    spawn("--watch", pid);
}

/// So many questions without an answer, about four seconds each, and it is not coming back.
const SILENT: u32 = 6;
/// Whether to start it again, and what to tell the next copy. `None`: enough is enough.
fn again(before: u32, lived: i64) -> Option<u32> {
    let n = if lived > FINE { 0 } else { before };
    (lived > 60 && n < MOST).then_some(n + 1)
}

/// Whether a program that ended with this code fell over. `u32::MAX` is what PowerShell ends one with that somebody
/// wants to be rid of.
fn crashed(code: u32) -> bool {
    code == PANIC || code >= 0xC000_0000 && code != u32::MAX
}

/// The guard itself.
pub fn watch(pid: u32) {
    // Two of them would do everything twice. Kept open until this process ends.
    let mine = unsafe { CreateMutexW(None, false, &watcher(pid)) };
    if mine.is_err() || unsafe { GetLastError() } == ERROR_ALREADY_EXISTS {
        return;
    }
    // Whoever wants it gone has to wait for this one's decision. Kept open until this process ends.
    let _ = unsafe { CreateMutexW(None, false, &guards()) };
    let button = smooth_platform::pilot::act::mark_of(pid);
    let code = unsafe {
        let Ok(p) = OpenProcess(PROCESS_SYNCHRONIZE | PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_TERMINATE, false, pid) else {
            return taskbar::restore();
        };
        // Holds almost nothing in memory while it waits.
        let _ = SetProcessWorkingSetSize(GetCurrentProcess(), usize::MAX, usize::MAX);
        let started = util::now();
        let (mut silent, mut spoke, mut told) = (0, false, false);
        while WaitForSingleObject(p, 2000) == WAIT_TIMEOUT {
            // Stuck in a driver it does not even end when it is told to. Nobody should wait for that without a taskbar.
            if told {
                taskbar::restore();
            }
            // A copy that hangs keeps the taskbar and the keys to itself. Asleep is not hanging: then nobody counts.
            match win::answers(pid) {
                Some(true) => (silent, spoke) = (0, true),
                Some(false) => silent += 1,
                None => silent = 0,
            }
            // It has a lot to do before its first answer.
            if silent >= if spoke { SILENT } else { SILENT * 5 } {
                // Whoever wanted to leave anyway does not have to come back. Nor does one that never answered at all:
                // it would only hang again.
                let _ = TerminateProcess(p, if !spoke || exists(&bye(pid)) || exists(&asked()) { 1 } else { PANIC });
                told = true;
            }
        }
        let mut code = 0;
        let _ = GetExitCodeProcess(p, &mut code);
        let _ = CloseHandle(p);
        (code, util::now() - started)
    };
    // It drew something when it went, and the button of the mouse would stay down.
    smooth_platform::pilot::act::release_after(button);
    // The next copy may be there already. It looks after the taskbar itself.
    if !running() {
        taskbar::restore();
    }
    let second = Duration::from_secs(1);
    std::thread::sleep(second * 2);
    taskbar::settle();
    // Come back after a crash, but not in circles, and not when somebody ended it on purpose.
    let (code, lived) = code;
    let before = std::env::var(AGAIN).ok().and_then(|n| n.parse().ok()).unwrap_or(0);
    if let Some(n) = again(before, lived).filter(|_| crashed(code) && !exists(&asked()) && !running()) {
        if let Ok(exe) = std::env::current_exe() {
            let _ = Command::new(exe).env(AGAIN, n.to_string()).spawn();
            // Until the next copy can be seen, there has to be somebody who can.
            for _ in 0..100 {
                if running() {
                    break;
                }
                std::thread::sleep(Duration::from_millis(50));
            }
        }
        return;
    }
    // Explorer itself may be down, or just starting. Wait until there is a taskbar to give back,
    // unless another copy has taken over.
    for _ in 0..600 {
        if !taskbar::hidden() || running() {
            break;
        }
        std::thread::sleep(second);
        taskbar::restore();
        if !taskbar::hidden() {
            std::thread::sleep(second * 2);
            taskbar::settle();
        }
    }
}

/// Each data folder has its own instance.
fn name() -> HSTRING {
    HSTRING::from(format!("Local\\SmoothShell-{:016x}", folder()))
}
/// What the guard of a process holds while it watches.
fn watcher(pid: u32) -> HSTRING {
    HSTRING::from(format!("Local\\SmoothGuard-{:016x}-{pid}", folder()))
}
/// What a process holds once it was asked to quit.
fn bye(pid: u32) -> HSTRING {
    HSTRING::from(format!("Local\\SmoothBye-{:016x}-{pid}", folder()))
}
/// What somebody holds who wants it gone, until he has ended himself.
fn asked() -> HSTRING {
    HSTRING::from(format!("Local\\SmoothAsked-{:016x}", folder()))
}
/// What every guard holds, whoever it watches.
fn guards() -> HSTRING {
    HSTRING::from(format!("Local\\SmoothGuards-{:016x}", folder()))
}
/// What a process holds for its first moments.
fn new() -> HSTRING {
    HSTRING::from(format!("Local\\SmoothNew-{:016x}", folder()))
}
/// This process has just started. That is over after two seconds, whatever becomes of it.
pub fn born() {
    if let Ok(m) = unsafe { CreateMutexW(None, false, &new()) } {
        let m = m.0 as isize;
        util::thread("born", move || {
            std::thread::sleep(Duration::from_secs(2));
            let _ = unsafe { CloseHandle(HANDLE(m as _)) };
        });
    }
}
pub fn young() -> bool {
    exists(&new())
}
/// This process is about to end because somebody wants it to. Said until it is gone.
pub fn goodbye() {
    let _ = unsafe { CreateMutexW(None, false, &bye(std::process::id())) };
}
/// Ask the copy that is running to quit, and end it if it does not hear that.
pub fn quit() {
    // The guard may be the one that ends it, or may just be about to start it again. Held until this process is gone.
    let _ = unsafe { CreateMutexW(None, false, &asked()) };
    let since = std::time::Instant::now();
    let pid = loop {
        match win::call(win::Call::Quit) {
            Some(pid) => break pid,
            // It is just starting, or its guard is about to decide whether to start it again.
            None if (running() || exists(&guards())) && since.elapsed() < Duration::from_secs(10) => std::thread::sleep(Duration::from_millis(50)),
            None => return,
        }
    };
    // Once it has said goodbye it is saving, and answers nobody.
    let hangs = || {
        let heard = exists(&bye(pid));
        !heard && win::answers(pid) == Some(false) || !ended(pid, Duration::from_secs(if heard { 20 } else { 6 }))
    };
    if !ended(pid, Duration::from_secs(4)) && hangs() {
        smooth_platform::wins::end(pid);
        ended(pid, Duration::from_secs(3));
        // There may be no guard left to do it. Twice does no harm.
        taskbar::restore();
    }
    // Its guard decides two seconds later whether to start it again. Until then it has to see that somebody asked.
    for _ in 0..200 {
        if !exists(&watcher(pid)) {
            break;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
}
fn folder() -> u64 {
    util::data_dir().to_string_lossy().to_lowercase().bytes().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ b as u64).wrapping_mul(0x100_0000_01b3))
}
fn exists(name: &HSTRING) -> bool {
    unsafe { OpenMutexW(SYNCHRONIZATION_SYNCHRONIZE, false, name).map(|m| CloseHandle(m)).is_ok() }
}
pub fn running() -> bool {
    exists(&name())
}
/// `true` when this is the only instance using this data folder.
pub fn alone() -> bool {
    unsafe {
        let Ok(m) = CreateMutexW(None, false, &name()) else { return false };
        // Kept open until the process ends, but not if it belongs to somebody else: it would outlive them.
        let ours = GetLastError() != ERROR_ALREADY_EXISTS;
        if !ours {
            let _ = CloseHandle(m);
        }
        ours
    }
}
/// Wait for a process to end, but not for longer than that.
pub fn ended(pid: u32, time: Duration) -> bool {
    unsafe {
        let Ok(p) = OpenProcess(PROCESS_SYNCHRONIZE, false, pid) else { return true };
        let gone = WaitForSingleObject(p, time.as_millis() as u32) == WAIT_OBJECT_0;
        let _ = CloseHandle(p);
        gone
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn it_gives_up_after_some_crashes() {
        assert_eq!(again(0, 30), None, "it does not even start");
        assert_eq!((again(0, 90), again(1, 90), again(2, 90)), (Some(1), Some(2), Some(3)));
        assert_eq!(again(3, 90), None);
        assert_eq!(again(3, FINE + 1), Some(1), "that was a good one");
    }
    #[test]
    fn it_knows_a_crash() {
        assert!(crashed(PANIC) && crashed(0xC000_0005) && crashed(0xE06D_7363));
        assert!(!crashed(0) && !crashed(1) && !crashed(u32::MAX));
    }
    #[test]
    fn a_guard_can_be_seen() {
        let pid = 4_000_000_001;
        assert!(!exists(&watcher(pid)));
        let m = unsafe { CreateMutexW(None, false, &watcher(pid)) }.unwrap();
        assert!(exists(&watcher(pid)) && !exists(&watcher(pid + 4)));
        let _ = unsafe { CloseHandle(m) };
        assert!(!exists(&watcher(pid)));
    }
}
