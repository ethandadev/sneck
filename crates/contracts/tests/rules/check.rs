//! What `Operation::check` refuses. In most lines only the second of two things
//! is wrong, because a check that looks at the first one alone is easy to write.

use std::time::Duration;

use serde_json::json;
use sneck_contracts::action::{
    ActionSpec, Caller, Input, InputSource, Operation, ReadSource, ResolvedCall, Risk, Target,
    TargetKind, Trigger,
};
use sneck_contracts::names::{
    ActionId, ConversationId, ExtensionId, FieldName, HostName, OperationId, ToolCallId,
};
use sneck_contracts::value::Json;

const ENTRY: &str = r#"
number = 5
id = "words"
title = "Words"
does = "Does things with words"
enter = "Do it"
icon = "circle"
kind = "useful"
group = "text"
view = "form"
reach = "outside"
platforms = ["macos", "windows"]

[[operations]]
id = "look"
risk = "read"
reads = ["selection", "files"]
sends_to = [{ host = "example.com", inputs = ["word", "note"] }]
ai = "offered"
ai_description = "Looks a word up."
timeout_ms = 1500
state = "ready"
as_you_type = true

[[operations.input]]
name = "word"
label = "Word"
accepts = { kind = "text" }

[[operations.input]]
name = "note"
label = "Note"
accepts = { kind = "text" }

[[operations.input]]
name = "count"
label = "Count"
accepts = { kind = "integer", min = 1, max = 6 }

[[operations]]
id = "post"
risk = "change"
sends_to = [
    { host = "api.example.com", inputs = ["word", "note"] },
    { host = "cdn.example.com" },
]
opens = ["mail"]
ai = "offered"
ai_description = "Posts a word."
timeout_ms = 1000
state = "ready"

[[operations.input]]
name = "word"
label = "Word"
accepts = { kind = "text" }

[[operations.input]]
name = "note"
label = "Note"
accepts = { kind = "text" }

[[operations]]
id = "remove"
risk = "destroy"
timeout_ms = 1000
state = "ready"
"#;

fn operation(id: &'static str) -> Operation {
    let spec: ActionSpec = toml::from_str(ENTRY).unwrap();
    assert_eq!(spec.faults(), Vec::<String>::new());
    Operation::of(&spec, &OperationId::fixed(id)).unwrap()
}

fn model() -> Caller {
    Caller::Assistant {
        conversation: ConversationId::fixed("chat"),
        tool_call: ToolCallId::fixed("one"),
    }
}

/// With both words filled in and nothing sent.
fn call_of(operation: &Operation) -> ResolvedCall {
    ResolvedCall {
        operation: operation.name().clone(),
        risk: operation.spec().risk,
        does: "Does it".to_owned(),
        confirm: None,
        input: Input::default()
            .with("word", "snail", InputSource::Typed)
            .with("note", "slow", InputSource::Typed),
        tool_input: None,
        reads: Vec::new(),
        targets: Vec::new(),
        sends: Vec::new(),
        notes: Vec::new(),
    }
}

fn file(path: &str) -> Target {
    let name = path.rsplit('/').next().unwrap();
    Target::new(TargetKind::File, path, name)
}

fn link(link: &str) -> Target {
    Target::new(TargetKind::Link, link, link)
}

fn host(name: &'static str) -> HostName {
    HostName::fixed(name)
}

