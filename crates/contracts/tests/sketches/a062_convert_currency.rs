//! Goes online only on Enter, says so beforehand, and works without a
//! connection.

use std::sync::Mutex;

use sneck_contracts::action::{
    ActionHandlers, Context, Handler, Input, InputSource, Outcome, Reach, ResolvedCall, Trigger,
    UncheckedCall,
};
use sneck_contracts::names::{HostName, RecordId};
use sneck_contracts::outbound::{Outbound, OutboundRequest, OutboundResponse};
use sneck_contracts::problem::Problem;
use sneck_contracts::storage::{Collection, Records};
use sneck_contracts::system::System;
use sneck_contracts::task::BoxFuture;
use sneck_contracts::value::Json;

use crate::harness::{Bench, Fake, entry, wait_for};

const CATALOG: &str = r#"
number = 62
id = "convert-currency"
title = "Convert currency"
does = "Uses the latest European Central Bank rates and shows their date"
enter = "Convert"
icon = "banknote"
keywords = ["money", "exchange rate"]
kind = "useful"
group = "everyday"
view = "form"
reach = "outside"
platforms = ["macos", "windows"]
credits = ["Calculated from European Central Bank rates"]

[[operations]]
id = "convert"
risk = "read"
sends_to = [{ host = "www.ecb.europa.eu" }]
output = { text = true, values = ["date", "saved"] }
ai = "always-asks"
ai_description = "Converts an amount between two currencies. For information, not payments."
timeout_ms = 15000
state = "ready"
as_you_type = true

[[operations.input]]
name = "amount"
label = "Amount"
accepts = { kind = "decimal" }

[[operations.input]]
name = "from"
label = "From"
about = "A currency code such as USD"
accepts = { kind = "text", longest = 3 }

[[operations.input]]
name = "to"
label = "To"
about = "A currency code such as INR"
accepts = { kind = "text", longest = 3 }
"#;

pub fn handlers() -> ActionHandlers {
    ActionHandlers::new("convert-currency").on("convert", Convert)
}

struct Convert;

const BANK: &str = "www.ecb.europa.eu";

async fn saved_rates(context: &Context<'_>) -> Result<Option<String>, Problem> {
    let id = RecordId::fixed("ecb-daily");
    let record = context
        .services()
        .records()
        .get(Collection::Rates, &id)
        .await?;
    Ok(record.and_then(|record| Some(record.body.0.as_str()?.to_owned())))
}

async fn download(context: &Context<'_>) -> Result<String, Problem> {
    let answer = context
        .services()
        .outbound()
        .send(OutboundRequest {
            host: HostName::fixed(BANK),
            path: "/stats/eurofxref/eurofxref-daily.xml".to_owned(),
            body: None,
            headers: Vec::new(),
            largest_answer: 100_000,
        })
        .await?;
    String::from_utf8(answer.body).map_err(|_| Problem::failed("The rates cannot be read"))
}

fn attribute<'a>(text: &'a str, name: &str) -> Option<&'a str> {
    let value = text.split_once(&format!("{name}='"))?.1;
    Some(value.split_once('\'')?.0)
}

/// Ten-thousandths, which is how exact the rates are.
fn units(text: &str) -> Option<i128> {
    let (whole, part) = text.split_once('.').unwrap_or((text, ""));
    format!("{whole}{part:0<4}").parse().ok()
}

fn rate(file: &str, currency: &str) -> Result<i128, Problem> {
    let entry = match currency {
        "EUR" => return Ok(10_000),
        _ => file.split_once(&format!("currency='{currency}'")),
    };
    entry
        .and_then(|(_, rest)| units(attribute(rest, "rate")?))
        .filter(|rate| *rate > 0)
        .ok_or_else(|| Problem::input("to", format!("{currency} is not covered")))
}

