//! Action 14: Decode a JWT.
//!
//! A token works like a password until it expires. The types that hold parts of
//! one leave them out of their debug output, so they cannot end up in a log.

use std::collections::HashMap;
use std::fmt;

use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use jiff::Timestamp;
use jiff::tz::TimeZone;
use serde::de::IgnoredAny;
use thiserror::Error;

use super::a017_convert_a_timestamp::{Decimal, Moment, Unit, bundled_zone};

/// In bytes. Real tokens have to fit in a request header, which is far smaller.
pub const MAX_LENGTH: usize = 1_000_000;

/// Text from a token.
#[derive(Clone, PartialEq, Eq)]
pub struct Private(String);

impl Private {
    /// The exact text, for Copy. Draw the shown form instead.
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// The text to draw, with invisible characters as codes. Tabs and line breaks
    /// stay, so give it a block of its own and never a row between others.
    pub fn shown(&self) -> String {
        with_codes(&self.0, &['\t', '\n', '\r'])
    }
}

impl fmt::Debug for Private {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("(hidden)")
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Decoded {
    /// What was taken off or out of the input before it was read. Mention these.
    pub removed: Vec<Removed>,
    pub signature: Signature,
    /// Show these before the header and the claims.
    pub repeated: Vec<Repeated>,
    /// In the order of the token, with every value of a repeated name.
    pub header: Vec<Field>,
    pub contents: Contents,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Removed {
    Bearer,
    Quotes,
    Spaces,
    LineBreaks,
}

impl fmt::Display for Removed {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Bearer => "Removed the word Bearer",
            Self::Quotes => "Removed quotes",
            Self::Spaces => "Removed spaces",
            Self::LineBreaks => "Removed line breaks",
        })
    }
}

/// Always shown, because nothing here proves who made the token.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Signature {
    NotChecked,
    /// The header sets `alg` to `none`. Show this prominently.
    None,
}

impl fmt::Display for Signature {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::NotChecked => "Signature not checked",
            Self::None => "No signature, so anyone could have written this token",
        })
    }
}

/// A name that appears more than once in the header or the claims.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Repeated {
    pub part: Part,
    pub name: String,
    pub times: usize,
}

impl fmt::Display for Repeated {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "The {} \"{}\" {} times. Apps can refuse this token or use only the last value.",
            match self.part {
                Part::Header => "header has",
                Part::Contents => "claims have",
            },
            with_codes(&self.name, &[]),
            self.times
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Part {
    Header,
    Contents,
}

impl fmt::Display for Part {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Header => "first part",
            Self::Contents => "second part",
        })
    }
}

/// Anyone can write a token, so a name or a value can hold characters that make it
/// look like another one, or like a row of its own. Draw only the shown forms.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Field {
    /// Exactly as in the token, without its quotes and escapes.
    pub name: String,
    pub value: Value,
}