fn inputs(names: &[&'static str]) -> Vec<FieldName> {
    names.iter().map(|&name| FieldName::fixed(name)).collect()
}

/// Without a reason the call is fine.
type Line = (ResolvedCall, Option<&'static str>);

fn hold(operation: &Operation, caller: &Caller, trigger: Trigger, lines: Vec<Line>) {
    for (call, why) in lines {
        let checked = operation.check(caller, trigger, call.clone());
        match (checked, why) {
            (Ok(checked), None) => assert_eq!(*checked, call),
            (Err(refused), Some(why)) => assert!(refused.contains(why), "{why}: {refused}"),
            (checked, _) => panic!("{why:?}: {checked:?}"),
        }
    }
}

#[test]
fn a_call_belongs_to_its_operation() {
    let (look, post) = (operation("look"), operation("post"));
    let other_risk = ResolvedCall {
        risk: Risk::Change,
        ..call_of(&look)
    };
    let why = Some("another operation or another risk");
    let lines = vec![
        (call_of(&look), None),
        (call_of(&post), why),
        (other_risk, why),
    ];
    hold(&look, &Caller::Person, Trigger::Enter, lines);

    let remove = operation("remove");
    let removes = || call_of(&remove).target(file("/tmp/a").fact("bytes", 1_u32));
    let why = Some("not offered to the AI");
    hold(&remove, &model(), Trigger::Enter, vec![(removes(), why)]);
    let lines = vec![(removes(), None)];
    hold(&remove, &Caller::Person, Trigger::Enter, lines);
    assert_eq!(look.spec().timeout(), Duration::from_millis(1500));
}

#[test]
fn nothing_leaves_while_the_person_is_typing() {
    let look = operation("look");
    let sends = call_of(&look).send(host("example.com"), inputs(&["word", "note"]));
    let person = Caller::Person;
    hold(&look, &person, Trigger::Enter, vec![(sends.clone(), None)]);
    let lines = vec![
        (call_of(&look), None),
        (sends, Some("while the person is typing")),
        (
            // It would open something that nobody sees.
            call_of(&look).target(file("/tmp/a.webloc").opened()),
            Some("while the person is typing"),
        ),
    ];
    hold(&look, &person, Trigger::Typing, lines);

    let remove = operation("remove");
    let removes = call_of(&remove).target(file("/tmp/a").fact("bytes", 1_u32));
    let why = Some("does not run while the person is typing");
    hold(&remove, &person, Trigger::Typing, vec![(removes, why)]);
}

#[test]
fn what_leaves_is_declared_and_said() {
    let post = operation("post");
    let call = || call_of(&post).target(file("/tmp/a"));
    let api = || call().send(host("api.example.com"), inputs(&["word", "note"]));
    let mut without_note = call_of(&post).target(file("/tmp/a"));
    without_note.input.values.remove("note");
    let word = |to| call().send(host(to), inputs(&["word", "note"]));
    let lines = vec![
        (api(), None),
        (api().send(host("cdn.example.com"), Vec::new()), None),
        (
            without_note
                .clone()
                .send(host("api.example.com"), inputs(&["word"])),
            None,
        ),
        (
            without_note.send(host("api.example.com"), inputs(&["word", "note"])),
            Some("it sends note, which is empty"),
        ),
        (
            api().send(host("example.org"), Vec::new()),
            Some("example.org, which is not declared"),
        ),
        (
            api().send(host("cdn.example.com"), inputs(&["word"])),
            Some("it sends word, which is not declared"),
        ),
        (
            word("api.example.com.evil.example"),
            Some("evil.example, which is not declared"),
        ),
        (word("example.com"), Some("which is not declared")),
        (word("evil-api.example.com"), Some("which is not declared")),
        (
            call().send(host("api.example.com"), inputs(&["word"])),
            Some("does not say that it sends note"),
        ),
        (
            call().send(host("api.example.com"), inputs(&["note"])),
            Some("does not say that it sends word"),
        ),
        (
            call().send(host("api.example.com"), Vec::new()),
            Some("does not say that it sends"),
        ),
        (call().target(link("mailto:ann@example.com")), None),
        (
            call().target(link("https://api.example.com/a")),
            Some("without saying where that leads"),
        ),
        (
            call()
                .target(link("mailto:ann@example.com"))
                .target(link("things:add")),
            Some("without saying where that leads"),
        ),
        (
            call()
                .target(link("mailto:ann@example.com"))
                .target(link("javascript:alert(1)")),
            Some("which nobody may open"),
        ),
    ];
    hold(&post, &Caller::Person, Trigger::Enter, lines.clone());
    hold(&post, &model(), Trigger::Enter, lines);

    // Every input that goes there counts, also a number.
    let look = operation("look");
    let mut counts = call_of(&look).send(host("example.com"), inputs(&["word", "note", "count"]));
    let count = Input::default().with("count", 5_i64, InputSource::Typed);
    counts.input.values.extend(count.values);
    let why = Some("it sends count, which is not declared");
    hold(&look, &Caller::Person, Trigger::Enter, vec![(counts, why)]);
}

#[test]
fn what_is_read_and_touched_is_declared_and_named() {
    let look = operation("look");
    let reads = |from| {
        let call = call_of(&look).read(ReadSource::Selection, "The selected text");
        call.read(from, "The same again")
    };
    let why = Some("it reads Clipboard, which is not declared");
    let lines = vec![
        (reads(ReadSource::Files), None),
        // Who may look inside files may know their names.
        (reads(ReadSource::FileNames), None),
        (reads(ReadSource::Clipboard), why),
    ];
    hold(&look, &Caller::Person, Trigger::Enter, lines);

    let post = operation("post");
    let call = || call_of(&post).target(file("/tmp/a"));
    let lines = vec![
        (call_of(&post), Some("changes something without naming it")),
        (call(), None),
        (call().target(file("/tmp/b")), None),
        // The same id is another thing if it is of another kind.
        (
            call().target(Target::new(TargetKind::Folder, "/tmp/a", "a")),
            None,
        ),
        (
            call().target(file("/tmp/b")).target(file("/tmp/a")),
            Some("it names a twice"),
        ),
    ];
    hold(&post, &Caller::Person, Trigger::Enter, lines);

    let remove = operation("remove");
    let known = || call_of(&remove).target(file("/tmp/a").fact("bytes", 1_u32));
    let lines = vec![
        (known(), None),
        (
            call_of(&remove),
            Some("changes something without naming it"),
        ),
        (
            known().target(file("/tmp/b")),
            Some("it destroys b without a fact about it"),
        ),
    ];
    hold(&remove, &Caller::Person, Trigger::Enter, lines);
}

/// The card shows these words and nothing else tells the person what happens.
#[test]
fn no_card_is_without_words() {
    let (look, post) = (operation("look"), operation("post"));
    let calls = |operation: &Operation| {
        let known = call_of(operation).target(file("/tmp/a"));
        known.read(ReadSource::Selection, "The selected text")
    };
    let mut nameless = calls(&look).target(file("/tmp/b"));
    nameless.targets[1].name = " ".to_owned();
    let lines = vec![
        (calls(&look).confirm("Really?"), None),
        (
            calls(&look).read(ReadSource::Files, "\t"),
            Some("it reads Files without saying what"),
        ),
        (nameless, Some("it names /tmp/b without a name to show")),
        (calls(&look).confirm(""), Some("it asks an empty question")),
    ];
    hold(&look, &Caller::Person, Trigger::Enter, lines.clone());
    hold(&look, &model(), Trigger::Enter, lines);

    let why = Some("it does not say what it does");
    // A question is a card too, whoever asks and whatever it does.
    let asked = vec![(calls(&look).confirm("Really?").does(" "), why)];
    hold(&look, &Caller::Person, Trigger::Enter, asked);
    for silent in ["", " \n"] {
        // The person looks at the result and at no card.
        let line = |why| vec![(calls(&look).does(silent), why)];
        hold(&look, &Caller::Person, Trigger::Enter, line(None));
        hold(&look, &model(), Trigger::Enter, line(why));
        let changes = call_of(&post).target(file("/tmp/a")).does(silent);
        for caller in [Caller::Person, model()] {
            hold(&post, &caller, Trigger::Enter, vec![(changes.clone(), why)]);
        }
    }

    // A window without a title and a file called " " are still named.
    assert_eq!(Target::new(TargetKind::Window, "17", "").name, "17");
    assert_eq!(Target::new(TargetKind::File, "/tmp/ ", " ").name, "/tmp/ ");
}

#[test]
fn a_tool_gets_what_was_approved_and_names_its_extension() {
    let extension = || ExtensionId::fixed("http.cat");
    let spec = operation("post").spec().clone();
    let tool = Operation::tool(extension(), ActionId::fixed("post"), spec.clone());
    let own = |id: &str| Target::new(TargetKind::Extension, id, "HTTP Cat").fact("commit", "4ed4");
    let call = |input: serde_json::Value, target: Target| {
        let call = ResolvedCall {
            input: Input::default(),
            tool_input: Some(Json(input)),
            ..call_of(&tool)
        };
        call.target(target)
    };
    let sent = || json!({ "a": [1, -9_007_199_254_740_991_i64] });
    let good = || call(sent(), own("http.cat"));
    let changed = Some("could reach the extension changed");
    let unnamed = Some("does not name its own extension with its commit");
    let lines = vec![
        (good(), None),
        (good().target(file("/tmp/a")), None),
        (
            call(
                json!({ "a": [1, 9_007_199_254_740_992_i64] }),
                own("http.cat"),
            ),
            changed,
        ),
        (
            call(json!({ "a": -9_007_199_254_740_992_i64 }), own("http.cat")),
            changed,
        ),
        (call(json!(u64::MAX), own("http.cat")), changed),
        (
            ResolvedCall {
                input: call_of(&tool).input,
                ..good()
            },
            changed,
        ),
        (
            ResolvedCall {
                tool_input: None,
                ..good()
            },
            Some("only a tool of an extension has a tool input"),
        ),
        (call(sent(), file("/tmp/a")), unnamed),
        (call(sent(), own("http.dog")), unnamed),
        (good().target(own("http.dog")), unnamed),
        (
            call(
                sent(),
                Target::new(TargetKind::Extension, "http.cat", "HTTP Cat"),
            ),
            unnamed,
        ),
        (call(sent(), own("http.cat").fact("commit", "")), unnamed),
    ];
    hold(&tool, &model(), Trigger::Enter, lines);

    // The same tool of another extension.
    let other = Operation::tool(
        ExtensionId::fixed("http.dog"),
        ActionId::fixed("post"),
        spec,
    );
    let why = Some("another operation");
    hold(&other, &model(), Trigger::Enter, vec![(good(), why)]);

    let post = operation("post");
    let built_in = ResolvedCall {
        tool_input: Some(Json(json!({}))),
        ..call_of(&post).target(file("/tmp/a"))
    };
    let why = Some("only a tool of an extension has a tool input");
    hold(
        &post,
        &Caller::Person,
        Trigger::Enter,
        vec![(built_in, why)],
    );
}