impl Handler for Convert {
    fn prepare<'a>(
        &'a self,
        input: Input,
        context: &'a Context<'a>,
    ) -> BoxFuture<'a, Result<ResolvedCall, Problem>> {
        Box::pin(async move {
            let call = context
                .call(input)
                .does("Converts with the latest saved rates");
            if context.trigger() == Trigger::Typing {
                return Ok(call);
            }
            Ok(call
                .does("Gets today's rates and converts here")
                .send(HostName::fixed(BANK), Vec::new()))
        })
    }

    fn execute<'a>(
        &'a self,
        call: UncheckedCall,
        context: &'a Context<'a>,
    ) -> BoxFuture<'a, Result<Outcome, Problem>> {
        Box::pin(async move {
            let call = call.recheck(&[])?;
            let new = match call.sends.first() {
                Some(_) => download(context).await.ok(),
                None => None,
            };
            let saved = new.is_none();
            let file = match new {
                Some(file) => {
                    let id = RecordId::fixed("ecb-daily");
                    let body = Json(file.clone().into());
                    context
                        .services()
                        .records()
                        .put(Collection::Rates, id, body)
                        .await?;
                    file
                }
                None => saved_rates(context)
                    .await?
                    .ok_or_else(|| Problem::failed("There are no saved rates yet"))?,
            };
            let input = &call.input;
            let to = input.text("to")?;
            let amount =
                units(input.text("amount")?).ok_or(Problem::input("amount", "Too long"))?;
            let (from_rate, to_rate) = (rate(&file, input.text("from")?)?, rate(&file, to)?);
            let cents = (amount * to_rate * 2 / from_rate + 100) / 200;
            let date = attribute(&file, "time").unwrap_or("unknown date");
            Ok(
                Outcome::text(format!("{}.{:02} {to}", cents / 100, cents % 100))
                    .value("date", date)
                    .value("saved", saved),
            )
        })
    }
}

const FILE: &str = "<Cube time='2026-12-22'><Cube currency='USD' rate='1.0690'/>\
                    <Cube currency='INR' rate='99.1975'/></Cube>";

#[derive(Default)]
struct Bank {
    asked: Mutex<Vec<OutboundRequest>>,
    offline: bool,
}

impl Outbound for &'static Bank {
    fn send(&self, request: OutboundRequest) -> BoxFuture<'_, Result<OutboundResponse, Problem>> {
        let host = request.host.clone();
        self.asked.lock().unwrap().push(request);
        let answer = if self.offline {
            Err(Problem::Network {
                host: host.into(),
                message: "No connection".to_owned(),
                sent: false,
            })
        } else {
            Ok(OutboundResponse {
                status: 200,
                body: FILE.into(),
            })
        };
        Box::pin(std::future::ready(answer))
    }
}

fn hundred_dollars_to(currency: &str) -> Input {
    Input::default()
        .with("amount", "100", InputSource::Typed)
        .with("from", "USD", InputSource::Typed)
        .with("to", currency, InputSource::Typed)
}

#[test]
fn asks_the_bank_on_enter_and_never_while_typing() {
    let handlers = handlers();
    let spec = entry(CATALOG, &handlers);
    let bench = Bench::new(&spec, &handlers, "convert");
    let bank: &'static Bank = Box::leak(Box::default());
    let mut fake = Fake::on(System::Macos);
    fake.outbound = Box::new(bank);

    let nothing_saved = bench.type_in(hundred_dollars_to("INR"), bench.context(&fake));
    assert!(matches!(nothing_saved, Err(Problem::Failed { .. })));
    assert!(bank.asked.lock().unwrap().is_empty());

    let context = bench.context(&fake);
    let call = bench.prepare(hundred_dollars_to("INR"), &context).unwrap();
    assert_eq!(call.reach(), Reach::Outside);
    assert!(call.sends[0].inputs.is_empty(), "the amount stays here");
    let outcome = bench.execute(call, &context).unwrap();
    assert_eq!(outcome.output.text.as_deref(), Some("9279.47 INR"));
    assert_eq!(outcome.output.values["date"], "2026-12-22".into());
    assert_eq!(outcome.output.values["saved"], false.into());

    let request = bank.asked.lock().unwrap().remove(0);
    assert_eq!(request.host.as_str(), "www.ecb.europa.eu");
    assert!(!format!("{request:?}").contains("100 "));

    let while_typing = bench
        .type_in(hundred_dollars_to("INR"), bench.context(&fake))
        .unwrap();
    assert_eq!(while_typing.output.text.as_deref(), Some("9279.47 INR"));
    assert!(bank.asked.lock().unwrap().is_empty());

    let not_covered = bench.run(hundred_dollars_to("AED"), &context).unwrap_err();
    assert_eq!(not_covered.to_string(), "AED is not covered");
}

#[test]
fn without_a_connection_it_uses_the_saved_rates_and_says_so() {
    let handlers = handlers();
    let spec = entry(CATALOG, &handlers);
    let bench = Bench::new(&spec, &handlers, "convert");
    let bank: &'static Bank = Box::leak(Box::new(Bank {
        offline: true,
        ..Bank::default()
    }));
    let mut fake = Fake::on(System::Windows);
    fake.outbound = Box::new(bank);
    let id = RecordId::fixed("ecb-daily");
    let context = bench.context(&fake);
    let put = fake.records.put(Collection::Rates, id, Json(FILE.into()));
    wait_for(put).unwrap();
    let outcome = bench.run(hundred_dollars_to("INR"), &context).unwrap();
    assert_eq!(outcome.output.text.as_deref(), Some("9279.47 INR"));
    assert_eq!(outcome.output.values["saved"], true.into());
}
