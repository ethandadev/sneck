//! The web view: what it needs to be clear, and how it is told what to show.

use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::mpsc;
use std::thread::sleep;
use std::time::{Duration, Instant};

use objc2::rc::Retained;
use objc2::runtime::NSObjectProtocol;
use objc2::{MainThreadMarker, msg_send, sel};
use objc2_web_kit::WKWebViewConfiguration;
use tauri::WebviewWindow;

use super::Problem;

pub struct Setup {
    pub configuration: Retained<WKWebViewConfiguration>,
    /// wry sets a private key for a clear page without asking whether it is
    /// there, and the program would end if it were not.
    pub can_be_clear: bool,
    /// WebKit has the switch for the glass of the system inside a page.
    pub knows_materials: bool,
}

pub fn setup(mtm: MainThreadMarker) -> Setup {
    // SAFETY: A new configuration, used on the main thread only.
    let configuration = unsafe { WKWebViewConfiguration::new(mtm) };
    let can_be_clear = configuration.respondsToSelector(sel!(_setDrawsBackground:));
    // SAFETY: As above.
    let preferences = unsafe { configuration.preferences() };
    let knows_materials = preferences.respondsToSelector(sel!(_setUseSystemAppearance:));
    if knows_materials {
        // SAFETY: The method is there and takes one BOOL.
        let () = unsafe { msg_send![&*preferences, _setUseSystemAppearance: true] };
    }
    Setup {
        configuration,
        can_be_clear,
        knows_materials,
    }
}

static ORDER: AtomicU32 = AtomicU32::new(1);

/// Runs a script that ends with `finish(order)` and waits until it is drawn.
pub fn order(window: &WebviewWindow, script: impl FnOnce(u32) -> String) -> Result<(), Problem> {
    let order = ORDER.fetch_add(1, Ordering::Relaxed);
    window.eval(script(order))?;
    wait_for(window, &format!("globalThis.done === {order}"))
}

pub fn wait_for(window: &WebviewWindow, condition: &str) -> Result<(), Problem> {
    let start = Instant::now();
    while start.elapsed() < Duration::from_secs(40) {
        // Until the page has loaded, wry keeps a script but drops whoever waits
        // for its answer.
        if ask(window, condition).is_ok_and(|answer| answer == "true") {
            return Ok(());
        }
        sleep(Duration::from_millis(15));
    }
    Err(format!("{} never got to: {condition}", window.label()).into())
}

/// The value of an expression, as JSON.
pub fn ask(window: &WebviewWindow, script: &str) -> Result<String, Problem> {
    let (sender, answer) = mpsc::channel();
    window.eval_with_callback(script, move |value| {
        let _ = sender.send(value);
    })?;
    Ok(answer.recv_timeout(Duration::from_secs(20))?)
}
