//! Action 92: Flip text upside down.

use std::collections::{BTreeSet, HashSet};
use std::ops::Range;

use thiserror::Error;
use unicode_segmentation::UnicodeSegmentation;

use super::a091_make_text_sarcastic::{
    Chance, MAX_BYTES, Remarks, Shown, TOO_LONG, TYPE_SOMETHING, about, each_once, is_line_break,
    lines, that_fit,
};

pub const HINT: &str = "Type something with nothing loose in it";
pub const COPIED: &str = "Copied, face down.";

const NOTHING_FELL_OUT: &str = "Turned over. Nothing fell out.";
const LOOK_ALIKES_USED: &str = "Look-alike letters were used. The real ones are resting.";
const LINES: [&str; 11] = [
    "Gravity was informed.",
    "Rotated, not dropped.",
    "Now legible to the ceiling.",
    "Turned 180 degrees. Quarter turns are not offered.",
    "Please read from the other side of the desk.",
    "Turn the screen or turn the chair. The text has done its share.",
    "The words have been turned. The argument stands.",
    "The mug rack uses the same method.",
    "The arrow on the box says this side up. It has been outvoted.",
    "The bottom is now the top. The label has been updated.",
    "Turned slowly, so as not to wake the vowels.",
];
const SEVERAL_WORDS: &str = "The words now run from last to first. They were told in advance.";
const SEVERAL_LINES: &str = "The bottom line is now the top line. It was not prepared.";
const N_AND_U: &str = "n and u have traded places, as they do every time.";
const B_AND_D: &str = "b became q and d became p. They are used to it.";
const HAS_O: &str = "The letter o did not notice.";
const SIX_OR_NINE: &str = "6 and 9 have traded places. Do not use this for totals.";
const PERIOD_FIRST: &str = "The period now comes first. It has waited a long time.";
const QUESTION_FIRST: &str = "The question mark now comes first, which gives fair warning.";
const SAME_EITHER_WAY: &str = "This text is the same upside down. It was turned anyway.";
const UPRIGHT_AGAIN: [&str; 3] = [
    "Upright again. Please report any letter still leaning.",
    "Returned to its usual angle.",
    "Right side up again. There was no charge for the first turn.",
];
const RARE: [&str; 3] = [
    "One letter was turned twice and is pretending otherwise.",
    "The text asked how long this would last. It was not told.",
    "The bubble level has resigned.",
];
const KEEP_THE_ORIGINAL: &str =
    "Search and screen readers cannot make sense of upside-down text. Keep the original.";
const ONE_STAYED: &str = "1 character has no upside-down form and stayed upright: {list}";
const STAYED: &str = "{n} characters have no upside-down form and stayed upright: {list}";
const MADE_PLAIN: &str =
    "Curly quotes and long dashes were made plain first. Flipping back keeps them plain.";

/// Characters that turn into each other, in both directions. Every one on the
/// right was chosen by its name in Unicode, such as Latin small letter turned a,
/// or by its shape, and compared with the turned letter by eye. All run from left
/// to right or take their direction from the text around them. The capitals B, D,
/// J, P and R are Lisu letters, which were made by turning Latin ones.
///
/// Without a good form that both systems have a font for: Q, 2, 4, 5, 7, the
/// semicolon, the at sign, the caret and the backtick.
const PAIRS: [(char, char); 60] = [
    ('a', '\u{250}'),
    ('b', 'q'),
    ('c', '\u{254}'),
    ('d', 'p'),
    ('e', '\u{1dd}'),
    ('f', '\u{25f}'),
    ('g', '\u{1d77}'),
    ('h', '\u{265}'),
    ('i', '\u{1d09}'),
    ('j', '\u{27e}'),
    ('k', '\u{29e}'),
    ('m', '\u{26f}'),
    ('n', 'u'),
    ('r', '\u{279}'),
    ('t', '\u{287}'),
    ('v', '\u{28c}'),
    ('w', '\u{28d}'),
    ('y', '\u{28e}'),
    ('A', '\u{2c6f}'),
    ('B', '\u{a4ed}'),
    ('C', '\u{186}'),
    ('D', '\u{a4f7}'),
    ('E', '\u{18e}'),
    ('F', '\u{2132}'),
    ('G', '\u{2141}'),
    ('J', '\u{a4e9}'),
    ('K', '\u{a7b0}'),
    ('L', '\u{2142}'),
    ('M', 'W'),
    ('P', '\u{a4d2}'),
    ('R', '\u{a4e4}'),
    ('T', '\u{a7b1}'),
    ('U', '\u{2229}'),
    ('V', '\u{245}'),
    ('Y', '\u{2144}'),
    ('1', '\u{196}'),
    ('3', '\u{190}'),
    ('6', '9'),
    ('.', '\u{2d9}'),
    ('!', '\u{a1}'),
    ('?', '\u{bf}'),
    ('\'', ','),
    ('"', '\u{201e}'),
    ('&', '\u{214b}'),
    ('_', '\u{203e}'),
    ('(', ')'),
    ('[', ']'),
    ('{', '}'),
    ('<', '>'),
    ('\u{ab}', '\u{bb}'),
    ('\u{2039}', '\u{203a}'),
    ('\u{2190}', '\u{2192}'),
    ('\u{2191}', '\u{2193}'),
    // Turned halfway round, these look the same.
    ('/', '/'),
    ('\\', '\\'),
    ('-', '-'),
    ('+', '+'),
    ('=', '='),
    ('|', '|'),
    (':', ':'),
];
/// These look the same too.
const SAME: &str = "losxzHINOSXZ08*%~$#\u{b7}\u{2022}\u{d7}\u{f7}\u{2010}\u{2011}\u{2212}";

