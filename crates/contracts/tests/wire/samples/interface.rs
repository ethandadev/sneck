use std::collections::BTreeMap;

use sneck_contracts::action::{
    Input, InputSource, Invocation, OperationRef, Outgoing, Output, Reach, ReadNote, ReadSource,
    ResolvedCall, Risk, Target, TargetKind,
};
use sneck_contracts::approval::{
    ApprovalCard, ApprovalChoice, ApprovalQuestion, EarlierStep, StepEnd,
};
use sneck_contracts::capability::{
    AppInfo, Look, Material, OverFullScreen, OverlayMotion, OverlayRequest, OverlaySize, Theme,
};
use sneck_contracts::message::Channel::Interface;
use sneck_contracts::message::interface::app::{
    LauncherCommand, LauncherCommandRan, RunLauncherCommand,
};
use sneck_contracts::message::interface::approval::{
    AnswerApproval, AnswerResult, ApprovalHold, ApprovalShown, ApprovalTaken, CloseApproval,
    CloseResult, ModelGets, ResultShown, ShowApproval, ShowResult,
};
use sneck_contracts::message::interface::operation::{
    ConfirmPrepared, DropPrepared, HoldChanged, Prepared, PreparedShown, Sent, StartItem,
    StartOperation, Started, StartedBy, Undo, UndoOffer,
};
use sneck_contracts::message::interface::overlay::DrawOverlay;
use sneck_contracts::message::interface::search::{
    ClearSearch, FailedSource, Row, SearchQuery, SearchResults,
};
use sneck_contracts::message::interface::settings::{AllSettings, ChangeSetting, ReadSettings};
use sneck_contracts::message::interface::strip::{ShowStrip, StripGone, StripOffer, StripSize};
use sneck_contracts::message::interface::view::{
    Effect, LeaveView, OpenViewLink, PickFiles, PickedFiles, RestartView, ToastChanged,
    ToastClosed, ViewChanged, ViewClosed, ViewLost, ViewOpened, ViewUsed,
};
use sneck_contracts::message::interface::window::{
    AskPermission, ClearWindow, Cleared, HideWindow, LookChanged, WindowShown,
};
use sneck_contracts::names::{
    ActionId, AppId, ApprovalId, CommandName, ConversationId, Destination, ExtensionId, FieldName,
    HandlerId, HostName, ItemKey, OperationId, PreparedId, ToolCallId, UndoId, ViewId,
};
use sneck_contracts::problem::Problem;
use sneck_contracts::settings::{Document, HOTKEY_OPEN, LOOK_THEME};
use sneck_contracts::system::{Permission, System};
use sneck_contracts::value::{Generation, Json, TextRange, Timestamp};
use sneck_contracts::view::{NodeId, Picture, PictureSource, ViewOwner};

use super::{Samples, parts};

pub fn operation() -> OperationRef {
    OperationRef::built_in(
        ActionId::fixed("convert-currency"),
        OperationId::fixed("convert"),
    )
}

pub fn app() -> AppInfo {
    AppInfo {
        id: AppId::fixed("com.example.editor"),
        name: "Editor".to_owned(),
        path: None,
    }
}

/// With something in every field.
pub fn call() -> ResolvedCall {
    ResolvedCall {
        operation: operation(),
        risk: Risk::Change,
        does: "Deletes 3 items, 5.2 MB".to_owned(),
        confirm: Some("Hidden item. Use it?".to_owned()),
        tool_input: Some(Json(
            serde_json::json!({"due": {"day": "friday"}, "radius": 0.5}),
        )),
        input: Input::default().with("from", "USD", InputSource::Typed),
        reads: vec![ReadNote {
            from: ReadSource::Selection,
            what: "The text you selected, 12 characters".to_owned(),
        }],
        targets: vec![
            Target::new(TargetKind::File, "/tmp/a.txt", "a.txt")
                .fact("bytes", 640_u32)
                .fact("changed_at", Timestamp(1_798_000_000_000))
                .show("Text file"),
        ],
        sends: vec![Outgoing {
            to: HostName::fixed("www.ecb.europa.eu").into(),
            inputs: vec![FieldName::fixed("from")],
        }],
        notes: vec!["Size not available".to_owned()],
    }
}

