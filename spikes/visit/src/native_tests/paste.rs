//! The paste test on the real computer: a browser, a full-screen window, a
//! terminal and an Electron app. The loop itself is in `rounds.rs`.

use std::path::PathBuf;
use std::sync::Arc;
use std::thread::sleep;
use std::time::{Duration, Instant};

use tauri::Manager;

use crate::app::{LAUNCHER, Signal, window};
use crate::borrowed::{Blocked, Borrowed, COPYING, Copied, GivenBack, Question};
use crate::cards::{self, ROUNDS};
use crate::desk::Desk;
use crate::first::{Field, Miss, Presses};
use crate::guide::Press;
use crate::keeper::Keeper;
use crate::marks::{Marks, WORD};
use crate::native::clipboard::Board;
use crate::native::front::{self, Front};
use crate::native::keys::{self, Layout};
use crate::native::{panel, system};
use crate::outcome::{Outcome, Value, Verdict};
use crate::plan::{System, Test};
use crate::reader::{self, Reader};
use crate::rounds::{self, Sent, Stage, Stop};

/// How long the launcher may take to appear before the run ends.
const APPEAR: Duration = Duration::from_secs(3);
/// How long a typed letter may take to reach the launcher.
const TYPE: Duration = Duration::from_secs(2);
/// How long the target may take to be in front again.
const RETURN: Duration = Duration::from_secs(1);
/// The target is in front, and it gets this long to give its text field the
/// keyboard again.
const SETTLE: Duration = Duration::from_millis(30);
/// A target that cannot be read during the run gets this long for each paste.
const UNSEEN: Duration = Duration::from_millis(250);
/// How long the page or the terminal may take to answer.
const ANSWER: Duration = Duration::from_secs(1);
/// macOS gets this long to take the icon out of the Dock.
#[cfg(target_os = "macos")]
const ICON: Duration = Duration::from_millis(300);
/// The mark that is pasted into an Electron app before the run, to see whether it
/// can be copied back.
const FIRST_MARK: u32 = 0;

/// How often to paste, and who brings the target up.
#[derive(Clone, Copy)]
struct Run {
    test: Test,
    rounds: u32,
    /// Without a person, the target has this long to come up by itself.
    alone: Option<Duration>,
}

pub fn run(desk: &mut Desk, test: Test) -> Outcome {
    let run = Run {
        test,
        rounds: ROUNDS,
        alone: None,
    };
    run_with(desk, run)
}

/// The same for a machine that nobody looks at. It works only where the page or
/// the terminal comes to the front by itself.
pub fn unattended(desk: &Desk, test: Test) -> Outcome {
    let run = Run {
        test,
        rounds: 10,
        alone: Some(Duration::from_secs(40)),
    };
    let outcome = run_with(desk, run);
    if outcome.verdict == Verdict::Skipped {
        return Outcome::stopped("the target did not come to the front").and(outcome);
    }
    outcome
}

fn run_with(desk: &Desk, run: Run) -> Outcome {
    #[cfg(target_os = "macos")]
    if !crate::native::permissions::accessibility() {
        return Outcome::stopped("accessibility is off");
    }
    if !prepare_launcher(desk) {
        return Outcome::stopped("the launcher window did not load");
    }
    let app = desk.app.clone();
    let Some(spare) = desk.on_main(move || super::hotkey::register(&app)) else {
        return Outcome::stopped("both hotkeys are taken");
    };
    let (heading, over) = (
        cards::heading(System::HERE, run.test, spare),
        cards::over(System::HERE, run.test),
    );
    let (outcome, clipboard) = match Reader::start(desk.random(), &heading, &over) {
        Ok(reader) => {
            let found = with_reader(desk, run, spare, &reader, &heading);
            // The page says now that the test is over. It may cover this app.
            reader.stop();
            found
        }
        Err(_) => (Outcome::stopped("no local address"), None),
    };
    desk.shared().arm(None);
    desk.on_main(|| {
        super::hotkey::unregister();
        panel::hide(LAUNCHER, None);
    });
    set_background(desk, false);
    desk.show_guide();

    let person = run.alone.is_none();
    let failed = outcome.verdict == Verdict::Fail;
    let mut outcome = outcome.with("spare hotkey", spare);
    if let Some(given_back) = clipboard.map(|clipboard| give_back(desk, person, clipboard)) {
        outcome = given_back.note(outcome);
    }
    if person && failed {
        let other = desk.ask_button(cards::another_app(System::HERE, spare)) == Press::Yes;
        outcome = outcome.with("another app opened too", other);
    }
    outcome
}