/// What may stand between the digits of a number, a date, a time or a phone number.
/// Each of these turns into one of them too, so a second run finds the same numbers.
const BETWEEN_DIGITS: &str = ".\u{2d9},':-\u{2010}\u{2011}/";

/// Every digit and number of every script, and the letters that 1 and 3 turn into.
fn is_digit(c: char) -> bool {
    c.is_numeric() || matches!(c, '\u{196}' | '\u{190}')
}

/// The character that looks like this one upside down.
fn turned(c: char) -> Option<char> {
    if SAME.contains(c) {
        return Some(c);
    }
    PAIRS.iter().find_map(|(one, other)| match c {
        _ if c == *one => Some(*other),
        _ if c == *other => Some(*one),
        _ => None,
    })
}

/// Every character that this action can put into a text. The check for missing
/// glyphs on each system goes over these. Take a pair out if one of them fails.
pub fn all_forms() -> impl Iterator<Item = char> {
    let pairs = PAIRS.iter().flat_map(|(one, other)| [*one, *other]);
    pairs.chain(SAME.chars())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum FlipError {
    #[error("{}", TYPE_SOMETHING)]
    Empty,
    #[error("{}", TOO_LONG)]
    TooLong,
    #[error("Nothing here can be turned without changing what it says. Try letters from a to z.")]
    NothingToFlip,
}

impl FlipError {
    /// Shown first, with the text of the error under it. A text that is too long
    /// has none.
    pub fn title(self) -> Option<&'static str> {
        match self {
            Self::Empty => Some("Everything is still right side up"),
            Self::TooLong => None,
            Self::NothingToFlip => Some("Nothing to flip"),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Flipped {
    pub text: String,
    /// What has no upside-down form, each once, in the order of the text.
    pub stayed: Vec<String>,
    /// Curly quotes or long dashes were made plain first.
    pub made_plain: bool,
    outcome: Outcome,
    fitting: Vec<&'static str>,
    has_look_alike_letters: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Outcome {
    UpsideDown,
    /// Upside-down text was put in.
    UprightAgain,
    Same,
}

/// Turns the text by half a turn: the last line comes first, and every line runs
/// from its last character to its first. Only empty lines at the beginning and the
/// end keep their places. A second run gives back what
/// [`Flipped::made_plain`] left of the original.
pub fn flip(text: &str) -> Result<Flipped, FlipError> {
    if text.len() > MAX_BYTES {
        return Err(FlipError::TooLong);
    }
    if text.trim().is_empty() {
        return Err(FlipError::Empty);
    }
    let mut plain: String = text.chars().map(make_plain).collect();
    let made_plain = plain != text;
    // In a mixed text, a lone carriage return could end up in front of a line feed,
    // and the two would become one line break.
    if lines(&plain).any(|(_, line_break)| line_break == "\n") {
        plain = lines(&plain)
            .flat_map(|(line, line_break)| {
                [line, if line_break == "\r" { "\n" } else { line_break }]
            })
            .collect();
    }
    let mut found = Found::default();
    // Empty lines before and after the text stay where they are.
    let inner = plain.trim_matches(is_line_break);
    let start = plain.len() - plain.trim_start_matches(is_line_break).len();
    let parts: Vec<_> = lines(inner).collect();
    let mut flipped = String::with_capacity(plain.len() * 2);
    flipped.push_str(&plain[..start]);
    // The line breaks keep their places, so that two of them never join.
    for ((line, _), (_, line_break)) in parts.iter().rev().zip(&parts) {
        flip_line(line, &mut flipped, &mut found);
        flipped.push_str(line_break);
    }
    flipped.push_str(&plain[start + inner.len()..]);
    if found.turned.is_empty() {
        return Err(FlipError::NothingToFlip);
    }

    // The lines were read from the last to the first, so this goes over the text.
    let stayed = each_once(plain.graphemes(true).filter(|c| found.stuck.contains(*c)));
    let look_alikes = |text: &str| text.chars().filter(|c| is_look_alike(*c)).count();
    let (before, after) = (look_alikes(&plain), look_alikes(&flipped));
    let outcome = if flipped == plain {
        Outcome::Same
    } else if before > after {
        Outcome::UprightAgain
    } else {
        Outcome::UpsideDown
    };
    let has_look_alike_letters = flipped
        .chars()
        .any(|c| is_look_alike(c) && turned(c).is_some_and(|c| c.is_ascii_alphabetic()));
    let has = |c: char| found.turned.contains(&c);
    let full_lines = parts.iter().filter(|(line, _)| !line.trim().is_empty());
    let end = plain.trim_end();
    Ok(Flipped {
        fitting: that_fit(&[
            // Words that stayed upright also kept their order.
            (
                stayed.is_empty() && plain.split_whitespace().nth(1).is_some(),
                SEVERAL_WORDS,
            ),
            (full_lines.count() > 1, SEVERAL_LINES),
            (has('n') && has('u'), N_AND_U),
            (has('b') && has('d'), B_AND_D),
            (has('o'), HAS_O),
            (has('6') || has('9'), SIX_OR_NINE),
            (end.ends_with('.'), PERIOD_FIRST),
            (end.ends_with('?'), QUESTION_FIRST),
        ]),
        text: flipped,
        stayed,
        made_plain,
        outcome,
        has_look_alike_letters,
    })
}

impl Flipped {
    pub fn remarks(&self, shown: &mut Shown, chance: &mut Chance<'_>) -> Remarks {
        let mut notices = Vec::new();
        if self.outcome == Outcome::UpsideDown {
            notices.push(KEEP_THE_ORIGINAL.to_owned());
        }
        notices.extend(about(&self.stayed, ONE_STAYED, STAYED));
        if self.made_plain {
            notices.push(MADE_PLAIN.to_owned());
        }

        let line = match self.outcome {
            Outcome::UpsideDown => {
                let mut lines = LINES.to_vec();
                lines.extend(that_fit(&[
                    (self.stayed.is_empty(), NOTHING_FELL_OUT),
                    (self.has_look_alike_letters, LOOK_ALIKES_USED),
                ]));
                shown.next(&self.fitting, &RARE, &lines, chance)
            }
            Outcome::UprightAgain => shown.next_of(&UPRIGHT_AGAIN, chance),
            Outcome::Same if self.stayed.is_empty() => shown.next_of(&[SAME_EITHER_WAY], chance),
            // It only looks the same, because something in it could not be turned.
            Outcome::Same => None,
        };
        Remarks {
            notices,
            line: line.map(str::to_owned),
        }
    }
}

/// Curly quotes and long dashes as the plain characters that the table knows. The
/// low double quote is in the table and stays.
fn make_plain(c: char) -> char {
    match c {
        '\u{2018}' | '\u{2019}' | '\u{201b}' => '\'',
        '\u{201c}' | '\u{201d}' | '\u{201f}' => '"',
        '\u{201a}' => ',',
        '\u{2012}'..='\u{2015}' => '-',
        _ => c,
    }
}

fn is_look_alike(c: char) -> bool {
    !c.is_ascii() && turned(c).is_some_and(|other| other != c && other.is_ascii())
}

#[derive(Default)]
struct Found {
    /// The characters that were turned, without spaces.
    turned: BTreeSet<char>,
    stuck: HashSet<String>,
}

/// A character as a person sees it, or a space and one that would join another
/// character without it.
struct Part {
    range: Range<usize>,
    kind: Kind,
    is_digit: bool,
    /// It may stand between the digits of a number.
    is_between: bool,
    /// It would take the next character along.
    holds_next: bool,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Turns(char),
    Space,
    Stays,
}

enum Piece {
    Turned(char),
    Space(Range<usize>),
    /// Characters without a form and the spaces between them. They keep their
    /// order, so that a word in another script can still be read.
    Stuck(Range<usize>),
    /// A number with something in it that has no form. If only its other digits
    /// turned, or if its parts changed places, it would read as another number. It
    /// never joins its neighbors, because then a second run could find longer
    /// numbers than the first.
    StuckNumber(Range<usize>),
}

fn flip_line(line: &str, flipped: &mut String, found: &mut Found) {
    // An accent without a letter, at the beginning of a line, and a sign that
    // expects a character after it, at the end, keep their places. Anywhere else
    // they would join another character, and nobody could turn that back.
    let first = line.graphemes(true).next().filter(|c| joins_back(c));
    let start = first.map_or(0, str::len);
    let last = line[start..].graphemes(true).next_back();
    let last = last.filter(|c| joins_ahead(c));
    let end = line.len() - last.map_or(0, str::len);
    found
        .stuck
        .extend(first.into_iter().chain(last).map(str::to_owned));

    let parts = parts(line, start..end, found);
    let mut pieces: Vec<Piece> = Vec::new();
    let mut at = 0;
    while let Some(part) = parts.get(at) {
        let through = |count: usize| part.range.start..parts[at + count - 1].range.end;
        let stays = |part: &&Part| part.kind == Kind::Stays;
        let number = number_length(&parts[at..]);
        if parts[at..at + number].iter().any(|part| stays(&part)) {
            pieces.push(Piece::StuckNumber(through(number)));
            at += number;
            continue;
        }
        let stuck = parts[at..].iter().take_while(stays).count();
        if stuck > 0 {
            push(&mut pieces, Piece::Stuck(through(stuck)));
            at += stuck;
            continue;
        }
        // One character, or a number whose digits all have a form.
        let count = number.max(1);
        for part in &parts[at..at + count] {
            let range = part.range.clone();
            if let Kind::Turns(form) = part.kind {
                found.turned.extend(line[range].chars());
                pieces.push(Piece::Turned(form));
            } else {
                push(&mut pieces, Piece::Space(range));
            }
        }
        at += count;
    }

    let before = flipped.len();
    flipped.push_str(first.unwrap_or_default());
    for piece in pieces.into_iter().rev() {
        match piece {
            Piece::Turned(c) => flipped.push(c),
            Piece::Space(range) | Piece::Stuck(range) | Piece::StuckNumber(range) => {
                flipped.push_str(&line[range]);
            }
        }
    }
    flipped.push_str(last.unwrap_or_default());
    // Some signs of Indian scripts still join the letter that comes after them now.
    if first.is_some() && flipped[before..].graphemes(true).next() != first {
        flipped.truncate(before);
        flipped.push_str(line);
    }
}

fn parts(line: &str, range: Range<usize>, found: &mut Found) -> Vec<Part> {
    let mut parts: Vec<Part> = Vec::new();
    for (at, cluster) in line[range.clone()].grapheme_indices(true) {
        let start = range.start + at;
        let range = start..start + cluster.len();
        let c = only_character(cluster);
        let kind = if let Some(form) = c.and_then(turned) {
            Kind::Turns(form)
        } else if cluster.chars().all(char::is_whitespace) {
            Kind::Space
        } else {
            if !found.stuck.contains(cluster) {
                found.stuck.insert(cluster.to_owned());
            }
            Kind::Stays
        };
        let holds_next = kind == Kind::Stays && joins_ahead(cluster);
        // The two cases at the ends of a line, but next to a control character such
        // as a tab. The space keeps the two characters apart, so it goes along.
        if let Some(before) = parts.last_mut()
            && ((before.holds_next && kind == Kind::Space)
                || (before.kind == Kind::Space && kind == Kind::Stays && joins_back(cluster)))
        {
            *before = Part {
                range: before.range.start..range.end,
                kind: Kind::Stays,
                is_digit: false,
                is_between: false,
                holds_next,
            };
            continue;
        }
        parts.push(Part {
            range,
            kind,
            is_digit: c.is_some_and(is_digit),
            is_between: c.is_some_and(|c| {
                BETWEEN_DIGITS.contains(c) || (c.is_whitespace() && c != '\t' && !is_line_break(c))
            }),
            holds_next,
        });
    }
    parts
}

/// How many parts belong to the number that starts here. Characters without a form
/// that touch it belong to it, as in 2024年12月, and so does the next
/// number, if there is only one sign or space between the two.
fn number_length(parts: &[Part]) -> usize {
    let mut end = 0;
    let mut start = 0;
    loop {
        let touching = parts[start..]
            .iter()
            .take_while(|part| part.is_digit || part.kind == Kind::Stays);
        let (mut length, mut has_digit) = (0, false);
        for part in touching {
            length += 1;
            has_digit |= part.is_digit;
        }
        if !has_digit {
            return end;
        }
        end = start + length;
        if !parts.get(end).is_some_and(|part| part.is_between) {
            return end;
        }
        start = end + 1;
    }
}

/// Adds a piece and joins it with those before it that it belongs to.
fn push(pieces: &mut Vec<Piece>, piece: Piece) {
    match (piece, pieces.as_mut_slice()) {
        (Piece::Space(range), [.., Piece::Space(before)])
        | (Piece::Stuck(range), [.., Piece::Stuck(before)]) => before.end = range.end,
        (Piece::Stuck(range), [.., Piece::Stuck(before), Piece::Space(_)]) => {
            before.end = range.end;
            pieces.pop();
        }
        (piece, _) => pieces.push(piece),
    }
}

fn only_character(cluster: &str) -> Option<char> {
    let mut characters = cluster.chars();
    characters.next().filter(|_| characters.next().is_none())
}

/// Whether this would become part of a letter in front of it.
fn joins_back(cluster: &str) -> bool {
    let Some(first) = cluster.chars().next().filter(|c| !c.is_ascii()) else {
        return false;
    };
    ['a', first]
        .iter()
        .collect::<String>()
        .graphemes(true)
        .count()
        == 1
}

/// Whether a letter after this would become part of it.
fn joins_ahead(cluster: &str) -> bool {
    let Some(last) = cluster.chars().next_back().filter(|c| !c.is_ascii()) else {
        return false;
    };
    [last, 'a']
        .iter()
        .collect::<String>()
        .graphemes(true)
        .count()
        == 1
}

#[cfg(test)]
mod tests {
    use super::super::a091_make_text_sarcastic::testing::*;
    use super::*;

    fn flipped(text: &str) -> String {
        flip(text).unwrap().text
    }

    #[test]
    fn the_examples_of_the_spec() {
        let upside_down = "\u{bf}\u{28d}ou\nd\u{6c}\u{1dd}\u{265} pu\u{1dd}s";
        assert_eq!(flipped("send help\nnow?"), upside_down);
        assert_eq!(flipped(upside_down), "send help\nnow?");
        assert_eq!(
            flipped("hi \u{5e9}\u{5dc}\u{5d5}\u{5dd} you"),
            "no\u{28e} \u{5e9}\u{5dc}\u{5d5}\u{5dd} \u{1d09}\u{265}"
        );
    }

    #[test]
    fn the_table_works_both_ways() {
        let mut seen = HashSet::new();
        for (one, other) in PAIRS {
            assert_eq!((turned(one), turned(other)), (Some(other), Some(one)));
            assert!(seen.insert(one), "{one}");
            assert!(one == other || seen.insert(other), "{other}");
        }
        for c in SAME.chars() {
            assert!(seen.insert(c), "{c}");
            assert_eq!(turned(c), Some(c));
        }
        // Hebrew and Arabic look-alikes would scramble the line.
        assert!(!seen.contains(&'\u{5e4}') && !seen.contains(&'\u{61b}'));
        assert!(all_forms().all(|c| seen.contains(&c) && make_plain(c) == c));
        let missing: String = (' '..='~').filter(|c| turned(*c).is_none()).collect();
        assert_eq!(missing, " 2457;@Q^`");
        // A digit turns into a digit and nothing else does, so a second run finds the
        // same numbers.
        for c in all_forms() {
            assert_eq!(is_digit(c), turned(c).is_some_and(is_digit), "{c}");
        }
        for c in BETWEEN_DIGITS.chars() {
            assert!(turned(c).is_some_and(|form| BETWEEN_DIGITS.contains(form)));
        }
    }

    #[test]
    fn a_number_turns_as_a_whole_or_not_at_all() {
        for (text, expected, stayed) in [
            (
                "25 May 2024",
                "2024 \u{28e}\u{250}W 25",
                vec!["2", "5", "4"],
            ),
            ("Room 204", "204 \u{26f}oo\u{a4e4}", vec!["2", "4"]),
            ("on 45.70 no", "ou 45.70 uo", vec!["4", "5", "7"]),
            ("a $45.70", "45.70$ \u{250}", vec!["4", "5", "7"]),
            ("on 2024-12-25", "2024-12-25 uo", vec!["2", "4", "5"]),
            ("a 50", "50 \u{250}", vec!["5"]),
            ("10:45, no", "ou '10:45", vec!["4", "5"]),
            (
                "on 12/25/2024.",
                "\u{2d9}12/25/2024 uo",
                vec!["2", "5", "4"],
            ),
            ("no 1/2", "1/2 ou", vec!["2"]),
            (
                "no 0800 123\u{a0}456",
                "0800 123\u{a0}456 ou",
                vec!["2", "4", "5"],
            ),
            (
                "on +1 (555) 555-0142",
                "555-0142 (555) \u{196}+ uo",
                vec!["5", "4", "2"],
            ),
            ("no 2\u{196}", "2\u{196} ou", vec!["2"]),
            // Every digit has a form.
            ("$10.30 on", "uo 0\u{190}\u{2d9}0\u{196}$", vec![]),
            ("on 1,369", "69\u{190}'\u{196} uo", vec![]),
            // Not one number.
            ("o 1..2", "2\u{2d9}\u{2d9}\u{196} o", vec!["2"]),
            ("o 1\t2", "2\t\u{196} o", vec!["2"]),
            ("a1b2", "2q\u{196}\u{250}", vec!["2"]),
            // What touches a number belongs to it, and what stands beside it does not.
            (
                "1\u{65e5}4 \u{672c} 3",
                "\u{190} \u{672c} 1\u{65e5}4",
                vec!["\u{65e5}", "4", "\u{672c}"],
            ),
            (
                "1\u{fe0f}\u{20e3}2n",
                "u1\u{fe0f}\u{20e3}2",
                vec!["1\u{fe0f}\u{20e3}", "2"],
            ),
            ("at 6; no", "ou 6; \u{287}\u{250}", vec![";"]),
            ("on 9 \u{1f600}", "\u{1f600} 6 uo", vec!["\u{1f600}"]),
            // A time in Arabic digits, a date in full-width ones, and dates with the
            // signs for year, month and day, or with those and spaces.
            (
                "at \u{661}\u{660}:\u{664}\u{665} no",
                "ou \u{661}\u{660}:\u{664}\u{665} \u{287}\u{250}",
                vec!["\u{661}", "\u{660}", "\u{664}", "\u{665}"],
            ),
            (
                "\u{ff12}\u{ff10}/\u{ff11}\u{ff12} no",
                "ou \u{ff12}\u{ff10}/\u{ff11}\u{ff12}",
                vec!["\u{ff12}", "\u{ff10}", "\u{ff11}"],
            ),
            (
                "\u{ff11}\u{ff10}\u{ff1a}\u{ff13}\u{ff10} no",
                "ou \u{ff11}\u{ff10}\u{ff1a}\u{ff13}\u{ff10}",
                vec!["\u{ff11}", "\u{ff10}", "\u{ff1a}", "\u{ff13}"],
            ),
            (
                "2024\u{5e74}12\u{6708}25\u{65e5} 10:45 no",
                "ou 2024\u{5e74}12\u{6708}25\u{65e5} 10:45",
                vec!["2", "4", "\u{5e74}", "\u{6708}", "5", "\u{65e5}"],
            ),
            (
                "no 9\u{c6d4} 1\u{c77c}",
                "9\u{c6d4} 1\u{c77c} ou",
                vec!["\u{c6d4}", "\u{c77c}"],
            ),
            (
                "hi 5\u{6708} you",
                "no\u{28e} 5\u{6708} \u{1d09}\u{265}",
                vec!["5", "\u{6708}"],
            ),
        ] {
            let result = flip(text).unwrap();
            assert_eq!(result.text, expected);
            assert_eq!(result.stayed, stayed, "{text}");
            assert_eq!(flipped(expected), text);
        }
        // A turned 6 in a number that stayed is not a swap.
        assert!(!all_lines("a 26").contains(SIX_OR_NINE));
    }

    #[test]
    fn every_line_moves_but_empty_ones_at_the_ends_stay() {
        assert_eq!(flipped("no\r\non\n"), "uo\r\nou\n");
        assert_eq!(flipped("no\n\non"), "uo\n\nou");
        assert_eq!(flipped("\n\r\nno\non\n\n"), "\n\r\nuo\nou\n\n");
        assert_eq!(flipped("  no\ton "), " uo\tou  ");
        assert_eq!(flipped("no\ron"), "uo\rou");
    }

    #[test]
    fn what_has_no_form_moves_as_one_block() {
        for (text, expected, stayed) in [
            ("on 2457 no", "ou 2457 uo", vec!["2", "4", "5", "7"]),
            // Two words in another script with a space, and then with a period.
            (
                "on \u{65e5}\u{672c} \u{8a9e} no",
                "ou \u{65e5}\u{672c} \u{8a9e} uo",
                vec!["\u{65e5}", "\u{672c}", "\u{8a9e}"],
            ),
            (
                "\u{65e5}.\u{672c}",
                "\u{672c}\u{2d9}\u{65e5}",
                vec!["\u{65e5}", "\u{672c}"],
            ),
            // One accented letter, written in two ways.
            ("no\u{e9}n", "u\u{e9}ou", vec!["\u{e9}"]),
            ("noe\u{301}n", "ue\u{301}ou", vec!["e\u{301}"]),
            // A family, a flag, a heart and a key.
            (
                "no\u{1f468}\u{200d}\u{1f469}\u{200d}\u{1f467}",
                "\u{1f468}\u{200d}\u{1f469}\u{200d}\u{1f467}ou",
                vec!["\u{1f468}\u{200d}\u{1f469}\u{200d}\u{1f467}"],
            ),
            (
                "n\u{1f1e8}\u{1f1ed}\u{1f1e9}\u{1f1ea}o",
                "o\u{1f1e8}\u{1f1ed}\u{1f1e9}\u{1f1ea}u",
                vec!["\u{1f1e8}\u{1f1ed}", "\u{1f1e9}\u{1f1ea}"],
            ),
            (
                "o\u{2764}\u{fe0f}n1\u{fe0f}\u{20e3}",
                "1\u{fe0f}\u{20e3}u\u{2764}\u{fe0f}o",
                vec!["\u{2764}\u{fe0f}", "1\u{fe0f}\u{20e3}"],
            ),
            ("2o2o2", "2o2o2", vec!["2"]),
            // An accent of Hindi without its letter would join the letter at the end.
            (
                "\u{94d}n\u{915}",
                "\u{94d}n\u{915}",
                vec!["\u{94d}", "\u{915}"],
            ),
        ] {
            let result = flip(text).unwrap();
            assert_eq!(result.text, expected);
            assert_eq!(result.stayed, stayed, "{text}");
            assert_eq!(flipped(expected), text);
        }
        // The list follows the text, not the order in which lines were turned.
        assert_eq!(flip("2n\n4n\n2n").unwrap().stayed, ["2", "4"]);
    }

    #[test]
    fn curly_quotes_and_long_dashes_are_made_plain() {
        // em-dash-ok, the action has to handle it
        let text = "\u{201c}don\u{2019}t\u{201d} \u{2014} ok";
        let result = flip(text).unwrap();
        assert_eq!(result.text, "\u{29e}o - \u{201e}\u{287},uop\u{201e}");
        assert!(result.made_plain);
        assert_eq!(flipped(&result.text), "\"don't\" - ok");
        assert!(!flip(&result.text).unwrap().made_plain);
        for (curly, plain) in [
            ("\u{2018}\u{2019}\u{201b}", "'"),
            ("\u{201c}\u{201d}\u{201f}", "\""),
            ("\u{201a}", ","),
            ("\u{2012}\u{2013}\u{2014}\u{2015}", "-"), // em-dash-ok, as above
        ] {
            for c in curly.chars() {
                assert_eq!(flipped(&format!("a{c}")), flipped(&format!("a{plain}")));
            }
        }
        // The quotes of German text, one low and one high.
        assert_eq!(flipped("\u{201e}no\u{201c}"), "\u{201e}ou\"");
    }

    #[test]
    fn nothing_to_flip() {
        for text in [
            "\u{65e5}\u{672c}",
            "2 4",
            "1.25",
            "10:45",
            "50",
            "2024-12-25",
            "3\u{6708}",
            "\u{1f600}",
            "\u{e9}\n\u{e8}",
            "\u{200b}",
        ] {
            let error = flip(text).unwrap_err();
            assert_eq!(error.title(), Some("Nothing to flip"), "{text}");
        }
        assert_eq!(flip(" \n"), Err(FlipError::Empty));
    }

    #[test]
    fn too_much_text_is_refused() {
        let text = "a".repeat(MAX_BYTES);
        assert!(flip(&text).is_ok());
        assert_eq!(flip(&(text + "a")), Err(FlipError::TooLong));
    }

    #[test]
    fn two_runs_give_the_plain_text_back() {
        let mut chance = seeded(92);
        let own = [
            "n",
            "e",
            "(",
            "?",
            "\u{201e}",
            "\u{201c}",
            "\u{2013}",
            "2",
            "1",
            "6",
            "\u{196}",
            "/",
            " ",
            ".",
            "\u{65e5}",
            "\u{661}",
            ":",
            "\t",
            "\u{301}",
            "\u{600}",
            "\u{1f468}",
            "\u{ac00}",
            "\u{1100}",
            "\u{1161}",
            "\u{915}",
            "\u{94d}",
        ];
        for _ in 0..20_000 {
            let text = odd_text(&own, &mut chance);
            let Ok(once) = flip(&text) else {
                continue;
            };
            let twice = flip(&once.text).unwrap();
            let mut plain: String = text.chars().map(make_plain).collect();
            assert_eq!(once.made_plain, plain != text);
            let breaks = plain.replace("\r\n", "\u{e000}");
            if breaks.contains('\n') {
                plain = breaks.replace('\r', "\n").replace('\u{e000}', "\r\n");
            }
            assert_eq!(twice.text, plain, "{text:?}");
            // No character that a person sees was split or joined.
            let clusters = |text: &str| {
                let mut clusters: Vec<_> = lines(text)
                    .flat_map(|(line, _)| line.graphemes(true))
                    .map(|c| {
                        only_character(c)
                            .and_then(turned)
                            .map_or_else(|| c.to_owned(), |_| String::new())
                    })
                    .collect();
                clusters.sort_unstable();
                clusters
            };
            assert_eq!(clusters(&once.text), clusters(&plain), "{text:?}");
            let stayed: HashSet<_> = once.stayed.iter().collect();
            assert_eq!(stayed, twice.stayed.iter().collect(), "{text:?}");
        }
    }

    #[test]
    fn long_and_hostile_text_is_fast() {
        for piece in [
            "a",
            "\u{65e5} ",
            "a\u{301}",
            "\u{301}",
            "\t\u{301}",
            "\n",
            "\u{1f1e8}",
            "\u{200d}\u{1f468}",
            "\u{600}",
            "\u{65e5}a",
            "1",
            "1 ",
            "2.",
            "1..",
            "12 a",
            "3 \u{65e5}",
            "3\u{65e5} ",
        ] {
            let _ = flip(&piece.repeat(300_000 / piece.len()));
        }
        let every: String = ('\u{4e00}'..='\u{9fff}').chain('a'..='z').collect();
        assert_eq!(flip(&every).unwrap().stayed.len(), 0x5200);
    }

    fn all_lines(text: &str) -> HashSet<String> {
        let result = flip(text).unwrap();
        let one = |seed| {
            result
                .remarks(&mut Shown::default(), &mut seeded(seed))
                .line
        };
        (0..400).filter_map(one).collect()
    }

    #[test]
    fn the_lines_fit_the_result() {
        let only = |line: &str| HashSet::from([line.to_owned()]);
        for (text, line) in [
            ("a m", SEVERAL_WORDS),
            ("a\n2", SEVERAL_LINES),
            ("nut", N_AND_U),
            ("bad", B_AND_D),
            ("to", HAS_O),
            ("a6", SIX_OR_NINE),
            ("a.", PERIOD_FIRST),
            ("a?", QUESTION_FIRST),
            ("oxo", SAME_EITHER_WAY),
            ("-", SAME_EITHER_WAY),
        ] {
            assert_eq!(all_lines(text), only(line), "{text}");
        }
        // These come back as they were, but only because of the digits.
        for text in ["(204)", "2o2"] {
            assert_eq!(flipped(text), text);
            assert_eq!(all_lines(text), HashSet::new(), "{text}");
        }
        let again = all_lines("\u{279}\u{1dd}\u{287}\u{287}\u{1dd}\u{3c}");
        assert_eq!(again, UPRIGHT_AGAIN.map(str::to_owned).into());
        assert!(all_lines("a").contains(NOTHING_FELL_OUT));
        assert!(!all_lines("a2").contains(NOTHING_FELL_OUT));
        assert!(all_lines("a").contains(LOOK_ALIKES_USED));
        for text in ["n", "13", "no!", "n.1"] {
            assert!(!all_lines(text).contains(LOOK_ALIKES_USED), "{text}");
        }
        // The first sign of a Spanish question does not make it upside down.
        assert_eq!(flip("\u{bf}Hola?").unwrap().outcome, Outcome::UpsideDown);
    }

    #[test]
    fn the_notices() {
        let notices = |text| {
            let result = flip(text).unwrap();
            result
                .remarks(&mut Shown::default(), &mut seeded(1))
                .notices
        };
        assert_eq!(notices("a"), [KEEP_THE_ORIGINAL]);
        assert_eq!(notices("\u{250}"), [""; 0]);
        assert_eq!(notices("oxo"), [""; 0]);
        assert_eq!(
            notices("caf\u{e9}\u{2019}"),
            [
                KEEP_THE_ORIGINAL,
                "1 character has no upside-down form and stayed upright: \u{e9}",
                MADE_PLAIN
            ]
        );
        assert_eq!(
            notices("a24\u{200b}")[1],
            "3 characters have no upside-down form and stayed upright: 2, 4, U+200B"
        );
    }

    #[test]
    fn everything_is_well_written() {
        for list in [&LINES[..], &UPRIGHT_AGAIN, &RARE] {
            assert_well_written(list);
        }
        assert_well_written(&[
            HINT,
            COPIED,
            NOTHING_FELL_OUT,
            LOOK_ALIKES_USED,
            SEVERAL_WORDS,
            SEVERAL_LINES,
            N_AND_U,
            B_AND_D,
            HAS_O,
            SIX_OR_NINE,
            PERIOD_FIRST,
            QUESTION_FIRST,
            SAME_EITHER_WAY,
            KEEP_THE_ORIGINAL,
            ONE_STAYED,
            STAYED,
            MADE_PLAIN,
        ]);
        for error in [
            FlipError::Empty,
            FlipError::TooLong,
            FlipError::NothingToFlip,
        ] {
            assert_well_written(&[&error.to_string()]);
            assert_well_written(error.title().as_slice());
        }
    }
}
