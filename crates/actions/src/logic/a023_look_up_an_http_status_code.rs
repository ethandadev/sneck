//! Action 23: Look up an HTTP status code.

use std::fmt;

pub use codes::{CODES, REGISTRY_DATE};

use super::a022_convert_number_bases::is_hidden;

mod codes;

/// In characters. Longer text is no search, but something that was copied.
const LONGEST: usize = 200;

/// One entry. The name is the current one, without remarks of the registry.
#[derive(Debug, PartialEq, Eq)]
pub struct StatusCode {
    pub code: u16,
    pub name: &'static str,
    pub older_names: &'static [&'static str],
    pub standing: Standing,
    pub meaning: &'static str,
    /// Only for client and server errors.
    pub usual_cause: Option<&'static str>,
    /// How it differs from codes that are easy to mix up with it.
    pub comparison: Option<&'static str>,
    pub source: &'static str,
    search_words: &'static [&'static str],
}

/// What the registry says about a code. The text is what a person sees.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Standing {
    Registered,
    Temporary { expires: &'static str },
    Obsolete,
    Unused,
    Unofficial { used_by: &'static str },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Class {
    Informational,
    Success,
    Redirection,
    ClientError,
    ServerError,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Lookup {
    /// The best match first, never empty.
    Found(Vec<&'static StatusCode>),
    Unregistered(Unregistered),
}

/// A code from 100 to 599 that nobody has registered.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Unregistered {
    pub code: u16,
    /// The first code of the class, which RFC 9110 section 15 tells clients to
    /// use in its place.
    pub treated_like: &'static StatusCode,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum StatusError {
    #[error("Type a code such as 404, or words such as not found")]
    Empty,
    #[error("HTTP status codes go from 100 to 599")]
    NotHttp,
    #[error("No known code starts with {digits}. Type all three digits to check one code")]
    NoCodeStartsWith { digits: String },
    #[error("No status code matches this. Try a code such as 404, or other words")]
    NoMatch,
}

impl StatusCode {
    pub fn class(&self) -> Class {
        class(self.code)
    }
}

fn class(code: u16) -> Class {
    match code {
        ..200 => Class::Informational,
        200..300 => Class::Success,
        300..400 => Class::Redirection,
        400..500 => Class::ClientError,
        500.. => Class::ServerError,
    }
}

impl fmt::Display for Class {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Informational => "Informational",
            Self::Success => "Success",
            Self::Redirection => "Redirection",
            Self::ClientError => "Client error",
            Self::ServerError => "Server error",
        })
    }
}

impl fmt::Display for Standing {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Registered => f.write_str("Registered"),
            Self::Temporary { expires } => write!(f, "Temporary, expires on {expires}"),
            Self::Obsolete => f.write_str("Obsolete"),
            Self::Unused => f.write_str("Unused"),
            Self::Unofficial { used_by } => write!(f, "Unofficial, used by {used_by}"),
        }
    }
}

impl fmt::Display for Unregistered {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{} is not registered. Clients treat it like {} {}",
            self.code, self.treated_like.code, self.treated_like.name
        )
    }
}

/// Finds codes by their first digits, or by words from their name, an older name
/// or what they are about. Letter case, spaces and punctuation do not matter. In
/// text with whole codes, such as `HTTP/1.1 404 Not Found`, only those count.
pub fn look_up(text: &str) -> Result<Lookup, StatusError> {
    let text = text.trim_matches(is_hidden);
    if text.is_empty() {
        return Err(StatusError::Empty);
    }
    if text.chars().nth(LONGEST).is_some() {
        return Err(StatusError::NoMatch);
    }
    if text.bytes().all(|byte| byte.is_ascii_digit()) {
        return look_up_digits(text);
    }

    let codes: Vec<&str> = text
        .split(|character: char| !character.is_alphanumeric())
        .filter_map(code_digits)
        .collect();
    if let Some(first) = codes.first() {
        let mut found = Vec::new();
        for entry in codes.iter().flat_map(|digits| starting_with(digits)) {
            if !found.contains(&entry) {
                found.push(entry);
            }
        }
        return if found.is_empty() {
            look_up_digits(first)
        } else {
            Ok(Lookup::Found(found))
        };
    }

    let query = squeeze(text);
    if query.is_empty() {
        return Err(StatusError::NoMatch);
    }
    let mut found: Vec<(Rank, &StatusCode)> = CODES
        .iter()
        .filter_map(|entry| Some((rank(entry, &query)?, entry)))
        .collect();
    if found.is_empty() {
        return Err(StatusError::NoMatch);
    }
    found.sort_by_key(|(rank, entry)| {
        let unofficial = matches!(entry.standing, Standing::Unofficial { .. });
        (*rank, unofficial, entry.code)
    });
    Ok(Lookup::Found(
        found.into_iter().map(|(_, entry)| entry).collect(),
    ))
}

