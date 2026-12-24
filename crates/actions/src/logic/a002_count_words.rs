//! Action 2: Count words.

use std::borrow::Cow;
use std::fmt;
use std::net::Ipv4Addr;
use std::ops::Range;

use icu_segmenter::{
    GraphemeClusterSegmenter, GraphemeClusterSegmenterBorrowed, WordSegmenter,
    WordSegmenterBorrowed,
};
use linkify::{LinkFinder, LinkKind};
use unicode_normalization::char::is_combining_mark;

use super::a003_clean_up_spacing::lines;

/// An average for reading English silently, from Brysbaert, "How many words do
/// we read per minute?", 2019.
pub const WORDS_PER_MINUTE: usize = 238;

/// The longest text that is counted, in UTF-8 bytes.
pub const MAX_BYTES: usize = 16 * 1024 * 1024;

/// Words that are common in English and rare in other languages. Some are missing
/// because they are not: "are" is also Romanian, "have" is Danish, "but" is
/// French, "of" and "want" are Dutch, "any" is Catalan, "need" is Estonian,
/// "these" is German and "than" is Vietnamese.
#[rustfmt::skip]
const ENGLISH_WORDS: [&str; 89] = [
    "the", "and", "that", "with", "this", "you", "your", "from", "they", "which", "would", "there",
    "what", "it's", "it’s", "she", "his", "him", "our", "their", "them", "those", "were",
    "being", "does", "did", "don't", "don’t", "didn't", "didn’t", "can't", "can’t", "could",
    "should", "because", "if", "when", "where", "who", "how", "why", "then", "while",
    "about", "after", "again", "before", "between", "through", "without", "around", "until", "into",
    "out", "every", "each", "another", "both", "only", "other", "some", "many", "much", "very",
    "now", "today", "tomorrow", "yesterday", "always", "never", "nothing", "something", "nobody",
    "everyone", "people", "things", "think", "know", "make", "going", "went",
    "said", "work", "please", "thanks", "new", "good", "outside", "early",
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
    /// A short sentence of English can miss this, and an English title in
    /// another language can pass it.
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
/// `stop` is asked before every word and, in a text without spaces, every few
/// thousand words or, for scripts that a slow model reads, every few hundred
/// characters. Only the search for links reads one long word without asking,
/// which takes about a second for 16 MB.
pub fn count_text(text: &str, stop: &dyn Fn() -> bool) -> Result<TextCount, CountError> {
    if text.len() > MAX_BYTES {
        return Err(CountError::TooLong);
    }
    let counter = WordCounter::new(stop);
    let (mut words, mut characters, mut line_count, mut english_words) = (0, 0, 0, 0);
    for line in lines(text) {
        line_count += 1;
        // The first boundary is the start of the text.
        let mut boundaries = counter.characters.segment_str(line.content).skip(1);
        loop {
            let found = boundaries.by_ref().take(10_000).count();
            characters += found;
            if found < 10_000 {
                break;
            }
            if stop() {
                return Err(CountError::Stopped);
            }
        }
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
    ENGLISH_WORDS
        .iter()
        .any(|common| common.eq_ignore_ascii_case(word))
}

struct WordCounter<'a> {
    links: LinkFinder,
    /// Also finds www.example.com. It would take ann.lee out of
    /// ann.lee@example.com, so it only gets what `links` left.
    links_without_scheme: LinkFinder,
    segmenter: WordSegmenterBorrowed<'static>,
    characters: GraphemeClusterSegmenterBorrowed<'static>,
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
            characters: GraphemeClusterSegmenter::new(),
            stop,
        }
    }

    fn go_on(&self) -> Result<(), CountError> {
        if (self.stop)() {
            Err(CountError::Stopped)
        } else {
            Ok(())
        }
    }

    /// Counts the words between two spaces.
    fn count(&self, token: &str) -> Result<usize, CountError> {
        let mut words = 0;
        let mut position = 0;
        for link in self.links_in(token)? {
            self.go_on()?;
            words += 1 + self.count_without_links(&token[position..link.start])?;
            position = link.end;
        }
        words += self.count_without_links(&token[position..])?;
        // Such a digit is a word only if there is nothing that it belongs to.
        if words == 0 && token.contains(|c: char| is_raised(c) && c.is_numeric()) {
            words = 1;
        }
        Ok(words)
    }

    /// The links and addresses in a text without spaces, in order.
    fn links_in(&self, token: &str) -> Result<Vec<Range<usize>>, CountError> {
        let mut links: Vec<Range<usize>> = Vec::new();
        if !token.contains(['.', ':', '@']) {
            return Ok(links);
        }
        let mut add = |kind: Option<&LinkKind>, start: usize, end: usize| {
            let last_end = links.last().map_or(0, |link| link.end);
            if let Some(kind) = kind
                && start >= last_end
            {
                let mail = *kind == LinkKind::Email;
                let link = whole_link(token, last_end, start..end, mail);
                links.push(link);
            }
        };
        for part in parts_with_links(token) {
            self.go_on()?;
            // Behind http, https, ftp and ssh the finder refuses a host such as
            // пример.рф. In capitals it does not know them and takes any host.
            // It still refuses ann@пример.рф, which counts as two words. It also
            // knows no # directly behind a host, but it knows a ? there.
            let text = token[part.clone()].to_ascii_uppercase().replace('#', "?");
            for span in self.links.spans(&text) {
                let start = part.start + span.start();
                if span.kind().is_some() {
                    add(span.kind(), start, part.start + span.end());
                    continue;
                }
                let text = without_endless_hosts(span.as_str());
                for span in self.links_without_scheme.spans(&text) {
                    add(span.kind(), start + span.start(), start + span.end());
                }
            }
        }
        Ok(links)
    }

    fn count_without_links(&self, text: &str) -> Result<usize, CountError> {
        let mut words = 0;
        // The last letter or digit of a word, if only raised digits and such
        // vowel signs as described below follow it.
        let mut word_end = None;
        let mut after_sign = false;
        let mut after_hyphen = false;
        let mut characters = self.characters.segment_str(text);
        let mut character_start = 0;
        let mut piece_start = 0;
        for piece in split_long_runs(text) {
            self.go_on()?;
            let mut start = 0;
            for (index, end) in self.segmenter.segment_str(piece).enumerate().skip(1) {
                if index % 4096 == 0 {
                    self.go_on()?;
                }
                let segment = &piece[start..end];
                let segment_start = piece_start + start;
                start = end;
                // The segmenter cuts between a letter and a vowel sign of
                // another script, but a word cannot start inside a character.
                // Two ASCII characters never form one, and most text is ASCII.
                if word_end.is_some()
                    && !text.as_bytes()[segment_start - 1..=segment_start].is_ascii()
                {
                    while character_start < segment_start {
                        character_start = characters.next().unwrap_or(text.len());
                    }
                    if character_start > segment_start {
                        after_sign = true;
                        continue;
                    }
                }
                if segment.starts_with(is_raised)
                    || word_end.is_some() && segment.starts_with(is_fraction)
                {
                    after_sign = word_end.is_some();
                    continue;
                }
                let word = is_word(segment);
                let same_word =
                    after_hyphen || after_sign && word_end.is_some_and(|c| self.joins(c, segment));
                if word && !same_word {
                    words += 1;
                }
                after_hyphen =
                    word_end.is_some() && matches!(segment, "-" | "\u{2010}" | "\u{2011}");
                after_sign = word && segment.starts_with(is_fraction);
                word_end = segment.chars().rfind(|c| word && c.is_alphanumeric());
            }
            piece_start += piece.len();
        }
        Ok(words)
    }

    /// Whether a letter or digit and a segment would be one word if nothing stood
    /// between them, as in H₂O. In 书¹然 they would not.
    fn joins(&self, before: char, segment: &str) -> bool {
        let before = if is_fraction(before) { '1' } else { before };
        let pair = String::from_iter([before].into_iter().chain(segment.chars().next()));
        self.segmenter.segment_str(&pair).count() == 2
    }
}

