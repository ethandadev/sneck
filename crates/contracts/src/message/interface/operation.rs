use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::action::{Invocation, OperationRef, Reach, ResolvedCall};
use crate::message::{Message, Method, Party, Request};
use crate::names::{Destination, FieldName, HandlerId, ItemKey, PreparedId, UndoId, ViewId};
use crate::value::{Generation, Timestamp};

pub const METHODS: &[Method] = &[
    Method::request::<StartItem>(),
    Method::request::<StartOperation>(),
    Method::notice::<PreparedShown>(),
    Method::notice::<HoldChanged>(),
    Method::request::<ConfirmPrepared>(),
    Method::notice::<DropPrepared>(),
    Method::request::<Undo>(),
    Method::notice::<Sent>(),
];

/// Runs the row that was highlighted when Enter was pressed. If the call now
/// reaches farther than that row said, nothing runs. The reply is then the
/// problem `Changed`, and new results follow.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct StartItem {
    pub key: ItemKey,
    /// The results the row was in.
    pub generation: Generation,
    pub revision: u32,
}

/// Runs an operation with values from a form.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct StartOperation {
    pub call: Invocation,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "kind", rename_all = "kebab-case")]
#[ts(optional_fields = nullable)]
pub enum Started {
    /// It ran. The message says how it went.
    Done {
        message: Option<String>,
        undo: Option<UndoOffer>,
    },
    /// It has a view: a form, a result or an extension command. What is in it
    /// comes with `view.changed`. After `view.used` this is the view that the
    /// event came from, and its content was replaced.
    Opened {
        view: ViewId,
        message: Option<String>,
        undo: Option<UndoOffer>,
    },
    /// Nothing was done yet, and the launcher is still there. The person has to
    /// confirm.
    NeedsConfirm { prepared: Box<Prepared> },
}

/// A resolved call that waits. The interface shows it and can only name it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(optional_fields = nullable)]
pub struct Prepared {
    pub id: PreparedId,
    /// The title of the operation, or else of the action, on this system. For a
    /// tool it is the title of the tool.
    pub title: String,
    pub reach: Reach,
    pub call: ResolvedCall,
    /// How long to hold. Without it a second press is enough, and `call.confirm`
    /// has the question. Show the bar as full a little later than this, because
    /// the launcher measures by its own clock.
    pub hold_ms: Option<u32>,
}

/// The call and what it asks for are on the screen now. The launcher refuses a
/// press or a hold that began before this.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct PreparedShown {
    pub id: PreparedId,
}

/// The key or button was pressed or let go. The launcher measures the time
/// between this and `operation.confirm` itself. The Enter that prepared the call
/// is still down when the call appears. It and whatever it repeats is no press
/// and is not reported.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct HoldChanged {
    pub id: PreparedId,
    pub held: bool,
}

/// Runs a prepared call after the second press or the complete hold. Works once,
/// and each press and each hold counts once. After a press that was too early,
/// and after a hold that was too short, the call goes on waiting and the reply
/// is the problem `NotApproved`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ConfirmPrepared {
    pub id: PreparedId,
}

/// The person left without confirming.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct DropPrepared {
    pub id: PreparedId,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct UndoOffer {
    pub id: UndoId,
    /// What it takes back, such as "Renamed 12 files".
    pub what: String,
    pub until: Timestamp,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct Undo {
    pub id: UndoId,
}

/// Something really left the computer, just now.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(optional_fields = nullable)]
pub struct Sent {
    pub operation: OperationRef,
    pub to: Destination,
    pub inputs: Vec<FieldName>,
    /// Where on the screen it was started, so that the bar there can cross the
    /// line. Nothing for a step of a model.
    pub started_by: Option<StartedBy>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum StartedBy {
    Item {
        key: ItemKey,
        generation: Generation,
    },
    View {
        view: ViewId,
        handler: HandlerId,
    },
}

const MAIN: &[Party] = &[Party::MainWindow];

impl Message for StartItem {
    const METHOD: &'static str = "operation.start-item";
    const SENDERS: &'static [Party] = MAIN;
}

impl Request for StartItem {
    type Reply = Started;
}

impl Message for StartOperation {
    const METHOD: &'static str = "operation.start";
    const SENDERS: &'static [Party] = MAIN;
}

impl Request for StartOperation {
    type Reply = Started;
}

impl Message for PreparedShown {
    const METHOD: &'static str = "operation.shown";
    const SENDERS: &'static [Party] = MAIN;
}

impl Message for HoldChanged {
    const METHOD: &'static str = "operation.hold";
    const SENDERS: &'static [Party] = MAIN;
}

impl Message for ConfirmPrepared {
    const METHOD: &'static str = "operation.confirm";
    const SENDERS: &'static [Party] = MAIN;
}

impl Request for ConfirmPrepared {
    type Reply = Started;
}

impl Message for DropPrepared {
    const METHOD: &'static str = "operation.drop";
    const SENDERS: &'static [Party] = MAIN;
}

impl Message for Undo {
    const METHOD: &'static str = "operation.undo";
    const SENDERS: &'static [Party] = &[Party::MainWindow, Party::StripWindow];
}

impl Request for Undo {
    type Reply = Started;
}

impl Message for Sent {
    const METHOD: &'static str = "operation.sent";
    const SENDERS: &'static [Party] = &[Party::Launcher];
}
