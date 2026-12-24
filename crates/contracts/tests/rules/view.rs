use proptest::prelude::*;
use sneck_contracts::names::{ActionId, CommandName, ExtensionId, HandlerId};
use sneck_contracts::problem::Problem;
use sneck_contracts::view::{
    ActionPanel, Alert, Checkbox, DEEPEST_MENU, DateField, Detail, Dropdown, Element, Empty, Field,
    FilePicker, Form, FormText, LARGEST_PICTURE, List, ListItem, LoadState, MOST_NODES,
    MarkdownPicture, Metadata, Node, NodeId, PanelMenu, PanelSection, Part, Picture, PictureSource,
    PictureType, Section, TagPicker, TextField, View, ViewChange, ViewError, ViewOwner,
};

fn own() -> ViewOwner {
    ViewOwner::Action {
        action: ActionId::fixed("clean-a-link"),
    }
}

fn extension() -> ViewOwner {
    ViewOwner::Extension {
        extension: ExtensionId::fixed("http.cat"),
        command: CommandName::fixed("index"),
    }
}

/// What a window with nothing in it makes of this view.
fn check(view: &View, owner: &ViewOwner) -> Result<(), ViewError> {
    View::default().apply(&View::default().changes_to(view), owner)
}

fn row(key: &str) -> Element {
    let item = ListItem {
        key: key.to_owned(),
        title: key.to_uppercase(),
        ..ListItem::default()
    };
    item.into()
}

fn list(rows: impl IntoIterator<Item = Element>) -> View {
    Element::from(List::default()).children(rows).into()
}

fn menu() -> PanelMenu {
    PanelMenu {
        title: "More".to_owned(),
        picture: None,
        keys: None,
        filters: false,
        loading: false,
        selected: false,
        on_open: None,
        on_search: None,
    }
}

fn node(id: u32, part: Part, children: &[u32]) -> ViewChange {
    let children = children.iter().copied().map(NodeId).collect();
    ViewChange::Put {
        node: Node {
            id: NodeId(id),
            part,
            children,
        },
    }
}

fn roots(ids: &[u32]) -> ViewChange {
    ViewChange::Roots {
        ids: ids.iter().copied().map(NodeId).collect(),
    }
}

#[test]
fn drawing_the_same_view_again_sends_nothing() {
    let draw = || list([row("a"), row("b").child(Detail::default())]);
    assert_eq!(draw().changes_to(&draw()), []);
}

#[test]
fn one_changed_row_sends_one_row() {
    let before = list(["a", "b", "c"].map(row));
    let after = list(["a", "x", "c"].map(row));
    let changes = before.changes_to(&after);
    assert!(matches!(&changes[..], [ViewChange::Put { node }] if node.id == NodeId(2)));
}

#[test]
fn what_nothing_leads_to_is_gone() {
    let mut view = list(["a", "b"].map(row));
    let id = NodeId(0);
    let children = vec![NodeId(2)];
    view.apply(&[ViewChange::Children { id, children }], &own())
        .unwrap();
    assert_eq!(view.nodes.len(), 2);
    let children = vec![NodeId(1), NodeId(2)];
    let refused = view.apply(&[ViewChange::Children { id, children }], &own());
    assert_eq!(refused, Err(ViewError::UnknownNode(NodeId(1))));
}

/// An extension pushes a page, and the one under it stays as it was.
#[test]
fn going_back_shows_the_page_that_was_there() {
    let mut view = list(["a", "b"].map(row));
    let first = view.clone();
    let push = [
        node(9, Part::Detail(Detail::default()), &[]),
        roots(&[0, 9]),
    ];
    view.apply(&push, &own()).unwrap();
    assert_eq!((view.nodes.len(), view.roots.len()), (4, 2));
    view.apply(&[roots(&[0])], &own()).unwrap();
    assert_eq!(view, first);
}

/// The fields and what comes out of them stand in one form.
#[test]
fn a_form_can_hold_its_result() {
    let form = Form::default();
    let page = View::from(Element::from(form).child(Detail::default()));
    let changes = View::default().changes_to(&page);
    assert_eq!(View::default().apply(&changes, &own()), Ok(()));
}

