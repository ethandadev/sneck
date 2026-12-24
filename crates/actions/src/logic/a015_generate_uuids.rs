//! Action 15: Generate UUIDs.

use std::str::FromStr;
use std::time::SystemTime;

use thiserror::Error;
use uuid::Uuid;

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

/// Makes a list from the ids that `next` gives. The app passes [`from_system`].
pub fn generate(
    version: Version,
    count: Count,
    mut next: impl FnMut(Version) -> Result<Uuid, UuidError>,
) -> Result<UuidList, UuidError> {
    (0..count.0)
        .map(|_| next(version))
        .collect::<Result<_, _>>()
        .map(UuidList)
}

/// One new id from the system's secure random source, and its clock for version 7.
///
/// Version 7 ids sort in the order they were made while the app keeps running.
/// Nothing is promised about the order of ids from two runs of the app.
pub fn from_system(version: Version) -> Result<Uuid, UuidError> {
    // The uuid crate panics where these two checks return an error.
    getrandom::fill(&mut [0; 16]).map_err(|_| UuidError::NoRandomness)?;
    if SystemTime::now() < SystemTime::UNIX_EPOCH {
        return Err(UuidError::ClockBefore1970);
    }
    Ok(match version {
        Version::V4 => Uuid::new_v4(),
        Version::V7 => Uuid::now_v7(),
    })
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use proptest::prelude::*;
    use uuid::Builder;

    use super::*;

    /// The example inputs of RFC 9562, appendix A.3 and A.6.
    fn from_rfc_9562(version: Version) -> Result<Uuid, UuidError> {
        Ok(match version {
            Version::V4 => Builder::from_random_bytes(
                0x9191_08F7_52D1_3320_5BAC_F847_DB41_48A8_u128.to_be_bytes(),
            ),
            Version::V7 => Builder::from_unix_timestamp_millis(
                1_645_557_742_000,
                &[0x0C, 0xC3, 0x18, 0xC4, 0xDC, 0x0C, 0x0C, 0x07, 0x39, 0x8F],
            ),
        }
        .into_uuid())
    }

    fn count(count: usize) -> Count {
        Count::new(count).unwrap()
    }

    #[test]
    fn gives_the_examples_of_rfc_9562() {
        let text = |version| {
            generate(version, count(1), from_rfc_9562)
                .unwrap()
                .text(Style::default())
        };
        assert_eq!(text(Version::V4), "919108f7-52d1-4320-9bac-f847db4148a8");
        assert_eq!(text(Version::V7), "017f22e2-79b0-7cc3-98c4-dc0c0c07398f");
    }

    #[test]
    fn shipped_version_7_ids_differ_and_are_sorted() {
        let list = generate(Version::V7, count(1_000), from_system).unwrap();
        let text = list.text(Style::default());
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
    fn shipped_version_4_ids_differ() {
        let list = generate(Version::V4, count(MAX_COUNT), from_system).unwrap();
        assert_eq!(list.ids().iter().collect::<HashSet<_>>().len(), MAX_COUNT);
        for id in list.ids() {
            assert_eq!(id.get_version_num(), 4);
            assert_eq!(id.get_variant(), uuid::Variant::RFC4122);
        }
    }

    /// With its "fast-rng" feature, uuid would use the rand crate instead of
    /// asking the system each time. Any crate in the workspace could turn it on.
    #[test]
    fn uuid_takes_its_random_bytes_from_the_system() {
        let lock = include_str!("../../../../Cargo.lock");
        let uuid = lock
            .split("[[package]]")
            .find(|package| package.contains("\nname = \"uuid\"\n"))
            .unwrap();
        assert!(uuid.contains("\n \"getrandom"), "{uuid}");
        assert!(!uuid.contains("\n \"rand"), "{uuid}");
        assert!(!uuid.contains("uuid-rng-internal-lib"), "{uuid}");
    }

    #[test]
    fn styles_change_the_text_and_not_the_ids() {
        let list = generate(Version::V7, count(2), from_rfc_9562).unwrap();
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
        let mut left = 3;
        let result = generate(Version::V4, count(5), |version| {
            left -= 1;
            if left == 0 {
                return Err(UuidError::NoRandomness);
            }
            from_rfc_9562(version)
        });
        assert_eq!(result, Err(UuidError::NoRandomness));
        assert_eq!(left, 0);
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
            let mut source = ids.iter().copied();
            let list = generate(Version::V4, count(ids.len()), |_| Ok(source.next().unwrap())).unwrap();
            let text = list.text(Style { uppercase, no_hyphens });
            let read: Vec<Uuid> = text.split('\n').map(|line| line.parse().unwrap()).collect();
            prop_assert_eq!(read, ids);
        }

        #[test]
        fn reading_a_count_never_panics(text in ".*") {
            let _ = text.parse::<Count>();
        }
    }
}
