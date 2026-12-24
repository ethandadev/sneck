//! One mistake after another, each in a registry that is fine otherwise.

use sneck_contracts::action::Outcome;
use sneck_contracts::action::{
    ActionHandlers, ActionKind, ActionSpec, AiUse, FieldKind, FillFrom, Group, InputField,
    LauncherWindow, LinkKind, OfInput, OperationSpec, Reach, ReadSource, Risk, SendsHost, SendsTo,
    State, ViewKind, calculate,
};
use sneck_contracts::names::{ActionId, FieldName, HostName};
use sneck_contracts::system::{PerSystem, System};

use crate::rules::{Milestone, Registry};

/// The mistake has to be found, and by the rule that is meant for it.
#[track_caller]
fn finds(fault: &str, mistake: impl FnOnce(&mut Registry)) {
    let mut registry = Registry::real();
    mistake(&mut registry);
    let faults = registry.faults();
    let is_found = faults.iter().any(|found| found.contains(fault));
    assert!(is_found, "nothing says \"{fault}\" in {faults:#?}");
}

fn same(text: &str) -> PerSystem<String> {
    PerSystem::Same(text.to_owned())
}

fn operation<'a>(all: &'a mut Registry, number: u16, id: &str) -> &'a mut OperationSpec {
    let mut operations = all.action(number).operations.iter_mut();
    let found = operations.find(|operation| operation.id.as_str() == id);
    found.unwrap_or_else(|| panic!("{number} has no {id}"))
}

fn does_nothing() -> impl sneck_contracts::action::Handler {
    calculate(|_, _| Ok(Outcome::default()))
}

#[test]
fn numbers() {
    finds("the catalog has 99 actions", |all| _ = all.specs.pop());
    finds("the catalog has 101 actions", |all| {
        let last = all.specs[99].clone();
        all.specs.push(last);
    });
    finds("roll-dice is not at the place of its number", |all| {
        all.action(72).number = Some(71);
    });
    finds("flip-a-coin is not at the place of its number", |all| {
        all.specs.swap(70, 71);
    });
    finds("71 actions are Useful", |all| {
        all.action(71).kind = ActionKind::Useful;
    });
    finds("29 actions are Funny", |all| {
        all.action(71).kind = ActionKind::Useful;
    });
}

#[test]
fn names() {
    finds("two actions have the id sort-lines", |all| {
        all.action(5).id = ActionId::fixed("sort-lines");
    });
    finds("two actions are called sort lines on Windows", |all| {
        all.action(5).title = same("Sort Lines");
    });
    // The same title on one of the two systems only.
    finds("two actions are called restart finder on macOS", |all| {
        all.action(33).title = PerSystem::Each {
            macos: "Restart Finder".to_owned(),
            windows: "Empty the Recycle Bin".to_owned(),
        };
    });
    finds("does not run on both systems", |all| {
        all.action(27).platforms = vec![System::Macos];
    });
    for wrong in [
        same("Empty it"),
        PerSystem::Each {
            macos: "Empty the Recycle Bin".to_owned(),
            windows: "Empty the Trash".to_owned(),
        },
    ] {
        finds("33 empty-the-trash-or-recycle-bin: its title", |all| {
            all.action(33).title = wrong
        });
    }
}

/// The words on a button or in a list, and what happens then.
#[test]
fn words_that_say_something_else() {
    finds("27 lock-the-screen: its title is not", |all| {
        let sleep = all.action(28).title.clone();
        let lock = std::mem::replace(&mut all.action(27).title, sleep);
        all.action(28).title = lock;
    });
    finds("describes it in other words", |all| {
        all.action(33).does = same("You can bring everything back later");
    });
    finds("only operations.txt has \"quit \"Quit this app\"", |all| {
        let force = operation(all, 35, "force-quit").title.take();
        let quit = std::mem::replace(&mut operation(all, 35, "quit").title, force);
        operation(all, 35, "force-quit").title = quit;
    });
    finds("another button has the words of eject-all", |all| {
        operation(all, 34, "eject-all").title = Some(same("Eject this drive"));
    });
    finds("change/style calls upper Lower case", |all| {
        let style = &mut all.action(1).operations[0].input[1];
        let FieldKind::Choice { options } = &mut style.accepts else {
            panic!("it is a choice");
        };
        options[0].title = "Lower case".to_owned();
    });
    finds("change/style has two choices called Lower case", |all| {
        let style = &mut all.action(1).operations[0].input[1];
        let FieldKind::Choice { options } = &mut style.accepts else {
            panic!("it is a choice");
        };
        options[2].title = "Lower case".to_owned();
    });
}

