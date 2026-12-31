//! The calls within a measured function, as seen from outside.

use std::collections::BTreeMap;

use serde::Deserialize;

/// What `driver observe` prints: the calls within one call of a function, itself among them.
///
/// Values are told by numbers, the same for those that hold the same.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
pub(crate) struct Observed {
    functions: Vec<ObservedFunction>,
    /// None if there were too many to look at.
    calls: Option<Vec<ObservedCall>>,
    /// How many elements each value holds, by its number, if not one. None where that cannot be told.
    #[serde(default)]
    held: BTreeMap<u32, Option<u32>>,
    /// What the function called costs, if not all that it runs is that of the calls.
    #[serde(skip)]
    cost: Option<f64>,
}

/// A function that was called.
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub(crate) struct ObservedFunction {
    name: String,
    /// What its result may depend on: the names of its parameters, and of the variables outside
    /// it that it uses.
    inputs: Vec<String>,
    /// How many elements each input holds whatever the call, where its type says so.
    #[serde(default)]
    fixed: Vec<Option<u32>>,
}

/// One call: `[function, within, inputs, result, changed, instructions]`, in the order in which
/// they started.
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub(crate) struct ObservedCall(
    usize,
    Option<usize>,
    Vec<Option<u32>>,
    Option<u32>,
    Option<bool>,
    f64,
);

impl Observed {
    pub(crate) fn new(functions: Vec<ObservedFunction>, calls: Vec<ObservedCall>) -> Self {
        Self {
            functions,
            calls: Some(calls),
            held: BTreeMap::new(),
            cost: None,
        }
    }

    pub(crate) fn holding(self, held: BTreeMap<u32, Option<u32>>) -> Self {
        Self { held, ..self }
    }

    pub(crate) fn with_cost(self, cost: Option<f64>) -> Self {
        Self { cost, ..self }
    }

    /// The instructions of the whole.
    pub(crate) fn cost(&self) -> f64 {
        let calls = self.calls.iter().flatten();
        let outermost = calls.filter(|call| call.within().is_none());
        let of_calls = || outermost.map(ObservedCall::instructions).sum();
        self.cost
            .filter(|cost| *cost > 0.0)
            .unwrap_or_else(of_calls)
    }

    /// The functions called.
    pub(crate) fn functions(&self) -> &[ObservedFunction] {
        &self.functions
    }

    /// How many elements the value with the number holds. None if that cannot be told.
    pub(crate) fn held(&self, value: u32) -> Option<f64> {
        self.held
            .get(&value)
            .copied()
            .unwrap_or(Some(1))
            .map(f64::from)
    }

    /// The calls, in the order in which they started. None if there were too many to see all.
    pub(crate) fn calls(&self) -> Option<&[ObservedCall]> {
        self.calls.as_deref()
    }
}

impl ObservedFunction {
    pub(crate) fn new(name: &str, inputs: Vec<String>) -> Self {
        Self {
            name: name.to_owned(),
            inputs,
            fixed: Vec::new(),
        }
    }

    pub(crate) fn holding(self, fixed: Vec<Option<u32>>) -> Self {
        Self { fixed, ..self }
    }

    /// How many elements an input holds in every call. None if that differs, or is not known.
    pub(crate) fn fixed(&self, input: usize) -> Option<f64> {
        self.fixed.get(input).copied().flatten().map(f64::from)
    }

    /// The function's name.
    pub(crate) fn name(&self) -> &str {
        &self.name
    }

    /// The names of what its result may depend on.
    pub(crate) fn inputs(&self) -> &[String] {
        &self.inputs
    }
}

impl ObservedCall {
    /// The number of a call that returns nothing.
    pub(crate) const NOTHING: u32 = 0;

    pub(crate) fn new(
        function: usize,
        within: Option<usize>,
        inputs: Vec<Option<u32>>,
        instructions: f64,
    ) -> Self {
        Self(function, within, inputs, None, None, instructions)
    }

    pub(crate) fn returning(mut self, result: Option<u32>, changed: Option<bool>) -> Self {
        (self.3, self.4) = (result, changed);
        self
    }

    pub(crate) fn add_instructions(&mut self, of_within: f64) {
        self.5 += of_within;
    }

    /// Which of the functions it calls.
    pub(crate) fn function(&self) -> usize {
        self.0
    }

    /// The call that it was made in, if that was seen.
    pub(crate) fn within(&self) -> Option<usize> {
        self.1
    }

    /// What each input held when the call started. None for one that cannot be read.
    pub(crate) fn inputs(&self) -> &[Option<u32>] {
        &self.2
    }

    /// What it returned. None if that cannot be read.
    pub(crate) fn result(&self) -> Option<u32> {
        self.3
    }

    /// Whether an input held something else when the call ended. None if that cannot be told.
    pub(crate) fn changed(&self) -> Option<bool> {
        self.4
    }

    /// The instructions of the call, with those of the calls within it.
    pub(crate) fn instructions(&self) -> f64 {
        self.5
    }
}
