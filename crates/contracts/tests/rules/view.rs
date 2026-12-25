use proptest::prelude::*;
use sneck_contracts::names::{ActionId, CommandName, ExtensionId, HandlerId};
use sneck_contracts::problem::Problem;
use sneck_contracts::view::{
    ActionPanel, Alert, Checkbox, DEEPEST_MENU, DateField, Detail, Dropdown, Element, Empty, Field,
    FilePicker, Fit, Form, FormText, Grid, GridItem, GridLayout, Inset, LARGEST_PICTURE, List,
    ListItem, LoadState, MOST_NODES, MarkdownPicture, Metadata, Node, NodeId, PanelMenu,
    PanelSection, Part, Picture, PictureSource, PictureType, Section, TagPicker, TextField, View,
    ViewChange, ViewError, ViewOwner,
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

fn alert(title: &str) -> Alert {
    Alert {
        title: title.to_owned(),
        text: None,
        picture: None,
        yes: "Yes".to_owned(),
        yes_is_danger: false,
        no: "No".to_owned(),
        no_is_danger: false,
        can_remember: false,
        on_answer: HandlerId::fixed("h1"),
    }
}

fn menu() -> PanelMenu {
    PanelMenu {
        title: "More".to_owned(),
        picture: None,
        keys: None,
        search: None,
        loading: false,
        selected: false,
        on_open: None,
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
fn a_late_esc_leaves_no_other_page() {
    let mut view = View::default();
    assert!(view.is_on_top(None));
    view.roots = vec![NodeId(1), NodeId(5), NodeId(9)];
    assert!(view.is_on_top(Some(NodeId(9))));
    // The page went away by itself just before the person pressed Esc on it.
    view.roots.pop();
    assert!(!view.is_on_top(Some(NodeId(9))));
    assert!(!view.is_on_top(Some(NodeId(1))));
    assert!(!view.is_on_top(None));
}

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
        (
            vec![ViewChange::Focus { id: NodeId(1) }],
            ViewError::NoField(NodeId(1)),
        ),
        // It is still there before the update and gone after it.
        (
            vec![node(0, list(), &[]), ViewChange::Focus { id: NodeId(1) }],
            ViewError::UnknownNode(NodeId(1)),
        ),
        (
            vec![node(0, list(), &[]), ViewChange::Reset { id: NodeId(1) }],
            ViewError::UnknownNode(NodeId(1)),
        ),
        // It came with the update, and nothing leads to it.
        (
            vec![node(9, item(), &[]), ViewChange::Focus { id: missing }],
            ViewError::UnknownNode(missing),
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

    // Each page counts too.
    let pages = |count: u32| {
        let page = |id| node(id, Part::List(List::default()), &[]);
        let mut update: Vec<_> = (0..count).map(page).collect();
        update.push(roots(&(0..count).collect::<Vec<_>>()));
        View::default().apply(&update, &own())
    };
    let most = u32::try_from(MOST_NODES).unwrap();
    assert_eq!(pages(most), Ok(()));
    assert_eq!(pages(most + 1), Err(ViewError::TooLarge));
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

/// The keyboard goes only where the person can type or pick something, and a
/// reset starts over what they left there.
#[test]
fn a_reset_and_the_keyboard_are_for_a_field_that_is_there() {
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
    let mut named = |id: u32| {
        let id = NodeId(id);
        let reset = view.apply(&[ViewChange::Reset { id }], &own());
        assert_eq!(view.apply(&[ViewChange::Focus { id }], &own()), reset);
        reset
    };
    for id in 1..=count {
        assert_eq!(named(id), Ok(()));
    }
    // The form, and the words in it.
    for id in [0, count + 1] {
        assert_eq!(named(id), Err(ViewError::NoField(NodeId(id))));
    }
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

/// The system opens a connection for the look at a path on a server.
#[test]
fn a_preview_is_of_a_file_on_this_computer() {
    let list = |path: &str| {
        let item = ListItem {
            preview: Some(path.to_owned()),
            ..ListItem::default()
        };
        View::from(Element::from(List::default()).child(item))
    };
    let grid = |path: &str| {
        let item = GridItem {
            key: String::new(),
            picture: PictureSource::Text {
                text: "a".to_owned(),
            }
            .into(),
            picture_words: None,
            title: None,
            subtitle: None,
            accessory: None,
            keywords: Vec::new(),
            preview: Some(path.to_owned()),
        };
        let grid = Grid {
            title: None,
            search: None,
            layout: GridLayout {
                columns: 1,
                shape: (1, 1),
                fit: Fit::Contain,
                inset: Inset::None,
            },
            selected: None,
            on_select: None,
            on_more: None,
        };
        View::from(Element::from(grid).child(item))
    };
    for view in [list, grid] {
        for owner in [own(), extension()] {
            assert_eq!(check(&view("/tmp/a.pdf"), &owner), Ok(()));
            for path in [r"\\evil.example\a.pdf", "//evil.example/a.pdf", "a.pdf", ""] {
                let refused = check(&view(path), &owner);
                assert_eq!(refused, Err(ViewError::PreviewElsewhere), "{path}");
            }
        }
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
                ..alert("Sure?")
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

/// Changes in one update build on each other, in their order.
#[test]
fn the_last_change_of_a_node_counts() {
    let list = || Part::List(List::default());
    let item = |key: &str| {
        let item = ListItem {
            key: key.to_owned(),
            ..ListItem::default()
        };
        Part::ListItem(item)
    };
    let holds = |id, children: &[u32]| ViewChange::Children {
        id: NodeId(id),
        children: children.iter().copied().map(NodeId).collect(),
    };
    let after = |changes: &[ViewChange]| {
        let mut view = self::list(["a", "b"].map(row));
        view.apply(changes, &own())?;
        let Node { children, .. } = &view.nodes[&NodeId(0)];
        let keys = children.iter().map(|id| match &view.nodes[id].part {
            Part::ListItem(item) => item.key.clone(),
            other => panic!("{other:?}"),
        });
        let keys: Vec<_> = keys.collect();
        assert_eq!(view.nodes.len(), keys.len() + 1);
        Ok::<_, ViewError>(keys.join(" "))
    };
    let keys = |changes: &[ViewChange]| after(changes).unwrap();
    assert_eq!(keys(&[holds(0, &[2, 1])]), "b a");
    assert_eq!(keys(&[holds(0, &[2]), holds(0, &[1])]), "a");
    assert_eq!(keys(&[holds(0, &[2]), node(0, list(), &[1])]), "a");
    assert_eq!(keys(&[node(0, list(), &[1]), holds(0, &[2])]), "b");
    assert_eq!(
        keys(&[node(1, item("c"), &[]), node(1, item("d"), &[])]),
        "d b"
    );
    assert_eq!(keys(&[node(7, item("c"), &[]), holds(0, &[7, 1])]), "c a");
    // Only what was sent before has children.
    let early = after(&[holds(7, &[]), node(7, item("c"), &[])]);
    assert_eq!(early, Err(ViewError::UnknownNode(NodeId(7))));
}

/// A picture can be long, and a list can have many of them.
#[test]
fn a_picture_is_checked_when_it_comes_and_not_again() {
    let data = PictureSource::Data {
        media_type: PictureType::Png,
        base64: "?".to_owned(),
    };
    let item = ListItem {
        picture: Some(data.into()),
        ..ListItem::default()
    };
    let not_read = View::from(Element::from(List::default()).child(item));
    let refused = check(&not_read, &extension());
    assert_eq!(refused, Err(ViewError::PictureData));
    for small in [
        ViewChange::State {
            state: LoadState::Loading,
        },
        ViewChange::Children {
            id: NodeId(1),
            children: Vec::new(),
        },
    ] {
        assert_eq!(not_read.clone().apply(&[small], &extension()), Ok(()));
    }
    let again = [ViewChange::Put {
        node: not_read.nodes[&NodeId(1)].clone(),
    }];
    let refused = not_read.clone().apply(&again, &extension());
    assert_eq!(refused, Err(ViewError::PictureData));

    // New children for a node that came just now do not make it an old one.
    let children = ViewChange::Children {
        id: NodeId(1),
        children: Vec::new(),
    };
    let [put] = again;
    let refused = not_read.clone().apply(&[put, children], &extension());
    assert_eq!(refused, Err(ViewError::PictureData));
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
    let alert = prop_oneof![Just(None), "[a-c]".prop_map(|title| Some(alert(&title)))];
    (view, state, alert).prop_map(|(view, state, alert)| View {
        state,
        alert,
        ..view
    })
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

/// Otherwise a page that nobody sees, or any other part, could open a dialog.
#[test]
fn a_file_dialog_belongs_to_a_field_on_the_page_that_is_shown() {
    let picker = |name: &str| FilePicker {
        field: Field::new(name, "Files"),
        value: None,
        default: None,
        files: true,
        folders: false,
        several: false,
        hidden_files: false,
    };
    let text = Part::FormText(FormText {
        title: None,
        text: "Between the fields".to_owned(),
    });
    let form = || Part::Form(Form::default());
    let page = |ids: &[u32]| ViewChange::Roots {
        ids: ids.iter().copied().map(NodeId).collect(),
    };
    let mut view = View::default();
    let changes = [
        node(1, form(), &[2, 3]),
        node(2, text, &[]),
        node(3, Part::FilePicker(picker("first")), &[]),
        node(4, form(), &[5]),
        node(5, Part::FilePicker(picker("second")), &[]),
        page(&[1]),
    ];
    view.apply(&changes[..3], &own()).unwrap();
    assert_eq!(view.file_picker(NodeId(3)), None);
    view.apply(&changes, &own()).unwrap();
    let name = |view: &View, id| {
        let field = view.file_picker(NodeId(id));
        field.map(|picker| picker.field.name.clone())
    };
    assert_eq!(name(&view, 3).as_deref(), Some("first"));
    for other in [1, 2, 5, 9] {
        assert_eq!(name(&view, other), None, "{other}");
    }
    view.apply(&changes[3..5], &own()).unwrap();
    let mut both = changes[..5].to_vec();
    both.push(page(&[1, 4]));
    view.apply(&both, &own()).unwrap();
    assert_eq!(name(&view, 3), None);
    assert_eq!(name(&view, 5).as_deref(), Some("second"));
}
