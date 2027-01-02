//! What a driver tells landaulet, and what landaulet asks of it.
//!
//! A driver is any program, in any language, that holds the functions to measure:
//!
//! - `driver describe` prints a [`Description`] as JSON: each function, the cost it declares and
//!   the inputs to measure it on.
//! - `driver run <function> <average|worst|amortized> <fresh|work> <rounds> [<size>=<value> ...]` builds one
//!   input of those sizes and goes through the rounds. A `work` round readies what the function
//!   is given and calls it; a `fresh` round only readies it. See [`Run`].
//! - `driver batch` (optional, advertised via [`Description::batch_marker`]) reads JSON arrays of
//!   `run` arguments from standard input, one per line, parses them up front, and runs them in
//!   sequence in one process, calling the `batch_marker` symbol immediately before and after each
//!   run's rounds loop (excluding input construction and teardown) so Callgrind can dump and reset
//!   counters around every run.
//! - `driver observe <function> <average|worst|amortized> <fresh|work> <rounds> [<size>=<value> ...]`
//!   (optional, advertised via [`Description::observer`]) calls the function once and prints
//!   as JSON what each call within it was given and gave. Nothing has to be written
//!   in the functions for it. `functions` is a list of `{"name": ..., "inputs": [...]}`, the inputs
//!   being the names of the parameters and of the variables outside that it uses. `calls`, null if
//!   there were too many, is a list of `[function, within, inputs, result, changed, instructions]`
//!   in the order in which they started: the function and the call that it was made in by their
//!   places, a number for what each input held and for the result, the same for what holds the
//!   same, 0 for no result and null for what cannot be read, whether an input held something else
//!   at the end or null, and the instructions with those of the calls within. `held` (optional) says
//!   by the number of a value how many elements it holds, if not one, or null where that cannot be
//!   told, and `fresh` (optional) how many of those were not in what the same input held in the call
//!   before, if fewer. A function may have `fixed` beside its inputs: how many elements each of them
//!   holds in every call, or null. Where a loop or the language itself goes through data, that may be
//!   told as a call too, after all the others, of a function named after the one that it is in, as
//!   `name, for data`. Such a function may have `uses`: what is done with each input for each element
//!   of the data, `equal`, `order` or `place` if it is only compared, by whether it is the same as
//!   something in the element, comes before or after that, or before or after the element's place,
//!   `free` if the same is done whatever the element holds, and `mixed` for anything else. What that
//!   comes to may be told as `asks`, or null: `{"gathers": ..., "each": ...}`, with what is told of
//!   each element, given what is asked for, and whether the `least`, the `most` or the `sum` of that
//!   is taken, or `any` elements of which it is so. It is the `distance` of two numbers, of two points
//!   in the `plane` or of two `points` of any dimension, the value of a `line`, the inner product
//!   with a vector of two numbers, a `direction`, or of more, a `product`, a `polynomial` of a fixed
//!   degree, a `power` as high as the element's place, times the element, a `wave`, a `gaussian`, how
//!   many `bits` differ, the exclusive or, `xor`, the greatest common `divisor`, or whether the
//!   element holds it, a `member`.
//! - `driver given <function> <average|worst|amortized> <fresh|work> <rounds> [<size>=<value> ...]`
//!   (optional, advertised via [`Varying::Giver`]) readies the input and prints as JSON the
//!   sequences in it, as [`Given`]. Such a driver takes `with <JSON>` after the sizes of a run too:
//!   the same with other values, which it puts in the place of its own each time that it has
//!   readied the input. It also has `driver counts`, which reads the arguments of runs as `batch`
//!   does and prints a line for each: what `count` does, or `null` if the function fails, or takes
//!   so long on values that are not the driver's own that it may never end.
//! - A driver whose program has debug information needs none of that. If it names a function as
//!   [`Varying::Marker`], and calls it with the address of the input each time that it
//!   has readied that, landaulet reads the sequences from memory there. `with <JSON>` is then a
//!   list of [`Patch`]es: bytes to write into the input after that. The driver calls the function
//!   once more when they are written.
//!
//! Landaulet counts the instructions of whole runs. The start of the program is the same whatever
//! the number of rounds, and the readying is the same with the call and without, so both cancel:
//! one call costs `((work(2r) - work(r)) - (fresh(2r) - fresh(r))) / r`.
//!
//! An `amortized` run starts on an empty input, without sizes, and each call works on what the one
//! before left: a list that grows with every push. The calls up to the r-th cost
//! `(work(r) - work(0)) - (fresh(r) - fresh(0))` together, and a call that costs far more than the
//! others is found by comparing such sums.
//!
//! Landaulet does not count a function again that did not change since the last time. It compares the
//! machine code that ran, so a driver that an interpreter runs has to name the files it is made of
//! as `sources`: a change of one of them counts as a change of every function.
//!
//! Landaulet runs a function on other sizes than those described too, to find where its cost
//! changes. They are whole numbers if those described are.

