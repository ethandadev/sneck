//! Action 1: Change case.

use std::borrow::Cow;
use std::cell::Cell;
use std::sync::LazyLock;

use deunicode::deunicode_char;
use icu_casemap::options::{TitlecaseOptions, TrailingCase};
use icu_casemap::{CaseMapper, CaseMapperBorrowed, TitlecaseMapper, TitlecaseMapperBorrowed};
use icu_locale_core::LanguageIdentifier;
use icu_locale_core::subtags::language;
use regex::{Match, Regex};
use unicode_normalization::UnicodeNormalization;
use unicode_normalization::char::is_combining_mark;

use super::a003_clean_up_spacing::lines;
use super::a004_sort_lines::parse_language;

/// The longest text that is changed, in UTF-8 bytes.
pub const MAX_BYTES: usize = 16 * 1024 * 1024;

/// A letter or a number, and the letters, marks and numbers after it. Between
/// them there can be an apostrophe, and marks that nobody sees, such as the soft
/// hyphen. A zero-width space is none of these, because it separates words.
///
/// A mark alone is no word, or the one that makes ⚠️ colorful would be one. The
/// emoji ℹ is a letter only for Unicode.
static WORD: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?x)
        [\p{L}\p{N}--ℹ]
        (?:
            [\p{Cf}--\u{200b}]*
            (?: [\p{L}\p{M}\p{N}--ℹ] | ['’‘] [\p{Cf}--\u{200b}]* [\p{L}\p{N}--ℹ] )
        )*",
    )
    .expect("the pattern is fixed")
});

/// What a file name or a variable should not have: apostrophes, marks that
/// nobody sees, and what turns ❤ or 1 into an emoji.
static NOT_FOR_NAMES: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"['’‘\u{fe0e}\u{fe0f}\u{20e3}\p{Cf}--[\u{200c}\u{200d}]]")
        .expect("the pattern is fixed")
});

/// What stands between two words if the first one ends a sentence. A comma after
/// the period means that it does not, as in "etc., and". So does a colon or a
/// semicolon with a space after it, but not the one in a smiley such as :) or ;-).
static SENTENCE_END: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"[.!?…։\u{37e}](?:[;:]*[^\s,;:])*\s|[。！？｡]").expect("the pattern is fixed")
});
/// The Greek question mark looks like a semicolon and is often typed as one.
static GREEK_QUESTION_END: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r";\S*\s").expect("the pattern is fixed"));

static LOWERCASE_LETTER: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"[\p{Ll}--ℹ]").expect("the pattern is fixed"));

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CaseStyle {
    Upper,
    Lower,
    /// Every Word Starts Like This.
    Title,
    /// Every sentence starts like this. Names and acronyms lose their capitals.
    Sentence,
    /// likeThis
    Camel,
    /// like_this
    Snake,
    /// like-this, with accents
    Kebab,
    /// like-this, in plain Latin letters
    WebAddress,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChangedCase {
    pub text: String,
    /// The text has no letters with an upper and a lower case, so it came back
    /// as it was. Never set for a web address, which such a text can become.
    pub no_letter_case: bool,
}

impl ChangedCase {
    /// What to tell the person beside the result.
    pub fn note(&self) -> Option<&'static str> {
        self.no_letter_case
            .then_some("This text has no upper or lower case letters, so nothing changed")
    }
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ChangeCaseError {
    #[error("“{0}” is not a language code. Use one like en or tr-TR.")]
    UnknownLanguage(String),
    #[error("Nothing is left for a web address. Use a text with at least one letter or number.")]
    NothingLeft,
    #[error("This text is larger than 16 MB. Change a part of it.")]
    TooLong,
    #[error("Changing the case was stopped. Start again to see the result.")]
    Stopped,
}

/// Changes every line on its own and keeps the line breaks.
///
/// `language` is a BCP 47 tag, such as `en` or `tr-TR`, or the name of a Windows
/// locale. It matters for the Turkish and Azeri i, the Dutch ij and Greek
/// accents, among others. `stop` is asked before every line and, in most styles,
/// every few thousand words.
pub fn change_case(
    text: &str,
    style: CaseStyle,
    language: &str,
    stop: &dyn Fn() -> bool,
) -> Result<ChangedCase, ChangeCaseError> {
    if text.len() > MAX_BYTES {
        return Err(ChangeCaseError::TooLong);
    }
    let language = parse_language(language)
        .ok_or_else(|| ChangeCaseError::UnknownLanguage(language.to_owned()))?
        .id;
    if style != CaseStyle::WebAddress && !text.chars().any(has_case) {
        return Ok(ChangedCase {
            text: text.to_owned(),
            no_letter_case: true,
        });
    }

    let case = Case {
        mapper: CaseMapper::new(),
        titles: TitlecaseMapper::new(),
        language,
        stop,
        steps: Cell::new(0),
        stopped: Cell::new(false),
    };
    let mut changed = String::with_capacity(text.len());
    for line in lines(text) {
        if stop() {
            return Err(ChangeCaseError::Stopped);
        }
        changed.push_str(&match style {
            CaseStyle::Upper => case.upper(line.content),
            CaseStyle::Lower => case.lower(line.content),
            CaseStyle::Title => case.title(line.content),
            CaseStyle::Sentence => case.sentence(line.content),
            CaseStyle::Camel => case.camel(line.content),
            CaseStyle::Snake => case.joined(line.content, "_"),
            CaseStyle::Kebab => case.joined(line.content, "-"),
            CaseStyle::WebAddress => case.web_address(line.content),
        });
        if case.stopped.get() {
            return Err(ChangeCaseError::Stopped);
        }
        changed.push_str(line.ending);
    }
    if style == CaseStyle::WebAddress && changed.trim().is_empty() {
        return Err(ChangeCaseError::NothingLeft);
    }
    Ok(ChangedCase {
        text: changed,
        no_letter_case: false,
    })
}

fn has_case(c: char) -> bool {
    !c.to_lowercase().eq([c]) || !c.to_uppercase().eq([c])
}

/// Whether the capital of a lowercase letter needs more than one letter, as ß
/// does. Such a letter often stays lowercase in a text of capitals: STRAßE.
fn lacks_capital(c: char) -> bool {
    c.is_lowercase() && c.to_uppercase().len() > 1
}

struct Case<'a> {
    mapper: CaseMapperBorrowed<'static>,
    titles: TitlecaseMapperBorrowed<'static>,
    language: LanguageIdentifier,
    stop: &'a dyn Fn() -> bool,
    steps: Cell<usize>,
    /// If this is set, the line is not finished and must not be used.
    stopped: Cell<bool>,
}

