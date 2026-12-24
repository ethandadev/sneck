//! The launcher window and the click-through overlay on Windows.
//!
//! Tauri makes the windows. Showing and hiding goes past Tauri, because its own
//! functions set the window styles anew each time and drop the ones set here.

use std::collections::HashMap;
use std::sync::{Mutex, MutexGuard};

use tauri::WebviewWindow;
use windows::Win32::Foundation::{HWND, POINT, RECT};
use windows::Win32::Graphics::Dwm::{
    DWMWA_TRANSITIONS_FORCEDISABLED, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND,
    DWMWINDOWATTRIBUTE, DwmSetWindowAttribute,
};
use windows::Win32::Graphics::Gdi::{
    GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromPoint,
};
use windows::Win32::UI::WindowsAndMessaging::{
    GWL_EXSTYLE, GetCursorPos, GetForegroundWindow, GetWindowLongPtrW, GetWindowRect, HWND_TOPMOST,
    SET_WINDOW_POS_FLAGS, SW_HIDE, SWP_FRAMECHANGED, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE,
    SWP_SHOWWINDOW, SetForegroundWindow, SetWindowLongPtrW, SetWindowPos, ShowWindow,
    WS_EX_APPWINDOW, WS_EX_TOOLWINDOW,
};

use super::front::Front;

/// The windows by their Tauri label.
static WINDOWS: Mutex<Option<HashMap<String, isize>>> = Mutex::new(None);

fn windows() -> MutexGuard<'static, Option<HashMap<String, isize>>> {
    WINDOWS.lock().unwrap_or_else(|broken| broken.into_inner())
}

fn find(label: &str) -> Option<HWND> {
    let handle = *windows().as_ref()?.get(label)?;
    Some(HWND(handle as *mut _))
}

fn attribute(window: HWND, attribute: DWMWINDOWATTRIBUTE, value: i32) {
    // SAFETY: both attributes used here take four bytes. They only change how the
    // window looks, so a failure does not matter.
    let _ = unsafe { DwmSetWindowAttribute(window, attribute, (&raw const value).cast(), 4) };
}

fn make(window: &WebviewWindow) -> tauri::Result<HWND> {
    let handle = window.hwnd()?;
    // A tool window has no button in the taskbar and is not in Alt+Tab.
    // SAFETY: the window is ours and exists.
    unsafe {
        let style = GetWindowLongPtrW(handle, GWL_EXSTYLE);
        let style = (style & !(WS_EX_APPWINDOW.0 as isize)) | WS_EX_TOOLWINDOW.0 as isize;
        SetWindowLongPtrW(handle, GWL_EXSTYLE, style);
    }
    place(
        handle,
        RECT::default(),
        SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_FRAMECHANGED,
    );
    attribute(handle, DWMWA_TRANSITIONS_FORCEDISABLED, 1);
    windows()
        .get_or_insert_default()
        .insert(window.label().to_owned(), handle.0 as isize);
    Ok(handle)
}

fn place(window: HWND, place: RECT, flags: SET_WINDOW_POS_FLAGS) {
    let (width, height) = (place.right - place.left, place.bottom - place.top);
    // SAFETY: the window is ours. If it cannot be placed, the test shows it.
    let _ = unsafe {
        SetWindowPos(
            window,
            Some(HWND_TOPMOST),
            place.left,
            place.top,
            width,
            height,
            flags,
        )
    };
}

pub fn make_launcher(window: &WebviewWindow) -> tauri::Result<()> {
    let handle = make(window)?;
    attribute(handle, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND.0);
    Ok(())
}

pub fn make_overlay(window: &WebviewWindow) -> tauri::Result<()> {
    window.set_ignore_cursor_events(true)?;
    make(window).map(drop)
}

/// Shows the launcher in the upper part of the screen with the pointer, and gives
/// it the keyboard. Windows allows that right after the hotkey was pressed.
pub fn show(label: &str) {
    let Some(window) = find(label) else {
        return;
    };
    let mut pointer = POINT::default();
    let mut size = RECT::default();
    let mut screen = MONITORINFO {
        cbSize: size_of::<MONITORINFO>() as u32,
        ..MONITORINFO::default()
    };
    // SAFETY: all structures are valid, and `cbSize` holds the right size.
    unsafe {
        let _ = GetCursorPos(&mut pointer);
        let monitor = MonitorFromPoint(pointer, MONITOR_DEFAULTTONEAREST);
        let _ = GetMonitorInfoW(monitor, &mut screen);
        let _ = GetWindowRect(window, &mut size);
    }
    let area = screen.rcWork;
    let (width, height) = (size.right - size.left, size.bottom - size.top);
    let left = area.left + (area.right - area.left - width) / 2;
    let top = area.top + (area.bottom - area.top - height) * 3 / 10;
    let there = RECT {
        left,
        top,
        ..RECT::default()
    };
    place(window, there, SWP_NOSIZE | SWP_SHOWWINDOW);
    // SAFETY: the window is ours. `has_keyboard` checks whether it worked.
    let _ = unsafe { SetForegroundWindow(window) };
}

/// Brings a window of ours to the front if Windows allows it. Tauri's `set_focus`
/// must not do this over the window of another program: if Windows refuses, it
/// presses and releases Alt to get its way, and the other program receives that.
pub fn to_front(window: &WebviewWindow) {
    if let Ok(handle) = window.hwnd() {
        // SAFETY: the window is ours. If Windows refuses, its button in the taskbar
        // blinks and the owner finds it there.
        let _ = unsafe { SetForegroundWindow(handle) };
    }
}

/// Hides the launcher and gives the keyboard back. Only the program in front may
/// do that, so it happens before hiding.
pub fn hide(label: &str, back_to: Option<Front>) {
    if let Some(window) = find(label) {
        // SAFETY: any window handle is allowed, and the launcher is ours.
        unsafe {
            if let Some(front) = back_to {
                let _ = SetForegroundWindow(front.handle());
            }
            let _ = ShowWindow(window, SW_HIDE);
        }
    }
}

pub fn has_keyboard(label: &str) -> bool {
    // SAFETY: it takes nothing.
    find(label).is_some_and(|window| window == unsafe { GetForegroundWindow() })
}

/// Covers a screen. The numbers are pixels.
pub fn cover(label: &str, (x, y): (f64, f64), (width, height): (f64, f64)) {
    if let Some(window) = find(label) {
        let screen = RECT {
            left: x as i32,
            top: y as i32,
            right: (x + width) as i32,
            bottom: (y + height) as i32,
        };
        // Moving to a screen with another scale makes Windows resize the window,
        // so it is placed again.
        place(window, screen, SWP_NOACTIVATE | SWP_SHOWWINDOW);
        place(window, screen, SWP_NOACTIVATE);
    }
}

/// Takes the window away for good. The Tauri window can be closed afterwards.
pub fn remove(label: &str) {
    hide(label, None);
    if let Some(windows) = windows().as_mut() {
        windows.remove(label);
    }
}
