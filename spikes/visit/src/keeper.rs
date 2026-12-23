//! Keeps what the owner had copied while a test uses the clipboard.
//!
//! A second process of this program holds it, in memory only. It puts it back
//! when asked, and also when this app ends in any way, so not even a crash can
//! lose it. If the clipboard holds something newer than our test text by then,
//! the owner copied it, and it stays.

use std::io::{BufRead, BufReader, Write};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc::{self, Receiver};
use std::thread;
use std::time::Duration;

/// The option that starts this program as the keeper.
pub const KEEP: &str = "--keep-clipboard";

const PATIENCE: Duration = Duration::from_secs(15);
/// macOS may ask the owner whether we may read the clipboard.
const ANSWER: Duration = Duration::from_secs(60);

pub trait Clipboard {
    /// Remembers everything on the clipboard. False if a part of it could not be
    /// put back later.
    fn remember(&mut self) -> bool;
    /// Whether the clipboard holds an entry that a test wrote.
    fn is_ours(&mut self) -> bool;
    fn put_back(&mut self) -> bool;
}

/// What the keeper process does.
pub fn keep(clipboard: &mut dyn Clipboard, mut asked: impl BufRead, mut answers: impl Write) {
    let remembered = clipboard.remember();
    // If nobody listens anymore, there is nobody to tell.
    let _ = writeln!(answers, "{}", if remembered { "kept" } else { "cannot" });
    let _ = answers.flush();
    if !remembered {
        return;
    }
    // Ends with a line, or without one when the app is gone.
    let _ = asked.read_line(&mut String::new());
    let answer = if !clipboard.is_ours() {
        "newer"
    } else if clipboard.put_back() {
        "restored"
    } else {
        "failed"
    };
    let _ = writeln!(answers, "{answer}");
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Restored {
    PutBack,
    /// The owner copied something meanwhile, which stays.
    Newer,
    Failed,
}

pub struct Keeper {
    process: Child,
    ask: Option<ChildStdin>,
    answers: Receiver<String>,
}

impl Keeper {
    /// None if the clipboard could not be kept. A test must not touch it then.
    pub fn start() -> Option<Self> {
        let mut process = Command::new(std::env::current_exe().ok()?)
            .arg(KEEP)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .ok()?;
        let ask = process.stdin.take();
        let output = BufReader::new(process.stdout.take()?);
        let (sender, answers) = mpsc::channel();
        thread::spawn(move || {
            for line in output.lines().map_while(Result::ok) {
                if sender.send(line).is_err() {
                    break;
                }
            }
        });
        let mut keeper = Self {
            process,
            ask,
            answers,
        };
        if keeper.answers.recv_timeout(ANSWER).as_deref() == Ok("kept") {
            return Some(keeper);
        }
        // Nothing was written to the clipboard yet, so nothing is lost.
        let _ = keeper.process.kill();
        let _ = keeper.process.wait();
        None
    }

    pub fn restore(mut self) -> Restored {
        if let Some(mut ask) = self.ask.take() {
            // Closing it says the same, so a failed write changes nothing.
            let _ = writeln!(ask, "restore");
        }
        let answer = self.answers.recv_timeout(PATIENCE);
        let _ = self.process.wait();
        match answer.as_deref() {
            Ok("restored") => Restored::PutBack,
            Ok("newer") => Restored::Newer,
            _ => Restored::Failed,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Pretend {
        content: &'static str,
        ours: bool,
        keepable: bool,
        kept: Option<&'static str>,
    }

    impl Clipboard for Pretend {
        fn remember(&mut self) -> bool {
            self.kept = self.keepable.then_some(self.content);
            // A test writes its text right after this.
            if self.ours {
                self.content = "test text";
            }
            self.keepable
        }

        fn is_ours(&mut self) -> bool {
            self.ours
        }

        fn put_back(&mut self) -> bool {
            self.content = self.kept.expect("something was kept");
            true
        }
    }

    fn try_with(ours: bool, keepable: bool, asked: &str) -> (&'static str, String) {
        let mut clipboard = Pretend {
            content: "before",
            ours,
            keepable,
            kept: None,
        };
        let mut answers = Vec::new();
        keep(&mut clipboard, asked.as_bytes(), &mut answers);
        (clipboard.content, String::from_utf8(answers).unwrap())
    }

    #[test]
    fn the_old_content_comes_back_when_asked_and_when_the_app_is_gone() {
        for asked in ["restore\n", ""] {
            let expected = ("before", "kept\nrestored\n".to_owned());
            assert_eq!(try_with(true, true, asked), expected);
        }
    }

    #[test]
    fn something_newer_stays() {
        let (content, answers) = try_with(false, true, "restore\n");
        assert_eq!((content, answers.as_str()), ("before", "kept\nnewer\n"));
    }

    #[test]
    fn it_says_so_if_it_cannot_keep_the_content() {
        let (_, answers) = try_with(true, false, "restore\n");
        assert_eq!(answers, "cannot\n");
    }
}