impl Case<'_> {
    /// Whether to go on. Asks `stop` only now and then, because a line can have
    /// millions of words.
    fn goes_on(&self) -> bool {
        let steps = self.steps.get() + 1;
        self.steps.set(steps);
        if steps.is_multiple_of(4096) && (self.stop)() {
            self.stopped.set(true);
        }
        !self.stopped.get()
    }

    fn words<'t>(&self, line: &'t str) -> impl Iterator<Item = Match<'t>> {
        WORD.find_iter(line).take_while(|_| self.goes_on())
    }

    fn upper(&self, text: &str) -> String {
        // For Greek, the mapper looks back over all earlier accents at each
        // accent, so its time grows with the square of their number.
        split_stacked_marks(text)
            .map(|part| self.mapper.uppercase_to_string(part, &self.language))
            .collect()
    }

    fn lower(&self, text: &str) -> String {
        self.mapper
            .lowercase_to_string(text, &self.language)
            .into_owned()
    }

    fn capitalized(&self, word: &str, rest: TrailingCase) -> String {
        let mut options = TitlecaseOptions::default();
        options.trailing_case = Some(rest);
        self.titles
            .titlecase_segment_to_string(word, &self.language, options)
            .into_owned()
    }

    fn title(&self, line: &str) -> String {
        let has_lowercase = LOWERCASE_LETTER
            .find_iter(line)
            .any(|letter| !letter.as_str().chars().any(lacks_capital));
        let rest = if has_lowercase {
            TrailingCase::Unchanged
        } else {
            TrailingCase::Lower
        };
        let mut changed = String::with_capacity(line.len());
        let mut position = 0;
        for word in self.words(line) {
            changed.push_str(&line[position..word.start()]);
            changed.push_str(&self.capitalized(word.as_str(), rest));
            position = word.end();
        }
        changed.push_str(&line[position..]);
        changed
    }

    fn sentence(&self, line: &str) -> String {
        let mut changed = String::with_capacity(line.len());
        let mut position = 0;
        let mut previous = "";
        // Whether `previous` is a later letter of an abbreviation, such as the m
        // in "p.m." or the b in "z. b."
        let mut in_abbreviation = false;
        for word in self.words(line) {
            let word_text = word.as_str();
            if is_keycap(word_text) {
                continue;
            }
            let between = &line[position..word.start()];
            // The period in "p.m." ends a sentence only if the next word had a
            // capital. The one in "plan b." always does.
            let abbreviated = is_one_letter(previous)
                && between.starts_with('.')
                && word_text.starts_with(char::is_lowercase)
                && (in_abbreviation
                    || is_one_letter(word_text) && line[word.end()..].starts_with('.'));
            let starts = previous.is_empty() || self.ends_sentence(between) && !abbreviated;
            changed.push_str(&self.lower(between));
            changed.push_str(&if starts {
                self.capitalized(word_text, TrailingCase::Lower)
            } else {
                self.lower(word_text)
            });
            position = word.end();
            in_abbreviation = between == "." && previous.ends_with(char::is_alphabetic)
                || between.trim_end() == "." && is_one_letter(previous);
            previous = word_text;
        }
        changed.push_str(&self.lower(&line[position..]));
        changed
    }

    fn ends_sentence(&self, between: &str) -> bool {
        SENTENCE_END.is_match(between)
            || self.language.language == language!("el") && GREEK_QUESTION_END.is_match(between)
    }

    fn camel(&self, line: &str) -> String {
        self.rewrite_parts(line, "", |index, part| {
            if index == 0 {
                self.lower(part)
            } else {
                self.capitalized(part, TrailingCase::Lower)
            }
        })
    }

    fn joined(&self, line: &str, separator: &str) -> String {
        self.rewrite_parts(line, separator, |_, part| self.lower(part))
    }

    /// Joins the changed parts of all words. A line without words stays as it is.
    fn rewrite_parts(
        &self,
        line: &str,
        separator: &str,
        change: impl Fn(usize, &str) -> String,
    ) -> String {
        let mut changed = String::with_capacity(line.len());
        let mut count = 0;
        for word in self.words(line) {
            let word = name_from(word.as_str());
            for part in parts(&word).into_iter().take_while(|_| self.goes_on()) {
                if count > 0 {
                    changed.push_str(separator);
                }
                changed.push_str(&change(count, part));
                count += 1;
            }
        }
        if count == 0 {
            changed.push_str(line);
        }
        changed
    }

    fn web_address(&self, line: &str) -> String {
        // A letter and its accent can be two characters, but only one character
        // is converted at a time.
        let line: String = line.nfc().collect();
        let mut address = String::new();
        for word in self.words(&line) {
            let mut separate = true;
            for c in word.as_str().chars() {
                let latin = deunicode_char(c).unwrap_or_default();
                // Some characters become more than a part of a word: 北 is
                // "Bei ", and ½ is "1/2", which must not run into a number
                // before it.
                separate |= latin.contains(is_separator);
                for letter in latin.chars() {
                    if letter.is_ascii_alphanumeric() {
                        if separate && !address.is_empty() {
                            address.push('-');
                        }
                        separate = false;
                        address.push(letter.to_ascii_lowercase());
                    } else {
                        separate |= is_separator(letter);
                    }
                }
            }
        }
        address
    }
}

