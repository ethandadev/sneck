//! Which window is in front. It reads numbers only, never a title.

use std::path::Path;

use windows::Win32::Foundation::{CloseHandle, HWND, RECT};
use windows::Win32::Graphics::Gdi::{
    GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromWindow,
};
use windows::Win32::System::Threading::{
    OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW,
};
use windows::Win32::UI::WindowsAndMessaging::{
    GetForegroundWindow, GetWindowRect, GetWindowThreadProcessId,
};
use windows::core::PWSTR;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Front {
    pub process: u32,
    window: isize,
}

pub fn front() -> Option<Front> {
    // SAFETY: it takes nothing.
    let window = unsafe { GetForegroundWindow() };
    if window.is_invalid() {
        return None;
    }
    let mut process = 0;
    // SAFETY: `process` is a valid place for the answer. An old handle gives 0.
    unsafe { GetWindowThreadProcessId(window, Some(&mut process)) };
    (process != 0).then_some(Front {
        process,
        window: window.0 as isize,
    })
}

impl Front {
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
        let resources = Path::new(&path).parent()?.join("resources");
        Some(resources.join("app.asar").exists() || resources.join("app").is_dir())
    }
}
