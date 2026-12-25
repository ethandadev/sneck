use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::names::{HandlerId, ViewId};
use crate::value::{Generation, Value};

/// Something the person did in a view. The owner looks the handler up and drops
/// the event if it no longer has it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ViewEvent {
    pub view: ViewId,
    /// The last update that the window had drawn when the person did this, or 0
    /// if there was none, as for the toast of a command without a view. Where an
    /// owner cannot promise that a handler still acts on the same thing, it drops
    /// the event if that thing has changed since.
    pub revision: u32,
    pub handler: HandlerId,
    /// Goes up with every change of a text, a value or the selection. Every
    /// event is answered by an update that carries it back.
    pub generation: Generation,
    pub value: EventValue,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum EventValue {
    /// A button or an action that submits nothing and asks for no date.
    None,
    /// The new value of one field, the text of a search field, the key of the
    /// selected item, the date of an action with `picks_date`, or what a drawing
    /// reports. An empty text means no date and no selected item.
    Value { value: Value },
    /// Every field of a form by its name. An empty text means no date here too.
    Form { values: BTreeMap<String, Value> },
    /// The answer to an alert.
    Answer { yes: bool, remember: bool },
}

/// What the person left in a view, for when it opens again. The window forgets
/// it when it is hidden, and the launcher keeps it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(optional_fields = nullable)]
pub struct Kept {
    pub view: ViewId,
    /// The text of the search field on top.
    pub search: Option<String>,
    /// The key of the selected item.
    pub selected: Option<String>,
    /// Every field of the form by its name, without secret ones.
    pub fields: BTreeMap<String, KeptField>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct KeptField {
    pub value: Value,
    /// It came from a `date-field`, so an extension gets a date and no text.
    pub is_date: bool,
}
