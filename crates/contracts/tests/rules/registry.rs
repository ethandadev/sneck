use sneck_contracts::action::{
    ActionHandlers, ActionSpec, Caller, Context, Input, InputSource, OfInput, Operation,
    OperationSpec, Outcome, Outgoing, ResolvedCall, Risk, SendsHost, Target, TargetKind, Trigger,
    Typed, calculate,
};
use sneck_contracts::names::{Destination, FieldName, OperationId};
use sneck_contracts::problem::Problem;
use sneck_contracts::value::{TextRange, Value};

const ENTRY: &str = r#"
number = 5
id = "send-a-word"
title = "Send a word"
does = "Sends one word to a dictionary"
enter = "Send"
icon = "send"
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
    let long = "x".repeat(21);
    let long_id = format!("id = \"{long}\"");
    let long_action = format!("id = \"{long}{long}\"");
    let huge = format!("max = {}", Value::LARGEST_INTEGER + 1);
    let count = "{ kind = \"integer\", min = 1, max = 6 }\ndefault = 1";
    for (old, new, fault) in [
        ("number = 5", "", "only a core action has no number"),
        ("[\"macos\", \"windows\"]", "[]", "no platform"),
        ("id = \"send-a-word\"", &long_action, "over 40"),
        ("id = \"remove\"", &long_id, "over 20"),
        ("\"Send a word\"", "\"\"", "title is empty"),
        ("\"Send a word\"", "\" Send a word\"", "spaces around"),
        (
            "\"Sends one word to a dictionary\"",
            "\"  \"",
            "does is empty",
        ),
        ("enter = \"Send\"", "enter = \"\"", "enter is empty"),
        (
            "enter = \"Send\"",
            "enter = { macos = \"Send\", windows = \"Send it off now\" }",
            "enter is over",
        ),
        ("icon = \"send\"", "icon = \"\"", "no name of a Lucide icon"),
        (
            "icon = \"send\"",
            "icon = \"send.svg\"",
            "no name of a Lucide icon",
        ),
        // Only one of the two systems has the mistake.
        (
            "\"Send a word\"",
            "{ macos = \"Send\", windows = \"Send; now\" }",
            "semicolon",
        ),
        (
            "\"Send a word\"",
            "{ macos = \"Send; now\", windows = \"Send\" }",
            "semicolon",
        ),
        ("reach = \"outside\"", "reach = \"none\"", "reach is None"),
        ("\"Looks a word up.\"", "\"  \"", "ai_description belongs"),
        (
            "ai = \"offered\"\nai_description = \"Looks a word up.\"",
            "unlisted = true",
            "cannot be unlisted",
        ),
        ("label = \"Word\"", "label = \" \"", "no label"),
        (
            "default = 1",
            "default = 1\noptional = true",
            "so it is not optional",
        ),
        ("min = 1", "min = 7", "nothing in it"),
        ("max = 6", &huge, "too large for JavaScript"),
        (
            "min = 1",
            "min = -9007199254740992",
            "too large for JavaScript",
        ),
        (
            count,
            "{ kind = \"choice\", options = [] }",
            "nothing to choose from",
        ),
        (
            count,
            "{ kind = \"choice\", options = [{ value = \" \", title = \"One\" }] }",
            "a choice without a value",
        ),
        (
            count,
            "{ kind = \"choice\", options = [{ value = \"one\", title = \"\" }] }",
            "no title to show for one",
        ),
        (
            count,
            "{ kind = \"choice\", options = [{ value = \"one\", title = \"One\" }, { value = \"one\", title = \"Two\" }] }",
            "two choices are called one",
        ),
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
            "timeout_ms = 1000",
            "timeout_ms = 3600001",
            "waiting for the person does not count",
        ),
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

/// The bar has no length only for something that does nothing.
#[test]
fn an_action_without_reach_only_shows_something() {
    let nothing = ENTRY
        .replacen("reach = \"outside\"", "reach = \"none\"", 1)
        .replacen(
            "sends_to = [{ host = \"example.com\", inputs = [\"word\"] }]",
            "",
            1,
        );
    assert_eq!(entry(&nothing).faults(), Vec::<String>::new());
    let changes = nothing.replacen("risk = \"read\"", "risk = \"change\"", 1);
    let faults = entry(&changes).faults();
    assert!(
        faults.iter().any(|text| text.contains("reach is None")),
        "{faults:?}"
    );

    let empty = &nothing[..nothing.find("[[operations]]").unwrap()];
    let faults = entry(&format!("{empty}\noperations = []")).faults();
    assert_eq!(faults, ["send-a-word: no operation"]);
}

