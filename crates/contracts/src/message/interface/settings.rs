use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::message::{Message, Method, Party, Request};
use crate::value::Json;

pub const METHODS: &[Method] = &[
    Method::request::<ReadSettings>(),
    Method::request::<ChangeSetting>(),
];

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ReadSettings {}

/// Every setting by its key, with the default where the file has none.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct AllSettings {
    /// Read it as `Partial<Settings>`.
    pub values: BTreeMap<String, Json>,
    /// What is wrong in a file, by the key it is about.
    pub problems: BTreeMap<String, String>,
}

/// Changes one setting and answers with all of them.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(optional_fields = nullable)]
pub struct ChangeSetting {
    pub key: String,
    /// Nothing goes back to the default.
    pub value: Option<Json>,
}

impl Message for ReadSettings {
    const METHOD: &'static str = "settings.read";
    const SENDERS: &'static [Party] = &[Party::MainWindow, Party::SettingsWindow];
}

impl Request for ReadSettings {
    type Reply = AllSettings;
}

impl Message for ChangeSetting {
    const METHOD: &'static str = "settings.change";
    const SENDERS: &'static [Party] = &[Party::SettingsWindow];
}

impl Request for ChangeSetting {
    type Reply = AllSettings;
}
