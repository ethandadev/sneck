//! Action 3: Clean up spacing.
//!
//! How a text is split into lines is also here, for actions 1, 2, 4 and 5.

use std::borrow::Cow;
use std::ops::Range;

/// One line of a text, and the line break that follows it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Line<'a> {
    pub(super) content: &'a str,
    /// Empty only if the text ends without a line break.
    pub(super) ending: &'a str,
}

/// The lines of a text. What follows the final line break is a line only if it
/// is not empty. Joining every `content` and `ending` gives the text again.
///
/// A line ends with LF or CR LF. CR alone ends a line only in a text without
/// any LF, as very old Mac apps write it. Elsewhere it is part of the line.
pub(super) fn lines(text: &str) -> impl Iterator<Item = Line<'_>> {
    let line_break = if text.contains('\n') { '\n' } else { '\r' };
    text.split_inclusive(line_break).map(move |line| {
        let content = line
            .strip_suffix("\r\n")
            .or_else(|| line.strip_suffix(line_break))
            .unwrap_or(line);
        Line {
            content,
            ending: &line[content.len()..],
        }
    })
}

/// What is cut from the end of a line. A CR is only there if it is no line
/// break, for example in the CR CR LF that a broken conversion leaves.
const UNSEEN_AT_END: [char; 3] = [' ', '\t', '\r'];

/// Whether a line has nothing but ordinary spaces, tabs and such a CR.
pub(super) fn is_blank(content: &str) -> bool {
    content.trim_end_matches(UNSEEN_AT_END).is_empty()
}

/// The longest text that is cleaned up, in UTF-8 bytes.
pub const MAX_BYTES: usize = 16 * 1024 * 1024;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CleanedText {
    /// Every line break that is left is the one the input had there.
    pub text: String,
    /// What was taken out, so that a preview can mark it. These are UTF-8 byte
    /// positions in the input, in order, and no two of them touch. Empty if
    /// there was nothing to clean up.
    pub removed: Vec<Range<usize>>,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum CleanUpError {
    #[error("This text is larger than 16 MB. Clean up a part of it.")]
    TooLong,
    #[error("Cleaning up was stopped. Start again to see the result.")]
    Stopped,
}

/// Removes spaces and tabs at line ends, turns several spaces into one and
/// several blank lines into one. Indentation stays.
///
/// `stop` is asked before every line.
pub fn clean_up_spacing(text: &str, stop: &dyn Fn() -> bool) -> Result<CleanedText, CleanUpError> {
    if text.len() > MAX_BYTES {
        return Err(CleanUpError::TooLong);
    }
    let mut removed: Vec<Range<usize>> = Vec::new();
    let mut start = 0;
    let mut after_blank = false;
    for line in lines(text) {
        if stop() {
            return Err(CleanUpError::Stopped);
        }
        let end = start + line.content.len() + line.ending.len();
        let blank = is_blank(line.content);
        if blank && after_blank {
            match removed.last_mut() {
                Some(last) if last.end == start => last.end = end,
                _ => removed.push(start..end),
            }
        } else {
            let surplus = surplus_spaces(line.content);
            removed.extend(surplus.map(|cut| start + cut.start..start + cut.end));
        }
        after_blank = blank;
        start = end;
    }
    Ok(CleanedText {
        text: without(text, removed.iter().cloned()),
        removed,
    })
}

/// One line without the spaces that `clean_up_spacing` would remove from it.
pub(super) fn clean_line(content: &str) -> Cow<'_, str> {
    if surplus_spaces(content).next().is_none() {
        return Cow::Borrowed(content);
    }
    Cow::Owned(without(content, surplus_spaces(content)))
}

/// The byte order mark that some Windows files start with, and the marks for the
/// direction of a text. Behind them, spaces are still the indentation.
pub(super) fn is_unseen_at_start(c: char) -> bool {
    matches!(
        c,
        '\u{feff}' | '\u{61c}' | '\u{200e}' | '\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}'
    )
}