/// A key that nobody knows would be dropped, and with it what it was meant to
/// say, such as what the operation reads.
#[test]
fn a_misspelled_key_in_the_catalog_is_an_error() {
    const FULL: &str = "[[operations.input]]\nname = \"kind\"\nlabel = \"Kind\"\n\
        accepts = { kind = \"choice\", options = [{ value = \"a\", title = \"A\" }] }\n\n\
        [[operations]]\nid = \"remove\"\n\
        permissions = [{ permission = \"accessibility\" }]\n\
        output = { text = true }\n\
        sends_to = [{ host = { of_input = \"link\" } }]";
    let full = ENTRY.replacen("[[operations]]\nid = \"remove\"", FULL, 1);
    entry(&full);
    let wrong = "wrong = \"x\"";
    for (old, new) in [
        ("group = \"text\"", format!("group = \"text\"\n{wrong}")),
        ("timeout_ms = 1000", format!("timeout_ms = 1000\n{wrong}")),
        ("label = \"Word\"", format!("label = \"Word\"\n{wrong}")),
        ("longest = 10", format!("longest = 10, {wrong}")),
        ("title = \"A\"", format!("title = \"A\", {wrong}")),
        (
            "inputs = [\"word\"]",
            format!("inputs = [\"word\"], {wrong}"),
        ),
        (
            "of_input = \"link\"",
            format!("of_input = \"link\", {wrong}"),
        ),
        (
            "permission = \"accessibility\"",
            format!("permission = \"accessibility\", {wrong}"),
        ),
        ("text = true", format!("text = true, {wrong}")),
    ] {
        assert!(full.contains(old), "{old}");
        let misspelled = full.replacen(old, &new, 1);
        assert!(toml::from_str::<ActionSpec>(&misspelled).is_err(), "{old}");
    }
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
            Input::default().with("word", vec!["", " \t"], InputSource::Assistant),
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

/// A form has one line for each entry, and a model writes a list.
#[test]
fn a_list_of_texts_is_tidy() {
    let kind = "{ kind = \"text\", longest = 10 }";
    let texts = "{ kind = \"texts\", most = 2 }";
    let operation = entry(&ENTRY.replacen(kind, texts, 1)).operations.remove(0);
    for given in [
        Value::from(" Ada\n\n\tBob  \n"),
        vec!["Ada", "Bob"].into(),
        vec![" Ada", "", "\tBob  ", " "].into(),
    ] {
        let input = Input::default().with("word", given, InputSource::Assistant);
        let accepted = operation.accept(input).unwrap();
        assert_eq!(accepted.texts("word").unwrap(), ["Ada", "Bob"]);
    }
}

/// `accept` puts a default in without a look at it.
#[test]
fn a_default_is_something() {
    let kind = "{ kind = \"text\", longest = 10 }";
    for (accepts, default, good) in [
        ("{ kind = \"text\" }", "\"\"", true),
        ("{ kind = \"texts\", most = 2 }", "[]", false),
        ("{ kind = \"texts\", most = 2 }", "[\"\", \" \"]", false),
        ("{ kind = \"texts\", most = 2 }", "[\"Ada\"]", true),
        ("{ kind = \"texts\", most = 2 }", "[\"Ada\", \"\"]", false),
        ("{ kind = \"texts\", most = 2 }", "[\" Ada\"]", false),
        ("{ kind = \"files\", most = 2 }", "[]", false),
        ("{ kind = \"files\", most = 2 }", "[\"/tmp\"]", true),
        (
            "{ kind = \"files\", most = 2 }",
            "[\"//evil.example/a\"]",
            false,
        ),
        ("{ kind = \"decimal\" }", "\"\"", false),
        ("{ kind = \"decimal\" }", "\"0.5\"", true),
        ("{ kind = \"decimal\" }", "\" 0.5\"", false),
    ] {
        let accepts = format!("{accepts}\ndefault = {default}");
        let spec = entry(&ENTRY.replacen(kind, &accepts, 1));
        let faults = spec.faults();
        assert_eq!(faults.is_empty(), good, "{accepts}: {faults:?}");
        if !good {
            assert!(faults[0].contains("the default"), "{faults:?}");
            continue;
        }
        let accepted = spec.operations[0].accept(Input::default()).unwrap();
        assert_eq!(accepted.sources["word"], InputSource::Default);
        assert!(accepted.has("word"));
    }
}

/// What one field takes. In a list one good entry is no pass for the next one.
#[test]
fn each_kind_of_field_takes_only_what_fits() {
    let long = |length: usize| "x".repeat(length);
    let path = |length: usize| format!("/{}", long(length - 1));
    let (longest_path, longest_text) = (32_768 * 3, 4096_usize);
    let list = |items: &[&str]| Value::from(items.to_vec());
    let choice = "{ kind = \"choice\", options = [{ value = \"a\", title = \"Apple\" }] }";
    let (text, texts) = (
        "{ kind = \"text\", longest = 10 }",
        "{ kind = \"texts\", most = 2 }",
    );
    let files = "{ kind = \"files\", most = 2 }";
    let count = "{ kind = \"integer\", min = 1, max = 9 }";
    let flag = "{ kind = \"flag\" }";
    for (accepts, value, good) in [
        (text, long(10).into(), true),
        (text, "\u{e9}\u{e9}\u{e9}\u{e9}\u{e9}".into(), true),
        (text, long(11).into(), false),
        // Ten letters and more than ten bytes.
        (text, "\u{e9}".repeat(10).into(), false),
        (text, 5_i64.into(), false),
        (text, list(&["a"]), false),
        (count, 1_i64.into(), true),
        (count, 9_i64.into(), true),
        (count, 0_i64.into(), false),
        (count, 10_i64.into(), false),
        (count, Value::Integer(-5), false),
        (count, "-5".into(), false),
        (count, true.into(), false),
        (flag, false.into(), true),
        (flag, "true".into(), false),
        (choice, "a".into(), true),
        (choice, "b".into(), false),
        (choice, "Apple".into(), false),
        (choice, 1_i64.into(), false),
        (files, list(&["/a", "/b"]), true),
        (files, list(&["/a", "//evil.example/b"]), false),
        (files, list(&["//evil.example/b", "/a"]), false),
        (files, list(&["/a", "b"]), false),
        (files, list(&["/a", "/b", "/c"]), false),
        (files, "/a".into(), false),
        (files, vec![path(longest_path)].into(), true),
        (
            files,
            vec!["/a".to_owned(), path(longest_path + 1)].into(),
            false,
        ),
        (texts, list(&["Ada", "Grace"]), true),
        (texts, list(&["Ada", "Grace", "Alan"]), false),
        (texts, vec![long(longest_text)].into(), true),
        (
            texts,
            vec!["Ada".to_owned(), long(longest_text + 1)].into(),
            false,
        ),
        (texts, Value::List(vec!["Ada".into(), 5_i64.into()]), false),
        (texts, 5_i64.into(), false),
    ] {
        let accepts = format!("accepts = {accepts}");
        let spec = entry(&ENTRY.replacen(&format!("accepts = {text}"), &accepts, 1));
        let input = Input::default().with("word", value.clone(), InputSource::Assistant);
        let accepted = spec.operations[0].accept(input);
        let shown: String = format!("{value:?}").chars().take(80).collect();
        assert_eq!(accepted.is_ok(), good, "{accepts} {shown}");
        if let Ok(accepted) = accepted {
            assert_eq!(accepted.values["word"], value);
        }
    }
}

/// A source without a value would name something on the card that is not there.
#[test]
fn a_source_without_a_value_is_dropped() {
    let mut input = Input::default()
        .with("word", "snail", InputSource::Typed)
        .with("note", "slow", InputSource::Clipboard);
    input.values.remove("note");
    let accepted = send().accept(input).unwrap();
    let sources: Vec<_> = accepted.sources.keys().map(FieldName::as_str).collect();
    assert_eq!(sources, ["count", "word"]);
    // An empty text is something, because the person may mean it.
    let input = Input::default().with("word", "", InputSource::Typed);
    assert_eq!(send().accept(input).unwrap().text("word"), Ok(""));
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
