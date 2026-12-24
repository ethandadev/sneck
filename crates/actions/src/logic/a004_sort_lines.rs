//! Action 4: Sort lines.

use std::cmp::Ordering;
use std::sync::LazyLock;

use deunicode::deunicode_char;
use icu_collator::options::CollatorOptions;
use icu_collator::{Collator, CollatorBorrowed};
use icu_locale_core::Locale;
use icu_locale_core::subtags::{language, region, script};
use icu_segmenter::{GraphemeClusterSegmenter, GraphemeClusterSegmenterBorrowed};
use regex::Regex;
use unicode_normalization::UnicodeNormalization;

use super::a003_clean_up_spacing::{Line, is_blank, is_unseen_at_start, lines};

/// The longest text that is sorted, in UTF-8 bytes.
pub const MAX_BYTES: usize = 16 * 1024 * 1024;
pub const MAX_LINES: usize = 1_000_000;

/// Languages with an order of their own in `icu_collator_data` 2.4.0.
#[rustfmt::skip]
const OWN_ORDER: [&str; 89] = [
    "af", "am", "ar", "as", "az", "be", "bg", "blo", "bn", "br", "bs", "ceb", "chr", "cs", "cy",
    "da", "dsb", "ee", "el", "eo", "es", "et", "fa", "fi", "fil", "fo", "fy", "gl", "gu", "ha",
    "he", "hi", "hr", "hsb", "hu", "hy", "ig", "is", "ja", "ka", "kk", "km", "kn", "ko", "kok",
    "ku", "ky", "lo", "lt", "lv", "mk", "ml", "mn", "mr", "mt", "my", "nb", "ne", "nn", "no",
    "nso", "om", "or", "pa", "pl", "ps", "ro", "ru", "si", "sk", "sl", "sq", "sr", "sv", "ta",
    "te", "th", "tk", "tn", "to", "tr", "ug", "uk", "ur", "uz", "vi", "wo", "yo", "zh",
];

/// Languages for which the general order is the right one. In ICU 78.3, which
/// has the data of CLDR 48, they are supported and sort like that.
#[rustfmt::skip]
const GENERAL_ORDER: [&str; 20] = [
    "ca", "de", "dz", "en", "ff", "fr", "ga", "id", "it", "lb", "lij", "ms", "nl", "pt", "sa",
    "st", "sw", "wae", "xh", "zu",
];

static DECIMAL_DIGIT: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^\p{Nd}$").expect("the pattern is fixed"));

