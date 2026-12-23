//! The loop of the paste test: show the launcher, type, hide it, paste.
//!
//! The loop decides and counts. What it decides on comes from a [`Stage`], which
//! is the real computer in the app and a pretend one in the tests below. The
//! rule it must never break: paste only if the target is in front again, and
//! stop at the first sign that something went elsewhere.

use std::time::Duration;

use crate::marks::Marks;
use crate::outcome::{Outcome, Value, percentile};

/// Slower than this fails the test (docs/plan.md).
pub const SLOWEST_VISIBLE: Duration = Duration::from_millis(80);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stop {
    /// The owner pressed the hotkey during a run.
    Asked,
    /// The launcher did not appear, or not as the window that gets the keys.
    NotShown,
    /// A typed letter did not reach the launcher.
    NotTyped,
    /// Another window stayed in front.
    OtherWindow,
    /// Something else put new content on the clipboard, which is now the
    /// owner's and stays.
    NewClipboard,
    /// A paste was sent and did not arrive.
    Lost,
}

impl Stop {
    pub fn word(self) -> &'static str {
        match self {
            Self::Asked => "by the owner",
            Self::NotShown => "launcher not shown",
            Self::NotTyped => "typing did not arrive",
            Self::OtherWindow => "another window in front",
            Self::NewClipboard => "clipboard changed",
            Self::Lost => "paste did not arrive",
        }
    }
}

/// How a paste ended, as far as the sender can tell.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sent {
    Sent,
    /// The target was not in front or a key was still down, so nothing was sent.
    /// The real app then asks you to press the keys yourself.
    Left,
    NewClipboard,
}

pub trait Stage {
    /// Presses the hotkey and waits until the launcher is drawn and has the
    /// keyboard. Returns how long that took.
    fn show(&mut self, round: u32) -> Result<Duration, Stop>;
    /// Types a word and Enter. Returns once both reached the launcher.
    fn type_word(&mut self, round: u32) -> Result<(), Stop>;
    /// Puts the text on the clipboard, hides the launcher, waits for the target
    /// and pastes.
    fn paste(&mut self, text: &str) -> Sent;
    /// Waits for the mark. A target that cannot be read during a run is counted
    /// at the end and says true here.
    fn arrived(&mut self, marks: &Marks, round: u32) -> bool;
    /// Everything the target holds, read at the end.
    fn text(&mut self) -> Option<String>;
    /// Told before each round, to show how far the run is.
    fn progress(&mut self, done: u32, total: u32);
}

pub struct Tally {
    pub total: u32,
    pub sent: Vec<u32>,
    pub left: u32,
    pub visible: Vec<Duration>,
    pub stop: Option<Stop>,
    pub text: Option<String>,
}

/// How many rounds in a row may leave the paste to the owner before the run ends.
const LEFT_IN_A_ROW: u32 = 3;

pub fn run(stage: &mut dyn Stage, marks: &Marks, total: u32) -> Tally {
    let mut tally = Tally {
        total,
        sent: Vec::new(),
        left: 0,
        visible: Vec::new(),
        stop: None,
        text: None,
    };
    let mut left_in_a_row = 0;
    for round in 1..=total {
        stage.progress(round - 1, total);
        match one(stage, marks, round, &mut tally) {
            Ok(Sent::Left) => {
                left_in_a_row += 1;
                tally.left += 1;
            }
            Ok(_) => left_in_a_row = 0,
            Err(stop) => tally.stop = Some(stop),
        }
        if left_in_a_row == LEFT_IN_A_ROW {
            tally.stop = Some(Stop::OtherWindow);
        }
        if tally.stop.is_some() {
            break;
        }
    }
    tally.text = stage.text();
    tally
}

fn one(stage: &mut dyn Stage, marks: &Marks, round: u32, tally: &mut Tally) -> Result<Sent, Stop> {
    tally.visible.push(stage.show(round)?);
    stage.type_word(round)?;
    let sent = stage.paste(&marks.pasted(round));
    match sent {
        Sent::NewClipboard => return Err(Stop::NewClipboard),
        Sent::Sent => {
            tally.sent.push(round);
            if !stage.arrived(marks, round) {
                return Err(Stop::Lost);
            }
        }
        Sent::Left => {}
    }
    Ok(sent)
}