#[test]
fn lengths() {
    let title = "x".repeat(33);
    finds("title is over 32 characters", |all| {
        all.action(1).title = same(&title);
    });
    finds("title is over 32 characters", |all| {
        all.action(33).title = PerSystem::Each {
            macos: "Empty the Trash".to_owned(),
            windows: title.clone(),
        };
    });
    finds("the title of stop is over 32 characters", |all| {
        all.action(24).operations[1].title = Some(same(&title));
    });
    finds("does is over 80 characters", |all| {
        all.action(1).does = same(&"x".repeat(81));
    });
    finds(
        "the AI description of change is over 80 characters",
        |all| {
            all.action(1).operations[0].ai_description = Some("x".repeat(81));
        },
    );
    finds("stop needs a title for its button", |all| {
        all.action(24).operations[1].title = None;
    });
}

/// In each place where a person or a model reads something.
#[test]
fn copy() {
    // em-dash-ok: these are the characters that the rule refuses.
    let texts = ["has a long dash", "a \u{2014} b", "a \u{2013} b"];
    for text in &texts[1..] {
        finds(&format!("/title {}", texts[0]), |all| {
            all.action(1).title = same(text)
        });
        finds(&format!("/does/windows {}", texts[0]), |all| {
            all.action(1).does = PerSystem::Each {
                macos: "Fine".to_owned(),
                windows: (*text).to_owned(),
            };
        });
    }
    finds("/keywords/0 has a semicolon", |all| {
        all.action(1).keywords[0] = "upper; lower".to_owned();
    });
    finds(
        "/operations/0/ai_description has the UK spelling colour",
        |all| {
            all.action(20).operations[0].ai_description = Some("Shows a colour.".to_owned());
        },
    );
    finds(
        "/operations/0/input/0/label has the UK spelling Organise",
        |all| {
            all.action(1).operations[0].input[0].label = "Organise".to_owned();
        },
    );
    finds("/operations/0/input/0/about names Zalgo", |all| {
        all.action(95).operations[0].input[0].about = Some("Zalgo text".to_owned());
    });
    finds("/operations/1/title names Magic 8", |all| {
        all.action(24).operations[1].title = Some(same("Ask the MAGIC-8 ball"));
    });
    finds("/credits/0 names Diceware", |all| {
        all.action(69).credits[0] = "Diceware words".to_owned();
    });
}

/// The check reads what the file means and not how it is written.
#[test]
fn copy_in_the_file() {
    let real = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/catalog.toml"));
    let real = real.unwrap();
    let with = |new: &str| {
        let text = real.replacen("title = \"Change case\"", new, 1);
        assert_ne!(text, real);
        sneck_actions::catalog(&text)
    };
    // em-dash-ok: TOML turns this into the character that the rule refuses.
    let hidden = with("title = \"Change\\u2014case\"").unwrap();
    finds("1 change-case: /title has a long dash", |all| {
        all.specs = hidden
    });
    let error = with("title = \"Change case\"\nnotes = \"Only for us\"").err();
    assert!(error.unwrap().to_string().contains("unknown field `notes`"));
}

#[test]
fn uk_spelling() {
    let refused = "colour Favourites neighbour behaviour armoury organise recognised \
        customisation analyse centre kilometres centred cancelled travelling labelled modelling \
        licence catalogue grey programme whilst fulfil unlabelled calibre judgements defences \
        enrolment artefacts";
    for word in refused.split_whitespace() {
        assert!(!crate::words::faults(word).is_empty(), "{word}");
    }
    let fine = "color four hours your source course journal exercise otherwise advertised raised \
        rising noise precise analysis meter parameter center filling called selling spelled \
        controlled license catalog gray program dialogue promise wise";
    for word in fine.split_whitespace() {
        assert_eq!(crate::words::faults(word), Vec::<String>::new());
    }
}

