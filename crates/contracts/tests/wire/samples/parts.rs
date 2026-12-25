//! One node of every kind, and the updates and events around them.

use std::collections::{BTreeMap, BTreeSet};
use std::slice;

use serde_json::Value;
use sneck_contracts::capability::{KeyCombo, Modifier};
use sneck_contracts::names::{ColorCode, CommandName, ExtensionId, HandlerId, ViewId};
use sneck_contracts::value::{Generation, Timestamp};
use sneck_contracts::view::{
    Accessory, ActionPanel, Alert, Checkbox, DEEPEST_NODE, DateField, Detail, Drawing, Dropdown,
    DropdownItem, Element, Empty, EventValue, ExactText, Field, FilePicker, Filter, Fit, Form,
    FormLink, FormText, Grid, GridItem, GridLayout, Hue, Inset, Kept, KeptField, List, ListItem,
    Mark, MarkdownPicture, Metadata, MetadataLink, MetadataTags, MetadataText, Node, NodeId,
    Notice, PanelAction, PanelMenu, PanelSection, PanelStyle, Part, PickDate, Picture,
    PictureSource, SearchField, Section, StripButton, Tag, TagPicker, TextField, Tint, Toast,
    ToastButton, ToastKind, Tone, View, ViewChange, ViewError, ViewEvent, ViewOwner, ViewUpdate,
};

pub fn handler() -> HandlerId {
    HandlerId::fixed("h1")
}

fn text(text: &str) -> Option<String> {
    Some(text.to_owned())
}

fn picture() -> Picture {
    Picture::from(PictureSource::Icon {
        name: "coins".to_owned(),
    })
}

fn keys() -> KeyCombo {
    KeyCombo {
        held: BTreeSet::from([Modifier::Command, Modifier::Shift]),
        key: "k".to_owned(),
    }
}

fn field() -> Field {
    Field {
        on_change: Some(handler()),
        on_focus: Some(handler()),
        ..Field::new("name", "Name")
    }
}

fn search() -> SearchField {
    SearchField {
        hint: text("Find a color"),
        text: None,
        filter: Filter::Owner,
        on_change: Some(handler()),
        wait_for_pause: true,
    }
}

fn layout() -> GridLayout {
    GridLayout {
        columns: 5,
        shape: (16, 9),
        fit: Fit::Contain,
        inset: Inset::Small,
    }
}

pub fn toast() -> Toast {
    Toast {
        kind: ToastKind::Failure,
        title: "Could not copy".to_owned(),
        text: text("Try it again"),
        buttons: vec![ToastButton {
            title: "Try again".to_owned(),
            keys: Some(keys()),
            on_press: handler(),
        }],
    }
}

pub fn strip_button() -> StripButton {
    StripButton {
        title: "Open it".to_owned(),
        on_press: handler(),
    }
}

pub fn alert() -> Alert {
    Alert {
        title: "Remove this color?".to_owned(),
        text: None,
        picture: Some(picture()),
        yes: "Remove".to_owned(),
        yes_is_danger: true,
        no: "Cancel".to_owned(),
        no_is_danger: false,
        can_remember: false,
        on_answer: handler(),
    }
}

pub fn event() -> ViewEvent {
    ViewEvent {
        view: ViewId::fixed("v1"),
        revision: 1,
        handler: handler(),
        generation: Generation(5),
        value: EventValue::Value {
            value: "abc".into(),
        },
    }
}

/// A form with a text and an empty date.
pub fn kept() -> Kept {
    let field = |value: &str, is_date| KeptField {
        value: value.into(),
        is_date,
    };
    Kept {
        view: ViewId::fixed("v1"),
        search: text("re"),
        selected: text("red"),
        fields: BTreeMap::from([
            ("name".to_owned(), field("2026-12-23", false)),
            ("due".to_owned(), field("", true)),
        ]),
    }
}

