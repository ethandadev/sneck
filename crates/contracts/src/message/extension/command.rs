use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::capability::Theme;
use crate::message::{Message, Method, Party, Request};
use crate::names::{CommandName, ExtensionId, ManifestName, ViewId};
use crate::value::Json;
use crate::view::KeptField;

pub const METHODS: &[Method] = &[
    Method::request::<RunCommand>(),
    Method::request::<RunTool>(),
    Method::notice::<StopCommand>(),
    Method::notice::<CommandFailed>(),
    Method::request::<LaunchCommand>(),
    Method::notice::<DescribeCommand>(),
];

/// Runs the one command of this process. The reply comes when it ends: at once
/// for a command without a view, and otherwise when its view closes. The process
/// stays as long as a toast or a short message with buttons is there.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(optional_fields = nullable)]
pub struct RunCommand {
    pub start: ExtensionStart,
    pub command: CommandName,
    pub mode: CommandMode,
    pub view: ViewId,
    pub arguments: BTreeMap<String, String>,
    pub reason: LaunchReason,
    /// What the command that launched this one passed on.
    pub context: Option<Json>,
    /// Typed in the main search before this command was picked.
    pub fallback_text: Option<String>,
    /// What an earlier form had when it was closed without submitting.
    pub draft: Option<BTreeMap<String, KeptField>>,
}

/// Runs an AI tool of an extension. Its approval was given for exactly this
/// input.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct RunTool {
    pub start: ExtensionStart,
    pub tool: CommandName,
    pub input: Json,
}

/// What a tool gave back. It reaches the model as text it must not trust.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ToolResult {
    pub value: Json,
}

/// What every extension gets before its code is loaded, because some of its
/// calls cannot wait for an answer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ExtensionStart {
    pub extension: ExtensionId,
    /// What its manifest says, which some calls ask for.
    pub name: ExtensionName,
    /// The built file to load, as a full path.
    pub bundle: String,
    /// The folder of the files that came with it.
    pub assets: String,
    /// The folder it may write to. Not encrypted.
    pub support: String,
    /// Of the extension and of this command, with secrets in plain text.
    /// An app is an object with its name, path and id.
    pub preferences: BTreeMap<String, Json>,
    pub theme: Theme,
    /// The person asked their system for larger text.
    pub large_text: bool,
}

/// How extensions name each other.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ExtensionName {
    pub owner: ManifestName,
    pub name: ManifestName,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "kebab-case")]
pub enum CommandMode {
    View,
    NoView,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "kebab-case")]
pub enum LaunchReason {
    Person,
    /// On a schedule. Nothing may appear.
    Background,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct Ended {}

/// Asks the process to end. It is killed if it does not do so soon.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct StopCommand {}

/// The extension threw something that nothing caught.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(optional_fields = nullable)]
pub struct CommandFailed {
    pub message: String,
    pub stack: Option<String>,
}

/// Runs another command, in a process of its own.
///
/// Sneck has no commands for the menu bar. One of those runs nothing and is
/// answered with `Unsupported`, whatever the `reason` is and without asking the
/// person. A command that is not there or that the person switched off is
/// answered with `Failed`. An extension gets both as an error.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(optional_fields = nullable)]
pub struct LaunchCommand {
    /// Another extension asks the person first.
    pub extension: Option<ExtensionName>,
    pub command: CommandName,
    pub reason: LaunchReason,
    pub arguments: BTreeMap<String, String>,
    pub context: Option<Json>,
    pub fallback_text: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct Launched {}

/// Changes the subtitle of this command in the main search.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(optional_fields = nullable)]
pub struct DescribeCommand {
    /// Nothing brings back the usual one.
    pub subtitle: Option<String>,
}

impl Message for RunCommand {
    const METHOD: &'static str = "command.run";
    const SENDERS: &'static [Party] = &[Party::Launcher];
}

impl Request for RunCommand {
    type Reply = Ended;
}

impl Message for RunTool {
    const METHOD: &'static str = "command.run-tool";
    const SENDERS: &'static [Party] = &[Party::Launcher];
}

impl Request for RunTool {
    type Reply = ToolResult;
}

impl Message for StopCommand {
    const METHOD: &'static str = "command.stop";
    const SENDERS: &'static [Party] = &[Party::Launcher];
}

impl Message for CommandFailed {
    const METHOD: &'static str = "command.failed";
    const SENDERS: &'static [Party] = &[Party::Extension];
}

impl Message for LaunchCommand {
    const METHOD: &'static str = "command.launch";
    const SENDERS: &'static [Party] = &[Party::Extension];
}

impl Request for LaunchCommand {
    type Reply = Launched;
}

impl Message for DescribeCommand {
    const METHOD: &'static str = "command.describe";
    const SENDERS: &'static [Party] = &[Party::Extension];
}
