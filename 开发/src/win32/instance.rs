use super::*;
use std::{
    hash::{DefaultHasher, Hash, Hasher},
    path::Path,
    time::Duration,
};

pub const CLASS: &str = "SlipDesktopUI";
const PROPERTY: &str = "Slip.LibraryId";

// The file lock decides ownership. The property only routes a second launch
// to the ready window for this directory, including when started via an alias.
fn id(dir: &Path) -> Option<usize> {
    let mut hash = DefaultHasher::new();
    dir.canonicalize().ok()?.hash(&mut hash);
    Some((hash.finish() as usize).max(1))
}

pub unsafe fn publish(w: HWND, dir: &Path) {
    if let Some(key) = id(dir) {
        SetPropW(w, wide(PROPERTY).as_ptr(), key as HANDLE);
    }
}

pub unsafe fn unpublish(w: HWND) {
    RemovePropW(w, wide(PROPERTY).as_ptr());
}

pub unsafe fn activate(dir: &Path, toggle: bool) -> bool {
    let Some(key) = id(dir) else { return false };
    let class = wide(CLASS);
    let property = wide(PROPERTY);
    // Another launch may hold the lock while still building its first frame.
    for _ in 0..50 {
        let mut w = null_mut();
        loop {
            w = FindWindowExW(null_mut(), w, class.as_ptr(), null());
            if w.is_null() {
                break;
            }
            if GetPropW(w, property.as_ptr()) as usize != key {
                continue;
            }
            if IsIconic(w) != 0 {
                ShowWindowAsync(w, SW_RESTORE);
            } else if GetForegroundWindow() == w {
                if toggle {
                    ShowWindowAsync(w, SW_MINIMIZE);
                }
                return true;
            }
            let popup = GetLastActivePopup(w);
            let target = if IsWindowEnabled(w) == 0 && IsWindowVisible(popup) != 0 {
                popup
            } else {
                w
            };
            if SetForegroundWindow(target) == 0 {
                FlashWindow(w, 1);
            }
            return true;
        }
        std::thread::sleep(Duration::from_millis(30));
    }
    false
}
