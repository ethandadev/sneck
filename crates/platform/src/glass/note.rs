//! Protection against a crash that nobody can catch. If macOS ends Sneck while it
//! draws glass for the first time, the next start must not do the same again. So
//! a note lies on the disk from just before that drawing until it is done.

use std::fs::{self, File, OpenOptions, TryLockError};
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};

use super::WindowHandle;

/// Lies in the data folder of Sneck, because that folder exists before the
/// settings and the database are open, stays on this computer, and is the same
/// at the next start.
const NAME: &str = "glass-not-drawn-yet.txt";

/// For a person who finds it. Only the file itself counts, not what is in it.
const WORDS: &str = "Sneck is about to draw its glass window for the first time since it started, \
     and removes this file right after that. If it finds the file at the next start, the drawing \
     ended Sneck, and Sneck uses solid windows.\n";

/// `window.glass` has this title in the settings.
pub(super) const CRASHED: &str = "Sneck closed unexpectedly the last time it drew its glass \
     window, so its windows are solid now. To try the glass again, turn on \"Show glass behind the \
     windows of Sneck\" in the settings under Look.";
pub(super) const NO_NOTE: &str = "Sneck could not write to its data folder, so its windows are \
     solid for now.";

pub(super) struct Guard {
    path: PathBuf,
    /// The setting `window.glass`.
    wanted: bool,
    state: State,
    /// There is a note of this run, or one that could not be removed.
    noted: bool,
    message: Option<&'static str>,
    /// Counts the attempts, so that a late report about an old one is ignored.
    attempt: u64,
}

enum State {
    /// This run has not drawn any glass.
    Untried,
    /// The note is there, and these windows are about to be drawn. The open file
    /// keeps a lock, which the system takes away when the program ends.
    Trying {
        _lock: File,
        windows: Vec<WindowHandle>,
    },
    /// This run has drawn glass and survived.
    Drawn,
    /// No glass until the person switches it off and on again.
    Stopped,
}

enum Found {
    Nothing,
    /// The program that wrote it is gone.
    Left,
    /// Another Sneck is about to draw right now.
    InUse,
}

impl Guard {
    pub fn start(folder: &Path, wanted: bool) -> Self {
        let mut guard = Self {
            path: folder.join(NAME),
            wanted,
            state: State::Untried,
            noted: false,
            message: None,
            attempt: 0,
        };
        match find(&guard.path) {
            Found::Nothing => {}
            Found::InUse => guard.state = State::Stopped,
            Found::Left if wanted => {
                guard.state = State::Stopped;
                guard.message = Some(CRASHED);
            }
            // The person has switched the glass off since then.
            Found::Left => {
                guard.forget();
            }
        }
        guard
    }

    pub fn message(&mut self) -> Option<&'static str> {
        self.message.take()
    }

    pub fn allows_glass(&self) -> bool {
        self.wanted && !matches!(self.state, State::Stopped)
    }

    pub fn switch(&mut self, wanted: bool) {
        if self.wanted == wanted {
            return;
        }
        self.wanted = wanted;
        if matches!(self.state, State::Stopped) {
            let problem = self.forget();
            self.message = problem.filter(|_| wanted);
        }
    }

    /// Starts over, unless the note cannot be removed or belongs to another Sneck.
    fn forget(&mut self) -> Option<&'static str> {
        let (state, problem) = match find(&self.path) {
            Found::Nothing => (State::Untried, None),
            Found::InUse => (State::Stopped, None),
            Found::Left => match fs::remove_file(&self.path) {
                Ok(()) => (State::Untried, None),
                Err(_) => (State::Stopped, Some(NO_NOTE)),
            },
        };
        self.state = state;
        problem
    }

    /// Asks before a window gets glass. Without a note there is no glass.
    pub fn may_draw(&mut self, window: WindowHandle) -> bool {
        match &mut self.state {
            State::Untried => match write(&self.path) {
                Ok(lock) => {
                    self.noted = true;
                    self.attempt += 1;
                    self.state = State::Trying {
                        _lock: lock,
                        windows: vec![window],
                    };
                    true
                }
                Err(problem) => {
                    self.state = State::Stopped;
                    let another_sneck = problem.kind() == ErrorKind::WouldBlock;
                    self.message = (!another_sneck).then_some(NO_NOTE);
                    false
                }
            },
            State::Trying { windows, .. } => {
                if !windows.contains(&window) {
                    windows.push(window);
                }
                true
            }
            State::Drawn => {
                self.tidy();
                true
            }
            State::Stopped => false,
        }
    }

    /// The attempt that this window is part of, if its drawing is not over.
    pub fn attempt(&self, window: WindowHandle) -> Option<u64> {
        match &self.state {
            State::Trying { windows, .. } if windows.contains(&window) => Some(self.attempt),
            _ => None,
        }
    }

    pub fn drawn(&mut self, attempt: u64) {
        if attempt == self.attempt && matches!(self.state, State::Trying { .. }) {
            self.state = State::Drawn;
            self.tidy();
        }
    }

    /// The window has left the screen, or has no glass after all. If it was never
    /// drawn, that says nothing about the glass, and the next one starts over.
    pub fn gone(&mut self, window: WindowHandle) {
        if let State::Trying { windows, .. } = &mut self.state {
            windows.retain(|other| *other != window);
            if windows.is_empty() {
                self.state = State::Untried;
                self.tidy();
            }
        }
    }

    /// Sneck ends on purpose.
    pub fn quit(&mut self) {
        if !matches!(self.state, State::Stopped) {
            self.tidy();
        }
    }

    /// Removes the note of this run. If that fails, the next opening and the end
    /// try again.
    fn tidy(&mut self) {
        if self.noted {
            self.noted = match fs::remove_file(&self.path) {
                Ok(()) => false,
                Err(problem) => problem.kind() != ErrorKind::NotFound,
            };
        }
    }
}

fn find(path: &Path) -> Found {
    match File::open(path) {
        Err(problem) if problem.kind() == ErrorKind::NotFound => Found::Nothing,
        Err(_) => Found::Left,
        Ok(file) => match file.try_lock() {
            Err(TryLockError::WouldBlock) => Found::InUse,
            _ => Found::Left,
        },
    }
}

/// Does not wait for the disk. What was written survives the end of a program,
/// and the end of the whole system says nothing about the glass.
fn write(path: &Path) -> std::io::Result<File> {
    let mut file = OpenOptions::new()
        .create(true)
        .write(true)
        .truncate(false)
        .open(path)?;
    if let Err(TryLockError::WouldBlock) = file.try_lock() {
        return Err(ErrorKind::WouldBlock.into());
    }
    file.set_len(0)?;
    file.write_all(WORDS.as_bytes())?;
    Ok(file)
}
