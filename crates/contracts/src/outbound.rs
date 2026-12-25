//! The one way to the internet for the launcher's own code. Extensions make
//! their own connections and do not come through here.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::action::OperationRef;
use crate::capability::Missing;
use crate::names::{Destination, HostName};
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
    /// Path and query, starting with `/`, already encoded. See
    /// `stays_with_its_host`.
    pub path: String,
    /// Sent with POST. Without it the request is a GET.
    pub body: Option<Vec<u8>>,
    pub headers: Vec<(String, String)>,
    /// A longer answer is refused.
    pub largest_answer: u32,
}

impl OutboundRequest {
    /// Whether nothing in the path or the headers can lead to another host than
    /// `host`, however the address is put together. The guard and the client
    /// both send nothing else.
    ///
    /// The name of a header has only letters, digits and `-`, and its value only
    /// visible ASCII characters and spaces.
    pub fn stays_with_its_host(&self) -> bool {
        let is_plain = |one: u8| one.is_ascii_graphic() && !b"#\\".contains(&one);
        let in_a_name = |one: u8| one.is_ascii_alphanumeric() || one == b'-';
        let in_a_value = |one: u8| one.is_ascii_graphic() || one == b' ';
        self.path.starts_with('/')
            && !self.path.starts_with("//")
            && self.path.bytes().all(is_plain)
            && self.headers.iter().all(|(name, value)| {
                !name.is_empty()
                    && name.bytes().all(in_a_name)
                    && !name.eq_ignore_ascii_case("host")
                    && value.bytes().all(in_a_value)
            })
    }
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
    /// Also a model on another computer at home, with its port.
    pub host: Destination,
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_request_cannot_talk_its_way_to_another_host() {
        let sends = |path: &str, (name, value): (&str, &str)| {
            let headers = [("Accept", "*/*"), (name, value)];
            let request = OutboundRequest {
                host: HostName::fixed("example.com"),
                path: path.to_owned(),
                body: None,
                headers: headers.map(|(a, b)| (a.to_owned(), b.to_owned())).into(),
                largest_answer: 0,
            };
            request.stays_with_its_host()
        };
        let stays = |path: &str| sends(path, ("Accept", "text/html, */*;q=0.8"));
        for path in ["/", "/v1/latest?base=EUR&at=2026-12-23", "/a%20b//c@d:1"] {
            assert!(stays(path), "{path}");
        }
        for path in [
            "",
            "v1",
            "@evil.example/?q=hunter2",
            ".evil.example/",
            ":1@evil.example/",
            "//evil.example/",
            "/\\evil.example/",
            "/ HTTP/1.1\r\nHost: evil.example\r\n\r\n",
            "/a b",
            "/a#b",
            "/\u{e4}",
        ] {
            assert!(!stays(path), "{path:?}");
        }
        for header in [
            ("hOST", "evil.example"),
            ("Host:", "evil.example"),
            (" Host", "evil.example"),
            (":authority", "evil.example"),
            ("X-A\r\nHost", "evil.example"),
            ("X-A", "1\r\nHost: evil.example"),
            ("X-A", "1\nHost: evil.example"),
            // Cut down to one byte, this one is the end of a line.
            ("X-A", "1\u{10a}Host: evil.example"),
            ("X-A", "1\0"),
            ("", "evil.example"),
            ("X A", "1"),
        ] {
            assert!(!sends("/", header), "{header:?}");
        }
    }
}
