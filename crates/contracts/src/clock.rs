//! Time, so that a test can set it.

use std::time::Duration;

use crate::task::BoxFuture;
use crate::value::Timestamp;

pub trait Clock: Send + Sync {
    /// The computer's own time. The person can change it at any moment.
    fn now(&self) -> Timestamp;

    /// How long the computer has been on, with the time it was asleep. It never
    /// goes back and does not notice when the time is changed. Every process
    /// gets the same answer.
    fn elapsed(&self) -> Duration;

    /// Another text after each start of the computer. What was written down from
    /// `elapsed` still counts after the launcher starts again, but only while
    /// this is the same.
    fn boot(&self) -> String;

    /// The person's time zone as an IANA name, for example `Europe/Lisbon`.
    fn time_zone(&self) -> String;

    /// Can take longer than asked, because it stands still while the computer
    /// sleeps. Look at `elapsed` afterwards, and see `Power::watch`.
    fn wait(&self, time: Duration) -> BoxFuture<'_, ()>;

    fn moment(&self) -> Moment {
        Moment {
            now: self.now(),
            elapsed: self.elapsed(),
        }
    }
}

/// One moment on both clocks. `now` is to be shown, and `elapsed` measures.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Moment {
    pub now: Timestamp,
    pub elapsed: Duration,
}

impl Moment {
    /// Whether `time` has passed since this moment, asleep or awake. A clock
    /// that went back is that of another start of the computer, so then it is
    /// over too.
    pub fn is_over(self, time: Duration, now: Moment) -> bool {
        now.elapsed
            .checked_sub(self.elapsed)
            .is_none_or(|passed| passed >= time)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(now: i64, elapsed: u64) -> Moment {
        Moment {
            now: Timestamp(now),
            elapsed: Duration::from_millis(elapsed),
        }
    }

    #[test]
    fn only_the_clock_that_nobody_can_set_counts() {
        let limit = Duration::from_millis(100);
        let start = at(1000, 50);
        assert!(!start.is_over(limit, at(1000, 50)));
        assert!(!start.is_over(limit, at(1099, 149)));
        assert!(start.is_over(limit, at(1099, 150)));
        assert!(
            start.is_over(limit, at(1000, 150)),
            "the time was set back over a sleep"
        );
        assert!(!start.is_over(limit, at(i64::MAX, 51)));
        assert!(start.is_over(limit, at(1001, 49)), "the computer restarted");
    }
}
