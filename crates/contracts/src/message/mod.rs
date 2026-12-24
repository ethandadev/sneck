//! What the launcher says to its windows, to an extension process and to the
//! extension builder, and what they say back.
//!
//! All three speak JSON-RPC 2.0. A request gets exactly one reply, a notice
//! gets none. Each message is a struct with its method name on it, in the file
//! of its area: `search.query` is in `interface/search.rs`.
//!
//! - **Start.** The first request on every channel is `hello`. If the versions
//!   differ, the reply is `WrongVersion` and the channel closes.
//! - **Cancel.** The notice `cancel` names a request. The request still gets its
//!   reply, which is `Cancelled` or, if it was too late, the result.
//! - **Late answers.** Whatever answers something the person did carries the
//!   `Generation` of that. Drop search results if a newer one has been seen. An
//!   update of a view is never dropped. `ViewUpdate` says what counts in it.
//! - **Size.** A message over the limit of its channel is refused unread.
//! - **Unknown.** A receiver ignores fields it does not know. A method it does
//!   not know is an error.

pub mod builder;
pub mod common;
pub mod extension;
pub mod interface;

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use ts_rs::{Config, TS};

use crate::problem::Problem;
use crate::typescript::Definitions;
use crate::value::Json;

/// Raise it when a message changes so that an older build would misread it.
/// Adding a message or an optional field does not.
pub const PROTOCOL: u32 = 1;

/// The most a sender may leave unanswered on one channel.
pub const MOST_OPEN_REQUESTS: usize = 256;

/// Who can send a message. The launcher checks the window it came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "kebab-case")]
pub enum Party {
    Launcher,
    MainWindow,
    SettingsWindow,
    /// The only one that can approve.
    ApprovalWindow,
    OverlayWindow,
    /// The small strip that says how it went after the launcher was hidden.
    StripWindow,
    Extension,
    Builder,
}

/// One kind of message.
pub trait Message: Serialize + DeserializeOwned + TS + 'static {
    /// `area.verb`. The area is the name of the file.
    const METHOD: &'static str;
    /// Everyone else who sends it is refused.
    const SENDERS: &'static [Party];
}

/// A message that gets a reply.
pub trait Request: Message {
    type Reply: Serialize + DeserializeOwned + TS + 'static;
}

/// A message without its type, for lists and for TypeScript.
pub struct Method {
    pub name: &'static str,
    pub senders: &'static [Party],
    pub is_request: bool,
    pub(crate) define: fn(&mut Definitions),
    pub(crate) params: fn(&Config) -> String,
    pub(crate) reply: fn(&Config) -> String,
}

impl Method {
    const fn request<M: Request>() -> Self {
        Self {
            name: M::METHOD,
            senders: M::SENDERS,
            is_request: true,
            define: |definitions| {
                definitions.add::<M>();
                definitions.add::<M::Reply>();
            },
            params: M::name,
            reply: M::Reply::name,
        }
    }

    const fn notice<M: Message>() -> Self {
        Self {
            name: M::METHOD,
            senders: M::SENDERS,
            is_request: false,
            define: Definitions::add::<M>,
            params: M::name,
            reply: |_| "never".to_owned(),
        }
    }
}

/// The three channels.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Channel {
    Interface,
    Extension,
    Builder,
}

impl Channel {
    pub const ALL: [Self; 3] = [Self::Interface, Self::Extension, Self::Builder];

    /// The largest message in bytes. Files travel as paths, and so does a picture
    /// over `LARGEST_PICTURE`.
    pub const fn limit(self) -> u32 {
        match self {
            Self::Interface | Self::Extension => 16 * 1024 * 1024,
            Self::Builder => 4 * 1024 * 1024,
        }
    }

    pub fn methods(self) -> impl Iterator<Item = &'static Method> {
        let areas = match self {
            Self::Interface => interface::AREAS,
            Self::Extension => extension::AREAS,
            Self::Builder => builder::AREAS,
        };
        common::METHODS
            .iter()
            .chain(areas.iter().copied().flatten())
    }

    pub fn method(self, name: &str) -> Option<&'static Method> {
        self.methods().find(|method| method.name == name)
    }
}

/// Counts up for each sender on each channel.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, TS)]
pub struct RequestId(pub u64);

