//! The loop of the paste test: show the launcher, type, hide it, paste.
//!
//! The loop decides and counts. What it decides on comes from a [`Stage`], which
//! is the real computer in the app and a pretend one in the tests below. The
//! rule it must never break: paste only if the target is in front again, and
//! stop at the first sign that something went elsewhere.
//!
//! A pass means that every paste was sent and seen in the target. If something
//! went wrong, the test fails. If the run ended for a reason that says nothing
//! about the launcher, or if a paste was not seen, it is not proved.

use std::time::Duration;

use crate::marks::Marks;
use crate::outcome::{Outcome, Value, percentile};

/// Slower than this fails the test (docs/plan.md).
pub const SLOWEST_VISIBLE: Duration = Duration::from_millis(80);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stop {
    /// The owner pressed the hotkey during a run.
    Asked,
    /// The launcher did not appear.
    NotShown,
    /// The launcher appeared, and another window kept the keyboard.
    NoKeyboard,
    /// A typed letter did not reach the launcher.
    NotTyped,
    /// The target did not come back to the front.
    OtherWindow,
    /// Somebody held a key down.
    KeyHeld,
    /// Something else put new content on the clipboard, which is now the
    /// owner's and stays.
    NewClipboard,
    /// The test text could not be put on the clipboard.
    ClipboardBusy,
    /// A paste was sent and did not arrive.
    Lost,
}

impl Stop {
    pub fn word(self) -> &'static str {
        match self {
            Self::Asked => "by the owner",
            Self::NotShown => "launcher not shown",
            Self::NoKeyboard => "launcher without the keyboard",
            Self::NotTyped => "typing did not arrive",
            Self::OtherWindow => "another window in front",
            Self::KeyHeld => "a key was held down",
            Self::NewClipboard => "something else was copied",
            Self::ClipboardBusy => "clipboard could not be written",
            Self::Lost => "paste did not arrive",
        }
    }

    /// Whether this is what the test looks for. The others come from the owner or
    /// from another program.
    fn is_a_failure(self) -> bool {
        match self {
            Self::NotShown | Self::NoKeyboard | Self::NotTyped | Self::OtherWindow | Self::Lost => {
                true
            }
            Self::Asked | Self::KeyHeld | Self::NewClipboard | Self::ClipboardBusy => false,
        }
    }
}

/// How a paste ended, as far as the sender can tell.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sent {
    Sent,
    /// The target was not in front, so nothing was sent. The finished app then asks
    /// you to press the keys yourself. This one cannot, so it never counts as good.
    Left,
    /// A key was still down, so nothing was sent.
    KeyHeld,
    NewClipboard,
    ClipboardBusy,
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
    pub held: u32,
    pub visible: Vec<Duration>,
    pub stop: Option<Stop>,
    pub text: Option<String>,
}

/// How many rounds may leave the paste out before the run ends. That often, it is
/// no accident.
const TOO_MANY_LEFT: u32 = 3;