impl Field {
    /// The name to draw, on one line. Invisible characters show as `<U+202E>`.
    pub fn shown_name(&self) -> String {
        with_codes(&self.name, &[])
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Value {
    /// A JSON string, without its quotes and escapes.
    Text(Private),
    /// Any other JSON, exactly as written in the token.
    Json(Private),
}

impl Value {
    /// The exact value, for Copy. Draw [`Self::shown`] instead.
    pub fn as_str(&self) -> &str {
        match self {
            Self::Text(text) | Self::Json(text) => text.as_str(),
        }
    }

    /// The value to draw, on one line. Invisible characters show as `<U+202E>`.
    pub fn shown(&self) -> String {
        match self {
            Self::Text(text) => with_codes(text.as_str(), &[]),
            // JSON has these only between its values, where they mean nothing.
            Self::Json(json) => with_codes(&json.as_str().replace(['\t', '\n', '\r'], " "), &[]),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Contents {
    Encrypted,
    Claims {
        claims: Vec<Field>,
        expiration: Expiration,
        /// The dates of `exp`, `nbf` and `iat`, in the order of the claims.
        dates: Vec<ClaimDate>,
    },
    /// Not claims, but still text.
    Text {
        text: Private,
        kind: TextKind,
    },
    NotText {
        /// In bytes.
        size: usize,
        /// Up to 16 bytes, such as `FF EF`.
        first_bytes: Private,
    },
}

impl Contents {
    /// The note to show with contents that are not claims.
    pub fn note(&self) -> Option<&'static str> {
        match self {
            Self::Encrypted => Some("Contents are encrypted"),
            Self::Claims { .. } => None,
            Self::Text { kind, .. } => Some(match kind {
                TextKind::Token => "The contents are another token. Decode them on their own",
                TextKind::OtherJson => "The contents are JSON, but not a list of claims",
                TextKind::Plain => "The contents are text, not claims",
            }),
            Self::NotText { .. } => Some("The contents are not text"),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextKind {
    Token,
    /// JSON that is not an object, such as a list.
    OtherJson,
    Plain,
}

/// The date itself is the [`ClaimDate`] of `exp`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Expiration {
    NotSet,
    /// The time is at or after `exp`.
    Expired,
    NotExpired,
    /// `exp` repeats. RFC 7519 lets apps refuse the token or use the last value,
    /// so there is no single answer.
    Repeated,
    /// `exp` is not a number, or is probably in milliseconds.
    Unclear,
}

impl Expiration {
    /// What the answer depends on.
    pub fn note(&self) -> Option<&'static str> {
        match self {
            Self::Expired | Self::NotExpired => Some("This depends on the clock of this computer."),
            Self::Repeated => Some("Apps can refuse the token or use only the last date."),
            Self::NotSet | Self::Unclear => None,
        }
    }
}

impl fmt::Display for Expiration {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::NotSet => "No expiration set",
            Self::Expired => "Expired",
            Self::NotExpired => "Not expired yet",
            Self::Repeated => "More than one expiration set",
            Self::Unclear => "Expiration not clear",
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ClaimDate {
    pub claim: DateClaim,
    pub reading: Reading,
}

/// The claims of RFC 7519 that hold a time in seconds since 1970.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DateClaim {
    Expires,
    NotBefore,
    IssuedAt,
}

impl DateClaim {
    fn named(name: &str) -> Option<Self> {
        match name {
            "exp" => Some(Self::Expires),
            "nbf" => Some(Self::NotBefore),
            "iat" => Some(Self::IssuedAt),
            _ => None,
        }
    }
}

impl fmt::Display for DateClaim {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Expires => "Expires",
            Self::NotBefore => "Not before",
            Self::IssuedAt => "Issued",
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reading {
    Date(Moment),
    /// Has 13 digits before the point. Apps read it as seconds, tens of thousands
    /// of years away. The date is the one it has as milliseconds.
    ProbablyMilliseconds(Moment),
    /// Before the first date that can be shown, close to the start of year -9999.
    TooEarly,
    /// After the last date that can be shown, on 9999-12-30.
    TooLate,
    NotANumber,
}

impl fmt::Display for Reading {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Date(moment) => moment.fmt(f),
            Self::ProbablyMilliseconds(moment) => write!(
                f,
                "Probably milliseconds, but a JWT counts seconds. As milliseconds it is {moment}"
            ),
            Self::TooEarly | Self::TooLate => f.write_str("Too far away to show as a date"),
            Self::NotANumber => f.write_str("Not a number, so not a date"),
        }
    }
}

/// Never holds more of the token than one character.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum JwtError {
    #[error("Type or paste a token first.")]
    Empty,
    #[error("This is longer than 1 MB, so it is not a token. Paste only the token.")]
    TooLong,
    #[error(
        "A JWT has 3 parts with periods between them, or 5 if it is encrypted. \
         This has {0}. Copy the whole token again."
    )]
    WrongNumberOfParts(usize),
    #[error("This holds more than one token. Paste one at a time.")]
    SeveralTokens,
    #[error(
        "This has 5 parts like an encrypted token, but its header names no encryption. \
         It was cut short or has other text attached. Copy the whole token and nothing else."
    )]
    NotEncrypted,
    #[error(
        "The {0} was shortened with the character \u{2026}, so some of it is missing. \
         Copy the whole token again."
    )]
    Shortened(Part),
    #[error(
        "The {part} has {}, which a JWT never uses. Copy the token again.",
        name_character(*.character)
    )]
    BadCharacter { part: Part, character: char },
    #[error("The {0} is cut short or damaged. Copy the whole token again.")]
    Damaged(Part),
    #[error("The first part is not a JWT header. Check that you copied a JWT.")]
    NoHeader,
    #[error("Sneck does not know the time zone {0}. Update Sneck or choose another time zone.")]
    UnknownZone(String),
}

