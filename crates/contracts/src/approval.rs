//! Permission for one exact call, given by a person, used once.
//!
//! The approval window gets an `ApprovalCard` and answers with its id and a
//! choice. The hash, the `PendingApproval` and the approval itself never leave
//! the launcher, so the window cannot change what it approves.

use std::time::Duration;

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::action::{Needs, Reach, ResolvedCall, UncheckedCall};
use crate::canonical;
use crate::clock::Moment;
use crate::names::{ApprovalId, CallHash, ConversationId, HostName, ToolCallId};
use crate::value::Timestamp;

/// Counted from the moment the card was made, because that is how old its facts
/// are.
pub const LIFETIME: Duration = Duration::from_secs(5 * 60);
/// The card ignores every key and click for this long after it appears.
pub const CARD_DEAF: Duration = Duration::from_millis(700);
/// How long to hold before something is destroyed.
pub const HOLD: Duration = Duration::from_millis(1200);

impl CallHash {
    pub fn of(call: &ResolvedCall) -> Self {
        Self::from_hash(&canonical::hash("sneck resolved call 2", call))
    }

    /// The short number on the card and in the log, such as `4F2A`.
    pub fn request_number(&self) -> String {
        self.as_str()[..4].to_uppercase()
    }
}

/// When a key or button went down and when it came up. Both moments come from
/// the launcher's own clock, when the window reports them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Hold {
    pub pressed: Moment,
    pub released: Moment,
}

impl Hold {
    pub fn is_complete(self) -> bool {
        self.released
            .elapsed
            .checked_sub(self.pressed.elapsed)
            .is_some_and(|held| held >= HOLD)
    }
}

/// The step of a chat that an approval belongs to.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Step {
    pub conversation: ConversationId,
    pub tool_call: ToolCallId,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS, thiserror::Error)]
#[serde(rename_all = "kebab-case")]
pub enum ApprovalError {
    #[error("Nobody approved this")]
    Missing,
    #[error("Hold it until the bar is full")]
    HeldTooShort,
    #[error("This approval is too old. Approve it again")]
    Expired,
    #[error("This is not what was approved")]
    OtherCall,
    #[error("This approval belongs to another step")]
    OtherStep,
}

/// Everything the approval window shows.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ApprovalCard {
    pub id: ApprovalId,
    /// The start of the hash. The log shows the same number.
    pub number: String,
    pub reach: Reach,
    pub expires_at: Timestamp,
    pub question: ApprovalQuestion,
}

/// Code writes every word of it except `asked`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(optional_fields = nullable)]
pub struct ApprovalQuestion {
    /// The person's own words that started this.
    pub asked: String,
    /// The model that wants to run it, such as "Claude".
    pub model: String,
    pub earlier: Vec<EarlierStep>,
    /// Counts from 1.
    pub step: u32,
    pub title: String,
    pub call: ResolvedCall,
    /// Where the result would go if it is sent on. Nothing for a local model.
    pub result_goes_to: Option<HostName>,
    /// In this order. The card opens with none of them selected.
    pub choices: Vec<ApprovalChoice>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(optional_fields = nullable)]
pub struct EarlierStep {
    pub title: String,
    /// When something of it left the computer.
    pub left_at: Option<Timestamp>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "kebab-case")]
pub enum ApprovalChoice {
    /// The model gets nothing until the person sends the result on.
    RunAndShow,
    RunAndSend,
    /// The model is told that this step was declined.
    Skip,
    /// Ends the whole chain.
    Stop,
}

/// A card that waits for its answer. The launcher keeps it and gives the window
/// a copy of the card.
#[derive(Debug)]
pub struct PendingApproval {
    card: ApprovalCard,
    hash: CallHash,
    step: Step,
    asked: Moment,
    answered: bool,
}

impl PendingApproval {
    /// `now` is the moment at which the call was resolved.
    pub fn new(id: ApprovalId, question: ApprovalQuestion, step: Step, now: Moment) -> Self {
        let hash = CallHash::of(&question.call);
        let lifetime = i64::try_from(LIFETIME.as_millis()).unwrap_or(i64::MAX);
        Self {
            card: ApprovalCard {
                id,
                number: hash.request_number(),
                reach: question.call.reach(),
                expires_at: Timestamp(now.now.0.saturating_add(lifetime)),
                question,
            },
            hash,
            step,
            asked: now,
            answered: false,
        }
    }

    pub fn card(&self) -> &ApprovalCard {
        &self.card
    }

    /// The person's answer. Only a choice that is on the card and runs the call
    /// gives an approval, and only once. A hold that was too short leaves the
    /// card as it was, so that the person can hold again.
    pub fn answer(
        &mut self,
        choice: ApprovalChoice,
        hold: Option<Hold>,
    ) -> Result<Approval, ApprovalError> {
        let question = &self.card.question;
        let result = match choice {
            _ if self.answered || !question.choices.contains(&choice) => {
                return Err(ApprovalError::Missing);
            }
            ApprovalChoice::RunAndShow => ResultUse::ShowOnly,
            ApprovalChoice::RunAndSend => ResultUse::Send(question.result_goes_to.clone()),
            ApprovalChoice::Skip | ApprovalChoice::Stop => {
                self.answered = true;
                return Err(ApprovalError::Missing);
            }
        };
        if question.call.needs() == Needs::Hold && !hold.is_some_and(Hold::is_complete) {
            return Err(ApprovalError::HeldTooShort);
        }
        self.answered = true;
        Ok(Approval {
            hash: self.hash.clone(),
            step: self.step.clone(),
            asked: self.asked,
            result,
        })
    }
}

/// A yes to one call. It cannot be copied, saved or sent, and using it takes it
/// away.
#[derive(Debug)]
pub struct Approval {
    hash: CallHash,
    step: Step,
    asked: Moment,
    result: ResultUse,
}

/// What an approval allows: this call, and this use of its result.
#[derive(Debug)]
pub struct Granted {
    pub call: UncheckedCall,
    pub result: ResultUse,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ResultUse {
    /// The person sees it. The model gets nothing yet.
    ShowOnly,
    /// To the model at this host and nowhere else, or to the model on this
    /// computer.
    Send(Option<HostName>),
}

impl Approval {
    /// Uses the approval up, whatever the answer is.
    pub fn redeem(
        self,
        call: ResolvedCall,
        step: &Step,
        now: Moment,
    ) -> Result<Granted, ApprovalError> {
        if self.asked.is_over(LIFETIME, now) {
            Err(ApprovalError::Expired)
        } else if self.step != *step {
            Err(ApprovalError::OtherStep)
        } else if self.hash != CallHash::of(&call) {
            Err(ApprovalError::OtherCall)
        } else {
            Ok(Granted {
                call: UncheckedCall::approved(call),
                result: self.result,
            })
        }
    }
}