/// A digit or a sign above or below the line, as in m², 10⁻³, CO₂ and footnote¹.
/// The segmenter cuts before and after each of them.
fn is_raised(c: char) -> bool {
    matches!(c, '¹' | '²' | '³' | '\u{2070}' | '\u{2074}'..='\u{207e}' | '\u{2080}'..='\u{208e}')
}

/// A fraction such as ½, which belongs to a number directly before it.
fn is_fraction(c: char) -> bool {
    matches!(c, '¼' | '½' | '¾' | '\u{2150}'..='\u{215f}' | '\u{2189}')
}

/// Adds the `mailto:` before an address with what follows it, and the 's in
/// "example.com's", which the finder leaves out. `from` is where the text before
/// the link starts.
fn whole_link(text: &str, from: usize, link: Range<usize>, mail: bool) -> Range<usize> {
    const MAILTO: &str = "mailto:";
    let Range { mut start, mut end } = link;
    let before = &text.as_bytes()[from..start];
    if mail
        && before.len() >= MAILTO.len()
        && before[before.len() - MAILTO.len()..].eq_ignore_ascii_case(MAILTO.as_bytes())
    {
        start -= MAILTO.len();
        if text[end..].starts_with('?') {
            end += text[end..]
                .find(|c: char| !c.is_ascii_graphic() || matches!(c, '"' | '<' | '>'))
                .unwrap_or(text.len() - end);
        }
    }
    if let Some(after) = text[end..].strip_prefix("'s")
        && !after.starts_with(char::is_alphanumeric)
    {
        end += 2;
    }
    start..end
}

