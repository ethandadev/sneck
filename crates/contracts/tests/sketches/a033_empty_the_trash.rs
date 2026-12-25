//! Destroys something: names it, checks it again, and counts afterwards.

use std::sync::Mutex;

use sneck_contracts::action::{
    ActionHandlers, Context, Difference, Handler, Input, Outcome, ReadSource, ResolvedCall, Target,
    UncheckedCall,
};
use sneck_contracts::capability::{Later, Trash, TrashSummary};
use sneck_contracts::problem::Problem;
use sneck_contracts::system::System;
use sneck_contracts::task::BoxFuture;
use sneck_contracts::value::Value;

use crate::harness::{Bench, Fake, entry};

const CATALOG: &str = r#"
number = 33
id = "empty-the-trash-or-recycle-bin"
title = { macos = "Empty the Trash", windows = "Empty the Recycle Bin" }
does = "Shows the item count first, then permanently deletes everything in it"
enter = "Empty"
icon = "trash-2"
keywords = ["trash", "recycle bin", "delete"]
kind = "useful"
group = "system"
view = "none"
reach = "computer"
platforms = ["macos", "windows"]

[[operations]]
id = "empty"
risk = "destroy"
reads = ["file-names"]
permissions = [{ permission = "automation-finder" }]
output = { values = ["deleted", "left"] }
ai = "offered"
ai_description = "Permanently deletes everything in the Trash or Recycle Bin, on every drive."
timeout_ms = 120000
state = "ready"
"#;

pub fn handlers() -> ActionHandlers {
    ActionHandlers::new("empty-the-trash-or-recycle-bin").on("empty", EmptyTrash)
}

struct EmptyTrash;

fn trash_name(context: &Context) -> &'static str {
    match context.platform().system() {
        System::Macos => "The Trash",
        System::Windows => "The Recycle Bin",
    }
}

async fn look(context: &Context<'_>) -> Result<(TrashSummary, Target), Problem> {
    let summary = context.platform().trash().summary().await?;
    if summary.items == 0 {
        let message = format!("{} is already empty", trash_name(context));
        return Err(Problem::NothingToDo { message });
    }
    let target = summary.target(trash_name(context));
    Ok((summary, target))
}

fn size(bytes: u64, system: System) -> String {
    let megabyte = match system {
        System::Macos => 1_000_000,
        System::Windows => 1_048_576,
    };
    let tenths = (bytes * 10 + megabyte / 2) / megabyte;
    match tenths % 10 {
        0 => format!("{} MB", tenths / 10),
        rest => format!("{}.{rest} MB", tenths / 10),
    }
}

impl Handler for EmptyTrash {
    fn prepare<'a>(
        &'a self,
        input: Input,
        context: &'a Context<'a>,
    ) -> BoxFuture<'a, Result<ResolvedCall, Problem>> {
        Box::pin(async move {
            let (summary, target) = look(context).await?;
            let bytes = match summary.bytes {
                Some(bytes) => size(bytes, context.platform().system()),
                None => "size not available".to_owned(),
            };
            Ok(context
                .call(input)
                .does(format!("Deletes {} items, {bytes}", summary.items))
                .read(ReadSource::FileNames, "The names of what is in it")
                .target(target))
        })
    }

    fn execute<'a>(
        &'a self,
        call: UncheckedCall,
        context: &'a Context<'a>,
    ) -> BoxFuture<'a, Result<Outcome, Problem>> {
        Box::pin(async move {
            let (before, target) = look(context).await?;
            call.recheck(&[target])?;
            let trash = context.platform().trash();
            // Even a time limit can come after everything was deleted.
            let answer = trash.empty().await;
            let left = trash.summary().await?.items;
            if left == before.items {
                answer?;
            }
            let deleted = before.items.saturating_sub(left);
            Ok(Outcome::message(format!("Deleted {deleted} items"))
                .value("deleted", deleted)
                .value("left", left))
        })
    }
}

#[derive(Default)]
struct FakeTrash {
    now: Mutex<TrashSummary>,
    emptied: Mutex<u32>,
}

impl Trash for &'static FakeTrash {
    fn summary(&self) -> Later<'_, TrashSummary> {
        Box::pin(std::future::ready(Ok(self.now.lock().unwrap().clone())))
    }

    fn empty(&self) -> Later<'_, ()> {
        *self.now.lock().unwrap() = TrashSummary::default();
        *self.emptied.lock().unwrap() += 1;
        Box::pin(std::future::ready(Ok(())))
    }
}

fn three_items() -> TrashSummary {
    TrashSummary {
        items: 3,
        contents: "a.txt b.txt c.txt".to_owned(),
        bytes: Some(5_242_880),
        names: ["a.txt", "b.txt", "c.txt"].map(str::to_owned).to_vec(),
        places: vec!["/".to_owned()],
    }
}

#[test]
fn deletes_once_and_only_what_was_shown() {
    for (system, sentence, empty) in [
        (
            System::Macos,
            "Deletes 3 items, 5.2 MB",
            "The Trash is already empty",
        ),
        (
            System::Windows,
            "Deletes 3 items, 5 MB",
            "The Recycle Bin is already empty",
        ),
    ] {
        let handlers = handlers();
        let spec = entry(CATALOG, &handlers);
        let bench = Bench::new(&spec, &handlers, "empty");
        let trash: &'static FakeTrash = Box::leak(Box::default());
        *trash.now.lock().unwrap() = three_items();
        let mut fake = Fake::on(system);
        fake.trash = Box::new(trash);
        let context = bench.context(&fake);

        let call = bench.prepare(Input::default(), &context).unwrap();
        assert_eq!(call.does, sentence);
        assert_eq!(call.targets[0].shown, ["a.txt", "b.txt", "c.txt"]);
        assert_eq!(*trash.emptied.lock().unwrap(), 0);

        let outcome = bench.execute(call, &context).unwrap();
        assert_eq!(outcome.message.as_deref(), Some("Deleted 3 items"));
        assert_eq!(*trash.emptied.lock().unwrap(), 1);

        let again = bench.prepare(Input::default(), &context).unwrap_err();
        assert_eq!(
            again,
            Problem::NothingToDo {
                message: empty.to_owned()
            }
        );
        assert_eq!(*trash.emptied.lock().unwrap(), 1);
    }
}

#[test]
fn one_more_item_asks_again_and_deletes_nothing() {
    let handlers = handlers();
    let spec = entry(CATALOG, &handlers);
    let bench = Bench::new(&spec, &handlers, "empty");
    let trash: &'static FakeTrash = Box::leak(Box::default());
    *trash.now.lock().unwrap() = three_items();
    let mut fake = Fake::on(System::Macos);
    fake.trash = Box::new(trash);
    let context = bench.context(&fake);

    let call = bench.prepare(Input::default(), &context).unwrap();
    {
        let mut now = trash.now.lock().unwrap();
        now.items = 4;
        now.contents.push_str(" d.txt");
    }
    let problem = bench.execute(call, &context).unwrap_err();

    assert_eq!(problem.to_string(), "This changed, approve again");
    let Problem::Changed { changes } = problem else {
        panic!("{problem:?}");
    };
    let items = Difference::Fact {
        name: "items".to_owned(),
        before: Some(Value::Integer(3)),
        now: Some(Value::Integer(4)),
    };
    assert!(changes.iter().any(|change| change.what == items));
    assert_eq!(*trash.emptied.lock().unwrap(), 0);
}
