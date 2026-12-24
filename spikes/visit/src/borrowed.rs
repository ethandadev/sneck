//! The clipboard as a test uses it: borrowed from the owner, and given back.
//!
//! The rule: whatever the owner copied last is never lost. So nothing is written
//! or copied over content that no test put there. The keeper hears about each
//! change before it comes, and afterwards which state of the clipboard is ours,
//! also if the change has failed.

use std::thread::sleep;
use std::time::{Duration, Instant};

use crate::keeper::{Keeper, Refused, Replaced, Restored};
use crate::outcome::Outcome;

/// How long an app may take to copy something after the keys were pressed.
pub const COPYING: Duration = Duration::from_secs(3);
const STEP: Duration = Duration::from_millis(20);
/// An app adds several forms of a text one after the other. This long without a
/// change means that it is done.
const QUIET: Duration = Duration::from_millis(100);
const TRIES: u32 = 5;

/// The clipboard of the system.
pub trait Board {
    /// Counts up whenever anybody changes the clipboard.
    fn changes(&mut self) -> i64;
    /// Writes a text with our mark if the clipboard is still in this state.
    fn write_test(&mut self, text: &str, state: i64) -> Replaced;
    fn read(&mut self) -> Option<String>;
}

/// Why the clipboard was not changed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Blocked {
    /// Something is there that no test put there.
    Newer,
    /// The system or the keeper did not take part.
    Busy,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Copied {
    Text(String),
    /// The keys were pressed, and nothing was copied.
    Nothing,
    /// It was copied, but not as text that can be read.
    Unreadable,
    /// The keys were not pressed.
    Blocked(Blocked),
}

/// What only the owner can answer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Question {
    /// The clipboard changed after an app should have copied something for the test.
    /// Yes means that the owner copied it.
    IsItYours,
    /// Putting back failed. Yes means one more try.
    TryAgain,
}

/// How the clipboard was left.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GivenBack {
    PutBack {
        left_out: u32,
    },
    /// Nothing was there before. A read that the system refused without saying so
    /// looks the same.
    WasEmpty,
    Untouched,
    Newer,
    Failed,
}

impl GivenBack {
    /// Adds how it went. A clipboard that is lost makes every result a failure.
    pub fn note(self, outcome: Outcome) -> Outcome {
        let outcome = outcome.with(
            "clipboard",
            match self {
                Self::PutBack { left_out: 0 } => "put back",
                Self::PutBack { .. } => "put back in part",
                Self::WasEmpty => "was empty",
                Self::Untouched => "not touched",
                Self::Newer => "newer copy kept",
                Self::Failed => "NOT PUT BACK",
            },
        );
        match self {
            Self::PutBack { left_out } if left_out > 0 => {
                outcome.with("forms not put back", left_out)
            }
            Self::Failed => outcome.failed(),
            _ => outcome,
        }
    }
}

type Start = Box<dyn FnMut() -> Result<Keeper, Refused>>;

pub struct Borrowed<B: Board> {
    board: B,
    start: Start,
    keeper: Keeper,
    /// The state of the clipboard after our last change, or when it was kept.
    known: i64,
    /// An app was asked to copy something and did not. It may still do it.
    late: bool,
}

impl<B: Board> Borrowed<B> {
    pub fn new(
        board: B,
        mut start: impl FnMut() -> Result<Keeper, Refused> + 'static,
    ) -> Result<Self, Refused> {
        let keeper = start()?;
        Ok(Self {
            board,
            start: Box::new(start),
            known: keeper.kept.changes,
            keeper,
            late: false,
        })
    }

    /// Whether the clipboard still holds what we know about.
    pub fn is_known(&mut self) -> bool {
        self.board.changes() == self.known
    }

    /// If something new is there, keeps that instead of the older content, or marks
    /// it as ours if it was copied for the test. Call it before a run.
    pub fn catch_up(&mut self, ask: &mut dyn FnMut(Question) -> bool) -> Result<(), Refused> {
        if self.is_known() {
            return Ok(());
        }
        let now = self.board.changes();
        if self.late && !ask(Question::IsItYours) {
            self.late = false;
            // The answer was about what was there before the question.
            self.known = now;
            return self.write("").map_err(|_| Refused::Busy);
        }
        // The old keeper ends only when the new one has the content.
        let keeper = (self.start)()?;
        self.known = keeper.kept.changes;
        self.late = false;
        std::mem::replace(&mut self.keeper, keeper).leave();
        Ok(())
    }

