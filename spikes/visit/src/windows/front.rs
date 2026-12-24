//! Which window is in front or at a place of the screen. It reads numbers only,
//! never a title.

use std::path::Path;

use windows::Win32::Foundation::{CloseHandle, HWND, POINT, RECT};
use windows::Win32::Graphics::Gdi::{
    GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromWindow,
};
use windows::Win32::System::Threading::{
    OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW,
};
use windows::Win32::UI::WindowsAndMessaging::{
    GA_ROOT, GetAncestor, GetForegroundWindow, GetWindowRect, GetWindowThreadProcessId,
    WindowFromPoint,
};
use windows::core::PWSTR;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Front {
    pub process: u32,
    window: isize,
}

/// The process of a window, or 0 if there is no such window.
fn process_of(window: HWND) -> u32 {
    let mut process = 0;
    // SAFETY: `process` is a valid place for the answer, and any handle is allowed.
    unsafe { GetWindowThreadProcessId(window, Some(&mut process)) };
    process
}

pub fn front() -> Option<Front> {
    // SAFETY: it takes nothing.
    let window = unsafe { GetForegroundWindow() };
    let process = process_of(window);
    (process != 0).then_some(Front {
        process,
        window: window.0 as isize,
    })
}

/// Whether a click at a place of the screen would reach a window of our own. The
/// numbers are pixels.
pub fn is_ours_at((x, y): (f64, f64)) -> bool {
    let point = POINT {
        x: x.round() as i32,
        y: y.round() as i32,
    };
    // The page inside our window belongs to a process of WebView2, so the window
    // around it counts.
    // SAFETY: any place and any handle is allowed.
    let window = unsafe { GetAncestor(WindowFromPoint(point), GA_ROOT) };
    process_of(window) == std::process::id()
}

/// Whether a program in this folder is built with Electron. Visual Studio Code
/// keeps its files in a folder with the name of the version since 2026.
fn holds_electron_app(folder: &Path) -> bool {
    let here = |folder: &Path| {
        let resources = folder.join("resources");
        resources.join("app.asar").is_file() || resources.join("app").is_dir()
    };
    here(folder)
        || std::fs::read_dir(folder)
            .is_ok_and(|inside| inside.flatten().any(|entry| here(&entry.path())))
}

impl Front {
    /// Whether this window gets the keys. On Windows that is the one in front.
    pub fn has_keyboard(self) -> Option<bool> {
        Some(front() == Some(self))
    }

    pub fn handle(self) -> HWND {
        HWND(self.window as *mut _)
    }

    pub fn is_full_screen(self) -> bool {
        let mut place = RECT::default();
        let mut screen = MONITORINFO {
            cbSize: size_of::<MONITORINFO>() as u32,
            ..MONITORINFO::default()
        };
        // SAFETY: both structures are valid, and `cbSize` holds the right size.
        let read = unsafe {
            let monitor = MonitorFromWindow(self.handle(), MONITOR_DEFAULTTONEAREST);
            GetWindowRect(self.handle(), &mut place).is_ok()
                && GetMonitorInfoW(monitor, &mut screen).as_bool()
        };
        read && place == screen.rcMonitor
    }

    /// Whether the app is built with Electron. None if its files cannot be seen.
    pub fn is_electron(self) -> Option<bool> {
        let mut path = [0_u16; 1024];
        let mut length = path.len() as u32;
        // SAFETY: `length` is the size of `path`, and the handle is closed again.
        unsafe {
            let process =
                OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, self.process).ok()?;
            let read = QueryFullProcessImageNameW(
                process,
                PROCESS_NAME_WIN32,
                PWSTR(path.as_mut_ptr()),
                &mut length,
            );
            let _ = CloseHandle(process);
            read.ok()?;
        }
        let path = String::from_utf16_lossy(&path[..length as usize]);
        Some(holds_electron_app(Path::new(&path).parent()?))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn electron_apps_are_found_with_and_without_a_folder_for_the_version() {
        for (app, expected) in [
            ("resources/app", true),
            ("0123456789/resources/app", true),
            ("resources/other", false),
            ("a/b/resources/app", false),
        ] {
            let folder = tempfile::tempdir().unwrap();
            std::fs::create_dir_all(folder.path().join(app)).unwrap();
            assert_eq!(holds_electron_app(folder.path()), expected, "{app}");
        }
        let folder = tempfile::tempdir().unwrap();
        std::fs::create_dir(folder.path().join("resources")).unwrap();
        std::fs::write(folder.path().join("resources/app.asar"), "").unwrap();
        assert!(holds_electron_app(folder.path()));
    }
}
