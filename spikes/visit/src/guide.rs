//! What the guide window shows. The Rust side decides everything and the window
//! only draws it, so there is one place for the words (`cards.rs`).

use serde::{Deserialize, Serialize};

use crate::outcome::Verdict;
use crate::plan::{System, Test};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Press {
    Start,
    Skip,
    Stop,
    Again,
    Next,
    Yes,
    No,
    More,
    OpenSettings,
    CleanUp,
}

/// What the owner clicked: a button of the card, or a test in the list.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Answer {
    Button(Press),
    Test(Test),
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Button {
    pub press: Press,
    pub label: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Tone {
    Success,
    Warning,
    Danger,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Note {
    pub tone: Tone,
    pub text: String,
}

/// One page of the guide.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub struct Card {
    pub title: String,
    pub text: Vec<String>,
    /// What the owner does, in order.
    pub steps: Vec<String>,
    /// What the test changes on the computer, and how it is undone.
    pub changes: Option<String>,
    pub note: Option<Note>,
    /// A command or the result, shown as it is and with a button to copy it.
    pub exact: Option<String>,
    pub buttons: Vec<Button>,
    /// How many rounds are done, and of how many.
    pub progress: Option<(u32, u32)>,
}

impl Card {
    pub fn new(title: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            ..Self::default()
        }
    }

    pub fn text(mut self, text: impl Into<String>) -> Self {
        self.text.push(text.into());
        self
    }

    pub fn step(mut self, step: impl Into<String>) -> Self {
        self.steps.push(step.into());
        self
    }

    pub fn changes(mut self, changes: impl Into<String>) -> Self {
        self.changes = Some(changes.into());
        self
    }

    pub fn note(mut self, tone: Tone, text: impl Into<String>) -> Self {
        let text = text.into();
        self.note = Some(Note { tone, text });
        self
    }

    pub fn exact(mut self, exact: impl Into<String>) -> Self {
        self.exact = Some(exact.into());
        self
    }

    pub fn button(mut self, press: Press, label: impl Into<String>) -> Self {
        let label = label.into();
        self.buttons.push(Button { press, label });
        self
    }

    pub fn progress(mut self, done: u32, total: u32) -> Self {
        self.progress = Some((done, total));
        self
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Row {
    pub test: Test,
    pub name: &'static str,
    /// How the last try went. None as long as the test has not run.
    pub verdict: Option<Verdict>,
    pub tries: usize,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct View {
    pub system: System,
    pub build: String,
    pub tests: Vec<Row>,
    /// Whether the owner can choose a test from the list now.
    pub open: bool,
    pub current: Option<Test>,
    pub card: Card,
}
