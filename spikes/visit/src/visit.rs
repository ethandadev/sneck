//! Goes through the tests in order. The owner can skip each one, repeat it, or
//! choose another one from the list.

use crate::app::{GUIDE, window};
use crate::cards;
use crate::desk::Desk;
use crate::guide::{Answer, Press};
#[cfg(windows)]
use crate::outcome::Value;
use crate::outcome::{Outcome, Verdict};
use crate::plan::{System, Test};
use crate::programs::Programs;
use crate::saved::Saved;

pub fn run(mut desk: Desk) {
    let guide = window(&desk.app, GUIDE, "guide")
        .inner_size(832.0, 512.0)
        .min_inner_size(400.0, 320.0)
        .zoom_hotkeys_enabled(true)
        .center()
        .build();
    if guide.is_err() {
        eprintln!("the window could not be opened");
        desk.app.exit(1);
        return;
    }

    let mut cleaned = None;
    let build = desk.build();
    desk.saved.first_build.get_or_insert(build);
    let updated = desk.updated();
    let mut test = first(&mut desk.saved, updated);
    desk.show_guide();

    loop {
        desk.set_current(test);
        let answer = match test {
            Some(test) => desk.ask(cards::intro(System::HERE, test, desk.updated())),
            None => desk.ask(finish_card(&desk, cleaned)),
        };
        match (answer, test) {
            (Answer::Test(chosen), _) if System::HERE.tests().contains(&chosen) => {
                test = Some(chosen);
            }
            (Answer::Button(Press::Start), Some(now)) => {
                cleaned = None;
                test = try_out(&mut desk, now);
            }
            (Answer::Button(Press::Skip), Some(now)) => {
                desk.saved.record(now, Outcome::new(Verdict::Skipped));
                save(&desk);
                test = next(&desk.saved, Some(now));
            }
            (Answer::Button(Press::CleanUp), None) => cleaned = Some(clean_up(&mut desk)),
            _ => {}
        }
    }
}

/// Runs a test, saves what it found and returns the next one.
fn try_out(desk: &mut Desk, test: Test) -> Option<Test> {
    loop {
        // If the app ends in the middle, the next start says so.
        desk.saved.running = Some(test);
        save(desk);
        let outcome = run_test(desk, test);
        desk.saved.running = None;
        let good = matches!(
            outcome.verdict,
            Verdict::Pass | Verdict::Info | Verdict::Skipped
        );
        desk.saved.record(test, outcome.clone());
        save(desk);
        if good || desk.ask_button(cards::problem(test, &outcome)) != Press::Again {
            return next(&desk.saved, Some(test));
        }
    }
}

/// Where to go on when the app starts. If it ended in the middle of a test, that is
/// a result too, except in the update test, where the install script ends it.
fn first(saved: &mut Saved, updated: bool) -> Option<Test> {
    match saved.running.take() {
        Some(Test::Update) if updated => Some(Test::Update),
        Some(test) if test != Test::Update => {
            saved.record(test, Outcome::stopped("the app ended during the test"));
            Some(test)
        }
        _ if updated && !saved.has_run(Test::Update) => Some(Test::Update),
        _ => next(saved, None),
    }
}

/// The first test after `last` that has not run, or else the first of all.
fn next(saved: &Saved, last: Option<Test>) -> Option<Test> {
    let tests = System::HERE.tests();
    let after = last
        .and_then(|last| tests.iter().position(|test| *test == last))
        .map_or(0, |place| place + 1);
    tests[after..]
        .iter()
        .chain(&tests[..after])
        .find(|test| !saved.has_run(**test))
        .copied()
}

fn finish_card(desk: &Desk, cleaned: Option<bool>) -> crate::guide::Card {
    let open = System::HERE
        .tests()
        .iter()
        .filter(|test| !desk.saved.has_run(**test))
        .count();
    cards::finish(System::HERE, &desk.result(), open, cleaned)
}

fn save(desk: &Desk) {
    if desk.save().is_err() {
        // The result can still be copied from the last page.
        eprintln!("the result could not be saved");
    }
}

