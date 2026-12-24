//! One mistake after another, each in a registry that is fine otherwise.

use sneck_contracts::action::Outcome;
use sneck_contracts::action::{
    ActionHandlers, ActionKind, AiUse, FillFrom, Group, LinkKind, OfInput, Reach, ReadSource, Risk,
    SendsHost, SendsTo, State, calculate,
};
use sneck_contracts::names::{ActionId, FieldName, HostName, OperationId};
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
    finds("33 empty-the-trash-or-recycle-bin: only 33 and 40", |all| {
        all.action(33).title = same("Empty it");
    });
    finds("Restart Finder has the word of another system", |all| {
        all.action(40).title = PerSystem::Each {
            macos: "Restart File Explorer".to_owned(),
            windows: "Restart Finder".to_owned(),
        };
    });
    finds(
        "Restart File Explorer has the word of another system",
        |all| {
            all.action(40).title = PerSystem::Each {
                macos: "Restart File Explorer".to_owned(),
                windows: "Restart Finder".to_owned(),
            };
        },
    );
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
        licence catalogue grey programme whilst fulfil";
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
    let refused = "Pomodoro timer|Magic 8 Ball|a TypeRacer|zalgo|Spongebob|Dice ware|\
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
    finds("57 actions are due in milestone First", |all| {
        all.plans.get_mut(&1).unwrap().milestone = Milestone::SecondA;
    });
    finds("10 actions are due in milestone SecondA", |all| {
        all.plans.get_mut(&1).unwrap().milestone = Milestone::SecondA;
    });
    finds("16 actions are due in milestone SecondB", |all| {
        all.plans.get_mut(&64).unwrap().milestone = Milestone::SecondC;
    });
    finds("17 actions are due in milestone SecondC", |all| {
        all.plans.get_mut(&64).unwrap().milestone = Milestone::SecondC;
    });
}

/// Makes the hash of a file ready, with these handlers and this source.
fn ready(all: &mut Registry, handlers: ActionHandlers, source: &str) {
    all.action(16).operations[1].state = State::Ready;
    all.handlers[15] = handlers;
    let file = "a016_hash_text_or_a_file.rs".to_owned();
    all.sources.insert(file, source.to_owned());
}

