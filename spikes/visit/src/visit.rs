//! Goes through the tests in order. The owner can skip each one, repeat it, or
//! choose another one from the list.

use crate::app::{GUIDE, window};
use crate::cards;
use crate::desk::Desk;
use crate::guide::{Answer, Press};
use crate::outcome::{Outcome, Verdict};
use crate::plan::{System, Test};
use crate::programs::Programs;
use crate::saved::Saved;

pub fn run(mut desk: Desk) {
    let guide = window(&desk.app, GUIDE, "guide")
        .inner_size(832.0, 512.0)
        .min_inner_size(400.0, 320.0)
        .center()
        .build();
    if guide.is_err() {
        eprintln!("the window could not be opened");
        desk.app.exit(1);
        return;
    }

    let mut cleaned = None;
    let mut test = first(&desk);
    desk.show_guide();

    loop {
        desk.set_current(test);
        let answer = match test {
            Some(test) => desk.ask(cards::intro(System::HERE, test, updated(&desk))),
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
                desk.saved
                    .outcomes
                    .entry(now)
                    .or_insert_with(|| Outcome::new(Verdict::Skipped));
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
        let outcome = run_test(desk, test);
        let good = matches!(
            outcome.verdict,
            Verdict::Pass | Verdict::Info | Verdict::Skipped
        );
        desk.saved.outcomes.insert(test, outcome.clone());
        save(desk);
        if good || desk.ask_button(cards::problem(test, &outcome)) != Press::Again {
            return next(&desk.saved, Some(test));
        }
    }
}

/// Where to go on when the app starts. The update replaces the app in the middle
/// of its own test.
fn first(desk: &Desk) -> Option<Test> {
    let waiting = updated(desk) && !desk.saved.outcomes.contains_key(&Test::Update);
    waiting
        .then_some(Test::Update)
        .or_else(|| next(&desk.saved, None))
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
        .find(|test| !saved.outcomes.contains_key(test))
        .copied()
}

/// Whether this is a newer build than the one that got the permissions.
fn updated(desk: &Desk) -> bool {
    let build = desk.build();
    let granted = desk.saved.granted.as_ref();
    granted.is_some_and(|granted| granted.build != build)
}

fn finish_card(desk: &Desk, cleaned: Option<bool>) -> crate::guide::Card {
    let open = System::HERE
        .tests()
        .iter()
        .filter(|test| !desk.saved.outcomes.contains_key(test))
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
        Test::Update => crate::mac_tests::update::run(desk, updated(desk)),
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
            Some(error) => outcome.with("recognition error", i64::from(error)),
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
            saved.outcomes.insert(*test, Outcome::new(Verdict::Pass));
            assert_eq!(next(&saved, Some(*test)), tests.get(place + 1).copied());
        }
        if let [first, .., last] = tests {
            saved.outcomes.remove(first);
            assert_eq!(next(&saved, Some(*last)), Some(*first));
        }
    }
}
