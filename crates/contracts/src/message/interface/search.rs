use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::action::Reach;
use crate::message::{Message, Method, Party, Request};
use crate::names::{ItemKey, ViewId};
use crate::problem::Problem;
use crate::value::{Generation, TextRange};
use crate::view::Picture;

pub const METHODS: &[Method] = &[
    Method::request::<SearchQuery>(),
    Method::notice::<SearchResults>(),
    Method::notice::<ClearSearch>(),
];

/// Asks what matches the text. Each one cancels the one before.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(optional_fields = nullable)]
pub struct SearchQuery {
    pub generation: Generation,
    pub text: String,
    /// Shows what else can be done with this item instead of searching.
    pub inside: Option<ItemKey>,
}

/// The reply has what is known at once. The notice of the same shape replaces it
/// whenever a slower source has something new. The two can arrive in the wrong
/// order, so drop results of an older generation, and of the same generation
/// all that have no higher revision.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct SearchResults {
    pub generation: Generation,
    /// 1 for the reply, and one more for each notice after it.
    pub revision: u32,
    /// Best first. The selection stays with its item when rows move.
    pub rows: Vec<Row>,
    /// Sources that are not done, such as "files". Shown as the last row.
    pub waiting_for: Vec<String>,
    /// Sources that could not answer. The other rows are complete without them.
    pub failed: Vec<FailedSource>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct FailedSource {
    /// Such as "files".
    pub name: String,
    pub problem: Problem,
}

/// Empties a search field, because an extension asked for it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(optional_fields = nullable)]
pub struct ClearSearch {
    /// The main search if it names none.
    pub view: Option<ViewId>,
    /// Selects the first row again as well.
    pub to_top: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(optional_fields = nullable)]
pub struct Row {
    pub key: ItemKey,
    pub title: String,
    /// The letters that matched.
    pub matches: Vec<TextRange>,
    pub subtitle: Option<String>,
    pub picture: Option<Picture>,
    /// How far Enter reaches, which is the length of the bar. A quick link has
    /// that of `LinkKind::of` with the typed text already in it.
    pub reach: Reach,
    /// What Enter does, as a sentence. If the reach is `unseen`, it says that
    /// Sneck cannot see where this leads.
    pub does: String,
    /// The word on the bar, such as "Show" or "Open". For an action it is `enter`
    /// of its entry.
    pub enter: String,
    /// The parts of the typed text that Enter sends away.
    pub leaves: Vec<TextRange>,
    /// Tab has more to offer.
    pub has_more: bool,
}

impl Message for SearchQuery {
    const METHOD: &'static str = "search.query";
    const SENDERS: &'static [Party] = &[Party::MainWindow];
}

impl Request for SearchQuery {
    type Reply = SearchResults;
}

impl Message for SearchResults {
    const METHOD: &'static str = "search.results";
    const SENDERS: &'static [Party] = &[Party::Launcher];
}

impl Message for ClearSearch {
    const METHOD: &'static str = "search.clear";
    const SENDERS: &'static [Party] = &[Party::Launcher];
}