fn give_back(desk: &Desk, person: bool, clipboard: Borrowed<Board>) -> GivenBack {
    desk.show(cards::giving_back());
    clipboard.give_back(&mut |question| ask(desk, person, question))
}

/// Asks the owner about the clipboard. Without one, whatever is there stays.
fn ask(desk: &Desk, person: bool, question: Question) -> bool {
    match question {
        Question::IsItYours => !person || desk.ask_button(cards::whose_copy()) == Press::Yes,
        Question::TryAgain => person && desk.ask_button(cards::not_put_back()) == Press::Again,
    }
}

/// Makes the launcher once and keeps it, hidden and loaded.
pub fn prepare_launcher(desk: &Desk) -> bool {
    if desk.app.get_webview_window(LAUNCHER).is_some() {
        return true;
    }
    desk.forget_signals();
    let made = window(&desk.app, LAUNCHER, "launcher")
        .inner_size(832.0, 512.0)
        .resizable(false)
        .decorations(false)
        .always_on_top(true)
        .skip_taskbar(true)
        .focused(false)
        .build();
    let Ok(launcher) = made else {
        return false;
    };
    desk.loaded(&launcher) && desk.on_main(move || panel::make_launcher(&launcher).is_ok())
}

/// The finished app has no icon in the Dock, which changes how macOS treats its
/// windows. So the test app gives its icon up during a paste test.
fn set_background(desk: &Desk, background: bool) {
    #[cfg(target_os = "macos")]
    {
        let policy = if background {
            tauri::ActivationPolicy::Accessory
        } else {
            tauri::ActivationPolicy::Regular
        };
        // If it fails, the app keeps its icon and the test is still valid.
        let _ = desk.app.set_activation_policy(policy);
    }
    #[cfg(windows)]
    let _ = (desk, background);
}

/// Runs the test. The clipboard comes back too, unless it could not be kept.
fn with_reader(
    desk: &Desk,
    run: Run,
    spare: bool,
    reader: &Arc<Reader>,
    heading: &str,
) -> (Outcome, Option<Borrowed<Board>>) {
    let test = run.test;
    let clipboard = loop {
        desk.show(cards::keeping(System::HERE));
        match Borrowed::new(Board, Keeper::start) {
            Ok(clipboard) => break clipboard,
            Err(refused) if run.alone.is_none() => {
                if desk.ask_button(cards::clipboard_not_kept(refused)) != Press::Again {
                    return (not_kept(refused.word()), None);
                }
            }
            Err(refused) => return (not_kept(refused.word()), None),
        }
    };
    let mut terminal = None;
    let opened = match test {
        Test::Browser | Test::FullScreen => {
            let page = reader.url();
            desk.on_main(move || system::open(&page))
        }
        Test::Terminal => match Terminal::open(desk, &reader.url(), heading) {
            Some(window) => {
                terminal = Some(window);
                true
            }
            None => false,
        },
        _ => true,
    };
    if !opened {
        return (Outcome::stopped("the target did not open"), Some(clipboard));
    }
    let marks = Marks::new(desk.random());
    let mut real = Real {
        desk,
        run,
        spare,
        reader: Arc::clone(reader),
        layout: desk.on_main(Layout::read),
        marks: &marks,
        front: None,
        clipboard,
        presses: Presses::default(),
        held: None,
        first_mark_pasted: false,
        first_mark_gone: false,
        unsure: 0,
    };
    let outcome = match real.wait_for_first_press() {
        Some(first) => {
            let tally = rounds::run(&mut real, &marks, run.rounds);
            let outcome = tally
                .outcome(&marks)
                .with("first", Value::Times(vec![first]));
            let outcome = real.note(outcome);
            real.empty();
            outcome
        }
        None => real.presses.without_a_run(),
    };
    drop(terminal);
    #[cfg(target_os = "macos")]
    let outcome = outcome.with("clipboard reading", crate::native::clipboard::access());
    (outcome, Some(real.clipboard))
}

