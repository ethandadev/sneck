use std::collections::BTreeMap;

use sneck_contracts::message::Channel::Builder;
use sneck_contracts::message::builder::build::{
    BuildExtension, BuildProgress, BuildReport, BuiltTool,
};
use sneck_contracts::names::{CommandName, ExtensionId};
use sneck_contracts::system::System;
use sneck_contracts::value::Json;

use super::Samples;

pub fn add(samples: &mut Samples) {
    let command = CommandName::fixed("search");
    samples.request(
        Builder,
        BuildExtension {
            extension: ExtensionId::fixed("color-names"),
            commit: "0123456789abcdef0123456789abcdef01234567".to_owned(),
            source: "/tmp/source".to_owned(),
            output: "/tmp/output".to_owned(),
            system: System::Windows,
        },
        BuildReport {
            commands: BTreeMap::from([(command.clone(), "search.js".to_owned())]),
            tools: BTreeMap::from([(
                command,
                BuiltTool {
                    file: "tools/search.js".to_owned(),
                    description: Some("Finds a color by its name".to_owned()),
                    input: Json(serde_json::json!({"type": "object"})),
                },
            )]),
            raycast_addresses: Vec::new(),
            warnings: vec!["AI.ask is not supported yet".to_owned()],
        },
    );
    samples.notice(
        Builder,
        BuildProgress {
            text: "Bundling search".to_owned(),
            done: 1,
            total: 4,
        },
    );
}