/// Characters outside ASCII also get their code, because many of them look like others.
fn name_character(character: char) -> String {
    if is_invisible(character) {
        format!("the invisible character {}", code(character))
    } else if character.is_ascii() {
        format!("the character {character}")
    } else {
        format!("the character {character} ({})", code(character))
    }
}

/// Such as `U+202E`.
fn code(character: char) -> String {
    format!("U+{:04X}", u32::from(character))
}

/// Writes invisible characters as codes, except spaces and those in `kept`.
fn with_codes(text: &str, kept: &[char]) -> String {
    let mut shown = String::with_capacity(text.len());
    for c in text.chars() {
        if is_invisible(c) && c != ' ' && !kept.contains(&c) {
            shown.push_str(&format!("<{}>", code(c)));
        } else {
            shown.push(c);
        }
    }
    shown
}

/// Whether nothing is drawn for this character: white space, controls, everything
/// Unicode calls `Default_Ignorable_Code_Point`, such as marks that turn the direction
/// of the text, and two blanks that it leaves out.
pub(super) fn is_invisible(c: char) -> bool {
    c.is_whitespace()
        || c.is_control()
        || matches!(
            c,
            '\u{AD}'
                | '\u{34F}'
                | '\u{61C}'
                | '\u{115F}'..='\u{1160}'
                | '\u{17B4}'..='\u{17B5}'
                | '\u{180B}'..='\u{180F}'
                | '\u{200B}'..='\u{200F}'
                | '\u{202A}'..='\u{202E}'
                | '\u{2060}'..='\u{206F}'
                | '\u{2800}'
                | '\u{3164}'
                | '\u{FE00}'..='\u{FE0F}'
                | '\u{FEFF}'
                | '\u{FFA0}'
                | '\u{FFF0}'..='\u{FFFB}'
                | '\u{1BCA0}'..='\u{1BCA3}'
                | '\u{1D173}'..='\u{1D17A}'
                | '\u{E0000}'..='\u{E0FFF}'
        )
}

/// Reads a token without checking its signature.
///
/// `now` decides what has expired. `zone` is the name of the system's time zone,
/// such as `America/New_York`.
pub fn decode(input: &str, now: Timestamp, zone: &str) -> Result<Decoded, JwtError> {
    let zone = bundled_zone(zone).ok_or_else(|| JwtError::UnknownZone(zone.to_owned()))?;
    if input.len() > MAX_LENGTH {
        return Err(JwtError::TooLong);
    }
    let (token, removed) = clean(input);
    if token.is_empty() {
        return Err(JwtError::Empty);
    }
    let (header, contents) = split(&token).map_err(|error| {
        if holds_several_tokens(input) {
            JwtError::SeveralTokens
        } else {
            error
        }
    })?;
    let contents = match contents {
        None => Contents::Encrypted,
        Some(part) => read_contents(decode_part(part, Part::Contents)?, now, &zone),
    };

    let mut repeated = find_repeated(&header, Part::Header);
    if let Contents::Claims { claims, .. } = &contents {
        repeated.extend(find_repeated(claims, Part::Contents));
    }
    // Forged tokens also write it as "None" or "NONE".
    let unsigned =
        |field: &Field| field.name == "alg" && field.value.as_str().eq_ignore_ascii_case("none");
    Ok(Decoded {
        removed,
        signature: if header.iter().any(unsigned) {
            Signature::None
        } else {
            Signature::NotChecked
        },
        repeated,
        header,
        contents,
    })
}

