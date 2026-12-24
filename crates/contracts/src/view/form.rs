use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::{Picture, SearchField};
use crate::names::HandlerId;

/// Fields in one column. An action in its panel can submit them all. A detail, a
/// list or a grid after them shows what comes out while the person types.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize, TS)]
#[ts(optional_fields = nullable)]
pub struct Form {
    pub title: Option<String>,
    /// Beside the title, for example to the page that explains the fields.
    pub link: Option<FormLink>,
    /// Keeps what was typed when the form is closed without submitting, and
    /// hands it back when the command starts again.
    pub keeps_draft: bool,
    /// Gets every field after each change of one of them.
    pub on_change: Option<HandlerId>,
}

/// Opened through the launcher, like every link in a view.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct FormLink {
    pub text: String,
    pub url: String,
}

/// What every field has. All of them have two values more:
///
/// - `value` holds the field. After every update the window puts it there again,
///   unless the person has changed the field since the event that the update
///   answers. Nothing leaves the field to the person.
/// - `default` is what a new field starts with if there is no `value`, no draft
///   and nothing from last time.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(optional_fields = nullable)]
pub struct Field {
    /// Any text for an extension. A built-in action uses the name of its input.
    pub name: String,
    pub label: Option<String>,
    /// More about it, next to the label.
    pub info: Option<String>,
    /// What is wrong with the value.
    pub error: Option<String>,
    /// Starts with the value from last time. Never used for a secret.
    pub remembers: bool,
    /// Gets the value after each change, and once at the start if the window
    /// picked one by itself, from last time or because a dropdown always has
    /// one.
    pub on_change: Option<HandlerId>,
    /// Gets the value when the field gets the keyboard.
    pub on_focus: Option<HandlerId>,
    /// Gets the value when the field loses the keyboard.
    pub on_leave: Option<HandlerId>,
}

impl Field {
    pub fn new(name: impl Into<String>, label: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            label: Some(label.into()),
            info: None,
            error: None,
            remembers: false,
            on_change: None,
            on_focus: None,
            on_leave: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(optional_fields = nullable)]
pub struct TextField {
    #[serde(flatten)]
    pub field: Field,
    pub value: Option<String>,
    pub default: Option<String>,
    pub hint: Option<String>,
    /// Several lines.
    pub lines: bool,
    /// Hides what is typed.
    pub secret: bool,
    /// Offers keys for bold, links and lists.
    pub markdown: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(optional_fields = nullable)]
pub struct Checkbox {
    #[serde(flatten)]
    pub field: Field,
    /// The words beside the box.
    pub text: String,
    pub value: Option<bool>,
    pub default: Option<bool>,
}

/// Its value is `2026-12-23`, or `2026-12-23T14:00` with a time, in the
/// person's own time zone. An empty text is no date, in both directions.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(optional_fields = nullable)]
pub struct DateField {
    #[serde(flatten)]
    pub field: Field,
    pub value: Option<String>,
    pub default: Option<String>,
    pub with_time: bool,
    /// The first moment that can be picked, written like the value. With
    /// `with_time`, a day without a time means its start.
    pub earliest: Option<String>,
    /// The last moment that can be picked. With `with_time`, a day without a time
    /// means its end, so whoever means midnight writes `T00:00` behind it.
    pub latest: Option<String>,
}

/// One choice from `dropdown-item` children, in a form or beside the search
/// field of a list. A value from last time counts only if an item still has it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(optional_fields = nullable)]
pub struct Dropdown {
    #[serde(flatten)]
    pub field: Field,
    pub value: Option<String>,
    pub default: Option<String>,
    pub search: Option<SearchField>,
    pub loading: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(optional_fields = nullable)]
pub struct DropdownItem {
    pub value: String,
    pub title: String,
    pub picture: Option<Picture>,
    pub keywords: Vec<String>,
}

/// Several choices from `dropdown-item` children.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(optional_fields = nullable)]
pub struct TagPicker {
    #[serde(flatten)]
    pub field: Field,
    pub value: Option<Vec<String>>,
    pub default: Option<Vec<String>>,
    pub hint: Option<String>,
}

/// Its value is a list of full paths. The window gets them from the dialog of the
/// system with `view.pick-files`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(optional_fields = nullable)]
pub struct FilePicker {
    #[serde(flatten)]
    pub field: Field,
    pub value: Option<Vec<String>>,
    pub default: Option<Vec<String>>,
    pub files: bool,
    pub folders: bool,
    pub several: bool,
    pub hidden_files: bool,
}

/// Words between the fields.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(optional_fields = nullable)]
pub struct FormText {
    pub title: Option<String>,
    pub text: String,
}
