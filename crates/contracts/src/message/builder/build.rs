use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::message::{Message, Method, Party, Request};
use crate::names::{CommandName, ExtensionId, FileHash};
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
    /// The builder compiles no Swift and no Rust. For code that imports a part
    /// that is not here it adds a warning, and calling that part fails.
    pub prebuilt: Vec<PrebuiltPart>,
}

/// A part in Swift or Rust that was built beforehand for this system.
///
/// The file is a program. Its first argument is the name of a function. A part in
/// Swift gets each value behind it as one argument with JSON. A part in Rust
/// reads all values as one JSON list from its standard input. Both write the
/// result as JSON to standard output, or an error to standard error and end
/// with 1.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct PrebuiltPart {
    /// The folder of its code inside `source`, with `/` between names and none at
    /// either end. An import such as `swift:../swift/Reminders` leads there,
    /// starting from the file with the import.
    pub folder: String,
    /// The built file, as a full path. The builder copies it to the output, and
    /// builds nothing if it does not have this hash.
    pub file: String,
    pub hash: FileHash,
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
    /// It has a question of its own for the person. Sneck does not show that one,
    /// because the approval card asks before every tool.
    pub asks: bool,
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