#[test]
fn ready_operations() {
    let handlers = || ActionHandlers::new("hash-text-or-a-file").on("hash-file", does_nothing());
    let test = "#[test]\nfn hash_file_reads_in_pieces() {}";
    let mut fine = Registry::real();
    ready(&mut fine, handlers(), test);
    assert_eq!(fine.faults(), Vec::<String>::new());

    finds("hash-file is ready but has no code", |all| {
        ready(all, ActionHandlers::new("hash-text-or-a-file"), test);
    });
    let without = [
        "",
        "fn hash_file_reads_in_pieces() {}",
        "#[test]\nfn hash_text_works() {}",
        "#[test]\nfn hash_files() {}",
        "// #[test]\n// fn hash_file_reads_in_pieces() {}",
        "#[test]\n#[ignore]\nfn hash_file_reads_in_pieces() {}",
    ];
    for source in without {
        finds("hash-file is ready but no test", |all| {
            ready(all, handlers(), source);
        });
    }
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

/// `show` is not tested by the test of `show-lists`.
#[test]
fn a_test_counts_for_the_longest_name_that_fits() {
    finds("show is ready but no test", |all| {
        let spec = all.action(88);
        spec.operations[1].id = OperationId::fixed("show-lists");
        spec.operations[0].state = State::Ready;
        let test = "#[test]\nfn show_lists_works() {}";
        let file = "a088_play_meeting_bingo.rs".to_owned();
        all.sources.insert(file, test.to_owned());
    });
}

#[test]
fn code_that_goes_past_the_guard() {
    let codes = [
        "std::fs::write(path, text)",
        "use std::{collections::BTreeMap, fs};",
        "std::process::Command::new(program)",
        "TcpStream::connect(host)",
        "use sneck_platform::macos;",
        "#[cfg(target_os = \"macos\")]",
        "if cfg!(windows) {",
        "unsafe { call() }",
    ];
    for code in codes {
        for file in ["a027_lock_the_screen.rs", "logic/a043/names.rs"] {
            finds(&format!("{file} goes past the guard"), |all| {
                all.sources.insert(file.to_owned(), code.to_owned());
            });
        }
    }
    let mut fine = Registry::real();
    let mut add = |file: &str, code: &str| fine.sources.insert(file.to_owned(), code.to_owned());
    add(
        "logic/a002.rs",
        "use std::net::Ipv4Addr;\nlet processes = platform.processes();",
    );
    add("logic/a055.rs", "#[cfg(test)]\nmod make_cities;");
    add("logic/a055/make_cities.rs", "std::fs::write(path, text)");
    assert_eq!(fine.faults(), Vec::<String>::new());
}

#[test]
fn risks() {
    finds("empty is Change but has to be Destroy", |all| {
        all.action(33).operations[0].risk = Risk::Change;
    });
    finds("quit is Read but has to be Change", |all| {
        all.action(35).operations[1].risk = Risk::Read;
    });
    finds("undo-clean is Read but has to be Change", |all| {
        all.action(42).operations[1].risk = Risk::Read;
    });
    finds("flip is Change but has to be Read", |all| {
        all.action(71).operations[0].risk = Risk::Change;
    });
    // One that nobody has put into the table yet.
    finds("wipe is Destroy but has to be Read", |all| {
        let operations = &mut all.action(49).operations;
        operations[1].id = OperationId::fixed("wipe");
        operations[1].risk = Risk::Destroy;
    });
    finds("undo-clean is listed", |all| {
        all.action(42).operations[1].unlisted = false;
    });
    finds("undo does not say", |all| all.action(42).undo = false);
    finds("undo does not say", |all| all.action(27).undo = true);
}

fn to(host: SendsHost) -> SendsTo {
    let inputs = Vec::new();
    SendsTo { host, inputs }
}

#[test]
fn network() {
    let named = |host| to(SendsHost::Named(HostName::fixed(host)));
    finds("it contacts {\"example.com\"} and not []", |all| {
        all.action(1).operations[0].sends_to = vec![named("example.com")];
    });
    finds("70 check-the-weather: it contacts", |all| {
        all.action(70).operations[1]
            .sends_to
            .push(named("example.com"));
    });
    finds("62 convert-currency: it contacts {} and not", |all| {
        all.action(62).operations[0].sends_to.clear();
    });
    let of_input = FieldName::fixed("text");
    finds("change opens a link", |all| {
        let place = to(SendsHost::OfInput(OfInput { of_input }));
        all.action(1).operations[0].sends_to = vec![place];
    });
    finds("lock opens another app with a link", |all| {
        all.action(27).operations[0].opens = vec![LinkKind::Mail];
    });
}

#[test]
fn ai() {
    finds(
        "68 copy-text-from-the-screen: it is offered to the AI",
        |all| {
            let read = &mut all.action(68).operations[0];
            read.ai = AiUse::AlwaysAsks;
            read.ai_description = Some("Reads the screen.".to_owned());
        },
    );
    finds("71 flip-a-coin: it is not offered to the AI", |all| {
        let flip = &mut all.action(71).operations[0];
        flip.ai = AiUse::No;
        flip.ai_description = None;
    });
    // From the list, from its risk, from what it sends, and one of two operations.
    for (number, operation) in [
        (37, "show"),
        (27, "lock"),
        (62, "convert"),
        (16, "hash-file"),
    ] {
        finds(&format!("the AI use of {operation} is Offered"), |all| {
            let mut operations = all.action(number).operations.iter_mut();
            let found = operations.find(|one| one.id.as_str() == operation);
            found.unwrap().ai = AiUse::Offered;
        });
    }
    finds("the AI use of flip is AlwaysAsks and not Offered", |all| {
        all.action(71).operations[0].ai = AiUse::AlwaysAsks;
    });
    finds("flip: ai_description belongs to", |all| {
        all.action(71).operations[0].ai_description = None;
    });
}

#[test]
fn inputs_and_permissions() {
    finds("roll takes the selection or the clipboard", |all| {
        all.action(72).operations[0].input[0].fill_from = vec![FillFrom::Selection];
    });
    finds("flip takes the selection or the clipboard", |all| {
        all.action(71).operations[0].reads = vec![ReadSource::Clipboard];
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
fn credits_reach_and_secrets() {
    finds(
        "55 convert-time-zones: only the actions with outside sources",
        |all| {
            all.action(55).credits.clear();
        },
    );
    finds(
        "1 change-case: only the actions with outside sources",
        |all| {
            all.action(1).credits = vec!["Somebody".to_owned()];
        },
    );
    finds("only action 100 reaches nothing", |all| {
        all.action(71).reach = Reach::None;
    });
    finds("only action 100 reaches nothing", |all| {
        all.action(100).reach = Reach::Here;
    });
    finds(
        "reach is Here, but the first operation reaches Computer",
        |all| {
            all.action(27).reach = Reach::Here;
        },
    );
    finds("only the password of action 69 is secret", |all| {
        all.action(69).operations[0].output.secret = false;
    });
}