#[test]
fn banned_names() {
    let refused = "Pomodoro timer|Magic 8 Ball|magic eight ball|a TypeRacer|zalgo|Spongebob|Dice ware|\
        What the commit|raycast|Vicinae|Open Ray|SuperCmd|Power Toys";
    for name in refused.split('|') {
        let faults = crate::words::faults(name);
        assert!(
            faults.iter().any(|fault| fault.starts_with("names ")),
            "{name}"
        );
    }
}

#[test]
fn keywords() {
    finds("fewer than three keywords", |all| {
        all.action(1).keywords.truncate(2)
    });
    finds("the keyword order is there twice", |all| {
        all.action(4).keywords.push("order".to_owned());
    });
    finds("the keyword JSON has capitals", |all| {
        all.action(25).keywords[0] = "JSON".to_owned();
    });
    finds("the keyword lines is in the title", |all| {
        all.action(4).keywords[0] = "lines".to_owned();
    });
}

#[test]
fn plans_and_milestones() {
    finds("99 change-case", |all| {
        all.action(1).number = Some(99);
    });
    finds("1 change-case: its file in spec/ has another id", |all| {
        all.plans.get_mut(&1).unwrap().id = "change-cases".to_owned();
    });
    finds("1 change-case: its file in spec/ has another id", |all| {
        all.action(1).group = Group::Silly;
    });
    finds("1 change-case: it has no file in spec/", |all| {
        all.plans.remove(&1);
    });
    // The numbers of actions for each milestone stay the same here.
    finds("61 convert-units: it is due in milestone First", |all| {
        all.plans.get_mut(&61).unwrap().milestone = Milestone::SecondA;
        all.plans.get_mut(&62).unwrap().milestone = Milestone::First;
    });
}

#[test]
fn ready_operations() {
    let handlers = || ActionHandlers::new("hash-text-or-a-file").on("hash-file", does_nothing());
    let mut fine = Registry::real();
    fine.action(16).operations[1].state = State::Ready;
    fine.handlers[15] = handlers();
    assert_eq!(fine.faults(), Vec::<String>::new());

    finds("hash-file is ready but has no code", |all| {
        all.action(16).operations[1].state = State::Ready;
    });
    finds("hash-files is not in the catalog", |all| {
        all.handlers[15] = handlers().on("hash-files", does_nothing());
    });
    finds(
        "16 hash-text-or-a-file: nothing returns its handlers",
        |all| {
            all.handlers.remove(15);
        },
    );
    finds("there is no src/a016_hash_text_or_a_file.rs", |all| {
        all.sources.remove("a016_hash_text_or_a_file.rs");
    });
}

