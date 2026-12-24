//! Action 5: Remove duplicate lines.

use std::borrow::Cow;
use std::collections::HashSet;

use unicode_normalization::{UnicodeNormalization, is_nfc};

use super::a003_clean_up_spacing::{clean_line, is_blank, lines};

/// The longest text that is searched, in UTF-8 bytes.
pub const MAX_BYTES: usize = 16 * 1024 * 1024;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UniqueLines {
    /// The same as the input if nothing was removed. If the input ends without a
    /// line break, so does this, with one exception. If a blank line ends up
    /// last, the line break before it stays, because only that shows the line.
    pub text: String,
    /// How many lines were taken out, not how many values were repeated.
    pub removed: usize,
    /// Whether some of the lines that are left would be the same after action 3
    /// cleans up their spacing. The interface then suggests that action.
    pub differ_only_in_spacing: bool,
}

impl UniqueLines {
    pub fn summary(&self) -> String {
        match self.removed {
            0 => "No duplicate lines found".to_owned(),
            1 => "1 line removed".to_owned(),
            count => format!("{count} lines removed"),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum DuplicateLinesError {
    #[error("This text is larger than 16 MB. Use a part of it.")]
    TooLong,
    #[error("The search for duplicate lines was stopped. Start again to see the result.")]
    Stopped,
}

/// Keeps the first of every line that occurs more than once, wherever the
/// others are. Capitals and spaces have to match. Blank lines all stay.
///
/// `stop` is asked before every line.
pub fn remove_duplicate_lines(
    text: &str,
    stop: &dyn Fn() -> bool,
) -> Result<UniqueLines, DuplicateLinesError> {
    if text.len() > MAX_BYTES {
        return Err(DuplicateLinesError::TooLong);
    }
    let mut seen = HashSet::new();
    let mut seen_clean = HashSet::new();
    let mut kept = String::with_capacity(text.len());
    let mut last_ending = "";
    let mut ends_with_break = false;
    let mut removed = 0;
    let mut differ_only_in_spacing = false;
    for line in lines(text) {
        if stop() {
            return Err(DuplicateLinesError::Stopped);
        }
        ends_with_break = !line.ending.is_empty();
        if !is_blank(line.content) {
            if !seen.insert(composed(Cow::Borrowed(line.content))) {
                removed += 1;
                continue;
            }
            differ_only_in_spacing |= !seen_clean.insert(composed(clean_line(line.content)));
        }
        kept.push_str(line.content);
        kept.push_str(line.ending);
        last_ending = line.ending;
    }
    if !ends_with_break {
        kept.truncate(kept.len() - last_ending.len());
    }
    Ok(UniqueLines {
        text: kept,
        removed,
        differ_only_in_spacing,
    })
}

/// The same letters in one fixed form, because é can be one code point or two.
fn composed(content: Cow<'_, str>) -> Cow<'_, str> {
    if is_nfc(&content) {
        content
    } else {
        Cow::Owned(content.nfc().collect())
    }
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;

    use proptest::prelude::*;

    use super::*;

    fn unique(text: &str) -> UniqueLines {
        remove_duplicate_lines(text, &|| false).unwrap()
    }

    fn run(text: &str) -> (String, String) {
        let result = unique(text);
        let summary = result.summary();
        (result.text, summary)
    }

    fn expect(text: &str, summary: &str) -> (String, String) {
        (text.to_owned(), summary.to_owned())
    }

    #[test]
    fn keeps_the_first_of_each() {
        assert_eq!(
            run("b\na\nb\r\nA\n\na\n\n"),
            expect("b\na\nA\n\n\n", "2 lines removed")
        );
        assert_eq!(run("a\nb\na"), expect("a\nb", "1 line removed"));
    }

    #[test]
    fn ignores_which_line_break_a_copy_has() {
        assert_eq!(run("a\r\na\na"), expect("a", "2 lines removed"));
        assert_eq!(
            run("a\r\nb\r\na\r\n"),
            expect("a\r\nb\r\n", "1 line removed")
        );
    }

    #[test]
    fn treats_both_forms_of_an_accent_as_the_same() {
        assert_eq!(
            run("cafe\u{301}\ncaf\u{e9}\n"),
            expect("cafe\u{301}\n", "1 line removed")
        );
        assert_eq!(
            run("caf\u{e9}\ncafe\u{301}\n"),
            expect("caf\u{e9}\n", "1 line removed")
        );
    }

    #[test]
    fn keeps_blank_lines_as_they_are() {
        let text = "a\n\n  \n\t\n  \n\nb";
        assert_eq!(run(text), expect(text, "No duplicate lines found"));
        assert_eq!(run(""), expect("", "No duplicate lines found"));
    }

    #[test]
    fn rejoins_without_a_final_line_break_if_there_was_none() {
        assert_eq!(run("a\n\na"), expect("a\n", "1 line removed"));
        assert_eq!(run("a\na\n"), expect("a\n", "1 line removed"));
    }

    #[test]
    fn suggests_clean_up_only_if_it_would_help() {
        let differs = |text| unique(text).differ_only_in_spacing;
        assert!(differs("a\nb\na "));
        assert!(differs("a b\na  b"));
        assert!(!differs("a\na\nb "));
        assert!(!differs("a\n  a"), "action 3 keeps indentation");
        assert!(!differs("a\n\n \n"));
        assert_eq!(run("a\na "), expect("a\na ", "No duplicate lines found"));
    }

    #[test]
    fn stops_when_asked_and_has_a_limit() {
        let asked = Cell::new(0);
        let stop = || {
            asked.set(asked.get() + 1);
            asked.get() == 2
        };
        let stopped = remove_duplicate_lines("a\nb\nc", &stop);
        assert_eq!(stopped, Err(DuplicateLinesError::Stopped));
        assert_eq!(asked.get(), 2);
        let long = remove_duplicate_lines(&"a".repeat(MAX_BYTES + 1), &stop);
        assert_eq!(long, Err(DuplicateLinesError::TooLong));
    }

    proptest! {
        #[test]
        fn what_is_left_is_in_order_and_unique(
            numbers in prop::collection::vec(0u8..6, 0..30),
            ending in prop::sample::select(vec!["\n", "\r\n"]),
            ends_with_break: bool,
        ) {
            let text = numbers.iter().map(u8::to_string).collect::<Vec<_>>().join(ending);
            let last = if ends_with_break && !text.is_empty() { ending } else { "" };
            let result = unique(&format!("{text}{last}"));

            let mut expected = Vec::new();
            for number in &numbers {
                if !expected.contains(number) {
                    expected.push(*number);
                }
            }
            prop_assert_eq!(result.removed, numbers.len() - expected.len());
            let expected: Vec<_> = expected.iter().map(u8::to_string).collect();
            prop_assert_eq!(result.text, expected.join(ending) + last);
        }

        #[test]
        fn running_it_twice_removes_nothing_more(text in "[ab \t\r\n\u{301}é]{0,40}") {
            let once = unique(&text);
            let twice = unique(&once.text);
            prop_assert_eq!(twice.removed, 0);
            prop_assert_eq!(twice.text, once.text);
        }
    }
}
