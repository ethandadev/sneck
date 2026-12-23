use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::approval::{ApprovalCard, ApprovalChoice};
use crate::message::{Message, Method, Party, Request};
use crate::names::ApprovalId;

pub const METHODS: &[Method] = &[
    Method::notice::<ShowApproval>(),
    Method::notice::<CloseApproval>(),
    Method::notice::<ApprovalHold>(),
    Method::request::<AnswerApproval>(),
];

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ShowApproval {
    pub card: ApprovalCard,
}

/// The card is no longer valid: it expired, or the chain was stopped.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct CloseApproval {
    pub id: ApprovalId,
}

/// The key or button that destroys was pressed or let go. The launcher measures
/// the time itself.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ApprovalHold {
    pub id: ApprovalId,
    pub held: bool,
}

/// Works once for each card. For a step that destroys something, a yes counts
/// only after a complete hold. After one that was too short the card goes on
/// waiting, and the reply is the problem `NotApproved`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct AnswerApproval {
    pub id: ApprovalId,
    pub choice: ApprovalChoice,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ApprovalTaken {}

impl Message for ShowApproval {
    const METHOD: &'static str = "approval.show";
    const SENDERS: &'static [Party] = &[Party::Launcher];
}

impl Message for CloseApproval {
    const METHOD: &'static str = "approval.close";
    const SENDERS: &'static [Party] = &[Party::Launcher];
}

impl Message for ApprovalHold {
    const METHOD: &'static str = "approval.hold";
    const SENDERS: &'static [Party] = &[Party::ApprovalWindow];
}

impl Message for AnswerApproval {
    const METHOD: &'static str = "approval.answer";
    const SENDERS: &'static [Party] = &[Party::ApprovalWindow];
}

impl Request for AnswerApproval {
    type Reply = ApprovalTaken;
}
