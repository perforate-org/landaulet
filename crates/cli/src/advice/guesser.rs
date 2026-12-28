//! Asking a program which problem a function solves.

use std::collections::BTreeMap;
use std::io::Write;
use std::process::{Command, Stdio};

use landaulet_protocol::{Guess, Questions};

use crate::Failure;

/// How probable a guess must be to be told.
const SURE: f64 = 0.8;

/// The program to ask.
pub(crate) struct Guesser {
    program: String,
    arguments: Vec<String>,
}

impl Guesser {
    /// Reads a command, whose parts have spaces between them. None if it is empty.
    pub(crate) fn new(command: &str) -> Option<Self> {
        let mut parts = command.split_whitespace().map(str::to_owned);
        Some(Self {
            program: parts.next()?,
            arguments: parts.collect(),
        })
    }

    /// What it is rather sure of, by the name of the function.
    pub(crate) fn ask(&self, questions: &Questions) -> Result<BTreeMap<String, Guess>, Failure> {
        if questions.is_empty() {
            return Ok(BTreeMap::new());
        }
        let mut child = Command::new(&self.program)
            .args(&self.arguments)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .map_err(|error| format!("`{}` does not start: {error}", self.program))?;
        let asked = serde_json::to_vec(questions)?;
        // One that stops without reading says why itself.
        let written = child.stdin.take().map(|mut input| input.write_all(&asked));
        let output = child.wait_with_output()?;
        if !output.status.success() {
            return Err(format!("`{}` failed", self.program).into());
        }
        written.transpose()?;
        let read = serde_json::from_slice(&output.stdout);
        let mut guesses: BTreeMap<String, Guess> =
            read.map_err(|error| format!("`{}`: {error}", self.program))?;
        guesses.retain(|_, guess| guess.probability() >= SURE);
        Ok(guesses)
    }
}
