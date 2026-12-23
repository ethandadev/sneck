//! Whether the programs that ship inside Sneck start on this computer.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use serde::Deserialize;

use crate::outcome::{Outcome, Version};

const SCRIPT: &str = include_str!("programs.mjs");

pub struct Programs {
    pub node: PathBuf,
    pub esbuild: PathBuf,
    /// A native module for Node, compressed.
    pub module: PathBuf,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Found {
    node: String,
    esbuild: Option<String>,
    esbuild_error: Option<i64>,
    module: bool,
}

impl Programs {
    /// Where the package puts them, seen from the main program.
    pub fn beside(program: &Path) -> Option<Self> {
        let folder = program.parent()?;
        Some(if cfg!(target_os = "macos") {
            let contents = folder.parent()?;
            Self {
                node: contents.join("Helpers/node"),
                esbuild: contents.join("Helpers/esbuild"),
                module: contents.join("Resources/module.node.gz"),
            }
        } else {
            let suffix = std::env::consts::EXE_SUFFIX;
            Self {
                node: folder.join(format!("node{suffix}")),
                esbuild: folder.join(format!("esbuild{suffix}")),
                module: folder.join("module.node.gz"),
            }
        })
    }

    /// `folder` is a folder of our own for files that are removed again.
    pub fn check(&self, folder: &Path) -> Outcome {
        let script = folder.join("programs.mjs");
        if std::fs::write(&script, SCRIPT).is_err() {
            return Outcome::stopped("no folder to work in");
        }
        let result = hidden(&self.node)
            .arg(&script)
            .args([&self.esbuild, &self.module])
            .arg(folder)
            .stdin(Stdio::null())
            .stderr(Stdio::null())
            .output();
        let _ = std::fs::remove_file(&script);
        let _ = std::fs::remove_file(folder.join("module.node"));

        let output = match result {
            Ok(output) => output,
            Err(error) => {
                let number = error.raw_os_error().unwrap_or_default();
                return Outcome::passed_if(false)
                    .with("node", false)
                    .with("node error", i64::from(number));
            }
        };
        let Ok(found) = serde_json::from_slice::<Found>(&output.stdout) else {
            let code = output.status.code().unwrap_or_default();
            return Outcome::passed_if(false)
                .with("node", false)
                .with("node exit code", i64::from(code));
        };
        let mut outcome = Outcome::passed_if(found.esbuild.is_some() && found.module)
            .with("node", Version::new(&found.node));
        outcome = match &found.esbuild {
            Some(version) => outcome.with("esbuild", Version::new(version)),
            None => outcome.with("esbuild", false),
        };
        if let Some(error) = found.esbuild_error {
            outcome = outcome.with("esbuild error", error);
        }
        outcome.with("native module", found.module)
    }
}

/// A command that opens no console window on Windows.
pub fn hidden(program: &Path) -> Command {
    #[allow(unused_mut, reason = "only Windows changes it")]
    let mut command = Command::new(program);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(windows::Win32::System::Threading::CREATE_NO_WINDOW.0);
    }
    command
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::outcome::Verdict;

    #[test]
    fn a_missing_node_fails_with_the_error_number() {
        let folder = tempfile::tempdir().unwrap();
        let nowhere = |name| folder.path().join(name);
        let programs = Programs {
            node: nowhere("node"),
            esbuild: nowhere("esbuild"),
            module: nowhere("module.node.gz"),
        };
        let outcome = programs.check(folder.path());
        assert_eq!(outcome.verdict, Verdict::Fail);
        assert_eq!(outcome.facts(), ["node no", "node error 2"]);
        assert!(!nowhere("programs.mjs").exists());
    }
}
