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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Parts {
    pub accessibility: bool,
    /// Whether Finder answered.
    pub automation: bool,
    pub key: bool,
}

/// `asked` says whether macOS asked the owner anything after the update.
pub fn judge(before: Parts, now: Parts, asked: bool) -> Outcome {
    let parts = [
        ("accessibility", before.accessibility, now.accessibility),
        ("automation", before.automation, now.automation),
        ("test key", before.key, now.key),
    ];
    let lost = parts.iter().any(|(_, before, now)| *before && !now);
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
                (true, true) => "kept",
                (true, false) => "LOST",
                (false, _) => "not tested",
            },
        );
    }
    let outcome = outcome.with("macOS asked again", asked);
    if untested {
        outcome.doubt("the first build did not have every part")
    } else {
        outcome
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL: Parts = Parts {
        accessibility: true,
        automation: true,
        key: true,
    };
    const ONLY_ACCESSIBILITY: Parts = Parts {
        accessibility: true,
        automation: false,
        key: false,
    };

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
