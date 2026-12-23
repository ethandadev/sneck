use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::window::Happened;
use crate::message::{Message, Method, Party, Request};

pub const METHODS: &[Method] = &[
    Method::request::<ReadClipboard>(),
    Method::request::<CopyToClipboard>(),
    Method::request::<PasteText>(),
    Method::request::<ClearClipboard>(),
    Method::request::<ReadSelection>(),
];

const EXTENSION: &[Party] = &[Party::Extension];

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ReadClipboard {
    /// 0 is what is on it now. Higher numbers go back in the clipboard history,
    /// up to 5.
    pub steps_back: u8,
}

/// Nothing in it if there is no such item or if it was hidden.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize, TS)]
#[ts(optional_fields = nullable)]
pub struct ClipboardItem {
    pub text: Option<String>,
    pub html: Option<String>,
    /// The full path of a copied file.
    pub file: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct CopyToClipboard {
    pub item: ClipboardItem,
    /// Clipboard histories skip it.
    pub secret: bool,
}

/// Hides the launcher and pastes into the app before it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct PasteText {
    pub item: ClipboardItem,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ClearClipboard {}

/// The selected text of the app in front.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ReadSelection {}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct SelectedText {
    pub text: String,
}

impl Message for ReadClipboard {
    const METHOD: &'static str = "clipboard.read";
    const SENDERS: &'static [Party] = EXTENSION;
}

impl Request for ReadClipboard {
    type Reply = ClipboardItem;
}

impl Message for CopyToClipboard {
    const METHOD: &'static str = "clipboard.copy";
    const SENDERS: &'static [Party] = EXTENSION;
}

impl Request for CopyToClipboard {
    type Reply = Happened;
}

impl Message for PasteText {
    const METHOD: &'static str = "clipboard.paste";
    const SENDERS: &'static [Party] = EXTENSION;
}

impl Request for PasteText {
    type Reply = Happened;
}

impl Message for ClearClipboard {
    const METHOD: &'static str = "clipboard.clear";
    const SENDERS: &'static [Party] = EXTENSION;
}

impl Request for ClearClipboard {
    type Reply = Happened;
}

impl Message for ReadSelection {
    const METHOD: &'static str = "clipboard.read-selection";
    const SENDERS: &'static [Party] = EXTENSION;
}

impl Request for ReadSelection {
    type Reply = SelectedText;
}
