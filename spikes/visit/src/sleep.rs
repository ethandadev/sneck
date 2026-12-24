//! Whether the computer really slept when the test notification came due. The
//! test looks at the clock twice a second, and what it could not look at shows
//! when the computer was asleep.

use std::time::Duration;

use crate::outcome::{Outcome, Value, Verdict};
use crate::plan::System;

/// The sleep has to begin and end this far from the moment it is about.
const MARGIN: Duration = Duration::from_secs(2);
/// A shorter pause can have another reason.
const SHORTEST: Duration = Duration::from_secs(30);
/// Windows drops a scheduled notification that it could not show within five
/// minutes (Microsoft Learn, "Schedule an app notification").
const WINDOWS_WAITS: Duration = Duration::from_secs(5 * 60);

/// Whether the system shows notifications of Sneck.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Allowed {
    Yes,
    No,
    /// It did not say, and why.
    Unknown(Value),
}

impl Allowed {
    pub fn value(self) -> Value {
        match self {
            Self::Yes => Value::Word("on"),
            Self::No => Value::Word("off"),
            Self::Unknown(why) => why,
        }
    }
}

/// How often the owner saw the notification.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Seen {
    Never,
    Once,
    More,
}

pub struct Watch {
    due: Duration,
    last: Duration,
    /// The pause that covers the moment.
    pause: Option<(Duration, Duration)>,
}

impl Watch {
    /// `due` and every time below count from the moment of scheduling.
    pub fn new(due: Duration) -> Self {
        Self {
            due,
            last: Duration::ZERO,
            pause: None,
        }
    }

    /// Call it about twice a second with the time on the wall.
    pub fn look(&mut self, now: Duration) {
        if self.last + MARGIN <= self.due && now >= self.due + MARGIN {
            self.pause = Some((self.last, now));
        }
        self.last = now;
    }

    /// `asleep` is what the clocks of the system say about the whole time.
    pub fn outcome(&self, system: System, seen: Seen, asleep: Duration) -> Outcome {
        let outcome = match (self.pause, seen) {
            (None, _) => Outcome::not_proved("awake when it came due"),
            (Some((from, to)), _) if to - from < SHORTEST => {
                Outcome::not_proved("the sleep was too short")
            }
            (Some((_, to)), Seen::Never)
                if system == System::Windows && to > self.due + WINDOWS_WAITS =>
            {
                Outcome::not_proved("the sleep was too long for Windows")
            }
            (_, Seen::Once) => Outcome::new(Verdict::Pass),
            (_, Seen::Never | Seen::More) => Outcome::new(Verdict::Fail),
        };
        let mut outcome = outcome.with(
            "seen",
            match seen {
                Seen::Once => "once",
                Seen::More => "more than once",
                Seen::Never => "never",
            },
        );
        if let Some((from, to)) = self.pause {
            outcome = outcome
                .with("paused seconds", seconds(to - from))
                .with("woke seconds after it came due", seconds(to - self.due));
        }
        outcome.with("asleep seconds", seconds(asleep))
    }
}

fn seconds(time: Duration) -> i64 {
    i64::try_from(time.as_secs()).unwrap_or(i64::MAX)
}

#[cfg(test)]
mod tests {
    use super::*;

    const DUE: Duration = Duration::from_secs(60);

    /// Looks twice a second until `end`, except while asleep.
    fn watch(asleep: std::ops::Range<u64>, end: u64) -> Watch {
        let mut watch = Watch::new(DUE);
        for half in 0..=end * 2 {
            let now = Duration::from_millis(half * 500);
            if !asleep.contains(&now.as_secs()) {
                watch.look(now);
            }
        }
        watch
    }

    fn verdict(asleep: std::ops::Range<u64>, system: System, seen: Seen) -> Verdict {
        let end = asleep.end.max(75);
        let slept = Duration::from_secs(asleep.end - asleep.start);
        watch(asleep, end).outcome(system, seen, slept).verdict
    }

    #[test]
    fn once_after_a_sleep_over_the_moment_passes() {
        for system in [System::Macos, System::Windows] {
            assert_eq!(verdict(20..120, system, Seen::Once), Verdict::Pass);
            assert_eq!(verdict(20..120, system, Seen::Never), Verdict::Fail);
            assert_eq!(verdict(20..120, system, Seen::More), Verdict::Fail);
        }
    }

    #[test]
    fn a_sleep_before_or_after_the_moment_proves_nothing() {
        for asleep in [0..0, 10..45, 65..185, 59..180, 20..61] {
            for seen in [Seen::Once, Seen::Never, Seen::More] {
                let verdict = verdict(asleep.clone(), System::Macos, seen);
                assert_eq!(verdict, Verdict::NotProved, "{asleep:?}");
            }
        }
        let outcome = watch(65..185, 185).outcome(System::Macos, Seen::Once, DUE);
        assert_eq!(
            outcome.facts(),
            [
                "not proved because awake when it came due",
                "seen once",
                "asleep seconds 60"
            ]
        );
    }

    #[test]
    fn a_short_pause_is_no_sleep() {
        let verdict = verdict(55..70, System::Macos, Seen::Once);
        assert_eq!(verdict, Verdict::NotProved);
    }

    #[test]
    fn windows_may_drop_it_after_five_minutes() {
        let long = 20..420;
        assert_eq!(
            verdict(long.clone(), System::Windows, Seen::Never),
            Verdict::NotProved
        );
        assert_eq!(
            verdict(long.clone(), System::Windows, Seen::Once),
            Verdict::Pass
        );
        assert_eq!(verdict(long, System::Macos, Seen::Never), Verdict::Fail);
    }

    #[test]
    fn the_result_says_when_the_computer_woke() {
        let slept = Duration::from_secs(100);
        let outcome = watch(20..120, 120).outcome(System::Windows, Seen::Once, slept);
        assert_eq!(
            outcome.facts(),
            [
                "seen once",
                "paused seconds 100",
                "woke seconds after it came due 60",
                "asleep seconds 100"
            ]
        );
    }
}
