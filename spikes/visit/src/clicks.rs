//! What the clicks through a see-through window say about it. The windows and the
//! clicks themselves are in `native_tests/overlay.rs`.

use crate::outcome::{Outcome, Value};

/// What was counted on all screens together.
#[derive(Clone, Copy, Debug, Default)]
pub struct Counted {
    pub screens: u32,
    pub clicks: u32,
    /// They landed in the window below, where they were aimed.
    pub arrived: u32,
    /// They landed in another window of ours.
    pub caught: u32,
    /// Not sent, because another program was at that place.
    pub left_out: u32,
    /// Screens where the see-through window did not say its size and whether it moves.
    pub silent: u32,
    /// Screens where it has the size of the screen.
    pub covered: u32,
    /// Whether the owner wants less motion.
    pub reduced: bool,
    /// Screens where something moves only if the owner has nothing against it.
    pub motion_follows: u32,
}

impl Counted {
    /// `seen` is what the owner says about the circles.
    pub fn outcome(&self, seen: bool) -> Outcome {
        // A window that did not answer says nothing about its screen.
        let answered = self.screens - self.silent;
        let good = seen
            && self.screens > 0
            && self.arrived + self.left_out == self.clicks
            && self.covered == answered
            && self.motion_follows == answered;
        let mut outcome = Outcome::passed_if(good)
            .with("clicks through", Value::Of(self.arrived, self.clicks))
            .with("clicks caught", self.caught)
            .with("clicks left out", self.left_out)
            .with("screens covered", Value::Of(self.covered, answered))
            .with("windows without an answer", self.silent)
            .with("reduced motion", self.reduced)
            .with(
                "motion follows it",
                Value::Of(self.motion_follows, answered),
            );
        if self.left_out > 0 {
            outcome = outcome.doubt("not every click could be sent");
        }
        if self.silent > 0 {
            outcome = outcome.doubt("not every window said what it shows");
        }
        outcome
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::outcome::Verdict::{self, Fail, NotProved, Pass};

    /// Two screens on which everything went well.
    const GOOD: Counted = Counted {
        screens: 2,
        clicks: 10,
        arrived: 10,
        caught: 0,
        left_out: 0,
        silent: 0,
        covered: 2,
        reduced: false,
        motion_follows: 2,
    };

    fn verdict(change: impl FnOnce(&mut Counted)) -> Verdict {
        let mut counted = GOOD;
        change(&mut counted);
        counted.outcome(true).verdict
    }

    #[test]
    fn everything_has_to_be_seen_on_every_screen() {
        assert_eq!(verdict(|_| {}), Pass);
        assert_eq!(GOOD.outcome(false).verdict, Fail);
        assert_eq!(verdict(|counted| counted.arrived = 9), Fail);
        assert_eq!(verdict(|counted| counted.covered = 1), Fail);
        assert_eq!(verdict(|counted| counted.motion_follows = 1), Fail);
        assert_eq!(Counted::default().outcome(true).verdict, Fail);
    }

    #[test]
    fn what_was_not_seen_is_neither_good_nor_bad() {
        let left_out = |counted: &mut Counted| {
            counted.arrived = 9;
            counted.left_out = 1;
        };
        let silent = |counted: &mut Counted| {
            counted.silent = 1;
            counted.covered = 1;
            counted.motion_follows = 1;
        };
        assert_eq!(verdict(left_out), NotProved);
        assert_eq!(verdict(silent), NotProved);
        // Something else went wrong as well.
        for bad in [left_out, silent] {
            let mut counted = GOOD;
            bad(&mut counted);
            counted.arrived -= 1;
            assert_eq!(counted.outcome(true).verdict, Fail);
        }
    }

    #[test]
    fn a_window_without_an_answer_is_not_counted_as_a_fault() {
        for (screens, covered, motion) in [
            (2, "screens covered 1 of 1", "motion follows it 1 of 1"),
            (1, "screens covered 0 of 0", "motion follows it 0 of 0"),
        ] {
            let counted = Counted {
                screens,
                silent: 1,
                covered: screens - 1,
                motion_follows: screens - 1,
                ..GOOD
            };
            let facts = counted.outcome(true).facts().join(", ");
            assert!(facts.contains(covered), "{facts}");
            assert!(facts.contains(motion), "{facts}");
            assert!(facts.contains("windows without an answer 1"), "{facts}");
        }
        // The other window did answer, and it has the wrong size.
        let one_silent_one_bad = Counted {
            silent: 1,
            covered: 0,
            motion_follows: 1,
            ..GOOD
        };
        let outcome = one_silent_one_bad.outcome(true);
        assert_eq!(outcome.verdict, Fail);
        assert!(
            outcome
                .facts()
                .contains(&"screens covered 0 of 1".to_owned())
        );
    }
}