pub fn add(samples: &mut Samples) {
    search(samples);
    operations(samples);
    views(samples);
    windows(samples);
    approvals(samples);
    settings(samples);
    launcher_commands(samples);
}

fn search(samples: &mut Samples) {
    let generation = Generation(4);
    let results = |revision, waiting_for, failed| SearchResults {
        generation,
        revision,
        rows: vec![Row {
            key: ItemKey::fixed("action:convert-currency"),
            title: "Convert currency".to_owned(),
            matches: vec![TextRange { start: 0, end: 4 }],
            subtitle: None,
            picture: Some(Picture::from(PictureSource::Icon {
                name: "coins".to_owned(),
            })),
            reach: Reach::Outside,
            does: "Gets today's rates and converts here".to_owned(),
            enter: "Convert".to_owned(),
            leaves: vec![TextRange { start: 0, end: 7 }],
            has_more: true,
        }],
        waiting_for,
        failed,
    };
    samples.request(
        Interface,
        SearchQuery {
            generation,
            text: "conv".to_owned(),
            inside: None,
        },
        results(1, vec!["files".to_owned()], Vec::new()),
    );
    let failed = FailedSource {
        name: "files".to_owned(),
        problem: Problem::TimedOut {
            may_have_happened: false,
        },
    };
    samples.notice(Interface, results(2, Vec::new(), vec![failed]));
    for view in [None, Some(ViewId::fixed("v1"))] {
        samples.notice(Interface, ClearSearch { view, to_top: true });
    }
}

fn done() -> Started {
    Started::Done {
        message: Some("Renamed 12 files".to_owned()),
        undo: Some(undo()),
    }
}

fn undo() -> UndoOffer {
    UndoOffer {
        id: UndoId::fixed("u1"),
        what: "Renamed 12 files".to_owned(),
        until: Timestamp(1_798_000_100_000),
    }
}

fn operations(samples: &mut Samples) {
    let prepared = || PreparedId::fixed("p1");
    samples.request(
        Interface,
        StartItem {
            key: ItemKey::fixed("action:flip-a-coin"),
            generation: Generation(4),
            revision: 2,
        },
        done(),
    );
    let opened = Started::Opened {
        view: ViewId::fixed("v1"),
        message: Some("Checked off".to_owned()),
        undo: Some(undo()),
    };
    let needs_confirm = |hold_ms| Started::NeedsConfirm {
        prepared: Box::new(Prepared {
            id: prepared(),
            title: "Convert currency".to_owned(),
            reach: call().reach(),
            call: call(),
            hold_ms,
        }),
    };
    for started in [
        done(),
        opened,
        needs_confirm(None),
        needs_confirm(Some(1200)),
    ] {
        let call = Invocation {
            operation: operation(),
            input: Input::default(),
        };
        samples.request(Interface, StartOperation { call }, started);
    }
    samples.notice(Interface, PreparedShown { id: prepared() });
    let hold = HoldChanged {
        id: prepared(),
        held: true,
    };
    samples.notice(Interface, hold);
    samples.request(Interface, ConfirmPrepared { id: prepared() }, done());
    samples.notice(Interface, DropPrepared { id: prepared() });
    let id = UndoId::fixed("u1");
    samples.request(Interface, Undo { id }, done());
    for started_by in [
        Some(StartedBy::Item {
            key: ItemKey::fixed("action:convert-currency"),
            generation: Generation(4),
        }),
        Some(StartedBy::View {
            view: ViewId::fixed("v1"),
            handler: HandlerId::fixed("h1"),
        }),
        None,
    ] {
        let sent = Sent {
            operation: operation(),
            to: HostName::fixed("www.ecb.europa.eu").into(),
            inputs: Vec::new(),
            started_by,
        };
        samples.notice(Interface, sent);
    }
    let strip = ShowStrip {
        message: "Renamed 12 files".to_owned(),
        undo: Some(undo()),
        offer: None,
    };
    samples.notice(Interface, strip);
    let view = || ViewId::fixed("v1");
    let offer = StripOffer {
        view: view(),
        number: 1,
        buttons: vec![parts::strip_button()],
    };
    let strip = ShowStrip {
        message: "Saved the color".to_owned(),
        undo: None,
        offer: Some(offer),
    };
    samples.notice(Interface, strip);
    for pressed in [Some(parts::handler()), None] {
        let gone = StripGone {
            view: view(),
            number: 1,
            pressed,
        };
        samples.notice(Interface, gone);
    }
    samples.notice(Interface, StripSize { height: 96 });
}