pub fn run(stage: &mut dyn Stage, marks: &Marks, total: u32) -> Tally {
    let mut tally = Tally {
        total,
        sent: Vec::new(),
        left: 0,
        held: 0,
        visible: Vec::new(),
        stop: None,
        text: None,
    };
    for round in 1..=total {
        stage.progress(round - 1, total);
        match one(stage, marks, round, &mut tally) {
            Ok(Sent::Left) => tally.left += 1,
            Ok(Sent::KeyHeld) => tally.held += 1,
            Ok(_) => {}
            Err(stop) => tally.stop = Some(stop),
        }
        if tally.left == TOO_MANY_LEFT {
            tally.stop = Some(Stop::OtherWindow);
        } else if tally.held == TOO_MANY_LEFT {
            tally.stop = Some(Stop::KeyHeld);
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
        Sent::ClipboardBusy => return Err(Stop::ClipboardBusy),
        Sent::Sent => {
            tally.sent.push(round);
            if !stage.arrived(marks, round) {
                return Err(Stop::Lost);
            }
        }
        Sent::Left | Sent::KeyHeld => {}
    }
    Ok(sent)
}

impl Tally {
    pub fn outcome(&self, marks: &Marks) -> Outcome {
        let slow = percentile(&self.visible, 95).is_some_and(|time| time > SLOWEST_VISIBLE);
        let count = self
            .text
            .as_deref()
            .map(|text| marks.count(text, &self.sent));
        let wrong = count.as_ref().is_some_and(|count| {
            count.missing + count.repeated + count.stray + count.passed_on > 0 || !count.in_order
        });
        let once = count.as_ref().map_or(0, |count| count.once);

        let mut outcome =
            Outcome::passed_if(!slow && !wrong && !self.stop.is_some_and(Stop::is_a_failure))
                .with("sent", Value::Of(self.sent.len() as u32, self.total));
        if let Some(count) = count {
            outcome = outcome
                .with("pasted", Value::Of(count.once, self.total))
                .with("missing", count.missing)
                .with("repeated", count.repeated)
                .with("stray characters", count.stray)
                .with("keys passed on", count.passed_on)
                .with("in order", count.in_order);
        }
        outcome = outcome
            .with("left out, other window", self.left)
            .with("left out, key held", self.held)
            .with(
                "visible middle, 95%, longest",
                Value::Times(self.visible.clone()),
            );
        if let Some(stop) = self.stop {
            outcome = outcome.with("stopped", stop.word());
        }
        if self.text.is_none() {
            outcome
                .with("read back", false)
                .doubt("the text could not be read back")
        } else if once < self.total {
            outcome.doubt("not every paste was sent and seen")
        } else {
            outcome
        }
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
        /// Two of three pastes are left out.
        OtherWindowOften,
        KeyHeld,
        KeyHeldForGood,
        NewClipboard,
        ClipboardBusy,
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

        fn has_since(&self, fault: Fault) -> bool {
            matches!(self.fault, Some((from, found)) if found == fault && self.round >= from)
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
            let often = self.has_since(Fault::OtherWindowOften) && !self.round.is_multiple_of(3);
            if self.has(Fault::OtherWindow) || often {
                return Sent::Left;
            }
            if self.has(Fault::KeyHeld) || self.has_since(Fault::KeyHeldForGood) {
                return Sent::KeyHeld;
            }
            if self.has(Fault::NewClipboard) {
                return Sent::NewClipboard;
            }
            if self.has(Fault::ClipboardBusy) {
                return Sent::ClipboardBusy;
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
    fn a_paste_that_was_left_out_proves_nothing() {
        for (fault, fact) in [
            (Fault::OtherWindow, "left out, other window 1"),
            (Fault::KeyHeld, "left out, key held 1"),
        ] {
            let (outcome, pastes, stop) = try_with(Pretend::with(7, fault));
            let expected = (Verdict::NotProved, 49, None);
            assert_eq!((outcome.verdict, pastes, stop), expected);
            assert!(outcome.facts().contains(&fact.to_owned()));
        }
    }

    #[test]
    fn a_target_that_often_stays_away_fails() {
        // The rounds 3 and 6 of these are good, so there are never three in a row.
        let (outcome, pastes, stop) = try_with(Pretend::with(1, Fault::OtherWindowOften));
        let expected = (Verdict::Fail, 1, Some(Stop::OtherWindow));
        assert_eq!((outcome.verdict, pastes, stop), expected);
    }

    #[test]
    fn nothing_is_pasted_after_the_first_sign_of_trouble() {
        use Verdict::{Fail, NotProved};
        for (fault, stop, pastes, verdict) in [
            (Fault::HotkeyByOwner, Stop::Asked, 6, NotProved),
            (Fault::NotShown, Stop::NotShown, 6, Fail),
            (Fault::TypedElsewhere, Stop::NotTyped, 6, Fail),
            (Fault::KeyHeldForGood, Stop::KeyHeld, 6, NotProved),
            (Fault::NewClipboard, Stop::NewClipboard, 6, NotProved),
            (Fault::ClipboardBusy, Stop::ClipboardBusy, 6, NotProved),
            (Fault::Lost, Stop::Lost, 7, Fail),
            (Fault::Passed, Stop::Lost, 7, Fail),
        ] {
            let (outcome, sent, stopped) = try_with(Pretend::with(7, fault));
            assert_eq!(outcome.verdict, verdict, "{stop:?}");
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
    fn a_slow_launcher_fails_and_an_unreadable_target_proves_nothing() {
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
        assert_eq!(outcome.verdict, Verdict::NotProved);
        let facts = outcome.facts().join(", ");
        assert!(facts.contains("sent 50 of 50"), "{facts}");
        assert!(!facts.contains("pasted"), "{facts}");
    }
}
