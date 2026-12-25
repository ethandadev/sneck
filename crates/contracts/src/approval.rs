//! Permission for one exact call, given by a person, used once.
//!
//! The approval window gets an `ApprovalCard` and answers with its id and a
//! choice. The hash, the `PendingApproval` and the approval itself never leave
//! the launcher, so the window cannot change what it approves.

use std::time::Duration;

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::action::{Caller, CheckedCall, Needs, Reach, ResolvedCall, UncheckedCall};
use crate::canonical;
use crate::clock::Moment;
use crate::names::{ApprovalId, CallHash, Destination};
use crate::value::Timestamp;

/// Counted from the moment the card was made, because that is how old its facts
/// are.
pub const LIFETIME: Duration = Duration::from_secs(5 * 60);
/// The card ignores every key and click for this long after it appears, and so
/// does the launcher.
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

/// One press of a key or button, or one tap or click. Both moments come from the
/// launcher's own clock, when the window reports them.
///
/// It cannot be copied, and whoever looks at it takes it, so one press or one
/// hold answers one thing.
#[derive(Debug)]
pub struct Press {
    began: Moment,
    /// Nothing while it is down, and then the first moment it was up.
    ended: Option<Moment>,
}

impl Press {
    /// It went down just now.
    pub fn new(now: Moment) -> Self {
        Self {
            began: now,
            ended: None,
        }
    }

    /// The same press when the key came up again, or when the window said that
    /// its bar was full. Only the first of these counts, so a tap cannot become
    /// a hold later.
    #[must_use]
    pub fn released(self, now: Moment) -> Self {
        Self {
            ended: self.ended.or(Some(now)),
            ..self
        }
    }

    /// Whether it began later than `wait` after the thing it answers appeared.
    /// What was already down then was meant for something else.
    pub(crate) fn answers(&self, shown: Moment, wait: Duration) -> bool {
        self.began
            .elapsed
            .checked_sub(shown.elapsed)
            .is_some_and(|passed| passed > wait)
    }

    pub(crate) fn is_full_hold(&self) -> bool {
        self.ended
            .and_then(|ended| ended.elapsed.checked_sub(self.began.elapsed))
            .is_some_and(|held| held >= HOLD)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS, thiserror::Error)]
#[serde(rename_all = "kebab-case")]
pub enum ApprovalError {
    #[error("Nobody approved this")]
    Missing,
    #[error("Hold it until the bar is full")]
    HeldTooShort,
    /// The press began before the thing it answers could be read.
    #[error("That was too early. Look at it and press again")]
    TooEarly,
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
    pub call: ResolvedCall,
    pub question: ApprovalQuestion,
}

/// What the card says around the call. Code writes every word of it except
/// `asked`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(optional_fields = nullable)]
pub struct ApprovalQuestion {
    /// The person's own words that started this.
    pub asked: String,
    /// The model that wants to run it, such as "Claude".
    pub model: String,
    /// What went before in this chain, in its order, beginning with the question
    /// itself. A step that changed nothing and sent nothing is not here, whether
    /// it failed or the person declined it.
    pub earlier: Vec<EarlierStep>,
    /// Counts from 1.
    pub step: u32,
    pub title: String,
    /// Where the result would go if it is sent on. Nothing only if the model runs
    /// on this computer, which `Destination::is_this_computer` says for its
    /// address. A model on another computer at home is named with its port, and
    /// the card says of it too that the result leaves this computer. If a program
    /// here passes the text on, as Ollama does for its cloud models, the host
    /// behind it is named.
    pub result_goes_to: Option<Destination>,
    /// In this order. The card opens with none of them selected.
    pub choices: Vec<ApprovalChoice>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(optional_fields = nullable)]
pub struct EarlierStep {
    pub title: String,
    /// Only one that worked is called done.
    pub ended: StepEnd,
    /// When something of it left the computer, also if the step failed after
    /// that. Nothing if nothing left.
    pub left_at: Option<Timestamp>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "kebab-case")]