fn views(samples: &mut Samples) {
    let view = || ViewId::fixed("v1");
    let action = ViewOwner::Action {
        action: ActionId::fixed("flip-a-coin"),
    };
    let extension = ViewOwner::Extension {
        extension: ExtensionId::fixed("http.cat"),
        command: CommandName::fixed("search"),
    };
    for (owner, kept) in [(action, None), (extension, Some(parts::kept()))] {
        samples.notice(
            Interface,
            ViewOpened {
                view: view(),
                title: "Flip a coin".to_owned(),
                owner,
                kept,
            },
        );
    }
    let update = parts::update();
    let effect = Effect {
        reach: Reach::Outside,
        does: "Gets today's rates and converts here".to_owned(),
        leaves: vec![FieldName::fixed("from")],
    };
    let effects = BTreeMap::from([(HandlerId::fixed("h1"), effect)]);
    samples.notice(Interface, ViewChanged { update, effects });
    samples.notice(Interface, ViewClosed { view: view() });
    for toast in [Some(parts::toast()), None] {
        samples.notice(
            Interface,
            ToastChanged {
                view: view(),
                number: 1,
                toast,
            },
        );
    }
    let closed = ToastClosed {
        view: view(),
        number: 1,
    };
    samples.notice(Interface, closed);
    let event = parts::event();
    samples.request(Interface, ViewUsed { event }, done());
    for page in [Some(NodeId(2)), None] {
        let kept = parts::kept();
        samples.notice(Interface, LeaveView { page, kept });
    }
    samples.notice(Interface, ViewLost { view: view() });
    let url = "https://example.com/a".to_owned();
    samples.notice(Interface, OpenViewLink { view: view(), url });
    let opened = Started::Opened {
        view: ViewId::fixed("v2"),
        message: None,
        undo: None,
    };
    samples.request(Interface, RestartView { view: view() }, opened);
    for paths in [Some(vec!["/tmp/a.txt".to_owned()]), None] {
        let pick = PickFiles {
            view: view(),
            field: NodeId(1),
            folders: false,
        };
        samples.request(Interface, pick, PickedFiles { paths });
    }
}

fn windows(samples: &mut Samples) {
    let look = Look {
        theme: Theme::Dark,
        scheduled: true,
        reduced_motion: false,
        more_contrast: false,
        less_transparency: false,
        clock_24: true,
        material: Material::Solid,
    };
    samples.notice(
        Interface,
        WindowShown {
            system: System::Macos,
            system_version: (26, 5),
            look,
            message: None,
            search: Some("conv".to_owned()),
        },
    );
    let kept = Some(parts::kept());
    samples.request(Interface, ClearWindow {}, Cleared { kept });
    samples.notice(Interface, HideWindow {});
    samples.notice(Interface, LookChanged { look });
    let permission = Permission::AutomationFinder;
    let app = Some(app());
    samples.notice(Interface, AskPermission { permission, app });
    samples.notice(
        Interface,
        DrawOverlay {
            overlay: OverlayRequest {
                drawing: "parade".to_owned(),
                screen: 1,
                length_ms: 3000,
                motion: OverlayMotion::Steps { every_ms: 500 },
                crosses: Some(OverlaySize {
                    width: 480,
                    height: 72,
                }),
                over_full_screen: OverFullScreen::Hides,
            },
        },
    );
}

