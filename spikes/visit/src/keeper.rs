//! Keeps what the owner had copied while a test uses the clipboard.
//!
//! A second process of this program holds it, in memory only. It puts it back
//! when asked, and also when this app ends in any way. If the clipboard holds
//! something that no test put there, the owner copied it, and it stays.
//!
//! A mark tells our entries from others. Two things happen without it: while we
//! write, the clipboard is empty for a moment, and an app that copies for a test
//! does not mark anything. So the app says before each change that the next
//! content is ours, and afterwards that the mark is there again. In between, the
//! keeper puts the old content back whatever is on the clipboard.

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
const MARKED: &str = "marked";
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

pub trait Clipboard {
    /// Reads everything on the clipboard to put it back later.
    fn remember(&mut self) -> Result<Kept, Refused>;
    /// Counts up whenever anybody changes the clipboard.
    fn changes(&mut self) -> i64;
    /// Whether the clipboard holds an entry that a test wrote.
    fn is_ours(&mut self) -> bool;
    fn put_back(&mut self) -> bool;
    /// Lets go of keys that a test was holding down when its app ended.
    fn release_keys(&mut self);
}

fn put_back(clipboard: &mut dyn Clipboard, trying: Duration) -> bool {
    let start = Instant::now();
    loop {
        if clipboard.put_back() {
            return true;
        }
        if start.elapsed() >= trying {
            return false;
        }
        sleep(Duration::from_millis(100).min(trying));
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

    let mut changing = false;
    for line in asked.lines().map_while(Result::ok) {
        let done = match line.as_str() {
            CHANGING => {
                changing = true;
                continue;
            }
            MARKED => {
                changing = false;
                continue;
            }
            LEAVE => return,
            RESTORE if !changing && clipboard.changes() == kept.changes => "untouched",
            RESTORE if !changing && !clipboard.is_ours() => "newer",
            RESTORE | RESTORE_ANYWAY => {
                // A failed try may have emptied the clipboard, which takes the mark
                // away too.
                changing = !put_back(clipboard, trying);
                if changing { "failed" } else { "restored" }
            }
            _ => continue,
        };
        answer(done.to_owned());
        if matches!(done, "restored" | "untouched") {
            return;
        }
    }
    // The app is gone without a goodbye.
    clipboard.release_keys();
    if changing || clipboard.is_ours() {
        put_back(clipboard, trying);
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

    /// Say it when the clipboard holds our mark again, or what it held before.
    pub fn marked(&mut self) {
        // Without a keeper there is nobody to tell, and the next change is refused.
        let _ = self.say(MARKED);
    }

    pub fn restore(&mut self) -> Restored {
        self.ask_for(RESTORE)
    }

    /// Puts the old content back even if something newer is there.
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

    impl Clipboard for With {
        fn remember(&mut self) -> Result<Kept, Refused> {
            if let Some(refused) = self.clipboard.refused {
                return Err(refused);
            }
            self.clipboard.kept = Some(self.clipboard.content);
            if let Some(after) = self.after.take() {
                self.clipboard.content = after.content;
                self.clipboard.ours = after.ours;
                self.clipboard.changes = 5;
            }
            Ok(Kept {
                changes: 4,
                forms: 2,
                left_out: 1,
            })
        }

        fn changes(&mut self) -> i64 {
            self.clipboard.changes
        }

        fn is_ours(&mut self) -> bool {
            self.clipboard.ours
        }

        fn put_back(&mut self) -> bool {
            if self.clipboard.failures > 0 {
                self.clipboard.failures -= 1;
                // As on Windows, where emptying works and writing may not.
                self.clipboard.content = "";
                self.clipboard.ours = false;
                return false;
            }
            self.clipboard.content = self.clipboard.kept.unwrap_or_default();
            true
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
            "changing\nmarked\nrestore\n",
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
        for asked in ["changing\n", "changing\nrestore\n"] {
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
        let (clipboard, answers) = try_with(before(), None, "restore\n");
        assert_eq!(clipboard.content, "before");
        assert_eq!(answers, "kept 4 2 1\nuntouched\n");
    }

    #[test]
    fn a_test_text_of_an_earlier_run_is_not_kept() {
        let clipboard = Pretend {
            content: "test text",
            ours: true,
            ..before()
        };
        let (clipboard, answers) = try_with(clipboard, None, "changing\nrestore\n");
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
