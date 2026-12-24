//! The first press of the hotkey, which the owner does. It decides what a press
//! that did not start the run says about the launcher.

use crate::borrowed::{Blocked, Copied};
use crate::outcome::{Outcome, Verdict};

/// Why a first press did not start the run.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Miss {
    // What the launcher should have done.
    NotShown,
    NoKeyboard,
    /// The other window did not come back to the front.
    NotBack,
    /// It came back, and its text field had the keyboard before and not anymore.
    KeyboardNotBack,
    // What the owner can do differently.
    OurWindow,
    KeyHeld,
    NotElectron,
    NotInTheField,
    NotFullScreen,
    NotConnected,
    NotInTheTerminal,
    NotEmpty,
    /// The test word that was pasted could not be copied back.
    NotCopied,
    /// The owner copied something after the test had started.
    JustCopied,
    /// The target lost the front when the test app gave up its icon in the Dock.
    IconGone,
    // What the clipboard does not allow.
    NotKept,
    ClipboardBusy,
}

impl Miss {
    pub const ALL: [Self; 17] = [
        Self::NotShown,
        Self::NoKeyboard,
        Self::NotBack,
        Self::KeyboardNotBack,
        Self::OurWindow,
        Self::KeyHeld,
        Self::NotElectron,
        Self::NotInTheField,
        Self::NotFullScreen,
        Self::NotConnected,
        Self::NotInTheTerminal,
        Self::NotEmpty,
        Self::NotCopied,
        Self::JustCopied,
        Self::IconGone,
        Self::NotKept,
        Self::ClipboardBusy,
    ];

    pub fn blames_the_launcher(self) -> bool {
        matches!(
            self,
            Self::NotShown | Self::NoKeyboard | Self::NotBack | Self::KeyboardNotBack
        )
    }

    pub fn word(self) -> &'static str {
        match self {
            Self::NotShown => "launcher not shown",
            Self::NoKeyboard => "launcher without the keyboard",
            Self::NotBack => "other window did not come back",
            Self::KeyboardNotBack => "text field did not get the keyboard back",
            Self::OurWindow => "test app was in front",
            Self::KeyHeld => "a key was held down",
            Self::NotElectron => "not an Electron app",
            Self::NotInTheField => "text field without the keyboard",
            Self::NotFullScreen => "not in full screen",
            Self::NotConnected => "terminal program not started",
            Self::NotInTheTerminal => "keys did not reach the terminal",
            Self::NotEmpty => "text area not empty",
            Self::NotCopied => "test word not copied back",
            Self::JustCopied => "something else was copied",
            Self::IconGone => "the Dock icon went away and the other window lost the front",
            Self::NotKept => "clipboard could not be kept",
            Self::ClipboardBusy => "clipboard could not be written",
        }
    }
}

impl From<Blocked> for Miss {
    fn from(blocked: Blocked) -> Self {
        match blocked {
            Blocked::Newer => Self::JustCopied,
            Blocked::Busy => Self::ClipboardBusy,
        }
    }
}

/// What the text area of an Electron app holds around the first press.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Field {
    Empty,
    /// Only the first mark of this run, which has now been copied back.
    FirstMark,
}

impl Field {
    /// Reads it from everything that could be copied out of the text area.
    pub fn of(copied: &Copied, first_mark: &str) -> Result<Self, Miss> {
        match copied {
            Copied::Text(text) if text.trim() == first_mark => Ok(Self::FirstMark),
            // Some editors copy an empty line when nothing is selected.
            Copied::Text(text) if text.trim().is_empty() => Ok(Self::Empty),
            Copied::Nothing => Ok(Self::Empty),
            Copied::Text(_) | Copied::Unreadable => Err(Miss::NotEmpty),
            Copied::Blocked(why) => Err((*why).into()),
        }
    }
}

/// This many times, the launcher gets no other chance.
const ENOUGH: u32 = 2;

#[derive(Default)]
pub struct Presses {
    seen: u32,
    /// How often the launcher was to blame, and for what the last time.
    failed: u32,
    failure: Option<Miss>,
    last: Option<Miss>,
    /// The owner pressed the hotkey, and this app was never told.
    unheard: bool,
}

impl Presses {
    /// Counts a press. False if the test has to end.
    pub fn missed(&mut self, miss: Miss) -> bool {
        self.seen += 1;
        self.last = Some(miss);
        if miss.blames_the_launcher() {
            self.failed += 1;
            self.failure = Some(miss);
        }
        self.failed < ENOUGH
    }

    /// Whether the system has reported no press at all.
    pub fn none_seen(&self) -> bool {
        self.seen == 0
    }

    /// Only the owner can tell that the hotkey did nothing.
    pub fn did_nothing(&mut self) {
        self.unheard = true;
    }

