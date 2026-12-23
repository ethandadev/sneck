use sneck_contracts::action::{
    ActionHandlers, ActionSpec, Caller, Context, Input, InputSource, OfInput, Operation,
    OperationSpec, Outcome, Outgoing, ReadSource, ResolvedCall, Risk, SendsHost, Target,
    TargetKind, Trigger, Typed, calculate,
};
use sneck_contracts::names::{Destination, FieldName, HostName, OperationId};
use sneck_contracts::problem::Problem;
use sneck_contracts::value::{TextRange, Value};

const ENTRY: &str = r#"
number = 5
id = "send-a-word"
title = "Send a word"
does = "Sends one word to a dictionary"
kind = "useful"
group = "text"
view = "form"
reach = "outside"
platforms = ["macos", "windows"]

[[operations]]
id = "send"
risk = "read"
sends_to = [{ host = "example.com", inputs = ["word"] }]
ai = "offered"
ai_description = "Looks a word up."
timeout_ms = 1000
state = "ready"
as_you_type = true

[[operations.input]]
name = "word"
label = "Word"
accepts = { kind = "text", longest = 10 }
fill_from = ["selection"]

[[operations.input]]
name = "count"
label = "Count"
accepts = { kind = "integer", min = 1, max = 6 }
default = 1

[[operations.input]]
name = "note"
label = "Note"
accepts = { kind = "text" }
optional = true

[[operations]]
id = "remove"
risk = "destroy"
timeout_ms = 1000
state = "planned"
"#;

fn entry(text: &str) -> ActionSpec {
    toml::from_str(text).unwrap()
}

fn send() -> OperationSpec {
    entry(ENTRY).operations.remove(0)
}

#[test]
fn a_good_entry_has_no_faults() {
    assert_eq!(entry(ENTRY).faults(), Vec::<String>::new());
}

#[test]
fn each_mistake_is_named() {
    for (old, new, fault) in [
        ("number = 5", "", "only a core action has no number"),
        ("\"Send a word\"", "\"Send a word; quickly\"", "semicolon"),
        (
            "\"Send a word\"",
            "\"Send a word to somebody far away now\"",
            "title is over 32",
        ),
        ("reach = \"outside\"", "reach = \"here\"", "reach is Here"),
        (
            "inputs = [\"word\"]",
            "inputs = [\"words\"]",
            "input that does not exist",
        ),
        (
            "name = \"count\"",
            "name = \"word\"",
            "two inputs share a name",
        ),
        ("default = 1", "default = 7", "the default does not fit"),
        ("id = \"send-a-word\"", "id = \"send.a.word\"", "has a dot"),
        (
            "host = \"example.com\"",
            "host = { of_input = \"note\" }",
            "takes its host from an input",
        ),
        (
            "sends_to = [",
            "sends_to = [{ host = \"example.com\" }, ",
            "names a host twice",
        ),
        (
            "ai = \"offered\"",
            "ai = \"offered\"\nunlisted = true",
            "cannot be offered to the AI",
        ),
        ("ai = \"offered\"", "ai = \"no\"", "ai_description belongs"),
        (
            "ai = \"offered\"",
            "ai = \"offered\"\nopens = [\"mail\", \"app\"]",
            "a step of a model opens only web and mail",
        ),
        (
            "ai = \"offered\"",
            "ai = \"offered\"\nopens = [\"mail\"]",
            "risk read cannot open",
        ),
        (
            "risk = \"destroy\"",
            "risk = \"destroy\"\nopens = [\"web\"]",
            "belongs in sends_to",
        ),
        (
            "id = \"remove\"",
            "id = \"send\"",
            "two operations are called send",
        ),
        (
            "risk = \"destroy\"",
            "risk = \"change\"\nas_you_type = true",
            "run as you type",
        ),
        ("timeout_ms = 1000", "timeout_ms = 0", "timeout_ms is 0"),
        (
            "group = \"text\"",
            "group = \"text\"\nundo = true",
            "undo needs",
        ),
    ] {
        assert!(ENTRY.contains(old), "{old}");
        let faults = entry(&ENTRY.replacen(old, new, 1)).faults();
        assert!(
            faults.iter().any(|text| text.contains(fault)),
            "{fault}: {faults:?}"
        );
    }
}

#[test]
fn an_unknown_key_in_the_catalog_is_an_error() {
    let misspelled = ENTRY.replacen("timeout_ms", "timeout", 1);
    assert!(toml::from_str::<ActionSpec>(&misspelled).is_err());
}

#[test]
fn code_and_catalog_have_to_match() {
    let nothing = |_: &Input, _: &Context| Ok(Outcome::default());
    let good = ActionHandlers::new("send-a-word").on("send", calculate(nothing));
    assert_eq!(good.faults(&entry(ENTRY)), Vec::<String>::new());
    let bad = ActionHandlers::new("send-word").on("sent", calculate(nothing));
    assert_eq!(
        bad.faults(&entry(ENTRY)),
        [
            "send-word was joined with send-a-word",
            "send-a-word: send is ready but has no code",
            "send-a-word: sent is not in the catalog",
        ]
    );
}

