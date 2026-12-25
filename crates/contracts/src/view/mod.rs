//! What a view looks like. Built-in actions and extensions make the same tree,
//! and one renderer draws it.
//!
//! The tree is a flat list of nodes that name their children, so a change to
//! one row sends one row.

mod detail;
mod event;
mod feedback;
mod form;
mod grid;
mod list;
mod panel;
mod picture;

pub use detail::{
    Detail, Drawing, ExactText, Mark, MarkdownPicture, Metadata, MetadataLink, MetadataTags,
    MetadataText, Notice, Tag, Tone,
};
pub use event::{EventValue, Kept, KeptField, ViewEvent};
pub(crate) use feedback::few_buttons;
pub use feedback::{Alert, LoadState, MOST_BUTTONS, StripButton, Toast, ToastButton, ToastKind};
pub use form::{
    Checkbox, DateField, Dropdown, DropdownItem, Field, FilePicker, Form, FormLink, FormText,
    TagPicker, TextField,
};
pub use grid::{Fit, Grid, GridItem, GridLayout, Inset};
pub use list::{Accessory, Empty, Filter, List, ListItem, SearchField, Section};
pub use panel::{ActionPanel, PanelAction, PanelMenu, PanelSection, PanelStyle, PickDate};
pub use picture::{
    Hue, LARGEST_PICTURE, PICTURE_SCHEME, Picture, PictureShape, PictureSource, PictureType, Tint,
};

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::capability::is_local_path;
use crate::names::{ActionId, CommandName, ExtensionId, ViewId};
use crate::value::Generation;

/// Who draws a view.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum ViewOwner {
    Action {
        action: ActionId,
    },
    /// Drawn with a dashed line, because Sneck cannot see what it sends.
    Extension {
        extension: ExtensionId,
        command: CommandName,
    },
}

/// Names one node in one view. An extension keeps the id for as long as the
/// node is there. A built-in action gets ids by position, so the interface tells
/// rows apart by their `key` and not by this.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Serialize, Deserialize, TS,
)]
pub struct NodeId(pub u32);

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
pub struct Node {
    pub id: NodeId,
    #[serde(flatten)]
    pub part: Part,
    pub children: Vec<NodeId>,
}

/// One kind of node with its properties. What a child is for follows from its
/// kind: an `action-panel` under a `list-item` holds the actions of that item, a
/// `detail` under it is its detail pane, and an `empty` under a `list` shows
/// when nothing matches.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum Part {
    ActionPanel(ActionPanel),
    Checkbox(Checkbox),
    DateField(DateField),
    Detail(Detail),
    Divider {},
    Drawing(Drawing),
    Dropdown(Dropdown),
    DropdownItem(DropdownItem),
    Empty(Empty),
    ExactText(ExactText),
    FilePicker(FilePicker),
    Form(Form),
    FormText(FormText),
    Grid(Grid),
    GridItem(GridItem),
    List(List),
    ListItem(ListItem),
    Metadata(Metadata),
    MetadataLink(MetadataLink),
    MetadataTags(MetadataTags),
    MetadataText(MetadataText),
    Notice(Notice),
    PanelAction(PanelAction),
    PanelMenu(PanelMenu),
    PanelSection(PanelSection),
    Section(Section),
    Tag(Tag),
    TagPicker(TagPicker),
    TextField(TextField),
}

impl Part {
    fn pictures(&self) -> Vec<&Picture> {
        match self {
            Self::Detail(part) => part.pictures.iter().map(|one| &one.picture).collect(),
            Self::DropdownItem(part) => part.picture.iter().collect(),
            Self::Empty(part) => part.picture.iter().collect(),
            Self::GridItem(part) => {
                let accessory = part.accessory.iter().flat_map(|one| &one.picture);
                std::iter::once(&part.picture).chain(accessory).collect()
            }
            Self::ListItem(part) => {
                let accessories = part.accessories.iter().flat_map(|one| &one.picture);
                part.picture.iter().chain(accessories).collect()
            }
            Self::MetadataText(part) => part.picture.iter().collect(),
            Self::PanelAction(part) => part.picture.iter().collect(),
            Self::PanelMenu(part) => part.picture.iter().collect(),
            Self::Tag(part) => part.picture.iter().collect(),
            Self::ActionPanel(_)
            | Self::Checkbox(_)
            | Self::DateField(_)
            | Self::Divider {}
            | Self::Drawing(_)
            | Self::Dropdown(_)
            | Self::ExactText(_)
            | Self::FilePicker(_)
            | Self::Form(_)
            | Self::FormText(_)
            | Self::Grid(_)
            | Self::List(_)
            | Self::Metadata(_)
            | Self::MetadataLink(_)
            | Self::MetadataTags(_)
            | Self::Notice(_)
            | Self::PanelSection(_)
            | Self::Section(_)
            | Self::TagPicker(_)
            | Self::TextField(_) => Vec::new(),
        }
    }