fn not_kept(why: &'static str) -> Outcome {
    Outcome::stopped("clipboard could not be kept").with("reason", why)
}

/// Whether the target is back after the launcher was hidden.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Back {
    Yes,
    /// It is, and somebody holds a key.
    KeyHeld,
    /// Another window is in front or has the keyboard.
    Elsewhere,
}

struct Real<'desk> {
    desk: &'desk Desk,
    run: Run,
    spare: bool,
    reader: Arc<Reader>,
    layout: Layout,
    marks: &'desk Marks,
    /// The window that gets the text.
    front: Option<Front>,
    clipboard: Borrowed<Board>,
    presses: Presses,
    /// What the Electron app held at the end.
    held: Option<String>,
    /// The mark from before the run was sent to a document, and may still be there.
    first_mark_pasted: bool,
    /// The mark from before the run is not in that text anymore.
    first_mark_gone: bool,
    /// How often the system did not say who has the keyboard.
    unsure: u32,
}

impl Real<'_> {
    fn hide(&self) {
        let back_to = self.front;
        self.desk.on_main(move || panel::hide(LAUNCHER, back_to));
    }

    /// Whether the target is in front and has the keyboard. If the system does not say
    /// who has it, being in front is enough, and the second answer is false.
    fn in_front(&self) -> (bool, bool) {
        let now = self.desk.on_main(front::front);
        match now.filter(|_| now == self.front).map(Front::has_keyboard) {
            Some(Some(has)) => (has, true),
            Some(None) => (true, false),
            None => (false, true),
        }
    }

    /// Waits until nobody holds a key.
    fn released(&self) {
        let start = Instant::now();
        while !keys::all_up() && start.elapsed() < RETURN {
            sleep(Duration::from_millis(5));
        }
    }

    /// Waits until the target has the keyboard and nobody holds a key.
    fn returned(&mut self) -> Back {
        let start = Instant::now();
        loop {
            let (mut there, _) = self.in_front();
            if there && keys::all_up() {
                sleep(SETTLE);
                let (still, certain) = self.in_front();
                if still && keys::all_up() {
                    self.unsure += u32::from(!certain);
                    return Back::Yes;
                }
                there = still;
            }
            if start.elapsed() >= RETURN {
                return if there {
                    Back::KeyHeld
                } else {
                    Back::Elsewhere
                };
            }
            sleep(Duration::from_millis(5));
        }
    }

    /// Waits for the first press in the right window. Returns how long the
    /// launcher took to appear, or None if the test ends without a run.
    fn wait_for_first_press(&mut self) -> Option<Duration> {
        let start = Instant::now();
        let Run { test, alone, .. } = self.run;
        let spare = self.spare;
        let card = |problem: Option<&str>| cards::bring_up(System::HERE, test, spare, problem);
        self.desk.forget_answers();
        self.desk.forget_signals();
        self.desk.show(card(None));
        self.desk.shared().arm(Some(0));
        loop {
            if self.desk.pressed() == Some(Press::Stop) {
                if self.presses.none_seen() {
                    let nothing = cards::hotkey_did_nothing(System::HERE, spare);
                    if self.desk.ask_button(nothing) == Press::Yes {
                        self.presses.did_nothing();
                    }
                }
                return None;
            }
            if let Some(limit) = alone {
                if start.elapsed() > limit {
                    return None;
                }
                if self.has_come_up() {
                    keys::hotkey(spare, || {});
                }
            }
            let pressed = self
                .desk
                .wait(Duration::from_millis(200), |signal| match signal {
                    Signal::Hotkey { at, front } => Some((at, front)),
                    _ => None,
                });
            let Some((pressed, front)) = pressed else {
                continue;
            };
            match self.first_press(pressed, front) {
                Ok(first) => {
                    self.reader.begin();
                    self.desk.shared().arm(Some(0));
                    return Some(first);
                }
                Err(miss) => {
                    if !self.presses.missed(miss) {
                        return None;
                    }
                    let why = cards::missed(System::HERE, miss, self.first_mark_pasted);
                    self.desk.show(card(Some(&why)));
                    if alone.is_none() {
                        // The other window may cover the reason.
                        self.desk.show_guide();
                    }
                }
            }
        }
    }

    /// Whether the page or the terminal is there and waits for keys.
    fn has_come_up(&self) -> bool {
        match self.run.test {
            Test::Terminal => self.reader.connected(),
            _ => self.reader.wait_for_keyboard(Duration::ZERO),
        }
    }

    /// Looks whether the launcher came up, whether this is the window that the test
    /// needs, and whether that window got the keyboard back.
    fn first_press(&mut self, pressed: Instant, front: Option<Front>) -> Result<Duration, Miss> {
        let test = self.run.test;
        let front = front.ok_or(Miss::OurWindow)?;
        let shown = self.desk.wait(APPEAR, |signal| match signal {
            Signal::Drawn { round: 0, at } => Some(at - pressed),
            _ => None,
        });
        let keyboard = self.desk.on_main(|| panel::has_keyboard(LAUNCHER));
        self.front = Some(front);
        // The launcher takes the end of the key press, as it does when a person types
        // something next.
        self.released();
        self.hide();
        let shown = shown.ok_or(Miss::NotShown)?;
        if !keyboard {
            return Err(Miss::NoKeyboard);
        }

        // Only a target that had the keyboard can fail to get it back.
        match test {
            Test::Electron if front.is_electron() == Some(false) => return Err(Miss::NotElectron),
            Test::Terminal if !self.reader.connected() => return Err(Miss::NotConnected),
            Test::Browser | Test::FullScreen if !self.reader.had_keyboard(pressed) => {
                return Err(Miss::NotInTheField);
            }
            _ => {}
        }
        self.is_back(Miss::NotBack)?;
        self.catch_up()?;
        match test {
            Test::Electron => self.try_first_mark()?,
            Test::Terminal if !self.is_the_terminal() => return Err(Miss::NotInTheTerminal),
            Test::Browser | Test::FullScreen if !self.reader.wait_for_keyboard(ANSWER) => {
                return Err(Miss::KeyboardNotBack);
            }
            Test::FullScreen if !front.is_full_screen() => return Err(Miss::NotFullScreen),
            _ => {}
        }
        // The owner has read the page now, and the right window has been found.
        set_background(self.desk, true);
        #[cfg(target_os = "macos")]
        sleep(ICON);
        self.is_back(Miss::IconGone)?;
        Ok(shown)
    }

    fn is_back(&mut self, elsewhere: Miss) -> Result<(), Miss> {
        match self.returned() {
            Back::Yes => Ok(()),
            Back::KeyHeld => Err(Miss::KeyHeld),
            Back::Elsewhere => Err(elsewhere),
        }
    }

    /// If the owner copied something after the test had started, that is kept instead.
    /// It may bring up a question, so the owner presses the hotkey once more then.
    fn catch_up(&mut self) -> Result<(), Miss> {
        if self.clipboard.is_known() {
            return Ok(());
        }
        let (desk, person) = (self.desk, self.run.alone.is_none());
        self.clipboard
            .catch_up(&mut |question| {
                desk.show_guide();
                ask(desk, person, question)
            })
            .map_err(|_| Miss::NotKept)?;
        Err(Miss::JustCopied)
    }

    /// Presses an arrow key and looks whether it reaches our program, because another
    /// terminal could be in front. There the key moves the cursor at most.
    fn is_the_terminal(&self) -> bool {
        self.reader.begin();
        keys::right();
        self.reader.wait(ANSWER, |text| {
            text.ends_with("\x1b[C") || text.ends_with("\x1bOC")
        })
    }

    /// Selects everything in the target and copies it. None if the target is not in
    /// front.
    fn copy_all(&mut self) -> Option<Copied> {
        if self.returned() != Back::Yes {
            return None;
        }
        let layout = self.layout;
        Some(self.clipboard.copy(COPYING, || {
            keys::select_all(layout);
            sleep(Duration::from_millis(100));
            keys::copy(layout);
            // Else the next paste would replace what is selected.
            keys::right();
        }))
    }

    /// Looks whether the Electron app has an empty text area, pastes one mark and
    /// copies it back. Otherwise the text could not be read after the run, or it is
    /// not a text area at all. If an earlier press has done that and then something
    /// else was wrong, the mark is still there and counts.
    fn try_first_mark(&mut self) -> Result<(), Miss> {
        let mark = self.marks.mark(FIRST_MARK);
        let before = self.copy_all().ok_or(Miss::NotBack)?;
        if Field::of(&before, &mark)? == Field::FirstMark {
            return Ok(());
        }
        self.clipboard.write(&self.marks.pasted(FIRST_MARK))?;
        self.is_back(Miss::NotBack)?;
        if !self.clipboard.is_known() {
            return Err(Miss::JustCopied);
        }
        keys::paste(self.layout);
        self.first_mark_pasted = true;
        sleep(UNSEEN);
        let after = self.copy_all().ok_or(Miss::NotCopied)?;
        match Field::of(&after, &mark) {
            Ok(Field::FirstMark) => Ok(()),
            Ok(Field::Empty) | Err(Miss::NotEmpty) => Err(Miss::NotCopied),
            Err(miss) => Err(miss),
        }
    }

    /// Adds what the run needs besides the pastes.
    fn note(&self, outcome: Outcome) -> Outcome {
        let mut outcome = self.presses.note(outcome);
        outcome = outcome.with("keyboard not certain", self.unsure);
        match self.run.test {
            Test::Electron => match self.front.and_then(Front::is_electron) {
                Some(electron) => outcome = outcome.with("Electron", electron),
                None => outcome = outcome.doubt("not known whether the app is built with Electron"),
            },
            Test::FullScreen if !self.front.is_some_and(Front::is_full_screen) => {
                outcome = outcome.doubt("the window did not stay in full screen");
            }
            _ => {}
        }
        if self.first_mark_gone {
            outcome = outcome.with("mark from before the run", "gone").failed();
        }
        outcome
    }

    /// Takes our text out of the Electron app, if there is nothing else.
    fn empty(&mut self) {
        let ours = |text: &String| self.marks.only_ours(text);
        if self.held.as_ref().is_some_and(ours) && self.returned() == Back::Yes {
            keys::select_all(self.layout);
            sleep(Duration::from_millis(100));
            if self.in_front().0 {
                keys::delete();
            }
        }
    }

    /// Whether the owner pressed the hotkey to stop.
    fn asked_to_stop(&self) -> bool {
        std::iter::from_fn(|| self.desk.next_signal())
            .any(|signal| matches!(signal, Signal::Hotkey { .. }))
    }
}