/// The digits of a word that is a whole code, or one with an x for each digit
/// that can be any, such as 5xx.
fn code_digits(word: &str) -> Option<&str> {
    let digits = word.trim_end_matches(['x', 'X']);
    let is_code =
        word.len() == 3 && !digits.is_empty() && digits.bytes().all(|digit| digit.is_ascii_digit());
    is_code.then_some(digits)
}

fn starting_with(digits: &str) -> impl Iterator<Item = &'static StatusCode> {
    CODES
        .iter()
        .filter(move |entry| entry.code.to_string().starts_with(digits))
}

fn look_up_digits(digits: &str) -> Result<Lookup, StatusError> {
    if digits.len() > 3 || !digits.starts_with(['1', '2', '3', '4', '5']) {
        return Err(StatusError::NotHttp);
    }
    let found: Vec<&StatusCode> = starting_with(digits).collect();
    if !found.is_empty() {
        return Ok(Lookup::Found(found));
    }
    let code = digits.parse().ok().filter(|_| digits.len() == 3);
    let unregistered = code.and_then(|code: u16| {
        let first = code / 100 * 100;
        let treated_like = CODES.iter().find(|entry| entry.code == first)?;
        Some(Unregistered { code, treated_like })
    });
    unregistered
        .map(Lookup::Unregistered)
        .ok_or_else(|| StatusError::NoCodeStartsWith {
            digits: digits.to_owned(),
        })
}

/// How well an entry matches, best first.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Rank {
    WholeName,
    Words,
    /// The start of a search word, while a person is still typing.
    StartOfSearchWord,
}

fn rank(entry: &StatusCode, query: &str) -> Option<Rank> {
    let code = entry.code.to_string();
    let mut names = std::iter::once(&entry.name).chain(entry.older_names);
    if names.clone().any(|name| {
        let name = squeeze(name);
        // Written together, as in 404NotFound.
        name == query || query.strip_prefix(&code) == Some(&name)
    }) {
        return Some(Rank::WholeName);
    }
    let mut words = entry.search_words.iter();
    if names.any(|name| has_words(name, query)) || words.clone().any(|word| squeeze(word) == query)
    {
        return Some(Rank::Words);
    }
    words
        .any(|word| has_words(word, query))
        .then_some(Rank::StartOfSearchWord)
}

/// Whether `query` continues from the start of any word in `text`.
fn has_words(text: &str, query: &str) -> bool {
    let mut starts = text
        .char_indices()
        .filter(|(at, _)| *at == 0 || text[..*at].ends_with([' ', '-']));
    starts.any(|(at, _)| squeeze(&text[at..]).starts_with(query))
}

/// Lower case letters and digits only.
fn squeeze(text: &str) -> String {
    text.chars()
        .filter(|character| character.is_alphanumeric())
        .flat_map(char::to_lowercase)
        .collect()
}

#[cfg(test)]
mod tests {
    use proptest::prelude::*;

    use super::*;

