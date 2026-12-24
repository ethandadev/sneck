//! The one error that crosses between parts and reaches the person.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::action::Change;
use crate::approval::ApprovalError;
use crate::capability::AppInfo;
use crate::names::{Destination, FieldName};
use crate::random::RandomError;
use crate::storage::StoreError;
use crate::system::Permission;

/// What went wrong. The interface picks its words and buttons by `code`, and
/// the text of this error is the plain sentence to show when it has none.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS, thiserror::Error)]
#[serde(tag = "code", rename_all = "kebab-case")]
#[ts(optional_fields = nullable)]
pub enum Problem {
    /// A target is no longer what was shown or approved. Nothing was done.
    #[error("This changed, approve again")]
    Changed { changes: Vec<Change> },
    /// What was typed cannot be used.
    #[error("{message}")]
    InvalidInput {
        field: Option<FieldName>,
        message: String,
    },
    /// Everything is already as asked, for example an empty Trash. This is no
    /// failure and is shown as a plain sentence.
    #[error("{message}")]
    NothingToDo { message: String },
    /// This system or computer cannot do it.
    #[error("{message}")]
    Unsupported { message: String },
    #[error("This needs a permission")]
    PermissionMissing {
        permission: Permission,
        /// The app it is missing for, if the system gives it app by app.
        app: Option<AppInfo>,
    },
    /// The system, a policy or another app refused.
    #[error("{message}")]
    Blocked { message: String },
    #[error("{message}")]
    Failed {
        message: String,
        /// The change may still have happened, so it must not be repeated
        /// without looking.
        may_have_happened: bool,
    },
    #[error("This was stopped")]
    Cancelled,
    #[error("This took too long")]
    TimedOut { may_have_happened: bool },
    #[error("{message}")]
    Network {
        host: Destination,
        message: String,
        /// The request had already left the computer.
        sent: bool,
    },
    /// The person has not allowed exactly this.
    #[error("{reason}")]
    NotApproved { reason: ApprovalError },
    #[error("{reason}")]
    Storage { reason: StoreError },
    /// A message broke the rules of `message`.
    #[error("{message}")]
    BadMessage { message: String },
    #[error("This message is over the limit of {limit} bytes")]
    TooLarge { limit: u32 },
    #[error("Two parts of Sneck have different versions. Restart it")]
    WrongVersion { ours: u32, theirs: u32 },
}

impl Problem {
    pub fn input(field: &str, message: impl Into<String>) -> Self {
        Self::InvalidInput {
            field: FieldName::new(field).ok(),
            message: message.into(),
        }
    }

    /// Something failed before it changed anything.
    pub fn failed(message: impl Into<String>) -> Self {
        Self::Failed {
            message: message.into(),
            may_have_happened: false,
        }
    }
}

impl From<StoreError> for Problem {
    fn from(reason: StoreError) -> Self {
        Self::Storage { reason }
    }
}

impl From<ApprovalError> for Problem {
    fn from(reason: ApprovalError) -> Self {
        Self::NotApproved { reason }
    }
}

impl From<RandomError> for Problem {
    fn from(error: RandomError) -> Self {
        Self::failed(error.to_string())
    }
}
