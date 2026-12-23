//! Keeps something in memory, uses chance, and offers to run again.

use std::collections::BTreeMap;
use std::sync::Mutex;

use sneck_contracts::action::{
    ActionHandlers, Caller, Context, Handler, Input, Invocation, Outcome, Screen, Takes,
    UncheckedCall,
};
use sneck_contracts::names::{ConversationId, ToolCallId};
use sneck_contracts::problem::Problem;
use sneck_contracts::system::System;
use sneck_contracts::task::BoxFuture;
use sneck_contracts::view::{
    ActionPanel, Detail, Drawing, Element, PanelAction, PanelStyle, Part, View,
};

use crate::harness::{Bench, Fake, entry};

const CATALOG: &str = r#"
number = 71
id = "flip-a-coin"
title = "Flip a coin"
does = "Heads or tails, with a running count that proves nothing"
keywords = ["heads", "tails"]
kind = "funny"
group = "games"
view = "result"
reach = "here"
platforms = ["macos", "windows"]

[[operations]]
id = "flip"
risk = "read"
output = { text = true }
ai = "offered"
ai_description = "Flips a coin and returns Heads or Tails."
timeout_ms = 1000
state = "ready"
"#;

pub fn handlers() -> ActionHandlers {
    ActionHandlers::new("flip-a-coin").on("flip", Flip::default())
}

/// The count is gone after a restart, because it is kept nowhere else.
#[derive(Default)]
struct Flip {
    count: Mutex<(u32, u32)>,
}

impl Handler for Flip {
    fn execute<'a>(
        &'a self,
        call: UncheckedCall,
        context: &'a Context<'a>,
    ) -> BoxFuture<'a, Result<Outcome, Problem>> {
        Box::pin(async move {
            let call = call.recheck(&[])?;
            let is_heads = context.services().chance().is_heads();
            let side = if is_heads { "Heads" } else { "Tails" };
            if context.caller != Caller::Person {
                return Ok(Outcome::text(side));
            }

            let (heads, tails) = {
                let mut count = self.count.lock().unwrap();
                let counted = if is_heads { &mut count.0 } else { &mut count.1 };
                *counted += 1;
                *count
            };
            let mut screen = Screen::default();
            let again = screen.on(
                Invocation {
                    operation: call.operation,
                    input: Input::default(),
                },
                Takes::Nothing,
                "Flips the coin again",
            );
            let page = Element::from(Part::Detail(Detail::default()))
                .child(Drawing {
                    name: "coin".to_owned(),
                    words: side.to_owned(),
                    values: BTreeMap::from([("heads".to_owned(), is_heads.into())]),
                    on_result: None,
                })
                .child(Element::from(ActionPanel::default()).child(PanelAction {
                    title: "Flip again".to_owned(),
                    picture: None,
                    keys: None,
                    style: PanelStyle::Plain,
                    submits: false,
                    selected: true,
                    on_run: again,
                }));
            screen.view = View::from(page);
            let mut outcome = Outcome::text(side).screen(screen);
            outcome.message = Some(format!("Heads {heads}, Tails {tails}"));
            Ok(outcome)
        })
    }
}

#[test]
fn counts_the_flips_of_the_person_only() {
    let handlers = handlers();
    let spec = entry(CATALOG, &handlers);
    let bench = Bench::new(&spec, &handlers, "flip");
    let fake = Fake::on(System::Macos);
    *fake.outcomes.lock().unwrap() = vec![0, 1, 1, 0];
    let mut context = bench.context(&fake);
    let mut flip = |caller| {
        context.caller = caller;
        bench.run(Input::default(), &context).unwrap()
    };

    let first = flip(Caller::Person);
    flip(Caller::Person);
    let by_model = flip(Caller::Assistant {
        conversation: ConversationId::fixed("chat"),
        tool_call: ToolCallId::fixed("call"),
    });
    assert_eq!(by_model, Outcome::text("Tails"));

    let third = flip(Caller::Person);
    assert_eq!(third.output.text.as_deref(), Some("Heads"));
    assert_eq!(third.message.as_deref(), Some("Heads 2, Tails 1"));

    // The button is the same one, so pressing it late still flips a coin.
    let handlers = |outcome: Outcome| outcome.screen.unwrap().calls;
    assert_eq!(handlers(first), handlers(third));
}
