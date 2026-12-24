//! What a machine without a person can test: GitHub's macOS and Windows machines
//! run this. It asks for no permission. It uses the clipboard and the pointer, and
//! where it may press keys, it also opens the browser and a terminal.

use std::time::{Duration, Instant};

use crate::app::{LAUNCHER, Signal};
use crate::borrowed::{Borrowed, GivenBack, Question};
use crate::desk::Desk;
use crate::keeper::Keeper;
use crate::native::clipboard::{self, Board};
use crate::native::{front, panel};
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
    #[cfg(windows)]
    report("notifications", notifications(), false);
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
    const NEWER: &str = "copied during the test";
    let holds = |text: &str| clipboard::read().as_deref() == Some(text);
    let nobody = &mut |_: Question| false;

    let written = clipboard::write(BEFORE);
    let mut test_text = false;
    let put_back = Borrowed::new(Board, Keeper::start).is_ok_and(|mut borrowed| {
        // The second text goes only over a clipboard that still is as the first left it.
        test_text = ["one", "two"]
            .iter()
            .all(|text| borrowed.write(text).is_ok() && holds(text));
        matches!(borrowed.give_back(nobody), GivenBack::PutBack { .. }) && holds(BEFORE)
    });
    // The app ends right after another app has copied something for a test.
    let after_the_end = Keeper::start().is_ok_and(|mut keeper| {
        let copied = keeper.changing() && clipboard::write("copied for the test");
        drop(keeper);
        copied && holds(BEFORE)
    });
    let newer = Borrowed::new(Board, Keeper::start).is_ok_and(|mut borrowed| {
        borrowed.write("sneck").is_ok()
            && clipboard::write(NEWER)
            && borrowed.give_back(nobody) == GivenBack::Newer
            && holds(NEWER)
    });
    Outcome::passed_if(written && test_text && put_back && after_the_end && newer)
        .with("test text", test_text)
        .with("put back", put_back)
        .with("put back after the app ended", after_the_end)
        .with("newer copy kept", newer)
}

/// What Windows says about notifications before and after the first one.
#[cfg(windows)]
fn notifications() -> Outcome {
    super::reminder::prepare().unwrap_or_else(|stopped| stopped)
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