impl Stage for Real<'_> {
    fn show(&mut self, round: u32) -> Result<Duration, Stop> {
        if self.asked_to_stop() {
            return Err(Stop::Asked);
        }
        self.desk.shared().arm(Some(round));
        let mut started = Instant::now();
        keys::hotkey(self.spare, || started = Instant::now());

        let mut presses = 0;
        let mut drawn = None;
        let both = self.desk.wait(APPEAR, |signal| {
            match signal {
                Signal::Hotkey { .. } => presses += 1,
                Signal::Drawn {
                    round: at_round,
                    at,
                } if at_round == round => drawn = Some(at),
                _ => {}
            }
            (presses > 0).then_some(drawn).flatten()
        });
        let Some(drawn) = both else {
            return Err(Stop::NotShown);
        };
        if presses > 1 {
            return Err(Stop::Asked);
        }
        if !self.desk.on_main(|| panel::has_keyboard(LAUNCHER)) {
            return Err(Stop::NoKeyboard);
        }
        Ok(drawn - started)
    }

    fn type_word(&mut self, round: u32) -> Result<(), Stop> {
        let mut typed = String::new();
        for letter in WORD.chars() {
            keys::letter(letter);
            typed.push(letter);
            // Each letter has to arrive before the next one is sent, so at most
            // one can end up in another window.
            let arrived = self.desk.wait(TYPE, |signal| match signal {
                Signal::Hotkey { .. } => Some(Err(Stop::Asked)),
                Signal::Typed { round: at, text } if at == round && text == typed => Some(Ok(())),
                _ => None,
            });
            arrived.unwrap_or(Err(Stop::NotTyped))?;
        }
        if !self.desk.on_main(|| panel::has_keyboard(LAUNCHER)) {
            return Err(Stop::OtherWindow);
        }
        keys::enter();
        let entered = self.desk.wait(TYPE, |signal| match signal {
            Signal::Hotkey { .. } => Some(Err(Stop::Asked)),
            Signal::Entered { round: at } if at == round => Some(Ok(())),
            _ => None,
        });
        entered.unwrap_or(Err(Stop::NotTyped))
    }

    fn paste(&mut self, text: &str) -> Sent {
        match self.clipboard.write(text) {
            Ok(()) => {}
            Err(Blocked::Newer) => return Sent::NewClipboard,
            Err(Blocked::Busy) => return Sent::ClipboardBusy,
        }
        self.hide();
        match self.returned() {
            Back::Yes => {}
            Back::KeyHeld => return Sent::KeyHeld,
            Back::Elsewhere => return Sent::Left,
        }
        if !self.clipboard.is_known() {
            return Sent::NewClipboard;
        }
        keys::paste(self.layout);
        Sent::Sent
    }

    fn arrived(&mut self, marks: &Marks, round: u32) -> bool {
        if self.run.test == Test::Electron {
            sleep(UNSEEN);
            return true;
        }
        // A terminal may ask before the first paste, and the owner answers.
        let limit = match (self.run.test, round) {
            (Test::Terminal, 1) => Duration::from_secs(30),
            _ => Duration::from_secs(3),
        };
        self.reader.wait(limit, |text| marks.arrived(text, round))
    }

    fn text(&mut self) -> Option<String> {
        self.hide();
        if self.run.test == Test::Electron {
            let Some(Copied::Text(text)) = self.copy_all() else {
                return None;
            };
            let first = self.marks.mark(FIRST_MARK);
            self.first_mark_gone = !text.contains(&first);
            let rest = text.replacen(&first, "", 1);
            self.held = Some(text);
            return Some(rest);
        }
        // A paste that arrives twice shows a moment later.
        sleep(UNSEEN);
        Some(self.reader.text())
    }

    fn progress(&mut self, done: u32, total: u32) {
        self.desk
            .show(cards::pasting(System::HERE, self.spare, done, total));
    }
}

