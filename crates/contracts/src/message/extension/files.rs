use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::window::Happened;
use crate::message::{Message, Method, Party, Request};

pub const METHODS: &[Method] = &[
    Method::request::<SelectedFiles>(),
    Method::request::<RevealFile>(),
    Method::request::<TrashFiles>(),
];

const EXTENSION: &[Party] = &[Party::Extension];

/// The files selected in Finder or File Explorer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct SelectedFiles {}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct FileList {
    /// Full paths.
    pub paths: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct RevealFile {
    pub path: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct TrashFiles {
    pub paths: Vec<String>,
}

impl Message for SelectedFiles {
    const METHOD: &'static str = "files.selected";
    const SENDERS: &'static [Party] = EXTENSION;
}

impl Request for SelectedFiles {
    type Reply = FileList;
}

impl Message for RevealFile {
    const METHOD: &'static str = "files.reveal";
    const SENDERS: &'static [Party] = EXTENSION;
}

impl Request for RevealFile {
    type Reply = Happened;
}

impl Message for TrashFiles {
    const METHOD: &'static str = "files.trash";
    const SENDERS: &'static [Party] = EXTENSION;
}

impl Request for TrashFiles {
    type Reply = Happened;
}
