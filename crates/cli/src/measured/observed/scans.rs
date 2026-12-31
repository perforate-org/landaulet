//! Which functions go through the same data in each of many calls.

use std::collections::{BTreeMap, HashMap, HashSet};

use landaulet_core::{Metric, Monomial, Order, Piece, Point, Shape, Sizes, pieces};

use crate::measured::seen::ObservedCall;

use super::SHARE;
use super::calls::Calls;
use super::ways::{self, Data, Scan};

/// The fewest elements in data that is worth more than going through it.
const FEWEST: f64 = 32.0;
/// How many times as many elements the data has to hold as all that is new from call to call: a
/// call that is given more goes through that too, as a product of matrices does. The same for what
/// it returns, which has to be written.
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

/// What the calls did with one input that was much the same for several, on one input measured.
struct Passes {
    /// The elements of all the data, those in the data of the call before but once.
    elements: f64,
    /// All of them, as often as a call for another state was given them.
    scanned: f64,
    states: f64,
    /// What was counted of all the calls.
    calls: f64,
    instructions: f64,
    /// The instructions of the calls that were given little new.
    of_same: f64,
    /// The elements that are new in the other inputs that differ, over all states.
    differing: f64,
    /// The elements that are new in the results. None if that cannot be told.
    given_back: Option<f64>,
    data: Data,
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
pub(super) fn scanned(on: &[(Sizes, Calls<'_>)]) -> Option<(Scan, BTreeMap<Metric, Vec<Point>>)> {
    let input = candidate(on)?;
    let (_, largest) = on.last()?;
    let mut costs = Vec::new();
    let mut data = Data::Same;
    let (mut scanned, mut elements) = (Vec::new(), Vec::new());
    for (sizes, calls) in on {
        if !calls.are_of_same_inputs_as(largest) {
            return None;
        }
        let passes = Passes::of(calls, input)?;
        data = passes.data;
        costs.push((passes.scanned / passes.states, passes.each()));
        scanned.push(Point::new(sizes.clone(), passes.scanned));
        elements.push(Point::new(sizes.clone(), passes.elements));
    }
    let metrics = BTreeMap::from([(Metric::Scanned, scanned), (Metric::Elements, elements)]);
    let input = largest.name(input)?;
    let way = ways::way(largest.observed(), largest.function(), &input);
    let scan = Scan { input, data, way };
    reads_all(costs).then_some((scan, metrics))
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
        let mut passes = Self {
            elements: 0.0,
            scanned: 0.0,
            states: 0.0,
            calls: 0.0,
            instructions: 0.0,
            of_same: 0.0,
            differing: 0.0,
            given_back: calls.given_back(),
            data: if groups.values().any(|group| group.states() > 1.0) {
                Data::Same
            } else {
                Data::Changing
            },
        };
        let everywhere = calls.differing();
        for (data, group) in &groups {
            passes.add(calls, input, *data, group, &everywhere)?;
        }
        Some(passes)
    }

    /// Adds the calls that were given some data, given which inputs differ between any calls.
    fn add(
        &mut self,
        calls: &Calls<'_>,
        input: usize,
        data: u32,
        group: &Group,
        everywhere: &[usize],
    ) -> Option<()> {
        let (held, fresh) = (
            calls.held(input, Some(data))?,
            calls.fresh(input, Some(data))?,
        );
        let states = group.states();
        self.elements += fresh;
        self.scanned += held * states;
        self.states += states;
        self.calls += group.calls;
        self.instructions += group.instructions;
        if states > 1.0 || held >= LARGER * fresh {
            self.of_same += group.instructions;
        }
        self.differing += group.differing(calls, input, everywhere)?;
        Some(())
    }

    /// The instructions of a call.
    fn each(&self) -> f64 {
        self.instructions / self.calls
    }

    /// Whether there is enough to save.
    fn are_worth(&self, calls: &Calls<'_>) -> bool {
        self.of_same >= SHARE * calls.instructions()
            && self.scanned >= FEWEST * self.states
            && self.scanned >= LARGER * self.differing
            && self.given_back.is_none_or(|it| self.scanned >= LARGER * it)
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

    /// The elements that are new in the inputs that differ, but for the data, over all states. If
    /// there is only one, those that differ `everywhere` count.
    fn differing(&self, calls: &Calls<'_>, data: usize, everywhere: &[usize]) -> Option<f64> {
        let within = calls.differing_in(&self.states.iter().map(Vec::as_slice));
        let inputs = if self.states() > 1.0 {
            &within
        } else {
            everywhere
        };
        let others: Vec<_> = inputs.iter().filter(|it| **it != data).collect();
        let new = |state: &Vec<Option<u32>>| -> Option<f64> {
            let held = others.iter().map(|it| calls.fresh(**it, *state.get(**it)?));
            held.sum()
        };
        self.states.iter().map(new).sum()
    }

    fn states(&self) -> f64 {
        super::number(self.states.len()) + self.untold
    }
}