/// A terminal window that runs a small program in the bundled Node. The program
/// ends by itself when nobody answers anymore.
struct Terminal {
    files: Vec<PathBuf>,
}

impl Terminal {
    fn open(desk: &Desk, address: &str, heading: &str) -> Option<Self> {
        let folder = desk.store.folder().ok()?;
        let here = std::env::current_exe().ok()?;
        let node = crate::programs::Programs::beside(&here)?.node;
        let script = folder.join("terminal.mjs");
        std::fs::write(&script, reader::TERMINAL).ok()?;
        // Only macOS gets the second file, which tells Terminal what to run.
        let start = folder.join("Sneck test.command");
        let terminal = Self {
            files: vec![script.clone(), start.clone()],
        };
        #[cfg(target_os = "macos")]
        {
            use std::os::unix::fs::PermissionsExt;
            let quoted = |text: &str| format!("'{}'", text.replace('\'', r"'\''"));
            let line = format!(
                "#!/bin/sh\nexec {} {} {} {}\n",
                quoted(node.to_str()?),
                quoted(script.to_str()?),
                quoted(address),
                quoted(heading)
            );
            std::fs::write(&start, line).ok()?;
            std::fs::set_permissions(&start, std::fs::Permissions::from_mode(0o700)).ok()?;
            let opened = std::process::Command::new("/usr/bin/open")
                .args(["-a", "Terminal"])
                .arg(&start)
                .status();
            if !opened.is_ok_and(|status| status.success()) {
                return None;
            }
        }
        #[cfg(windows)]
        {
            let mut command = std::process::Command::new(node);
            command.arg(&script).args([address, heading]);
            system::start_in_terminal(&mut command).ok()?;
        }
        Some(terminal)
    }
}

impl Drop for Terminal {
    fn drop(&mut self) {
        for file in &self.files {
            let _ = std::fs::remove_file(file);
        }
    }
}
