use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::{Accessory, Picture, SearchField};
use crate::names::HandlerId;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(optional_fields = nullable)]
pub struct Grid {
    pub title: Option<String>,
    pub search: Option<SearchField>,
    pub layout: GridLayout,
    /// The key of the selected item, if the owner decides that. See `ViewUpdate`.
    pub selected: Option<String>,
    /// Gets the key of each item that is selected.
    pub on_select: Option<HandlerId>,
    /// There are more items. Runs when the person gets near the end. How many
    /// come at a time is not known here, so the window shows one row for them.
    pub on_more: Option<HandlerId>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct GridLayout {
    /// 1 to 8.
    pub columns: u8,
    /// Width and height of a cell, such as 16 and 9.
    pub shape: (u16, u16),
    pub fit: Fit,
    pub inset: Inset,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "kebab-case")]
pub enum Fit {
    /// All of the picture is visible.
    Contain,
    /// The picture covers the cell and may be cut.
    Fill,
}

/// The space around a picture in its cell.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "kebab-case")]
pub enum Inset {
    None,
    Small,
    Medium,
    Large,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(optional_fields = nullable)]
pub struct GridItem {
    /// Tells the item apart, so that the selection stays on it when cells move.
    pub key: String,
    pub picture: Picture,
    /// What the picture shows, as the hint of the picture and for a screen reader.
    /// Only what the owner wrote about it. An item without a title and without
    /// these words is read by its place in the grid, and nobody fills the title in
    /// here, because it would be read twice.
    pub picture_words: Option<String>,
    pub title: Option<String>,
    pub subtitle: Option<String>,
    pub accessory: Option<Box<Accessory>>,
    /// More words that find it.
    pub keywords: Vec<String>,
    /// The full path of a file on this computer to preview. See
    /// `capability::is_local_path`.
    pub preview: Option<String>,
}
