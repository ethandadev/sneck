//! The one way to the internet for the launcher's own code. Extensions make
//! their own connections and do not come through here.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::action::OperationRef;
use crate::capability::Missing;
use crate::names::HostName;
use crate::problem::Problem;
use crate::task::BoxFuture;
use crate::value::Timestamp;

/// The `Context` of an operation passes on only what goes to a host in the
/// `sends` of its resolved call, and nothing in `prepare` or while the person is
/// still typing. The launcher sends it with HTTPS on port 443 and follows no
/// redirect to another host. A link of the person's own is opened in the browser
/// and never through here.
pub trait Outbound: Send + Sync {
    fn send(&self, request: OutboundRequest) -> BoxFuture<'_, Result<OutboundResponse, Problem>>;
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OutboundRequest {
    pub host: HostName,
    /// Path and query, starting with `/`, already encoded.
    pub path: String,
    /// Sent with POST. Without it the request is a GET.
    pub body: Option<Vec<u8>>,
    pub headers: Vec<(String, String)>,
    /// A longer answer is refused.
    pub largest_answer: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OutboundResponse {
    pub status: u16,
    pub body: Vec<u8>,
}

/// One line of the network log. It has no content, only what left and where to.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(optional_fields = nullable)]
pub struct NetworkLogEntry {
    pub at: Timestamp,
    pub host: HostName,
    /// Nothing for the launcher's own requests, such as an update check.
    pub operation: Option<OperationRef>,
    pub sent_bytes: u32,
    pub received_bytes: u32,
    /// The answer's status, or nothing if there was none.
    pub status: Option<u16>,
}

impl Outbound for Missing {
    fn send(&self, _request: OutboundRequest) -> BoxFuture<'_, Result<OutboundResponse, Problem>> {
        Box::pin(std::future::ready(Err(Problem::Unsupported {
            message: "Nothing can be sent from here".to_owned(),
        })))
    }
}
