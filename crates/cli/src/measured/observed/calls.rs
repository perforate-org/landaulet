//! The calls of one function within a run.

use std::collections::{BTreeSet, HashMap, HashSet};

use crate::measured::seen::{Observed, ObservedCall, ObservedFunction};

/// One call of the function.
pub(super) struct Call<'a> {
    pub(super) seen: &'a ObservedCall,
    /// The innermost call of the same function that it was made in, by its place among them.
    pub(super) parent: Option<usize>,
}

/// The calls of one function, in the order in which they started.
pub(super) struct Calls<'a> {
    observed: &'a Observed,
    function: &'a ObservedFunction,
    all: Vec<Call<'a>>,
    /// Those of the whole run.
    instructions: f64,
}

/// Which state each call is for.
pub(super) struct States {
    of_call: Vec<usize>,
    count: usize,
}

/// The calls for a state that came before, but for those within another.
pub(super) struct Again {
    pub(super) calls: usize,
    pub(super) instructions: f64,
}

impl<'a> Calls<'a> {
    /// None if it was not called, or too often to see all.
    pub(super) fn of(observed: &'a Observed, name: &str) -> Option<Self> {
        let all = observed.calls()?;
        let mut functions = observed.functions().iter();
        let number = functions.position(|function| function.name() == name)?;
        let mut calls = Vec::new();
        // For each call of any function, the innermost of this one that it is or was made in.
        let mut innermost: Vec<Option<usize>> = Vec::with_capacity(all.len());
        for seen in all {
            let parent = seen
                .within()
                .and_then(|within| innermost.get(within).copied().flatten());
            if seen.function() == number {
                innermost.push(Some(calls.len()));
                calls.push(Call { seen, parent });
            } else {
                innermost.push(parent);
            }
        }
        (!calls.is_empty()).then_some(Self {
            observed,
            function: observed.functions().get(number)?,
            all: calls,
            instructions: observed.cost(),
        })
    }

    /// The places of all the inputs.
    pub(super) fn inputs(&self) -> BTreeSet<usize> {
        (0..self.function.inputs().len()).collect()
    }

    pub(super) fn name(&self, input: usize) -> Option<String> {
        self.function.inputs().get(input).cloned()
    }

    pub(super) fn are_of_same_inputs_as(&self, other: &Self) -> bool {
        self.function.inputs() == other.function.inputs()
    }

    pub(super) fn iter(&self) -> impl Iterator<Item = &Call<'a>> {
        self.all.iter()
    }

    pub(super) fn count(&self) -> usize {
        self.all.len()
    }

    pub(super) fn instructions(&self) -> f64 {
        self.instructions
    }

    /// How many elements an input holds, given the number of what that is. None if that cannot be
    /// told.
    pub(super) fn held(&self, input: usize, value: Option<u32>) -> Option<f64> {
        value.map_or_else(
            || self.function.fixed(input),
            |value| self.observed.held(value),
        )
    }

    pub(super) fn is_recursive(&self) -> bool {
        self.all.iter().any(|call| call.parent.is_some())
    }

    /// The states, told apart by the inputs kept. One with an input that cannot be read is like no
    /// other.
    pub(super) fn states(&self, kept: &BTreeSet<usize>) -> States {
        let mut known = HashMap::new();
        let mut count = 0_usize;
        let mut of_call = Vec::with_capacity(self.all.len());
        for call in &self.all {
            let inputs = call.seen.inputs();
            let inputs = kept.iter().map(|at| inputs.get(*at).copied().flatten());
            let new = count;
            let state = inputs
                .collect::<Option<Vec<_>>>()
                .map_or(new, |key| *known.entry(key).or_insert(new));
            if state == new {
                count = count.saturating_add(1);
            }
            of_call.push(state);
        }
        States { of_call, count }
    }

    /// How many calls did more than give a result kept: once a call for a state is known to call
    /// the function again, one for the same state that does not has only looked its result up.
    pub(super) fn solved(&self, states: &States) -> usize {
        let mut calls_on: HashSet<&usize> = HashSet::new();
        let mut solved = HashSet::new();
        for (at, (call, state)) in self.all.iter().zip(&states.of_call).enumerate() {
            if let Some(parent) = call.parent {
                calls_on.extend(states.of_call.get(parent));
                solved.insert(parent);
            }
            if !calls_on.contains(state) {
                solved.insert(at);
            }
        }
        solved.len()
    }

    pub(super) fn again(&self, states: &States) -> Again {
        let mut known = HashSet::new();
        // Whether each call is one for a state that came before, or within one.
        let mut is_again: Vec<bool> = Vec::with_capacity(self.all.len());
        let mut again = Again {
            calls: 0,
            instructions: 0.0,
        };
        for (call, state) in self.all.iter().zip(&states.of_call) {
            let is_new = known.insert(state);
            let parent = call.parent.and_then(|parent| is_again.get(parent));
            let is_within = parent.copied().unwrap_or_default();
            if !is_new && !is_within {
                again.calls = again.calls.saturating_add(1);
                again.instructions += call.seen.instructions();
            }
            is_again.push(!is_new || is_within);
        }
        again
    }
}

impl States {
    pub(super) fn count(&self) -> usize {
        self.count
    }

    pub(super) fn iter(&self) -> impl Iterator<Item = usize> {
        self.of_call.iter().copied()
    }
}
