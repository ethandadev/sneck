//! Every word the guide shows.

use crate::guide::{Card, Press, Tone};
use crate::outcome::Outcome;
use crate::plan::{System, Test};

/// How often each paste test pastes.
pub const ROUNDS: u32 = 50;

/// The names of the keys, which depend on the system and on whether the usual
/// hotkey was free.
pub fn hotkey(system: System, spare: bool) -> &'static str {
    match (system, spare) {
        (System::Macos, false) => "Option+Space",
        (System::Macos, true) => "Control+Option+Space",
        (_, false) => "Alt+Space",
        (_, true) => "Ctrl+Alt+Space",
    }
}

fn full_screen(system: System) -> &'static str {
    match system {
        System::Macos => "Control+Command+F",
        _ => "F11",
    }
}

fn computer(system: System) -> &'static str {
    match system {
        System::Macos => "Mac",
        _ => "PC",
    }
}

fn start(card: Card) -> Card {
    card.button(Press::Start, "Start")
        .button(Press::Skip, "Skip")
}

/// What a test does and what the owner has to do for it, before it starts.
/// `updated` says that the app has been replaced since the permissions test.
pub fn intro(system: System, test: Test, updated: bool) -> Card {
    const CLIPBOARD: &str = "The clipboard, for a minute. What you had copied is put back, and clipboard managers are told to skip the test text.";
    const CLIPBOARD_IN_ELECTRON: &str = "The clipboard, for a minute. What you had copied is put back. To read the text back, the test copies it inside that app, so a clipboard manager may keep the test text. In the document it is deleted at the end.";
    let hotkey = hotkey(system, false);
    let paste = |title: &str, first: &str, changes: &str| {
        Card::new(title)
            .text(first)
            .text(format!(
                "You press {hotkey} once. Then the app opens the launcher, types, hides it and pastes {ROUNDS} times by itself. That takes about a minute, and you keep your hands off meanwhile."
            ))
            .changes(changes)
    };
    let card = match test {
        Test::Permissions => Card::new("Give two permissions")
            .text("macOS asks for two permissions. The update test later shows whether they last.")
            .step("Accessibility: switch Sneck on in System Settings. The other tests need it to press keys.")
            .step("Automation: choose Allow when macOS asks whether Sneck may control Finder.")
            .changes("Both permissions stay, because the finished app needs them too. You can take them back in System Settings. A test key is saved in your keychain. It opens nothing, and the last step removes it."),
        Test::Programs => Card::new("Start the bundled programs")
            .text(match system {
                System::Windows => "Starts Node, esbuild and a small native module, and lets Windows read a word in a picture that the app draws. It also reads whether Smart App Control is on.",
                System::Macos => "Starts Node, esbuild and a small native module. It also looks which kinds of signing certificates you have, and keeps only yes or no.",
                System::Other => "Starts Node, esbuild and a small native module.",
            })
            .text("You do not have to do anything.")
            .changes("Nothing."),
        Test::Browser => paste(
            "Paste into the browser",
            "Opens a test page from this computer in your usual browser.",
            CLIPBOARD,
        ),
        Test::FullScreen => paste(
            "Paste into a full-screen window",
            "Uses the same test page, with the browser window in full screen.",
            CLIPBOARD,
        ),
        Test::Terminal => paste(
            "Paste into the terminal",
            "Opens a new terminal window with a small program that only waits for text.",
            CLIPBOARD,
        ),
        Test::Electron => paste(
            "Paste into an Electron app",
            "Needs an app that is built with Electron, such as Visual Studio Code or Obsidian. If you have none, skip this.",
            CLIPBOARD_IN_ELECTRON,
        ),
        Test::Overlay => Card::new("Click through a window")
            .text("Covers each screen with a see-through window and clicks five times below it.")
            .text("Hands off the mouse for a few seconds. Then you answer one question.")
            .changes("The place of the pointer, which is put back."),
        Test::Reminder => Card::new("Get a notification after sleep")
            .text(format!(
                "Optional, about 3 minutes. The app sets a notification that comes after 60 seconds. You put the {} to sleep before that and wake it after 2 minutes.",
                computer(system)
            ))
            .changes(match system {
                System::Macos => "macOS asks whether Sneck may send notifications, and keeps your answer. The test notification is removed afterwards.",
                _ => "Nothing that stays. The test notification is removed afterwards.",
            }),
        Test::Update if updated => Card::new("Look at the updated app")
            .text("The update is in. The app now checks whether both permissions and the test key still work. It asks macOS in a way that shows no question.")
            .text("Then you answer one question.")
            .changes("Nothing."),
        Test::Update => Card::new("Update the app")
            .text("Replaces this test app with its second build, through the install script you used before. The new build opens by itself and goes on here.")
            .changes("The installed app. Your results are saved first."),
        Test::Lock => Card::new("Lock the screen")
            .text("This is the last test. It locks your screen right away, and you unlock it as usual.")
            .changes("Nothing. Your apps stay open."),
    };
    start(card)
}

