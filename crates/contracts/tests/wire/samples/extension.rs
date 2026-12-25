use std::collections::BTreeMap;

use sneck_contracts::capability::Theme;
use sneck_contracts::message::Channel::Extension;
use sneck_contracts::message::extension::apps::{
    AppList, FindUsualApp, FrontApp, ListApps, OpenThing, UsualApp,
};
use sneck_contracts::message::extension::clipboard::{
    ClearClipboard, ClipboardItem, CopyToClipboard, PasteText, ReadClipboard, ReadSelection,
    SelectedText,
};
use sneck_contracts::message::extension::command::{
    CommandFailed, CommandMode, DescribeCommand, Ended, ExtensionName, ExtensionStart,
    LaunchCommand, LaunchReason, Launched, RunCommand, RunTool, StopCommand, ToolResult,
};
use sneck_contracts::message::extension::files::{FileList, RevealFile, SelectedFiles, TrashFiles};
use sneck_contracts::message::extension::offer::{OfferQuickLink, OfferSnippet};
use sneck_contracts::message::extension::storage::{
    ChangeStorage, ClearStorage, ReadStorage, StoredValues,
};
use sneck_contracts::message::extension::view::{
    ExtensionToastChanged, ExtensionToastClosed, ExtensionViewChanged, ExtensionViewUsed, GoBack,
};
use sneck_contracts::message::extension::window::{
    ClearOwnSearch, CloseWindow, Happened, LeaveCommand, MessageGone, NextOpen, OpenPreferences,
    SayBriefly,
};
use sneck_contracts::names::{CommandName, ExtensionId, ManifestName, ViewId};
use sneck_contracts::value::Json;
use sneck_contracts::view::NodeId;

use super::{Samples, interface, parts};

/// The folder and the manifest can differ.
fn name() -> ExtensionName {
    ExtensionName {
        owner: ManifestName::fixed("somebody"),
        name: ManifestName::fixed("colors"),
    }
}

fn start() -> ExtensionStart {
    let editor = serde_json::json!({
        "name": "Editor", "path": "/Applications/Editor.app", "bundleId": "com.example.editor",
    });
    ExtensionStart {
        extension: ExtensionId::fixed("color-names"),
        name: name(),
        bundle: "/tmp/built/search.js".to_owned(),
        assets: "/tmp/built/assets".to_owned(),
        support: "/tmp/support".to_owned(),
        preferences: BTreeMap::from([
            ("short".to_owned(), Json(true.into())),
            ("editor".to_owned(), Json(editor)),
        ]),
        theme: Theme::Light,
        large_text: false,
    }
}

pub fn add(samples: &mut Samples) {
    let command = || CommandName::fixed("search");
    let any = || Json(serde_json::json!({"color": "red"}));
    samples.request(
        Extension,
        RunCommand {
            start: start(),
            command: command(),
            mode: CommandMode::View,
            view: ViewId::fixed("v1"),
            arguments: BTreeMap::from([("name".to_owned(), "red".to_owned())]),
            reason: LaunchReason::Person,
            context: Some(any()),
            fallback_text: None,
            draft: Some(parts::kept().fields),
        },
        Ended {},
    );
    samples.request(
        Extension,
        RunTool {
            start: start(),
            tool: command(),
            input: any(),
        },
        ToolResult { value: any() },
    );
    samples.notice(Extension, StopCommand {});
    samples.notice(
        Extension,
        CommandFailed {
            message: "x is not a function".to_owned(),
            stack: None,
        },
    );
    samples.request(
        Extension,
        LaunchCommand {
            extension: Some(name()),
            command: command(),
            reason: LaunchReason::Background,
            arguments: BTreeMap::new(),
            context: None,
            fallback_text: Some("red".to_owned()),
        },
        Launched {},
    );
    samples.notice(
        Extension,
        DescribeCommand {
            subtitle: Some("3 new".to_owned()),
        },
    );
    for submitted in [None, Some(true), Some(false)] {
        let changed = ExtensionViewChanged {
            update: parts::update(),
            submitted,
        };
        samples.notice(Extension, changed);
    }
    for toast in [Some(parts::toast()), None] {
        samples.notice(Extension, ExtensionToastChanged { number: 1, toast });
    }
    samples.notice(Extension, ExtensionToastClosed { number: 1 });
    let event = parts::event();
    samples.notice(Extension, ExtensionViewUsed { event });
    samples.notice(Extension, GoBack { page: NodeId(2) });
    system(samples);
    window(samples);
}

fn system(samples: &mut Samples) {
    let path = || "/tmp/a.txt".to_owned();
    let item = || ClipboardItem {
        text: Some("copied".to_owned()),
        ..ClipboardItem::default()
    };
    samples.request(Extension, ReadClipboard { steps_back: 0 }, item());
    let copy = CopyToClipboard {
        item: item(),
        secret: true,
    };
    samples.request(Extension, copy, Happened {});
    samples.request(Extension, PasteText { item: item() }, Happened {});
    samples.request(Extension, ClearClipboard {}, Happened {});
    let text = "selected".to_owned();
    samples.request(Extension, ReadSelection {}, SelectedText { text });

    let apps = vec![interface::app()];
    let that_open = Some(path());
    samples.request(Extension, ListApps { that_open }, AppList { apps });
    samples.request(Extension, FrontApp {}, interface::app());
    let open = OpenThing {
        what: "https://example.com".to_owned(),
        with: Some(interface::app().id),
    };
    samples.request(Extension, open, Happened {});
    for app in [Some(interface::app()), None] {
        samples.request(Extension, FindUsualApp { what: path() }, UsualApp { app });
    }
    let link = OfferQuickLink {
        title: Some("Search the docs".to_owned()),
        link: "https://example.com/?q={text}".to_owned(),
        with: None,
    };
    samples.request(Extension, link, Happened {});
    let snippet = OfferSnippet {
        title: None,
        text: "Best wishes".to_owned(),
        keyword: Some("bw".to_owned()),
    };
    samples.request(Extension, snippet, Happened {});

    let paths = || vec![path()];
    samples.request(Extension, SelectedFiles {}, FileList { paths: paths() });
    samples.request(Extension, RevealFile { path: path() }, Happened {});
    samples.request(Extension, TrashFiles { paths: paths() }, Happened {});

    let key = || "last".to_owned();
    let value = || Json(1.5.into());
    samples.request(
        Extension,
        ReadStorage { key: None },
        StoredValues {
            values: BTreeMap::from([(key(), value())]),
        },
    );
    let change = ChangeStorage {
        key: key(),
        value: Some(value()),
    };
    samples.request(Extension, change, Happened {});
    samples.request(Extension, ClearStorage {}, Happened {});
}

fn window(samples: &mut Samples) {
    let clears_search = true;
    let close = CloseWindow {
        clears_search,
        next_open: NextOpen::Usual,
    };
    samples.request(Extension, close, Happened {});
    samples.request(Extension, LeaveCommand { clears_search }, Happened {});
    let say = SayBriefly {
        text: "Copied".to_owned(),
        number: 1,
        buttons: vec![parts::strip_button()],
        clears_search,
        next_open: NextOpen::MainSearch,
    };
    samples.request(Extension, say, Happened {});
    for pressed in [Some(parts::handler()), None] {
        samples.notice(Extension, MessageGone { number: 1, pressed });
    }
    samples.request(Extension, ClearOwnSearch { to_top: true }, Happened {});
    let of_command = false;
    samples.request(Extension, OpenPreferences { of_command }, Happened {});
}
