//! Which functions a call spends its instructions in.

use std::collections::{BTreeMap, BTreeSet};

use crate::measured::count::float;
use crate::measured::count::trace::{Place, Trace};
use crate::measured::native::{MOST_CALLS, MOST_OF_ONE};

/// One in how many instructions has to run in a function, or in what it calls, to look at it.
const ONE_IN: u64 = 10;
/// The most functions to look at.
const MOST: usize = 64;

/// The functions of a program that a call spends its instructions in.
pub(super) struct Shares {
    work: BTreeMap<Place, Spent>,
    all: u64,
}

/// What a function did in a run.
#[derive(Default)]
struct Spent {
    /// How often it was called.
    times: u64,
    /// The instructions that ran in it and in what it called, but for calls of itself.
    count: u64,
    own: u64,
    /// How often it called each function.
    calls: BTreeMap<Place, u64>,
}

impl Shares {
    /// Given a run with the call and one without.
    pub(super) fn new(work: Trace, fresh: Trace) -> Self {
        let count = |trace: &Trace| -> u64 { trace.functions.values().map(|ran| ran.count).sum() };
        let all = count(&work).saturating_sub(count(&fresh));
        let (mut work, fresh) = (spent(work), spent(fresh));
        for (place, spent) in &mut work {
            if let Some(before) = fresh.get(place) {
                spent.count = spent.count.saturating_sub(before.count);
            }
        }
        Self { work, all }
    }

    /// The symbols of those that take a share worth looking at and were called more than once.
    pub(super) fn symbols(&self) -> BTreeSet<String> {
        let least = self.all.div_ceil(ONE_IN).max(1);
        let is_worth = |spent: &Spent| spent.times > 1 && spent.count >= least;
        let mut found: Vec<_> = self.work.iter().filter(|(_, it)| is_worth(it)).collect();
        found.sort_by_key(|(_, spent)| std::cmp::Reverse(spent.count));
        let found = found.into_iter().take(MOST);
        found.map(|(place, _)| place.symbol.clone()).collect()
    }

    /// The one of the symbols in which most runs, with what does.
    pub(super) fn dearest(&self, symbols: &BTreeSet<String>) -> Option<(String, u64)> {
        let work = self.work.iter();
        let own = work.filter(|(place, _)| symbols.contains(&place.symbol));
        let own = own.map(|(place, spent)| (place.symbol.clone(), spent.count));
        own.max_by_key(|(_, count)| *count)
    }

    /// The function that one calls once in each call and spends all but a hundredth in.
    pub(super) fn only_call(&self, symbol: &str) -> Option<(String, u64)> {
        let (_, spent) = self.work.iter().find(|(place, _)| place.symbol == symbol)?;
        let mut called = spent.calls.iter().filter_map(|(place, times)| {
            let count = self.work.get(place)?.count;
            let is_all = *times == spent.times && count >= spent.count / 100 * 99;
            is_all.then(|| (place.symbol.clone(), count))
        });
        called.next_back()
    }

    /// Those of the symbols that can all be looked at in the run, the seldom called first.
    pub(super) fn seldom(&self, symbols: &BTreeSet<String>) -> BTreeSet<String> {
        let wanted = self.work.iter();
        let wanted = wanted.filter(|(place, _)| symbols.contains(&place.symbol));
        let mut wanted: Vec<_> = wanted.map(|(place, it)| (it.times, place)).collect();
        wanted.sort();
        let mut left = u64::try_from(MOST_CALLS).unwrap_or(u64::MAX);
        let most = u64::try_from(MOST_OF_ONE).unwrap_or(u64::MAX);
        let fitting = wanted.into_iter().take_while(|(times, _)| {
            let rest = left.checked_sub(*times).filter(|_| *times <= most);
            left = rest.unwrap_or_default();
            rest.is_some()
        });
        fitting.map(|(_, place)| place.symbol.clone()).collect()
    }

    /// What a call of each of the functions runs on average, but for calls of those among them.
    pub(super) fn each(&self, symbols: &BTreeSet<String>) -> BTreeMap<String, f64> {
        let mut known: BTreeMap<&Place, f64> = BTreeMap::new();
        let wanted = self.work.keys();
        let wanted = wanted.filter(|place| symbols.contains(&place.symbol));
        wanted
            .map(|place| {
                let count = self.of_call(place, symbols, &mut known);
                (place.symbol.clone(), count)
            })
            .collect()
    }

    fn of_call<'a>(
        &'a self,
        place: &'a Place,
        symbols: &BTreeSet<String>,
        known: &mut BTreeMap<&'a Place, f64>,
    ) -> f64 {
        if let Some(known) = known.get(place) {
            return *known;
        }
        // A function that calls itself by others counts once.
        known.insert(place, 0.0);
        let Some(spent) = self.work.get(place) else {
            return 0.0;
        };
        let mut count = float(spent.own);
        for (called, times) in &spent.calls {
            if !symbols.contains(&called.symbol) {
                count += float(*times) * self.of_call(called, symbols, known);
            }
        }
        let count = count / float(spent.times.max(1));
        known.insert(place, count);
        count
    }
}

fn spent(trace: Trace) -> BTreeMap<Place, Spent> {
    let mut found: BTreeMap<Place, Spent> = BTreeMap::new();
    for (place, ran) in trace.functions {
        for (called, calls) in &ran.calls {
            let of_called = found.entry(called.clone()).or_default();
            of_called.times = of_called.times.saturating_add(calls.times);
            if *called != place {
                of_called.count = of_called.count.saturating_add(calls.count);
            }
        }
        let own = found.entry(place).or_default();
        own.own = ran.count;
        let calls = ran.calls.into_iter();
        own.calls = calls.map(|(place, called)| (place, called.times)).collect();
    }
    found
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::Shares;
    use crate::measured::count::trace::Trace;

    /// `main` calls `f` twice, which calls itself and `help`. `rare` runs once.
    const WORK: &str = "version: 1\npositions: instr line\nevents: Ir\n\nob=(1) /a\n\
        fn=(1) main\n0x10 1 10\ncfn=(2) f\ncalls=2 0x20 1\n0x10 1 900\n\
        cfn=(3) rare\ncalls=1 0x40 1\n0x10 1 300\n\n\
        fn=(2)\n0x20 1 600\ncfn=(2)\ncalls=8 0x20 1\n0x20 1 700\n\
        cfn=(4) help\ncalls=30 0x30 1\n0x20 1 300\n\n\
        fn=(3)\n0x40 1 300\n\nfn=(4)\n0x30 1 300\n";
    const FRESH: &str = "positions: instr line\nevents: Ir\n\nob=(1) /a\nfn=(1) main\n0x10 1 10\n";

    fn shares() -> Shares {
        let read = |text| Trace::read(text).unwrap();
        Shares::new(read(WORK), read(FRESH))
    }

    fn set(names: &[&str]) -> BTreeSet<String> {
        names.iter().map(|&name| name.into()).collect()
    }

    #[test]
    fn what_is_called_again_and_takes_a_share_is_worth_looking_at() {
        assert_eq!(shares().symbols(), set(&["f", "help"]));
    }

    #[test]
    fn what_a_call_costs_has_what_is_not_looked_at_in_it() {
        let shares = shares();
        assert_eq!(shares.each(&set(&["f", "help"]))["f"], 60.0);
        assert_eq!(shares.each(&set(&["f"]))["f"], 90.0);
    }
}
