//! What landaulet asks a guesser, and what that answers.
//!
//! A guesser is any program, in any language, that reads [`Questions`] as JSON from its standard
//! input, and prints a [`Guess`] for each function that solves one of the problems, by the
//! function's name.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

/// Which of the problems does each function solve?
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Questions {
    /// Each with what it is to solve it: `sorts all suffixes`.
    problems: BTreeMap<String, String>,
    /// Each with how it is written.
    functions: BTreeMap<String, String>,
}

impl Questions {
    /// Which of the problems, given with what each is, these functions solve, given with their code.
    #[must_use]
    pub fn new(
        problems: impl IntoIterator<Item = (String, String)>,
        functions: impl IntoIterator<Item = (String, String)>,
    ) -> Self {
        Self {
            problems: problems.into_iter().collect(),
            functions: functions.into_iter().collect(),
        }
    }

    /// Whether there is no function to ask about.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.functions.is_empty()
    }
}

/// The problem that a function seems to solve.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Guess {
    problem: String,
    probability: f64,
}

impl Guess {
    /// Its name among those asked about.
    #[must_use]
    pub fn problem(&self) -> &str {
        &self.problem
    }

    /// How probable it is, from 0 to 1.
    #[must_use]
    pub fn probability(&self) -> f64 {
        self.probability
    }
}