/// Opens a list with one row.
pub fn update() -> ViewUpdate {
    let item = ListItem {
        key: "red".to_owned(),
        title: "Red".to_owned(),
        ..ListItem::default()
    };
    let list = Element::from(Part::List(List::default()));
    ViewUpdate {
        view: ViewId::fixed("v1"),
        revision: 1,
        generation: Generation(5),
        changes: View::default().changes_to(&list.child(item).into()),
    }
}

pub fn nodes() -> Vec<Node> {
    let node = |(id, part)| Node {
        id: NodeId(id),
        part,
        children: vec![NodeId(id + 100)],
    };
    (1..).zip(all()).map(node).collect()
}

fn all() -> Vec<Part> {
    let mut all = pages();
    all.extend(fields());
    all.extend(details());
    all.extend(panels());
    all
}

fn pages() -> Vec<Part> {
    vec![
        Part::List(List {
            title: text("Colors"),
            search: Some(search()),
            shows_detail: true,
            selected: text("red"),
            on_select: Some(handler()),
            on_more: None,
        }),
        Part::Section(Section {
            title: text("Warm"),
            subtitle: None,
            layout: Some(layout()),
        }),
        Part::ListItem(ListItem {
            key: "red".to_owned(),
            title: "Red".to_owned(),
            subtitle: text("#FF0000"),
            hint: None,
            title_hint: text("One of the three basic colors of a screen"),
            subtitle_hint: None,
            picture_hint: None,
            picture: Some(picture()),
            accessories: vec![Accessory {
                text: text("new"),
                date: Some(Timestamp(1_798_000_000_000)),
                picture: None,
                tint: Some(Tint::Named { hue: Hue::Red }),
                is_tag: true,
                hint: text("Added today"),
            }],
            keywords: vec!["warm".to_owned()],
            preview: text("/tmp/red.png"),
        }),
        Part::Empty(Empty {
            title: text("No colors"),
            text: None,
            picture: Some(picture()),
        }),
        Part::Grid(Grid {
            title: None,
            search: None,
            layout: layout(),
            selected: None,
            on_select: None,
            on_more: Some(handler()),
        }),
        Part::GridItem(GridItem {
            key: "red".to_owned(),
            picture: picture(),
            picture_words: text("A red square"),
            title: text("Red"),
            subtitle: None,
            accessory: Some(Box::new(Accessory {
                picture: Some(picture()),
                hint: text("Added today"),
                ..Accessory::default()
            })),
            keywords: Vec::new(),
            preview: None,
        }),
    ]
}

fn fields() -> Vec<Part> {
    vec![
        Part::Form(Form {
            title: text("New color"),
            link: Some(FormLink {
                text: "How to name one".to_owned(),
                url: "https://example.com/names".to_owned(),
            }),
            keeps_draft: true,
            on_change: Some(handler()),
        }),
        Part::TextField(TextField {
            field: field(),
            value: None,
            default: text("Red"),
            hint: None,
            lines: false,
            secret: true,
            markdown: false,
        }),
        Part::Checkbox(Checkbox {
            field: field(),
            text: "Warm".to_owned(),
            value: Some(true),
            default: None,
        }),
        Part::DateField(DateField {
            field: field(),
            value: text("2026-12-23T14:00"),
            default: None,
            with_time: true,
            earliest: text("2026-01-01"),
            latest: None,
        }),
        Part::Dropdown(Dropdown {
            field: field(),
            value: text("red"),
            default: None,
            search: Some(search()),
            loading: false,
        }),
        Part::DropdownItem(DropdownItem {
            value: "red".to_owned(),
            title: "Red".to_owned(),
            picture: None,
            keywords: Vec::new(),
        }),
        Part::TagPicker(TagPicker {
            field: field(),
            value: Some(vec!["red".to_owned()]),
            default: None,
            hint: None,
        }),
        Part::FilePicker(FilePicker {
            field: field(),
            value: None,
            default: Some(vec!["/tmp/a.png".to_owned()]),
            files: true,
            folders: false,
            several: true,
            hidden_files: false,
        }),
        Part::FormText(FormText {
            title: None,
            text: "Pick a name that says something".to_owned(),
        }),
    ]
}

