//! What the data that a function goes through again could be kept as instead.

use std::collections::BTreeSet;

use crate::measured::seen::{Ask, Observed, ObservedFunction, Use};

use super::calls::Calls;

/// The data that many calls go through.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Scan {
    /// The input that holds it.
    pub(crate) input: String,
    pub(crate) data: Data,
    /// None if nothing is known of what is done with it.
    pub(crate) way: Option<Way>,
}

/// Whether the data is the same each time.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Data {
    Same,
    /// But for a little.
    Changing,
}

/// By what each call is answered, given what it uses the inputs named for that differ.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Way {
    /// Nothing differs but the data.
    Kept,
    /// A table by what is compared.
    Table(Vec<String>),
    /// The elements in order.
    Sorted(Vec<String>),
    /// What is told of ranges of places.
    Ranges(Vec<String>),
    /// Something more than to compare, and what that is if it can be told.
    More(Vec<String>, Option<Ask>),
}

impl Way {
    fn new(how: Use, by: Vec<String>, ask: Option<Ask>) -> Self {
        match how {
            Use::Free => Self::Kept,
            Use::Equal => Self::Table(by),
            Use::Order => Self::Sorted(by),
            Use::Place => Self::Ranges(by),
            Use::Mixed => Self::More(by, ask),
        }
    }
}

/// How a function that goes through an input could do without. The loops in it, which are told as
/// functions too, say what they do with what differs from call to call.
pub(super) fn way(observed: &Observed, function: &str, data: &str) -> Option<Way> {
    let mut uses = Vec::new();
    let mut asks = Vec::new();
    let mut are_any = false;
    for within in observed.functions() {
        let is_it = within.name() == function || is_part_of(within.name(), function);
        let Some(input) = within.inputs().iter().position(|it| holds(it, data)) else {
            continue;
        };
        if let Some(used) = within.uses()
            && is_it
        {
            let found = differing(observed, within, used, input)?;
            if found.iter().any(|(how, _)| *how == Use::Mixed) {
                asks.push(within.asks());
            }
            uses.extend(found);
            are_any = true;
        }
    }
    if !are_any {
        return None;
    }
    let most = uses.iter().map(|(how, _)| *how).max().unwrap_or(Use::Free);
    let by: BTreeSet<_> = uses
        .into_iter()
        .filter_map(|(how, name)| (how == most).then_some(name))
        .collect();
    // Of more than one loop, all have to ask the same.
    asks.dedup();
    let ask = match asks.as_slice() {
        [ask] => *ask,
        _ => None,
    };
    Some(Way::new(most, by.into_iter().collect(), ask))
}

/// What a loop does with its inputs that differ, but for the data.
fn differing(
    observed: &Observed,
    within: &ObservedFunction,
    used: &[Use],
    data: usize,
) -> Option<Vec<(Use, String)>> {
    let calls = Calls::of(observed, within.name())?;
    let differ = calls.differing().into_iter().filter(|it| *it != data);
    differ
        .map(|input| Some((*used.get(input)?, calls.name(input)?)))
        .collect()
}

/// Whether something is how a function does what it does: a loop in it or the like, which is named
/// after it.
pub(super) fn is_part_of(name: &str, function: &str) -> bool {
    let within = name.strip_prefix(function);
    within.is_some_and(|rest| rest.starts_with(", ") || rest.starts_with(".<"))
}

/// Whether an input is the data, or an attribute of it.
pub(super) fn holds(input: &str, data: &str) -> bool {
    let of_data = input.strip_prefix(data);
    of_data.is_some_and(|rest| rest.is_empty() || rest.starts_with('.'))
}
