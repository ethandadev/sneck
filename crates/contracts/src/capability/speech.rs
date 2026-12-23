use super::{Later, unsupported_later};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Voice {
    pub id: String,
    pub name: String,
    /// A language tag such as `pt-PT`.
    pub language: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpeechRequest {
    pub text: String,
    /// The usual voice of the system if none is named.
    pub voice: Option<String>,
}

pub trait Speech: Send + Sync {
    /// Only voices that work without the internet.
    fn voices(&self) -> Later<'_, Vec<Voice>> {
        unsupported_later()
    }

    /// Ends when everything was spoken or `stop` was called.
    fn speak(&self, _request: SpeechRequest) -> Later<'_, ()> {
        unsupported_later()
    }

    fn set_paused(&self, _paused: bool) -> Later<'_, ()> {
        unsupported_later()
    }

    fn stop(&self) -> Later<'_, ()> {
        unsupported_later()
    }
}
