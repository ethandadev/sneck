//! Action 2: Count words.

use std::fmt;

use icu_segmenter::{GraphemeClusterSegmenter, WordSegmenter, WordSegmenterBorrowed};
use linkify::{LinkFinder, LinkKind};

use super::a003_clean_up_spacing::lines;

/// An average for reading English silently, from Brysbaert, "How many words do
/// we read per minute?", 2019.
pub const WORDS_PER_MINUTE: usize = 238;

/// The longest text that is counted, in UTF-8 bytes.
pub const MAX_BYTES: usize = 16 * 1024 * 1024;

/// Words that are common in English and rare in other languages. In most English
/// texts they are more than a tenth of all words.
const COMMON_ENGLISH_WORDS: [&str; 20] = [
    "the", "and", "that", "with", "this", "you", "your", "are", "from", "have", "has", "they",
    "which", "would", "there", "what", "it", "it's", "not", "be",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TextCount {
    pub words: usize,
    /// Characters as a person sees them, with spaces but without line breaks.
    pub characters: usize,
    pub lines: usize,
    /// Always an estimate.
    pub reading_time: ReadingTime,
    /// Whether at least one word in 20 is a common English one. If not, the
    /// reading time is only a rough estimate, because the speed is for English.
    /// A few words of English can miss this.
    pub looks_english: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReadingTime {
    UnderOneMinute,
    Minutes(usize),
}

impl ReadingTime {
    fn of(words: usize) -> Self {
        if words < WORDS_PER_MINUTE {
            Self::UnderOneMinute
        } else {
            Self::Minutes((words + WORDS_PER_MINUTE / 2) / WORDS_PER_MINUTE)
        }
    }
}

impl fmt::Display for ReadingTime {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnderOneMinute => f.write_str("Under 1 minute"),
            Self::Minutes(1) => f.write_str("About 1 minute"),
            Self::Minutes(minutes) => write!(f, "About {minutes} minutes"),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum CountError {
    #[error("This text is larger than 16 MB. Count a part of it.")]
    TooLong,
    #[error("Counting was stopped. Start again to see the numbers.")]
    Stopped,
}

/// Counts words, characters and lines.
///
/// A large text can take seconds, so do not call this on the interface thread.
/// `stop` is asked before every word and, in a text without spaces, before every
/// few hundred characters.
pub fn count_text(text: &str, stop: &dyn Fn() -> bool) -> Result<TextCount, CountError> {
    if text.len() > MAX_BYTES {
        return Err(CountError::TooLong);
    }
    let graphemes = GraphemeClusterSegmenter::new();
    let counter = WordCounter::new(stop);
    let (mut words, mut characters, mut line_count, mut english_words) = (0, 0, 0, 0);
    for line in lines(text) {
        line_count += 1;
        // The first boundary is the start of the text.
        characters += graphemes.segment_str(line.content).count() - 1;
        for token in line.content.split_whitespace() {
            if stop() {
                return Err(CountError::Stopped);
            }
            words += counter.count(token)?;
            english_words += usize::from(is_common_in_english(token));
        }
    }
    Ok(TextCount {
        words,
        characters,
        lines: line_count,
        reading_time: ReadingTime::of(words),
        looks_english: words > 0 && english_words * 20 >= words,
    })
}

fn is_common_in_english(token: &str) -> bool {
    let word = token.trim_matches(|c: char| !c.is_alphanumeric());
    COMMON_ENGLISH_WORDS
        .iter()
        .any(|common| common.eq_ignore_ascii_case(word))
}

struct WordCounter<'a> {
    links: LinkFinder,
    /// Also finds www.example.com. It would take ann.lee out of
    /// ann.lee@example.com, so it only gets what `links` left.
    links_without_scheme: LinkFinder,
    segmenter: WordSegmenterBorrowed<'static>,
    stop: &'a dyn Fn() -> bool,
}

impl<'a> WordCounter<'a> {
    fn new(stop: &'a dyn Fn() -> bool) -> Self {
        let mut links_without_scheme = LinkFinder::new();
        links_without_scheme
            .kinds(&[LinkKind::Url])
            .url_must_have_scheme(false);
        Self {
            links: LinkFinder::new(),
            links_without_scheme,
            segmenter: WordSegmenter::new_auto(Default::default()),
            stop,
        }
    }

    /// Counts the words between two spaces.
    fn count(&self, token: &str) -> Result<usize, CountError> {
        let mut words = 0;
        for span in self.links.spans(token) {
            if span.kind().is_some() {
                words += 1;
                continue;
            }
            for span in self.links_without_scheme.spans(span.as_str()) {
                words += match span.kind() {
                    Some(_) => 1,
                    None => self.count_without_links(span.as_str())?,
                };
            }
        }
        Ok(words)
    }

    fn count_without_links(&self, text: &str) -> Result<usize, CountError> {
        let mut words = 0;
        let mut after_word = false;
        let mut after_hyphen = false;
        for piece in split_long_runs(text) {
            if (self.stop)() {
                return Err(CountError::Stopped);
            }
            let mut start = 0;
            for end in self.segmenter.segment_str(piece).skip(1) {
                let segment = &piece[start..end];
                start = end;
                let word = is_word(segment);
                if word && !after_hyphen {
                    words += 1;
                }
                after_hyphen = after_word && matches!(segment, "-" | "\u{2010}" | "\u{2011}");
                after_word = word;
            }
        }
        Ok(words)
    }
}

/// Whether a segment has a letter or a number that is not part of an emoji,
/// such as 1️⃣ or ℹ️. The segmenter has its own answer to this, but in 2.4.0 it is
/// wrong for a word that ends in a combining mark, such as हिन्दी.
fn is_word(segment: &str) -> bool {
    let following = segment.chars().skip(1).chain([' ']);
    segment
        .chars()
        .zip(following)
        .any(|(c, next)| c.is_alphanumeric() && !matches!(next, '\u{fe0f}' | '\u{20e3}'))
}

/// Cuts Thai, Lao, Khmer and Myanmar text that goes on for 1,000 bytes without
/// a space, because the segmenter reads all of it before it finds a word and
/// could not be stopped. Such text is rare, and a cut can add one word.
fn split_long_runs(text: &str) -> impl Iterator<Item = &str> {
    let mut length = 0;
    text.split_inclusive(move |c| {
        let modeled = matches!(c,
            '\u{e00}'..='\u{eff}' | '\u{1000}'..='\u{109f}' | '\u{1780}'..='\u{17ff}'
            | '\u{a9e0}'..='\u{a9ff}' | '\u{aa60}'..='\u{aa7f}');
        length = if modeled { length + c.len_utf8() } else { 0 };
        let long = length > 1000;
        if long {
            length = 0;
        }
        long
    })
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;

    use proptest::prelude::*;

    use super::*;

    fn count(text: &str) -> TextCount {
        count_text(text, &|| false).unwrap()
    }

    fn numbers(text: &str) -> (usize, usize, usize) {
        let count = count(text);
        (count.words, count.characters, count.lines)
    }

    #[test]
    fn counts_the_examples() {
        let text = "Hi 👍🏽 it's a well-known café.\r\nBye";
        assert_eq!(numbers(text), (6, 31, 2));
        assert_eq!(count(text).reading_time.to_string(), "Under 1 minute");
        assert_eq!(count(&text.replace('\r', "")), count(text));

        assert_eq!(numbers("我喜欢读书"), (3, 5, 1));
        let links = "see https://example.com/a-b?x=1 or ann@example.com";
        assert_eq!(count(links).words, 4);
    }

    #[test]
    fn counts_lines_without_the_final_line_break() {
        assert_eq!(numbers(""), (0, 0, 0));
        assert_eq!(numbers("a"), (1, 1, 1));
        assert_eq!(numbers("a\r\n"), (1, 1, 1));
        assert_eq!(numbers("a\n\n"), (1, 1, 2));
        assert_eq!(numbers("\n"), (0, 0, 1));
        assert_eq!(numbers("a\n\nb"), (2, 2, 3));
    }

    #[test]
    fn counts_characters_as_a_person_sees_them() {
        assert_eq!(count("👨\u{200d}👩\u{200d}👧").characters, 1);
        assert_eq!(count("e\u{301}").characters, 1);
        assert_eq!(count("🇳🇴🇸🇪").characters, 2);
        assert_eq!(count(" a\t").characters, 3);
    }

    #[test]
    fn a_link_or_an_address_is_one_word() {
        for text in [
            "https://example.com/a-b?x=1&y=2#z",
            "(https://example.com/a_(b)).",
            "www.example.com/a-b/c",
            "<ann.lee+news@mail.example.com>",
            "ftp://example.com",
        ] {
            assert_eq!(count(text).words, 1, "{text}");
        }
        assert_eq!(count("ann@example.com,bo@example.com").words, 2);
        assert_eq!(count("看https://example.com/a").words, 2);
    }

    #[test]
    fn a_word_can_have_hyphens_and_numbers() {
        for text in [
            "state-of-the-art",
            "non\u{2011}breaking",
            "don’t",
            "3.14",
            "1,000",
            "-5",
            "2026",
            "½",
            "user_id",
            "end-",
        ] {
            assert_eq!(count(text).words, 1, "{text}");
        }
        assert_eq!(count("one - two").words, 2);
        assert_eq!(count("one--two").words, 2);
        assert_eq!(count("one–two").words, 2);
        assert_eq!(count("and/or").words, 2);
    }

    #[test]
    fn a_word_can_end_in_a_mark() {
        assert_eq!(count("cafe\u{301} cafe\u{301}, cafe\u{301}").words, 3);
        assert_eq!(count("हिन्दी भाषा").words, 2);
        assert_eq!(count("كِتَابٌ جَدِيدٌ").words, 2);
    }

    #[test]
    fn punctuation_and_emoji_alone_are_not_words() {
        for text in ["", "...", "- -- &", "👍🏽 🎉", "1️⃣2️⃣ #️⃣ ℹ️ 🅰️", "🇳🇴", "___"]
        {
            assert_eq!(count(text).words, 0, "{text}");
        }
        assert_eq!(count("great👍").words, 1);
    }

    #[test]
    fn finds_words_in_text_without_spaces() {
        assert_eq!(count("猫が好き").words, 3);
        assert_eq!(count("ฉันชอบกินข้าว").words, 4);
        let long = count(&"ฉันชอบกินข้าว".repeat(100)).words;
        assert!((400..=405).contains(&long), "{long}");
        assert_eq!(count(&"a".repeat(100_000)).words, 1);
    }

    #[test]
    fn estimates_the_reading_time() {
        let time = |words| ReadingTime::of(words).to_string();
        assert_eq!(time(0), "Under 1 minute");
        assert_eq!(time(237), "Under 1 minute");
        assert_eq!(time(238), "About 1 minute");
        assert_eq!(time(356), "About 1 minute");
        assert_eq!(time(357), "About 2 minutes");
        assert_eq!(time(2380), "About 10 minutes");
    }

    #[test]
    fn notices_that_a_text_is_not_english() {
        let looks_english = |text| count(text).looks_english;
        assert!(looks_english(
            "The boat left the harbor early, and nobody on it knew where they would sleep that night."
        ));
        assert!(!looks_english(
            "Le bateau a quitté le port très tôt, et personne à bord ne savait où dormir ce soir."
        ));
        assert!(!looks_english(
            "Das Boot verließ den Hafen früh, und niemand an Bord wusste, wo er schlafen sollte."
        ));
        assert!(!looks_english("我喜欢读书"));
        assert!(!looks_english(""));
    }

    #[test]
    fn stops_when_asked_and_has_a_limit() {
        let asked = Cell::new(0);
        let stop = || {
            asked.set(asked.get() + 1);
            asked.get() == 5
        };
        let links = "https://example.com ".repeat(10);
        // "I like eating rice" in Thai, which has no spaces between words.
        let thai = "ฉันชอบกินข้าว".repeat(1000);
        for text in ["a b c d e f", &links, &thai] {
            asked.set(0);
            assert_eq!(count_text(text, &stop), Err(CountError::Stopped));
            assert_eq!(asked.get(), 5);
        }

        let long = "a".repeat(MAX_BYTES + 1);
        assert_eq!(count_text(&long, &|| false), Err(CountError::TooLong));
    }

    proptest! {
        #[test]
        fn the_kind_of_line_break_does_not_matter(text in "[a-c é。,.\n-]{0,60}") {
            prop_assert_eq!(count(&text.replace('\n', "\r\n")), count(&text));
            prop_assert_eq!(count(&text.replace('\n', "\r")), count(&text));
        }

        #[test]
        fn plain_words_are_counted_exactly(words in prop::collection::vec("[a-z]{1,8}", 0..40)) {
            let text = words.join(" ");
            let count = count(&text);
            prop_assert_eq!(count.words, words.len());
            prop_assert_eq!(count.characters, text.len());
        }

        #[test]
        fn any_text_can_be_counted(text: String) {
            let count = count(&text);
            prop_assert!(count.words <= count.characters);
            prop_assert!(count.characters <= text.chars().count());
        }
    }
}
