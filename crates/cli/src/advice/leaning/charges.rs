//! What the calls within a function come to by what the functions called declare.

use std::collections::BTreeMap;

use landaulet_core::{Case, Point, Sizes};

use super::contracts::Contracts;
use crate::measured::seen::{Observed, ObservedCall};

/// The calls of one function by another, on all inputs looked at.
#[derive(Default)]
pub(super) struct Charge {
    /// What they come to on each input where all of them could be charged.
    pub(super) points: Vec<Point>,
    /// The most calls on an input.
    pub(super) calls: f64,
}

#[derive(Default)]
pub(super) struct Charges {
    of: BTreeMap<String, Charge>,
    /// On how many inputs some calls were not seen.
    unseen: usize,
}

/// The calls of a function on one input.
#[derive(Default)]
struct Sum {
    calls: f64,
    /// None if one of them cannot be charged.
    cost: Option<f64>,
}

impl Charges {
    pub(super) fn is_all_seen(&self) -> bool {
        self.unseen == 0
    }

    pub(super) fn has(&self, callee: &str) -> bool {
        self.of.contains_key(callee)
    }

    pub(super) fn of_callees(&self) -> impl Iterator<Item = (&str, &Charge)> {
        self.of.iter().map(|(name, charge)| (name.as_str(), charge))
    }

    /// Adds the calls that a function made on an input, itself or by others that declare nothing.
    pub(super) fn add(
        &mut self,
        contracts: &Contracts<'_>,
        name: &str,
        case: Case,
        sizes: &Sizes,
        seen: Option<&Observed>,
    ) {
        let whole = seen.filter(|it| it.crowded().is_empty());
        self.unseen = self.unseen.saturating_add(usize::from(whole.is_none()));
        let Some((seen, calls)) = seen.and_then(|it| Some((it, it.calls()?))) else {
            return;
        };
        let mut sums: BTreeMap<&str, Sum> = BTreeMap::new();
        for call in made_by(contracts, name, seen, calls) {
            let function = seen.functions().get(call.function());
            let Some(callee) = function.and_then(|it| contracts.name(it.symbol())) else {
                continue;
            };
            let sum = sums.entry(callee).or_insert(Sum {
                calls: 0.0,
                cost: Some(0.0),
            });
            sum.calls += 1.0;
            let cost = contracts.charge(seen, call, case);
            sum.cost = sum.cost.zip(cost).map(|(sum, cost)| sum + cost);
        }
        for (callee, sum) in sums {
            let charge = self.of.entry(callee.to_owned()).or_default();
            charge.calls = charge.calls.max(sum.calls);
            let point = sum.cost.map(|cost| Point::new(sizes.clone(), cost));
            charge.points.extend(point);
        }
    }
}

/// The calls of other functions that a function made, but for those that these made in turn: they
/// are part of what these declare.
fn made_by<'a>(
    contracts: &Contracts<'_>,
    name: &str,
    seen: &Observed,
    calls: &'a [ObservedCall],
) -> Vec<&'a ObservedCall> {
    let is_own = |call: &ObservedCall| {
        let function = seen.functions().get(call.function());
        function.and_then(|it| contracts.name(it.symbol())) == Some(name)
    };
    let mut made = Vec::new();
    // Whether each call is one of the function itself, in no other.
    let mut within: Vec<bool> = Vec::with_capacity(calls.len());
    for call in calls {
        let by = call.within().and_then(|at| within.get(at).copied());
        let own = is_own(call);
        if by == Some(true) && !own {
            made.push(call);
        }
        within.push(own && by != Some(false));
    }
    made
}
