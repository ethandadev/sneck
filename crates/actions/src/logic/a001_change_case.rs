//! Action 1: Change case.

use std::sync::LazyLock;

use deunicode::deunicode_char;
use icu_casemap::options::{TitlecaseOptions, TrailingCase};
use icu_casemap::{CaseMapper, CaseMapperBorrowed, TitlecaseMapper, TitlecaseMapperBorrowed};
use icu_locale_core::{LanguageIdentifier, Locale};
use regex::Regex;
use unicode_normalization::char::is_combining_mark;

use super::a003_clean_up_spacing::lines;

/// The longest text that is changed, in UTF-8 bytes.
pub const MAX_BYTES: usize = 16 * 1024 * 1024;

const APOSTROPHES: [char; 3] = ['\'', '’', '‘'];

/// Letters, marks and numbers. An apostrophe belongs to a word only between
/// two of them.
static WORD: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"[\p{L}\p{M}\p{N}]+(?:['’‘][\p{L}\p{M}\p{N}]+)*").expect("the pattern is fixed")
});

/// What stands between two words if the first one ends a sentence.
static SENTENCE_END: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"[.!?…]\S*\s|[。！？｡]").expect("the pattern is fixed"));

static LOWERCASE_LETTER: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\p{Ll}").expect("the pattern is fixed"));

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
/// `language` is a BCP 47 tag, such as `en` or `tr-TR`. It matters for the
/// Turkish and Azeri i, the Dutch ij and Greek accents, among others. `stop` is
/// asked before every line.
pub fn change_case(
    text: &str,
    style: CaseStyle,
    language: &str,
    stop: &dyn Fn() -> bool,
) -> Result<ChangedCase, ChangeCaseError> {
    if text.len() > MAX_BYTES {
        return Err(ChangeCaseError::TooLong);
    }
    let language = Locale::try_from_str(language)
        .map_err(|_| ChangeCaseError::UnknownLanguage(language.to_owned()))?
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
            CaseStyle::WebAddress => web_address(line.content),
        });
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

struct Case {
    mapper: CaseMapperBorrowed<'static>,
    titles: TitlecaseMapperBorrowed<'static>,
    language: LanguageIdentifier,
}

impl Case {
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
        let rest = if LOWERCASE_LETTER.is_match(line) {
            TrailingCase::Unchanged
        } else {
            TrailingCase::Lower
        };
        WORD.replace_all(line, |word: &regex::Captures| {
            self.capitalized(&word[0], rest)
        })
        .into_owned()
    }

    fn sentence(&self, line: &str) -> String {
        let mut changed = String::with_capacity(line.len());
        let mut position = 0;
        let mut previous = "";
        for word in WORD.find_iter(line) {
            let between = &line[position..word.start()];
            let word_text = word.as_str();
            // The period in "e.g." or "5 p.m." ends a sentence only if the
            // next word had a capital.
            let after_initial = previous.chars().count() == 1
                && previous.starts_with(char::is_alphabetic)
                && between.starts_with('.')
                && word_text.starts_with(char::is_lowercase);
            let starts = previous.is_empty() || SENTENCE_END.is_match(between) && !after_initial;
            changed.push_str(&self.lower(between));
            changed.push_str(&if starts {
                self.capitalized(word_text, TrailingCase::Lower)
            } else {
                self.lower(word_text)
            });
            position = word.end();
            previous = word_text;
        }
        changed.push_str(&self.lower(&line[position..]));
        changed
    }

    fn camel(&self, line: &str) -> String {
        rewrite_parts(line, "", |index, part| {
            if index == 0 {
                self.lower(part)
            } else {
                self.capitalized(part, TrailingCase::Lower)
            }
        })
    }

    fn joined(&self, line: &str, separator: &str) -> String {
        rewrite_parts(line, separator, |_, part| self.lower(part))
    }
}

/// Joins the changed parts of all words. A line without words stays as it is.
fn rewrite_parts(line: &str, separator: &str, change: impl Fn(usize, &str) -> String) -> String {
    let mut changed: Vec<String> = Vec::new();
    for word in WORD.find_iter(line) {
        let word = word.as_str().replace(APOSTROPHES, "");
        for part in parts(&word) {
            changed.push(change(changed.len(), part));
        }
    }
    if changed.is_empty() {
        line.to_owned()
    } else {
        changed.join(separator)
    }
}

/// Splits a word at its capitals: `userId` before `I`, and `HTTPRequest` before
/// `R`. Digits and marks belong to the letter before them.
fn parts(word: &str) -> Vec<&str> {
    let mapper = CaseMapper::new();
    let is_upper = |c: char| mapper.simple_lowercase(c) != c;
    let mut parts = Vec::new();
    let mut start = 0;
    let mut previous_is_upper = None;
    for (index, c) in word.char_indices() {
        if is_combining_mark(c) || c.is_numeric() {
            continue;
        }
        if is_upper(c) {
            let mut after = word[index + c.len_utf8()..]
                .chars()
                .filter(|c| !is_combining_mark(*c));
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

fn web_address(line: &str) -> String {
    let mut address = String::new();
    for word in WORD.find_iter(line) {
        let mut separate = true;
        for c in word.as_str().chars() {
            let latin = deunicode_char(c).unwrap_or_default();
            // Some characters become more than a part of a word: 北 is "Bei ",
            // and ½ is "1/2", which must not run into a number before it.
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
