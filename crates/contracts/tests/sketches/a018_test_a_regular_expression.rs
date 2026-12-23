//! Runs again after each key, can be canceled, and shows what it has when its
//! time is over.

use std::time::Duration;

use regex::RegexBuilder;
use sneck_contracts::action::{
    ActionHandlers, Context, Input, InputSource, Outcome, Screen, calculate,
};
use sneck_contracts::problem::Problem;
use sneck_contracts::system::System;
use sneck_contracts::value::{TextRange, Value};
use sneck_contracts::view::{Detail, Element, ExactText, LoadState, Mark, Part, Tone, View};

use crate::harness::{Bench, Fake, entry};

const CATALOG: &str = r#"
number = 18
id = "test-a-regular-expression"
title = "Test a regular expression"
does = "Highlights matches and groups as you type"
keywords = ["regex", "pattern"]
kind = "useful"
group = "developer"
view = "form"
reach = "here"
platforms = ["macos", "windows"]

[[operations]]
id = "test"
risk = "read"
reads = ["selection"]
permissions = [{ permission = "accessibility", optional = true }]
output = { values = ["matches", "stopped"] }
ai = "offered"
ai_description = "Lists every match of a regular expression in a text. No look-around."
timeout_ms = 1500
state = "ready"
as_you_type = true

[[operations.input]]
name = "pattern"
label = "Pattern"
accepts = { kind = "text", longest = 10000 }

[[operations.input]]
name = "text"
label = "Text"
accepts = { kind = "text", lines = true }
fill_from = ["selection"]

[[operations.input]]
name = "english_only"
label = "English letters and digits only"
accepts = { kind = "flag" }
default = false
"#;

const LONGEST: Duration = Duration::from_secs(1);

pub fn handlers() -> ActionHandlers {
    ActionHandlers::new("test-a-regular-expression").on("test", calculate(test))
}

fn test(input: &Input, context: &Context) -> Result<Outcome, Problem> {
    let pattern = RegexBuilder::new(input.text("pattern")?)
        .unicode(!input.flag("english_only")?)
        .build()
        .map_err(|_| Problem::input("pattern", "This pattern cannot be read"))?;
    let text = input.text("text")?;
    let start = context.clock().elapsed();
    let mut matches = Vec::new();
    let mut marks = Vec::new();
    let mut stopped = false;
    for found in pattern.find_iter(text) {
        if context.cancel.is_cancelled() {
            return Err(Problem::Cancelled);
        }
        if context.clock().elapsed() - start >= LONGEST {
            stopped = true;
            break;
        }
        matches.push(found.as_str());
        marks.extend(Mark::new(text, found.range(), Tone::Success, "Match"));
    }

    let page = Element::from(Part::Detail(Detail::default())).child(ExactText {
        text: text.to_owned(),
        monospaced: true,
        marks,
        ..ExactText::default()
    });
    let mut screen = Screen {
        view: View::from(page),
        ..Screen::default()
    };
    if stopped {
        screen.view.state = LoadState::Partial {
            why: "Stopped: this pattern takes too long".to_owned(),
            still_working: false,
        };
    }
    Ok(Outcome::default()
        .value("matches", matches)
        .value("stopped", stopped)
        .screen(screen))
}

fn typed(pattern: &str, text: &str) -> Input {
    Input::default()
        .with("pattern", pattern, InputSource::Typed)
        .with("text", text, InputSource::Selection)
}

#[test]
fn marks_the_matches_where_javascript_finds_them() {
    let handlers = handlers();
    let spec = entry(CATALOG, &handlers);
    let bench = Bench::new(&spec, &handlers, "test");
    let fake = Fake::on(System::Windows);
    let input = typed(r"(?<year>\d{4})-(\d{2})", "\u{1F600} 2026-12 and 1999-01");
    let outcome = bench.type_in(input, &mut bench.context(&fake)).unwrap();
    assert_eq!(
        outcome.output.values["matches"],
        Value::from(vec!["2026-12", "1999-01"])
    );

    let view = outcome.screen.unwrap().view;
    let marks = view.nodes.values().find_map(|node| match &node.part {
        Part::ExactText(text) => Some(&text.marks),
        _ => None,
    });
    let ranges: Vec<_> = marks.unwrap().iter().map(|mark| mark.range).collect();
    // The emoji counts as two, so these are one more than the characters 3 and
    // 15 that the person sees.
    let expected = [(3, 10), (15, 22)].map(|(start, end)| TextRange { start, end });
    assert_eq!(ranges, expected);
}

#[test]
fn stops_after_a_second_and_keeps_what_it_found() {
    let handlers = handlers();
    let spec = entry(CATALOG, &handlers);
    let bench = Bench::new(&spec, &handlers, "test");
    let mut fake = Fake::on(System::Macos);
    fake.clock.step = 400;
    let outcome = bench
        .type_in(typed("a", "aaaaaaaa"), &mut bench.context(&fake))
        .unwrap();
    assert_eq!(outcome.output.values["stopped"], Value::Flag(true));
    assert_eq!(
        outcome.output.values["matches"],
        Value::from(vec!["a", "a"])
    );
    let state = outcome.screen.unwrap().view.state;
    assert!(matches!(
        state,
        LoadState::Partial {
            still_working: false,
            ..
        }
    ));
}

#[test]
fn the_next_key_cancels_it() {
    let handlers = handlers();
    let spec = entry(CATALOG, &handlers);
    let bench = Bench::new(&spec, &handlers, "test");
    let fake = Fake::on(System::Macos);
    let mut context = bench.context(&fake);
    context.cancel.cancel();
    let outcome = bench.type_in(typed("a", "aaa"), &mut context);
    assert_eq!(outcome, Err(Problem::Cancelled));
}