/// One JSON-RPC message.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(untagged, deny_unknown_fields)]
pub enum Frame {
    Request {
        jsonrpc: JsonRpc,
        id: RequestId,
        method: String,
        params: Json,
    },
    Notice {
        jsonrpc: JsonRpc,
        method: String,
        params: Json,
    },
    Success {
        jsonrpc: JsonRpc,
        id: RequestId,
        result: Json,
    },
    Failure {
        jsonrpc: JsonRpc,
        /// Nothing if the request could not be read far enough to know.
        id: Option<RequestId>,
        error: RpcError,
    },
}

/// The text `2.0`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, TS)]
pub enum JsonRpc {
    #[default]
    #[serde(rename = "2.0")]
    V2,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct RpcError {
    pub code: i32,
    pub message: String,
    pub data: Problem,
}

impl From<Problem> for RpcError {
    fn from(problem: Problem) -> Self {
        // The first two are fixed by JSON-RPC. The others are ours, from the
        // range it leaves free.
        let code = match problem {
            Problem::BadMessage { .. } => -32600,
            Problem::InvalidInput { .. } => -32602,
            Problem::Cancelled => -32001,
            Problem::TooLarge { .. } => -32002,
            Problem::WrongVersion { .. } => -32003,
            _ => -32000,
        };
        Self {
            code,
            message: problem.to_string(),
            data: problem,
        }
    }
}

impl Frame {
    pub fn request<M: Request>(id: RequestId, message: &M) -> Self {
        Self::Request {
            jsonrpc: JsonRpc::V2,
            id,
            method: M::METHOD.to_owned(),
            params: to_json(message),
        }
    }

    pub fn notice<M: Message>(message: &M) -> Self {
        Self::Notice {
            jsonrpc: JsonRpc::V2,
            method: M::METHOD.to_owned(),
            params: to_json(message),
        }
    }

    pub fn reply<M: Request>(id: RequestId, result: Result<&M::Reply, Problem>) -> Self {
        match result {
            Ok(result) => Self::Success {
                jsonrpc: JsonRpc::V2,
                id,
                result: to_json(result),
            },
            Err(problem) => Self::Failure {
                jsonrpc: JsonRpc::V2,
                id: Some(id),
                error: problem.into(),
            },
        }
    }

    /// Writes the message, or refuses it if it is over the limit.
    pub fn to_bytes(&self, channel: Channel) -> Result<Vec<u8>, Problem> {
        let bytes = serde_json::to_vec(self).map_err(bad)?;
        check_size(bytes.len(), channel)?;
        Ok(bytes)
    }

    pub fn from_bytes(bytes: &[u8], channel: Channel) -> Result<Self, Problem> {
        check_size(bytes.len(), channel)?;
        serde_json::from_slice(bytes).map_err(bad)
    }
}

/// Reads the content of a message whose method is already known to be `M`.
pub fn read<M: Message>(sender: Party, params: Json) -> Result<M, Problem> {
    if !M::SENDERS.contains(&sender) {
        return Err(Problem::BadMessage {
            message: format!("{sender:?} may not send {}", M::METHOD),
        });
    }
    serde_json::from_value(params.0).map_err(bad)
}

/// Between the launcher and a child process, each message follows its length in
/// bytes, as four bytes with the highest first. The windows get whole messages
/// from Tauri and need no length.
pub fn length_prefix(length: usize, channel: Channel) -> Result<[u8; 4], Problem> {
    check_size(length, channel).map(u32::to_be_bytes)
}

/// Reads the length before anything is set aside for the message.
pub fn read_length_prefix(prefix: [u8; 4], channel: Channel) -> Result<usize, Problem> {
    let length = u32::from_be_bytes(prefix) as usize;
    check_size(length, channel)?;
    Ok(length)
}

fn check_size(length: usize, channel: Channel) -> Result<u32, Problem> {
    let limit = channel.limit();
    match u32::try_from(length) {
        Ok(length) if length <= limit => Ok(length),
        _ => Err(Problem::TooLarge { limit }),
    }
}

fn bad(error: serde_json::Error) -> Problem {
    Problem::BadMessage {
        message: error.to_string(),
    }
}

/// Our own types always turn into JSON: no map in them has keys that are
/// neither text nor numbers.
fn to_json(value: &impl Serialize) -> Json {
    Json(serde_json::to_value(value).expect("every map key is text or a number"))
}