    /// Puts a test text on the clipboard.
    pub fn write(&mut self, text: &str) -> Result<(), Blocked> {
        if !self.is_known() {
            return Err(Blocked::Newer);
        }
        if !self.keeper.changing() {
            return Err(Blocked::Busy);
        }
        self.mark(text)
    }

    /// Writes with our mark over what we know about. The keeper knows already that a
    /// change comes.
    fn mark(&mut self, text: &str) -> Result<(), Blocked> {
        let written = self.try_to_mark(text);
        // After a failure this can be an empty clipboard without a mark. Whatever comes
        // later is the owner's, so the keeper must not go on expecting a change.
        self.keeper.left(self.known);
        written
    }

    fn try_to_mark(&mut self, text: &str) -> Result<(), Blocked> {
        for _ in 0..TRIES {
            match self.board.write_test(text, self.known) {
                Replaced::Yes(now) => {
                    self.known = now;
                    return Ok(());
                }
                Replaced::Newer => return Err(Blocked::Newer),
                Replaced::Failed(now) => self.known = now,
            }
            sleep(STEP);
        }
        Err(Blocked::Busy)
    }

    /// Lets another app copy something, which `press` asks it to do, and reads it.
    pub fn copy(&mut self, limit: Duration, press: impl FnOnce()) -> Copied {
        if !self.is_known() {
            return Copied::Blocked(Blocked::Newer);
        }
        if !self.keeper.changing() {
            return Copied::Blocked(Blocked::Busy);
        }
        press();
        let start = Instant::now();
        while self.is_known() {
            if start.elapsed() >= limit {
                self.keeper.left(self.known);
                self.late = true;
                return Copied::Nothing;
            }
            sleep(STEP);
        }
        let mut last = (self.board.changes(), Instant::now());
        while last.1.elapsed() < QUIET {
            sleep(STEP);
            let now = self.board.changes();
            if now != last.0 {
                last = (now, Instant::now());
            }
        }
        // An app does what it is asked in order, so an earlier copy cannot come anymore.
        self.late = false;
        self.known = last.0;
        let text = self.board.read();
        match self.mark("") {
            Ok(()) => text.map_or(Copied::Unreadable, Copied::Text),
            Err(why) => Copied::Blocked(why),
        }
    }

