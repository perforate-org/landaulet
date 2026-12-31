//! The calls within a measured function, as seen from outside.

use serde::Deserialize;

/// What `driver observe` prints: the calls within one call of a function, itself among them.
///
/// Values are told by numbers, the same for those that hold the same.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
pub(crate) struct Observed {
    functions: Vec<ObservedFunction>,
    /// None if there were too many to look at.
    calls: Option<Vec<ObservedCall>>,
}

/// A function that was called.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub(crate) struct ObservedFunction {
    name: String,
    /// What its result may depend on: the names of its parameters, and of the variables outside
    /// it that it uses.
    inputs: Vec<String>,
}

/// One call: `[function, within, inputs, result, changed, instructions]`, in the order in which
/// they started.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub(crate) struct ObservedCall(
    usize,
    Option<usize>,
    Vec<Option<u32>>,
    Option<u32>,
    Option<bool>,
    u64,
);

impl Observed {
    /// The functions called.
    pub(crate) fn functions(&self) -> &[ObservedFunction] {
        &self.functions
    }

    /// The calls, in the order in which they started. None if there were too many to see all.
    pub(crate) fn calls(&self) -> Option<&[ObservedCall]> {
        self.calls.as_deref()
    }
}

impl ObservedFunction {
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
    pub(crate) fn instructions(&self) -> u64 {
        self.5
    }
}
