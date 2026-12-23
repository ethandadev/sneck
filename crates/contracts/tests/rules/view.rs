use proptest::prelude::*;
use sneck_contracts::names::ActionId;
use sneck_contracts::problem::Problem;
use sneck_contracts::view::{
    ActionPanel, DEEPEST_NODE, Detail, Element, Empty, Form, List, ListItem, LoadState, MOST_NODES,
    Metadata, Node, NodeId, PanelMenu, PanelSection, Part, Section, View, ViewChange, ViewError,
    ViewOwner,
};

fn own() -> ViewOwner {
    ViewOwner::Action {
        action: ActionId::fixed("clean-a-link"),
    }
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
        // Only menus can form a circle, because a section of one can hold more.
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

#[test]
fn a_menu_inside_a_menu_ends_at_the_deepest_node() {
    let nested = |menus: usize| {
        let mut inner = Element::from(PanelSection::default());
        for _ in 0..menus {
            let menu = Element::from(menu()).child(inner);
            inner = Element::from(PanelSection::default()).child(menu);
        }
        let panel = Element::from(ActionPanel::default()).child(inner);
        let view = View::from(Element::from(Detail::default()).child(panel));
        View::default().apply(&View::default().changes_to(&view), &own())
    };
    // The page, its panel and a section, then two for each menu.
    let fits = (DEEPEST_NODE - 3) / 2;
    assert_eq!(nested(fits), Ok(()));
    assert_eq!(nested(fits + 1), Err(ViewError::TooLarge));
}

fn any_view() -> impl Strategy<Value = View> {
    let any_row = ("[a-c]", any::<bool>()).prop_map(|(key, detail)| {
        let details = detail.then(|| Detail::default().into());
        row(&key).children(details)
    });
    let section = prop::collection::vec(any_row.clone(), 0..4)
        .prop_map(|rows| Element::from(Section::default()).children(rows));
    let empty = Just(Element::from(Empty {
        title: "Nothing".to_owned(),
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
