//! Ties a process that was started to this one, so that nothing of it is left when the bar ends, however it ends.
//!
//! It is a job object that ends all that is in it when its last handle closes. Windows closes the handles of a process that
//! was killed, too. Whatever the process starts belongs to the job as well.
use std::os::windows::io::AsRawHandle;
use std::os::windows::process::CommandExt;
use std::process::{Child, Command};
use windows::core::{Result, PCWSTR};
use windows::Win32::Foundation::{CloseHandle, E_FAIL, HANDLE};
use windows::Win32::System::Diagnostics::ToolHelp::*;
use windows::Win32::System::JobObjects::*;
use windows::Win32::System::Threading::{OpenThread, ResumeThread, CREATE_NO_WINDOW, CREATE_SUSPENDED, THREAD_SUSPEND_RESUME};

pub struct Tie(HANDLE);
// A handle belongs to the process and not to one of its threads.
unsafe impl Send for Tie {}
unsafe impl Sync for Tie {}

impl Tie {
    pub fn new() -> Result<Tie> {
        unsafe {
            // Nobody inherits this handle: a child that had it would keep itself alive.
            let t = Tie(CreateJobObjectW(None, PCWSTR::null())?);
            let mut i = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
            // The second one: a crash in it ends it without a message of Windows on the screen.
            i.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE | JOB_OBJECT_LIMIT_DIE_ON_UNHANDLED_EXCEPTION;
            SetInformationJobObject(t.0, JobObjectExtendedLimitInformation, &i as *const _ as _, size_of_val(&i) as u32)?;
            Ok(t)
        }
    }
    /// Start it without a window, and tied from its first moment: it stands still until it is in the job. If it cannot be
    /// tied, it does not run at all.
    pub fn start(&self, c: &mut Command) -> std::io::Result<Child> {
        let mut c = c.creation_flags(CREATE_NO_WINDOW.0 | CREATE_SUSPENDED.0).spawn()?;
        let tied = unsafe { AssignProcessToJobObject(self.0, HANDLE(c.as_raw_handle() as _)) }.and_then(|_| wake(c.id()));
        if let Err(e) = tied {
            let _ = c.kill();
            let _ = c.wait();
            return Err(e.into());
        }
        Ok(c)
    }
    /// End all of it now.
    pub fn end(&self) {
        let _ = unsafe { TerminateJobObject(self.0, 1) };
    }
}
impl Drop for Tie {
    fn drop(&mut self) {
        let _ = unsafe { CloseHandle(self.0) };
    }
}
/// Let a process go on that was started standing still. It has one thread then, and Windows gives no handle of that.
fn wake(pid: u32) -> Result<()> {
    unsafe {
        let all = CreateToolhelp32Snapshot(TH32CS_SNAPTHREAD, 0)?;
        let mut t = THREADENTRY32 { dwSize: size_of::<THREADENTRY32>() as u32, ..Default::default() };
        let mut more = Thread32First(all, &mut t);
        let mut woken = Err(E_FAIL.into());
        while more.is_ok() {
            if t.th32OwnerProcessID == pid {
                if let Ok(h) = OpenThread(THREAD_SUSPEND_RESUME, false, t.th32ThreadID) {
                    if ResumeThread(h) != u32::MAX {
                        woken = Ok(());
                    }
                    let _ = CloseHandle(h);
                }
            }
            more = Thread32Next(all, &mut t);
        }
        let _ = CloseHandle(all);
        woken
    }
}
