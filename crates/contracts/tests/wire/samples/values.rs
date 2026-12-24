//! Values that messages carry deep inside, one of each variant.

use sneck_contracts::action::{
    ActionSpec, Change, Choice, Difference, FieldKind, FillFrom, Input, InputField, InputSource,
    Output,
};
use sneck_contracts::approval::ApprovalError;
use sneck_contracts::message::{Frame, JsonRpc, RequestId, RpcError};
use sneck_contracts::names::{ColorCode, Destination, ExtensionId, FieldName};
use sneck_contracts::outbound::NetworkLogEntry;
use sneck_contracts::problem::Problem;
use sneck_contracts::storage::{KeyTrouble, StoreError};
use sneck_contracts::system::Permission;
use sneck_contracts::value::{Json, Timestamp, Value};
use sneck_contracts::view::{
    EventValue, Hue, LoadState, Picture, PictureShape, PictureSource, PictureType, Tint, ViewChange,
};

use super::{Samples, interface, parts};

const CATALOG: &str = r#"
number = 33
id = "empty-the-trash-or-recycle-bin"
title = { macos = "Empty the Trash", windows = "Empty the Recycle Bin" }
does = "Shows the item count first, then permanently deletes everything in it"
enter = "Empty"
icon = "trash-2"
kind = "useful"
group = "system"
view = "none"
reach = "computer"
platforms = ["macos", "windows"]

[[operations]]
id = "empty"
risk = "destroy"
reads = ["file-names"]
permissions = [{ permission = "automation-finder" }]
output = { values = ["deleted", "left"] }
ai = "offered"
ai_description = "Permanently deletes everything in the Trash or Recycle Bin."
timeout_ms = 120000
state = "ready"
"#;

const LINK: &str = r#"
id = "open-link"
title = "Open a link"
does = "Opens a web address or another app"
enter = "Open"
icon = "external-link"
kind = "core"
group = "launcher"
view = "none"
reach = "unseen"
platforms = ["macos", "windows"]

[[operations]]
id = "open"
risk = "change"
sends_to = [{ host = { of_input = "link" }, inputs = ["link"] }]
opens = ["mail", "settings", "app"]
timeout_ms = 5000
state = "ready"
launcher = "hides-first"

[[operations.input]]
name = "link"
label = "Link"
accepts = { kind = "text" }
"#;

pub fn add(samples: &mut Samples) {
    for entry in [CATALOG, LINK] {
        let spec: ActionSpec = toml::from_str(entry).unwrap();
        assert_eq!(spec.faults(), Vec::<String>::new());
        samples.other("ActionSpec", spec);
    }
    for node in parts::nodes() {
        samples.other("Node", node);
    }
    for change in changes() {
        samples.other("ViewChange", change);
    }
    for state in load_states() {
        samples.other("LoadState", state);
    }
    for value in event_values() {
        samples.other("EventValue", value);
    }
    for picture in pictures() {
        samples.other("Picture", picture);
    }
    for problem in problems() {
        samples.other("Problem", problem);
    }
    for field in input_fields() {
        samples.other("InputField", field);
    }
    for frame in frames() {
        samples.other("Frame", frame);
    }
    samples.other(
        "Input",
        Input::default()
            .with("text", "a \u{1F600}", InputSource::Typed)
            .with("count", -3_i64, InputSource::Assistant)
            .with("all", true, InputSource::Default)
            .with("files", vec!["/tmp/a", "/tmp/b"], InputSource::Files),
    );
    let mut output = Output {
        text: Some("9279.47 INR".to_owned()),
        ..Output::default()
    };
    output.values.insert("saved".to_owned(), true.into());
    samples.other("Output", output);
    samples.other(
        "NetworkLogEntry",
        NetworkLogEntry {
            at: Timestamp(1_798_000_000_000),
            host: Destination::fixed("www.ecb.europa.eu"),
            operation: Some(interface::operation()),
            sent_bytes: 210,
            received_bytes: 1800,
            status: Some(200),
        },
    );
}

fn changes() -> Vec<ViewChange> {
    let node = parts::nodes().remove(0);
    let id = node.id;
    vec![
        ViewChange::Put { node },
        ViewChange::Children {
            id,
            children: vec![id],
        },
        ViewChange::Roots { ids: vec![id] },
        ViewChange::Focus { id },
        ViewChange::Reset { id },
        ViewChange::State {
            state: LoadState::Loading,
        },
        ViewChange::Alert {
            alert: Some(parts::alert()),
        },
        ViewChange::Alert { alert: None },
    ]
}

fn load_states() -> [LoadState; 4] {
    [
        LoadState::Ready,
        LoadState::Loading,
        LoadState::Partial {
            why: "Still looking in files".to_owned(),
            still_working: true,
        },
        LoadState::Failed {
            problem: Problem::Cancelled,
        },
    ]
}

