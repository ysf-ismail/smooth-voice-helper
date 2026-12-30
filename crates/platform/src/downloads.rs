//! The names and sizes in the downloads folder, looked at when Windows says something there changed. No file is opened.
use crate::util::take;
use windows::core::HSTRING;
use windows::Win32::Foundation::*;
use windows::Win32::Storage::FileSystem::*;
use windows::Win32::System::Threading::*;
use windows::Win32::UI::Shell::{FOLDERID_Downloads, SHGetKnownFolderPath, KF_FLAG_DEFAULT};

/// Ends the watch when it is dropped.
pub struct Watch(isize);
impl Drop for Watch {
    fn drop(&mut self) {
        unsafe {
            let _ = SetEvent(HANDLE(self.0 as _));
        }
    }
}

fn list(dir: &std::path::Path) -> Vec<(String, u64)> {
    let Ok(read) = std::fs::read_dir(dir) else { return vec![] };
    read.flatten()
        .filter(|e| e.file_type().is_ok_and(|t| t.is_file()))
        .filter_map(|e| {
            // The size in the list may lag behind while a file is being written.
            let mut d = WIN32_FILE_ATTRIBUTE_DATA::default();
            unsafe { GetFileAttributesExW(&HSTRING::from(e.path().as_os_str()), GetFileExInfoStandard, &mut d as *mut _ as _) }.ok()?;
            Some((e.file_name().to_string_lossy().into_owned(), (d.nFileSizeHigh as u64) << 32 | d.nFileSizeLow as u64))
        })
        .collect()
}

/// `look` is given the folder, and says whether something is on its way. Only then is it looked at again by itself, once
/// a second; else the thread sleeps until Windows wakes it.
pub fn watch(mut look: impl FnMut(&[(String, u64)]) -> bool + Send + 'static) -> Option<Watch> {
    let dir = std::path::PathBuf::from(unsafe { SHGetKnownFolderPath(&FOLDERID_Downloads, KF_FLAG_DEFAULT, None) }.ok().map(take).filter(|p| !p.is_empty())?);
    let stop = unsafe { CreateEventW(None, true, false, None) }.ok()?.0 as isize;
    crate::util::thread("downloads", move || unsafe {
        let stop = HANDLE(stop as _);
        let how = FILE_NOTIFY_CHANGE_FILE_NAME | FILE_NOTIFY_CHANGE_SIZE | FILE_NOTIFY_CHANGE_LAST_WRITE;
        if let Ok(change) = FindFirstChangeNotificationW(&HSTRING::from(dir.as_os_str()), false, how) {
            loop {
                if !look(&list(&dir)) {
                    if WaitForMultipleObjects(&[stop, change], false, INFINITE) == WAIT_OBJECT_0 {
                        break;
                    }
                    let _ = FindNextChangeNotification(change);
                }
                // Never more than once a second.
                if WaitForSingleObject(stop, 1000) == WAIT_OBJECT_0 {
                    break;
                }
            }
            let _ = FindCloseChangeNotification(change);
        }
        let _ = CloseHandle(stop);
    });
    Some(Watch(stop))
}
