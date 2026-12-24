//! The hotkey, registered only while a paste test needs it.

use std::cell::RefCell;
use std::sync::atomic::Ordering;
use std::time::Instant;

use global_hotkey::hotkey::{Code, HotKey, Modifiers};
use global_hotkey::{GlobalHotKeyEvent, GlobalHotKeyManager, HotKeyState};
use serde::Serialize;
use tauri::{AppHandle, Manager};

use crate::app::{self, LAUNCHER, Shared, Signal};
use crate::native::{front, panel};

/// What the launcher shows when it opens.
#[derive(Clone, Serialize)]
pub struct Opened {
    pub round: u32,
}

thread_local! {
    /// Lives on the main thread, because both systems report the hotkey there.
    static REGISTERED: RefCell<Option<(GlobalHotKeyManager, HotKey)>> = const { RefCell::new(None) };
}

fn keys(spare: bool) -> HotKey {
    let modifiers = if spare {
        Modifiers::CONTROL | Modifiers::ALT
    } else {
        Modifiers::ALT
    };
    HotKey::new(Some(modifiers), Code::Space)
}

/// Takes the usual hotkey, or the spare one if another program has it. Returns
/// whether it is the spare one, or None if both are taken. Call it on the main
/// thread.
///
/// Windows gives a hotkey to one program only. macOS says that it is taken only if
/// the other program asked for it alone, which most do not. Then both open at the
/// same press, and only the owner can see that (Carbon, `CarbonEvents.h`,
/// `RegisterEventHotKey`).
pub fn register(app: &AppHandle) -> Option<bool> {
    let handle = app.clone();
    GlobalHotKeyEvent::set_event_handler(Some(move |event: GlobalHotKeyEvent| {
        if event.state() == HotKeyState::Pressed {
            pressed(&handle);
        }
    }));
    let manager = GlobalHotKeyManager::new().ok()?;
    let spare = [false, true]
        .into_iter()
        .find(|spare| manager.register(keys(*spare)).is_ok())?;
    REGISTERED.set(Some((manager, keys(spare))));
    Some(spare)
}

/// Gives the hotkey back. Call it on the main thread.
pub fn unregister() {
    if let Some((manager, keys)) = REGISTERED.take() {
        // Dropping the manager would do the same on Windows but not on macOS.
        let _ = manager.unregister(keys);
    }
}

/// Runs on the main thread, right when the system reports the keys.
fn pressed(app: &AppHandle) {
    let at = Instant::now();
    let shared = app.state::<Shared>();
    if !shared.armed.load(Ordering::SeqCst) {
        return;
    }
    // Who is in front has to be known before the launcher is.
    let front = front::front().filter(|front| front.process != std::process::id());
    if front.is_some() && !panel::has_keyboard(LAUNCHER) {
        panel::show(LAUNCHER);
        let round = shared.round.load(Ordering::SeqCst);
        app::tell(app, LAUNCHER, "opened", Opened { round });
    }
    shared.signal(Signal::Hotkey { at, front });
}
