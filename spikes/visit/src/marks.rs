//! The test text that is pasted, and how it is counted afterwards.
//!
//! Each mark is one of a kind, so a missing, repeated or misplaced paste shows
//! in the text that the target holds. Nothing here ends a line: a stray mark in
//! a chat window must not send anything.

/// The word that is typed into the launcher. If it shows up in the target, keys
/// went to the wrong window.
pub const WORD: &str = "latch";

/// What a terminal receives when it hands Control+V to the program inside it
/// instead of pasting.
const PASSED_ON: char = '\u{16}';

pub struct Marks {
    run: String,
}

/// What a target held after a run.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Count {
    /// Marks that are there exactly once.
    pub once: u32,
    /// Marks that are there more than once.
    pub repeated: u32,
    /// Marks that were sent and are not there.
    pub missing: u32,
    /// Whether the marks are in the order they were sent.
    pub in_order: bool,
    /// Characters that are neither a mark nor a space between marks.
    pub stray: u32,
    /// How often the keys for pasting arrived as a key instead of a paste.
    pub passed_on: u32,
}

impl Marks {
    /// `random` makes marks of this run different from those of any other.
    pub fn new(random: [u8; 4]) -> Self {
        // No letters that look alike or form words.
        const LETTERS: &[u8] = b"bcdfghjkmnpqrstvwxz";
        let run = random
            .iter()
            .map(|byte| char::from(LETTERS[usize::from(*byte) % LETTERS.len()]))
            .collect();
        Self { run }
    }

    pub fn mark(&self, number: u32) -> String {
        format!("sneck-{}-{number:03}", self.run)
    }

    /// Marks are pasted with a space after them, to keep them apart.
    pub fn pasted(&self, number: u32) -> String {
        format!("{} ", self.mark(number))
    }

    pub fn arrived(&self, text: &str, number: u32) -> bool {
        text.contains(&self.mark(number))
    }

    /// Whether a text holds nothing but marks of this run, and at least one.
    pub fn only_ours(&self, text: &str) -> bool {
        let rest = text.replace(&format!("sneck-{}-", self.run), "");
        rest.len() < text.len()
            && rest
                .chars()
                .all(|character| character.is_ascii_digit() || character.is_whitespace())
    }

    /// Compares what a target holds with the numbers that were sent to it.
    pub fn count(&self, text: &str, sent: &[u32]) -> Count {
        let mut rest = text.to_owned();
        let mut count = Count::default();
        let mut places = Vec::new();
        for number in sent {
            let mark = self.mark(*number);
            match text.matches(&mark).count() {
                0 => count.missing += 1,
                1 => count.once += 1,
                _ => count.repeated += 1,
            }
            places.extend(text.find(&mark));
            rest = rest.replace(&mark, "");
        }
        count.in_order = places.is_sorted();
        for character in rest.chars() {
            if character == PASSED_ON {
                count.passed_on += 1;
            } else if !character.is_whitespace() {
                count.stray += 1;
            }
        }
        count
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn marks() -> Marks {
        Marks::new([1, 2, 3, 4])
    }

    fn text(marks: &Marks, numbers: &[u32]) -> String {
        numbers.iter().map(|number| marks.pasted(*number)).collect()
    }

    #[test]
    fn a_complete_run_counts_every_mark_once() {
        let marks = marks();
        let count = marks.count(&text(&marks, &[1, 2, 3]), &[1, 2, 3]);
        let expected = Count {
            once: 3,
            in_order: true,
            ..Count::default()
        };
        assert_eq!(count, expected);
    }

    #[test]
    fn missing_repeated_and_misplaced_marks_are_told_apart() {
        let marks = marks();
        let count = marks.count(&text(&marks, &[3, 1, 1]), &[1, 2, 3]);
        assert_eq!((count.once, count.repeated, count.missing), (1, 1, 1));
        assert!(!count.in_order);
    }

    #[test]
    fn typed_letters_and_passed_on_keys_are_counted() {
        let marks = marks();
        let held = format!("{}lat\u{16}\u{16}", marks.pasted(1));
        let count = marks.count(&held, &[1]);
        assert_eq!((count.stray, count.passed_on), (3, 2));
    }

    #[test]
    fn a_mark_that_was_never_sent_is_stray() {
        let marks = marks();
        assert!(marks.count(&marks.pasted(9), &[]).stray > 0);
    }

    #[test]
    fn only_a_text_of_our_own_marks_may_be_deleted() {
        let marks = marks();
        assert!(marks.only_ours(&text(&marks, &[1, 2])));
        for other in ["", " ", "12", "hello", "sneck-bcdf-001 "] {
            let expected = other.contains(&marks.run);
            assert_eq!(marks.only_ours(other), expected, "{other:?}");
        }
        assert!(!marks.only_ours(&format!("{}hello", marks.pasted(1))));
    }

    #[test]
    fn runs_do_not_share_marks_and_no_mark_ends_a_line() {
        let other = Marks::new([5, 6, 7, 8]);
        assert_ne!(marks().mark(1), other.mark(1));
        assert!(!marks().pasted(1).contains(['\n', '\r', '\t']));
    }
}
