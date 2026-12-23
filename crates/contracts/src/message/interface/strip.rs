use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::operation::UndoOffer;
use crate::message::{Message, Method, Party};

pub const METHODS: &[Method] = &[Method::notice::<ShowStrip>()];

/// Says how something went after the launcher was hidden. The strip replaces the
/// one before, goes away after 8 seconds and never takes the keyboard.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(optional_fields = nullable)]
pub struct ShowStrip {
    pub message: String,
    pub undo: Option<UndoOffer>,
}

impl Message for ShowStrip {
    const METHOD: &'static str = "strip.show";
    const SENDERS: &'static [Party] = &[Party::Launcher];
}