fn is_one_letter(word: &str) -> bool {
    let mut chars = word.chars();
    chars.next().is_some_and(char::is_alphabetic) && chars.all(is_combining_mark)
}

/// Whether a word is only an emoji such as 1️⃣, which can stand before a sentence
/// like any other emoji.
fn is_keycap(word: &str) -> bool {
    word.ends_with('\u{20e3}') && !word.contains(char::is_alphabetic)
}

/// A word as it can stand in a name for a file or a variable.
///
/// The two joiners stay only between letters without an upper and a lower case.
/// In Persian and Hindi they belong to the spelling.
fn name_from(word: &str) -> Cow<'_, str> {
    const JOINERS: [char; 2] = ['\u{200c}', '\u{200d}'];
    let name = NOT_FOR_NAMES.replace_all(word, "");
    if !name.contains(JOINERS) {
        return name;
    }
    let mut after_case = true;
    let keeps = |c: &char| {
        if c.is_alphabetic() {
            after_case = has_case(*c);
        }
        !(after_case && JOINERS.contains(c))
    };
    Cow::Owned(
        name.trim_end_matches(JOINERS)
            .chars()
            .filter(keeps)
            .collect(),
    )
}

/// Splits a word at its capitals: `userId` before `I`, and `HTTPRequest` before
/// `R`. Digits, marks and letters like ß belong to the letter before them.
fn parts(word: &str) -> Vec<&str> {
    let mapper = CaseMapper::new();
    let is_upper = |c: char| mapper.simple_lowercase(c) != c;
    let belongs_to_previous = |c: char| is_combining_mark(c) || lacks_capital(c);
    let mut parts = Vec::new();
    let mut start = 0;
    let mut previous_is_upper = None;
    for (index, c) in word.char_indices() {
        if belongs_to_previous(c) || c.is_numeric() {
            continue;
        }
        if is_upper(c) {
            let mut after = word[index + c.len_utf8()..]
                .chars()
                .filter(|c| !belongs_to_previous(*c));
            let next = after.next();
            let splits = match previous_is_upper {
                None => false,
                Some(false) => true,
                // The s in URLs is a plural and starts no word.
                Some(true) => {
                    next.is_some_and(char::is_lowercase)
                        && !(next == Some('s') && after.next().is_none())
                }
            };
            if splits {
                parts.push(&word[start..index]);
                start = index;
            }
            previous_is_upper = Some(true);
        } else {
            previous_is_upper = c.is_lowercase().then_some(false);
        }
    }
    parts.push(&word[start..]);
    parts
}

/// Quotes are none: apostrophes go, and so does what is left of some letters,
/// such as the Russian ь.
fn is_separator(latin: char) -> bool {
    !latin.is_ascii_alphanumeric() && !matches!(latin, '\'' | '`' | '"')
}

/// Cuts a text after every 64 marks in a row, far more than any language uses.
fn split_stacked_marks(text: &str) -> impl Iterator<Item = &str> {
    let mut marks = 0;
    text.split_inclusive(move |c| {
        marks = if is_combining_mark(c) { marks + 1 } else { 0 };
        let full = marks == 64;
        if full {
            marks = 0;
        }
        full
    })
}

#[cfg(test)]
mod tests;