fn event_values() -> [EventValue; 4] {
    // An extension picks its own field names.
    let field = "first name.0".to_owned();
    [
        EventValue::None,
        EventValue::Value {
            value: "abc".into(),
        },
        EventValue::Form {
            values: [(field, Value::from("abc"))].into(),
        },
        EventValue::Answer {
            yes: true,
            remember: false,
        },
    ]
}

fn pictures() -> Vec<Picture> {
    let path = || "/tmp/a.png".to_owned();
    let swatch = Tint::Exact {
        light: ColorCode::fixed("#112233"),
        dark: None,
    };
    let sources = [
        PictureSource::Icon {
            name: "coins".to_owned(),
        },
        PictureSource::Asset {
            extension: ExtensionId::fixed("color-names"),
            path: "assets/icon.png".to_owned(),
        },
        PictureSource::File { path: path() },
        PictureSource::FileIcon { path: path() },
        PictureSource::AppIcon {
            app: interface::app().id,
        },
        PictureSource::Web {
            url: "https://example.com/a.png".to_owned(),
        },
        PictureSource::Data {
            media_type: PictureType::Svg,
            base64: "PHN2ZyB4bWxucz0iaHR0cDovL3d3dy53My5vcmcvMjAwMC9zdmciLz4=".to_owned(),
        },
        PictureSource::Text {
            text: "\u{1F600}".to_owned(),
        },
        PictureSource::Drawing {
            name: "coin".to_owned(),
        },
        PictureSource::Swatch { color: swatch },
    ];
    let mut pictures = sources.map(Picture::from).to_vec();
    pictures.push(Picture {
        source: PictureSource::Web {
            url: "https://example.com/b.png".to_owned(),
        },
        dark_source: Some(PictureSource::Web {
            url: "https://example.com/c.png".to_owned(),
        }),
        fallback: Some(PictureSource::Icon {
            name: "image".to_owned(),
        }),
        tint: Some(Tint::Named { hue: Hue::Green }),
        shape: PictureShape::Circle,
    });
    pictures
}

fn problems() -> Vec<Problem> {
    let message = || "It did not work".to_owned();
    let storage = |reason| Problem::Storage { reason };
    let change = |what| Change {
        target: "The Trash".to_owned(),
        what,
    };
    vec![
        Problem::Changed {
            changes: vec![
                change(Difference::Missing),
                change(Difference::New),
                change(Difference::Fact {
                    name: "items".to_owned(),
                    before: Some(3_i64.into()),
                    now: None,
                }),
            ],
        },
        Problem::input("links", message()),
        Problem::NothingToDo { message: message() },
        Problem::Unsupported { message: message() },
        Problem::PermissionMissing {
            permission: Permission::AutomationFinder,
            app: Some(interface::app()),
        },
        Problem::Blocked { message: message() },
        Problem::failed(message()),
        Problem::Cancelled,
        Problem::TimedOut {
            may_have_happened: true,
        },
        Problem::Network {
            host: Destination::fixed("www.ecb.europa.eu"),
            message: message(),
            sent: false,
        },
        Problem::NotApproved {
            reason: ApprovalError::OtherCall,
        },
        storage(StoreError::Locked {
            key: KeyTrouble::Refused,
        }),
        storage(StoreError::Newer { found: 9, known: 3 }),
        storage(StoreError::Gone),
        storage(StoreError::Damaged),
        storage(StoreError::Outdated),
        storage(StoreError::DiskFull),
        storage(StoreError::Failed { message: message() }),
        Problem::BadMessage { message: message() },
        Problem::TooLarge { limit: 100 },
        Problem::WrongVersion { ours: 1, theirs: 2 },
    ]
}

fn input_fields() -> Vec<InputField> {
    let kinds = [
        FieldKind::Text {
            lines: true,
            longest: 500,
        },
        FieldKind::Integer { min: 1, max: 6 },
        FieldKind::Decimal,
        FieldKind::Flag,
        FieldKind::Choice {
            options: vec![Choice {
                value: "upper".to_owned(),
                title: "Upper case".to_owned(),
            }],
        },
        FieldKind::Files {
            folders: true,
            most: 500,
        },
        FieldKind::Texts { most: 100 },
    ];
    let field = |accepts| InputField {
        name: FieldName::fixed("value"),
        label: "Value".to_owned(),
        accepts,
        about: Some("What to use".to_owned()),
        default: None,
        optional: true,
        fill_from: vec![FillFrom::Selection],
    };
    kinds.map(field).to_vec()
}

fn frames() -> [Frame; 4] {
    let (jsonrpc, id) = (JsonRpc::V2, RequestId(1));
    let any = || Json(serde_json::json!({"any": ["thing", 1.5, false]}));
    [
        Frame::Request {
            jsonrpc,
            id,
            method: "hello".to_owned(),
            params: any(),
        },
        Frame::Notice {
            jsonrpc,
            method: "cancel".to_owned(),
            params: any(),
        },
        Frame::Success {
            jsonrpc,
            id,
            result: any(),
        },
        Frame::Failure {
            jsonrpc,
            id: None,
            error: RpcError::from(Problem::Cancelled),
        },
    ]
}