fn details() -> Vec<Part> {
    let content = "Red \u{1F600} blue";
    vec![
        Part::Detail(Detail {
            title: None,
            loading: false,
            markdown: text("# Red\n\n**Warm** ![A coin](sneck-picture:/0)"),
            pictures: vec![MarkdownPicture {
                picture: picture(),
                width: Some(250),
                height: None,
            }],
            loads_pictures: true,
        }),
        Part::ExactText(ExactText {
            label: text("Result"),
            text: content.to_owned(),
            monospaced: true,
            marks: Mark::new(content, 9..13, Tone::Success, "Match")
                .into_iter()
                .collect(),
        }),
        Part::Drawing(Drawing {
            name: "coin".to_owned(),
            words: "Heads".to_owned(),
            values: BTreeMap::from([("heads".to_owned(), true.into())]),
            on_result: None,
        }),
        Part::Notice(Notice {
            tone: Tone::Warning,
            text: "This is an estimate".to_owned(),
        }),
        Part::Divider {},
        Part::Metadata(Metadata {}),
        Part::MetadataText(MetadataText {
            label: "Name".to_owned(),
            text: text("Red"),
            picture: None,
            tint: Some(Tint::Exact {
                light: ColorCode::fixed("#AA0000"),
                dark: Some(ColorCode::fixed("#FF888880")),
            }),
        }),
        Part::MetadataLink(MetadataLink {
            label: "Source".to_owned(),
            text: "The list".to_owned(),
            url: "https://example.com".to_owned(),
        }),
        Part::MetadataTags(MetadataTags {
            label: "Tags".to_owned(),
        }),
        Part::Tag(Tag {
            text: text("warm"),
            picture: None,
            tint: Some(Tint::Named { hue: Hue::Orange }),
            on_press: Some(handler()),
        }),
    ]
}

fn panels() -> Vec<Part> {
    vec![
        Part::ActionPanel(ActionPanel { title: text("Red") }),
        Part::PanelSection(PanelSection { title: None }),
        Part::PanelMenu(PanelMenu {
            title: "Copy as".to_owned(),
            picture: None,
            keys: Some(keys()),
            search: Some(search()),
            loading: false,
            selected: true,
            on_open: Some(handler()),
        }),
        Part::PanelAction(PanelAction {
            title: "Remove".to_owned(),
            picture: Some(picture()),
            keys: None,
            style: PanelStyle::Danger,
            submits: false,
            picks_date: Some(PickDate {
                with_time: true,
                earliest: text("2026-12-24T00:00"),
                latest: None,
            }),
            selected: false,
            on_run: handler(),
        }),
    ]
}

fn extension() -> ViewOwner {
    ViewOwner::Extension {
        extension: ExtensionId::fixed("color-names"),
        command: CommandName::fixed("index"),
    }
}

/// Draws a page in which each part is under the one before.
fn draw(way: &[Part]) -> Result<(), ViewError> {
    let mut parts = way.iter().rev().cloned();
    let last = Element::from(parts.next().unwrap());
    let page = parts.fold(last, |child, part| Element::from(part).child(child));
    let changes = View::default().changes_to(&page.into());
    View::default().apply(&changes, &extension())
}

fn kind(part: &Part) -> String {
    serde_json::to_value(part).unwrap()["kind"].to_string()
}

