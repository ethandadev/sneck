use serde_json::json;
use sneck_contracts::message::common::{Cancel, Hello, Welcome};
use sneck_contracts::message::extension::view::{ExtensionToastChanged, ExtensionToastClosed};
use sneck_contracts::message::extension::window::{MessageGone, NextOpen, SayBriefly};
use sneck_contracts::message::interface::app::{LauncherCommand, RunLauncherCommand};
use sneck_contracts::message::interface::approval::{AnswerApproval, AnswerResult, ResultShown};
use sneck_contracts::message::interface::strip::{
    HIGHEST_STRIP, ShowStrip, StripGone, StripOffer, StripSize,
};
use sneck_contracts::message::interface::view::{PickFiles, RestartView, ToastClosed};
use sneck_contracts::message::{
    Channel, Frame, Message, Party, RequestId, length_prefix, read, read_length_prefix,
};
use sneck_contracts::names::ViewId;
use sneck_contracts::problem::Problem;
use sneck_contracts::value::Json;
use sneck_contracts::view::MOST_BUTTONS;

use crate::samples::parts;

#[test]
fn a_frame_is_plain_json_rpc() {
    let write = |frame: Frame| -> serde_json::Value {
        let bytes = frame.to_bytes(Channel::Extension).unwrap();
        assert_eq!(Frame::from_bytes(&bytes, Channel::Extension), Ok(frame));
        serde_json::from_slice(&bytes).unwrap()
    };
    let id = RequestId(7);
    assert_eq!(
        write(Frame::request(id, &Hello { protocol: 1 })),
        json!({"jsonrpc": "2.0", "id": 7, "method": "hello", "params": {"protocol": 1}})
    );
    assert_eq!(
        write(Frame::notice(&Cancel { id })),
        json!({"jsonrpc": "2.0", "method": "cancel", "params": {"id": 7}})
    );
    assert_eq!(
        write(Frame::reply::<Hello>(id, Ok(&Welcome { protocol: 1 }))),
        json!({"jsonrpc": "2.0", "id": 7, "result": {"protocol": 1}})
    );
    assert_eq!(
        write(Frame::reply::<Hello>(id, Err(Problem::Cancelled))),
        json!({"jsonrpc": "2.0", "id": 7, "error": {
            "code": -32001, "message": "This was stopped", "data": {"code": "cancelled"}
        }})
    );
}

#[test]
fn a_broken_frame_is_never_taken_for_another_kind() {
    for text in [
        r#"{"jsonrpc":"2.0","id":"7","method":"hello","params":{}}"#,
        r#"{"jsonrpc":"2.0","id":-7,"method":"hello","params":{}}"#,
        r#"{"jsonrpc":"1.0","id":7,"method":"hello","params":{}}"#,
        r#"{"jsonrpc":"2.0","id":7,"result":1,"error":{}}"#,
        r#"{"id":7,"method":"hello","params":{}}"#,
        r#"[]"#,
        "",
    ] {
        let read = Frame::from_bytes(text.as_bytes(), Channel::Interface);
        assert!(matches!(read, Err(Problem::BadMessage { .. })), "{text}");
    }
}

#[test]
fn only_the_approval_window_can_approve() {
    let answer = || Json(json!({"id": "a1", "choice": "run-and-show"}));
    let step = json!({"chat": "c1", "tool_call": "t1"});
    let shown = || Json(step.clone());
    let send = || Json(json!({"chat": "c1", "tool_call": "t1", "send": true}));
    for party in [
        Party::Launcher,
        Party::MainWindow,
        Party::SettingsWindow,
        Party::OverlayWindow,
        Party::StripWindow,
        Party::Extension,
        Party::Builder,
    ] {
        for refused in [
            read::<AnswerApproval>(party, answer()).map(drop),
            read::<ResultShown>(party, shown()).map(drop),
            read::<AnswerResult>(party, send()).map(drop),
        ] {
            assert!(
                matches!(refused, Err(Problem::BadMessage { .. })),
                "{party:?}"
            );
        }
    }
    let window = Party::ApprovalWindow;
    assert!(read::<AnswerApproval>(window, answer()).is_ok());
    assert!(read::<ResultShown>(window, shown()).is_ok());
    assert!(read::<AnswerResult>(window, send()).is_ok());
    // Without a word about it nothing is sent and nothing is kept.
    assert!(read::<AnswerResult>(window, shown()).is_err());
}

