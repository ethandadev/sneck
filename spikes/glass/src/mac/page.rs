//! How the two pages are told what to show.

use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::mpsc;
use std::thread::sleep;
use std::time::{Duration, Instant};

use serde_json::json;
use sneck_contracts::capability::Look;
use tauri::WebviewWindow;

use super::Problem;

static ORDER: AtomicU32 = AtomicU32::new(1);

fn next() -> u32 {
    ORDER.fetch_add(1, Ordering::Relaxed)
}

/// Runs a script that ends with `finish(order)` and waits until it is drawn.
pub fn order(window: &WebviewWindow, script: impl FnOnce(u32) -> String) -> Result<(), Problem> {
    let order = next();
    window.eval(script(order))?;
    wait_until_drawn(window, order)
}

/// Tells the launcher its look without waiting, as the product does. The number
/// that comes back is for `wait_until_drawn`.
pub fn tell(launcher: &WebviewWindow, look: Look, words: bool) -> u32 {
    let order = next();
    let wish = json!({ "order": order, "look": look, "words": words });
    if let Err(problem) = launcher.eval(format!("glass.show({wish})")) {
        eprintln!("the page was not told: {problem}");
    }
    order
}

pub fn wait_until_drawn(window: &WebviewWindow, order: u32) -> Result<(), Problem> {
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
