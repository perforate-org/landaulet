//! What functions cost, measured where it says the most.

pub(crate) mod adversary;
pub(crate) mod asked;
pub(crate) mod cargo;
pub(crate) mod checkout;
pub(crate) mod conformance;
pub(crate) mod count;
#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
pub(crate) mod native;
#[cfg(not(all(target_os = "linux", target_arch = "x86_64")))]
#[path = "measured/native/elsewhere.rs"]
pub(crate) mod native;
pub(crate) mod observed;
pub(crate) mod row;
#[cfg_attr(
    not(all(target_os = "linux", target_arch = "x86_64")),
    expect(
        dead_code,
        reason = "only what a compiled program does is put together here"
    )
)]
pub(crate) mod seen;

use std::collections::BTreeMap;

use landaulet_core::{
    Case, Declaration, End, Metric, MissingSize, Point, Ranged, Sizes, apart, beside, between,
    peaks, split,
};
use landaulet_protocol::Function;

use crate::Failure;
use crate::measured::count::{Counting, Job, costs};
use crate::measured::row::{InARow, in_a_row};

/// The most inputs to measure a function on beside those that the driver names.
const MORE: usize = 64;

/// What a function cost.
#[derive(Default)]
pub(crate) struct Measured {
    /// On its usual inputs.
    pub(crate) average: Vec<Point>,
    /// On its dearest inputs.
    pub(crate) worst: Vec<Point>,
    pub(crate) row: InARow,
    /// Extra deterministic metrics measured on the average inputs.
    pub(crate) metrics: BTreeMap<Metric, Vec<Point>>,
}

/// Measures every function given.
pub(crate) fn all(
    counting: &Counting<'_>,
    functions: &[(&Function, Declaration)],
) -> Result<Vec<Measured>, Failure> {
    let all: Vec<_> = functions.iter().map(|(function, _)| *function).collect();
    counting.recall(&all)?;
    let mut cases = Vec::new();
    for (function, declaration) in functions {
        let (average, worst) = (
            function.points().collect(),
            function.worst_points().collect(),
        );
        for (case, points) in [(Case::Average, average), (Case::Worst, worst)] {
            cases.push(Series::new(function, case, declaration.cost(case), points));
        }
    }
    // Several rounds, so that all the functions are measured side by side.
    while cases.iter().any(|series| !series.is_done()) {
        let jobs: Vec<_> = cases.iter().flat_map(Series::jobs).collect();
        let mut costs = costs(counting, &jobs)?.into_iter();
        for series in &mut cases {
            series.add(&mut costs)?;
        }
    }
    let mut measured = Vec::new();
    let mut cases = cases.into_iter().map(|series| series.points);
    for (function, _) in functions {
        let (average, worst) = (cases.next().unwrap_or_default(), cases.next());
        let metrics = counting.metric_points(function, &average)?;
        measured.push(Measured {
            average,
            worst: worst.unwrap_or_default(),
            row: in_a_row(counting, function)?,
            metrics,
        });
    }
    Ok(measured)
}

/// The measurements of a function in one case, and those still to make.
struct Series<'a> {
    function: &'a Function,
    case: Case,
    declared: Option<&'a Ranged>,
    points: Vec<Point>,
    wanted: Vec<Sizes>,
    /// Whether it has been looked right beside the inputs that the driver names.
    look: Look,
    /// How many inputs the driver names, with those beside where a part declared ends.
    named: usize,
    most: usize,
}

/// Where to look next.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Look {
    Beside,
    Between,
}

impl<'a> Series<'a> {
    fn new(
        function: &'a Function,
        case: Case,
        declared: Option<&'a Ranged>,
        mut wanted: Vec<Sizes>,
    ) -> Self {
        for end in declared.into_iter().flat_map(Ranged::ends) {
            wanted = with_both_sides(wanted, end);
        }
        if let Some(declared) = declared {
            wanted = with_each_remainder(wanted, declared);
        }
        Self {
            function,
            case,
            declared,
            points: Vec::new(),
            look: Look::Beside,
            named: wanted.len(),
            most: wanted.len().saturating_add(MORE),
            wanted,
        }
    }

    fn is_done(&self) -> bool {
        self.wanted.is_empty()
    }

