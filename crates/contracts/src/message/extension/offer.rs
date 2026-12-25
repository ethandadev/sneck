use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::window::Happened;
use crate::message::{Message, Method, Party, Request};
use crate::names::AppId;

pub const METHODS: &[Method] = &[
    Method::request::<OfferQuickLink>(),
    Method::request::<OfferSnippet>(),
];

const EXTENSION: &[Party] = &[Party::Extension];

/// Opens the launcher's own form for a new quick link with this in it. The form
/// says which extension filled it in, and only the person can save it. The reply
/// comes when the form is open and does not say what became of it.
///
/// A tool and a command that runs in the background get `Unsupported`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(optional_fields = nullable)]
pub struct OfferQuickLink {
    pub title: Option<String>,
    /// With `{text}` where the typed text goes, as in a saved quick link. One
    /// that `LinkKind::of_template` refuses is refused, and a path is no link.
    pub link: String,
    /// The app that opens it.
    pub with: Option<AppId>,
}

/// The same for a new snippet.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(optional_fields = nullable)]
pub struct OfferSnippet {
    pub title: Option<String>,
    pub text: String,
    /// A word that finds it.
    pub keyword: Option<String>,
}

impl Message for OfferQuickLink {
    const METHOD: &'static str = "offer.quick-link";
    const SENDERS: &'static [Party] = EXTENSION;
}

impl Request for OfferQuickLink {
    type Reply = Happened;
}

impl Message for OfferSnippet {
    const METHOD: &'static str = "offer.snippet";
    const SENDERS: &'static [Party] = EXTENSION;
}

impl Request for OfferSnippet {
    type Reply = Happened;
}