    fn found(text: &str) -> Vec<&'static StatusCode> {
        match look_up(text) {
            Ok(Lookup::Found(found)) => found,
            other => panic!("{text}: {other:?}"),
        }
    }

    fn codes(text: &str) -> Vec<u16> {
        found(text).iter().map(|entry| entry.code).collect()
    }

    fn entry(code: u16) -> &'static StatusCode {
        found(&code.to_string())[0]
    }

    #[test]
    fn the_example_in_the_spec() {
        let first = found("unprocessable entity")[0];
        assert_eq!(first.code, 422);
        assert_eq!(first.name, "Unprocessable Content");
        assert_eq!(first.class().to_string(), "Client error");
        assert_eq!(first.older_names, ["Unprocessable Entity"]);
        assert!(!first.meaning.is_empty());
        assert!(first.usual_cause.is_some());
        assert_eq!(first.source, "RFC 9110 section 15.5.21");
        assert_eq!(found("422"), [first]);

        let timeouts = found("timeout");
        let codes: Vec<u16> = timeouts.iter().map(|entry| entry.code).collect();
        assert_eq!(codes, [408, 504, 522, 524]);
        for (entry, unofficial) in timeouts.iter().zip([false, false, true, true]) {
            assert_eq!(
                matches!(entry.standing, Standing::Unofficial { .. }),
                unofficial
            );
        }
    }

    #[test]
    fn older_names_find_the_current_entry() {
        for (name, code) in [
            ("Payload Too Large", 413),
            ("Request Entity Too Large", 413),
            ("Request-URI Too Long", 414),
            ("Requested Range Not Satisfiable", 416),
            ("Unprocessable Entity", 422),
            ("Moved Temporarily", 302),
        ] {
            assert_eq!(codes(name)[0], code, "{name}");
        }
    }

    #[test]
    fn letter_case_spaces_and_hyphens_do_not_matter() {
        for text in [
            "Not Found",
            "NOT-FOUND",
            "notfound",
            "  not  found ",
            "not_found",
        ] {
            assert_eq!(codes(text)[0], 404, "{text}");
        }
        assert_eq!(codes("requesturi toolong")[0], 414);
        assert_eq!(codes("non authoritative"), [203]);
        assert_eq!(codes("multistatus"), [207]);
        assert_eq!(codes("404 Not Found"), [404]);
        assert_eq!(codes("404NotFound"), [404]);
        assert_eq!(codes("422 unprocessable entity"), [422]);
    }

    #[test]
    fn a_code_is_found_among_other_words() {
        for text in [
            "404 error",
            "error 404",
            "HTTP 404",
            "status code 404",
            "404:",
            "404 not",
            "404-not-found",
            "http 404 not found",
            "HTTP/1.1 404 Not Found",
            "HTTP/2 404",
            "< HTTP/2 404 \r",
            "\u{feff}404",
            "404.0",
            "GET /page 404 612",
        ] {
            assert_eq!(codes(text), [404], "{text:?}");
        }
        assert_eq!(codes("401 vs 403"), [401, 403]);
        assert_eq!(codes("403 or 401, not 403"), [403, 401]);
        assert_eq!(codes("522 timeout"), [522]);
        let answer = |text: &str| {
            look_up(text).map(|answer| match answer {
                Lookup::Unregistered(answer) => answer.to_string(),
                Lookup::Found(found) => panic!("{text}: {found:?}"),
            })
        };
        assert_eq!(
            answer("error 471"),
            Ok("471 is not registered. Clients treat it like 400 Bad Request".to_owned())
        );
        assert_eq!(answer("HTTP 600"), Err(StatusError::NotHttp));
        // These numbers are part of something longer.
        for text in ["error 4040", "v404", "404th", "é404", "error 40"] {
            assert_eq!(answer(text), Err(StatusError::NoMatch), "{text}");
        }
    }

    #[test]
    fn an_x_stands_for_any_digit() {
        for (text, digits) in [
            ("1xx", "1"),
            ("4XX", "4"),
            ("5xx errors", "5"),
            ("HTTP 50x", "50"),
        ] {
            assert_eq!(codes(text), codes(digits), "{text}");
        }
        assert_eq!(look_up("6xx"), Err(StatusError::NotHttp));
        assert_eq!(
            look_up("47x"),
            Err(StatusError::NoCodeStartsWith {
                digits: "47".to_owned()
            })
        );
        // Cloudflare calls the errors behind 530 this.
        assert_eq!(codes("1xxx"), [530]);
        for text in ["4x", "4x4", "xxx", "x04"] {
            assert_eq!(look_up(text), Err(StatusError::NoMatch), "{text}");
        }
    }

    #[test]
    fn whole_names_come_first() {
        assert_eq!(codes("found")[..2], [302, 404]);
        assert_eq!(codes("ok")[0], 200);
        assert_eq!(codes("conflict")[0], 409);
        assert_eq!(codes("unused"), [306, 418]);
    }

    #[test]
    fn first_digits_list_their_codes() {
        assert_eq!(codes("50"), [500, 501, 502, 503, 504, 505, 506, 507, 508]);
        assert_eq!(codes("51"), [510, 511]);
        assert_eq!(entry(510).standing, Standing::Obsolete);
        assert_eq!(codes("52"), [520, 521, 522, 523, 524, 525, 526]);
        assert_eq!(codes("53"), [530]);
        assert_eq!(codes("10"), [100, 101, 102, 103, 104]);
        assert_eq!(codes("4").len(), 29);
        assert_eq!(
            look_up("47"),
            Err(StatusError::NoCodeStartsWith {
                digits: "47".to_owned()
            })
        );
    }

    #[test]
    fn codes_that_are_easy_to_mix_up_are_compared() {
        let redirects = entry(301).comparison.unwrap();
        for part in [
            "301 and 302 may change POST to GET",
            "303 always fetches with GET",
            "307 and 308 keep the method",
        ] {
            assert!(redirects.contains(part), "{part}");
        }
        assert_eq!(codes("redirect")[..5], [301, 302, 303, 307, 308]);
        for code in codes("redirect") {
            assert_eq!(entry(code).comparison, Some(redirects), "{code}");
        }
        let sign_in = "401 means not signed in. 403 means refused, signed in or not";
        assert_eq!(entry(401).comparison, Some(sign_in));
        assert_eq!(entry(403).comparison, Some(sign_in));
    }

    #[test]
    fn unusual_codes_say_what_they_are() {
        assert_eq!(entry(306).standing, Standing::Unused);
        assert_eq!(entry(418).standing, Standing::Unused);
        assert_eq!(entry(418).name, "(Unused)");
        assert_eq!(codes("teapot"), [418]);
        assert_eq!(codes("I\u{2019}m a teapot"), [418]);
        assert_eq!(
            entry(104).standing.to_string(),
            "Temporary, expires on 13 November 2027"
        );
        for code in (520..=526).chain([530]) {
            assert_eq!(
                entry(code).standing.to_string(),
                "Unofficial, used by Cloudflare"
            );
        }
    }

    #[test]
    fn an_unregistered_code_is_explained_by_its_class() {
        let text = |code: &str| match look_up(code) {
            Ok(Lookup::Unregistered(answer)) => answer.to_string(),
            other => panic!("{code}: {other:?}"),
        };
        assert_eq!(
            text("471"),
            "471 is not registered. Clients treat it like 400 Bad Request"
        );
        assert_eq!(
            text("199"),
            "199 is not registered. Clients treat it like 100 Continue"
        );
        assert_eq!(
            text("599"),
            "599 is not registered. Clients treat it like 500 Internal Server Error"
        );
    }

    #[test]
    fn other_numbers_and_words_are_refused() {
        for text in [
            "099",
            "600",
            "999",
            "0",
            "6",
            "4040",
            "40000000000000000000000",
        ] {
            assert_eq!(look_up(text), Err(StatusError::NotHttp), "{text}");
        }
        assert_eq!(look_up(" "), Err(StatusError::Empty));
        for text in ["zebra", "?!", "é", "\u{301}", &"found ".repeat(100)] {
            assert_eq!(look_up(text), Err(StatusError::NoMatch), "{text}");
        }
    }

    #[test]
    fn common_words_find_the_code_people_mean() {
        for (words, code) in [
            ("login", 401),
            ("permission denied", 403),
            ("broken link", 404),
            ("rate limit", 429),
            ("file too large", 413),
            ("cache", 304),
            ("maintenance", 503),
            ("captive portal", 511),
            ("copyright", 451),
        ] {
            assert_eq!(codes(words)[0], code, "{words}");
        }
        assert_eq!(codes("mainten"), [503]);
    }

    /// The registry of 2026-12-08 has 64 codes that are not marked unassigned.
    #[test]
    fn the_data_is_complete() {
        assert_eq!(REGISTRY_DATE, "2026-12-08");
        assert!(CODES.is_sorted_by_key(|entry| entry.code));
        assert!(CODES.windows(2).all(|pair| pair[0].code < pair[1].code));
        let official = CODES
            .iter()
            .filter(|entry| !matches!(entry.standing, Standing::Unofficial { .. }));
        assert_eq!(official.count(), 64);
        for entry in CODES {
            let error = entry.code >= 400 && entry.standing != Standing::Unused;
            assert_eq!(entry.usual_cause.is_some(), error, "{}", entry.code);
            for text in [entry.meaning, entry.usual_cause.unwrap_or("Text")] {
                assert!(text.starts_with(char::is_uppercase), "{text}");
                assert!(
                    !text.ends_with('.') && !text.contains([';', '\u{2013}']),
                    "{text}"
                );
                assert!(text.len() <= 100, "{text}");
            }
            assert!(!entry.source.is_empty() && !entry.search_words.is_empty());
        }
    }

    #[test]
    fn every_name_and_search_word_finds_its_code() {
        for entry in CODES {
            for name in std::iter::once(&entry.name).chain(entry.older_names) {
                assert!(found(&name.to_uppercase()).contains(&entry), "{name}");
                assert!(found(&name.replace(' ', "-")).contains(&entry), "{name}");
            }
            for word in entry.search_words {
                assert!(found(word).contains(&entry), "{word}");
            }
        }
    }

    #[test]
    fn every_number_of_three_digits_gets_an_answer() {
        for code in 0..=999_u16 {
            match look_up(&format!("{code:03}")) {
                Ok(Lookup::Found(found)) => {
                    assert_eq!(found.len(), 1);
                    assert_eq!(found[0].code, code);
                }
                Ok(Lookup::Unregistered(answer)) => {
                    assert_eq!(answer.code, code);
                    assert_eq!(answer.treated_like.class(), class(code));
                }
                Err(error) => {
                    assert_eq!(error, StatusError::NotHttp);
                    assert!(!(100..600).contains(&code));
                }
            }
        }
    }

    proptest! {
        #[test]
        fn no_text_panics(text in any::<String>()) {
            let _ = look_up(&text);
        }
    }
}
