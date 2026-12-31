//! What a call may be charged: which function of the program is which of the declared ones, and at
//! which sizes it is called.

use std::collections::{BTreeMap, BTreeSet};

use landaulet_core::{Case, Cost};
use landaulet_protocol::Function;

use super::sizing::Sizing;
use super::spread;
use crate::Failure;
use crate::known::Known;
use crate::measured::count::Counting;
use crate::measured::count::looking::callees::Way;
use crate::measured::seen::{Observed, ObservedCall};

pub(super) struct Contracts<'a> {
    known: &'a Known,
    /// The declared function that each symbol stands for.
    names: BTreeMap<String, &'a str>,
    sizing: BTreeMap<String, Sizing>,
    /// The declared functions that the code of each leads to.
    reached: BTreeMap<&'a str, BTreeMap<&'a str, Way>>,
}

impl<'a> Contracts<'a> {
    pub(super) fn new(
        counting: &Counting<'_>,
        known: &'a Known,
        declared: &[&'a Function],
    ) -> Result<Self, Failure> {
        let mut contracts = Self {
            known,
            names: names(counting, declared)?,
            sizing: BTreeMap::new(),
            reached: BTreeMap::new(),
        };
        contracts.reach(counting);
        contracts.learn_sizes(counting, declared)?;
        Ok(contracts)
    }

    fn reach(&mut self, counting: &Counting<'_>) {
        let mut leads = BTreeMap::new();
        for (symbol, name) in &self.names {
            let other = |it: &str| self.names.get(it).copied().filter(|it| it != name);
            let reached = counting.reached(symbol, &other, &mut leads);
            self.reached.entry(name).or_default().extend(reached);
        }
    }

    /// Learns what tells the sizes of those that others call, from what they are given on their own
    /// inputs.
    fn learn_sizes(
        &mut self,
        counting: &Counting<'_>,
        declared: &[&Function],
    ) -> Result<(), Failure> {
        let called: BTreeSet<_> = self
            .reached
            .values()
            .flat_map(BTreeMap::keys)
            .copied()
            .collect();
        for function in declared.iter().filter(|it| called.contains(it.name())) {
            let own = self
                .names
                .iter()
                .filter(|(_, name)| **name == function.name());
            let symbols: BTreeSet<_> = own.map(|(symbol, _)| symbol.clone()).collect();
            let inputs = spread(function.points().collect());
            let seen = counting.see(function, Case::Average, &inputs, &symbols)?;
            let on = inputs.iter().zip(&seen);
            let on: Vec<_> = on
                .filter_map(|(sizes, it)| Some((sizes, it.as_ref()?)))
                .collect();
            for symbol in symbols {
                if let Some(sizing) = Sizing::of(&symbol, &on) {
                    self.sizing.insert(symbol, sizing);
                }
            }
        }
        Ok(())
    }

    /// The symbols of a function and of those that its code leads to.
    pub(super) fn symbols_around(&self, name: &str) -> BTreeSet<String> {
        let reached = self.reached.get(name);
        let is_around = |it: &str| it == name || reached.is_some_and(|all| all.contains_key(it));
        let around = self.names.iter().filter(|(_, name)| is_around(name));
        around.map(|(symbol, _)| symbol.clone()).collect()
    }

    pub(super) fn name(&self, symbol: &str) -> Option<&'a str> {
        self.names.get(symbol).copied()
    }

    /// Whether it is known which code is that of a function.
    pub(super) fn is_known(&self, name: &str) -> bool {
        self.reached.contains_key(name)
    }

    /// The declared functions that the code of one leads to, with the way there.
    pub(super) fn reached_from(&self, name: &str) -> BTreeMap<&'a str, Way> {
        self.reached.get(name).cloned().unwrap_or_default()
    }

    /// What a call would cost by what the function called declares, each term once. None if the
    /// sizes that it is given cannot be told.
    pub(super) fn charge(&self, seen: &Observed, call: &ObservedCall, case: Case) -> Option<f64> {
        let symbol = seen.functions().get(call.function())?.symbol();
        let name = self.name(symbol)?;
        let sizes = self.sizing.get(symbol).and_then(|it| it.sizes(seen, call));
        // One that costs the same whatever its size needs none.
        let sizes = sizes.unwrap_or_default();
        let order = self.known.order_at(name, case, &sizes)?;
        let cost = Cost::from(&order).eval(&sizes).ok()?;
        Some(cost.max(1.0))
    }
}

/// The declared function that each symbol stands for. Of several that lead to a function, it stands
/// for the one that runs the least beside it.
fn names<'a>(
    counting: &Counting<'_>,
    declared: &[&'a Function],
) -> Result<BTreeMap<String, &'a str>, Failure> {
    let mut nearest: BTreeMap<String, (u64, &str)> = BTreeMap::new();
    let symbols = counting.symbols_of(declared);
    if symbols.len() < 2 {
        // There is none that could call another.
        return Ok(BTreeMap::new());
    }
    for function in declared {
        let Some(symbols) = symbols.get(function.name()) else {
            continue;
        };
        let Some(largest) = spread(function.points().collect()).pop() else {
            continue;
        };
        for ran in counting.stands_for(function, &largest, symbols)? {
            let own = (ran.beside, function.name());
            let known = nearest.entry(ran.symbol).or_insert(own);
            *known = own.min(*known);
        }
    }
    let names = nearest
        .into_iter()
        .map(|(symbol, (_, name))| (symbol, name));
    Ok(names.collect())
}
