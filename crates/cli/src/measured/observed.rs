//! What the calls within a measured function say of how it could do with less, seen from outside.

mod calls;
mod inputs;
mod scans;
mod search;
#[cfg(test)]
mod tests;
mod ways;

use std::collections::{BTreeMap, BTreeSet};

use landaulet_core::{Metric, Point, Sizes};

use crate::measured::seen::{Observed, ObservedFunction};

use calls::Calls;
pub(crate) use ways::{Data, Scan, Way};

/// The share of the instructions that calls for a known state have to take to be worth a word.
const SHARE: f64 = 0.1;
/// How many instructions such a call has to take on average, if the function does not call itself:
/// looking a result up is not free either.
const DEAR: f64 = 100.0;

/// What was seen of one function.
pub(crate) struct Behaviour {
    pub(crate) name: String,
    /// The inputs that did not matter to its result, though they told states apart.
    pub(crate) without: Vec<String>,
    /// The input that is the same in many calls, all of which go through it.
    pub(crate) scanned: Option<Scan>,
    pub(crate) metrics: BTreeMap<Metric, Vec<Point>>,
}

/// What was seen of the functions called on the inputs.
pub(crate) fn behaviours(observed: &[(Sizes, Observed)]) -> Vec<Behaviour> {
    let of_function = |(name, on): (&str, Vec<_>)| Behaviour::of(name, &on);
    let mut all: Vec<_> = by_function(observed).filter_map(of_function).collect();
    let scanning: Vec<_> = all
        .iter()
        .filter_map(|it| Some((it.name.clone(), it.scanned.clone()?.input)))
        .collect();
    all.retain(|it| {
        !scanning
            .iter()
            .any(|(name, data)| it.is_part_of(name, data))
    });
    // What may have to be as it is comes last.
    all.sort_by_key(|it| {
        let way = it.scanned.as_ref().and_then(|scan| scan.way.as_ref());
        matches!(way, Some(Way::Unknown(_)))
    });
    all
}

/// Whether some function may go through the same data in each of many calls: then what its calls
/// cost on each of the inputs tells whether it does.
pub(crate) fn may_scan(observed: &[(Sizes, Observed)]) -> bool {
    by_function(observed).any(|(_, on)| scans::candidate(&on).is_some())
}

/// The calls of each function on the inputs, the dearest last.
fn by_function(
    observed: &[(Sizes, Observed)],
) -> impl Iterator<Item = (&str, Vec<(Sizes, Calls<'_>)>)> {
    let names: BTreeSet<_> = observed
        .iter()
        .flat_map(|(_, observed)| observed.functions())
        .map(ObservedFunction::name)
        .collect();
    names.into_iter().map(move |name| {
        let mut on = Vec::new();
        for (sizes, observed) in observed {
            on.extend(Calls::of(observed, name).map(|calls| (sizes.clone(), calls)));
        }
        on.sort_by(|(_, a), (_, b)| a.instructions().total_cmp(&b.instructions()));
        (name, on)
    })
}

impl Behaviour {
    /// Whether it is how a function goes through the data that it is given.
    fn is_part_of(&self, function: &str, data: &str) -> bool {
        let own = self.scanned.as_ref();
        ways::is_part_of(&self.name, function) && own.is_some_and(|it| ways::holds(&it.input, data))
    }

    /// Given the calls on each input, the dearest last. None if nothing can be told.
    fn of(name: &str, on: &[(Sizes, Calls<'_>)]) -> Option<Self> {
        let mut metrics = searched(on);
        let scanned = scans::scanned(on).map(|(scan, counts)| {
            metrics.extend(counts);
            scan
        });
        let mut without = Vec::new();
        if let Some(needed) = inputs::needed(on)
            && on
                .last()
                .is_some_and(|(_, calls)| is_dear(calls, &needed.kept))
        {
            without = needed.without;
            for (sizes, calls) in on {
                let states = calls.states(&needed.kept);
                let counts = [
                    (Metric::Solved, calls.solved(&states)),
                    (Metric::States, states.count()),
                ];
                for (metric, count) in counts {
                    let points: &mut Vec<_> = metrics.entry(metric).or_default();
                    points.push(Point::new(sizes.clone(), number(count)));
                }
            }
        }
        (!metrics.is_empty()).then(|| Self {
            name: name.to_owned(),
            without,
            scanned,
            metrics,
        })
    }
}

/// Whether the calls for a state that came before cost enough.
fn is_dear(calls: &Calls<'_>, kept: &BTreeSet<usize>) -> bool {
    let again = calls.again(&calls.states(kept));
    let each = again.instructions / number(again.calls).max(1.0);
    again.instructions >= SHARE * calls.instructions() && (calls.is_recursive() || each >= DEAR)
}

/// The nodes of a search and those that led to a result, on the inputs where that can be told.
fn searched(on: &[(Sizes, Calls<'_>)]) -> BTreeMap<Metric, Vec<Point>> {
    let live = |(sizes, calls): &(Sizes, Calls<'_>)| {
        let live = search::live(calls)?;
        Some((sizes.clone(), number(calls.count()), number(live)))
    };
    let told: Vec<_> = on.iter().map(live).collect();
    if !matches!(told.last(), Some(Some((_, nodes, live))) if *live > 0.0 && live < nodes) {
        return BTreeMap::new();
    }
    let points = |of: fn(f64, f64) -> f64| {
        let told = told.iter().flatten();
        told.map(|(sizes, nodes, live)| Point::new(sizes.clone(), of(*nodes, *live)))
            .collect()
    };
    BTreeMap::from([
        (Metric::Nodes, points(|nodes, _| nodes)),
        (Metric::Live, points(|_, live| live)),
    ])
}

/// There are never more calls than a driver looks at.
fn number(count: usize) -> f64 {
    u32::try_from(count).map_or(f64::INFINITY, f64::from)
}