    pub fn give_back(mut self, ask: &mut dyn FnMut(Question) -> bool) -> GivenBack {
        let mut restored = self.keeper.restore();
        loop {
            match restored {
                Restored::PutBack if self.keeper.kept.forms == 0 => return GivenBack::WasEmpty,
                Restored::PutBack => {
                    let left_out = self.keeper.kept.left_out;
                    return GivenBack::PutBack { left_out };
                }
                Restored::Untouched => return GivenBack::Untouched,
                Restored::Newer => {
                    if self.late && !ask(Question::IsItYours) {
                        self.late = false;
                        restored = self.keeper.restore_anyway();
                        continue;
                    }
                    self.keeper.leave();
                    return GivenBack::Newer;
                }
                Restored::Failed => {
                    if ask(Question::TryAgain) {
                        restored = self.keeper.restore();
                        continue;
                    }
                    self.keeper.leave();
                    return GivenBack::Failed;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::panic::{AssertUnwindSafe, catch_unwind};
    use std::sync::{Arc, Mutex};

    use super::*;
    use crate::keeper::{Clipboard, Kept, keep_for};
    use crate::outcome::Verdict;

    const SHORT: Duration = Duration::from_millis(60);

    #[derive(Debug, Default, PartialEq)]
    struct State {
        content: String,
        marked: bool,
        changes: i64,
        /// How many of the next writes fail. As on Windows, they empty the clipboard.
        failures: u32,
        /// What the owner copies right after the next write that fails.
        copied_then: Option<String>,
        /// The app ends in the middle of the next write, after emptying the clipboard.
        app_ends: bool,
        denied: bool,
    }

    /// One clipboard that the test, the keeper and the owner share.
    #[derive(Clone, Default)]
    struct Shared(Arc<Mutex<State>>);

    impl Shared {
        fn holding(content: &str) -> Self {
            let shared = Self::default();
            shared.copy(content);
            shared
        }

        /// The owner, or an app, copies something.
        fn copy(&self, content: &str) {
            let mut state = self.0.lock().unwrap();
            state.changes += 1;
            state.content = content.to_owned();
            state.marked = false;
        }

        fn replace(&self, content: &str, marked: bool, known: i64) -> Replaced {
            let mut state = self.0.lock().unwrap();
            if state.changes != known {
                return Replaced::Newer;
            }
            state.changes += 1;
            let now = state.changes;
            let fails = state.failures > 0;
            state.failures = state.failures.saturating_sub(1);
            state.content = if fails { "" } else { content }.to_owned();
            state.marked = marked && !fails;
            if !fails {
                return Replaced::Yes(now);
            }
            let newer = state.copied_then.take();
            drop(state);
            if let Some(newer) = newer {
                self.copy(&newer);
            }
            Replaced::Failed(now)
        }

        /// The owner copies something while the clipboard cannot be written.
        fn fail_until_the_owner_copies(&self, content: &str) {
            let mut state = self.0.lock().unwrap();
            state.failures = 1;
            state.copied_then = Some(content.to_owned());
        }

        fn fail(&self, times: u32) {
            self.0.lock().unwrap().failures = times;
        }

        fn content(&self) -> String {
            self.0.lock().unwrap().content.clone()
        }

        fn changes(&self) -> i64 {
            self.0.lock().unwrap().changes
        }

        fn borrow(&self) -> Borrowed<Self> {
            let shared = self.clone();
            Borrowed::new(self.clone(), move || shared.keeper()).unwrap()
        }

        /// The real keeper, in a thread instead of a process.
        fn keeper(&self) -> Result<Keeper, Refused> {
            let (asked, ask) = std::io::pipe().unwrap();
            let (answers, answer) = std::io::pipe().unwrap();
            let mut clipboard = Keeping {
                shared: self.clone(),
                kept: String::new(),
            };
            std::thread::spawn(move || {
                let asked = std::io::BufReader::new(asked);
                keep_for(&mut clipboard, asked, answer, SHORT);
            });
            Keeper::talk_to(ask, answers, None)
        }

        /// Waits until the keeper has ended too, after its app is gone.
        fn wait_for_the_keeper(&self) {
            let start = Instant::now();
            while Arc::strong_count(&self.0) > 1 {
                assert!(start.elapsed() < Duration::from_secs(5), "it still runs");
                sleep(Duration::from_millis(5));
            }
        }
    }

    impl Board for Shared {
        fn changes(&mut self) -> i64 {
            Self::changes(self)
        }

        fn write_test(&mut self, text: &str, state: i64) -> Replaced {
            let ends = self.0.lock().unwrap().app_ends;
            if ends {
                self.replace("", false, state);
                panic!("the app ends here");
            }
            self.replace(text, true, state)
        }

        fn read(&mut self) -> Option<String> {
            Some(self.content())
        }
    }

    struct Keeping {
        shared: Shared,
        kept: String,
    }

    impl Clipboard for Keeping {
        fn remember(&mut self) -> Result<Kept, Refused> {
            let state = self.shared.0.lock().unwrap();
            if state.denied {
                return Err(Refused::Denied);
            }
            self.kept.clone_from(&state.content);
            Ok(Kept {
                changes: state.changes,
                forms: u32::from(!state.content.is_empty()),
                left_out: 0,
            })
        }

        fn changes(&mut self) -> i64 {
            Shared::changes(&self.shared)
        }

        fn is_ours(&mut self) -> bool {
            self.shared.0.lock().unwrap().marked
        }

        fn put_back(&mut self, state: i64) -> Replaced {
            self.shared.replace(&self.kept, false, state)
        }

        fn release_keys(&mut self) {}
    }

    /// Answers each question the same way, and counts how often it was asked.
    fn always(answer: bool, asked: &mut Vec<Question>) -> impl FnMut(Question) -> bool {
        move |question| {
            asked.push(question);
            answer
        }
    }

    fn nobody(question: Question) -> bool {
        panic!("nobody should be asked {question:?}");
    }

    const PUT_BACK: GivenBack = GivenBack::PutBack { left_out: 0 };

    #[test]
    fn a_run_ends_with_what_was_there_before() {
        let shared = Shared::holding("before");
        let mut borrowed = shared.borrow();
        borrowed.catch_up(&mut nobody).unwrap();
        borrowed.write("one").unwrap();
        borrowed.write("two").unwrap();
        assert_eq!(shared.content(), "two");
        assert_eq!(borrowed.give_back(&mut nobody), PUT_BACK);
        assert_eq!(shared.content(), "before");
    }

    #[test]
    fn what_the_owner_copies_before_the_first_paste_is_kept_instead() {
        let shared = Shared::holding("before");
        let mut borrowed = shared.borrow();
        shared.copy("copied while the test was waiting");
        assert_eq!(borrowed.write("one"), Err(Blocked::Newer));
        borrowed.catch_up(&mut nobody).unwrap();
        borrowed.write("one").unwrap();
        assert_eq!(borrowed.give_back(&mut nobody), PUT_BACK);
        assert_eq!(shared.content(), "copied while the test was waiting");
    }

    #[test]
    fn what_the_owner_copies_during_a_run_is_neither_overwritten_nor_copied_over() {
        let shared = Shared::holding("before");
        let mut borrowed = shared.borrow();
        borrowed.write("one").unwrap();
        shared.copy("copied during the run");
        assert_eq!(borrowed.write("two"), Err(Blocked::Newer));
        let copied = borrowed.copy(SHORT, || panic!("the keys must not be pressed"));
        assert_eq!(copied, Copied::Blocked(Blocked::Newer));
        assert_eq!(borrowed.give_back(&mut nobody), GivenBack::Newer);
        assert_eq!(shared.content(), "copied during the run");
    }

    #[test]
    fn what_the_owner_copies_between_two_tries_of_a_write_stays() {
        let shared = Shared::holding("before");
        let mut borrowed = shared.borrow();
        shared.fail_until_the_owner_copies("copied meanwhile");
        assert_eq!(borrowed.write("one"), Err(Blocked::Newer));
        assert_eq!(borrowed.give_back(&mut nobody), GivenBack::Newer);
        assert_eq!(shared.content(), "copied meanwhile");

        let shared = Shared::holding("before");
        let mut borrowed = shared.borrow();
        borrowed.write("one").unwrap();
        shared.fail_until_the_owner_copies("copied meanwhile");
        assert_eq!(borrowed.give_back(&mut nobody), GivenBack::Newer);
        assert_eq!(shared.content(), "copied meanwhile");
    }

    /// Clipboards that were busy during every try to write to them, as the last
    /// step of a test left them.
    fn blocked() -> [(Shared, Borrowed<Shared>); 2] {
        let written = Shared::holding("before");
        let mut borrowed = written.borrow();
        written.fail(TRIES);
        assert_eq!(borrowed.write("one"), Err(Blocked::Busy));

        let copied = Shared::holding("before");
        let mut other = copied.borrow();
        let text = other.copy(SHORT, || {
            copied.copy("text of the app");
            copied.fail(TRIES);
        });
        assert_eq!(text, Copied::Blocked(Blocked::Busy));
        [(written, borrowed), (copied, other)]
    }

    #[test]
    fn what_the_owner_copies_after_the_last_try_stays() {
        for (shared, borrowed) in blocked() {
            shared.copy("copied by the owner afterwards");
            assert_eq!(borrowed.give_back(&mut nobody), GivenBack::Newer);
            assert_eq!(shared.content(), "copied by the owner afterwards");
        }
        for (shared, borrowed) in blocked() {
            shared.copy("copied by the owner afterwards");
            // The app ends.
            drop(borrowed);
            shared.wait_for_the_keeper();
            assert_eq!(shared.content(), "copied by the owner afterwards");
        }
    }

    #[test]
    fn a_copy_of_nothing_after_a_failed_write_does_not_lose_the_old_content() {
        for (shared, mut borrowed) in blocked() {
            assert_eq!(borrowed.copy(SHORT, || {}), Copied::Nothing);
            assert_eq!(borrowed.give_back(&mut nobody), PUT_BACK);
            assert_eq!(shared.content(), "before");
        }
    }

    #[test]
    fn what_an_app_copied_for_the_test_is_read_and_replaced() {
        let shared = Shared::holding("before");
        let mut borrowed = shared.borrow();
        let copied = borrowed.copy(SHORT, || shared.copy("text of the app"));
        assert_eq!(copied, Copied::Text("text of the app".to_owned()));
        assert_eq!(shared.content(), "");
        assert_eq!(borrowed.give_back(&mut nobody), PUT_BACK);
        assert_eq!(shared.content(), "before");
    }

    #[test]
    fn the_old_content_survives_an_end_in_the_middle_of_a_copy_or_a_failed_mark() {
        let shared = Shared::holding("before");
        let mut borrowed = shared.borrow();
        // The app ends right after the other one has copied.
        assert!(borrowed.keeper.changing());
        shared.copy("text of the app");
        drop(borrowed);
        shared.wait_for_the_keeper();
        assert_eq!(shared.content(), "before");

        let shared = Shared::holding("before");
        let mut borrowed = shared.borrow();
        let copied = borrowed.copy(SHORT, || {
            shared.copy("text of the app");
            shared.fail(TRIES);
        });
        assert_eq!(copied, Copied::Blocked(Blocked::Busy));
        assert_eq!(borrowed.give_back(&mut nobody), PUT_BACK);
        assert_eq!(shared.content(), "before");
    }

    #[test]
    fn the_old_content_survives_an_end_in_the_middle_of_a_write() {
        let shared = Shared::holding("before");
        let mut borrowed = shared.borrow();
        shared.0.lock().unwrap().app_ends = true;
        let write = AssertUnwindSafe(move || borrowed.write("one"));
        assert!(catch_unwind(write).is_err());
        shared.wait_for_the_keeper();
        assert_eq!(shared.content(), "before");
    }

    #[test]
    fn without_a_keeper_nothing_is_written_or_copied() {
        let shared = Shared::holding("before");
        let kept = format!("kept {} 1 0\n", shared.changes());
        let ended = move || {
            let (asked, ask) = std::io::pipe().unwrap();
            drop(asked);
            Keeper::talk_to(ask, std::io::Cursor::new(kept.clone()), None)
        };
        let mut borrowed = Borrowed::new(shared.clone(), ended).unwrap();
        assert_eq!(borrowed.write("one"), Err(Blocked::Busy));
        let copied = borrowed.copy(SHORT, || panic!("the keys must not be pressed"));
        assert_eq!(copied, Copied::Blocked(Blocked::Busy));
        assert_eq!(shared.content(), "before");
    }

    #[test]
    fn only_the_owner_knows_whose_a_late_copy_is() {
        for (yours, given_back, content) in [
            (true, GivenBack::Newer, "late"),
            (false, PUT_BACK, "before"),
        ] {
            let shared = Shared::holding("before");
            let mut borrowed = shared.borrow();
            borrowed.write("one").unwrap();
            assert_eq!(borrowed.copy(SHORT, || {}), Copied::Nothing);
            shared.copy("late");
            let mut asked = Vec::new();
            let given = borrowed.give_back(&mut always(yours, &mut asked));
            assert_eq!(given, given_back);
            assert_eq!(asked, [Question::IsItYours]);
            assert_eq!(shared.content(), content);
        }
    }

    #[test]
    fn a_late_copy_between_two_tries_does_not_replace_the_old_content() {
        for (yours, content) in [(true, "late"), (false, "before")] {
            let shared = Shared::holding("before");
            let mut borrowed = shared.borrow();
            assert_eq!(borrowed.copy(SHORT, || {}), Copied::Nothing);
            shared.copy("late");
            let mut asked = Vec::new();
            borrowed.catch_up(&mut always(yours, &mut asked)).unwrap();
            assert_eq!(asked, [Question::IsItYours]);
            borrowed.write("one").unwrap();
            assert_eq!(borrowed.give_back(&mut nobody), PUT_BACK);
            assert_eq!(shared.content(), content);
        }
    }

    #[test]
    fn what_the_owner_copies_during_the_question_stays() {
        let shared = Shared::holding("before");
        let mut borrowed = shared.borrow();
        assert_eq!(borrowed.copy(SHORT, || {}), Copied::Nothing);
        shared.copy("late");
        let given = borrowed.give_back(&mut |_| {
            shared.copy("copied during the question");
            false
        });
        assert_eq!(given, GivenBack::Newer);
        assert_eq!(shared.content(), "copied during the question");

        let shared = Shared::holding("before");
        let mut borrowed = shared.borrow();
        assert_eq!(borrowed.copy(SHORT, || {}), Copied::Nothing);
        shared.copy("late");
        let caught_up = borrowed.catch_up(&mut |_| {
            shared.copy("copied during the question");
            false
        });
        assert_eq!(caught_up, Err(Refused::Busy));
        assert_eq!(shared.content(), "copied during the question");
        borrowed.catch_up(&mut nobody).unwrap();
        borrowed.write("one").unwrap();
        assert_eq!(borrowed.give_back(&mut nobody), PUT_BACK);
        assert_eq!(shared.content(), "copied during the question");
    }

    #[test]
    fn after_a_copy_that_worked_no_earlier_one_is_expected() {
        let shared = Shared::holding("before");
        let mut borrowed = shared.borrow();
        assert_eq!(borrowed.copy(SHORT, || {}), Copied::Nothing);
        borrowed.copy(SHORT, || shared.copy("text of the app"));
        shared.copy("copied by the owner");
        assert_eq!(borrowed.give_back(&mut nobody), GivenBack::Newer);
        assert_eq!(shared.content(), "copied by the owner");
    }

    #[test]
    fn a_failure_to_put_back_can_be_repeated_and_never_counts_as_a_pass() {
        let shared = Shared::holding("before");
        let mut borrowed = shared.borrow();
        borrowed.write("one").unwrap();
        shared.fail(u32::MAX);
        let mut answers = vec![true, false].into_iter();
        let given = borrowed.give_back(&mut |question| {
            assert_eq!(question, Question::TryAgain);
            answers.next().unwrap()
        });
        assert_eq!(given, GivenBack::Failed);
        let outcome = given.note(Outcome::passed_if(true));
        assert_eq!(outcome.verdict, Verdict::Fail);
        assert_eq!(outcome.facts(), ["clipboard NOT PUT BACK"]);
    }

    #[test]
    fn it_tells_a_part_and_nothing_from_everything() {
        let word = |given: GivenBack| given.note(Outcome::passed_if(true)).facts().join(", ");
        assert_eq!(word(PUT_BACK), "clipboard put back");
        assert_eq!(
            word(GivenBack::PutBack { left_out: 2 }),
            "clipboard put back in part, forms not put back 2"
        );

        let shared = Shared::default();
        let mut borrowed = shared.borrow();
        borrowed.write("one").unwrap();
        assert_eq!(borrowed.give_back(&mut nobody), GivenBack::WasEmpty);
        assert_eq!(shared.content(), "");

        let shared = Shared::holding("before");
        let untouched = shared.borrow().give_back(&mut nobody);
        assert_eq!(untouched, GivenBack::Untouched);
    }

    #[test]
    fn a_refused_read_starts_nothing_and_keeps_the_older_content() {
        let shared = Shared::holding("before");
        let mut borrowed = shared.borrow();
        shared.copy("newer");
        shared.0.lock().unwrap().denied = true;
        assert_eq!(borrowed.catch_up(&mut nobody), Err(Refused::Denied));
        assert_eq!(borrowed.write("one"), Err(Blocked::Newer));
        assert_eq!(borrowed.give_back(&mut nobody), GivenBack::Newer);
        assert_eq!(shared.content(), "newer");
    }
}
