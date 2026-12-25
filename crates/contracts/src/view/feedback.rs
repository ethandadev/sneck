use serde::de::Error as _;
use serde::{Deserialize, Deserializer, Serialize};
use ts_rs::TS;

use super::Picture;
use crate::capability::KeyCombo;
use crate::names::HandlerId;
use crate::problem::Problem;

/// How complete the view is. What is already there stays visible and usable in
/// every state.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize, TS)]
#[serde(tag = "state", rename_all = "kebab-case")]
pub enum LoadState {
    #[default]
    Ready,
    Loading,
    /// Some of it is still missing, or never came.
    Partial {
        /// For example "Still looking in files" or "Stopped: this pattern takes
        /// too long".
        why: String,
        /// More is on its way.
        still_working: bool,
    },
    Failed {
        problem: Problem,
    },
}

/// A short message of an extension. Each command has at most one. It stays until
/// it is replaced, taken away or closed by the person, also after the view of
/// the command has closed, and its buttons go on working.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(optional_fields = nullable)]
pub struct Toast {
    pub kind: ToastKind,
    pub title: String,
    pub text: Option<String>,
    /// At most `MOST_BUTTONS`.
    #[serde(deserialize_with = "few_buttons")]
    pub buttons: Vec<ToastButton>,
}

/// On a toast, and on the short message of a command.
pub const MOST_BUTTONS: usize = 2;

/// Refuses the whole message if it has more.
pub(crate) fn few_buttons<'de, D, T>(source: D) -> Result<Vec<T>, D::Error>
where
    D: Deserializer<'de>,
    T: Deserialize<'de>,
{
    let buttons = Vec::deserialize(source)?;
    if buttons.len() > MOST_BUTTONS {
        let count = buttons.len();
        return Err(D::Error::invalid_length(count, &"at most two buttons"));
    }
    Ok(buttons)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "kebab-case")]
pub enum ToastKind {
    Working,
    Success,
    Failure,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(optional_fields = nullable)]
pub struct ToastButton {
    pub title: String,
    pub keys: Option<KeyCombo>,
    pub on_press: HandlerId,
}

/// On the short message of a command. It has no key, because the strip never
/// takes the keyboard.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct StripButton {
    pub title: String,
    pub on_press: HandlerId,
}

/// A question that has to be answered before anything else. It never stands in
/// for an approval.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(optional_fields = nullable)]
pub struct Alert {
    pub title: String,
    pub text: Option<String>,
    pub picture: Option<Picture>,
    /// The words on the button for yes.
    pub yes: String,
    pub yes_is_danger: bool,
    pub no: String,
    /// The button for no does the harm, as in "Keep" and "Delete all".
    pub no_is_danger: bool,
    /// Offers not to ask again. The owner keeps the choice.
    pub can_remember: bool,
    /// Gets `answer`. Esc means no, but it does nothing with `no_is_danger`,
    /// because closing something must never do harm.
    pub on_answer: HandlerId,
}
