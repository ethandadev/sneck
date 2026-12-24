use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::{GridLayout, Picture, Tint};
use crate::names::HandlerId;
use crate::value::Timestamp;

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize, TS)]
#[ts(optional_fields = nullable)]
pub struct List {
    pub title: Option<String>,
    pub search: Option<SearchField>,
    /// Shows the `detail` of the selected item beside the list.
    pub shows_detail: bool,
    /// The key of the selected item, if the owner decides that. See `ViewUpdate`.
    pub selected: Option<String>,
    /// Gets the key of each item that is selected.
    pub on_select: Option<HandlerId>,
    /// There are more items. Runs when the person gets near the end. How many
    /// come at a time is not known here, so the window shows one row for them.
    pub on_more: Option<HandlerId>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(optional_fields = nullable)]
pub struct SearchField {
    pub hint: Option<String>,
    /// Replaces what is typed. Nothing leaves it alone. See `ViewUpdate`.
    pub text: Option<String>,
    pub filter: Filter,
    /// Gets the text after each change.
    pub on_change: Option<HandlerId>,
    /// Waits until typing pauses before `on_change` runs.
    pub wait_for_pause: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "kebab-case")]
pub enum Filter {
    /// The interface filters by title, subtitle and keywords, best match first.
    Ranked,
    /// The same, but sections and items keep their order.
    KeepOrder,
    /// The owner sends new items for each text.
    Owner,
}

/// A group with a heading, in a list, a grid or a dropdown.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize, TS)]
#[ts(optional_fields = nullable)]
pub struct Section {
    pub title: Option<String>,
    pub subtitle: Option<String>,
    /// In a grid only, if it differs from the rest.
    pub layout: Option<GridLayout>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize, TS)]
#[ts(optional_fields = nullable)]
pub struct ListItem {
    /// Tells the item apart, so that the selection stays on it when rows move.
    pub key: String,
    pub title: String,
    pub subtitle: Option<String>,
    /// More about it, shown when the pointer rests on the row, except where one of
    /// the next three has something else to say.
    pub hint: Option<String>,
    pub title_hint: Option<String>,
    pub subtitle_hint: Option<String>,
    pub picture_hint: Option<String>,
    pub picture: Option<Picture>,
    pub accessories: Vec<Accessory>,
    /// More words that find it.
    pub keywords: Vec<String>,
    /// The full path of a file on this computer to preview. See
    /// `capability::is_local_path`. The preview carries the name of the file and
    /// has no other.
    pub preview: Option<String>,
}

/// Something small at the end of a row.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize, TS)]
#[ts(optional_fields = nullable)]
pub struct Accessory {
    pub text: Option<String>,
    /// Shown as a short age, such as "3 d".
    pub date: Option<Timestamp>,
    pub picture: Option<Picture>,
    pub tint: Option<Tint>,
    /// Drawn with a background.
    pub is_tag: bool,
    pub hint: Option<String>,
}

/// What a list or a grid shows when it has nothing.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(optional_fields = nullable)]
pub struct Empty {
    /// Without a title and a text the window uses its own words, such as
    /// "Nothing found" after a search.
    pub title: Option<String>,
    pub text: Option<String>,
    pub picture: Option<Picture>,
}