pub fn wait_for_accessibility() -> Card {
    Card::new("Switch Sneck on")
        .step("Open System Settings, Privacy & Security, Accessibility.")
        .step("Switch Sneck on. This page goes on by itself.")
        .button(Press::OpenSettings, "Open the settings")
        .button(Press::Skip, "Skip")
}

pub fn wait_for_finder() -> Card {
    Card::new("Allow Sneck to ask Finder").step("Choose Allow in the question that macOS shows.")
}

pub fn working(test: Test) -> Card {
    Card::new(test.name()).text("Working. This takes a few seconds.")
}

/// What the owner does before the first press of the hotkey.
pub fn bring_up(system: System, test: Test, spare: bool, problem: Option<&str>) -> Card {
    let press = format!(
        "Press {} and keep your hands off. Pressing it again stops the test.",
        hotkey(system, spare)
    );
    let card = match test {
        Test::Browser => Card::new("Click into the test page").step("Click into the text field of the page that has just opened."),
        Test::FullScreen => Card::new("Make the browser full screen")
            .step(format!("Bring up the test page and press {}.", full_screen(system)))
            .step("Click into its text field."),
        Test::Terminal => Card::new("Click into the terminal")
            .step("Click into the terminal window that has just opened.")
            .step("If the terminal later asks whether to paste, choose to paste. It is the test text."),
        _ => Card::new("Click into an Electron app")
            .step("Open a new, empty document or note. Do not use a chat, so that nobody gets the test text by accident.")
            .step("Click into its empty text area."),
    };
    let card = card
        .step(press)
        .text("This window comes back when the test is over.")
        .button(Press::Stop, "Stop this test");
    match problem {
        Some(problem) => card.note(Tone::Warning, problem),
        None => card,
    }
}

pub fn pasting(system: System, spare: bool, done: u32, total: u32) -> Card {
    Card::new("Hands off, please")
        .text(format!(
            "The app is typing and pasting. Press {} to stop.",
            hotkey(system, spare)
        ))
        .progress(done, total)
}

/// What the test page and the test terminal tell the owner. They may cover this
/// window, so they have to say everything.
pub fn heading(system: System, test: Test, spare: bool) -> String {
    let press = format!("then press {}", hotkey(system, spare));
    match test {
        Test::FullScreen => format!(
            "Press {} for full screen, click into this field, {press}",
            full_screen(system)
        ),
        Test::Terminal => format!("Click into this window, {press}"),
        _ => format!("Click into this field, {press}"),
    }
}

pub const LET_GO: &str = "A key was still down. Let go of all keys and press the hotkey again.";
pub const NOT_IN_OUR_WINDOW: &str =
    "This window was still in front. Click into the other one first.";
pub const NOT_IN_THE_FIELD: &str =
    "The text field of the test page did not have the keyboard. Click into it first.";
pub const NOT_FULL_SCREEN: &str = "The browser window was not in full screen yet.";
pub const NOT_CONNECTED: &str =
    "The program in the terminal has not started yet. Wait until its text appears.";
