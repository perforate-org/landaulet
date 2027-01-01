//! Asking a program which problem a function solves.

use std::collections::BTreeMap;

use landaulet_protocol::{Guess, Questions};

use crate::Failure;
use crate::measured::asked::Program;

/// How probable a guess must be to be told.
const SURE: f64 = 0.8;

/// The program to ask.
pub(crate) struct Guesser(Program);

impl Guesser {
    pub(crate) fn new(program: Program) -> Self {
        Self(program)
    }

    /// What it is rather sure of, by the name of the function.
    pub(crate) fn ask(&self, questions: &Questions) -> Result<BTreeMap<String, Guess>, Failure> {
        if questions.is_empty() {
            return Ok(BTreeMap::new());
        }
        let mut guesses: BTreeMap<String, Guess> = self.0.ask(questions)?;
        guesses.retain(|_, guess| guess.probability() >= SURE);
        Ok(guesses)
    }
}
