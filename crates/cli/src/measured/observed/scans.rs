//! Which functions go through the same data in each of many calls.

use std::collections::{BTreeMap, HashMap, HashSet};

use landaulet_core::{Metric, Monomial, Order, Piece, Point, Shape, Sizes, pieces};

use crate::measured::seen::ObservedCall;

use super::SHARE;
use super::calls::Calls;

/// The fewest elements in data that is worth more than going through it.
const FEWEST: f64 = 32.0;
/// How many times as many elements the data has to hold as all that differs from call to call: a
/// call that is given more goes through that too, as a product of matrices does.
const LARGER: f64 = 4.0;
/// What the elements of the data are called in formulas.
const HELD: &str = "held";

/// The calls that are given the same.
struct Group {
    /// Those that differ in something else.
    states: HashSet<Vec<Option<u32>>>,
    /// How many were given something that cannot be read, which may differ each time.
    untold: f64,
    calls: f64,
    instructions: f64,
}

/// What the calls did with one input that was the same for several, on one input measured.
#[derive(Default)]
struct Passes {
    /// The elements of all the data.
    elements: f64,
    /// The same, but each as often as a call for another state was given it.
    scanned: f64,
    states: f64,
    /// What was counted of all the calls.
    calls: f64,
    instructions: f64,
    /// The instructions of the calls that were given what another was.
    of_same: f64,
    /// The most elements that differ between calls given the same.
    differing: f64,
}

/// The input that a function may go through again, on the dearest of the inputs measured.
pub(super) fn candidate(on: &[(Sizes, Calls<'_>)]) -> Option<usize> {
    let (_, largest) = on.last()?;
    // What the calls within a recursion share is what it works on.
    if largest.is_recursive() {
        return None;
    }
    let passes = largest.inputs().into_iter().filter_map(|input| {
        let passes = Passes::of(largest, input)?;
        passes.are_worth(largest).then_some((input, passes.scanned))
    });
    let most = passes.max_by(|(_, one), (_, other)| one.total_cmp(other));
    most.map(|(input, _)| input)
}

/// The name of the input that a function goes through again, with how many elements that comes to
/// and how many there are. None if it does not, or if that cannot be told.
pub(super) fn scanned(on: &[(Sizes, Calls<'_>)]) -> Option<(String, BTreeMap<Metric, Vec<Point>>)> {
    let input = candidate(on)?;
    let (_, largest) = on.last()?;
    let mut costs = Vec::new();
    let (mut scanned, mut elements) = (Vec::new(), Vec::new());
    for (sizes, calls) in on {
        if !calls.are_of_same_inputs_as(largest) {
            return None;
        }
        let passes = Passes::of(calls, input)?;
        costs.push((passes.scanned / passes.states, passes.each()));
        scanned.push(Point::new(sizes.clone(), passes.scanned));
        elements.push(Point::new(sizes.clone(), passes.elements));
    }
    let metrics = BTreeMap::from([(Metric::Scanned, scanned), (Metric::Elements, elements)]);
    reads_all(costs).then_some((largest.name(input)?, metrics))
}

/// Whether a call costs at least so much for each element that it is given, by how many elements
/// there were and what a call cost then.
fn reads_all(mut costs: Vec<(f64, f64)>) -> bool {
    costs.sort_by(|(one, _), (other, _)| one.total_cmp(other));
    // With as many elements, one stands for the others.
    costs.dedup_by(|(one, _), (other, _)| one.total_cmp(other).is_eq());
    let point = |(held, cost)| Point::new([(HELD, held)].into_iter().collect(), cost);
    let points: Vec<_> = costs.into_iter().map(point).collect();
    let found = pieces(&points).unwrap_or_default();
    let allowed = found
        .last()
        .map(Piece::shape)
        .map_or(&[][..], Shape::allowed);
    let each: Order = [Monomial::size(HELD)].into_iter().collect();
    !allowed.is_empty()
        && allowed
            .iter()
            .all(|fit| each.is_within(&fit.cost().order()))
}

impl Passes {
    /// None if it cannot be told what the calls were given.
    fn of(calls: &Calls<'_>, input: usize) -> Option<Self> {
        let mut groups: HashMap<u32, Group> = HashMap::new();
        for call in calls.iter() {
            let given = call.seen.inputs();
            let data = (*given.get(input)?)?;
            let group = groups.entry(data).or_insert_with(Group::new);
            group.add(call.seen);
        }
        let mut passes = Self::default();
        for (data, group) in &groups {
            passes.add(calls, input, *data, group)?;
        }
        Some(passes)
    }

    fn add(&mut self, calls: &Calls<'_>, input: usize, data: u32, group: &Group) -> Option<()> {
        let held = calls.held(input, Some(data))?;
        let states = group.states();
        self.elements += held;
        self.scanned += held * states;
        self.states += states;
        self.calls += group.calls;
        self.instructions += group.instructions;
        if states > 1.0 {
            self.of_same += group.instructions;
        }
        self.differing = self.differing.max(group.differing(calls)?);
        Some(())
    }

    /// The instructions of a call.
    fn each(&self) -> f64 {
        self.instructions / self.calls
    }

    /// Whether there is enough to save.
    fn are_worth(&self, calls: &Calls<'_>) -> bool {
        let held = self.scanned / self.states;
        self.of_same >= SHARE * calls.instructions()
            && held >= FEWEST
            && held >= LARGER * self.differing
    }
}

impl Group {
    fn new() -> Self {
        Self {
            states: HashSet::new(),
            untold: 0.0,
            calls: 0.0,
            instructions: 0.0,
        }
    }

    fn add(&mut self, call: &ObservedCall) {
        self.calls += 1.0;
        self.instructions += call.instructions();
        let given = call.inputs();
        let is_new = self.states.insert(given.to_vec());
        if !is_new && given.contains(&None) {
            self.untold += 1.0;
        }
    }

    fn states(&self) -> f64 {
        super::number(self.states.len()) + self.untold
    }

    /// The most elements that a call was given in inputs that are not the same in all of the calls.
    /// None if that cannot be told.
    fn differing(&self, calls: &Calls<'_>) -> Option<f64> {
        let Some(first) = self.states.iter().next() else {
            return Some(0.0);
        };
        let differs = |input: &usize| {
            let held = |state: &Vec<_>| state.get(*input).copied().flatten();
            held(first).is_none() || self.states.iter().any(|state| held(state) != held(first))
        };
        let inputs: Vec<_> = (0..first.len()).filter(differs).collect();
        let mut most = 0.0_f64;
        for state in &self.states {
            let mut all = 0.0;
            for input in &inputs {
                all += calls.held(*input, *state.get(*input)?)?;
            }
            most = most.max(all);
        }
        Some(most)
    }
}
