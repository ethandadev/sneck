//! Action 15: Generate UUIDs.

use std::str::FromStr;

use sneck_contracts::clock::Clock;
use sneck_contracts::random::SecureRandom;
use thiserror::Error;
use uuid::{Builder, Uuid};

/// Our own limit. The format has none.
pub const MAX_COUNT: usize = 10_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Version {
    /// Random.
    V4,
    /// Starts with the time it was made, in milliseconds.
    V7,
}

impl Version {
    /// What to tell the person beside the result.
    pub fn note(self) -> Option<&'static str> {
        match self {
            Self::V4 => None,
            Self::V7 => Some("Version 7 ids reveal when they were made."),
        }
    }
}

/// How many to make, from 1 to [`MAX_COUNT`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Count(usize);

impl Count {
    pub fn new(count: usize) -> Result<Self, UuidError> {
        match count {
            0 => Err(UuidError::TooFew),
            1..=MAX_COUNT => Ok(Self(count)),
            _ => Err(UuidError::TooMany),
        }
    }
}

impl FromStr for Count {
    type Err = UuidError;

    fn from_str(text: &str) -> Result<Self, UuidError> {
        let text = text.trim();
        let digits = text.strip_prefix('-').unwrap_or(text);
        if digits.is_empty() || !digits.bytes().all(|byte| byte.is_ascii_digit()) {
            return Err(UuidError::NotANumber);
        }
        if digits.len() < text.len() {
            return Err(UuidError::TooFew);
        }
        // Only digits are left, so the one way to fail is a number too big for usize.
        Self::new(digits.parse().unwrap_or(usize::MAX))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum UuidError {
    #[error("Enter how many as a whole number in digits only, such as 5.")]
    NotANumber,
    #[error("Enter 1 or more.")]
    TooFew,
    #[error("Enter 10,000 or less.")]
    TooMany,
    #[error("This computer gave no random numbers, so nothing was made. Try again.")]
    NoRandomness,
    #[error("The clock of this computer is set before 1970. Correct it and try again.")]
    ClockBefore1970,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Style {
    pub uppercase: bool,
    pub no_hyphens: bool,
}

/// The ids that were made. Show, copy and paste this same list, and never make
/// a new one for a change of style.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UuidList(Vec<Uuid>);

impl UuidList {
    pub fn ids(&self) -> &[Uuid] {
        &self.0
    }

    /// One id per line, with no line break at the end.
    pub fn text(&self, style: Style) -> String {
        let mut text = String::with_capacity(self.0.len() * 37);
        for id in &self.0 {
            if !text.is_empty() {
                text.push('\n');
            }
            let mut buffer = Uuid::encode_buffer();
            text.push_str(match (style.no_hyphens, style.uppercase) {
                (false, false) => id.hyphenated().encode_lower(&mut buffer),
                (false, true) => id.hyphenated().encode_upper(&mut buffer),
                (true, false) => id.simple().encode_lower(&mut buffer),
                (true, true) => id.simple().encode_upper(&mut buffer),
            });
        }
        text
    }
}

/// A version 7 id has 74 random bits, 12 before the variant and 62 after it.
const LOW_BITS: u32 = 62;
const LOW: u128 = (1 << LOW_BITS) - 1;
const RANDOM_BITS: u32 = 12 + LOW_BITS;

/// Makes the ids. Keep one for as long as the app runs, because version 7 ids
/// sort in the order they were made and it knows the last one. Nothing is
/// promised about the order of ids from two runs of the app.
#[derive(Debug, Default)]
pub struct Generator {
    /// The time in milliseconds and the random bits of the last version 7 id.
    last: Option<(u64, u128)>,
}

impl Generator {
    /// `random` and `clock` are the ones that the context gives.
    pub fn list(
        &mut self,
        version: Version,
        count: Count,
        random: &dyn SecureRandom,
        clock: &dyn Clock,
    ) -> Result<UuidList, UuidError> {
        (0..count.0)
            .map(|_| match version {
                Version::V4 => {
                    bytes(random).map(|bytes| Builder::from_random_bytes(bytes).into_uuid())
                }
                Version::V7 => self.version_7(random, clock),
            })
            .collect::<Result<_, _>>()
            .map(UuidList)
    }

    /// Within a millisecond, and while the clock is behind the last id, the
    /// random bits count up by a random step, as RFC 9562 describes in section
    /// 6.2.
    fn version_7(
        &mut self,
        random: &dyn SecureRandom,
        clock: &dyn Clock,
    ) -> Result<Uuid, UuidError> {
        let now = u64::try_from(clock.now().0).map_err(|_| UuidError::ClockBefore1970)?;
        let fresh = {
            let [a, b, low @ ..] = bytes::<10>(random)?;
            u128::from(u16::from_be_bytes([a, b]) & 0xFFF) << LOW_BITS
                | u128::from(u64::from_be_bytes(low)) & LOW
        };
        let (time, bits) = match self.last {
            Some((time, bits)) if now <= time => {
                let bits = bits + u128::from(u32::from_be_bytes(bytes(random)?)) + 1;
                match bits >> RANDOM_BITS {
                    0 => (time, bits),
                    _ => (time + 1, fresh),
                }
            }
            _ => (now, fresh),
        };
        self.last = Some((time, bits));
        let around_the_variant = (bits >> LOW_BITS) << 64 | bits & LOW;
        let [.., b0, b1, b2, b3, b4, b5, b6, b7, b8, b9] = around_the_variant.to_be_bytes();
        let random = [b0, b1, b2, b3, b4, b5, b6, b7, b8, b9];
        Ok(Builder::from_unix_timestamp_millis(time, &random).into_uuid())
    }
}

fn bytes<const N: usize>(random: &dyn SecureRandom) -> Result<[u8; N], UuidError> {
    let mut bytes = [0; N];
    random
        .fill(&mut bytes)
        .map_err(|_| UuidError::NoRandomness)?;
    Ok(bytes)
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use std::sync::Mutex;
    use std::time::Duration;

    use proptest::prelude::*;
    use sneck_contracts::random::RandomError;
    use sneck_contracts::task::BoxFuture;
    use sneck_contracts::value::Timestamp;

    use super::*;

    /// Gives these bytes one after another and then fails.
    struct Bytes(Mutex<Vec<u8>>);

    impl Bytes {
        fn new(bytes: &[u8]) -> Self {
            Self(Mutex::new(bytes.to_vec()))
        }
    }

    impl SecureRandom for Bytes {
        fn fill(&self, bytes: &mut [u8]) -> Result<(), RandomError> {
            let mut left = self.0.lock().unwrap();
            if left.len() < bytes.len() {
                return Err(RandomError);
            }
            bytes.copy_from_slice(&left[..bytes.len()]);
            left.drain(..bytes.len());
            Ok(())
        }
    }

    struct System;

    impl SecureRandom for System {
        fn fill(&self, bytes: &mut [u8]) -> Result<(), RandomError> {
            getrandom::fill(bytes).map_err(|_| RandomError)
        }
    }

    struct At(i64);

    impl Clock for At {
        fn now(&self) -> Timestamp {
            Timestamp(self.0)
        }

        fn elapsed(&self) -> Duration {
            Duration::ZERO
        }

        fn boot(&self) -> String {
            String::new()
        }

        fn time_zone(&self) -> String {
            "UTC".to_owned()
        }

        fn wait(&self, _time: Duration) -> BoxFuture<'_, ()> {
            Box::pin(std::future::ready(()))
        }
    }

    /// The time of the example in RFC 9562, appendix A.6.
    const RFC_TIME: At = At(1_645_557_742_000);
    const RFC_BYTES: [u8; 10] = [0x0C, 0xC3, 0x18, 0xC4, 0xDC, 0x0C, 0x0C, 0x07, 0x39, 0x8F];
    const RFC_ID: &str = "017f22e2-79b0-7cc3-98c4-dc0c0c07398f";

    fn one(version: Version, random: &[u8], clock: &At) -> Result<UuidList, UuidError> {
        Generator::default().list(version, count(1), &Bytes::new(random), clock)
    }

    fn count(count: usize) -> Count {
        Count::new(count).unwrap()
    }

    #[test]
    fn gives_the_examples_of_rfc_9562() {
        let text = |version, random| {
            let list = one(version, random, &RFC_TIME).unwrap();
            list.text(Style::default())
        };
        let random = 0x9191_08F7_52D1_3320_5BAC_F847_DB41_48A8_u128.to_be_bytes();
        assert_eq!(
            text(Version::V4, &random),
            "919108f7-52d1-4320-9bac-f847db4148a8"
        );
        assert_eq!(text(Version::V7, &RFC_BYTES), RFC_ID);
    }

    #[test]
    fn version_7_ids_differ_and_are_sorted_within_a_millisecond() {
        let mut generator = Generator::default();
        let list = generator.list(Version::V7, count(1_000), &System, &RFC_TIME);
        let text = list.unwrap().text(Style::default());
        let lines: Vec<&str> = text.split('\n').collect();
        assert_eq!(lines.len(), 1_000);
        assert!(lines.windows(2).all(|pair| pair[0] < pair[1]));
        for line in lines {
            let digits: Vec<char> = line.chars().filter(|&c| c != '-').collect();
            assert_eq!(digits.len(), 32, "{line}");
            assert_eq!(digits[12], '7', "{line}");
            assert!(matches!(digits[16], '8' | '9' | 'a' | 'b'), "{line}");
        }
    }

    #[test]
    fn version_7_ids_stay_sorted_when_the_clock_goes_back() {
        let mut generator = Generator::default();
        let mut next = |time| {
            let list = generator.list(Version::V7, count(1), &System, &At(time));
            list.unwrap().ids()[0]
        };
        let ids = [5_000, 4_000, 4_999, 5_000, 5_001, 1].map(&mut next);
        assert!(ids.is_sorted_by(|a, b| a < b), "{ids:?}");
    }

    /// Counting up from the highest random bits would run into the time.
    #[test]
    fn a_millisecond_that_is_full_goes_on_in_the_next() {
        let random = [&[0xFF; 10][..], &RFC_BYTES, &[0; 4]].concat();
        let mut generator = Generator::default();
        let list = generator.list(Version::V7, count(2), &Bytes::new(&random), &RFC_TIME);
        assert_eq!(
            list.unwrap().text(Style::default()),
            "017f22e2-79b0-7fff-bfff-ffffffffffff\n017f22e2-79b1-7cc3-98c4-dc0c0c07398f"
        );
    }

    #[test]
    fn version_4_ids_differ() {
        let mut generator = Generator::default();
        let list = generator.list(Version::V4, count(MAX_COUNT), &System, &RFC_TIME);
        let list = list.unwrap();
        assert_eq!(list.ids().iter().collect::<HashSet<_>>().len(), MAX_COUNT);
        for id in list.ids() {
            assert_eq!(id.get_version_num(), 4);
            assert_eq!(id.get_variant(), uuid::Variant::RFC4122);
        }
    }

    #[test]
    fn a_clock_before_1970_makes_version_4_only() {
        let before = At(-1);
        assert_eq!(
            one(Version::V7, &[0; 10], &before),
            Err(UuidError::ClockBefore1970)
        );
        assert!(one(Version::V4, &[0; 16], &before).is_ok());
    }

    #[test]
    fn styles_change_the_text_and_not_the_ids() {
        let list = UuidList(vec![RFC_ID.parse().unwrap(); 2]);
        let text = |uppercase, no_hyphens| {
            list.text(Style {
                uppercase,
                no_hyphens,
            })
        };
        assert_eq!(
            text(false, false),
            "017f22e2-79b0-7cc3-98c4-dc0c0c07398f\n017f22e2-79b0-7cc3-98c4-dc0c0c07398f"
        );
        assert_eq!(
            text(true, false),
            "017F22E2-79B0-7CC3-98C4-DC0C0C07398F\n017F22E2-79B0-7CC3-98C4-DC0C0C07398F"
        );
        assert_eq!(
            text(false, true),
            "017f22e279b07cc398c4dc0c0c07398f\n017f22e279b07cc398c4dc0c0c07398f"
        );
        assert_eq!(
            text(true, true),
            "017F22E279B07CC398C4DC0C0C07398F\n017F22E279B07CC398C4DC0C0C07398F"
        );
    }

    #[test]
    fn a_source_that_fails_gives_no_list() {
        for version in [Version::V4, Version::V7] {
            let random = Bytes::new(&[7; 40]);
            let list = Generator::default().list(version, count(5), &random, &RFC_TIME);
            assert_eq!(list, Err(UuidError::NoRandomness));
        }
    }

    #[test]
    fn reads_and_refuses_counts() {
        for (text, expected) in [
            ("1", Ok(1)),
            (" 25\n", Ok(25)),
            ("0010", Ok(10)),
            ("10000", Ok(10_000)),
            ("0", Err(UuidError::TooFew)),
            ("-1", Err(UuidError::TooFew)),
            ("-99999999999999999999999", Err(UuidError::TooFew)),
            ("10001", Err(UuidError::TooMany)),
            ("99999999999999999999999", Err(UuidError::TooMany)),
            ("", Err(UuidError::NotANumber)),
            ("-", Err(UuidError::NotANumber)),
            ("+5", Err(UuidError::NotANumber)),
            ("five", Err(UuidError::NotANumber)),
            ("1.5", Err(UuidError::NotANumber)),
            ("1,000", Err(UuidError::NotANumber)),
            ("1e3", Err(UuidError::NotANumber)),
            ("\u{0665}", Err(UuidError::NotANumber)),
        ] {
            assert_eq!(
                text.parse::<Count>().map(|count| count.0),
                expected,
                "{text:?}"
            );
        }
        assert_eq!(Count::new(0), Err(UuidError::TooFew));
        assert_eq!(Count::new(10_001), Err(UuidError::TooMany));
    }

    #[test]
    fn says_that_version_7_reveals_the_time() {
        assert_eq!(
            Version::V7.note(),
            Some("Version 7 ids reveal when they were made.")
        );
        assert_eq!(Version::V4.note(), None);
    }

    proptest! {
        #[test]
        fn text_holds_exactly_the_ids(
            ids in prop::collection::vec(any::<u128>().prop_map(Uuid::from_u128), 1..40),
            uppercase: bool,
            no_hyphens: bool,
        ) {
            let text = UuidList(ids.clone()).text(Style { uppercase, no_hyphens });
            let read: Vec<Uuid> = text.split('\n').map(|line| line.parse().unwrap()).collect();
            prop_assert_eq!(read, ids);
        }

        #[test]
        fn reading_a_count_never_panics(text in ".*") {
            let _ = text.parse::<Count>();
        }
    }
}
