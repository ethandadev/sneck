//! Small values that many parts share.

use std::ops::Range;

use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// Milliseconds since 1970 in UTC. A fact or a value whose name ends in `_at`
/// holds one of these.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Serialize, Deserialize, TS,
)]
pub struct Timestamp(pub i64);

/// Counts what the person typed. A result carries the number of the text it
/// answers, and a result for an older number is dropped.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Serialize, Deserialize, TS,
)]
pub struct Generation(pub u64);

/// A plain value: an input, a result or a fact about a target. It has no
/// fractions, because two systems can write the same one differently. An exact
/// decimal number is text.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, TS)]
#[serde(untagged)]
pub enum Value {
    Flag(bool),
    Integer(i64),
    Text(String),
    List(Vec<Value>),
}

impl Value {
    /// Every whole number up to this survives the trip through JavaScript.
    pub const LARGEST_INTEGER: i64 = (1 << 53) - 1;
}

impl From<bool> for Value {
    fn from(value: bool) -> Self {
        Self::Flag(value)
    }
}

impl From<i64> for Value {
    fn from(value: i64) -> Self {
        Self::Integer(value)
    }
}

impl From<u32> for Value {
    fn from(value: u32) -> Self {
        Self::Integer(value.into())
    }
}

/// Meant for sizes and counts, which never come near the limit.
impl From<u64> for Value {
    fn from(value: u64) -> Self {
        Self::Integer(i64::try_from(value).unwrap_or(i64::MAX))
    }
}

impl From<Timestamp> for Value {
    fn from(value: Timestamp) -> Self {
        Self::Integer(value.0)
    }
}

impl From<&str> for Value {
    fn from(value: &str) -> Self {
        Self::Text(value.to_owned())
    }
}

impl From<String> for Value {
    fn from(value: String) -> Self {
        Self::Text(value)
    }
}

impl<T: Into<Value>> From<Vec<T>> for Value {
    fn from(value: Vec<T>) -> Self {
        Self::List(value.into_iter().map(Into::into).collect())
    }
}

/// JSON that passes through without Sneck looking inside.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize, TS)]
#[ts(type = "unknown")]
pub struct Json(pub serde_json::Value);

/// A part of a text, counted in UTF-16 units as JavaScript does, so that the
/// interface can cut the text without converting anything.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, TS)]
pub struct TextRange {
    pub start: u32,
    pub end: u32,
}

impl TextRange {
    /// Converts a range of bytes. Returns nothing if it does not fall on whole
    /// characters.
    pub fn from_bytes(text: &str, bytes: Range<usize>) -> Option<Self> {
        let units = |part: &str| u32::try_from(part.encode_utf16().count()).ok();
        let start = units(text.get(..bytes.start)?)?;
        let length = units(text.get(bytes)?)?;
        Some(Self {
            start,
            end: start + length,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_ranges_count_the_way_javascript_does() {
        let text = "\u{1F600} 2026";
        let range = TextRange::from_bytes(text, 5..9);
        assert_eq!(range, Some(TextRange { start: 3, end: 7 }));
        assert_eq!(TextRange::from_bytes(text, 1..9), None);
        assert_eq!(TextRange::from_bytes(text, 5..99), None);
    }

    #[test]
    fn a_fraction_is_not_a_value() {
        assert!(serde_json::from_str::<Value>("1.5").is_err());
        assert!(serde_json::from_str::<Value>("null").is_err());
        assert_eq!(
            serde_json::from_str::<Value>("[1,\"1\",true]").ok(),
            Some(Value::List(vec![1_u32.into(), "1".into(), true.into()]))
        );
    }
}