pub const NOT_IN_THE_TERMINAL: &str =
    "Another window had the keyboard. Click into the terminal window that the test has opened.";
pub const NOT_ELECTRON: &str =
    "That app is not built with Electron. Try another one, or stop this test.";
pub const NOT_EMPTY: &str =
    "That text area was not empty. Nothing in it was changed. Use an empty one.";

/// Shown while the clipboard is kept, which macOS may ask about.
pub fn keeping(system: System) -> Card {
    let card = Card::new("Getting ready");
    match system {
        System::Macos => card.text("If macOS asks whether Sneck may paste from another app, allow it. Sneck keeps what you had copied to put it back."),
        _ => card.text("This takes a moment."),
    }
}

pub fn clipboard_not_kept() -> Card {
    Card::new("The clipboard holds something the app cannot put back")
        .text("Copy a short text anywhere, then try again. Nothing was changed.")
        .button(Press::Again, "Try again")
        .button(Press::Next, "Next test")
}

pub fn clicking() -> Card {
    Card::new("Hands off the mouse, please")
        .text("The app is clicking below the see-through windows.")
}

pub fn seen_circles(screens: u32) -> Card {
    let title = match screens {
        1 => "Do you see a large circle on the screen?".to_owned(),
        _ => format!("Do you see a large circle on each of your {screens} screens?"),
    };
    Card::new(title)
        .text("It goes away when you answer.")
        .button(Press::Yes, "Yes")
        .button(Press::No, "No")
}

pub fn wait_for_notifications() -> Card {
    Card::new("Allow notifications").step("Choose Allow in the question that macOS shows.")
}

pub fn go_to_sleep(system: System) -> Card {
    let computer = computer(system);
    Card::new(format!("Put the {computer} to sleep now"))
        .step(match system {
            System::Macos => "Choose Sleep in the Apple menu.",
            _ => "Open the Start menu, choose Power, then Sleep.",
        })
        .step(format!("Wake the {computer} after 2 minutes and sign in."))
        .step("Look for a notification with the title Sneck test.")
        .button(Press::Stop, "Stop this test")
}

pub fn look_for_notification() -> Card {
    Card::new("Looking for the notification").text("Leave it where it is for a few seconds.")
}

pub fn seen_notification() -> Card {
    Card::new("How often did the notification appear?")
        .button(Press::Yes, "Once")
        .button(Press::More, "More than once")
        .button(Press::No, "Not at all")
}

pub const UPDATE: &str = "bash install-macos.sh --version 0.0.2";

pub fn update() -> Card {
    Card::new("Run the install script")
        .step("Open Terminal in the folder where you saved the script, usually your home folder.")
        .step("Paste this line and press Return. If macOS asks to use your signing key, choose Always Allow.")
        .step("The new build opens by itself. This window closes.")
        .exact(UPDATE)
        .button(Press::Stop, "Stop this test")
}

pub fn seen_question() -> Card {
    Card::new("Did macOS ask you anything after the update?")
        .text("For example whether Sneck may use the keychain or control the computer. Questions during the installation do not count.")
        .button(Press::No, "No")
        .button(Press::Yes, "Yes")
}

/// Shown when a test did not pass, with what was measured.
pub fn problem(test: Test, outcome: &Outcome) -> Card {
    Card::new(format!("{}: not passed", test.name()))
        .text("This is a result too, so you can go on. Repeat it if you moved the mouse or pressed a key.")
        .note(Tone::Danger, outcome.facts().join(", "))
        .button(Press::Next, "Next test")
        .button(Press::Again, "Repeat")
}

