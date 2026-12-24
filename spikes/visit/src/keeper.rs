//! Keeps what the owner had copied while a test uses the clipboard.
//!
//! A second process of this program holds it, in memory only. It puts it back
//! when asked, and also when this app ends in any way. If the clipboard holds
//! something that no test put there, the owner copied it, and it stays.
//!
//! A mark tells our entries from others. Two things happen without it: while we
//! write, the clipboard is empty for a moment, and an app that copies for a test
//! does not mark anything. So the app says before each change that the next
//! content is ours, whatever it is. When it stops changing the clipboard, also
//! because a write has failed, it says which state it has left. From then on only
//! that state is ours, and any entry with our mark.
//!
//! Another program may hold the clipboard while something is written, and that
//! program may be the one with a newer copy. So whoever writes says which state
//! of the clipboard is to be replaced, and any other one is left alone.

use std::io::{BufRead, BufReader, Write};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{self, Receiver};
use std::thread::{self, sleep};
use std::time::{Duration, Instant};

/// The option that starts this program as the keeper.
pub const KEEP: &str = "--keep-clipboard";

/// How long the keeper tries to put the content back. On Windows another program
/// may hold the clipboard meanwhile.
const TRYING: Duration = Duration::from_secs(10);
const PATIENCE: Duration = Duration::from_secs(20);
/// macOS may ask the owner whether we may read the clipboard.
const ANSWER: Duration = Duration::from_secs(60);

// What the app says to the keeper, one word in each line.
const CHANGING: &str = "changing";
/// The number of the state follows.
const LEFT: &str = "left";
const RESTORE: &str = "restore";
const RESTORE_ANYWAY: &str = "restore-anyway";
const LEAVE: &str = "leave";

/// What is kept.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Kept {
    /// The state of the clipboard when it was read.
    pub changes: i64,
    /// How many forms of the content are kept, such as text or a picture.
    pub forms: u32,
    /// How many could not be read, so they are lost afterwards.
    pub left_out: u32,
}

/// Why the clipboard is not kept. A test must not touch it then.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refused {
    /// The system does not let Sneck read it.
    Denied,
    /// There is something, and nothing of it can be read.
    Unreadable,
    TooLarge,
    /// Another program holds it, or it changed meanwhile.
    Busy,
    /// The second process did not start or did not answer.
    NoKeeper,
}

impl Refused {
    const ALL: [Self; 5] = [
        Self::Denied,
        Self::Unreadable,
        Self::TooLarge,
        Self::Busy,
        Self::NoKeeper,
    ];

    pub fn word(self) -> &'static str {
        match self {
            Self::Denied => "denied",
            Self::Unreadable => "unreadable",
            Self::TooLarge => "too-large",
            Self::Busy => "busy",
            Self::NoKeeper => "no-keeper",
        }
    }
}

/// How it went to replace what is on the clipboard.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Replaced {
    /// The new state of the clipboard.
    Yes(i64),
    /// Somebody else had changed it, so it was left alone.
    Newer,
    /// The state now. The clipboard may have been emptied.
    Failed(i64),
}

pub trait Clipboard {
    /// Reads everything on the clipboard to put it back later.
    fn remember(&mut self) -> Result<Kept, Refused>;
    /// Counts up whenever anybody changes the clipboard.
    fn changes(&mut self) -> i64;
    /// Whether the clipboard holds an entry that a test wrote.
    fn is_ours(&mut self) -> bool;
    /// Puts back what was remembered if the clipboard is still in this state.
    fn put_back(&mut self, state: i64) -> Replaced;
    /// Lets go of keys that a test was holding down when its app ended.
    fn release_keys(&mut self);
}

fn put_back(clipboard: &mut dyn Clipboard, mut state: i64, trying: Duration) -> Replaced {
    let start = Instant::now();
    loop {
        let replaced = clipboard.put_back(state);
        match replaced {
            Replaced::Failed(now) if start.elapsed() < trying => state = now,
            _ => return replaced,
        }
        sleep(Duration::from_millis(100).min(trying));
    }
}