#[test]
fn input_is_filled_in_and_checked() {
    let word = |text: &str| Input::default().with("word", text, InputSource::Assistant);
    let input = send().accept(word("snail")).unwrap();
    assert_eq!(input.integer("count"), Ok(1));
    assert_eq!(input.sources["count"], InputSource::Default);
    assert!(!input.has("note"));

    let mut without_source = word("snail");
    without_source.sources.clear();
    for (wrong, field) in [
        (Input::default(), "word"),
        (word("much too long"), "word"),
        (
            Input::default().with("word", 5_i64, InputSource::Typed),
            "word",
        ),
        (
            word("snail").with("count", 7_i64, InputSource::Assistant),
            "count",
        ),
        (
            word("snail").with("path", "/", InputSource::Assistant),
            "path",
        ),
        (without_source, "word"),
    ] {
        let refused = send().accept(wrong);
        let Err(Problem::InvalidInput { field: found, .. }) = refused else {
            panic!("{field}: {refused:?}");
        };
        assert_eq!(found, Some(FieldName::new(field).unwrap()));
    }
}

#[test]
fn a_call_has_to_stay_within_its_entry() {
    let spec = entry(ENTRY);
    let operation = |id| Operation::of(&spec, &OperationId::fixed(id)).unwrap();
    let send = operation("send");
    let call = ResolvedCall {
        operation: send.name().clone(),
        risk: send.spec().risk,
        does: "Looks up snail".to_owned(),
        confirm: None,
        input: Input::default().with("word", "snail", InputSource::Typed),
        tool_input: None,
        reads: Vec::new(),
        targets: Vec::new(),
        sends: Vec::new(),
        notes: Vec::new(),
    };
    let words = |name| vec![FieldName::fixed(name)];
    let host = || HostName::fixed("example.com");
    let sending = call.clone().send(host(), words("word"));
    let check = |trigger, call: &ResolvedCall| {
        let checked = send.check(&Caller::Person, trigger, call.clone())?;
        assert_eq!(*checked, *call);
        Ok::<_, String>(())
    };
    assert_eq!(check(Trigger::Typing, &call), Ok(()));
    assert_eq!(check(Trigger::Enter, &sending), Ok(()));

    let target = || Target::new(TargetKind::File, "/tmp/a", "a");
    for (trigger, wrong, why) in [
        (Trigger::Typing, sending, "while the person is typing"),
        (
            Trigger::Enter,
            call.clone().send(host(), words("note")),
            "it sends note",
        ),
        (
            Trigger::Enter,
            call.clone().send(host(), Vec::new()),
            "it does not say that it sends word",
        ),
        (
            Trigger::Enter,
            call.clone()
                .send(HostName::fixed("example.org"), words("word")),
            "it sends to example.org",
        ),
        (
            Trigger::Enter,
            call.clone().read(ReadSource::Files, "A file"),
            "it reads Files",
        ),
        (
            Trigger::Enter,
            call.clone().target(target()).target(target()),
            "a twice",
        ),
    ] {
        let refused = check(trigger, &wrong).unwrap_err();
        assert!(refused.contains(why), "{refused}");
    }

    let remove = operation("remove");
    let check = |call: &ResolvedCall| {
        let checked = remove.check(&Caller::Person, Trigger::Enter, call.clone());
        checked.map(drop)
    };
    let mut unnamed = call;
    assert!(check(&unnamed).is_err());
    unnamed.operation = remove.name().clone();
    unnamed.risk = remove.spec().risk;
    let refused = check(&unnamed).unwrap_err();
    assert_eq!(refused, "it changes something without naming it");
    let refused = check(&unnamed.clone().target(target())).unwrap_err();
    assert_eq!(refused, "it destroys a without a fact about it");
    let mut named = unnamed.target(target().fact("bytes", 5_u32));
    assert_eq!(check(&named), Ok(()));
    named.risk = Risk::Change;
    let refused = check(&named).unwrap_err();
    assert_eq!(refused, "it names another operation or another risk");
}

#[test]
fn exact_numbers_are_text() {
    let decimal = ENTRY.replacen(
        "{ kind = \"text\", longest = 10 }",
        "{ kind = \"decimal\" }",
        1,
    );
    let spec = entry(&decimal).operations.remove(0);
    for (text, good) in [
        ("0", true),
        ("-12.50", true),
        ("0.1", true),
        ("", false),
        ("-", false),
        ("1.", false),
        (".5", false),
        ("1,5", false),
        ("1e3", false),
        ("1.2.3", false),
        ("\u{661}", false),
    ] {
        let input = Input::default().with("word", Value::from(text), InputSource::Typed);
        assert_eq!(spec.accept(input).is_ok(), good, "{text:?}");
    }
}

