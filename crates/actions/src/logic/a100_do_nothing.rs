//! Action 100: Do nothing.

use thiserror::Error;

use super::a091_make_text_sarcastic::{Chance, Shown, that_fit, with_commas};

/// Before it runs.
pub const HINT: &str = "There is nothing to set up.";
/// The whole result.
pub const RESULT: &str = "Nothing was done. It worked.";

const LINES: [&str; 16] = [
    "To undo this, do nothing.",
    "No further action is required. None was required before.",
    "The report is longer than the work.",
    "Files changed: 0. Settings changed: 0. Remarks: 1.",
    "If something happened, it was not this.",
    "No parts were left over.",
    "Nothing went over budget.",
    "The schedule was empty and has been kept.",
    "All zero steps were completed in order.",
    "The clipboard was not involved and has not asked.",
    "The work cannot be seen from the road.",
    "Further nothing is available on request.",
    "It was checked before and after. The two reports are the same page.",
    "The site was left as it was found, including the gate.",
    "The nothing has been leveled and left to set.",
    "Same time tomorrow, if nothing changes.",
];
const AGAIN: [&str; 3] = [
    "Slightly neater than last time.",
    "The previous nothing was still good.",
    "That makes {n} times nothing, which is nothing.",
];
const RARE: [&str; 4] = [
    "The night shift also did nothing. The records match.",
    "A small amount of something was found nearby and left alone.",
    "An inspector came by, found nothing and approved it.",
    "It very nearly did not go ahead, which would have been identical.",
];

/// Should never appear.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum NothingError {
    #[error(
        "Something happened, which this action does not allow. Restart Sneck, then try doing nothing again."
    )]
    SomethingHappened,
}

/// Does nothing and says so. It takes nothing, because it reads nothing.
pub const fn do_nothing() -> &'static str {
    RESULT
}

/// What the launcher keeps to choose the smaller line under the result. Only in
/// memory.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Runs {
    in_a_row: usize,
    shown: Shown,
}

impl Runs {
    /// The smaller line. `straight_away` says that nothing else was run since the
    /// last time.
    pub fn second_line(&mut self, straight_away: bool, chance: &mut Chance<'_>) -> Option<String> {
        let before = if straight_away { self.in_a_row } else { 0 };
        self.in_a_row = before.saturating_add(1);
        let again = AGAIN.map(|line| (self.in_a_row > 1, line));
        let line = self.shown.next(&that_fit(&again), &RARE, &LINES, chance);
        line.map(|line| line.replace("{n}", &with_commas(self.in_a_row)))
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::super::a091_make_text_sarcastic::testing::*;
    use super::*;

    #[test]
    fn nothing_was_done() {
        assert_eq!(do_nothing(), "Nothing was done. It worked.");
        // The same without any state, chance or input, however often it runs.
        const AT_COMPILE_TIME: &str = do_nothing();
        assert_eq!(do_nothing(), AT_COMPILE_TIME);
    }

    #[test]
    fn the_second_line_changes() {
        let mut runs = Runs::default();
        let mut chance = seeded(100);
        assert_all_come_once(LINES.len(), || {
            runs.second_line(false, &mut chance).unwrap()
        });
        let mut latest = String::new();
        let mut seen = HashSet::new();
        for _ in 0..2_000 {
            let line = runs.second_line(false, &mut chance).unwrap();
            assert_ne!(line, latest);
            seen.insert(line.clone());
            latest = line;
        }
        assert_eq!(seen.len(), LINES.len() + RARE.len());
        assert!(AGAIN.iter().all(|line| !seen.contains(*line)));
    }

    #[test]
    fn it_counts_runs_in_a_row() {
        let mut runs = Runs::default();
        let mut last = |_| None;
        let mut lines = Vec::new();
        for straight_away in [true, true, true, true, true, false, true] {
            lines.push(runs.second_line(straight_away, &mut last).unwrap());
        }
        assert_eq!(
            lines[..5],
            [
                LINES[0],
                AGAIN[0],
                AGAIN[1],
                "That makes 4 times nothing, which is nothing.",
                LINES[1]
            ]
        );
        assert_eq!(runs.in_a_row, 2);
        runs.in_a_row = usize::MAX;
        assert!(runs.second_line(true, &mut last).is_some());
    }

    #[test]
    fn everything_is_well_written() {
        assert_well_written(&[HINT, RESULT, &NothingError::SomethingHappened.to_string()]);
        for list in [&LINES[..], &AGAIN, &RARE] {
            assert_well_written(list);
        }
    }
}