/// Removes everything the visit left on the computer except the result file.
/// The results stay in memory, so the last page still shows them.
fn clean_up(desk: &mut Desk) -> bool {
    #[cfg(any(target_os = "macos", windows))]
    crate::native::reminder::remove();
    #[cfg(target_os = "macos")]
    let key_gone = crate::native::test_key::remove();
    #[cfg(not(target_os = "macos"))]
    let key_gone = true;
    desk.saved.granted = None;
    save(desk);
    desk.store.remove().is_ok() && key_gone
}

fn run_test(desk: &mut Desk, test: Test) -> Outcome {
    match test {
        Test::Programs => {
            desk.show(cards::working(test));
            programs(desk)
        }
        #[cfg(any(target_os = "macos", windows))]
        Test::Browser | Test::FullScreen | Test::Terminal | Test::Electron => {
            crate::native_tests::paste::run(desk, test)
        }
        #[cfg(any(target_os = "macos", windows))]
        Test::Overlay => crate::native_tests::overlay::run(desk),
        #[cfg(any(target_os = "macos", windows))]
        Test::Reminder => crate::native_tests::reminder::run(desk),
        #[cfg(target_os = "macos")]
        Test::Permissions => crate::mac_tests::update::give(desk),
        #[cfg(target_os = "macos")]
        Test::Update => crate::update::run(desk, crate::mac_tests::update::look),
        #[cfg(windows)]
        Test::Update => crate::update::run(desk, crate::update::by_itself),
        #[cfg(target_os = "macos")]
        Test::Lock => crate::mac_tests::lock::run(desk),
        #[allow(unreachable_patterns, reason = "macOS has every test")]
        _ => Outcome::stopped("not for this system"),
    }
}

/// The bundled programs, and what can be read without asking anybody.
pub fn programs(desk: &Desk) -> Outcome {
    let here = std::env::current_exe().ok();
    let programs = here.as_deref().and_then(Programs::beside);
    let (Some(programs), Ok(folder)) = (programs, desk.store.folder()) else {
        return Outcome::stopped("no folder to work in");
    };
    let outcome = programs.check(folder);
    #[cfg(target_os = "macos")]
    let outcome = {
        let found = crate::native::certificates::present();
        outcome
            .with("Developer ID", found.developer_id)
            .with("Apple Development", found.apple_development)
            .with("other certificate", found.other)
    };
    #[cfg(windows)]
    let outcome = {
        use crate::native::{recognition, system};
        let found = recognition::check();
        let outcome = outcome
            .with("Smart App Control", system::smart_app_control())
            .with("package identity", system::has_package_identity())
            .with("text recognition", found.read_correctly)
            .with("recognition languages", found.languages);
        match found.error {
            Some(error) => outcome.with("recognition error", Value::Error(error)),
            None => outcome,
        }
    };
    outcome
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_visit_goes_on_with_what_is_open() {
        let tests = System::HERE.tests();
        let mut saved = Saved::default();
        assert_eq!(next(&saved, None), tests.first().copied());
        for (place, test) in tests.iter().enumerate() {
            saved.record(*test, Outcome::new(Verdict::Pass));
            assert_eq!(next(&saved, Some(*test)), tests.get(place + 1).copied());
        }
        let Some((first, rest)) = tests.split_first() else {
            return;
        };
        let mut saved = Saved::default();
        for test in rest {
            saved.record(*test, Outcome::new(Verdict::Pass));
        }
        assert_eq!(next(&saved, tests.last().copied()), Some(*first));
    }

    #[test]
    fn a_test_in_which_the_app_ended_is_a_result_and_comes_first() {
        let mut saved = Saved::default();
        saved.running = Some(Test::Programs);
        assert_eq!(first(&mut saved, false), Some(Test::Programs));
        assert_eq!(saved.last(Test::Programs), Some((Verdict::NotRun, 1)));
        assert_eq!(saved.running, None);
    }

    #[test]
    fn after_the_update_the_visit_goes_on_with_it() {
        for running in [None, Some(Test::Update)] {
            let mut saved = Saved::default();
            saved.running = running;
            assert_eq!(first(&mut saved, true), Some(Test::Update));
            assert_eq!(saved.last(Test::Update), None);
        }
        // Build A was closed while it waited for the script. The test is still open.
        let mut saved = Saved::default();
        saved.running = Some(Test::Update);
        assert_eq!(
            first(&mut saved, false),
            System::HERE.tests().first().copied()
        );
        assert_eq!(saved.last(Test::Update), None);
    }
}
