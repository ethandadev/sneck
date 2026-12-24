//! Writes the TypeScript that `packages/contracts/src/index.ts` holds.
//!
//! Every type is written as serde writes it to JSON. Fields keep their Rust
//! names. A field that may be missing is optional and may also be null.

use std::collections::BTreeMap;
use std::fmt::Write;

use ts_rs::{Config, TS, TypeVisitor};

use crate::action::{ActionSpec, Input, OperationSpec, Output};
use crate::message::interface::strip::HIGHEST_STRIP;
use crate::message::{Channel, Frame, MOST_OPEN_REQUESTS, Method, PROTOCOL};
use crate::settings;
use crate::storage::Collection;
use crate::tokens::{TOKENS, property};
use crate::{approval, outbound, view};

const HEADER: &str = "\
// Written by crates/contracts from the Rust types. Do not edit it by hand.
// SNECK_WRITE=1 scripts/with-compile-lock.sh cargo test -p sneck-contracts --test wire
";

/// The types found so far, by name.
pub struct Definitions {
    config: Config,
    found: BTreeMap<String, String>,
}

impl Definitions {
    fn new() -> Self {
        Self {
            // Every whole number we send stays below 2^53.
            config: Config::new().with_large_int("number"),
            found: BTreeMap::new(),
        }
    }

    /// Adds a type and everything it is made of. Panics if two types have the
    /// same name, because the second would hide the first.
    pub(crate) fn add<T: TS + 'static + ?Sized>(&mut self) {
        T::visit_generics(self);
        // Numbers, lists and other built-in types have no definition.
        if T::output_path().is_none() {
            return;
        }
        let name = T::ident(&self.config);
        let docs = T::docs().unwrap_or_default();
        let text = format!("{docs}export {}\n", T::decl(&self.config));
        if let Some(known) = self.found.get(&name) {
            assert!(*known == text, "two types are called {name}");
            return;
        }
        self.found.insert(name, text);
        T::visit_dependencies(self);
    }
}

impl Definitions {
    pub(crate) fn name<T: TS + 'static>(&self) -> String {
        T::name(&self.config)
    }
}

impl TypeVisitor for Definitions {
    fn visit<T: TS + 'static + ?Sized>(&mut self) {
        self.add::<T>();
    }
}

/// The whole file.
pub fn definitions() -> String {
    let mut types = Definitions::new();
    types.add::<ActionSpec>();
    types.add::<OperationSpec>();
    types.add::<Input>();
    types.add::<Output>();
    types.add::<Collection>();
    types.add::<Frame>();
    types.add::<outbound::NetworkLogEntry>();
    for method in Channel::ALL.into_iter().flat_map(Channel::methods) {
        (method.define)(&mut types);
    }
    let mut all_settings = String::new();
    for setting in settings::ALL {
        let type_name = setting.define(&mut types);
        let _ = writeln!(all_settings, "  \"{}\": {type_name};", setting.key());
    }

    let mut out = HEADER.to_owned();
    write_constants(&mut out);
    for channel in Channel::ALL {
        write_methods(&mut out, &types.config, channel);
    }
    let _ = write!(
        out,
        "\n/** Every setting by its key. */\nexport type Settings = {{\n{all_settings}}};\n"
    );
    for text in types.found.values() {
        let _ = write!(out, "\n{text}");
    }
    // Fields without a comment leave spaces at the end of a line.
    let lines: Vec<_> = out.lines().map(str::trim_end).collect();
    lines.join("\n") + "\n"
}

fn write_constants(out: &mut String) {
    let milliseconds = |time: std::time::Duration| time.as_millis();
    let limits = [
        ("PROTOCOL", u128::from(PROTOCOL)),
        ("MOST_OPEN_REQUESTS", MOST_OPEN_REQUESTS as u128),
        ("INTERFACE_LIMIT", u128::from(Channel::Interface.limit())),
        ("EXTENSION_LIMIT", u128::from(Channel::Extension.limit())),
        ("BUILDER_LIMIT", u128::from(Channel::Builder.limit())),
        ("MOST_NODES", view::MOST_NODES as u128),
        ("DEEPEST_NODE", view::DEEPEST_NODE as u128),
        ("DEEPEST_MENU", view::DEEPEST_MENU as u128),
        ("LARGEST_PICTURE", view::LARGEST_PICTURE as u128),
        ("MOST_BUTTONS", view::MOST_BUTTONS as u128),
        ("HIGHEST_STRIP", u128::from(HIGHEST_STRIP)),
        ("HOLD_MS", milliseconds(approval::HOLD)),
        ("CARD_DEAF_MS", milliseconds(approval::CARD_DEAF)),
        ("APPROVAL_LIFETIME_MS", milliseconds(approval::LIFETIME)),
    ];
    out.push('\n');
    for (name, value) in limits {
        let _ = writeln!(out, "export const {name} = {value};");
    }
    let _ = writeln!(
        out,
        "export const PICTURE_SCHEME = \"{}\";",
        view::PICTURE_SCHEME
    );
    out.push_str("\n/** Each design token and the custom property that holds its value. */\n");
    out.push_str("export const tokens = {\n");
    for group in TOKENS {
        for token in group.tokens {
            let _ = writeln!(out, "  \"{token}\": \"{}\",", property(token));
        }
    }
    out.push_str("} as const;\n\n");
    for group in TOKENS {
        let names: Vec<_> = group
            .tokens
            .iter()
            .map(|name| format!("\"{name}\""))
            .collect();
        let _ = writeln!(
            out,
            "export type {}Token = {};",
            group.name,
            names.join(" | ")
        );
    }
}

fn write_methods(out: &mut String, config: &Config, channel: Channel) {
    let mut write_map = |title: &str, methods: Vec<&Method>| {
        let _ = writeln!(out, "\nexport type {channel:?}{title} = {{");
        for method in methods {
            let senders: Vec<_> = method
                .senders
                .iter()
                .map(|sender| serde_json::to_string(sender).unwrap_or_default())
                .collect();
            let _ = writeln!(out, "  \"{}\": {{", method.name);
            let _ = writeln!(out, "    from: {};", senders.join(" | "));
            let _ = writeln!(out, "    params: {};", (method.params)(config));
            if method.is_request {
                let _ = writeln!(out, "    reply: {};", (method.reply)(config));
            }
            out.push_str("  };\n");
        }
        out.push_str("};\n");
    };
    let (requests, notices) = channel.methods().partition(|method| method.is_request);
    write_map("Requests", requests);
    write_map("Notices", notices);
}
