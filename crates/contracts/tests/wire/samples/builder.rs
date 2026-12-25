use std::collections::BTreeMap;

use sneck_contracts::message::Channel::Builder;
use sneck_contracts::message::builder::build::{
    BuildExtension, BuildProgress, BuildReport, BuiltTool, PrebuiltPart,
};
use sneck_contracts::names::{CommandName, ExtensionId, FileHash};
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
            prebuilt: vec![PrebuiltPart {
                folder: "rust".to_owned(),
                file: "/tmp/prebuilt/ports.exe".to_owned(),
                hash: FileHash::fixed(
                    "2c26b46b68ffc68ff99b453c1d30413413422d706483bfa0f98a5e886266e7ae",
                ),
            }],
        },
        BuildReport {
            commands: BTreeMap::from([(command.clone(), "search.js".to_owned())]),
            tools: BTreeMap::from([(
                command,
                BuiltTool {
                    file: "tools/search.js".to_owned(),
                    description: Some("Finds a color by its name".to_owned()),
                    input: Json(serde_json::json!({"type": "object"})),
                    asks: true,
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