pub enum StepEnd {
    Worked,
    /// It changed nothing on this computer, but something of it had left.
    Failed,
    /// It gave no answer, or it stopped in the middle. All of it, a part of it or
    /// nothing may have happened. An error with `may_have_happened` is this.
    Unclear,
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
    /// The step of a chat that it belongs to.
    step: Caller,
    asked: Moment,
    shown: Option<Moment>,
    answered: bool,
}

impl PendingApproval {
    /// `now` is the moment at which the call was resolved. A call that was
    /// checked for a person is no step of a model and gets no card.
    pub fn new(
        id: ApprovalId,
        question: ApprovalQuestion,
        call: &CheckedCall,
        now: Moment,
    ) -> Result<Self, ApprovalError> {
        if *call.caller() == Caller::Person {
            return Err(ApprovalError::OtherStep);
        }
        let hash = CallHash::of(call);
        let lifetime = i64::try_from(LIFETIME.as_millis()).unwrap_or(i64::MAX);
        Ok(Self {
            card: ApprovalCard {
                id,
                number: hash.request_number(),
                reach: call.reach(),
                expires_at: Timestamp(now.now.0.saturating_add(lifetime)),
                call: ResolvedCall::clone(call),
                question,
            },
            hash,
            step: call.caller().clone(),
            asked: now,
            shown: None,
            answered: false,
        })
    }

    pub fn card(&self) -> &ApprovalCard {
        &self.card
    }

    /// The window has the card on the screen now. Until then every answer is
    /// `TooEarly`. If the window shows it again, the wait begins again.
    pub fn shown(&mut self, now: Moment) {
        self.shown = Some(now);
    }

    /// The person's answer. Only a choice that is on the card counts, and only
    /// one. A press that came too early and a hold that was too short leave the
    /// card as it was, so that the person can press again.
    pub fn answer(
        &mut self,
        choice: ApprovalChoice,
        press: Press,
    ) -> Result<Answered, ApprovalError> {
        let question = &self.card.question;
        if self.answered || !question.choices.contains(&choice) {
            return Err(ApprovalError::Missing);
        }
        if !self
            .shown
            .is_some_and(|shown| press.answers(shown, CARD_DEAF))
        {
            return Err(ApprovalError::TooEarly);
        }
        let result = match choice {
            ApprovalChoice::RunAndShow => ResultUse::ShowOnly,
            ApprovalChoice::RunAndSend => ResultUse::Send(question.result_goes_to.clone()),
            ApprovalChoice::Skip => {
                self.answered = true;
                return Ok(Answered::Skipped);
            }
            ApprovalChoice::Stop => {
                self.answered = true;
                return Ok(Answered::Stopped);
            }
        };
        if self.card.call.needs() == Needs::Hold && !press.is_full_hold() {
            return Err(ApprovalError::HeldTooShort);
        }
        self.answered = true;
        Ok(Answered::Run(Approval {
            hash: self.hash.clone(),
            step: self.step.clone(),
            asked: self.asked,
            result,
        }))
    }
}

/// What the person decided.
#[derive(Debug)]
pub enum Answered {
    Run(Approval),
    /// See `ApprovalChoice::Skip`.
    Skipped,
    /// See `ApprovalChoice::Stop`.
    Stopped,
}

/// A yes to one call. It cannot be copied, saved or sent, and using it takes it
/// away.
#[derive(Debug)]
pub struct Approval {
    hash: CallHash,
    step: Caller,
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
    /// To the model at this place and nowhere else, or to the model on this
    /// computer.
    Send(Option<Destination>),
}

impl Approval {
    /// Uses the approval up, whatever the answer is.
    pub fn redeem(self, call: CheckedCall, now: Moment) -> Result<Granted, ApprovalError> {
        if self.asked.is_over(LIFETIME, now) {
            Err(ApprovalError::Expired)
        } else if self.step != *call.caller() {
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
