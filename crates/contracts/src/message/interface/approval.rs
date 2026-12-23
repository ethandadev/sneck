use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::approval::{ApprovalCard, ApprovalChoice};
use crate::message::{Message, Method, Party, Request};
use crate::names::ApprovalId;

pub const METHODS: &[Method] = &[
    Method::notice::<ShowApproval>(),
    Method::notice::<ApprovalShown>(),
    Method::notice::<CloseApproval>(),
    Method::notice::<ApprovalHold>(),
    Method::request::<AnswerApproval>(),
];

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ShowApproval {
    pub card: ApprovalCard,
}

/// The whole card is on the screen now, for the first time or again after it was
/// covered. The launcher refuses every answer that began before this or within
/// `CARD_DEAF` after it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ApprovalShown {
    pub id: ApprovalId,
}

/// The card is no longer valid: it expired, or the chain was stopped.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct CloseApproval {
    pub id: ApprovalId,
}

/// The key or button that destroys was pressed or let go. The launcher measures
/// the time itself. A key that was already down when the card appeared, and
/// whatever it repeats, is no press and is not reported.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ApprovalHold {
    pub id: ApprovalId,
    pub held: bool,
}

/// Works once for each card, and is sent when a key or button goes down. For a
/// step that destroys something, a yes counts only after a complete hold, and
/// each hold counts once. After one that was too short, and after a press that
/// was too early, the card goes on waiting and the reply is the problem
/// `NotApproved`.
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

impl Message for ApprovalShown {
    const METHOD: &'static str = "approval.shown";
    const SENDERS: &'static [Party] = &[Party::ApprovalWindow];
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
