//! Which programs are using the microphone or the camera right now.
use crate::Post;
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::System::Registry::*;
use windows::Win32::System::Threading::*;

#[derive(Clone, Debug, PartialEq, Default)]
pub struct InUse {
    /// Program paths or app ids.
    pub microphone: Vec<String>,
    pub camera: Vec<String>,
}
const STORE: &str = r"Software\Microsoft\Windows\CurrentVersion\CapabilityAccessManager\ConsentStore";

fn children(path: &str) -> Vec<String> {
    unsafe {
        let mut k = HKEY::default();
        if RegOpenKeyExW(HKEY_CURRENT_USER, &HSTRING::from(path), None, KEY_READ, &mut k).is_err() {
            return vec![];
        }
        let mut out = vec![];
        for i in 0.. {
            let (mut b, mut n) = ([0u16; 256], 256u32);
            if RegEnumKeyExW(k, i, Some(PWSTR(b.as_mut_ptr())), &mut n, None, None, None, None).is_err() {
                break;
            }
            out.push(String::from_utf16_lossy(&b[..n as usize]));
        }
        let _ = RegCloseKey(k);
        out
    }
}
fn using(what: &str) -> Vec<String> {
    let base = format!("{STORE}\\{what}");
    let active = |p: &str| {
        let q = |n: &str| crate::util::reg_bytes(HKEY_CURRENT_USER, p, n).filter(|b| b.len() == 8).map(|b| u64::from_le_bytes(b.try_into().unwrap()));
        q("LastUsedTimeStart").is_some_and(|v| v > 0) && q("LastUsedTimeStop") == Some(0)
    };
    let mut out: Vec<String> = children(&base).into_iter().filter(|c| c != "NonPackaged" && active(&format!("{base}\\{c}"))).collect();
    let desktop = format!("{base}\\NonPackaged");
    out.extend(children(&desktop).into_iter().filter(|c| active(&format!("{desktop}\\{c}"))).map(|c| c.replace('#', "\\")));
    out.retain(|p| !of_windows(p));
    out
}
/// Windows' own parts are not worth an alert.
fn of_windows(path: &str) -> bool {
    path.to_lowercase().contains("\\windows\\system32\\")
}
/// Those of Windows' list and those that are heard taking sound, each once. A program of the Store is in the list by its
/// name and among the others by its path; the name is the first part of its folder and the last after the `_`. Our own
/// listener and we ourselves are only known from the list: it says when they are at it.
fn joined(mut listed: Vec<String>, heard: Vec<String>, ours: &[String]) -> Vec<String> {
    for h in heard {
        let low = h.to_lowercase();
        let same = |l: &String| {
            let l = l.to_lowercase();
            l == low || l.rsplit_once('_').is_some_and(|(name, by)| !l.contains('\\') && low.contains(&format!("\\{name}_")) && low.contains(&format!("_{by}\\")))
        };
        if !of_windows(&h) && !ours.iter().any(|o| o.eq_ignore_ascii_case(&h)) && !listed.iter().any(same) {
            listed.push(h);
        }
    }
    listed
}

/// Reports now and on every change. Sleeps in between, and looks every two seconds who takes sound.
pub fn watch(post: Post<InUse>) {
    crate::util::thread("privacy", move || unsafe {
        let mut k = HKEY::default();
        if RegOpenKeyExW(HKEY_CURRENT_USER, &HSTRING::from(STORE), None, KEY_NOTIFY | KEY_READ, &mut k).is_err() {
            return;
        }
        let Ok(e) = CreateEventW(None, false, false, None) else { return };
        let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED);
        let me = std::env::current_exe().map(|p| p.to_string_lossy().into_owned()).unwrap_or_default();
        let mut last = InUse::default();
        loop {
            if RegNotifyChangeKeyValue(k, true, REG_NOTIFY_CHANGE_NAME | REG_NOTIFY_CHANGE_LAST_SET, Some(e), true).is_err() {
                return;
            }
            loop {
                let ours: Vec<String> = crate::voice::listener().into_iter().chain([me.clone()]).collect();
                let now = InUse { microphone: joined(using("microphone"), crate::mic::takers(), &ours), camera: using("webcam") };
                if now != last {
                    last = now.clone();
                    post(now);
                }
                match WaitForSingleObject(e, 2000) {
                    WAIT_OBJECT_0 => break,
                    WAIT_TIMEOUT => {}
                    _ => return,
                }
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn who_takes_sound_is_named_once_and_our_own_listener_is_not() {
        let v = |l: &[&str]| l.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        let teams = r"C:\Program Files\WindowsApps\MSTeams_26.1.0.0_x64__8wekyb3d8bbwe\ms-teams.exe";
        let brave = r"C:\Program Files\Brave\brave.exe";
        let ear = r"C:\Python\python.exe";
        let got = joined(v(&["MSTeams_8wekyb3d8bbwe"]), v(&[teams, brave, brave, ear, r"C:\Windows\System32\svchost.exe"]), &v(&[r"c:\python\PYTHON.exe"]));
        assert_eq!(got, v(&["MSTeams_8wekyb3d8bbwe", brave]));
        assert_eq!(joined(vec![], v(&[teams]), &[]), v(&[teams]));
    }
}
