use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::message::{Message, Method, Party, Request};
use crate::names::{CommandName, ExtensionId};
use crate::system::System;
use crate::value::Json;

pub const METHODS: &[Method] = &[
    Method::request::<BuildExtension>(),
    Method::notice::<BuildProgress>(),
];

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct BuildExtension {
    pub extension: ExtensionId,
    /// The pinned commit the files come from, as 40 hexadecimal digits.
    pub commit: String,
    /// The folder with the sources and their packages. Read only.
    pub source: String,
    /// An empty folder for the result.
    pub output: String,
    pub system: System,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct BuildReport {
    /// The built file of each command, as a path inside the output folder.
    pub commands: BTreeMap<CommandName, String>,
    pub tools: BTreeMap<CommandName, BuiltTool>,
    /// Every Raycast address in the code. The person sees them before enabling
    /// the extension.
    pub raycast_addresses: Vec<String>,
    /// What will not work, such as a call that Sneck does not have.
    pub warnings: Vec<String>,
}

/// An AI tool with what the bundled code no longer says about itself.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(optional_fields = nullable)]
pub struct BuiltTool {
    pub file: String,
    pub description: Option<String>,
    /// A JSON Schema of its input, read from the types in the source.
    pub input: Json,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct BuildProgress {
    /// What it is doing, such as "Bundling search".
    pub text: String,
    pub done: u32,
    pub total: u32,
}

impl Message for BuildExtension {
    const METHOD: &'static str = "build.extension";
    const SENDERS: &'static [Party] = &[Party::Launcher];
}

impl Request for BuildExtension {
    type Reply = BuildReport;
}

impl Message for BuildProgress {
    const METHOD: &'static str = "build.progress";
    const SENDERS: &'static [Party] = &[Party::Builder];
}