    fn jobs(&self) -> impl Iterator<Item = Job<'a>> {
        let job = |sizes: &Sizes| Job::Call(self.function, self.case, sizes.clone());
        self.wanted.iter().map(job)
    }

    /// Takes the costs of the inputs wanted, and looks where to measure next.
    fn add(&mut self, costs: &mut impl Iterator<Item = f64>) -> Result<(), Failure> {
        if self.wanted.is_empty() {
            return Ok(());
        }
        let points = self.wanted.drain(..).zip(costs);
        self.points
            .extend(points.map(|(sizes, cost)| Point::new(sizes, cost)));
        let mut wanted = self.look(beside)?;
        if self.look == Look::Beside && wanted.is_empty() && self.points.len() > self.named {
            // Nothing special about the sizes named: the one beside them would only give the
            // largest twice the weight.
            let probes = self.points.len().saturating_sub(self.named);
            if probes <= self.parts() {
                self.points.truncate(self.named);
            }
        }
        if self.look == Look::Between || wanted.is_empty() {
            self.look = Look::Between;
            wanted = self.look(|points| {
                if !split(points)?.is_empty() {
                    return Ok(Vec::new());
                }
                let (usual, peaks) = peaks(points);
                let mut wanted = between(points)?;
                wanted.extend(apart(&usual, &peaks));
                Ok(wanted)
            })?;
        }
        if self.points.len().saturating_add(wanted.len()) <= self.most {
            self.wanted = wanted;
        }
        Ok(())
    }
}

impl Series<'_> {
    /// How many parts of the range have a formula of their own.
    fn parts(&self) -> usize {
        self.declared
            .map_or(1, |declared| declared.formulas().count())
    }

    /// Looks at each part of the range by itself.
    fn look(
        &self,
        find: impl Fn(&[Point]) -> Result<Vec<Sizes>, MissingSize>,
    ) -> Result<Vec<Sizes>, Failure> {
        let mut wanted = Vec::new();
        for part in 0..self.parts() {
            // The sizes right beside those of one remainder have another.
            let is_class = |declared: &Ranged| !declared.classes(part).is_empty();
            if self.look == Look::Beside && self.declared.is_some_and(is_class) {
                continue;
            }
            let of_part = |point: &&Point| {
                let declared = self.declared;
                declared.is_none_or(|declared| declared.part_of(point.sizes()) == part)
            };
            let points: Vec<_> = self.points.iter().filter(of_part).cloned().collect();
            let found = find(&points)?.into_iter();
            wanted.extend(found.filter_map(|sizes| match self.declared {
                Some(declared) => declared.nearest(part, &sizes),
                None => Some(sizes),
            }));
        }
        let measured = |sizes: &Sizes| self.points.iter().any(|point| point.sizes() == sizes);
        wanted.retain(|sizes| !measured(sizes));
        wanted.dedup();
        Ok(wanted)
    }
}

/// The inputs with one on each side of where a part of the range ends, if any are. Where a part ends
/// is often where a structure is full: the one before shows whether the last is dearer by itself.
fn with_both_sides(mut inputs: Vec<Sizes>, end: &End) -> Vec<Sizes> {
    for side in sides(&inputs, end) {
        for input in inputs.clone() {
            let with = |(name, size)| (name, if name == end.size() { side } else { size });
            let input: Sizes = input.iter().map(with).collect();
            if !inputs.contains(&input) {
                inputs.push(input);
            }
        }
    }
    inputs
}

/// The inputs with the nearest one for each part that only a remainder tells apart.
fn with_each_remainder(mut inputs: Vec<Sizes>, declared: &Ranged) -> Vec<Sizes> {
    for part in 0..declared.formulas().count() {
        for input in inputs.clone() {
            let near = declared.nearest(part, &input);
            inputs.extend(near.filter(|near| !inputs.contains(near)));
        }
    }
    inputs
}

/// The sizes to measure where a part of the range ends: none unless there are inputs on both sides,
/// all of whole sizes.
fn sides(inputs: &[Sizes], end: &End) -> Vec<f64> {
    let named = || inputs.iter().filter_map(|sizes| sizes.get(end.size()));
    let least = named().fold(f64::INFINITY, f64::min);
    let most = named().fold(f64::NEG_INFINITY, f64::max);
    let [last, next] = end.both_sides();
    if least > last || most < next || named().any(|size| size.fract() > 0.0) {
        return Vec::new();
    }
    let before = (least < last).then_some(last - 1.0);
    before.into_iter().chain([last, next]).collect()
}