/// Cuts a text without spaces where a link has to end, because the finder takes
/// every character outside ASCII for a part of it.
///
/// Sentence punctuation ends any link. A Chinese or other letter that needs no
/// space before it ends a link only directly behind a name such as example.com,
/// a port, localhost or an IP address, because it can be part of a path or of
/// another name. The same letter can stand right before a link that has no
/// scheme.
fn parts_with_links(text: &str) -> Vec<Range<usize>> {
    let mut parts = Vec::new();
    let mut start = 0;
    // The start of the part of a host name behind its last dot, such as com.
    let mut label = None;
    // The start of the host behind a scheme. A colon ends it, and then there is a
    // port or a password.
    let mut host = None;
    let mut port = None;
    let mut after_scheme = false;
    let mut after_host = false;
    let mut in_path = false;
    let mut previous = ' ';
    for (index, c) in text.char_indices() {
        let host_ends =
            label.is_some_and(|label| index >= label + 2) || port.is_some_and(|port| index > port);
        let ends = ends_link(c)
            || !in_path
                && !can_follow_host(c)
                && (host_ends
                    || host.is_some_and(|host| c.is_ascii() || has_no_domain(&text[host..index])));
        let begins = !in_path
            && !after_scheme
            && c.is_ascii_alphanumeric()
            && is_written_without_spaces(previous);
        if ends || begins {
            parts.push(start..index);
            start = index;
            (label, host, port) = (None, None, None);
            (after_scheme, after_host, in_path) = (false, false, false);
        } else {
            let scheme_ends = c == '/' && text[..index].ends_with(":/");
            after_host |= host_ends;
            in_path |= matches!(c, '/' | '?' | '#') && (after_scheme || after_host);
            after_scheme |= scheme_ends;
            port = match c {
                ':' if host.is_some() || host_ends => Some(index + 1),
                _ if c.is_ascii_digit() => port,
                _ => None,
            };
            host = match c {
                '/' if scheme_ends => Some(index + 1),
                '@' if after_scheme => Some(index + 1),
                ':' => None,
                _ => host,
            };
        }
        label = match c {
            '.' => Some(index + 1),
            _ if c.is_ascii_alphabetic() => label,
            _ => None,
        };
        previous = c;
    }
    parts.push(start..text.len());
    parts
}

