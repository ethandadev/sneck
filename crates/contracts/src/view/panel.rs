use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::Picture;
use crate::capability::KeyCombo;
use crate::names::HandlerId;

/// What can be done with an item or a page. Enter runs the first action.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize, TS)]
#[ts(optional_fields = nullable)]
pub struct ActionPanel {
    pub title: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize, TS)]
#[ts(optional_fields = nullable)]
pub struct PanelSection {
    pub title: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(optional_fields = nullable)]
pub struct PanelMenu {
    pub title: String,
    pub picture: Option<Picture>,
    pub keys: Option<KeyCombo>,
    pub filters: bool,
    pub loading: bool,
    /// Runs when it opens, so that its actions can be loaded then.
    pub on_open: Option<HandlerId>,
    /// Gets the text typed to filter it.
    pub on_search: Option<HandlerId>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(optional_fields = nullable)]
pub struct PanelAction {
    pub title: String,
    pub picture: Option<Picture>,
    pub keys: Option<KeyCombo>,
    pub style: PanelStyle,
    /// Gets the values of all fields if the view is a form.
    pub submits: bool,
    /// Selected when its panel or menu opens. Otherwise the first one is.
    pub selected: bool,
    pub on_run: HandlerId,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "kebab-case")]
pub enum PanelStyle {
    Plain,
    /// It removes something.
    Danger,
}