    /// The result if the run never started.
    pub fn without_a_run(&self) -> Outcome {
        if self.unheard {
            return Outcome::new(Verdict::Fail).with("first press", "hotkey did nothing");
        }
        let outcome = match (self.failure, self.last) {
            (Some(miss), _) => Outcome::new(Verdict::Fail).with("first press", miss.word()),
            (None, Some(miss)) => {
                Outcome::not_proved("the run never started").with("first press", miss.word())
            }
            (None, None) => Outcome::new(Verdict::Skipped),
        };
        outcome.with("presses seen", self.seen)
    }

    /// Adds to the result of a run what the first presses showed.
    pub fn note(&self, outcome: Outcome) -> Outcome {
        match self.failure {
            Some(miss) => outcome
                .with("failed first presses", self.failed)
                .doubt(miss.word()),
            None => outcome,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::marks::Marks;

    #[test]
    fn the_first_mark_from_an_earlier_press_is_not_taken_for_text_of_the_owner() {
        let marks = Marks::new([1, 2, 3, 4]);
        let first = marks.mark(0);
        let text = |text: &str| Copied::Text(text.to_owned());
        for (copied, expected) in [
            (text(&marks.pasted(0)), Ok(Field::FirstMark)),
            (text("\n"), Ok(Field::Empty)),
            (Copied::Nothing, Ok(Field::Empty)),
            (text("a note of the owner"), Err(Miss::NotEmpty)),
            (text(&format!("{first} and a note")), Err(Miss::NotEmpty)),
            // The second one would count as stray characters after the run.
            (text(&format!("{first} {first}")), Err(Miss::NotEmpty)),
            (text(&Marks::new([5, 6, 7, 8]).mark(0)), Err(Miss::NotEmpty)),
            (Copied::Unreadable, Err(Miss::NotEmpty)),
            (Copied::Blocked(Blocked::Newer), Err(Miss::JustCopied)),
            (Copied::Blocked(Blocked::Busy), Err(Miss::ClipboardBusy)),
        ] {
            assert_eq!(Field::of(&copied, &first), expected, "{copied:?}");
        }
    }

    #[test]
    fn a_launcher_that_does_not_do_its_part_twice_ends_the_test_with_a_fail() {
        for miss in [
            Miss::NotShown,
            Miss::NoKeyboard,
            Miss::NotBack,
            Miss::KeyboardNotBack,
        ] {
            let mut presses = Presses::default();
            assert!(presses.missed(miss));
            assert!(presses.missed(Miss::NotInTheField));
            assert!(!presses.missed(miss));
            let outcome = presses.without_a_run();
            assert_eq!(outcome.verdict, Verdict::Fail);
            assert_eq!(outcome.facts()[0], format!("first press {}", miss.word()));
            assert_eq!(outcome.facts()[1], "presses seen 3");
        }
    }

    #[test]
    fn stopping_after_a_failure_is_not_skipping() {
        let mut presses = Presses::default();
        assert_eq!(presses.without_a_run().verdict, Verdict::Skipped);
        presses.missed(Miss::OurWindow);
        assert_eq!(presses.without_a_run().verdict, Verdict::NotProved);
        presses.missed(Miss::NotShown);
        presses.missed(Miss::OurWindow);
        let outcome = presses.without_a_run();
        assert_eq!(outcome.verdict, Verdict::Fail);
        assert_eq!(outcome.facts()[0], "first press launcher not shown");
    }

    #[test]
    fn a_hotkey_that_does_nothing_is_a_failure_and_not_a_skipped_test() {
        let mut presses = Presses::default();
        assert!(presses.none_seen());
        presses.did_nothing();
        let outcome = presses.without_a_run();
        assert_eq!(outcome.verdict, Verdict::Fail);
        assert_eq!(outcome.facts(), ["first press hotkey did nothing"]);

        let mut presses = Presses::default();
        presses.missed(Miss::OurWindow);
        assert!(!presses.none_seen());
    }

    #[test]
    fn the_owner_may_try_as_often_as_it_takes() {
        let mut presses = Presses::default();
        assert!((0..20).all(|_| presses.missed(Miss::NotFullScreen)));
        let good = presses.note(Outcome::passed_if(true));
        assert_eq!(good, Outcome::passed_if(true));
    }

    #[test]
    fn a_good_run_after_a_failed_first_press_is_not_proved() {
        let mut presses = Presses::default();
        presses.missed(Miss::NotShown);
        let outcome = presses.note(Outcome::passed_if(true));
        assert_eq!(outcome.verdict, Verdict::NotProved);
        assert_eq!(outcome.facts()[0], "failed first presses 1");
    }
}