    fn preview(&self) -> Option<&str> {
        match self {
            Self::GridItem(part) => part.preview.as_deref(),
            Self::ListItem(part) => part.preview.as_deref(),
            _ => None,
        }
    }

    fn is_field(&self) -> bool {
        matches!(
            self,
            Self::Checkbox(_)
                | Self::DateField(_)
                | Self::Dropdown(_)
                | Self::FilePicker(_)
                | Self::TagPicker(_)
                | Self::TextField(_)
        )
    }

    fn may_be_root(&self) -> bool {
        matches!(
            self,
            Self::List(_) | Self::Grid(_) | Self::Detail(_) | Self::Form(_)
        )
    }

    fn may_hold(&self, child: &Self) -> bool {
        use Part as P;
        match self {
            P::List(_) => matches!(
                child,
                P::Section(_) | P::ListItem(_) | P::Empty(_) | P::Dropdown(_) | P::ActionPanel(_)
            ),
            P::Grid(_) => matches!(
                child,
                P::Section(_) | P::GridItem(_) | P::Empty(_) | P::Dropdown(_) | P::ActionPanel(_)
            ),
            // A section takes the kind of the view or the menu around it.
            P::Section(_) => {
                matches!(child, P::ListItem(_) | P::GridItem(_) | P::DropdownItem(_))
            }
            P::ListItem(_) => matches!(child, P::ActionPanel(_) | P::Detail(_)),
            P::GridItem(_) | P::Empty(_) => matches!(child, P::ActionPanel(_)),
            P::Detail(_) => matches!(
                child,
                P::Metadata(_)
                    | P::ActionPanel(_)
                    | P::ExactText(_)
                    | P::Drawing(_)
                    | P::Notice(_)
                    | P::Divider {}
            ),
            P::Metadata(_) => matches!(
                child,
                P::MetadataText(_) | P::MetadataLink(_) | P::MetadataTags(_) | P::Divider {}
            ),
            P::MetadataTags(_) => matches!(child, P::Tag(_)),
            P::Form(_) => matches!(
                child,
                P::TextField(_)
                    | P::Checkbox(_)
                    | P::DateField(_)
                    | P::Dropdown(_)
                    | P::TagPicker(_)
                    | P::FilePicker(_)
                    | P::FormText(_)
                    | P::ExactText(_)
                    | P::Notice(_)
                    | P::Drawing(_)
                    | P::Metadata(_)
                    | P::Divider {}
                    | P::Detail(_)
                    | P::List(_)
                    | P::Grid(_)
                    | P::ActionPanel(_)
            ),
            P::Dropdown(_) => matches!(child, P::Section(_) | P::DropdownItem(_)),
            P::TagPicker(_) => matches!(child, P::DropdownItem(_)),
            P::ActionPanel(_) | P::PanelMenu(_) => matches!(
                child,
                P::PanelSection(_) | P::PanelAction(_) | P::PanelMenu(_)
            ),
            P::PanelSection(_) => matches!(child, P::PanelAction(_) | P::PanelMenu(_)),
            P::Checkbox(_)
            | P::DateField(_)
            | P::Divider {}
            | P::Drawing(_)
            | P::DropdownItem(_)
            | P::ExactText(_)
            | P::FilePicker(_)
            | P::FormText(_)
            | P::MetadataLink(_)
            | P::MetadataText(_)
            | P::Notice(_)
            | P::PanelAction(_)
            | P::Tag(_)
            | P::TextField(_) => false,
        }
    }
}

/// Everything about one open view. A receiver keeps one of these and applies
/// updates to it.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct View {
    /// The pages from the bottom to the top, each the root of its own tree. Only
    /// the last one is shown, and Esc goes back to the one under it. Empty for a
    /// command that draws nothing.
    pub roots: Vec<NodeId>,
    pub nodes: BTreeMap<NodeId, Node>,
    pub state: LoadState,
    pub alert: Option<Alert>,
}