impl Tally {
    pub fn outcome(&self, marks: &Marks) -> Outcome {
        let count = marks.count(self.text.as_deref().unwrap_or_default(), &self.sent);
        let fast = percentile(&self.visible, 95).is_some_and(|time| time <= SLOWEST_VISIBLE);
        let clean = count.missing + count.repeated + count.stray + count.passed_on == 0;
        let complete = count.once + self.left == self.total;
        let passed = self.stop.is_none()
            && self.text.is_some()
            && complete
            && clean
            && count.in_order
            && fast;

        let mut outcome = Outcome::passed_if(passed)
            .with("pasted", Value::Of(count.once, self.total))
            .with("left to you", self.left)
            .with("missing", count.missing)
            .with("repeated", count.repeated)
            .with("stray characters", count.stray)
            .with("keys passed on", count.passed_on)
            .with("in order", count.in_order)
            .with(
                "visible middle, 95%, longest",
                Value::Times(self.visible.clone()),
            );
        if self.text.is_none() {
            outcome = outcome.with("read back", false);
        }
        if let Some(stop) = self.stop {
            outcome = outcome.with("stopped", stop.word());
        }
        outcome
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::outcome::Verdict;

    /// A pretend computer. `fault` says in which round something goes wrong.
    #[derive(Default)]
    struct Pretend {
        held: String,
        fault: Option<(u32, Fault)>,
        round: u32,
        slow: bool,
        pastes: u32,
        unreadable: bool,
    }

    #[derive(Clone, Copy, PartialEq)]
    enum Fault {
        HotkeyByOwner,
        NotShown,
        TypedElsewhere,
        OtherWindow,
        OtherWindowForGood,
        NewClipboard,
        Lost,
        Twice,
        Passed,
    }

    impl Pretend {
        fn with(round: u32, fault: Fault) -> Self {
            Self {
                fault: Some((round, fault)),
                ..Self::default()
            }
        }

        fn has(&self, fault: Fault) -> bool {
            self.fault == Some((self.round, fault))
        }
    }

    impl Stage for Pretend {
        fn show(&mut self, round: u32) -> Result<Duration, Stop> {
            self.round = round;
            if self.has(Fault::HotkeyByOwner) {
                return Err(Stop::Asked);
            }
            if self.has(Fault::NotShown) {
                return Err(Stop::NotShown);
            }
            Ok(Duration::from_millis(if self.slow { 120 } else { 30 }))
        }

        fn type_word(&mut self, _: u32) -> Result<(), Stop> {
            if self.has(Fault::TypedElsewhere) {
                self.held.push('l');
                return Err(Stop::NotTyped);
            }
            Ok(())
        }

        fn paste(&mut self, text: &str) -> Sent {
            let for_good =
                matches!(self.fault, Some((from, Fault::OtherWindowForGood)) if self.round >= from);
            if self.has(Fault::OtherWindow) || for_good {
                return Sent::Left;
            }
            if self.has(Fault::NewClipboard) {
                return Sent::NewClipboard;
            }
            self.pastes += 1;
            if self.has(Fault::Passed) {
                self.held.push('\u{16}');
            } else if !self.has(Fault::Lost) {
                self.held.push_str(text);
            }
            if self.has(Fault::Twice) {
                self.held.push_str(text);
            }
            Sent::Sent
        }

        fn arrived(&mut self, marks: &Marks, round: u32) -> bool {
            marks.arrived(&self.held, round)
        }

        fn text(&mut self) -> Option<String> {
            (!self.unreadable).then(|| self.held.clone())
        }

        fn progress(&mut self, _: u32, _: u32) {}
    }

    fn try_with(mut stage: Pretend) -> (Outcome, u32, Option<Stop>) {
        let marks = Marks::new([9, 8, 7, 6]);
        let tally = run(&mut stage, &marks, 50);
        (tally.outcome(&marks), stage.pastes, tally.stop)
    }

    #[test]
    fn fifty_good_rounds_pass() {
        let (outcome, pastes, stop) = try_with(Pretend::default());
        assert_eq!((outcome.verdict, pastes, stop), (Verdict::Pass, 50, None));
        assert!(outcome.facts().contains(&"pasted 50 of 50".to_owned()));
    }

    #[test]
    fn a_paste_left_to_the_owner_is_no_failure() {
        let (outcome, pastes, stop) = try_with(Pretend::with(7, Fault::OtherWindow));
        assert_eq!((outcome.verdict, pastes, stop), (Verdict::Pass, 49, None));
        assert!(outcome.facts().contains(&"left to you 1".to_owned()));
    }

    #[test]
    fn nothing_is_pasted_after_the_first_sign_of_trouble() {
        for (fault, stop, pastes) in [
            (Fault::HotkeyByOwner, Stop::Asked, 6),
            (Fault::NotShown, Stop::NotShown, 6),
            (Fault::TypedElsewhere, Stop::NotTyped, 6),
            (Fault::OtherWindowForGood, Stop::OtherWindow, 6),
            (Fault::NewClipboard, Stop::NewClipboard, 6),
            (Fault::Lost, Stop::Lost, 7),
            (Fault::Passed, Stop::Lost, 7),
        ] {
            let (outcome, sent, stopped) = try_with(Pretend::with(7, fault));
            assert_eq!(outcome.verdict, Verdict::Fail);
            assert_eq!((stopped, sent), (Some(stop), pastes));
        }
    }

    #[test]
    fn a_double_paste_fails_at_the_end() {
        let (outcome, _, stop) = try_with(Pretend::with(7, Fault::Twice));
        assert_eq!((outcome.verdict, stop), (Verdict::Fail, None));
        assert!(outcome.facts().contains(&"repeated 1".to_owned()));
    }

    #[test]
    fn a_slow_launcher_or_an_unreadable_target_fails() {
        let slow = Pretend {
            slow: true,
            ..Pretend::default()
        };
        assert_eq!(try_with(slow).0.verdict, Verdict::Fail);
        let unreadable = Pretend {
            unreadable: true,
            ..Pretend::default()
        };
        let (outcome, ..) = try_with(unreadable);
        assert_eq!(outcome.verdict, Verdict::Fail);
        assert!(outcome.facts().contains(&"read back no".to_owned()));
    }
}
