use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::{Picture, SearchField};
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

/// More actions behind one entry. A menu can hold menus, up to `DEEPEST_MENU`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(optional_fields = nullable)]
pub struct PanelMenu {
    pub title: String,
    pub picture: Option<Picture>,
    pub keys: Option<KeyCombo>,
    /// What typing does in this menu. Without one its entries are filtered by
    /// their titles, best match first, like those of the panel around it.
    pub search: Option<SearchField>,
    pub loading: bool,
    /// Selected when the panel or menu around it opens, but not opened itself.
    /// If none is, the first entry is selected.
    pub selected: bool,
    /// Runs when it opens, so that its actions can be loaded then.
    pub on_open: Option<HandlerId>,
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
    /// Asks for a date before it runs. Then `on_run` gets that date and not the
    /// fields of a form.
    pub picks_date: Option<PickDate>,
    /// Selected when its panel or menu opens. Otherwise the first one is.
    pub selected: bool,
    pub on_run: HandlerId,
}

/// `on_run` gets the date as a `date-field` writes it, and an empty text if the
/// person picks none. After Esc the action does not run.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize, TS)]
#[ts(optional_fields = nullable)]
pub struct PickDate {
    pub with_time: bool,
    /// Both limits mean what they mean in a `DateField`.
    pub earliest: Option<String>,
    pub latest: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "kebab-case")]
pub enum PanelStyle {
    Plain,
    /// It removes something.
    Danger,
}
