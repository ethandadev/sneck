//! What a test found, in a form that cannot hold anything personal.
//!
//! Every fact is a label from this program with numbers, a yes or no, a word
//! from this program or a system version. There is no way to put a window title,
//! a path, a name or typed text into one.

use std::fmt;
use std::time::Duration;

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Verdict {
    Pass,
    Fail,
    /// The test ran, but it did not see what it is about. Neither a pass nor a fail
    /// may be read into it.
    NotProved,
    /// The test ran, and there is nothing to pass or fail.
    Info,
    Skipped,
    NotRun,
}

impl Verdict {
    /// Whether the owner gets to see what was found and can repeat the test, before
    /// the visit goes on.
    pub fn needs_a_look(self) -> bool {
        match self {
            Self::Fail | Self::NotProved | Self::NotRun => true,
            Self::Pass | Self::Info | Self::Skipped => false,
        }
    }
}

impl fmt::Display for Verdict {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::Pass => "pass",
            Self::Fail => "FAIL",
            Self::NotProved => "not proved",
            Self::Info => "info",
            Self::Skipped => "skipped",
            Self::NotRun => "not run",
        })
    }
}

/// A system or program version. Everything but digits, letters, dots and
/// underscores is dropped, and it is cut after 24 characters.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Version(String);

impl Version {
    pub fn new(text: &str) -> Self {
        let kept = text
            .trim()
            .trim_start_matches('v')
            .chars()
            .filter(|character| character.is_ascii_alphanumeric() || "._".contains(*character))
            .take(24)
            .collect();
        Self(kept)
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Value {
    Count(i64),
    Of(u32, u32),
    YesNo(bool),
    Word(&'static str),
    Version(Version),
    /// The number of an error of Windows, in the form that Microsoft writes it.
    Error(i32),
    /// The middle, the 95th of 100 and the longest of these times.
    Times(Vec<Duration>),
}

impl From<u32> for Value {
    fn from(count: u32) -> Self {
        Self::Count(count.into())
    }
}

impl From<i64> for Value {
    fn from(count: i64) -> Self {
        Self::Count(count)
    }
}

impl From<bool> for Value {
    fn from(yes: bool) -> Self {
        Self::YesNo(yes)
    }
}

impl From<&'static str> for Value {
    fn from(word: &'static str) -> Self {
        Self::Word(word)
    }
}

impl From<Version> for Value {
    fn from(version: Version) -> Self {
        Self::Version(version)
    }
}

/// The time that `percent` of the times do not exceed.
pub fn percentile(times: &[Duration], percent: usize) -> Option<Duration> {
    let mut sorted = times.to_vec();
    sorted.sort_unstable();
    let rank = (sorted.len() * percent).div_ceil(100).max(1);
    sorted.get(rank - 1).copied()
}

pub fn milliseconds(time: Duration) -> f64 {
    time.as_secs_f64() * 1000.0
}

impl fmt::Display for Value {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Count(count) => write!(formatter, "{count}"),
            Self::Of(part, whole) => write!(formatter, "{part} of {whole}"),
            Self::YesNo(true) => formatter.write_str("yes"),
            Self::YesNo(false) => formatter.write_str("no"),
            Self::Word(word) => formatter.write_str(word),
            Self::Version(version) => formatter.write_str(version.as_str()),
            Self::Error(number) => write!(formatter, "0x{number:08X}"),
            Self::Times(times) => {
                let at = |percent| percentile(times, percent).map_or(0.0, milliseconds);
                let (middle, most, longest) = (at(50), at(95), at(100));
                write!(formatter, "{middle:.0}, {most:.0}, {longest:.0} ms")
            }
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Outcome {
    pub verdict: Verdict,
    /// Written by [`Outcome::with`] only, so they hold labels and values.
    facts: Vec<String>,
}

impl Outcome {
    pub fn new(verdict: Verdict) -> Self {
        Self {
            verdict,
            facts: Vec::new(),
        }
    }

    pub fn passed_if(passed: bool) -> Self {
        Self::new(if passed { Verdict::Pass } else { Verdict::Fail })
    }

    /// A test that could not go on, and why.
    pub fn stopped(why: &'static str) -> Self {
        Self::new(Verdict::NotRun).with("stopped", why)
    }

    /// A test that did not see what it is about, and why.
    pub fn not_proved(why: &'static str) -> Self {
        Self::new(Verdict::NotProved).with("because", why)
    }

    /// Takes a pass back, because something the test needs was not seen. A result
    /// that is no pass stays as it is.
    pub fn doubt(mut self, why: &'static str) -> Self {
        if !matches!(self.verdict, Verdict::Pass | Verdict::NotProved) {
            return self;
        }
        self.verdict = Verdict::NotProved;
        self.with("because", why)
    }

    /// Something went wrong, whatever else the test found.
    pub fn failed(mut self) -> Self {
        self.verdict = Verdict::Fail;
        self
    }

    /// Adds what another part of the same test found.
    pub fn and(mut self, other: Self) -> Self {
        self.facts.extend(other.facts);
        self
    }

    pub fn with(mut self, label: &'static str, value: impl Into<Value>) -> Self {
        self.facts.push(format!("{label} {}", value.into()));
        self
    }

    pub fn facts(&self) -> &[String] {
        &self.facts
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn times(milliseconds: impl IntoIterator<Item = u64>) -> Vec<Duration> {
        milliseconds
            .into_iter()
            .map(Duration::from_millis)
            .collect()
    }

    #[test]
    fn percentiles_use_the_nearest_rank() {
        let times = times((1..=50).rev());
        assert_eq!(percentile(&times, 50), Some(Duration::from_millis(25)));
        assert_eq!(percentile(&times, 95), Some(Duration::from_millis(48)));
        assert_eq!(percentile(&times, 100), Some(Duration::from_millis(50)));
        assert_eq!(percentile(&[], 95), None);
    }

    #[test]
    fn the_owner_can_repeat_everything_that_is_not_settled() {
        for (verdict, repeat) in [
            (Verdict::Pass, false),
            (Verdict::Fail, true),
            (Verdict::NotProved, true),
            (Verdict::Info, false),
            (Verdict::Skipped, false),
            (Verdict::NotRun, true),
        ] {
            assert_eq!(verdict.needs_a_look(), repeat, "{verdict}");
        }
    }

    #[test]
    fn facts_are_short_lines() {
        let outcome = Outcome::passed_if(true)
            .with("pasted", Value::Of(49, 50))
            .with("visible", Value::Times(times([20, 30, 40])))
            .with("reduced motion", false)
            .with("system", Version::new("26.5"));
        assert_eq!(
            outcome.facts(),
            [
                "pasted 49 of 50",
                "visible 30, 40, 40 ms",
                "reduced motion no",
                "system 26.5"
            ]
        );
    }

    #[test]
    fn a_doubt_takes_back_a_pass_and_never_a_fail() {
        let doubted = |passed| Outcome::passed_if(passed).doubt("nobody looked");
        assert_eq!(doubted(true).verdict, Verdict::NotProved);
        assert_eq!(doubted(false), Outcome::passed_if(false));
        assert_eq!(doubted(true).failed().verdict, Verdict::Fail);
        assert_eq!(doubted(true).facts(), ["because nobody looked"]);
    }

    #[test]
    fn an_error_of_windows_looks_like_in_its_documentation() {
        let outcome = Outcome::passed_if(true).with("error", Value::Error(-2_147_023_728));
        assert_eq!(outcome.facts(), ["error 0x80070490"]);
    }

    #[test]
    fn a_version_cannot_carry_a_path_or_a_sentence() {
        assert_eq!(Version::new("v26.15.1\n").as_str(), "26.15.1");
        let odd = Version::new("/Users/somebody/Library/a b@c and much more text");
        assert!(!odd.as_str().contains(['/', ' ', '@']));
        assert_eq!(odd.as_str().len(), 24);
    }
}