/// Ends a host at every colon and bracket if it has more than eleven. Behind a
/// host without a scheme only an address and a port can follow, as in the log of
/// a mail server: mail.example.com[2001:db8:1:2:3:4:5:6]:25: has eleven.
///
/// The finder reads on behind each of them and starts again at the next name.
/// For one long line of readings such as 0.5:1.5:2.5 that would take minutes.
/// None of the new characters can be in a host, and in a path they mean the same
/// to the finder as the old ones. There it looks for pairs, so if only one
/// bracket of a pair is in such a run, the other one has to change too.
fn without_endless_hosts(text: &str) -> Cow<'_, str> {
    let is_endless = |run: &str| run.matches([':', '[', ']']).nth(11).is_some();
    let runs = || text.split_inclusive(|c| !can_be_in_host(c));
    if !runs().any(is_endless) {
        return Cow::Borrowed(text);
    }
    let with_braces = |run: &str| run.replace('[', "{").replace(']', "}");
    let changed = runs().map(|run| {
        if is_endless(run) {
            Cow::Owned(with_braces(run).replace(':', ";"))
        } else if has_only_pairs(run) {
            Cow::Borrowed(run)
        } else {
            Cow::Owned(with_braces(run))
        }
    });
    Cow::Owned(changed.collect())
}

/// Whether every bracket has its other half in the same text.
fn has_only_pairs(text: &str) -> bool {
    let mut open = 0_usize;
    for bracket in text.matches(['[', ']']) {
        if bracket == "[" {
            open += 1;
        } else if open == 0 {
            return false;
        } else {
            open -= 1;
        }
    }
    open == 0
}

/// What the finder accepts in a host with a port, also in an IPv6 address.
fn can_be_in_host(c: char) -> bool {
    !c.is_ascii() || c.is_ascii_alphanumeric() || matches!(c, '-' | '.' | ':' | '[' | ']' | '%')
}

/// Whether this is a complete host without a domain such as com.
fn has_no_domain(host: &str) -> bool {
    host.eq_ignore_ascii_case("localhost") || host.parse::<Ipv4Addr>().is_ok()
}

/// Punctuation that ends a link. The marks in L’Équipe, 达·芬奇 and
/// Michelson–Morley are missing, because they are part of real addresses.
fn ends_link(c: char) -> bool {
    matches!(c,
        '\u{2014}' | '\u{2015}' // em-dash-ok, this is about the character
        | '…' | '“' | '”' | '„' | '‟' | '«' | '»' | '‹' | '›'
        | '،' | '؛' | '؟' | '۔' | '।' | '॥'
        | '、' | '。' | '〈'..='】' | '〔'..='〛'
        | '！' | '（' | '）' | '，' | '．' | '：' | '；' | '？' | '［' | '］' | '｛' | '｝'
        | '｡'..='､')
}