#[test]
fn a_bad_update_changes_nothing() {
    let list = || Part::List(List::default());
    let section = || Part::Section(Section::default());
    let item = || Part::ListItem(ListItem::default());
    let metadata = || Part::Metadata(Metadata::default());
    let missing = NodeId(9);
    for (changes, error) in [
        (vec![roots(&[9])], ViewError::UnknownNode(missing)),
        (vec![roots(&[0, 0])], ViewError::TwoParents(NodeId(0))),
        (
            vec![ViewChange::Focus { id: missing }],
            ViewError::UnknownNode(missing),
        ),
        (
            vec![ViewChange::Reset { id: missing }],
            ViewError::UnknownNode(missing),
        ),
        (
            vec![ViewChange::Reset { id: NodeId(1) }],
            ViewError::NoField(NodeId(1)),
        ),
        (vec![node(0, list(), &[9])], ViewError::UnknownNode(missing)),
        (
            vec![node(5, item(), &[]), roots(&[5])],
            ViewError::WrongRoot(NodeId(5)),
        ),
        (
            vec![node(0, list(), &[1, 1])],
            ViewError::TwoParents(NodeId(1)),
        ),
        (
            vec![node(1, metadata(), &[])],
            ViewError::WrongParent {
                parent: NodeId(0),
                child: NodeId(1),
            },
        ),
        (
            vec![node(1, section(), &[1])],
            ViewError::WrongParent {
                parent: NodeId(1),
                child: NodeId(1),
            },
        ),
        // Only menus can form a circle, because a menu can hold more of them.
        (
            vec![
                node(0, list(), &[1]),
                node(1, Part::ActionPanel(ActionPanel::default()), &[2]),
                node(2, Part::PanelSection(PanelSection::default()), &[3]),
                node(3, Part::PanelMenu(menu()), &[2]),
            ],
            ViewError::TwoParents(NodeId(2)),
        ),
        (
            vec![ViewChange::Children {
                id: missing,
                children: Vec::new(),
            }],
            ViewError::UnknownNode(missing),
        ),
    ] {
        let mut view = self::list(["a"].map(row));
        let before = view.clone();
        let mut all = vec![ViewChange::State {
            state: LoadState::Loading,
        }];
        all.extend(changes);
        assert_eq!(view.apply(&all, &own()), Err(error));
        assert_eq!(view, before);
    }
}

#[test]
fn a_view_has_a_size_limit() {
    let rows = |count: usize| {
        let update = View::default().changes_to(&list((0..count).map(|_| row("a"))));
        View::default().apply(&update, &own())
    };
    assert_eq!(rows(MOST_NODES - 1), Ok(()));
    assert_eq!(rows(MOST_NODES), Err(ViewError::TooLarge));
}

/// The way down is shown in one line, and more than three do not fit there.
#[test]
fn menus_go_three_deep() {
    let nested = |menus: usize, in_sections: bool| {
        let mut inner = Element::from(PanelSection::default());
        for _ in 0..menus {
            inner = Element::from(menu()).child(inner);
            if in_sections {
                inner = Element::from(PanelSection::default()).child(inner);
            }
        }
        let panel = Element::from(ActionPanel::default()).child(inner);
        let page = Element::from(Detail::default()).child(panel);
        check(&page.into(), &own())
    };
    for in_sections in [false, true] {
        assert_eq!(nested(DEEPEST_MENU, in_sections), Ok(()));
        let refused = nested(DEEPEST_MENU + 1, in_sections);
        assert_eq!(refused, Err(ViewError::DeepMenu));
    }
    // Next to each other there can be more.
    let menus = (0..=DEEPEST_MENU).map(|_| menu().into());
    let panel = Element::from(ActionPanel::default()).children(menus);
    let page = Element::from(Detail::default()).child(panel);
    assert_eq!(check(&page.into(), &own()), Ok(()));
}

#[test]
fn a_reset_is_for_a_field_that_is_there() {
    let field = || Field::new("name", "Name");
    let fields = [
        Element::from(Checkbox {
            field: field(),
            text: "Yes".to_owned(),
            value: None,
            default: None,
        }),
        Element::from(DateField {
            field: field(),
            value: None,
            default: None,
            with_time: false,
            earliest: None,
            latest: None,
        }),
        Element::from(Dropdown {
            field: field(),
            value: None,
            default: None,
            search: None,
            loading: false,
        }),
        Element::from(FilePicker {
            field: field(),
            value: None,
            default: None,
            files: true,
            folders: false,
            several: false,
            hidden_files: false,
        }),
        Element::from(TagPicker {
            field: field(),
            value: None,
            default: None,
            hint: None,
        }),
        Element::from(TextField {
            field: field(),
            value: None,
            default: None,
            hint: None,
            lines: false,
            secret: false,
            markdown: false,
        }),
    ];
    let count = u32::try_from(fields.len()).unwrap();
    let text = FormText {
        title: None,
        text: "Between the fields".to_owned(),
    };
    let form = Element::from(Form::default()).children(fields).child(text);
    let mut view = View::from(form);
    let before = view.clone();
    let mut reset = |id: u32| view.apply(&[ViewChange::Reset { id: NodeId(id) }], &own());
    for id in 1..=count {
        assert_eq!(reset(id), Ok(()));
    }
    let words = count + 1;
    assert_eq!(reset(words), Err(ViewError::NoField(NodeId(words))));
    // The fields themselves are as they were, so nothing has to be sent back.
    assert_eq!(view, before);
}

