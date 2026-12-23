//! What a machine without a person can test: GitHub's macOS and Windows machines
//! run this. It asks for no permission. It uses the clipboard and the pointer, and
//! where it may press keys, it also opens the browser and a terminal.

use std::time::{Duration, Instant};

use crate::app::{LAUNCHER, Signal};
use crate::desk::Desk;
use crate::keeper::{Keeper, Restored};
use crate::native::{clipboard, front, panel};
use crate::outcome::{Outcome, Value, Verdict};
use crate::plan::Test;
use crate::visit;

/// Prints a line for each check and returns the exit code.
pub fn run(desk: Desk) -> i32 {
    let mut failed = false;
    let mut report = |name: &str, outcome: Outcome, required: bool| {
        let facts = outcome.facts().join(", ");
        println!("{name}: {}. {facts}", outcome.verdict);
        failed |= required && outcome.verdict != Verdict::Pass;
    };
    report("programs", visit::programs(&desk), true);
    report("clipboard", keep_and_restore(), true);
    report("hotkey", hotkey(&desk), true);
    report("launcher", launcher(&desk), true);
    #[cfg(target_os = "macos")]
    report("lock", lock(), true);
    // Nobody has seen these on the machines of GitHub yet, so they only report.
    #[cfg(target_os = "macos")]
    let may_press = crate::native::permissions::accessibility();
    #[cfg(windows)]
    let may_press = true;
    if may_press {
        report("overlay", super::overlay::unattended(&desk), false);
        for test in [Test::Browser, Test::Terminal] {
            let outcome = super::paste::unattended(&desk, test);
            report(test.name(), outcome, false);
        }
    } else {
        println!("overlay, browser and terminal: not run. accessibility no");
    }
    if desk.store.remove().is_err() {
        println!("the folder of the check could not be removed");
        failed = true;
    }
    i32::from(failed)
}

/// Puts a text on the clipboard as if the owner had copied it, uses the clipboard
/// for a test text and looks whether the first one comes back.
fn keep_and_restore() -> Outcome {
    const BEFORE: &str = "copied before the test, \u{e4}\u{1f600}";
    let written = clipboard::write(BEFORE);
    let Some(keeper) = Keeper::start() else {
        return Outcome::passed_if(false).with("kept", false);
    };
    let test_text =
        clipboard::write_test("sneck").is_some() && clipboard::read().as_deref() == Some("sneck");
    let put_back =
        keeper.restore() == Restored::PutBack && clipboard::read().as_deref() == Some(BEFORE);

    let newer = Keeper::start().is_some_and(|keeper| {
        clipboard::write_test("sneck");
        clipboard::write("copied during the test");
        keeper.restore() == Restored::Newer
            && clipboard::read().as_deref() == Some("copied during the test")
    });
    Outcome::passed_if(written && test_text && put_back && newer)
        .with("test text", test_text)
        .with("put back", put_back)
        .with("newer copy kept", newer)
}

fn hotkey(desk: &Desk) -> Outcome {
    let app = desk.app.clone();
    let registered = desk.on_main(move || {
        let registered = super::hotkey::register(&app);
        super::hotkey::unregister();
        registered
    });
    match registered {
        Some(spare) => Outcome::passed_if(true).with("spare hotkey", spare),
        None => Outcome::passed_if(false).with("registered", false),
    }
}

/// Opens the launcher without a key press and looks whether it is drawn, and on
/// macOS whether the app in front stays the same.
fn launcher(desk: &Desk) -> Outcome {
    if !super::paste::prepare_launcher(desk) {
        return Outcome::passed_if(false).with("loaded", false);
    }
    desk.forget_signals();
    let app = desk.app.clone();
    let (before, started) = desk.on_main(move || {
        let before = front::front();
        let started = Instant::now();
        panel::show(LAUNCHER);
        let opened = super::hotkey::Opened { round: 1 };
        crate::app::tell(&app, LAUNCHER, "opened", opened);
        (before, started)
    });
    let drawn = desk.wait(Duration::from_secs(5), |signal| match signal {
        Signal::Drawn { round: 1, at } => Some(at - started),
        _ => None,
    });
    let (keyboard, after) = desk.on_main(|| (panel::has_keyboard(LAUNCHER), front::front()));
    desk.on_main(move || panel::hide(LAUNCHER, before));
    let outcome = Outcome::passed_if(drawn.is_some())
        .with("drawn", Value::Times(drawn.into_iter().collect()))
        .with("has keyboard", keyboard);
    if cfg!(target_os = "macos") {
        outcome.with("app in front stays", before == after)
    } else {
        outcome
    }
}

/// Looks the function up without calling it.
#[cfg(target_os = "macos")]
fn lock() -> Outcome {
    let there = crate::native::lock::has_function();
    Outcome::passed_if(there).with("function there", there)
}
