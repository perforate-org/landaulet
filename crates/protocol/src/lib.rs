//! What a driver tells landaulet, and what landaulet asks of it.
//!
//! A driver is any program, in any language, that holds the functions to measure:
//!
//! - `driver describe` prints a [`Description`] as JSON: each function, the cost it declares and
//!   the inputs to measure it on.
//! - `driver run <function> <average|worst> <fresh|work> <rounds> [<size>=<value> ...]` builds one
//!   input of those sizes and goes through the rounds. A `work` round readies what the function
//!   is given and calls it; a `fresh` round only readies it. See [`Run`].
//!
//! Landaulet counts the instructions of whole runs. The start of the program is the same whatever
//! the number of rounds, and the readying is the same with the call and without, so both cancel:
//! one call costs `((work(2r) - work(r)) - (fresh(2r) - fresh(r))) / r`.

mod run;

use std::collections::BTreeMap;

use landaulet_core::{Declaration, DeclarationError, Sizes};
use serde::{Deserialize, Serialize};

pub use run::{Part, Run, RunError};

/// The functions that a driver holds.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Description {
    language: String,
    functions: Vec<Function>,
}

impl Description {
    /// The functions of a driver written in `language`, which picks the standard library's costs.
    #[must_use]
    pub fn new(language: &str, functions: Vec<Function>) -> Self {
        Self {
            language: language.to_owned(),
            functions,
        }
    }

    /// The language, in lower case: `rust`, `python`.
    #[must_use]
    pub fn language(&self) -> &str {
        &self.language
    }

    /// The functions.
    #[must_use]
    pub fn functions(&self) -> &[Function] {
        &self.functions
    }
}

/// The cost a function declares, as written.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Declared {
    average: String,
    /// Left out where the worst grows as the average does.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    worst: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    amortized: Option<String>,
}

impl Declared {
    /// The formulas as written.
    #[must_use]
    pub fn new(average: &str, worst: Option<&str>, amortized: Option<&str>) -> Self {
        Self {
            average: average.to_owned(),
            worst: worst.map(str::to_owned),
            amortized: amortized.map(str::to_owned),
        }
    }

    /// The formulas, read.
    ///
    /// # Errors
    ///
    /// When one of them cannot be read.
    pub fn read(&self, name: &str) -> Result<Declaration, DeclarationError> {
        Declaration::new(
            name,
            &self.average,
            self.worst.as_deref(),
            self.amortized.as_deref(),
        )
    }
}

/// One function to measure.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Function {
    name: String,
    #[serde(flatten)]
    declared: Declared,
    rounds: u32,
    points: Vec<BTreeMap<String, f64>>,
    /// The sizes at which the driver can build the dearest input, if it knows one.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    worst_points: Vec<BTreeMap<String, f64>>,
}

impl Function {
    /// A function measured over `rounds` calls on inputs of the sizes `points`, and on its dearest
    /// inputs of the sizes `worst_points`.
    #[must_use]
    pub fn new(
        name: &str,
        declared: Declared,
        rounds: u32,
        points: &[Sizes],
        worst_points: &[Sizes],
    ) -> Self {
        let plain = |sizes: &Sizes| {
            sizes
                .iter()
                .map(|(name, size)| (name.to_owned(), size))
                .collect()
        };
        Self {
            name: name.to_owned(),
            declared,
            rounds,
            points: points.iter().map(plain).collect(),
            worst_points: worst_points.iter().map(plain).collect(),
        }
    }

    /// The function's name.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// The cost it declares.
    #[must_use]
    pub fn declared(&self) -> &Declared {
        &self.declared
    }

    /// How many calls the shorter of two runs makes.
    #[must_use]
    pub fn rounds(&self) -> u32 {
        self.rounds
    }

    /// The sizes of its usual inputs.
    pub fn points(&self) -> impl Iterator<Item = Sizes> {
        read(&self.points)
    }

    /// The sizes of its dearest inputs.
    pub fn worst_points(&self) -> impl Iterator<Item = Sizes> {
        read(&self.worst_points)
    }
}

fn read(points: &[BTreeMap<String, f64>]) -> impl Iterator<Item = Sizes> {
    points.iter().map(|point| {
        point
            .iter()
            .map(|(name, &size)| (name.clone(), size))
            .collect()
    })
}