fn web(url: &str) -> PictureSource {
    PictureSource::Web {
        url: url.to_owned(),
    }
}

fn in_markdown(source: PictureSource) -> MarkdownPicture {
    MarkdownPicture {
        picture: source.into(),
        width: Some(250),
        height: None,
    }
}

#[test]
fn a_picture_inside_a_view_has_a_size_limit() {
    let draw = |base64: String| {
        let data = PictureSource::Data {
            media_type: PictureType::Png,
            base64,
        };
        check(
            &Element::from(Detail {
                pictures: vec![in_markdown(data)],
                ..Detail::default()
            })
            .into(),
            &own(),
        )
    };
    // Four digits are three bytes, and 256 KiB is one byte more than that.
    let digits = LARGEST_PICTURE / 3 * 4;
    assert_eq!(draw("A".repeat(digits) + "AA=="), Ok(()));
    for bad in ["AAA=", "AAAA", "AA\n="] {
        let refused = draw("A".repeat(digits) + bad);
        assert_eq!(refused, Err(ViewError::PictureData), "{bad}");
    }
}

/// Without this a window could have the launcher read any file or call any
/// address.
#[test]
fn a_window_gets_only_the_pictures_of_its_view() {
    let file = |path: &str| PictureSource::File {
        path: path.to_owned(),
    };
    let everywhere = Picture {
        dark_source: Some(file("/tmp/dark.png")),
        fallback: Some(file("/tmp/spare.png")),
        ..Picture::from(file("/tmp/light.png"))
    };
    let markdown = "![a](https://example.com/a.png) ![b](sneck-picture:/0)";
    let page = |loads_pictures| {
        let detail = Detail {
            markdown: Some(markdown.to_owned()),
            pictures: vec![in_markdown(file("/tmp/b.png"))],
            loads_pictures,
            ..Detail::default()
        };
        let item = ListItem {
            picture: Some(everywhere.clone()),
            ..ListItem::default()
        };
        let list = Element::from(List::default()).child(Element::from(item).child(detail));
        View {
            alert: Some(Alert {
                picture: Some(file("/tmp/alert.png").into()),
                title: "Sure?".to_owned(),
                text: None,
                yes: "Yes".to_owned(),
                no: "No".to_owned(),
                yes_is_danger: false,
                can_remember: false,
                on_answer: HandlerId::fixed("h1"),
            }),
            ..View::from(list)
        }
    };
    let view = page(true);
    assert_eq!(check(&view, &extension()), Ok(()));
    for name in ["light", "dark", "spare", "b", "alert"] {
        assert!(view.shows(&file(&format!("/tmp/{name}.png"))), "{name}");
    }
    assert!(view.shows(&web("https://example.com/a.png")));
    for other in [
        web(""),
        web("https://example.com/b.png"),
        file("/tmp/a.png"),
        file("https://example.com/a.png"),
    ] {
        assert!(!view.shows(&other), "{other:?}");
    }
    assert!(!page(false).shows(&web("https://example.com/a.png")));
}

fn any_view() -> impl Strategy<Value = View> {
    let any_row = ("[a-c]", any::<bool>()).prop_map(|(key, detail)| {
        let details = detail.then(|| Detail::default().into());
        row(&key).children(details)
    });
    let section = prop::collection::vec(any_row.clone(), 0..4)
        .prop_map(|rows| Element::from(Section::default()).children(rows));
    let empty = Just(Element::from(Empty {
        title: Some("Nothing".to_owned()),
        text: None,
        picture: None,
    }));
    let state = prop_oneof![
        Just(LoadState::Ready),
        Just(LoadState::Loading),
        Just(LoadState::Failed {
            problem: Problem::Cancelled
        }),
    ];
    let page = Just(Element::from(Detail::default()).into());
    let full = prop::collection::vec(prop_oneof![any_row, section, empty], 0..6).prop_map(list);
    let view = prop_oneof![4 => full, 1 => page, 1 => Just(View::default())];
    (view, state).prop_map(|(view, state)| View { state, ..view })
}

proptest! {
    #[test]
    fn the_changes_lead_from_any_view_to_any_other(before in any_view(), after in any_view()) {
        let changes = before.changes_to(&after);
        let mut view = before;
        prop_assert_eq!(view.apply(&changes, &own()), Ok(()));
        prop_assert_eq!(view, after);
    }
}