/// Changes that belong together. Apply all of them or none, in the order of
/// `revision`, however old the event is that they answer.
///
/// Every event gets one, also when nothing changes. Only `value` of a field,
/// `text` of a search field and `selected` depend on `generation`: where the
/// person has changed that same thing after the event with this number, it stays
/// as the person left it. Everywhere else they are put in place again. A field
/// that the update resets starts over in any case.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
pub struct ViewUpdate {
    pub view: ViewId,
    /// Goes up by one with each update of a view, starting at 1. After a gap,
    /// close the view.
    pub revision: u32,
    /// The last event that its owner had seen.
    pub generation: Generation,
    pub changes: Vec<ViewChange>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(tag = "change", rename_all = "kebab-case")]
#[ts(optional_fields = nullable)]
pub enum ViewChange {
    /// Adds a node or replaces the one with this id. A node leaves the view when
    /// nothing leads to it from a root any more. It is never removed by name.
    Put {
        node: Node,
    },
    /// Replaces the children of a node and keeps its properties.
    Children {
        id: NodeId,
        children: Vec<NodeId>,
    },
    /// Replaces the list of pages.
    Roots {
        ids: Vec<NodeId>,
    },
    /// Puts the keyboard into this field, once. Without it a new form starts at
    /// its first field. The last one counts.
    Focus {
        id: NodeId,
    },
    /// Starts this field over, once and after all other changes, whatever the
    /// person typed. It shows its `value`, or else its `default`, or else
    /// nothing, and never a draft or the value from last time. `on_change` runs
    /// if that is not what was there.
    Reset {
        id: NodeId,
    },
    State {
        state: LoadState,
    },
    Alert {
        alert: Option<Alert>,
    },
}

/// In all pages of a view together.
pub const MOST_NODES: usize = 20_000;
/// Menus inside one another. The panel around them does not count.
pub const DEEPEST_MENU: usize = 3;
/// In one page, which is 1. No check needs it, because it follows from what each
/// kind may hold and from `DEEPEST_MENU`, and a test says so.
pub const DEEPEST_NODE: usize = 15;

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ViewError {
    #[error("Node {0:?} is named but was never sent")]
    UnknownNode(NodeId),
    #[error("Node {0:?} is in two places")]
    TwoParents(NodeId),
    #[error("Node {child:?} does not belong under {parent:?}")]
    WrongParent { parent: NodeId, child: NodeId },
    #[error("Node {0:?} cannot be a whole page")]
    WrongRoot(NodeId),
    #[error("Node {0:?} gets a reset or the keyboard, but it is no field")]
    NoField(NodeId),
    #[error("More than {DEEPEST_MENU} menus are inside one another")]
    DeepMenu,
    #[error("Only an extension may load pictures from the internet")]
    PictureFromWeb,
    #[error("A picture has no full path on this computer and no plain address on the web")]
    PictureElsewhere,
    #[error("A picture belongs to another extension")]
    PictureOfAnother,
    #[error("A picture in the view is no base64 or has more than {LARGEST_PICTURE} bytes")]
    PictureData,
    #[error("A file to preview has no full path on this computer")]
    PreviewElsewhere,
    #[error("The view has more than {MOST_NODES} nodes")]
    TooLarge,
}

/// A node as it will be after an update.
#[derive(Clone, Copy)]
struct Drawn<'a> {
    part: &'a Part,
    children: &'a [NodeId],
    /// The part came with this update.
    is_new: bool,
}

/// A view as it will be after an update, before anything of it is copied.
struct Draft<'a> {
    before: &'a BTreeMap<NodeId, Node>,
    changed: BTreeMap<NodeId, Drawn<'a>>,
    roots: &'a [NodeId],
    new_alert: Option<&'a Alert>,
}