/// `tests/past_the_guard.rs` does the same for what clippy finds.
#[test]
fn code_that_clippy_does_not_see() {
    let codes = [
        "#[cfg(target_os = \"macos\")]\nmod keys;",
        "#[cfg(any(windows, target_vendor = \"apple\"))]",
        "#[cfg(not(test))]\nmod real;",
        "#[cfg(test)]\nuse std::fs;",
        "#[cfg(test)]\nreturn Ok(Outcome::default());",
        "if cfg!(windows) {",
        "if cfg!(test) {",
        "if cfg!(debug_assertions) {",
        "use core::cfg as when;",
        "cfg_select! { unix => {} _ => {} }",
        "#[cfg_attr(windows, path = \"windows.rs\")]\nmod keys;",
        "#[path = \"../../hidden.rs\"]\nmod keys;",
        "include!(\"../../hidden.rs\");",
        "if std::env::consts::OS == \"macos\" {",
        "use std::env::consts as system;",
        "use std::{env::consts, fmt};",
        "path.split(std::path::MAIN_SEPARATOR)",
        "use std::path::MAIN_SEPARATOR_STR as slash;",
        "text.parse::<jiff::ZonedDateTime>()",
        "let at: ZonedDateTime = text\n    .parse()\n    .unwrap();",
        "ZonedDateTime::from_str(text)",
        "<ZonedDateTime as FromStr>::from_str(text)",
    ];
    for code in codes {
        for file in ["a027_lock_the_screen.rs", "logic/a043/names.rs", "lib.rs"] {
            finds(&format!("{file} hides code from the checks"), |all| {
                let source = all.sources.entry(file.to_owned()).or_default();
                source.push_str(code);
            });
        }
    }
    finds("lib.rs does not forbid what clippy.toml refuses", |all| {
        let source = all.sources.get_mut("lib.rs").unwrap();
        *source = source.replace("forbid(clippy", "deny(clippy");
    });
    // Another file with these lines is not lib.rs.
    finds("logic/mod.rs hides code from the checks", |all| {
        let line =
            "#![cfg_attr(test, allow(clippy::disallowed_methods, clippy::disallowed_types))]";
        all.sources
            .insert("logic/mod.rs".to_owned(), line.to_owned());
    });

    let mut fine = Registry::real();
    for code in [
        "#[cfg(test)]\nmod tests {",
        "#[cfg(test)]\npub(crate) mod make_cities;",
        "use std::f64::consts::PI;",
        "fn day(now: &ZonedDateTime, text: &str) -> Option<i8> {\n    text.parse().ok()",
        "include_str!(\"words.txt\")",
    ] {
        let source = fine.sources.entry("logic/a002.rs".to_owned());
        source.or_default().push_str(code);
    }
    assert_eq!(fine.faults(), Vec::<String>::new());
}

/// Each operation without its line, and a line without its operation.
#[test]
fn operations_that_vanish_or_appear() {
    for (number, id) in [
        (26, "stop"),
        (35, "force-quit"),
        (51, "list"),
        (65, "undo-save"),
    ] {
        finds(&format!("only operations.txt has \"{id} "), |all| {
            all.action(number)
                .operations
                .retain(|one| one.id.as_str() != id);
        });
    }
    finds("only the catalog has \"lap ", |all| {
        let lap = operation(all, 52, "lap").clone();
        all.action(53).operations.push(lap);
    });
    // Enter would reset it.
    finds(
        "52 start-a-stopwatch: its lines have another order",
        |all| {
            all.action(52).operations.rotate_right(2);
        },
    );
}

/// Whatever one of them may do, `operations.txt` says it.
#[test]
fn rights() {
    type Change = fn(&mut OperationSpec);
    let changes: &[(u16, &str, Change)] = &[
        (33, "empty", |it| it.risk = Risk::Change),
        (35, "quit", |it| it.risk = Risk::Read),
        (71, "flip", |it| it.risk = Risk::Change),
        // Not offered, offered, and asked for each time.
        (35, "force-quit", |it| it.ai = AiUse::AlwaysAsks),
        (71, "flip", |it| it.ai = AiUse::No),
        (37, "show", |it| it.ai = AiUse::Offered),
        (6, "paste", |it| it.launcher = LauncherWindow::Stays),
        (51, "stop", |it| it.unlisted = true),
        (6, "paste", |it| it.reads.push(ReadSource::Selection)),
        (48, "find", |it| it.reads = vec![ReadSource::Files]),
        (59, "export", |it| _ = it.reads.pop()),
        (1, "change", |it| it.input[0].fill_from.clear()),
        (41, "create", |it| it.input[1].fill_from.clear()),
        (70, "look-up", |it| it.sends_to[1].inputs.clear()),
        (62, "convert", |it| {
            it.sends_to[0].inputs = vec![FieldName::fixed("amount")];
        }),
        (62, "convert", |it| it.sends_to.clear()),
        (27, "lock", |it| it.opens = vec![LinkKind::Mail]),
        (29, "switch", |it| it.permissions.clear()),
        (31, "restart", |it| it.permissions.clear()),
        (33, "empty", |it| it.permissions.clear()),
        (51, "undo-stop", |it| it.permissions.clear()),
        (68, "read", |it| it.permissions[0].optional = true),
        (47, "merge", |it| _ = it.output.values.pop()),
        (69, "generate", |it| it.output.secret = false),
        (47, "merge", |it| it.timeout_ms = 1000),
    ];
    for (number, id, change) in changes {
        finds(&format!("only operations.txt has \"{id}"), |all| {
            change(operation(all, *number, id));
        });
    }
    let named = |host| SendsTo {
        host: SendsHost::Named(HostName::fixed(host)),
        inputs: Vec::new(),
    };
    finds("sends nothing typed to example.com", |all| {
        operation(all, 1, "change").sends_to = vec![named("example.com")];
    });
    finds("sends text to the host in text", |all| {
        let of_input = FieldName::fixed("text");
        operation(all, 1, "change").sends_to = vec![SendsTo {
            host: SendsHost::OfInput(OfInput {
                of_input: of_input.clone(),
            }),
            inputs: vec![of_input],
        }];
    });
}

