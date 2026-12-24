//! What an action is: its catalog entry, its operations, and the two steps
//! that every operation runs in.

mod call;
mod guard;
mod handler;
mod input;
mod link;
mod operation;
mod target;

pub use call::{CheckedCall, Needs, Outgoing, ReadNote, ResolvedCall, UncheckedCall};
pub use handler::{
    ActionHandlers, AtStart, Caller, Context, Handler, Invocation, Outcome, Output, Recognize,
    Screen, ScreenCall, ScreenSink, Services, Takes, Trigger, Typed, Undo, calculate,
};
pub use input::{Choice, FieldKind, FillFrom, Input, InputField, InputSource};
pub use link::LinkKind;
pub use operation::{
    AiUse, LONGEST_TIMEOUT, LauncherWindow, OfInput, Operation, OperationRef, OperationSpec,
    OutputSpec, PermissionNeed, Reach, ReadSource, Risk, SendsHost, SendsTo, State,
};
pub use target::{Change, Difference, Target, TargetKind, compare};

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::names::{ActionId, OperationId};
use crate::system::{PerSystem, System};

/// One entry of the registry. Search, settings, the AI and the tests all read
/// this same entry, from one table in `crates/actions/catalog.toml`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(optional_fields = nullable)]
pub struct ActionSpec {
    /// 1 to 100. An action of kind `core` has none.
    #[serde(default)]
    pub number: Option<u16>,
    pub id: ActionId,
    pub title: PerSystem<String>,
    /// What it does, in one plain sentence without a period at the end.
    pub does: PerSystem<String>,
    /// The word on the bar, which says what Enter does here, such as "Show",
    /// "Copy" or "Empty". It becomes `enter` of the row.
    pub enter: PerSystem<String>,
    /// A Lucide icon by its name, such as `lock-keyhole`. It becomes the picture
    /// of the row.
    pub icon: String,
    #[serde(default)]
    pub keywords: Vec<String>,
    pub kind: ActionKind,
    pub group: Group,
    pub view: ViewKind,
    /// How far Enter reaches, which is how far the first operation reaches.
    pub reach: Reach,
    /// Whether some change it makes can be taken back.
    #[serde(default)]
    pub undo: bool,
    pub platforms: Vec<System>,
    /// Sources to name, such as whose rates are used.
    #[serde(default)]
    pub credits: Vec<String>,
    /// Enter runs the first one.
    pub operations: Vec<OperationSpec>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "kebab-case")]
pub enum ActionKind {
    Useful,
    /// Hidden by the setting that hides all funny actions.
    Funny,
    /// Part of the launcher itself, such as opening an app. Not one of the 100.
    Core,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "kebab-case")]
pub enum Group {
    Text,
    Developer,
    System,
    Files,
    Time,
    Everyday,
    Games,
    Office,
    Silly,
    Launcher,
}

/// What appears when the action is picked.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "kebab-case")]
pub enum ViewKind {
    /// It runs, and only a message says how it went.
    None,
    /// It runs and shows its result.
    Result,
    /// The launcher draws the fields from `input` and puts the screen of the
    /// operation under them. The result follows what you type if the operation
    /// says `as_you_type`.
    Form,
    /// It draws a view of its own, such as a list or a game.
    Own,
    /// It draws over the screen.
    Overlay,
}

const LONGEST_TITLE: usize = 32;
const LONGEST_SENTENCE: usize = 80;
/// It never takes the room of the title.
const LONGEST_ENTER: usize = 12;
/// Together they leave room for a separator in the 64 characters of a tool name.
const LONGEST_ACTION_ID: usize = 40;
const LONGEST_OPERATION_ID: usize = 20;

impl ActionSpec {
    pub fn operation(&self, id: &OperationId) -> Option<&OperationSpec> {
        self.operations.iter().find(|operation| operation.id == *id)
    }

    /// Everything that is wrong with this entry, as sentences for the author.
    pub fn faults(&self) -> Vec<String> {
        let mut faults = Vec::new();
        let mut fault = |text: String| faults.push(format!("{}: {text}", self.id));

        if (self.kind == ActionKind::Core) != self.number.is_none() {
            fault("only a core action has no number".into());
        }
        if self.id.as_str().len() > LONGEST_ACTION_ID || self.id.as_str().contains('.') {
            fault(format!(
                "the id has a dot or is over {LONGEST_ACTION_ID} characters"
            ));
        }
        for system in System::ALL {
            let texts = [
                ("title", self.title.on(system), LONGEST_TITLE),
                ("does", self.does.on(system), LONGEST_SENTENCE),
                ("enter", self.enter.on(system), LONGEST_ENTER),
            ];
            for (name, text, longest) in texts {
                if text.trim().is_empty() || text.trim() != text {
                    fault(format!("{name} is empty or has spaces around it"));
                }
                if text.chars().count() > longest {
                    fault(format!("{name} is over {longest} characters: {text}"));
                }
                // em-dash-ok: it is what this refuses.
                if text.contains([';', '\u{2013}', '\u{2014}']) {
                    fault(format!("{name} has a semicolon or a long dash: {text}"));
                }
            }
        }
        let is_in_icon = |one: u8| matches!(one, b'a'..=b'z' | b'0'..=b'9' | b'-');
        if self.icon.is_empty() || !self.icon.bytes().all(is_in_icon) {
            fault(format!("{:?} is no name of a Lucide icon", self.icon));
        }
        if self.platforms.is_empty() {
            fault("no platform".into());
        }

        let mut ids = BTreeSet::new();
        for operation in &self.operations {
            if !ids.insert(&operation.id) {
                fault(format!("two operations are called {}", operation.id));
            }
            if operation.id.as_str().len() > LONGEST_OPERATION_ID {
                fault(format!(
                    "the id {} is over {LONGEST_OPERATION_ID} characters",
                    operation.id
                ));
            }
            for text in operation.faults() {
                fault(format!("{}: {text}", operation.id));
            }
        }
        match self.operations.first() {
            None => fault("no operation".into()),
            Some(first) => {
                if first.unlisted {
                    fault("Enter runs the first operation, so it cannot be unlisted".into());
                }
                let nothing = self.reach == Reach::None && first.reach() == Reach::Here;
                if self.reach != first.reach() && !nothing {
                    fault(format!(
                        "reach is {:?}, but the first operation reaches {:?}",
                        self.reach,
                        first.reach()
                    ));
                }
            }
        }
        if self.undo && !self.operations.iter().any(|one| one.risk == Risk::Change) {
            fault("undo needs an operation of risk change".into());
        }
        faults
    }
}