fn approvals(samples: &mut Samples) {
    let id = || ApprovalId::fixed("a1");
    let card = ApprovalCard {
        id: id(),
        number: "4F2A".to_owned(),
        reach: call().reach(),
        expires_at: Timestamp(1_798_000_300_000),
        call: call(),
        question: ApprovalQuestion {
            asked: "What is 100 dollars in rupees?".to_owned(),
            model: "Qwen".to_owned(),
            earlier: vec![
                EarlierStep {
                    title: "Your question went to Qwen".to_owned(),
                    ended: StepEnd::Worked,
                    left_at: Some(Timestamp(1_798_000_000_000)),
                },
                EarlierStep {
                    title: "Convert currency".to_owned(),
                    ended: StepEnd::Failed,
                    left_at: Some(Timestamp(1_798_000_001_000)),
                },
                EarlierStep {
                    title: "Move the notes".to_owned(),
                    ended: StepEnd::Unclear,
                    left_at: None,
                },
            ],
            step: 2,
            title: "Convert currency".to_owned(),
            result_goes_to: Some(Destination::fixed("192.168.1.20:11434")),
            choices: vec![
                ApprovalChoice::RunAndShow,
                ApprovalChoice::RunAndSend,
                ApprovalChoice::Skip,
                ApprovalChoice::Stop,
            ],
        },
    };
    samples.notice(Interface, ShowApproval { card });
    samples.notice(Interface, ApprovalShown { id: id() });
    samples.notice(Interface, CloseApproval { id: id() });
    let held = false;
    samples.notice(Interface, ApprovalHold { id: id(), held });
    let choice = ApprovalChoice::RunAndShow;
    let answer = AnswerApproval { id: id(), choice };
    samples.request(Interface, answer, ApprovalTaken {});
    results(samples);
}

fn results(samples: &mut Samples) {
    let chat = || ConversationId::fixed("c1");
    let tool_call = || ToolCallId::fixed("t1");
    let output = |text: &str| Output {
        text: Some(text.to_owned()),
        values: BTreeMap::from([("count".to_owned(), 2_u32.into())]),
    };
    for (goes_to, stays_here, model_gets) in [
        (
            Some(Destination::fixed("192.168.1.20:11434")),
            None,
            ModelGets::Output {
                output: output("Two addresses"),
            },
        ),
        (None, Some(output("a new password")), ModelGets::Worked),
        (
            None,
            None,
            ModelGets::Failed {
                message: "This took too long".to_owned(),
            },
        ),
    ] {
        let result = ShowResult {
            chat: chat(),
            tool_call: tool_call(),
            title: "Extract links and emails".to_owned(),
            model: "Qwen".to_owned(),
            goes_to,
            message: Some("Found 2 addresses".to_owned()),
            stays_here,
            model_gets,
        };
        samples.notice(Interface, result);
    }
    let shown = ResultShown {
        chat: chat(),
        tool_call: tool_call(),
    };
    samples.notice(Interface, shown);
    let close = CloseResult {
        chat: chat(),
        tool_call: tool_call(),
    };
    samples.notice(Interface, close);
    for send in [true, false] {
        let answer = AnswerResult {
            chat: chat(),
            tool_call: tool_call(),
            send,
        };
        samples.request(Interface, answer, ApprovalTaken {});
    }
}

fn settings(samples: &mut Samples) {
    let file = Document::default();
    let theme = serde_json::to_value(file.get(&LOOK_THEME).value).unwrap();
    let hotkey = serde_json::to_value(file.get(&HOTKEY_OPEN).value).unwrap();
    let all = || AllSettings {
        values: BTreeMap::from([
            (LOOK_THEME.key.to_owned(), Json(theme.clone())),
            (HOTKEY_OPEN.key.to_owned(), Json(hotkey.clone())),
        ]),
        problems: BTreeMap::from([(LOOK_THEME.key.to_owned(), "unknown variant".to_owned())]),
    };
    samples.request(Interface, ReadSettings {}, all());
    for value in [Some(Json("dark".into())), None] {
        let key = LOOK_THEME.key.to_owned();
        samples.request(Interface, ChangeSetting { key, value }, all());
    }
}

fn launcher_commands(samples: &mut Samples) {
    for (command, message) in [
        (LauncherCommand::OpenSettings, None),
        (
            LauncherCommand::CheckForUpdate,
            Some("This is the newest version".to_owned()),
        ),
        (LauncherCommand::Quit, None),
    ] {
        let run = RunLauncherCommand { command };
        samples.request(Interface, run, LauncherCommandRan { message });
    }
}