impl View {
    /// Applies the changes, drops every node that no root leads to any more, and
    /// checks the result. After an error the view is as it was.
    ///
    /// Of the pictures and previews it checks only those that come with the
    /// changes, because a picture can be long. So a receiver starts with an empty
    /// view, and everything in it has been through here.
    pub fn apply(&mut self, changes: &[ViewChange], owner: &ViewOwner) -> Result<(), ViewError> {
        let mut draft = Draft {
            before: &self.nodes,
            changed: BTreeMap::new(),
            roots: &self.roots,
            new_alert: None,
        };
        let mut focused = None;
        let mut named = Vec::new();
        for change in changes {
            match change {
                ViewChange::Put { node } => {
                    let drawn = Drawn {
                        part: &node.part,
                        children: &node.children,
                        is_new: true,
                    };
                    draft.changed.insert(node.id, drawn);
                }
                ViewChange::Children { id, children } => {
                    let node = draft.node(*id)?;
                    draft.changed.insert(*id, Drawn { children, ..node });
                }
                ViewChange::Roots { ids } => draft.roots = ids,
                ViewChange::Focus { id } => focused = Some(*id),
                ViewChange::Reset { id } => named.push(*id),
                ViewChange::State { .. } => {}
                ViewChange::Alert { alert } => draft.new_alert = alert.as_ref(),
            }
        }
        let reached = draft.check(owner)?;
        named.extend(focused);
        for id in named {
            if !reached.contains(&id) {
                return Err(ViewError::UnknownNode(id));
            }
            if !draft.node(id)?.part.is_field() {
                return Err(ViewError::NoField(id));
            }
        }
        for change in changes {
            match change {
                ViewChange::Put { node } => {
                    self.nodes.insert(node.id, node.clone());
                }
                ViewChange::Children { id, children } => {
                    if let Some(node) = self.nodes.get_mut(id) {
                        node.children.clone_from(children);
                    }
                }
                ViewChange::Roots { ids } => self.roots.clone_from(ids),
                ViewChange::Focus { .. } | ViewChange::Reset { .. } => {}
                ViewChange::State { state } => self.state = state.clone(),
                ViewChange::Alert { alert } => self.alert.clone_from(alert),
            }
        }
        self.nodes.retain(|id, _| reached.contains(id));
        Ok(())
    }

    /// Whether a window that has this view may load the picture from the
    /// launcher, because the view shows it. An address on the web that stands in
    /// a Markdown counts too, letter for letter, where that may load pictures.
    pub fn shows(&self, source: &PictureSource) -> bool {
        let parts = || self.nodes.values().map(|node| &node.part);
        let alert = self.alert.iter().flat_map(|alert| &alert.picture);
        let mut pictures = parts().flat_map(Part::pictures).chain(alert);
        let mut details = parts().filter_map(|part| match part {
            Part::Detail(detail) if detail.loads_pictures => detail.markdown.as_deref(),
            _ => None,
        });
        pictures.any(|picture| picture.sources().any(|one| one == source))
            || matches!(source, PictureSource::Web { url }
                if source.check().is_ok() && details.any(|markdown| markdown.contains(url)))
    }

    /// Whether `page` is the root that is on top now, or both have none. The
    /// person can press Esc on a page that its owner has just taken away, and
    /// then the page under it must stay.
    pub fn is_on_top(&self, page: Option<NodeId>) -> bool {
        self.roots.last().copied() == page
    }

    /// The field for which the main window may open the file dialog. Only one on
    /// the page that is shown counts.
    pub fn file_picker(&self, field: NodeId) -> Option<&FilePicker> {
        let mut open = vec![*self.roots.last()?];
        while let Some(id) = open.pop() {
            let node = self.nodes.get(&id)?;
            match &node.part {
                Part::FilePicker(picker) if id == field => return Some(picker),
                _ => open.extend(&node.children),
            }
        }
        None
    }

    /// The changes that turn this view into the next one.
    pub fn changes_to(&self, next: &View) -> Vec<ViewChange> {
        let mut changes = Vec::new();
        for (id, node) in &next.nodes {
            match self.nodes.get(id) {
                Some(old) if old == node => {}
                Some(old) if old.part == node.part => changes.push(ViewChange::Children {
                    id: *id,
                    children: node.children.clone(),
                }),
                _ => changes.push(ViewChange::Put { node: node.clone() }),
            }
        }
        if self.roots != next.roots {
            let ids = next.roots.clone();
            changes.push(ViewChange::Roots { ids });
        }
        if self.state != next.state {
            let state = next.state.clone();
            changes.push(ViewChange::State { state });
        }
        if self.alert != next.alert {
            let alert = next.alert.clone();
            changes.push(ViewChange::Alert { alert });
        }
        changes
    }
}

