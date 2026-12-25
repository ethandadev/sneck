use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::action::Output;
use crate::approval::{ApprovalCard, ApprovalChoice};
use crate::message::{Message, Method, Party, Request};
use crate::names::{ApprovalId, ConversationId, Destination, ToolCallId};

pub const METHODS: &[Method] = &[
    Method::notice::<ShowApproval>(),
    Method::notice::<ApprovalShown>(),
    Method::notice::<CloseApproval>(),
    Method::notice::<ApprovalHold>(),
    Method::request::<AnswerApproval>(),
    Method::notice::<ShowResult>(),
    Method::notice::<ResultShown>(),
    Method::notice::<CloseResult>(),
    Method::request::<AnswerResult>(),
];

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ShowApproval {
    /// Takes the place of whatever is in the window, a card or a result. The
    /// launcher shows what was there again once this one is over.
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

/// A step ran after `RunAndShow`, and its model waits until the person says
/// whether it may have what came out. Like a card this takes the place of
/// whatever is in the window. The launcher sends it again after a card has
/// covered it.
///
/// A step of a chat is named by both ids, and each chat has at most one result
/// that waits.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(optional_fields = nullable)]
pub struct ShowResult {
    pub chat: ConversationId,
    pub tool_call: ToolCallId,
    /// The same words as on the card of this step.
    pub title: String,
    pub model: String,
    /// Where it goes if the person sends it. See `ApprovalQuestion::result_goes_to`.
    pub goes_to: Option<Destination>,
    /// How it went, such as "Deleted 3 items". Only the person reads this.
    pub message: Option<String>,
    /// What came out and stays here in any case, such as a new password. Only
    /// the person sees it.
    pub stays_here: Option<Output>,
    /// Exactly what the model gets if the person sends it, and all of it.
    pub model_gets: ModelGets,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum ModelGets {
    Output {
        output: Output,
    },
    /// Only that it worked.
    Worked,
    /// Only that it did not work, in these words.
    Failed {
        message: String,
    },
}

/// The result and the way to send it are on the screen now, for the first time
/// or again after a card or anything else covered them. The launcher refuses to
/// send what was answered before this or within `CARD_DEAF` after it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ResultShown {
    pub chat: ConversationId,
    pub tool_call: ToolCallId,
}

/// The result no longer waits, because the chat was stopped or closed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct CloseResult {
    pub chat: ConversationId,
    pub tool_call: ToolCallId,
}

/// Works once for each result, and is sent when a key or button goes down. After
/// a press that was too early the result goes on waiting, and the reply is the
/// problem `NotApproved`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct AnswerResult {
    pub chat: ConversationId,
    pub tool_call: ToolCallId,
    /// `false` keeps it. The model then hears that the person kept the result and
    /// nothing else about it.
    pub send: bool,
}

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

impl Message for ShowResult {
    const METHOD: &'static str = "approval.show-result";
    const SENDERS: &'static [Party] = &[Party::Launcher];
}

impl Message for ResultShown {
    const METHOD: &'static str = "approval.result-shown";
    const SENDERS: &'static [Party] = &[Party::ApprovalWindow];
}

impl Message for CloseResult {
    const METHOD: &'static str = "approval.close-result";
    const SENDERS: &'static [Party] = &[Party::Launcher];
}

impl Message for AnswerResult {
    const METHOD: &'static str = "approval.answer-result";
    const SENDERS: &'static [Party] = &[Party::ApprovalWindow];
}

impl Request for AnswerResult {
    type Reply = ApprovalTaken;
}
