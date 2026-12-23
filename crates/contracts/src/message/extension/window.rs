use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::message::{Message, Method, Party, Request};

pub const METHODS: &[Method] = &[
    Method::request::<CloseWindow>(),
    Method::request::<LeaveCommand>(),
    Method::request::<SayBriefly>(),
    Method::request::<ClearOwnSearch>(),
    Method::request::<OpenPreferences>(),
];

const EXTENSION: &[Party] = &[Party::Extension];

/// The answer to something that only had to happen.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct Happened {}

/// Hides the launcher and puts the app before it in front again.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct CloseWindow {
    pub clears_search: bool,
    pub next_open: NextOpen,
}

/// What the person finds when the launcher opens again.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "kebab-case")]
pub enum NextOpen {
    /// Whatever the launcher usually does.
    Usual,
    MainSearch,
    SameView,
}

/// Goes back to the main search and closes the view. The command runs on until
/// it is done.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct LeaveCommand {
    pub clears_search: bool,
}

/// Hides the launcher and shows a few words in the strip.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct SayBriefly {
    pub text: String,
    pub clears_search: bool,
    pub next_open: NextOpen,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ClearOwnSearch {
    /// Moves the list back to its top as well.
    pub to_top: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct OpenPreferences {
    /// Of this command only, not of the whole extension.
    pub of_command: bool,
}

impl Message for CloseWindow {
    const METHOD: &'static str = "window.close";
    const SENDERS: &'static [Party] = EXTENSION;
}

impl Request for CloseWindow {
    type Reply = Happened;
}

impl Message for LeaveCommand {
    const METHOD: &'static str = "window.leave";
    const SENDERS: &'static [Party] = EXTENSION;
}

impl Request for LeaveCommand {
    type Reply = Happened;
}

impl Message for SayBriefly {
    const METHOD: &'static str = "window.say";
    const SENDERS: &'static [Party] = EXTENSION;
}

impl Request for SayBriefly {
    type Reply = Happened;
}

impl Message for ClearOwnSearch {
    const METHOD: &'static str = "window.clear-search";
    const SENDERS: &'static [Party] = EXTENSION;
}

impl Request for ClearOwnSearch {
    type Reply = Happened;
}

impl Message for OpenPreferences {
    const METHOD: &'static str = "window.open-preferences";
    const SENDERS: &'static [Party] = EXTENSION;
}

impl Request for OpenPreferences {
    type Reply = Happened;
}