#[test]
fn a_form_gives_text_and_an_empty_one_is_left_out() {
    let send = send();
    let typed = |name, text: &str| {
        Input::default()
            .with("word", "snail", InputSource::Typed)
            .with(name, text, InputSource::Typed)
    };
    let count = |text| send.accept(typed("count", text));
    assert_eq!(count(" 5 ").unwrap().integer("count"), Ok(5));
    let left_out = count("").unwrap();
    assert_eq!(left_out.integer("count"), Ok(1));
    assert_eq!(left_out.sources["count"], InputSource::Default);
    for wrong in ["7", "five", "1.5"] {
        assert!(count(wrong).is_err(), "{wrong}");
    }

    let texts = "{ kind = \"text\", longest = 10 }";
    let names = ENTRY.replacen(texts, "{ kind = \"texts\", most = 2 }", 1);
    let names = entry(&names).operations.remove(0);
    let lines = |text: &str| names.accept(Input::default().with("word", text, InputSource::Typed));
    let two = lines("Ada\n\n Grace \n").unwrap();
    assert_eq!(two.texts("word").unwrap(), ["Ada", "Grace"]);
    assert!(lines("a\nb\nc").is_err());
}

/// Whoever takes the first one of a required list can count on it.
#[test]
fn a_list_without_entries_is_nothing_given() {
    let kind = "{ kind = \"text\", longest = 10 }";
    let missing = Problem::input("word", "This is missing");
    for list in ["texts", "files"] {
        let list = format!("{{ kind = \"{list}\", most = 2 }}");
        let mut operation = entry(&ENTRY.replacen(kind, &list, 1)).operations.remove(0);
        let nothing = [
            Input::default(),
            Input::default().with("word", "", InputSource::Typed),
            Input::default().with("word", " \n ", InputSource::Typed),
            Input::default().with("word", Vec::<String>::new(), InputSource::Assistant),
        ];
        for input in nothing.clone() {
            assert_eq!(operation.accept(input).unwrap_err(), missing, "{list}");
        }
        operation.input[0].optional = true;
        for input in nothing {
            let accepted = operation.accept(input).unwrap();
            assert!(!accepted.has("word") && !accepted.sources.contains_key("word"));
        }
    }
}

/// The host comes from the link in the input, so the entry names the input.
#[test]
fn a_host_can_be_the_one_a_link_leads_to() {
    let link = ENTRY
        .replacen(
            "host = \"example.com\"",
            "host = { of_input = \"word\" }",
            1,
        )
        .replacen("longest = 10", "longest = 100", 1);
    let spec = entry(&link);
    assert_eq!(spec.faults(), Vec::<String>::new());
    let open = &spec.operations[0];
    assert!(matches!(open.sends_to[0].host, SendsHost::OfInput(_)));
}

/// A link leads out of the computer, so its host has to be one that the entry
/// allows and the call names.
#[test]
fn a_link_leads_only_where_the_entry_and_the_call_say() {
    let mut spec = entry(ENTRY);
    spec.operations[0].risk = Risk::Change;
    let fixed = Operation::of(&spec, &OperationId::fixed("send")).unwrap();
    spec.operations[0].sends_to[0].host = SendsHost::OfInput(OfInput {
        of_input: FieldName::fixed("word"),
    });
    let of_input = Operation::of(&spec, &OperationId::fixed("send")).unwrap();
    let opens = |operation: &Operation, link: &str, to: &str| {
        let call = ResolvedCall {
            operation: operation.name().clone(),
            risk: Risk::Change,
            does: format!("Opens {link}"),
            confirm: None,
            input: Input::default().with("word", link, InputSource::Typed),
            tool_input: None,
            reads: Vec::new(),
            targets: vec![Target::new(TargetKind::Link, link, link)],
            sends: vec![Outgoing {
                to: Destination::new(to).unwrap(),
                inputs: vec![FieldName::fixed("word")],
            }],
            notes: Vec::new(),
        };
        let checked = operation.check(&Caller::Person, Trigger::Enter, call);
        checked.map(drop)
    };
    let (here, there) = ("https://example.com/?q=a", "https://evil.example/?q=a");
    assert_eq!(opens(&fixed, here, "example.com"), Ok(()));
    let refused = opens(&fixed, there, "example.com").unwrap_err();
    assert!(refused.contains("without saying where"), "{refused}");
    let refused = opens(&fixed, there, "evil.example").unwrap_err();
    assert!(refused.contains("not declared"), "{refused}");
    assert_eq!(opens(&of_input, there, "evil.example"), Ok(()));
    assert!(opens(&of_input, there, "example.com").is_err());
}

/// The search asks every action whether the typed text is meant for it.
#[test]
fn an_action_can_read_what_is_typed() {
    let nothing = |_: &Input, _: &Context| Ok(Outcome::default());
    let handlers = ActionHandlers::new("send-a-word")
        .on("send", calculate(nothing))
        .typed(|text| {
            let word = text.strip_prefix("word ")?;
            let start = 5;
            let end = start + word.encode_utf16().count() as u32;
            Some(Typed {
                operation: OperationId::fixed("send"),
                input: Input::default().with("word", word, InputSource::Typed),
                words: [(FieldName::fixed("word"), TextRange { start, end })].into(),
            })
        });
    let typed = handlers.typed.unwrap();
    assert!(typed("weather").is_none());
    let found = typed("word snail").unwrap();
    assert!(send().accept(found.input).is_ok());
}