/// The spaces and tabs to take out of one line, as UTF-8 byte ranges.
///
/// A gap is a run of any white space. Only a gap made entirely of ordinary
/// spaces is shortened: a tab separates cells, and someone chose a
/// non-breaking or ideographic space on purpose.
fn surplus_spaces(content: &str) -> impl Iterator<Item = Range<usize>> {
    let body = content.trim_end_matches(UNSEEN_AT_END);
    let indented = body.trim_start_matches(|c: char| c.is_whitespace() || is_unseen_at_start(c));
    let mut position = body.len() - indented.len();
    let inside = std::iter::from_fn(move || {
        loop {
            let start = position + body[position..].find(char::is_whitespace)?;
            position = body.len() - body[start..].trim_start().len();
            let gap = &body[start..position];
            if gap.len() > 1 && gap.bytes().all(|byte| byte == b' ') {
                return Some(start + 1..position);
            }
        }
    });
    let at_end = body.len()..content.len();
    inside.chain((!at_end.is_empty()).then_some(at_end))
}

fn without(text: &str, cuts: impl Iterator<Item = Range<usize>>) -> String {
    let mut kept = String::with_capacity(text.len());
    let mut position = 0;
    for cut in cuts {
        kept.push_str(&text[position..cut.start]);
        position = cut.end;
    }
    kept.push_str(&text[position..]);
    kept
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;

    use proptest::prelude::*;

    use super::*;

    fn clean_up(text: &str) -> CleanedText {
        clean_up_spacing(text, &|| false).unwrap()
    }

    fn clean(text: &str) -> String {
        clean_up(text).text
    }

    #[test]
    fn cleans_the_example_and_leaves_a_table_alone() {
        let cleaned = "  def f():\n    x = 1\n\n  return x\n";
        assert_eq!(
            clean("  def f():   \n    x  =   1\t\n\n\n\n  return x\n"),
            cleaned
        );
        assert_eq!(clean(cleaned), cleaned);

        let table = "name\tphone\tcity\nAnn\t\tOslo\n";
        let result = clean_up(table);
        assert_eq!(result.text, table);
        assert!(result.removed.is_empty());
    }

    #[test]
    fn turns_several_blank_lines_into_one() {
        assert_eq!(clean("a\n\n\n\nb"), "a\n\nb");
        assert_eq!(clean("a\n \n\t\n  \t\nb"), "a\n\nb");
        assert_eq!(clean("\n\n\na"), "\na");
        assert_eq!(clean("\n\n\n"), "\n");
        assert_eq!(clean("a\n\nb"), "a\n\nb");
    }

    #[test]
    fn keeps_the_final_line_break_as_it_was() {
        assert_eq!(clean("a  "), "a");
        assert_eq!(clean("a  \n"), "a\n");
        assert_eq!(clean("a\n\n\n"), "a\n\n");
        assert_eq!(clean("a\n  "), "a\n");
        assert_eq!(clean("a\n\n\n  "), "a\n\n");
        assert_eq!(clean(""), "");
        assert_eq!(clean("   "), "");
    }

    #[test]
    fn keeps_line_breaks_of_every_kind() {
        assert_eq!(clean("a \r\n\r\n\n\r\nb \nc "), "a\r\n\r\nb\nc");
        assert_eq!(clean("a \r\r \rb \r"), "a\r\rb\r");
        assert_eq!(clean("a \r\r\n\r\r\n\r\r\nb\n"), "a\r\n\r\nb\n");
    }

    #[test]
    fn leaves_a_gap_with_a_tab_or_another_space_alone() {
        assert_eq!(clean("a \t b"), "a \t b");
        assert_eq!(clean("a\t\tb  c"), "a\t\tb c");
        assert_eq!(clean("10\u{a0}\u{a0}km"), "10\u{a0}\u{a0}km");
        assert_eq!(clean("a  \u{a0}b"), "a  \u{a0}b");
        assert_eq!(clean("一\u{3000}\u{3000}二"), "一\u{3000}\u{3000}二");
    }

    #[test]
    fn keeps_indentation() {
        assert_eq!(clean("    a  b"), "    a b");
        assert_eq!(clean("\t  \ta"), "\t  \ta");
        assert_eq!(clean("\u{3000}\u{3000}a"), "\u{3000}\u{3000}a");
    }

    #[test]
    fn keeps_indentation_behind_a_mark_that_nobody_sees() {
        let text = "\u{feff}    x = 1\n    y = 2\n";
        assert_eq!(clean(text), text);
        assert_eq!(clean("\u{200f}   abc  d"), "\u{200f}   abc d");
        assert_eq!(clean("  \u{2067}  a  b  "), "  \u{2067}  a b");
        assert_eq!(clean("\u{feff}   \n"), "\u{feff}\n");
        assert_eq!(clean("a \u{200f}  b"), "a \u{200f} b");
    }

    #[test]
    fn stops_when_asked_and_has_a_limit() {
        let asked = Cell::new(0);
        let stop = || {
            asked.set(asked.get() + 1);
            asked.get() == 2
        };
        assert_eq!(
            clean_up_spacing("a\nb\nc", &stop),
            Err(CleanUpError::Stopped)
        );
        assert_eq!(asked.get(), 2);
        assert_eq!(
            clean_up_spacing(&" ".repeat(MAX_BYTES + 1), &stop),
            Err(CleanUpError::TooLong)
        );
        assert_eq!(clean(&" ".repeat(MAX_BYTES)), "");
    }

    #[test]
    fn never_removes_a_joiner() {
        let family = "👨\u{200d}👩\u{200d}👧";
        assert_eq!(
            clean(&format!("{family}  {family} ")),
            format!("{family} {family}")
        );
        assert_eq!(clean("می\u{200c}خواهم  "), "می\u{200c}خواهم");
        assert_eq!(clean("a\u{200d}  "), "a\u{200d}");
    }

    #[test]
    fn says_what_was_removed() {
        let text = "é  a\t\t\n \n \n\nb  ";
        let removed = clean_up(text).removed;
        let parts: Vec<_> = removed.iter().map(|cut| &text[cut.clone()]).collect();
        assert_eq!(parts, [" ", "\t\t", " ", " \n\n", "  "]);
        assert_eq!(removed[0], 3..4);
    }

    #[test]
    fn splits_lines() {
        let split = |text| -> Vec<_> { lines(text).map(|l| (l.content, l.ending)).collect() };
        assert_eq!(split(""), []);
        assert_eq!(split("\n"), [("", "\n")]);
        assert_eq!(split("a\r\nb"), [("a", "\r\n"), ("b", "")]);
        assert_eq!(split("a\r\rb"), [("a", "\r"), ("", "\r"), ("b", "")]);
        assert_eq!(split("a\rb\n\r"), [("a\rb", "\n"), ("\r", "")]);
    }

    fn spaced_text() -> impl Strategy<Value = String> {
        let piece = prop::sample::select(vec![
            " ", "  ", "\t", "\n", "\r\n", "\r", "a", "é", "\u{a0}", "\u{3000}", "\u{200d}", "👍🏽",
            "\u{feff}", "\u{200f}",
        ]);
        prop::collection::vec(piece, 0..40).prop_map(|pieces| pieces.concat())
    }

    proptest! {
        #[test]
        fn running_it_twice_changes_nothing(text in spaced_text()) {
            let once = clean(&text);
            let twice = clean_up(&once);
            prop_assert_eq!(&twice.text, &once);
            prop_assert!(twice.removed.is_empty());
        }

        #[test]
        fn only_spaces_tabs_and_line_breaks_go(text in spaced_text()) {
            let result = clean_up(&text);
            let mut position = 0;
            let mut kept = String::new();
            for cut in &result.removed {
                prop_assert!(cut.start < cut.end && (cut.start > position || position == 0));
                prop_assert!(text[cut.clone()].chars().all(|c| " \t\r\n".contains(c)));
                kept.push_str(&text[position..cut.start]);
                position = cut.end;
            }
            kept.push_str(&text[position..]);
            prop_assert_eq!(kept, result.text);
        }

        #[test]
        fn no_line_ends_in_space_and_no_two_are_blank(text in spaced_text()) {
            let cleaned = clean(&text);
            let contents: Vec<_> = lines(&cleaned).map(|line| line.content).collect();
            prop_assert!(contents.iter().all(|line| !line.ends_with(UNSEEN_AT_END)));
            prop_assert!(contents.windows(2).all(|pair| pair != ["", ""]));
        }

        #[test]
        fn lines_join_to_the_same_text(text in any::<String>()) {
            let joined: String = lines(&text).flat_map(|l| [l.content, l.ending]).collect();
            prop_assert_eq!(joined, text);
        }
    }
}