/// A press and a closed toast count only from the window that shows them.
#[test]
fn only_the_window_that_shows_a_message_reports_on_it() {
    assert_eq!(StripGone::SENDERS, [Party::StripWindow]);
    assert_eq!(StripSize::SENDERS, [Party::StripWindow]);
    assert_eq!(ToastClosed::SENDERS, [Party::MainWindow]);
    assert_eq!(PickFiles::SENDERS, [Party::MainWindow]);
    assert_eq!(RestartView::SENDERS, [Party::MainWindow]);
    assert_eq!(MessageGone::SENDERS, [Party::Launcher]);
    assert_eq!(ExtensionToastClosed::SENDERS, [Party::Launcher]);
}

/// Anything else that could send this could end Sneck, and any other word could
/// be taken for an action.
#[test]
fn only_two_windows_have_the_launchers_own_menu() {
    use Party::{MainWindow, SettingsWindow};
    assert_eq!(RunLauncherCommand::SENDERS, [MainWindow, SettingsWindow]);
    for channel in [Channel::Extension, Channel::Builder] {
        assert!(channel.method(RunLauncherCommand::METHOD).is_none());
    }
    let run = |command: &str| {
        let message = Json(json!({"command": command}));
        let read = read::<RunLauncherCommand>(MainWindow, message);
        read.map(|run| run.command)
    };
    for (word, command) in [
        ("open-settings", LauncherCommand::OpenSettings),
        ("check-for-update", LauncherCommand::CheckForUpdate),
        ("quit", LauncherCommand::Quit),
    ] {
        assert_eq!(run(word), Ok(command));
    }
    for other in ["", "Quit", "restart", "empty-trash", "flip-a-coin"] {
        let refused = run(other);
        assert!(
            matches!(refused, Err(Problem::BadMessage { .. })),
            "{other}"
        );
    }
}

/// Otherwise a long message of an extension could cover the screen.
#[test]
fn the_strip_has_a_highest_size() {
    for (needs, gets) in [
        (48, 48),
        (HIGHEST_STRIP, HIGHEST_STRIP),
        (HIGHEST_STRIP + 1, HIGHEST_STRIP),
        (u32::MAX, HIGHEST_STRIP),
    ] {
        assert_eq!(StripSize { height: needs }.allowed(), gets);
    }
}

#[test]
fn too_much_is_refused_before_it_is_read() {
    for channel in Channel::ALL {
        let limit = channel.limit();
        let refused = Problem::TooLarge { limit };
        let most = limit as usize;
        let prefix = length_prefix(most, channel).unwrap();
        assert_eq!(read_length_prefix(prefix, channel), Ok(most));
        assert_eq!(length_prefix(most + 1, channel), Err(refused.clone()));
        let over = (limit + 1).to_be_bytes();
        assert_eq!(read_length_prefix(over, channel), Err(refused.clone()));
        let text = vec![b' '; most + 1];
        assert_eq!(Frame::from_bytes(&text, channel), Err(refused));
    }
    assert_eq!(length_prefix(258, Channel::Builder), Ok([0, 0, 1, 2]));
}

#[test]
fn every_method_has_its_own_name_on_its_channel() {
    for channel in Channel::ALL {
        let mut names: Vec<_> = channel.methods().map(|method| method.name).collect();
        let count = names.len();
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), count, "{channel:?}");
        assert!(channel.methods().all(|method| !method.senders.is_empty()));
        assert!(channel.method("search.nothing").is_none());
    }
}

/// There is room for two, so a third one must not get lost without a word.
#[test]
fn a_third_button_is_refused() {
    fn accepts<M: Message>(message: &M, buttons: &str) {
        let json = |count: usize| {
            let mut json = serde_json::to_value(message).unwrap();
            let list = json.pointer_mut(buttons).unwrap();
            let button = list[0].clone();
            *list = vec![button; count].into();
            Json(json)
        };
        for count in 0..=MOST_BUTTONS {
            assert!(read::<M>(M::SENDERS[0], json(count)).is_ok(), "{count}");
        }
        let refused = read::<M>(M::SENDERS[0], json(MOST_BUTTONS + 1));
        assert!(
            matches!(refused, Err(Problem::BadMessage { .. })),
            "{buttons}"
        );
    }
    let on_strip = || vec![parts::strip_button()];
    accepts(
        &SayBriefly {
            text: "Copied".to_owned(),
            number: 1,
            buttons: on_strip(),
            clears_search: false,
            next_open: NextOpen::Usual,
        },
        "/buttons",
    );
    accepts(
        &ShowStrip {
            message: "Copied".to_owned(),
            undo: None,
            offer: Some(StripOffer {
                view: ViewId::fixed("v1"),
                number: 1,
                buttons: on_strip(),
            }),
        },
        "/offer/buttons",
    );
    let toast = Some(parts::toast());
    accepts(
        &ExtensionToastChanged { number: 1, toast },
        "/toast/buttons",
    );
}
