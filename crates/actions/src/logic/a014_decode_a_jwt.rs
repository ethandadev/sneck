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
    pub fn as_str(&self) -> &str {
        &self.0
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
            self.name,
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

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Field {
    pub name: String,
    pub value: Value,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Value {
    /// A JSON string, without its quotes and escapes.
    Text(Private),
    /// Any other JSON, exactly as written in the token.
    Json(Private),
}

impl Value {
    pub fn as_str(&self) -> &str {
        match self {
            Self::Text(text) | Self::Json(text) => text.as_str(),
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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Expiration {
    NotSet,
    /// The time is at or after `exp`.
    Expired(Moment),
    NotExpired(Moment),
    /// `exp` repeats. RFC 7519 lets apps refuse the token or use the last value,
    /// so there is no single answer.
    Repeated,
    /// `exp` is there, but it is not a date. Its [`ClaimDate`] says why.
    Unclear,
}

impl Expiration {
    /// What the answer depends on.
    pub fn note(&self) -> Option<&'static str> {
        match self {
            Self::Expired(_) | Self::NotExpired(_) => {
                Some("This depends on the clock of this computer.")
            }
            Self::Repeated => Some("Apps can refuse the token or use only the last date."),
            Self::NotSet | Self::Unclear => None,
        }
    }
}

impl fmt::Display for Expiration {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::NotSet => "No expiration set",
            Self::Expired(_) => "Expired",
            Self::NotExpired(_) => "Not expired yet",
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
    OutOfRange,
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
            Self::OutOfRange => f.write_str("Too far away to show as a date"),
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

/// Characters that cannot be seen get their code.
fn name_character(character: char) -> String {
    if character.is_alphanumeric() || character.is_ascii_graphic() {
        format!("the character {character}")
    } else {
        format!("the hidden character U+{:04X}", u32::from(character))
    }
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
    let parts: Vec<&str> = token.split('.').collect();
    if !matches!(parts.len(), 3 | 5) {
        return Err(JwtError::WrongNumberOfParts(parts.len()));
    }
    let header = read_header(parts[0])?;
    let encrypted = parts.len() == 5 || header.iter().any(|field| field.name == "enc");
    let contents = if encrypted {
        Contents::Encrypted
    } else {
        read_contents(decode_part(parts[1], Part::Contents)?, now, &zone)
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

/// Takes out what often comes along when a token is copied.
fn clean(input: &str) -> (String, Vec<Removed>) {
    let kind = |c: char| match c {
        '\n' | '\r' => Some(Removed::LineBreaks),
        '"' | '\'' | '`' | '\u{2018}'..='\u{201F}' | '\u{AB}' | '\u{BB}' => Some(Removed::Quotes),
        _ if c.is_whitespace() => Some(Removed::Spaces),
        _ => None,
    };
    let start = input.find(|c| kind(c).is_none()).unwrap_or(input.len());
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
        match kind(c) {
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
    if let Some(character) = text.chars().find(|&c| !is_allowed(c)) {
        return Err(JwtError::BadCharacter { part, character });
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
    let parts: Vec<&str> = token.split('.').collect();
    matches!(parts.len(), 3 | 5) && read_header(parts[0]).is_ok()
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
    read(Unit::Seconds).map_or(Reading::OutOfRange, Reading::Date)
}

fn find_expiration(dates: &[ClaimDate], now: Timestamp) -> Expiration {
    let mut expires = dates
        .iter()
        .filter(|date| date.claim == DateClaim::Expires)
        .map(|date| date.reading);
    match (expires.next(), expires.next()) {
        (None, _) => Expiration::NotSet,
        (Some(Reading::Date(moment)), None) if now >= moment.instant() => {
            Expiration::Expired(moment)
        }
        (Some(Reading::Date(moment)), None) => Expiration::NotExpired(moment),
        (Some(_), None) => Expiration::Unclear,
        (Some(_), Some(_)) => Expiration::Repeated,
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