/// A form that takes something else, or that says something else about it.
#[test]
fn what_an_operation_takes() {
    type Change = fn(&mut InputField);
    let changes: &[(u16, &str, &str, Change)] = &[
        // Nobody could say "mute" or "35%" any more.
        (30, "set", "volume", |it| {
            it.accepts = FieldKind::Integer { min: 0, max: 100 };
        }),
        (62, "convert", "amount", |it| {
            it.accepts = FieldKind::Decimal;
        }),
        (57, "undo-add", "ids", |it| it.accepts = short_text()),
        (54, "snooze", "minutes", |it| {
            it.accepts = FieldKind::Integer { min: 1, max: 60 };
        }),
        (23, "look-up", "query", |it| it.accepts = short_text()),
        (55, "convert", "to", |it| {
            it.accepts = FieldKind::Texts { most: 1 };
        }),
        (41, "create", "folder", |it| {
            it.accepts = FieldKind::Files {
                folders: false,
                most: 1,
            };
        }),
        (25, "convert", "to", |it| {
            let FieldKind::Choice { options } = &mut it.accepts else {
                panic!("it is a choice");
            };
            options.pop();
        }),
        (55, "convert", "to", |it| it.optional = false),
        (57, "add", "one_per_line", |it| {
            it.default = Some(true.into());
        }),
        (67, "pick", "format", |it| {
            it.optional = false;
            it.default = Some("hex".into());
        }),
        (35, "force-quit", "app", |it| {
            it.about = Some("The name of an app that is open".to_owned());
        }),
        (61, "convert", "to", |it| it.label = "From".to_owned()),
    ];
    for (number, id, name, change) in changes {
        finds(
            &format!("only operations.txt has \"{id} takes {name} "),
            |all| {
                let mut fields = operation(all, *number, id).input.iter_mut();
                change(fields.find(|field| field.name.as_str() == *name).unwrap());
            },
        );
    }
    finds("only operations.txt has \"rename-item takes item ", |all| {
        let input = &mut operation(all, 74, "rename-item").input;
        input.retain(|field| field.name.as_str() != "item");
    });
    finds(
        "21 check-color-contrast: its lines have another order",
        |all| {
            operation(all, 21, "check").input.swap(1, 2);
        },
    );
}

fn short_text() -> FieldKind {
    FieldKind::Text {
        lines: false,
        longest: 100,
    }
}

#[test]
fn what_the_bar_and_the_ai_say() {
    finds(
        "only operations.txt has \"27 lock-the-screen: none",
        |all| {
            all.action(27).enter = same("Sleep");
        },
    );
    for (number, id, text) in [
        (31, "restart", "Asks the open apps to close and logs out."),
        (33, "empty", "Shows what is in the Trash."),
    ] {
        finds(
            &format!("only operations.txt has \"{id} tells the AI "),
            |all| {
                operation(all, number, id).ai_description = Some(text.to_owned());
            },
        );
    }
}