impl<'a> Draft<'a> {
    fn node(&self, id: NodeId) -> Result<Drawn<'a>, ViewError> {
        let before = || {
            self.before.get(&id).map(|node| Drawn {
                part: &node.part,
                children: &node.children,
                is_new: false,
            })
        };
        let node = self.changed.get(&id).copied().or_else(before);
        node.ok_or(ViewError::UnknownNode(id))
    }

    /// Checks every tree from its root down and returns the nodes in them.
    fn check(&self, owner: &ViewOwner) -> Result<BTreeSet<NodeId>, ViewError> {
        let may_load = matches!(owner, ViewOwner::Extension { .. });
        let mut reached = BTreeSet::new();
        let check = |picture: &Picture| {
            let mut sources = picture.sources();
            sources.try_for_each(|source| source.check_for(owner))
        };
        let alert = self.new_alert.and_then(|alert| alert.picture.as_ref());
        alert.map_or(Ok(()), check)?;
        let mut open = Vec::new();
        for &root in self.roots {
            if !self.node(root)?.part.may_be_root() {
                return Err(ViewError::WrongRoot(root));
            }
            if !reached.insert(root) {
                return Err(ViewError::TwoParents(root));
            }
            if reached.len() > MOST_NODES {
                return Err(ViewError::TooLarge);
            }
            open.push((root, 0));
        }
        while let Some((id, menus)) = open.pop() {
            let parent = self.node(id)?;
            let menus = menus + usize::from(matches!(parent.part, Part::PanelMenu(_)));
            if menus > DEEPEST_MENU {
                return Err(ViewError::DeepMenu);
            }
            if !may_load && matches!(parent.part, Part::Detail(part) if part.loads_pictures) {
                return Err(ViewError::PictureFromWeb);
            }
            if parent.is_new {
                parent.part.pictures().into_iter().try_for_each(check)?;
                if parent
                    .part
                    .preview()
                    .is_some_and(|path| !is_local_path(path))
                {
                    return Err(ViewError::PreviewElsewhere);
                }
            }
            for &child in parent.children {
                if !parent.part.may_hold(self.node(child)?.part) {
                    return Err(ViewError::WrongParent { parent: id, child });
                }
                if !reached.insert(child) {
                    return Err(ViewError::TwoParents(child));
                }
                if reached.len() > MOST_NODES {
                    return Err(ViewError::TooLarge);
                }
                open.push((child, menus));
            }
        }
        Ok(reached)
    }
}

/// A node with its children inside, which is how code writes a view. It gets
/// its ids when it becomes a `View`, from the top down, so that drawing the same
/// view again gives the same ids.
#[derive(Debug, Clone, PartialEq)]
pub struct Element {
    part: Part,
    children: Vec<Element>,
}

impl Element {
    #[must_use]
    pub fn child(mut self, child: impl Into<Element>) -> Self {
        self.children.push(child.into());
        self
    }

    #[must_use]
    pub fn children(mut self, children: impl IntoIterator<Item = Element>) -> Self {
        self.children.extend(children);
        self
    }

    fn add_to(self, nodes: &mut BTreeMap<NodeId, Node>, next: &mut u32) -> NodeId {
        let id = NodeId(*next);
        *next += 1;
        let children = self
            .children
            .into_iter()
            .map(|child| child.add_to(nodes, next))
            .collect();
        let part = self.part;
        nodes.insert(id, Node { id, part, children });
        id
    }
}

impl From<Part> for Element {
    fn from(part: Part) -> Self {
        Self {
            part,
            children: Vec::new(),
        }
    }
}

impl From<Element> for View {
    fn from(element: Element) -> Self {
        let mut nodes = BTreeMap::new();
        let root = element.add_to(&mut nodes, &mut 0);
        Self {
            roots: vec![root],
            nodes,
            ..Self::default()
        }
    }
}

macro_rules! parts {
    ($($name:ident)*) => {$(
        impl From<$name> for Element {
            fn from(part: $name) -> Self {
                Part::$name(part).into()
            }
        }
    )*};
}

parts! {
    ActionPanel
    Checkbox
    DateField
    Detail
    Drawing
    Dropdown
    DropdownItem
    Empty
    ExactText
    FilePicker
    Form
    FormText
    Grid
    GridItem
    List
    ListItem
    Metadata
    MetadataLink
    MetadataTags
    MetadataText
    Notice
    PanelAction
    PanelMenu
    PanelSection
    Section
    Tag
    TagPicker
    TextField
}
