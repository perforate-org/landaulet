//! Building a Cargo driver target (`--example` or `--bin`) and locating its executable.

use std::path::{Path, PathBuf};
use std::process::Command;

use serde::Deserialize;

use crate::Failure;
use crate::measured::count::Driver;

/// Which kind of Cargo target to build as a driver.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum TargetKind {
    Bin,
    Example,
}

/// A Cargo target built on demand as a driver.
#[derive(Clone)]
pub(crate) struct CargoTarget {
    kind: TargetKind,
    name: String,
    package: Option<String>,
    profile: Option<String>,
}

#[derive(Deserialize)]
struct Message {
    reason: String,
    #[serde(default)]
    target: Option<Target>,
    #[serde(default)]
    executable: Option<String>,
}

#[derive(Deserialize)]
struct Target {
    name: String,
    #[serde(default)]
    kind: Vec<String>,
}

#[derive(Deserialize)]
struct Metadata {
    target_directory: PathBuf,
}

fn cargo() -> Command {
    Command::new(std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into()))
}

impl CargoTarget {
    pub(crate) fn new(
        kind: TargetKind,
        name: String,
        package: Option<String>,
        profile: Option<String>,
    ) -> Self {
        Self {
            kind,
            name,
            package,
            profile,
        }
    }

    /// Builds the target with Cargo and returns the resulting driver executable.
    pub(crate) fn build(&self) -> Result<Driver, Failure> {
        self.build_by(cargo())
    }

    /// The same from the files of another version in another directory. What is built is kept apart:
    /// Cargo takes a workspace for the same wherever it is, and would not build again what it has of
    /// one with older files.
    pub(crate) fn build_in(&self, directory: &Path) -> Result<Driver, Failure> {
        let output = cargo()
            .args(["metadata", "--format-version=1", "--no-deps"])
            .output()?;
        let metadata: Metadata = serde_json::from_slice(&output.stdout).map_err(|_| {
            let said = String::from_utf8_lossy(&output.stderr);
            format!("`cargo metadata` failed:\n{said}")
        })?;
        let mut command = cargo();
        command.current_dir(directory).env(
            "CARGO_TARGET_DIR",
            metadata.target_directory.join("landaulet-since"),
        );
        self.build_by(command)
    }

    fn build_by(&self, mut command: Command) -> Result<Driver, Failure> {
        command.args(["build", "--message-format=json-render-diagnostics"]);
        let profile = self.profile.as_deref().unwrap_or("release");
        command.args(["--profile", profile]);
        // The calls within are told by it, and the machine code stays the same.
        let debug = profile.to_uppercase().replace('-', "_");
        let debug = format!("CARGO_PROFILE_{debug}_DEBUG");
        if std::env::var_os(&debug).is_none() {
            command.env(debug, "full");
        }
        if let Some(package) = &self.package {
            command.args(["--package", package]);
        }
        match self.kind {
            TargetKind::Bin => command.args(["--bin", &self.name]),
            TargetKind::Example => command.args(["--example", &self.name]),
        };
        let output = command
            .output()
            .map_err(|error| format!("`cargo build` does not start: {error}"))?;
        if !output.status.success() {
            let said = String::from_utf8_lossy(&output.stderr);
            return Err(format!("`cargo build` failed:\n{said}").into());
        }
        let stdout = String::from_utf8_lossy(&output.stdout);
        let executable = self.find_executable(&stdout).ok_or_else(|| {
            format!(
                "`cargo build` produced no executable for {} `{}`",
                self.kind_label(),
                self.name
            )
        })?;
        Ok(Driver::new(executable, Vec::new()))
    }

    fn kind_label(&self) -> &'static str {
        match self.kind {
            TargetKind::Bin => "bin",
            TargetKind::Example => "example",
        }
    }

    fn find_executable(&self, stdout: &str) -> Option<String> {
        let wanted = self.kind_label();
        stdout.lines().rev().find_map(|line| {
            let message: Message = serde_json::from_str(line).ok()?;
            let target = message.target?;
            let matches = message.reason == "compiler-artifact"
                && target.name == self.name
                && target.kind.iter().any(|kind| kind == wanted);
            matches.then_some(message.executable).flatten()
        })
    }
}