mod given;
mod guess;
mod run;

use std::collections::BTreeMap;

use landaulet_core::{Declaration, DeclarationError, Sizes};
use serde::{Deserialize, Serialize};

pub use given::{Given, Instead, Patch, Values};
pub use guess::{Guess, Questions};
pub use run::{Part, Run, RunError};

/// The functions that a driver holds.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Description {
    language: String,
    functions: Vec<Function>,
    /// The files that the functions may be made of. None if it is only the program's machine code.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    sources: Vec<String>,
    /// The symbol whose entry separates runs in a `batch` invocation, if the driver supports it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    batch_marker: Option<String>,
    /// Name of the driver's own deterministic `count` backend (e.g. `sys.monitoring`, `wasm-fuel`),
    /// if the driver supports `driver count <run-args...>`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    counter: Option<String>,
    /// What the driver observes calls with, if it supports `driver observe <run-args...>`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    observer: Option<String>,
    /// What the driver reads its inputs with, if it supports `driver given <run-args...>`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    giver: Option<String>,
    /// The function that is called with the address of each input readied, if the driver has one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    input_marker: Option<String>,
}

/// How other values are put into the inputs of a driver.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Varying<'a> {
    /// The driver supports `driver given`, runs `with` other values and `driver counts`. The name is
    /// that of what it reads its inputs with.
    Giver(&'a str),
    /// It runs `with` other bytes, and calls a function whose name contains this with the address of
    /// each input that it has readied. Where the type of that says nothing, as in C, the addresses of
    /// the functions follow that work on it, ready it again, make it and drop it, or 0 for none.
    Marker(&'a str),
}

/// Deterministic counts reported directly by a driver via `driver count <run-args...>`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Counted {
    instructions: u64,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    metrics: BTreeMap<String, u64>,
}

impl Counted {
    /// A count of deterministic instructions (or bytecode steps / fuel units).
    #[must_use]
    pub fn new(instructions: u64) -> Self {
        Self {
            instructions,
            metrics: BTreeMap::new(),
        }
    }

    /// Attaches a named deterministic metric count (e.g. `"space"`, `"allocs"`).
    #[must_use]
    pub fn with_metric(mut self, name: impl Into<String>, value: u64) -> Self {
        self.metrics.insert(name.into(), value);
        self
    }

    /// The primary instruction (or step / fuel) count.
    #[must_use]
    pub fn instructions(&self) -> u64 {
        self.instructions
    }

    /// A named deterministic metric count, if reported.
    #[must_use]
    pub fn metric(&self, name: &str) -> Option<u64> {
        self.metrics.get(name).copied()
    }

    /// All named deterministic metric counts reported by the driver.
    pub fn metrics(&self) -> impl Iterator<Item = (&str, u64)> {
        self.metrics
            .iter()
            .map(|(name, value)| (name.as_str(), *value))
    }
}

impl Description {
    /// The functions of a driver written in `language`, which picks the standard library's costs.
    #[must_use]
    pub fn new(language: &str, functions: Vec<Function>) -> Self {
        Self {
            language: language.to_owned(),
            functions,
            sources: Vec::new(),
            batch_marker: None,
            counter: None,
            observer: None,
            giver: None,
            input_marker: None,
        }
    }

    /// Advertises what the driver calls for landaulet to notice: before and after each run of a
    /// `batch`, a function whose name matches `batch`, and each time that it has readied an input,
    /// one whose name contains `input`, with the address of that. Runs `with` bytes put into it
    /// have them put there then.
    #[must_use]
    pub fn with_markers(self, batch: &str, input: &str) -> Self {
        Self {
            batch_marker: Some(batch.to_owned()),
            input_marker: Some(input.to_owned()),
            ..self
        }
    }

    /// The symbol whose entry separates runs in `batch` mode, if the driver supports it.
    #[must_use]
    pub fn batch_marker(&self) -> Option<&str> {
        self.batch_marker.as_deref()
    }

    /// Advertises that this driver supports `driver count <run-args...>` using `name`.
    #[must_use]
    pub fn with_counter(mut self, name: impl Into<String>) -> Self {
        self.counter = Some(name.into());
        self
    }

