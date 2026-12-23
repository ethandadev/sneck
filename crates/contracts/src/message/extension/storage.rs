use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::window::Happened;
use crate::message::{Message, Method, Party, Request};
use crate::value::Json;

pub const METHODS: &[Method] = &[
    Method::request::<ReadStorage>(),
    Method::request::<ChangeStorage>(),
    Method::request::<ClearStorage>(),
];

const EXTENSION: &[Party] = &[Party::Extension];

/// Reads what this extension saved. All of its commands share it, and no other
/// extension can see it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(optional_fields = nullable)]
pub struct ReadStorage {
    /// Only this key. Nothing reads all of them.
    pub key: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct StoredValues {
    pub values: BTreeMap<String, Json>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(optional_fields = nullable)]
pub struct ChangeStorage {
    pub key: String,
    /// A text, a number or true or false. Nothing removes the key.
    pub value: Option<Json>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ClearStorage {}

impl Message for ReadStorage {
    const METHOD: &'static str = "storage.read";
    const SENDERS: &'static [Party] = EXTENSION;
}

impl Request for ReadStorage {
    type Reply = StoredValues;
}

impl Message for ChangeStorage {
    const METHOD: &'static str = "storage.change";
    const SENDERS: &'static [Party] = EXTENSION;
}

impl Request for ChangeStorage {
    type Reply = Happened;
}

impl Message for ClearStorage {
    const METHOD: &'static str = "storage.clear";
    const SENDERS: &'static [Party] = EXTENSION;
}

impl Request for ClearStorage {
    type Reply = Happened;
}
