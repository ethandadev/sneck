//! The update test. The install script replaces the app while it runs, and the new
//! build goes on from the saved state. A permission or key counts only if the build
//! before the update had it.

use crate::cards;
use crate::desk::Desk;
use crate::outcome::{Outcome, Verdict, Version};
use crate::plan::System;

/// `look` is what the new build finds.
pub fn run(desk: &Desk, look: impl FnOnce(&Desk) -> Outcome) -> Outcome {
    if desk.updated() {
        let from = desk.saved.first_build.as_deref().unwrap_or_default();
        return look(desk).with("from build", Version::new(from));
    }
    // The install script closes this app, so the only way on here is the button that
    // stops the test.
    desk.ask_button(cards::update(System::HERE));
    Outcome::new(Verdict::Skipped)
}

/// On Windows no permission can get lost.
#[cfg(windows)]
pub fn by_itself(desk: &Desk) -> Outcome {
    let yes = desk.ask_button(cards::updated_by_itself()) == crate::guide::Press::Yes;
    Outcome::passed_if(yes).with("closed and opened by itself", yes)
}

/// What macOS says if Sneck may not ask Finder. Apple calls these numbers
/// `errAEEventNotPermitted` and `errAEEventWouldRequireUserConsent`.
pub const NOT_PERMITTED: i32 = -1743;
pub const WOULD_ASK: i32 = -1744;

const NO_ANSWER: &str = "Finder did not answer";

/// Whether Sneck may ask Finder something, or `None` if that was not seen because
/// Finder is not running or too slow. `status` is what macOS says about it, and 0
/// means yes. Only then `answers` asks Finder, because macOS would ask the owner
/// otherwise.
pub fn automation(status: i32, answers: impl FnOnce() -> bool) -> Option<bool> {
    match status {
        NOT_PERMITTED | WOULD_ASK => Some(false),
        0 if answers() => Some(true),
        _ => None,
    }
}

/// What the first build got. Without accessibility the test does not come this far.
pub fn given(automation: Option<bool>, key: bool) -> Outcome {
    let word = match automation {
        Some(true) => "yes",
        Some(false) => "no",
        None => "unknown",
    };
    let outcome = Outcome::passed_if(automation != Some(false) && key)
        .with("accessibility", true)
        .with("automation", word)
        .with("test key", key);
    match automation {
        None => outcome.doubt(NO_ANSWER),
        Some(_) => outcome,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Parts {
    pub accessibility: bool,
    /// See [`automation`].
    pub automation: Option<bool>,
    pub key: bool,
}

/// `asked` says whether macOS asked the owner anything after the update.
pub fn judge(before: Parts, now: Parts, asked: bool) -> Outcome {
    let had_automation = before.automation == Some(true);
    let parts = [
        (
            "accessibility",
            before.accessibility,
            Some(now.accessibility),
        ),
        ("automation", had_automation, now.automation),
        ("test key", before.key, Some(now.key)),
    ];
    let lost = parts
        .iter()
        .any(|(_, before, now)| *before && *now == Some(false));
    let untested = parts.iter().any(|(_, before, _)| !before);
    let mut outcome = Outcome::new(if lost || asked {
        Verdict::Fail
    } else {
        Verdict::Pass
    });
    for (name, before, now) in parts {
        outcome = outcome.with(
            name,
            match (before, now) {
                (true, Some(true)) => "kept",
                (true, Some(false)) => "LOST",
                (true, None) => "unknown",
                (false, _) => "not tested",
            },
        );
    }
    outcome = outcome.with("macOS asked again", asked);
    if untested {
        outcome = outcome.doubt("the first build did not have every part");
    }
    if had_automation && now.automation.is_none() {
        outcome = outcome.doubt(NO_ANSWER);
    }
    outcome
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL: Parts = Parts {
        accessibility: true,
        automation: Some(true),
        key: true,
    };
    const ONLY_ACCESSIBILITY: Parts = Parts {
        accessibility: true,
        automation: Some(false),
        key: false,
    };

    #[test]
    fn only_macos_can_say_that_finder_is_refused() {
        // Finder is not asked, because that could show the question of macOS.
        let never = || panic!("Finder was asked");
        assert_eq!(automation(NOT_PERMITTED, never), Some(false));
        assert_eq!(automation(WOULD_ASK, never), Some(false));
        // Finder is not running (procNotFound), or an error that nobody expects.
        assert_eq!(automation(-600, never), None);
        assert_eq!(automation(-50, never), None);
        // It is allowed, but Finder is too slow.
        assert_eq!(automation(0, || false), None);
        assert_eq!(automation(0, || true), Some(true));
    }

    #[test]
    fn the_first_build_fails_only_without_a_permission_or_a_key() {
        for (automation, key, verdict) in [
            (Some(true), true, Verdict::Pass),
            (Some(true), false, Verdict::Fail),
            (Some(false), true, Verdict::Fail),
            (None, true, Verdict::NotProved),
            (None, false, Verdict::Fail),
        ] {
            let outcome = given(automation, key);
            assert_eq!(outcome.verdict, verdict, "{automation:?}, {key}");
        }
        let expected = [
            "accessibility yes",
            "automation unknown",
            "test key yes",
            "because Finder did not answer",
        ];
        assert_eq!(given(None, true).facts(), expected);
    }

    #[test]
    fn everything_kept_without_a_question_passes() {
        let outcome = judge(ALL, ALL, false);
        assert_eq!(outcome.verdict, Verdict::Pass);
        assert_eq!(judge(ALL, ALL, true).verdict, Verdict::Fail);
    }

    #[test]
    fn a_lost_part_fails() {
        let outcome = judge(ALL, ONLY_ACCESSIBILITY, false);
        assert_eq!(outcome.verdict, Verdict::Fail);
        let expected = [
            "accessibility kept",
            "automation LOST",
            "test key LOST",
            "macOS asked again no",
        ];
        assert_eq!(outcome.facts(), expected);
    }

    #[test]
    fn a_finder_that_does_not_answer_is_no_lost_permission() {
        let silent = Parts {
            automation: None,
            ..ALL
        };
        let outcome = judge(ALL, silent, false);
        assert_eq!(outcome.verdict, Verdict::NotProved);
        let expected = [
            "accessibility kept",
            "automation unknown",
            "test key kept",
            "macOS asked again no",
            "because Finder did not answer",
        ];
        assert_eq!(outcome.facts(), expected);
        // Something else went wrong as well.
        assert_eq!(judge(ALL, silent, true).verdict, Verdict::Fail);
        let without_key = Parts {
            key: false,
            ..silent
        };
        assert_eq!(judge(ALL, without_key, false).verdict, Verdict::Fail);
        // It did not answer before the update either.
        let outcome = judge(silent, silent, false);
        assert_eq!(outcome.verdict, Verdict::NotProved);
        assert_eq!(outcome.facts()[1], "automation not tested");
    }

    #[test]
    fn a_part_that_was_never_there_is_neither_kept_nor_lost() {
        // Finder was not allowed and no key was saved, before or now.
        let outcome = judge(ONLY_ACCESSIBILITY, ONLY_ACCESSIBILITY, false);
        assert_eq!(outcome.verdict, Verdict::NotProved);
        assert_eq!(outcome.facts()[1], "automation not tested");
        // The owner allowed Finder in System Settings before the update.
        let outcome = judge(ONLY_ACCESSIBILITY, ALL, false);
        assert_eq!(outcome.verdict, Verdict::NotProved);
    }
}
