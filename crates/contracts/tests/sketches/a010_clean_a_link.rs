//! Only calculates, so it is one function.

use sneck_contracts::action::{
    ActionHandlers, Context, Input, InputSource, Outcome, Trigger, calculate,
};
use sneck_contracts::problem::Problem;
use sneck_contracts::system::System;
use sneck_contracts::value::Value;

use crate::harness::{Bench, Fake, entry, model};

const CATALOG: &str = r#"
number = 10
id = "clean-a-link"
title = "Clean a link"
does = "Removes known tracking tags from a web address and lists what it removed"
enter = "Clean"
icon = "link"
keywords = ["url", "tracking", "utm"]
kind = "useful"
group = "text"
view = "form"
reach = "here"
platforms = ["macos", "windows"]

[[operations]]
id = "clean"
risk = "read"
permissions = [{ permission = "accessibility", optional = true }]
output = { text = true, values = ["removed"] }
ai = "offered"
ai_description = "Removes tracking tags from web addresses, one per line. Never opens them."
timeout_ms = 1000
state = "ready"
as_you_type = true

[[operations.input]]
name = "links"
label = "Links"
accepts = { kind = "text", lines = true }
fill_from = ["selection", "clipboard"]
"#;

const TRACKING: [&str; 3] = ["utm_source", "gclid", "fbclid"];

pub fn handlers() -> ActionHandlers {
    ActionHandlers::new("clean-a-link").on("clean", calculate(clean))
}

fn clean(input: &Input, _: &Context) -> Result<Outcome, Problem> {
    let mut removed: Vec<&str> = Vec::new();
    let lines = input.text("links")?.lines().map(|line| {
        if !line.starts_with("https://") && !line.starts_with("http://") {
            return Err(Problem::input("links", "Only web addresses can be cleaned"));
        }
        let (address, fragment) = line.split_once('#').unwrap_or((line, ""));
        let Some((page, query)) = address.split_once('?') else {
            return Ok(line.to_owned());
        };
        let kept: Vec<_> = query
            .split('&')
            .filter(|tag| {
                let name = tag.split('=').next().unwrap_or_default();
                let tracks = TRACKING
                    .iter()
                    .any(|known| known.eq_ignore_ascii_case(name));
                if tracks {
                    removed.push(name);
                }
                !tracks
            })
            .collect();
        let question = if kept.is_empty() { "" } else { "?" };
        let hash = if fragment.is_empty() { "" } else { "#" };
        Ok(format!(
            "{page}{question}{}{hash}{fragment}",
            kept.join("&")
        ))
    });
    let lines: Vec<_> = lines.collect::<Result<_, _>>()?;
    let mut outcome = Outcome::text(lines.join("\n"));
    if removed.is_empty() {
        outcome.message = Some("No known tracking tags found".to_owned());
    }
    Ok(outcome.value("removed", removed))
}

#[test]
fn removes_known_tags_and_keeps_the_rest() {
    let handlers = handlers();
    let spec = entry(CATALOG, &handlers);
    let bench = Bench::new(&spec, &handlers, "clean");
    let fake = Fake::on(System::Macos);
    let run = |link: &str| {
        let input = Input::default().with("links", link, InputSource::Typed);
        bench.type_in(input, bench.context(&fake))
    };

    let link = "https://example.com/a%20b?q=red+shoes&utm_source=mail&ref=home&fbclid=AbC123&size=9#reviews";
    let outcome = run(link).unwrap();
    assert_eq!(
        outcome.output.text.as_deref(),
        Some("https://example.com/a%20b?q=red+shoes&ref=home&size=9#reviews")
    );
    assert_eq!(
        outcome.output.values["removed"],
        Value::from(vec!["utm_source", "fbclid"])
    );

    let only_tag = run("https://example.com/?gclid=1").unwrap();
    assert_eq!(
        only_tag.output.text.as_deref(),
        Some("https://example.com/")
    );

    let clean = run("https://example.com/?page=2").unwrap();
    assert_eq!(
        clean.output.text.as_deref(),
        Some("https://example.com/?page=2")
    );
    assert_eq!(
        clean.message.as_deref(),
        Some("No known tracking tags found")
    );

    assert!(matches!(
        run("file:///etc/hosts"),
        Err(Problem::InvalidInput { .. })
    ));
}

/// It has no `prepare` of its own, and the card of a model still has a sentence.
#[test]
fn the_card_of_a_calculation_says_what_the_entry_says() {
    let handlers = handlers();
    let spec = entry(CATALOG, &handlers);
    let bench = Bench::new(&spec, &handlers, "clean");
    let fake = Fake::on(System::Macos);
    let context = bench.context(&fake).started_by(model(), Trigger::Enter);
    let input = Input::default().with("links", "https://example.com", InputSource::Assistant);
    let call = bench.prepare(input, &context).unwrap();
    let does = "Removes tracking tags from web addresses, one per line. Never opens them.";
    assert_eq!(call.does, does);
}
