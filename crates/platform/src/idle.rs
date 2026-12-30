//! How long nobody has touched anything, and what Windows says about whether the screen is being watched all the same.
//! Only asked, never changed: nothing here keeps the screen or the laptop awake.
use windows::Win32::System::Power::{CallNtPowerInformation, SystemExecutionState, ES_DISPLAY_REQUIRED};
use windows::Win32::System::SystemInformation::GetTickCount;
use windows::Win32::UI::Input::KeyboardAndMouse::{GetLastInputInfo, LASTINPUTINFO};

/// When the mouse or a key was last used, in milliseconds since Windows started. It changes with every use.
pub fn last_input() -> u32 {
    let mut i = LASTINPUTINFO { cbSize: size_of::<LASTINPUTINFO>() as u32, dwTime: 0 };
    let _ = unsafe { GetLastInputInfo(&mut i) };
    i.dwTime
}
/// Milliseconds since then.
pub fn idle_ms() -> u64 {
    u64::from(unsafe { GetTickCount() }.wrapping_sub(last_input()))
}
/// A program, any of them, has asked Windows to leave the screen on: a film, a call, a talk that is being given. `true`
/// too when Windows does not say.
pub fn screen_held() -> bool {
    let mut state = 0u32;
    let asked = unsafe { CallNtPowerInformation(SystemExecutionState, None, 0, Some(&mut state as *mut u32 as _), 4) };
    asked.0 != 0 || state & ES_DISPLAY_REQUIRED.0 != 0
}

#[cfg(test)]
mod tests {
    #[test]
    fn nothing_here_keeps_the_laptop_awake() {
        let own = include_str!("idle.rs");
        for call in ["SetThreadExecutionState(", "PowerSetRequest(", "PowerCreateRequest("] {
            assert_eq!(own.matches(call).count(), 1, "{call} only named in this test");
        }
    }
    #[test]
    fn windows_answers() {
        // Whatever it says, it says it.
        let _ = super::screen_held();
        assert!(super::idle_ms() < 1 << 31);
    }
}
