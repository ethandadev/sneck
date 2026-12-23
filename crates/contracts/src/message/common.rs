//! Messages that every channel has.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::{Message, Method, Party, Request, RequestId};

pub const METHODS: &[Method] = &[Method::request::<Hello>(), Method::notice::<Cancel>()];

const ANYONE: &[Party] = &[
    Party::Launcher,
    Party::MainWindow,
    Party::SettingsWindow,
    Party::ApprovalWindow,
    Party::OverlayWindow,
    Party::StripWindow,
    Party::Extension,
    Party::Builder,
];

/// Sent by the window or the child process before anything else.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct Hello {
    pub protocol: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct Welcome {
    pub protocol: u32,
}

impl Message for Hello {
    const METHOD: &'static str = "hello";
    const SENDERS: &'static [Party] = ANYONE;
}

impl Request for Hello {
    type Reply = Welcome;
}

/// Asks to stop a request from the same sender.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct Cancel {
    pub id: RequestId,
}

impl Message for Cancel {
    const METHOD: &'static str = "cancel";
    const SENDERS: &'static [Party] = ANYONE;
}