/// The header, and the part with the contents, which is `None` if it is encrypted.
fn split(token: &str) -> Result<(Vec<Field>, Option<&str>), JwtError> {
    let parts: Vec<&str> = token.split('.').collect();
    if !matches!(parts.len(), 3 | 5) {
        return Err(JwtError::WrongNumberOfParts(parts.len()));
    }
    let header = read_header(parts[0])?;
    let encrypted = header.iter().any(|field| field.name == "enc");
    // RFC 7516, section 4.1.2: the header of an encrypted token always has `enc`.
    if parts.len() == 5 && !encrypted {
        return Err(JwtError::NotEncrypted);
    }
    Ok((header, (!encrypted).then_some(parts[1])))
}

/// Whether two or more whole tokens are here, with something between them that
/// [`clean`] takes out.
fn holds_several_tokens(input: &str) -> bool {
    let is_whole = |piece: &&str| {
        let (header, rest) = piece.split_once('.').unwrap_or_default();
        rest.contains('.') && read_header(header).is_ok()
    };
    input
        .split(|c| removed_as(c).is_some())
        .filter(is_whole)
        .nth(1)
        .is_some()
}

fn removed_as(c: char) -> Option<Removed> {
    match c {
        '\n' | '\r' => Some(Removed::LineBreaks),
        '"' | '\'' | '`' | '\u{2018}'..='\u{201F}' | '\u{AB}' | '\u{BB}' => Some(Removed::Quotes),
        _ if c.is_whitespace() => Some(Removed::Spaces),
        _ => None,
    }
}

/// Takes out what often comes along when a token is copied.
fn clean(input: &str) -> (String, Vec<Removed>) {
    let start = input
        .find(|c| removed_as(c).is_none())
        .unwrap_or(input.len());
    let (before, rest) = input.split_at(start);
    let after_bearer = rest
        .split_at_checked("bearer".len())
        .filter(|(word, _)| word.eq_ignore_ascii_case("bearer"))
        .and_then(|(_, rest)| rest.strip_prefix(char::is_whitespace));

    let mut removed = Vec::new();
    if after_bearer.is_some() {
        removed.push(Removed::Bearer);
    }
    let mut token = String::new();
    for c in before.chars().chain(after_bearer.unwrap_or(rest).chars()) {
        match removed_as(c) {
            None => token.push(c),
            Some(kind) if !removed.contains(&kind) => removed.push(kind),
            Some(_) => {}
        }
    }
    (token, removed)
}

fn read_header(part: &str) -> Result<Vec<Field>, JwtError> {
    let bytes = decode_part(part, Part::Header)?;
    str::from_utf8(&bytes)
        .ok()
        .and_then(read_object)
        .ok_or(JwtError::NoHeader)
}

fn decode_part(text: &str, part: Part) -> Result<Vec<u8>, JwtError> {
    let is_allowed = |c: char| c.is_ascii_alphanumeric() || matches!(c, '-' | '_');
    match text.chars().find(|&c| !is_allowed(c)) {
        Some('\u{2026}') => return Err(JwtError::Shortened(part)),
        Some(character) => return Err(JwtError::BadCharacter { part, character }),
        None => {}
    }
    URL_SAFE_NO_PAD
        .decode(text)
        .map_err(|_| JwtError::Damaged(part))
}

fn read_contents(bytes: Vec<u8>, now: Timestamp, zone: &TimeZone) -> Contents {
    let text = match String::from_utf8(bytes) {
        Ok(text) => text,
        Err(error) => return not_text(error.as_bytes()),
    };
    if let Some(claims) = read_object(&text) {
        let dates: Vec<ClaimDate> = claims
            .iter()
            .filter_map(|field| {
                Some(ClaimDate {
                    claim: DateClaim::named(&field.name)?,
                    reading: read_seconds(&field.value, zone),
                })
            })
            .collect();
        return Contents::Claims {
            expiration: find_expiration(&dates, now),
            claims,
            dates,
        };
    }
    if text.contains(|c: char| c.is_control() && !matches!(c, '\t' | '\n' | '\r')) {
        return not_text(text.as_bytes());
    }
    let kind = if is_token(&text) {
        TextKind::Token
    } else if is_json(&text) {
        TextKind::OtherJson
    } else {
        TextKind::Plain
    };
    Contents::Text {
        text: Private(text),
        kind,
    }
}