#[test]
fn views_and_reach() {
    type Change = fn(&mut ActionSpec);
    let changes: &[(u16, &str, Change)] = &[
        (27, "27 lock-the-screen: none", |it| {
            it.view = ViewKind::Overlay
        }),
        (71, "71 flip-a-coin: result", |it| it.reach = Reach::None),
        (100, "100 do-nothing: result", |it| it.reach = Reach::Here),
    ];
    for (number, start, change) in changes {
        finds(&format!("only operations.txt has \"{start}"), |all| {
            change(all.action(*number));
        });
    }
    finds(
        "reach is Here, but the first operation reaches Computer",
        |all| {
            all.action(27).reach = Reach::Here;
        },
    );
}

#[test]
fn undo() {
    finds("undo-clean is listed", |all| {
        operation(all, 42, "undo-clean").unlisted = false;
    });
    finds("undo does not say", |all| all.action(42).undo = false);
    finds("undo does not say", |all| all.action(27).undo = true);
}

#[test]
fn ai() {
    for (number, id) in [(27, "lock"), (62, "convert")] {
        finds(&format!("a relaxed rule for reading covers {id}"), |all| {
            operation(all, number, id).ai = AiUse::Offered;
        });
    }
    finds("flip: ai_description belongs to", |all| {
        operation(all, 71, "flip").ai_description = None;
    });
}

#[test]
fn inputs_and_permissions() {
    finds("roll is a joke and looks at something private", |all| {
        operation(all, 72, "roll").input[0].fill_from = vec![FillFrom::Selection];
    });
    for source in [ReadSource::ClipboardHistory, ReadSource::Processes] {
        finds("flip is a joke and looks at something private", |all| {
            operation(all, 71, "flip").reads = vec![source];
        });
        finds(
            "translate is a joke and looks at something private",
            |all| {
                operation(all, 83, "translate").reads = vec![source];
            },
        );
    }
    finds("change takes the clipboard before the selection", |all| {
        operation(all, 1, "change").input[0].fill_from.reverse();
    });
    finds("look-up sends something and runs while you type", |all| {
        operation(all, 70, "look-up").as_you_type = true;
    });
    finds("nobody can type task for start", |all| {
        all.action(59).operations.remove(0);
    });
    finds("nobody can type text for speak", |all| {
        all.action(64).view = ViewKind::Own;
        operation(all, 64, "speak").input[0].fill_from.clear();
    });
    let needed = [
        // For the Paste button, because nothing here takes the selection.
        (15, "generate needs Accessibility"),
        (2, "count needs Accessibility"),
        (2, "count needs Clipboard"),
        (6, "paste needs Clipboard"),
        (50, "open needs AutomationFinder"),
        (47, "merge needs FilesAndFolders"),
        (67, "pick needs ScreenRecording"),
    ];
    for (number, fault) in needed {
        finds(fault, |all| {
            all.action(number).operations[0].permissions.clear()
        });
    }
}

#[test]
fn everyday_searches() {
    finds("disk usage does not find 48", |all| {
        all.action(48).keywords.clear();
    });
    finds("volume up does not find 30", |all| {
        let keywords = &mut all.action(30).keywords;
        keywords.retain(|keyword| !keyword.contains("up"));
    });
    finds("resize photo does not find 45", |all| {
        let merge = std::mem::take(&mut all.action(47).keywords);
        all.action(45).keywords = merge;
    });
    finds("heic to jpg finds convert-images", |all| {
        all.action(46).keywords.push("heic".to_owned());
    });
}

#[test]
fn credits_and_limits() {
    finds("only the actions with outside sources", |all| {
        all.action(55).credits.clear();
    });
    finds("only the actions with outside sources", |all| {
        all.action(1).credits = vec!["Somebody".to_owned()];
    });
    finds("the credits do not name Open-Meteo.com", |all| {
        all.action(70).credits = vec!["Weather data".to_owned()];
    });
    finds("merge has less than a second", |all| {
        operation(all, 47, "merge").timeout_ms = 1;
    });
    finds("a usual password has less than 16 length", |all| {
        let length = &mut operation(all, 69, "generate").input[1];
        assert_eq!(length.name.as_str(), "length");
        length.default = Some(4_u32.into());
    });
}