/// What stands before a number that starts with its decimal point, as in $.99,
/// "Anna",.5 or ".5". In v.5, (a).5 and ...5 the point is something else.
static BEFORE_POINT: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r#"(?x)
        (?: ^ | [\s \p{Sc} \p{Ps} \p{Pd} \p{Sm} • · * ^ @ , : ; /] ) $
        | (?: ^ | [\s \p{Ps} = | , : ; /] ) ["'` \p{Pi} \p{Pf}] $"#,
    )
    .expect("the pattern is fixed")
});
/// The same for a decimal comma, which can also stand between two cells, as in
/// "Anna",12. So this has nothing that a cell often ends with, such as the + in
/// C++,12, the slash of a link or the > in <ann@example.com>,12. A currency sign
/// can be both, but €,50 is more likely a price.
static BEFORE_COMMA: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r#"(?x)
        (?:
            ^ (?: [^<]* > )?
            | [\s \p{Sc} \p{Ps} • · = < ~ ≈ ≤ ≥ ± × | ;]
            | (?: ^ | [\s \p{Ps} = | , : ;] ) ["'` \p{Pi} \p{Pf}]
        )
        [+ \p{Pd} \u{2212}]? $"#,
    )
    .expect("the pattern is fixed")
});

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SortBy<'a> {
    /// A to Z in the order of a language. This is a BCP 47 tag and can name a
    /// special order, such as `de-u-co-phonebk`. The name of a Windows locale,
    /// such as `de-DE_phoneb`, works too. Show the person which one is used, and
    /// let them change it.
    Alphabet { language: &'a str },
    /// The first number in each line.
    Number(Separators),
    /// The number of characters as a person sees them.
    Length,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Direction {
    Ascending,
    Descending,
}

/// How numbers are written in a region.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Separators {
    /// Before the fraction, such as the point in 9.5.
    pub decimal: char,
    /// Between thousands. A space also stands for the non-breaking ones, and
    /// both apostrophes for each other.
    pub group: char,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SortedLines {
    /// Every line break stays at its place, so the text ends as the input did,
    /// with one exception. If the input has a blank line and no final line
    /// break, an empty line can end up last, and only the line break before it
    /// shows that it is there.
    pub text: String,
    /// For a sort by number, what was read in each line, in the order of `text`,
    /// to show beside it. An empty last line has an entry too. The numbers have
    /// the decimal separator of the region and no others. Empty for the other
    /// sorts.
    pub numbers: Vec<Option<String>>,
    /// The order of the language is not known, so the one that suits most
    /// languages was used. Name that one to the person, not the language. Always
    /// false for the other sorts.
    pub general_order: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum SortError {
    #[error("“{0}” is not a language code. Use one like en, sv or de-DE.")]
    UnknownLanguage(String),
    #[error("This text has more than 16 MB or 1 million lines. Sort a part of it.")]
    TooLong,
    #[error("Sorting was stopped. Start again to see the result.")]
    Stopped,
}

/// Sorts lines and keeps equal ones in their order. In both directions lines
/// without a number come after the others, and blank lines come last.
///
/// `stop` is asked before every line.
pub fn sort_lines(
    text: &str,
    by: SortBy<'_>,
    direction: Direction,
    stop: &dyn Fn() -> bool,
) -> Result<SortedLines, SortError> {
    if text.len() > MAX_BYTES || lines(text).nth(MAX_LINES).is_some() {
        return Err(SortError::TooLong);
    }
    let keys = Keys::new(by)?;
    let mut rows = Vec::new();
    for Line { content, .. } in lines(text) {
        if stop() {
            return Err(SortError::Stopped);
        }
        rows.push(Row::new(content, &keys));
    }
    rows.sort_by(|a, b| {
        a.place.cmp(&b.place).then_with(|| match direction {
            Direction::Ascending => a.key.cmp(&b.key),
            Direction::Descending => b.key.cmp(&a.key),
        })
    });

    let mut sorted = String::with_capacity(text.len());
    for (row, line) in rows.iter().zip(lines(text)) {
        sorted.push_str(row.content);
        sorted.push_str(line.ending);
    }
    let numbers = match by {
        SortBy::Number(separators) => rows
            .iter()
            .map(|row| match &row.key {
                Some(Key::Number(number)) => Some(number.show(separators.decimal)),
                _ => None,
            })
            .collect(),
        SortBy::Alphabet { .. } | SortBy::Length => Vec::new(),
    };
    let general_order = match by {
        SortBy::Alphabet { language } => parse_order(language).is_some_and(|locale| {
            let language = locale.id.language.as_str();
            !OWN_ORDER.contains(&language) && !GENERAL_ORDER.contains(&language)
        }),
        SortBy::Number(_) | SortBy::Length => false,
    };
    Ok(SortedLines {
        text: sorted,
        numbers,
        general_order,
    })
}

/// Reads a BCP 47 tag or the name of a Windows locale. Those are the same, but a
/// special order stands behind an underscore, as in `de-DE_phoneb`.
///
/// The names are from Microsoft's pages "Sort Order Identifiers" and "MS-LCID".
/// The last two have no counterpart here, nor has `phoneb` for Chinese, so the
/// usual order is used.
pub(super) fn parse_language(name: &str) -> Option<Locale> {
    let Some((tag, order)) = name.split_once('_') else {
        return Locale::try_from_str(name).ok();
    };
    let order = match order {
        "phoneb" => "-u-co-phonebk",
        "pronun" => "-u-co-zhuyin",
        "radstr" => "-u-co-unihan",
        "stroke" => "-u-co-stroke",
        "tradnl" => "-u-co-trad",
        "modern" | "technl" => "",
        _ => return None,
    };
    Locale::try_from_str(&format!("{tag}{order}")).ok()
}

/// Written Cantonese is sorted like Chinese, but the data does not say so.
fn parse_order(language: &str) -> Option<Locale> {
    let mut locale = parse_language(language)?;
    if locale.id.language == language!("yue") {
        locale.id.language = language!("zh");
        if locale.id.script.is_none() && locale.id.region != Some(region!("CN")) {
            locale.id.script = Some(script!("Hant"));
        }
    }
    Some(locale)
}

struct Row<'a> {
    place: Place,
    key: Option<Key>,
    content: &'a str,
}

#[derive(PartialEq, Eq, PartialOrd, Ord)]
enum Place {
    Sorted,
    WithoutNumber,
    Blank,
}

#[derive(PartialEq, Eq, PartialOrd, Ord)]
enum Key {
    Alphabet(Vec<u8>),
    Number(Number),
    Length(usize),
}

impl<'a> Row<'a> {
    fn new(content: &'a str, keys: &Keys) -> Self {
        let blank = is_blank(content);
        let key = if blank { None } else { keys.of(content) };
        let place = match key {
            _ if blank => Place::Blank,
            Some(_) => Place::Sorted,
            None => Place::WithoutNumber,
        };
        Self {
            place,
            key,
            content,
        }
    }
}

enum Keys {
    Alphabet(CollatorBorrowed<'static>),
    Number(Separators),
    Length(GraphemeClusterSegmenterBorrowed<'static>),
}

impl Keys {
    fn new(by: SortBy<'_>) -> Result<Self, SortError> {
        Ok(match by {
            SortBy::Alphabet { language } => {
                let unknown = || SortError::UnknownLanguage(language.to_owned());
                let locale = parse_order(language).ok_or_else(unknown)?;
                let collator = Collator::try_new((&locale).into(), CollatorOptions::default());
                Self::Alphabet(collator.map_err(|_| unknown())?)
            }
            SortBy::Number(separators) => Self::Number(separators),
            SortBy::Length => Self::Length(GraphemeClusterSegmenter::new()),
        })
    }

    fn of(&self, content: &str) -> Option<Key> {
        Some(match self {
            Self::Alphabet(collator) => {
                // Without the marker that this adds after every 30 marks in a
                // row, the time grows with the square of their number. The
                // marker has no weight in the order.
                let content: String = content.stream_safe().collect();
                let mut key = Vec::new();
                let Ok(()) = collator.write_sort_key_to(&content, &mut key);
                Key::Alphabet(key)
            }
            Self::Number(separators) => Key::Number(Number::first_in(content, *separators)?),
            // The first boundary is the start of the text.
            Self::Length(segmenter) => Key::Length(segmenter.segment_str(content).count() - 1),
        })
    }
}

/// An exact decimal number with as many digits as the text had.
#[derive(Debug, PartialEq, Eq)]
struct Number {
    negative: bool,
    /// Without zeros at the start.
    whole: String,
    /// Without zeros at the end.
    fraction: String,
}

impl Number {
    fn first_in(line: &str, separators: Separators) -> Option<Self> {
        let start = line.find(|c| digit(c).is_some())?;
        let (before, mut rest) = line.split_at(start);
        // Some files start with such a mark, and Hebrew, Arabic and Persian text
        // has one before a minus.
        let before = before.replace(is_unseen_at_start, "");

        let point = before
            .strip_suffix(separators.decimal)
            .filter(|text| can_start_behind(text, separators.decimal));
        let negative = point
            .unwrap_or(&before)
            .strip_suffix(['-', '\u{2212}'])
            .is_some_and(|text| text.is_empty() || text.ends_with(char::is_whitespace));

        let mut whole = String::new();
        let mut fraction = String::new();
        if point.is_some() {
            (fraction, _) = take_digits(rest);
        } else {
            (whole, rest) = take_digits(rest);
            if let Some((groups, after)) = take_groups(whole.len(), rest, separators.group) {
                whole += &groups;
                rest = after;
            }
            if let Some(after) = rest.strip_prefix(separators.decimal) {
                (fraction, _) = take_digits(after);
            }
        }

        let whole = whole.trim_start_matches('0').to_owned();
        let fraction = fraction.trim_end_matches('0').to_owned();
        Some(Self {
            negative: negative && !(whole.is_empty() && fraction.is_empty()),
            whole,
            fraction,
        })
    }

    /// Compares like the number without its sign.
    fn size(&self) -> (usize, &str, &str) {
        (self.whole.len(), &self.whole, &self.fraction)
    }

    fn show(&self, decimal: char) -> String {
        let minus = if self.negative { "-" } else { "" };
        let whole = if self.whole.is_empty() {
            "0"
        } else {
            &self.whole
        };
        if self.fraction.is_empty() {
            format!("{minus}{whole}")
        } else {
            format!("{minus}{whole}{decimal}{}", self.fraction)
        }
    }
}

impl Ord for Number {
    fn cmp(&self, other: &Self) -> Ordering {
        match (self.negative, other.negative) {
            (false, false) => self.size().cmp(&other.size()),
            (true, true) => other.size().cmp(&self.size()),
            (true, false) => Ordering::Less,
            (false, true) => Ordering::Greater,
        }
    }
}

impl PartialOrd for Number {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

/// Whether a number can start with its decimal separator directly behind a text.
fn can_start_behind(text: &str, decimal: char) -> bool {
    let pattern = if decimal == ',' {
        &BEFORE_COMMA
    } else {
        &BEFORE_POINT
    };
    // An apostrophe, as in the boys' or 'tis, spoils the count of single marks.
    // They are counted only for a comma, which often stands behind a closing one
    // to separate two cells. A point does not.
    let can_count = decimal == ',' || !text.ends_with(SINGLE_QUOTES);
    !(can_count && ends_with_closing_quote(text)) && pattern.is_match(text)
}

const SINGLE_QUOTES: &[char] = &['\'', '`', '‘', '’', '‚', '‛'];

/// Whether the last character is the second quotation mark of a pair. In "Anna ",
/// 'Total:' and « Anna » it looks like an opening one. The same mark opens in one
/// language and closes in another, so only their number tells.
fn ends_with_closing_quote(text: &str) -> bool {
    const KINDS: [&[char]; 4] = [
        &['"', '“', '”', '„', '‟'],
        SINGLE_QUOTES,
        &['«', '»'],
        &['‹', '›'],
    ];
    let Some(kind) = KINDS.iter().find(|kind| text.ends_with(**kind)) else {
        return false;
    };
    let is_letter = |c: Option<char>| c.is_some_and(char::is_alphanumeric);
    let marks = text.match_indices(*kind).filter(|(index, mark)| {
        // The apostrophe in Anna's is none.
        let (before, after) = (&text[..*index], &text[index + mark.len()..]);
        !(is_letter(before.chars().next_back()) && is_letter(after.chars().next()))
    });
    marks.count().is_multiple_of(2)
}

/// The digits a text starts with, as ASCII, and what follows them.
fn take_digits(text: &str) -> (String, &str) {
    let digits: String = text.chars().map_while(digit).collect();
    let length: usize = text.chars().take(digits.len()).map(char::len_utf8).sum();
    (digits, &text[length..])
}

/// Reads the rest of a number such as 1,234,567 or, in India, 12,34,567. If the
/// groups do not fit that, the separators are something else.
fn take_groups(first: usize, text: &str, separator: char) -> Option<(String, &str)> {
    let mut groups = String::new();
    let mut last = 0;
    let mut rest = text;
    while let Some(after) = rest.strip_prefix(|c| is_same_separator(c, separator)) {
        let (group, next) = take_digits(after);
        if group.is_empty() {
            break;
        }
        if last == 0 && first > 3 || last != 0 && !(2..=3).contains(&last) {
            return None;
        }
        last = group.len();
        groups += &group;
        rest = next;
    }
    (last == 3).then_some((groups, rest))
}

fn is_same_separator(a: char, b: char) -> bool {
    const ALIKE: [&[char]; 2] = [&[' ', '\u{a0}', '\u{2009}', '\u{202f}'], &['\'', '’']];
    a == b || ALIKE.iter().any(|set| set.contains(&a) && set.contains(&b))
}

/// A decimal digit of any script, as ASCII.
fn digit(c: char) -> Option<char> {
    if c.is_ascii() {
        return c.is_ascii_digit().then_some(c);
    }
    // ² and ½ are numeric too, but no digits.
    if !c.is_numeric() || !DECIMAL_DIGIT.is_match(c.encode_utf8(&mut [0; 4])) {
        return None;
    }
    deunicode_char(c)?.parse().ok().filter(char::is_ascii_digit)
}

#[cfg(test)]
mod tests;
