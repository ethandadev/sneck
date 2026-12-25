use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::message::{Message, Method, Party};
use crate::view::{NodeId, Toast, ViewEvent, ViewUpdate};

pub const METHODS: &[Method] = &[
    Method::notice::<ExtensionViewChanged>(),
    Method::notice::<ExtensionToastChanged>(),
    Method::notice::<ExtensionToastClosed>(),
    Method::notice::<ExtensionViewUsed>(),
    Method::notice::<GoBack>(),
];

/// The launcher checks an update before it passes it on to the window. Alerts
/// travel the same way, so that everything appears in order.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(optional_fields = nullable)]
pub struct ExtensionViewChanged {
    pub update: ViewUpdate,
    /// Whether the extension accepted the form that the person submitted last. It
    /// stands in one update for each such event, once the handler is done, and is
    /// left out of all others.
    ///
    /// Only after `true` the launcher forgets the draft of the form and keeps the
    /// values of the fields with `remembers` for next time. After `false`, or if
    /// the process ends without a word, nothing was submitted.
    pub submitted: Option<bool>,
}

/// Shows, replaces or takes away the toast of this command, also after its view
/// has closed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(optional_fields = nullable)]
pub struct ExtensionToastChanged {
    /// Goes up with each new toast. It stays the same while a toast gets other
    /// words or is taken away.
    pub number: u32,
    pub toast: Option<Toast>,
}

/// The person closed the toast, so its buttons are gone too.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ExtensionToastClosed {
    pub number: u32,
}

/// Every event gets one `view.changed` as its answer, also without changes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ExtensionViewUsed {
    pub event: ViewEvent,
}

/// Esc while another page is under this one. The extension takes the top one
/// away, unless another page is on top by now.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct GoBack {
    /// The root of the page that the person wanted to leave.
    pub page: NodeId,
}

impl Message for ExtensionViewChanged {
    const METHOD: &'static str = "view.changed";
    const SENDERS: &'static [Party] = &[Party::Extension];
}

impl Message for ExtensionToastChanged {
    const METHOD: &'static str = "view.toast";
    const SENDERS: &'static [Party] = &[Party::Extension];
}

impl Message for ExtensionToastClosed {
    const METHOD: &'static str = "view.toast-closed";
    const SENDERS: &'static [Party] = &[Party::Launcher];
}

impl Message for ExtensionViewUsed {
    const METHOD: &'static str = "view.used";
    const SENDERS: &'static [Party] = &[Party::Launcher];
}

impl Message for GoBack {
    const METHOD: &'static str = "view.back";
    const SENDERS: &'static [Party] = &[Party::Launcher];
}
