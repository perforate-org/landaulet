//! Asking another program, which may be written in any language.

use std::io::Write;
use std::process::{Command, Stdio};

use serde::Serialize;
use serde::de::DeserializeOwned;

use crate::Failure;

/// A program that reads a question as JSON from its standard input, and prints the answer as JSON.
pub(crate) struct Program {
    name: String,
    arguments: Vec<String>,
}

impl Program {
    /// Reads a command, whose parts have spaces between them. None if it is empty.
    pub(crate) fn new(command: &str) -> Option<Self> {
        let mut parts = command.split_whitespace().map(str::to_owned);
        Some(Self {
            name: parts.next()?,
            arguments: parts.collect(),
        })
    }

    pub(crate) fn ask<T: DeserializeOwned>(&self, question: &impl Serialize) -> Result<T, Failure> {
        let mut child = Command::new(&self.name)
            .args(&self.arguments)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .map_err(|error| format!("`{}` does not start: {error}", self.name))?;
        let asked = serde_json::to_vec(question)?;
        // One that stops without reading says why itself.
        let written = child.stdin.take().map(|mut input| input.write_all(&asked));
        let output = child.wait_with_output()?;
        if !output.status.success() {
            return Err(format!("`{}` failed", self.name).into());
        }
        written.transpose()?;
        let read = serde_json::from_slice(&output.stdout);
        Ok(read.map_err(|error| format!("`{}`: {error}", self.name))?)
    }
}
