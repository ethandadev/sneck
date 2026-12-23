use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::message::{Message, Method, Party};
use crate::view::{Toast, ViewEvent, ViewUpdate};

pub const METHODS: &[Method] = &[
    Method::notice::<ExtensionViewChanged>(),
    Method::notice::<ExtensionToastChanged>(),
    Method::notice::<ExtensionViewUsed>(),
    Method::notice::<GoBack>(),
];

/// The launcher checks an update before it passes it on to the window. Alerts
/// travel the same way, so that everything appears in order.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
pub struct ExtensionViewChanged {
    pub update: ViewUpdate,
}

/// Shows, replaces or takes away the toast of this command, also after its view
/// has closed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(optional_fields = nullable)]
pub struct ExtensionToastChanged {
    pub toast: Option<Toast>,
}

/// Every event gets one `view.changed` as its answer, also without changes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ExtensionViewUsed {
    pub event: ViewEvent,
}

/// Esc while another page is under this one. The extension takes the top one
/// away.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct GoBack {}

impl Message for ExtensionViewChanged {
    const METHOD: &'static str = "view.changed";
    const SENDERS: &'static [Party] = &[Party::Extension];
}

impl Message for ExtensionToastChanged {
    const METHOD: &'static str = "view.toast";
    const SENDERS: &'static [Party] = &[Party::Extension];
}

impl Message for ExtensionViewUsed {
    const METHOD: &'static str = "view.used";
    const SENDERS: &'static [Party] = &[Party::Launcher];
}

impl Message for GoBack {
    const METHOD: &'static str = "view.back";
    const SENDERS: &'static [Party] = &[Party::Launcher];
}