fn not_text(bytes: &[u8]) -> Contents {
    let first: Vec<String> = bytes
        .iter()
        .take(16)
        .map(|byte| format!("{byte:02X}"))
        .collect();
    Contents::NotText {
        size: bytes.len(),
        first_bytes: Private(first.join(" ")),
    }
}

fn is_token(text: &str) -> bool {
    let (token, _) = clean(text);
    split(&token).is_ok()
}

fn read_seconds(value: &Value, zone: &TimeZone) -> Reading {
    let number = match value {
        Value::Json(json) => Decimal::read(json.as_str()),
        Value::Text(_) => None,
    };
    let Some(number) = number else {
        return Reading::NotANumber;
    };
    let read = |unit| Some(Moment::new(number.timestamp(unit)?, zone));
    if number.whole_digits() == 13
        && let Some(moment) = read(Unit::Milliseconds)
    {
        return Reading::ProbablyMilliseconds(moment);
    }
    match read(Unit::Seconds) {
        Some(moment) => Reading::Date(moment),
        None if number.negative => Reading::TooEarly,
        None => Reading::TooLate,
    }
}

fn find_expiration(dates: &[ClaimDate], now: Timestamp) -> Expiration {
    let mut expires = dates
        .iter()
        .filter(|date| date.claim == DateClaim::Expires)
        .map(|date| date.reading);
    let Some(reading) = expires.next() else {
        return Expiration::NotSet;
    };
    if expires.next().is_some() {
        return Expiration::Repeated;
    }
    let expired = match reading {
        Reading::Date(moment) => now >= moment.instant(),
        Reading::TooEarly => true,
        Reading::TooLate => false,
        Reading::ProbablyMilliseconds(_) | Reading::NotANumber => return Expiration::Unclear,
    };
    if expired {
        Expiration::Expired
    } else {
        Expiration::NotExpired
    }
}

fn find_repeated(fields: &[Field], part: Part) -> Vec<Repeated> {
    let mut counts = HashMap::new();
    for field in fields {
        *counts.entry(field.name.as_str()).or_insert(0) += 1;
    }
    fields
        .iter()
        .filter_map(|field| {
            // Taking the count out lists each name once, where it first appears.
            let times = counts.remove(field.name.as_str())?;
            (times > 1).then(|| Repeated {
                part,
                name: field.name.clone(),
                times,
            })
        })
        .collect()
}

fn is_json(text: &str) -> bool {
    serde_json::from_str::<IgnoredAny>(text).is_ok()
}

/// Splits a JSON object into its names and values. `None` for anything else.
///
/// Reading into the types of serde_json would drop repeated names and change
/// long numbers.
fn read_object(json: &str) -> Option<Vec<Field>> {
    if !is_json(json) {
        return None;
    }
    let members = json.trim().strip_prefix('{')?.strip_suffix('}')?;

    // The grammar is checked, so it is enough to find the colons and commas that
    // are not inside a string or a nested value.
    let mut fields = Vec::new();
    let mut name = None;
    let mut start = 0;
    let mut depth = 0;
    let mut in_string = false;
    let mut escaped = false;
    let end = (members.len(), b',');
    for (at, byte) in members.bytes().enumerate().chain([end]) {
        if in_string {
            in_string = escaped || byte != b'"';
            escaped = !escaped && byte == b'\\';
            continue;
        }
        match byte {
            b'"' => in_string = true,
            b'{' | b'[' => depth += 1,
            b'}' | b']' => depth -= 1,
            b':' if depth == 0 => {
                name = Some(members[start..at].trim());
                start = at + 1;
            }
            b',' if depth == 0 => {
                if let Some(name) = name.take() {
                    fields.push(Field {
                        name: read_string(name).unwrap_or_else(|| name.to_owned()),
                        value: read_value(members[start..at].trim()),
                    });
                }
                start = at + 1;
            }
            _ => {}
        }
    }
    Some(fields)
}

fn read_value(json: &str) -> Value {
    match read_string(json) {
        Some(text) => Value::Text(Private(text)),
        None => Value::Json(Private(json.to_owned())),
    }
}

/// `None` if it is not a string, or has half of a surrogate pair such as `\uDEAD`.
fn read_string(json: &str) -> Option<String> {
    serde_json::from_str(json).ok()
}

#[cfg(test)]
mod tests;