    /// The driver's self-counting backend name, if it supports `driver count`.
    #[must_use]
    pub fn counter(&self) -> Option<&str> {
        self.counter.as_deref()
    }

    /// What the driver observes calls with, if it supports `driver observe`.
    #[must_use]
    pub fn observer(&self) -> Option<&str> {
        self.observer.as_deref()
    }

    /// How other values are put into its inputs, if there is a way.
    #[must_use]
    pub fn varying(&self) -> Option<Varying<'_>> {
        let giver = self.giver.as_deref().map(Varying::Giver);
        giver.or_else(|| self.input_marker.as_deref().map(Varying::Marker))
    }

    /// The files whose change may change what a function costs, if the driver is more than its
    /// machine code: the source files that an interpreter reads.
    pub fn sources(&self) -> impl Iterator<Item = &str> {
        self.sources.iter().map(String::as_str)
    }

    /// The language, in lower case: `rust`, `python`.
    #[must_use]
    pub fn language(&self) -> &str {
        &self.language
    }

    /// The functions, each with the cost it declares.
    ///
    /// # Errors
    ///
    /// When a declaration cannot be read, or has a constant without a value.
    pub fn declared(&self) -> Result<Vec<(&Function, Declaration)>, DeclarationError> {
        let functions = self.functions.iter();
        functions
            .map(|function| Ok((function, function.declaration()?)))
            .collect()
    }
}

/// The cost a function declares, as written: `if d <= INLINE_MAX { d } else { 1 }, worst: d`. See
/// [`Declaration::read`].
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Declared {
    cost: String,
    /// The values of the constants in it.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    constants: BTreeMap<String, f64>,
}

impl Declared {
    /// The declaration as written.
    #[must_use]
    pub fn new(cost: &str, constants: impl IntoIterator<Item = (String, f64)>) -> Self {
        Self {
            cost: cost.to_owned(),
            constants: constants.into_iter().collect(),
        }
    }

    /// The declaration, read.
    ///
    /// # Errors
    ///
    /// When it cannot be read, or has a constant without a value.
    pub fn read(&self, name: &str) -> Result<Declaration, DeclarationError> {
        Declaration::read(name, &self.cost, &|name| self.constants.get(name).copied())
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
    /// How to call it many times in a row, if the driver can.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    row: Option<Row>,
    /// How it is written, if the driver knows.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    code: Option<String>,
}

/// Many calls in a row, the first on an empty input.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Row {
    size: String,
    calls: u32,
}

impl Row {
    /// Up to `calls` calls, each of which adds one to `size`.
    #[must_use]
    pub fn new(size: &str, calls: u32) -> Self {
        Self {
            size: size.to_owned(),
            calls,
        }
    }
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
            row: None,
            code: None,
        }
    }

    /// The function with how it is written.
    #[must_use]
    pub fn written(self, code: Option<String>) -> Self {
        Self { code, ..self }
    }

    /// How it is written, if the driver knows.
    #[must_use]
    pub fn code(&self) -> Option<&str> {
        self.code.as_deref()
    }

    /// The function, which can also be called many times in a row.
    #[must_use]
    pub fn in_a_row(self, row: Option<Row>) -> Self {
        Self { row, ..self }
    }

    /// The numbers of calls in a row to measure, doubled each time, with what the size is after
    /// them. None if the driver cannot make them.
    pub fn rows(&self) -> impl Iterator<Item = (u32, Sizes)> {
        self.row.iter().flat_map(|row| {
            let doubled = std::iter::successors(Some(1_u32), |calls| calls.checked_mul(2));
            let within = doubled.take_while(|calls| *calls <= row.calls);
            within.map(|calls| {
                (
                    calls,
                    [(row.size.as_str(), f64::from(calls))]
                        .into_iter()
                        .collect(),
                )
            })
        })
    }

    /// The function's name.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// The cost it declares, as written.
    #[must_use]
    pub fn declared(&self) -> &Declared {
        &self.declared
    }

    /// The cost it declares, read, and with every size that its inputs have.
    ///
    /// # Errors
    ///
    /// When it cannot be read, or has a constant without a value.
    pub fn declaration(&self) -> Result<Declaration, DeclarationError> {
        let declaration = self.declared.read(&self.name)?;
        let sizes = self.points.iter().take(1).flat_map(BTreeMap::keys);
        Ok(declaration.on(sizes.map(String::as_str)))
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