/// What the keeper may replace with the old content.
#[derive(Clone, Copy)]
enum Ours {
    /// Whatever is there, because the app is changing it.
    Changing,
    /// This state, and any entry with our mark.
    Left(i64),
}

impl Ours {
    fn holds(self, clipboard: &mut dyn Clipboard, state: i64) -> bool {
        match self {
            Self::Changing => true,
            Self::Left(ours) => ours == state || clipboard.is_ours(),
        }
    }
}

/// What the keeper process does.
pub fn keep(clipboard: &mut dyn Clipboard, asked: impl BufRead, answers: impl Write) {
    keep_for(clipboard, asked, answers, TRYING);
}

pub(crate) fn keep_for(
    clipboard: &mut dyn Clipboard,
    asked: impl BufRead,
    mut answers: impl Write,
    trying: Duration,
) {
    let mut answer = |text: String| {
        // If nobody listens anymore, there is nobody to tell.
        let _ = writeln!(answers, "{text}");
        let _ = answers.flush();
    };
    // A test text that an earlier run left behind is nothing to keep.
    let found = if clipboard.is_ours() {
        Ok(Kept {
            changes: clipboard.changes(),
            ..Kept::default()
        })
    } else {
        clipboard.remember()
    };
    let kept = match found {
        Ok(kept) => kept,
        Err(refused) => return answer(format!("cannot {}", refused.word())),
    };
    answer(format!(
        "kept {} {} {}",
        kept.changes, kept.forms, kept.left_out
    ));

    // In this state the old content is still there, so nothing has to be done.
    let untouched = kept.changes;
    let mut ours = Ours::Left(untouched);
    // The state that was answered with "newer".
    let mut newer = None;
    for line in asked.lines().map_while(Result::ok) {
        let state = clipboard.changes();
        let (word, number) = line.split_once(' ').unwrap_or((&line, ""));
        let may_replace = match word {
            CHANGING => {
                ours = Ours::Changing;
                continue;
            }
            LEFT => {
                ours = number.parse().map_or(ours, Ours::Left);
                continue;
            }
            LEAVE => return,
            RESTORE if state == untouched => return answer("untouched".to_owned()),
            RESTORE => ours.holds(clipboard, state),
            // The owner gave up what was there then, and nothing that came later.
            RESTORE_ANYWAY => newer == Some(state),
            _ => continue,
        };
        let replaced = if may_replace {
            put_back(clipboard, state, trying)
        } else {
            Replaced::Newer
        };
        match replaced {
            Replaced::Yes(_) => return answer("restored".to_owned()),
            Replaced::Newer => {
                // An old state never comes back, so without a mark nothing is ours now.
                ours = Ours::Left(untouched);
                newer = Some(clipboard.changes());
                answer("newer".to_owned());
            }
            Replaced::Failed(now) => {
                // The clipboard may be empty now, which takes the mark away too.
                ours = Ours::Left(now);
                answer("failed".to_owned());
            }
        }
    }
    // The app is gone without a goodbye.
    clipboard.release_keys();
    let state = clipboard.changes();
    if state != untouched && ours.holds(clipboard, state) {
        put_back(clipboard, state, trying);
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Restored {
    PutBack,
    /// No test wrote anything.
    Untouched,
    /// Something is there that no test put there. The keeper still has the old
    /// content.
    Newer,
    /// The keeper still has the old content.
    Failed,
}

pub struct Keeper {
    pub kept: Kept,
    ask: Box<dyn Write + Send>,
    answers: Receiver<String>,
    process: Option<Child>,
}

impl Keeper {
    /// Starts the second process. On an error the clipboard is as it was.
    pub fn start() -> Result<Self, Refused> {
        let spawn = || {
            Command::new(std::env::current_exe()?)
                .arg(KEEP)
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .stderr(Stdio::null())
                .spawn()
        };
        let mut process = spawn().map_err(|_| Refused::NoKeeper)?;
        let (Some(ask), Some(answers)) = (process.stdin.take(), process.stdout.take()) else {
            return Err(Refused::NoKeeper);
        };
        Self::talk_to(ask, answers, Some(process))
    }

    /// Waits until a keeper at the other end has the content.
    pub fn talk_to(
        ask: impl Write + Send + 'static,
        output: impl std::io::Read + Send + 'static,
        process: Option<Child>,
    ) -> Result<Self, Refused> {
        let (sender, answers) = mpsc::channel();
        thread::spawn(move || {
            for line in BufReader::new(output).lines().map_while(Result::ok) {
                if sender.send(line).is_err() {
                    break;
                }
            }
        });
        let mut keeper = Self {
            kept: Kept::default(),
            ask: Box::new(ask),
            answers,
            process,
        };
        let answer = keeper.answers.recv_timeout(ANSWER).unwrap_or_default();
        if let Some(kept) = parse_kept(&answer) {
            keeper.kept = kept;
            return Ok(keeper);
        }
        if let Some(process) = &mut keeper.process {
            // Nothing was written to the clipboard yet, so nothing is lost.
            let _ = process.kill();
        }
        let why = answer.strip_prefix("cannot ");
        Err(Refused::ALL
            .into_iter()
            .find(|refused| Some(refused.word()) == why)
            .unwrap_or(Refused::NoKeeper))
    }

    /// False if the keeper is gone. The clipboard must not be changed then.
    fn say(&mut self, word: &str) -> bool {
        writeln!(self.ask, "{word}")
            .and_then(|()| self.ask.flush())
            .is_ok()
    }

    /// Say it before each change. False if the keeper is gone, and then nothing
    /// may be changed.
    #[must_use]
    pub fn changing(&mut self) -> bool {
        self.say(CHANGING)
    }

    /// Say it when nothing is being changed anymore, with the last state that the app
    /// knows. What comes after that state belongs to somebody else.
    pub fn left(&mut self, state: i64) {
        // Without a keeper there is nobody to tell, and the next change is refused.
        let _ = self.say(&format!("{LEFT} {state}"));
    }

    pub fn restore(&mut self) -> Restored {
        self.ask_for(RESTORE)
    }

    /// Puts the old content back although something newer is there, after `restore` has
    /// said so. What came even later stays.
    pub fn restore_anyway(&mut self) -> Restored {
        self.ask_for(RESTORE_ANYWAY)
    }

    fn ask_for(&mut self, word: &str) -> Restored {
        if !self.say(word) {
            return Restored::Failed;
        }
        match self.answers.recv_timeout(PATIENCE).as_deref() {
            Ok("restored") => Restored::PutBack,
            Ok("untouched") => Restored::Untouched,
            Ok("newer") => Restored::Newer,
            _ => Restored::Failed,
        }
    }

    /// Lets the keeper forget the old content and leaves the clipboard as it is.
    pub fn leave(mut self) {
        // It has ended already if this fails.
        let _ = self.say(LEAVE);
    }
}

impl Drop for Keeper {
    fn drop(&mut self) {
        // The pipe closes, so the process ends by itself after it has put back what
        // is left to put back.
        self.ask = Box::new(std::io::sink());
        if let Some(process) = &mut self.process {
            let _ = process.wait();
        }
    }
}

fn parse_kept(answer: &str) -> Option<Kept> {
    let mut parts = answer.strip_prefix("kept ")?.split(' ');
    let kept = Kept {
        changes: parts.next()?.parse().ok()?,
        forms: parts.next()?.parse().ok()?,
        left_out: parts.next()?.parse().ok()?,
    };
    parts.next().is_none().then_some(kept)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct Pretend {
        content: &'static str,
        ours: bool,
        changes: i64,
        refused: Option<Refused>,
        kept: Option<&'static str>,
        failures: u32,
        /// What the owner copies right after a failure.
        copied_then: Option<&'static str>,
        keys_released: bool,
    }

    /// What is on the clipboard after a test did something.
    struct After {
        content: &'static str,
        ours: bool,
    }

    const TEST_TEXT: After = After {
        content: "test text",
        ours: true,
    };
    const NOT_MARKED: After = After {
        content: "copied without a mark",
        ours: false,
    };

    struct With {
        clipboard: Pretend,
        after: Option<After>,
    }

    impl With {
        /// A test does something as soon as the keeper has looked.
        fn use_it(&mut self) {
            if let Some(after) = self.after.take() {
                self.clipboard.content = after.content;
                self.clipboard.ours = after.ours;
                self.clipboard.changes = 5;
            }
        }
    }

    impl Clipboard for With {
        fn remember(&mut self) -> Result<Kept, Refused> {
            if let Some(refused) = self.clipboard.refused {
                return Err(refused);
            }
            self.clipboard.kept = Some(self.clipboard.content);
            self.use_it();
            Ok(Kept {
                changes: 4,
                forms: 2,
                left_out: 1,
            })
        }

        fn changes(&mut self) -> i64 {
            let now = self.clipboard.changes;
            self.use_it();
            now
        }

        fn is_ours(&mut self) -> bool {
            self.clipboard.ours
        }

        fn put_back(&mut self, state: i64) -> Replaced {
            let clipboard = &mut self.clipboard;
            if clipboard.changes != state {
                return Replaced::Newer;
            }
            clipboard.changes += 1;
            clipboard.ours = false;
            if clipboard.failures > 0 {
                clipboard.failures -= 1;
                // As on Windows, where emptying works and writing may not.
                clipboard.content = "";
                let failed = Replaced::Failed(clipboard.changes);
                if let Some(newer) = clipboard.copied_then.take() {
                    clipboard.changes += 1;
                    clipboard.content = newer;
                }
                return failed;
            }
            clipboard.content = clipboard.kept.unwrap_or_default();
            Replaced::Yes(clipboard.changes)
        }

        fn release_keys(&mut self) {
            self.clipboard.keys_released = true;
        }
    }

    fn before() -> Pretend {
        Pretend {
            content: "before",
            changes: 4,
            ..Pretend::default()
        }
    }

    fn try_with(clipboard: Pretend, after: Option<After>, asked: &str) -> (Pretend, String) {
        let mut with = With { clipboard, after };
        let mut answers = Vec::new();
        keep_for(&mut with, asked.as_bytes(), &mut answers, Duration::ZERO);
        (with.clipboard, String::from_utf8(answers).unwrap())
    }

    #[test]
    fn the_old_content_comes_back_when_asked_and_when_the_app_is_gone() {
        let (clipboard, answers) = try_with(before(), Some(TEST_TEXT), "restore\n");
        assert_eq!(clipboard.content, "before");
        assert_eq!(answers, "kept 4 2 1\nrestored\n");
        assert!(!clipboard.keys_released);

        let (clipboard, answers) = try_with(before(), Some(TEST_TEXT), "");
        assert_eq!(clipboard.content, "before");
        assert_eq!(answers, "kept 4 2 1\n");
        assert!(clipboard.keys_released);
    }

    #[test]
    fn something_newer_stays_unless_the_owner_wants_the_old_content() {
        for asked in [
            "restore\n",
            "restore\nleave\n",
            "changing\nleft 4\nrestore\n",
        ] {
            let (clipboard, answers) = try_with(before(), Some(NOT_MARKED), asked);
            assert_eq!(clipboard.content, NOT_MARKED.content);
            assert_eq!(answers, "kept 4 2 1\nnewer\n");
        }
        let asked = "restore\nrestore-anyway\n";
        let (clipboard, answers) = try_with(before(), Some(NOT_MARKED), asked);
        assert_eq!(clipboard.content, "before");
        assert_eq!(answers, "kept 4 2 1\nnewer\nrestored\n");
    }

    #[test]
    fn what_an_app_copied_for_a_test_is_not_taken_for_the_owners() {
        for asked in [
            "changing\n",
            "changing\nrestore\n",
            "changing\nleft 5\n",
            "changing\nleft 5\nrestore\n",
        ] {
            let (clipboard, _) = try_with(before(), Some(NOT_MARKED), asked);
            assert_eq!(clipboard.content, "before", "{asked:?}");
        }
    }

    #[test]
    fn a_failure_can_be_repeated_although_the_mark_is_gone() {
        let clipboard = Pretend {
            failures: 1,
            ..before()
        };
        let (clipboard, answers) = try_with(clipboard, Some(TEST_TEXT), "restore\nrestore\n");
        assert_eq!(clipboard.content, "before");
        assert_eq!(answers, "kept 4 2 1\nfailed\nrestored\n");

        // The app ends after a failure: one more try.
        let clipboard = Pretend {
            failures: 1,
            ..before()
        };
        let (clipboard, _) = try_with(clipboard, Some(TEST_TEXT), "restore\n");
        assert_eq!(clipboard.content, "before");
    }

    #[test]
    fn what_the_owner_copies_after_a_failure_stays() {
        for asked in ["restore\nrestore\n", "changing\nrestore\nrestore\n"] {
            let clipboard = Pretend {
                failures: 1,
                copied_then: Some("copied meanwhile"),
                ..before()
            };
            let (clipboard, answers) = try_with(clipboard, Some(TEST_TEXT), asked);
            assert_eq!(clipboard.content, "copied meanwhile", "{asked:?}");
            assert_eq!(answers, "kept 4 2 1\nfailed\nnewer\n");
        }
        // The app ends after the failure.
        let clipboard = Pretend {
            failures: 1,
            copied_then: Some("copied meanwhile"),
            ..before()
        };
        let (clipboard, _) = try_with(clipboard, Some(TEST_TEXT), "restore\n");
        assert_eq!(clipboard.content, "copied meanwhile");
    }

    #[test]
    fn it_tries_for_a_while() {
        let clipboard = Pretend {
            failures: 2,
            ..before()
        };
        let mut with = With {
            clipboard,
            after: Some(TEST_TEXT),
        };
        let mut answers = Vec::new();
        keep(&mut with, "restore\n".as_bytes(), &mut answers);
        assert_eq!(answers, b"kept 4 2 1\nrestored\n");
    }

    #[test]
    fn nothing_is_written_if_no_test_wrote_anything() {
        // One form could not be kept, so writing would lose it.
        for (asked, answer) in [
            ("restore\n", "untouched\n"),
            ("changing\nleft 4\nrestore\n", "untouched\n"),
            ("changing\n", ""),
            ("", ""),
        ] {
            let (clipboard, answers) = try_with(before(), None, asked);
            assert_eq!(clipboard.changes, 4, "{asked:?}");
            assert_eq!(answers, format!("kept 4 2 1\n{answer}"));
        }
    }

    #[test]
    fn a_test_text_of_an_earlier_run_is_not_kept() {
        let clipboard = Pretend {
            content: "test text",
            ours: true,
            ..before()
        };
        let (clipboard, answers) = try_with(clipboard, Some(TEST_TEXT), "restore\n");
        assert_eq!(clipboard.content, "");
        assert_eq!(answers, "kept 4 0 0\nrestored\n");
    }

    #[test]
    fn it_says_why_it_cannot_keep_the_content() {
        for refused in Refused::ALL {
            let clipboard = Pretend {
                refused: Some(refused),
                ..before()
            };
            let (_, answers) = try_with(clipboard, None, "restore\n");
            let keeper = Keeper::talk_to(std::io::sink(), std::io::Cursor::new(answers), None);
            assert_eq!(keeper.err(), Some(refused));
        }
        let gone = Keeper::talk_to(std::io::sink(), std::io::empty(), None);
        assert_eq!(gone.err(), Some(Refused::NoKeeper));
    }
}