pub fn finish(system: System, result: &str, open: usize, cleaned: Option<bool>) -> Card {
    let card = Card::new("Copy the result into the chat")
        .text("It holds numbers, pass or fail and system versions. It is also in the file sneck-visit.txt in your home folder.")
        .exact(result);
    let card = match open {
        0 => card,
        1 => card.text("One test has not run. Choose it in the list if you still want to run it."),
        _ => card.text(format!(
            "{open} tests have not run. Choose one in the list if you still want to run it."
        )),
    };
    match cleaned {
        None => card
            .text(match system {
                System::Macos => "Afterwards, clean up. That removes the test key, the notification and the saved state, but keeps the result file.",
                _ => "Afterwards, clean up. That removes the notification and the saved state, but keeps the result file.",
            })
            .button(Press::CleanUp, "Clean up"),
        Some(true) => card.note(
            Tone::Success,
            "Cleaned up. You can close the app. When you install Sneck later, it replaces this test app.",
        ),
        Some(false) => card
            .note(Tone::Warning, "Something could not be removed. Try once more.")
            .button(Press::CleanUp, "Clean up"),
    }
}

/// Every card of a system, to look at them without running the tests.
pub fn all(system: System) -> Vec<Card> {
    let mut cards: Vec<_> = system
        .tests()
        .iter()
        .map(|test| intro(system, *test, false))
        .collect();
    let failed = Outcome::passed_if(false)
        .with("pasted", 12_u32)
        .with("stopped", "paste did not arrive");
    if system == System::Macos {
        cards.extend([
            intro(system, Test::Update, true),
            wait_for_accessibility(),
            wait_for_finder(),
            wait_for_notifications(),
            update(),
            seen_question(),
        ]);
    }
    for test in [
        Test::Browser,
        Test::FullScreen,
        Test::Terminal,
        Test::Electron,
    ] {
        cards.push(bring_up(system, test, false, None));
    }
    let result = "Sneck visit, build 0.0.2\nsystem 26.5.1, build 25F80, screens 2\nPaste, browser: pass. pasted 50 of 50, left to you 0, missing 0, repeated 0";
    cards.extend([
        bring_up(system, Test::Electron, true, Some(NOT_ELECTRON)),
        bring_up(system, Test::Terminal, true, Some(NOT_IN_THE_TERMINAL)),
        keeping(system),
        working(Test::Programs),
        pasting(system, false, 18, ROUNDS),
        clipboard_not_kept(),
        clicking(),
        seen_circles(1),
        seen_circles(2),
        go_to_sleep(system),
        look_for_notification(),
        seen_notification(),
        problem(Test::Terminal, &failed),
        finish(system, result, 2, None),
        finish(system, result, 0, Some(true)),
        finish(system, result, 1, Some(false)),
    ]);
    cards
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Everything a person reads on a card.
    fn words(card: &Card) -> Vec<&str> {
        let mut words = vec![card.title.as_str()];
        words.extend(card.text.iter().chain(&card.steps).map(String::as_str));
        words.extend(card.changes.as_deref());
        words.extend(card.note.as_ref().map(|note| note.text.as_str()));
        words.extend(card.buttons.iter().map(|button| button.label.as_str()));
        words
    }

    #[test]
    fn the_words_keep_to_the_rules_for_text() {
        for system in [System::Macos, System::Windows, System::Other] {
            for card in all(system) {
                for text in words(&card) {
                    assert!(
                        !text.is_empty() && !text.contains([';', '\u{2014}', '!']),
                        "{text}"
                    );
                }
            }
        }
    }

    #[test]
    fn every_test_can_be_skipped_and_says_what_it_changes() {
        for system in [System::Macos, System::Windows, System::Other] {
            for test in system.tests() {
                let card = intro(system, *test, false);
                let presses: Vec<_> = card.buttons.iter().map(|button| button.press).collect();
                assert_eq!(presses, [Press::Start, Press::Skip]);
                assert!(card.changes.is_some(), "{test:?}");
            }
        }
    }

    #[test]
    fn a_pc_is_never_told_about_a_mac() {
        for card in all(System::Windows) {
            for text in words(&card) {
                for word in ["macOS", "Mac ", "Option+", "Command", "Finder", "test key"] {
                    assert!(!text.contains(word), "{text}");
                }
            }
        }
    }
}