/// Every way from a page down to a part, one step longer each time. Whether a
/// node may be under another one depends on their kinds and on how many menus are
/// above it, so there is one way to each of these.
fn ways_down() -> Vec<Vec<Vec<Part>>> {
    let is_menu = |part: &&Part| matches!(part, Part::PanelMenu(_));
    let mut steps: Vec<Vec<Vec<Part>>> = Vec::new();
    loop {
        let start = vec![Vec::new()];
        let mut next = BTreeMap::new();
        for way in steps.last().unwrap_or(&start) {
            for node in nodes() {
                let longer = [&way[..], slice::from_ref(&node.part)].concat();
                if draw(&longer).is_ok() {
                    let menus = longer.iter().filter(is_menu).count();
                    next.insert((kind(&node.part), menus), longer);
                }
            }
        }
        if next.is_empty() {
            return steps;
        }
        steps.push(next.into_values().collect());
        assert!(
            steps.len() <= DEEPEST_NODE,
            "there is a way down that has no end"
        );
    }
}

#[test]
fn what_each_kind_may_hold_limits_the_depth() {
    assert_eq!(ways_down().len(), DEEPEST_NODE);
}

/// The place of each picture, as a path in the JSON of a sample. One that is
/// empty in the sample counts too, and one in a Markdown has fields beside it.
fn pictures_in(value: &Value, at: &str) -> Vec<String> {
    let inside: Vec<(String, &Value)> = match value {
        Value::Object(fields) => fields
            .iter()
            .map(|(name, value)| (format!("{at}/{name}"), value))
            .collect(),
        Value::Array(items) => (0..)
            .zip(items)
            .map(|(number, value): (u32, _)| (format!("{at}/{number}"), value))
            .collect(),
        _ => Vec::new(),
    };
    let is_picture =
        |(at, value): &(String, &Value)| at.ends_with("/picture") || value.get("source").is_some();
    let (here, others): (Vec<_>, Vec<_>) = inside.into_iter().partition(is_picture);
    let below = others.iter().flat_map(|(at, value)| pictures_in(value, at));
    here.iter().map(|(at, _)| at.clone()).chain(below).collect()
}

/// Windows would connect to this server as soon as somebody draws it.
#[test]
fn a_picture_on_a_server_is_refused_in_every_place() {
    let bad = Picture::from(PictureSource::File {
        path: "//evil.example/share/a.png".to_owned(),
    });
    let swap = |sample: &Value, at: &str| {
        let mut changed = sample.clone();
        *changed.pointer_mut(at).unwrap() = serde_json::to_value(&bad).unwrap();
        changed
    };
    let ways: Vec<_> = ways_down().into_iter().flatten().collect();
    let mut places = BTreeSet::new();
    for node in nodes() {
        let sample = serde_json::to_value(&node.part).unwrap();
        for at in pictures_in(&sample, "") {
            let part: Part = serde_json::from_value(swap(&sample, &at)).unwrap();
            let kind = kind(&part);
            let way = ways
                .iter()
                .find(|way| self::kind(&way[way.len() - 1]) == kind);
            let mut way = way.unwrap().clone();
            assert_eq!(draw(&way), Ok(()));
            way.pop();
            way.push(part);
            assert_eq!(draw(&way), Err(ViewError::PictureElsewhere), "{kind} {at}");
            places.insert(kind + &at);
        }
    }
    let known = r#""detail"/pictures/0 "dropdown-item"/picture "empty"/picture
        "grid-item"/accessory/picture "grid-item"/picture "list-item"/accessories/0/picture
        "list-item"/picture "metadata-text"/picture "panel-action"/picture
        "panel-menu"/picture "tag"/picture"#;
    assert_eq!(
        places,
        known.split_whitespace().map(str::to_owned).collect()
    );

    let sample = serde_json::to_value(alert()).unwrap();
    for at in pictures_in(&sample, "") {
        let alert = serde_json::from_value(swap(&sample, &at)).unwrap();
        let shows = [ViewChange::Alert { alert: Some(alert) }];
        let refused = View::default().apply(&shows, &extension());
        assert_eq!(refused, Err(ViewError::PictureElsewhere));
    }
}
