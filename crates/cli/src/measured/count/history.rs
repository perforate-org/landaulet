//! What a function did over several runs, to tell which code its cost depends on.

use std::collections::{BTreeMap, BTreeSet};

use super::trace::{Place, Trace};

/// The runs of one of the driver's functions, put together.
#[derive(Default)]
pub(super) struct History {
    functions: BTreeMap<Place, Past>,
    runs: Runs,
}

#[derive(Default, PartialEq, Eq)]
enum Runs {
    #[default]
    None,
    Some,
}

#[derive(Default)]
struct Past {
    at: BTreeSet<u64>,
    calls: BTreeSet<Place>,
    /// How many instructions it ran the first time.
    first: u64,
    same: Same,
}

/// Whether a function ran as many instructions in every run.
#[derive(Default, PartialEq, Eq)]
enum Same {
    #[default]
    Yes,
    No,
}

impl History {
    pub(super) fn add(&mut self, trace: Trace) {
        for (place, past) in &mut self.functions {
            if !trace.functions.contains_key(place) && past.first > 0 {
                past.same = Same::No;
            }
        }
        for (place, ran) in trace.functions {
            let is_new = !self.functions.contains_key(&place);
            let past = self.functions.entry(place).or_default();
            if is_new && self.runs == Runs::None {
                past.first = ran.count;
            }
            if past.first != ran.count {
                past.same = Same::No;
            }
            past.at.extend(ran.at);
            past.calls.extend(ran.calls.into_keys());
        }
        self.runs = Runs::Some;
    }

    /// The code that the cost depends on, by function: that of those which run more or less from
    /// one run to the next, and of all that they call. What every run does alike, as the start of
    /// the program, cancels out.
    pub(super) fn matters(&self) -> BTreeMap<&Place, &BTreeSet<u64>> {
        let differ = self.functions.iter();
        let differ = differ.filter(|(_, past)| past.same == Same::No);
        let mut wanted: Vec<_> = differ.map(|(place, _)| place).collect();
        let mut found = BTreeMap::new();
        while let Some(place) = wanted.pop() {
            let Some((place, past)) = self.functions.get_key_value(place) else {
                continue;
            };
            if found.insert(place, &past.at).is_none() {
                wanted.extend(&past.calls);
            }
        }
        found
    }
}

#[cfg(test)]
mod tests {
    use super::History;
    use crate::measured::count::trace::Trace;

    fn trace(rounds: u32) -> Trace {
        let text = format!(
            "positions: instr line\nob=(1) /a\nfn=(1) main\n0x10 1 5\n\
             cfn=(2) go\ncalls=1 0x20 1\n* 0 9\n\
             fn=(2) go\n0x20 1 {rounds}\ncfn=(3) build\ncalls=1 0x30 1\n* 0 7\n\
             fn=(3) build\n0x30 1 7\n"
        );
        Trace::read(&text).unwrap()
    }

    #[test]
    fn what_differs_matters_with_all_that_it_calls() {
        let mut history = History::default();
        history.add(trace(4));
        assert!(history.matters().is_empty());
        history.add(trace(8));
        let matters = history.matters();
        let symbols: Vec<_> = matters.keys().map(|place| place.symbol.as_str()).collect();
        assert_eq!(symbols, ["build", "go"]);
    }
}