/// The finder takes none of "https://example.com,then" for a link, so a comma and
/// the like cannot follow either.
fn can_follow_host(c: char) -> bool {
    c.is_ascii() && !matches!(c, '\'' | ',' | ';' | '(' | ')' | '!' | '*')
        || matches!(c, '‘' | '’')
        || !is_written_without_spaces(c) && (c.is_alphanumeric() || is_combining_mark(c))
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

/// Thai, Lao, Khmer and Myanmar letters.
fn is_read_by_model(c: char) -> bool {
    matches!(c,
        '\u{e00}'..='\u{eff}' | '\u{1000}'..='\u{109f}' | '\u{1780}'..='\u{17ff}'
        | '\u{a9e0}'..='\u{a9ff}' | '\u{aa60}'..='\u{aa7f}')
}

/// The same, and Chinese and Japanese ones.
fn is_written_without_spaces(c: char) -> bool {
    is_read_by_model(c)
        || matches!(c,
            '\u{3040}'..='\u{30ff}' | '\u{3400}'..='\u{4dbf}' | '\u{4e00}'..='\u{9fff}'
            | '\u{f900}'..='\u{faff}' | '\u{20000}'..='\u{3ffff}')
}

/// Cuts text that goes on without spaces and punctuation, because the segmenter
/// reads all of it before it finds a word and could not be stopped. The model
/// for Thai and others is slow, so there 1,000 bytes are enough. Such text is
/// rare, and a cut can add one word.
fn split_long_runs(text: &str) -> impl Iterator<Item = &str> {
    let mut length = 0;
    text.split_inclusive(move |c| {
        if !is_written_without_spaces(c) {
            length = 0;
            return false;
        }
        length += c.len_utf8();
        let long = length > if is_read_by_model(c) { 1000 } else { 30_000 };
        if long {
            length = 0;
        }
        long
    })
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;
    use std::sync::mpsc;
    use std::thread;
    use std::time::Duration;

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
        for text in [
            "ann@example.com,bo@example.com",
            "https://a.example,https://b.example",
            "https://example.com,then",
            "https://example.com(then",
            "**https://example.com**;then",
        ] {
            assert_eq!(count(text).words, 2, "{text}");
        }
        assert_eq!(count("看https://example.com/a").words, 2);
        assert_eq!(count("https://user@example.com:80/a?b#c").words, 1);
        for text in [
            "mailto:ann@example.com",
            "Mailto:ann@example.com?subject=Hello%20there&cc=bo@example.com",
            "https://例え.jp/パス",
            "https://bücher.example/ä",
            "https://ja.wikipedia.org/wiki/HTTP入門",
            "https://zh.wikipedia.org/wiki/列奥纳多·达·芬奇",
            "https://en.wikipedia.org/wiki/Michelson–Morley_experiment",
            "https://web.archive.org/web/2020/https://example.com",
            "https://ja.wikipedia.org/wiki/Node.js入門",
            "ja.wikipedia.org/wiki/Node.js入門",
            "https://example.com#pricing",
            "https://example.com:80#a-b",
            "example.com#a-b",
            "http://localhost#a-b",
            "https://東京2020.example",
            "https://a.x例.example",
            "https://www.7東京.example",
            "https://user:pa!ss@example.com/a-b",
            "https://user:pa,ss@127.0.0.1:80/a-b",
            "http://[::1]:3000/a-b",
        ] {
            assert_eq!(count(text).words, 1, "{text}");
        }
        assert_eq!(count("mailto:ann@example.com,bo@example.com").words, 2);
        assert_eq!(
            count("example.com's page, https://example.com's page").words,
            4
        );
    }

    #[test]
    fn a_link_can_have_a_domain_in_any_script() {
        for text in [
            "https://пример.рф",
            "https://пример.рф/путь/a-b?x=1",
            "http://例子.中国/路",
            "https://उदाहरण.भारत",
            "https://xn--e1afmkfd.xn--p1ai/a-b",
            "ftp://пример.рф:21/путь",
            "(https://пример.рф).",
        ] {
            assert_eq!(count(text).words, 1, "{text}");
        }
        for text in [
            "https://пример.рф,https://пример.рф",
            "https://пример.рф!Да",
            "https://例子.中国，好",
            "看https://例子.中国/路",
        ] {
            assert_eq!(count(text).words, 2, "{text}");
        }
    }

    #[test]
    fn a_link_ends_behind_a_port_or_a_host_without_a_domain() {
        let after = "然后点击下载按钮";
        for link in [
            "http://localhost:3000",
            "http://localhost",
            "http://192.168.1.1",
            "http://192.168.1.1:8080",
            "http://admin@192.168.1.1",
            "https://user:pass@example.com:8080",
            "https://пример.рф:8080",
            "https://example.com:8080",
            "example.com:8080",
        ] {
            let with_spaces = count(&format!("打开 {link} {after}")).words;
            let text = format!("打开{link}{after}");
            assert_eq!(count(&text).words, with_spaces, "{text}");
            assert_eq!(count(&format!("{link},then")).words, 2, "{link}");
        }
    }

    #[test]
    fn a_link_without_a_scheme_can_have_colons_and_brackets() {
        let long = "example.com:80/".to_owned() + &"a:b[c-d]".repeat(100);
        for text in [
            "main.rs:42:10",
            "example.com:80/a:b[c-d]",
            &long,
            "example.com/x?a[b_c][d][e][f][g][h][i]=1-2",
            "example.com/[b/c]:1:2:3:4:5:6:7:8:9:10:11:12-x",
            "example.com/[1:2:3:4:5:6:7:8:9:10:11:12/b-c]-x",
            "example.com/[b/]a[/c]:1:2:3:4:5:6:7:8:9:10:11:12-x",
            "mail.example.com[2001:db8:1:2:3:4:5:6]:25",
            "mail.example.com[2001:db8:1:2:3:4:5:6]:25:",
            "mail.example.com[2001:db8::1]:25/[a/b]:1:2:3:4:5:6:7:8:9:10:11:12-x",
        ] {
            assert_eq!(count(text).words, 1, "{text}");
        }
    }

    /// The finder of links would read the rest of such a text again behind every
    /// colon or bracket, which takes minutes for each of these.
    #[test]
    fn a_long_text_of_names_and_colons_does_not_hang() {
        for (start, unit, words) in [
            ("", "0.5:1.5:", 2),
            ("", "1.2.3.4:80:", 2),
            ("", "a.b:80", 1),
            ("", "a.1[1]", 3),
            ("", "a.1[%]", 2),
            ("1a://", "0.5:1.5:", 2),
            ("a.com_/", "0.5:1.5:", 2),
            ("", "用户.a:", 2),
            ("", "a-b.1:", 2),
        ] {
            let units = 500_000 / unit.len();
            let text = start.to_owned() + &unit.repeat(units);
            let (send, receive) = mpsc::channel();
            thread::spawn(move || send.send(count(&text).words));
            let found = receive.recv_timeout(Duration::from_secs(60));
            let found = found.unwrap_or_else(|_| panic!("{start}{unit} takes too long"));
            assert!(found.abs_diff(units * words) < 3, "{start}{unit} {found}");
        }
    }

    #[test]
    fn a_link_does_not_swallow_the_text_after_it() {
        let after = "然后点击下载按钮";
        let with_spaces = count(&format!("请访问 https://example.com {after}")).words;
        for text in [
            format!("请访问https://example.com，{after}"),
            format!("请访问https://example.com/a，{after}"),
            format!("请访问https://example.com{after}"),
            format!("请访问https://example.com:80/（{after}）"),
            format!("请访问example.com{after}"),
            format!("请访问ann@example.com{after}"),
        ] {
            assert_eq!(count(&text).words, with_spaces, "{text}");
        }
        assert_eq!(count("使用Node.js开发").words, 3);
        assert_eq!(
            count("https://a.example、https://b.example和https://c.example").words,
            4
        );
        // The Japanese letters could be the path, but not those after the point.
        assert_eq!(
            count("詳細はhttps://example.com/を見て。ありがとう").words,
            count("詳細は https://example.com/ ありがとう").words
        );

        let em_dash = "\u{2014}"; // em-dash-ok, it is what is tested
        for mark in [em_dash, "…", "–", "→", "”"] {
            let text = format!("Open https://example.com{mark}then sign in");
            assert_eq!(count(&text).words, 5, "{text}");
        }
        let text = format!("Open https://example.com/a{em_dash}then sign in");
        assert_eq!(count(&text).words, 5);
    }

    #[test]
    fn a_raised_digit_or_a_fraction_belongs_to_the_word_before_it() {
        for (text, words) in [
            ("CO₂ levels in H₂O rise by 5 m²", 8),
            ("the area is 25 km² (10 mi²)", 7),
            ("A footnote¹ and another².¹²", 4),
            ("¹See page 4", 3),
            ("10⁻³ x² SO₄²⁻", 3),
            ("3½ cups", 2),
            ("3½kg", 1),
            ("½kg", 1),
            ("2 ½ cups", 3),
            ("½–¾", 2),
            ("CO₂-neutral", 1),
            ("m²/h", 2),
            ("² ¹", 2),
            ("读书¹然后", 2),
            ("①打开②关闭", 4),
            ("cafe\u{301}²x", 1),
        ] {
            assert_eq!(count(text).words, words, "{text}");
        }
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
    fn a_word_does_not_start_inside_a_character() {
        for text in [
            "a\u{e34}",
            "a\u{e33}",
            "A\u{16ff0}",
            "a\u{11722}",
            "a\u{1a60}\u{a3e}",
            "书\u{e34}",
            "\u{d4e}书",
            "\u{d4e}-\u{a3e}",
            "\u{d4e}.\u{e34}",
        ] {
            assert_eq!(numbers(text), (1, 1, 1), "{text:?}");
        }
        assert_eq!(numbers("a\u{e34}b"), (1, 2, 1));
        assert_eq!(numbers("书\u{e34}然"), (2, 2, 1));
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
        for text in [
            "He was tired but went to work anyway, because nobody else could open his shop on a Sunday morning.",
            "Please call me back when you can.",
            "Dinner is at seven, so bring some wine.",
        ] {
            assert!(looks_english(text), "{text}");
        }
        for text in [
            "Ana are mere și pere.",
            "Jeg vil gerne have en kop kaffe.",
            "¿Has visto mi libro?",
            "Il but un verre d’eau et sortit.",
            "Is het hier warm of koud?",
            "To jest mój dom, a my tam mieszkamy.",
            "Die IT hat heute frei.",
            "Ik blijf thuis, want het regent.",
            "Hij kwam niet, want hij was ziek.",
            "Need on head lapsed.",
            "Die These ist umstritten.",
            "Than đá là nguồn năng lượng chính.",
        ] {
            assert!(!looks_english(text), "{text}");
        }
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

        // "I like reading" in Chinese, one word with many parts, and one that is long.
        for text in [
            "我喜欢读书".repeat(20_000),
            "a-".repeat(20_000),
            "a".repeat(50_000),
        ] {
            asked.set(0);
            assert_eq!(count_text(&text, &stop), Err(CountError::Stopped));
        }

        let long = "a".repeat(MAX_BYTES + 1);
        assert_eq!(count_text(&long, &|| false), Err(CountError::TooLong));
    }

    #[test]
    fn asks_to_stop_inside_one_long_word_and_inside_long_chinese_text() {
        let asked = |text: &str| {
            let asked = Cell::new(0);
            count_text(text, &|| {
                asked.set(asked.get() + 1);
                false
            })
            .unwrap();
            asked.get()
        };
        // Counting the 40,000 characters of each asks 4 times. The start of the
        // word and of every piece asks too, but that alone does not reach 10.
        let one_word = "a-".repeat(20_000);
        let chinese = "我喜欢读书".repeat(8000);
        for text in [&one_word, &chinese] {
            assert!(asked(text) > 10);
        }
        // Looking for links asks at every place where one has to end.
        assert!(asked(&("。".repeat(20_000) + "a.b")) > 20_000);

        // The segmenter reads such a run to its end before it finds a word.
        for (text, longest) in [(chinese, 30_000), ("ฉันชอบกินข้าว".repeat(1000), 1000)]
        {
            let pieces: Vec<_> = split_long_runs(&text).collect();
            assert_eq!(pieces.concat(), text);
            assert!(pieces.iter().all(|piece| piece.len() <= longest + 3));
        }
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
        fn any_text_can_be_counted(
            text in prop_oneof![any::<String>(), "[a-c.:/@?#'s书と。，²½ₙ\u{301}–-]{0,40}", "(mailto:|https?://|a@b\\.co|c\\.co|рф|localhost|:80|书|，|\\?|'s|²){0,12}", "[a书กक\u{e33}\u{e34}\u{a3e}\u{d4e}\u{1a60}\u{11722}\u{16ff0}\u{200d}²-]{0,12}"],
        ) {
            let count = count(&text);
            prop_assert!(count.words <= count.characters);
            prop_assert!(count.characters <= text.chars().count());
        }
    }
}
