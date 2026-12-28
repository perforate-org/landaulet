//! What functions cost, measured where it says the most.

use std::thread;

use landaulet_core::{
    Case, Declaration, End, MissingSize, Point, Ranged, Sizes, apart, beside, between, peaks, split,
};
use landaulet_protocol::Function;

use crate::Failure;
use crate::count::{Driver, Job, costs};

/// The most inputs to measure a function on beside those that the driver names.
const MORE: usize = 64;

/// The most sums of calls in a row to compare in search of the dearest.
const SUMS: usize = 96;

/// What a function cost.
#[derive(Default)]
pub(crate) struct Measured {
    /// On its usual inputs.
    pub(crate) average: Vec<Point>,
    /// On its dearest inputs.
    pub(crate) worst: Vec<Point>,
    /// Each of many calls in a row, by how many they are.
    pub(crate) row: Vec<Point>,
    pub(crate) dearest: Option<Dearest>,
}

/// The dearest of many calls in a row.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Dearest {
    /// Which call it is, the first being 1.
    pub(crate) call: u32,
    pub(crate) cost: f64,
    pub(crate) found: Found,
}

/// Whether a dearer call may have been missed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Found {
    /// The others cost less, even many of them together.
    Surely,
    /// Not every group of calls that cost more together was looked into.
    SoFar,
}

/// Measures every function given.
pub(crate) fn all(
    driver: &Driver,
    functions: &[(&Function, Declaration)],
) -> Result<Vec<Measured>, Failure> {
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
        let mut costs = costs(driver, &jobs)?.into_iter();
        for series in &mut cases {
            series.add(&mut costs)?;
        }
    }
    let mut measured = Vec::new();
    let mut cases = cases.into_iter().map(|series| series.points);
    for (function, _) in functions {
        let (average, worst) = (cases.next(), cases.next());
        let (row, dearest) = in_a_row(driver, function)?;
        measured.push(Measured {
            average: average.unwrap_or_default(),
            worst: worst.unwrap_or_default(),
            row,
            dearest,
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
                let mut wanted = between(&usual)?;
                wanted.extend(apart(&peaks));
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

/// Some calls in a row, those after the `from`-th up to the `to`-th, and what they cost together.
#[derive(Clone, Copy)]
struct Calls {
    from: u32,
    to: u32,
    /// What all the calls before them cost.
    before: f64,
    cost: f64,
}

impl Calls {
    fn count(self) -> u32 {
        self.to.saturating_sub(self.from)
    }

    /// What each costs on average.
    fn each(self) -> f64 {
        self.cost / f64::from(self.count().max(1))
    }

    /// What the dearest costs if all the others cost what is usual.
    fn without(self, usual: f64) -> f64 {
        self.cost - usual * f64::from(self.count().saturating_sub(1))
    }

    /// The two halves, where the calls up to the middle cost `middle`.
    fn halves(self, middle: f64) -> [Self; 2] {
        let to = u32::midpoint(self.from, self.to);
        let cost = middle - self.before;
        let first = Self { to, cost, ..self };
        let second = Self {
            from: to,
            before: middle,
            cost: self.cost - cost,
            ..self
        };
        [first, second]
    }
}

/// What each call costs by how many there are, and the dearest.
fn in_a_row(
    driver: &Driver,
    function: &Function,
) -> Result<(Vec<Point>, Option<Dearest>), Failure> {
    let rows: Vec<_> = function.rows().collect();
    let jobs: Vec<_> = rows
        .iter()
        .map(|(calls, _)| Job::Row(function, *calls))
        .collect();
    let sums = costs(driver, &jobs)?;
    let (mut points, mut groups) = (Vec::new(), Vec::new());
    let (mut from, mut before) = (0, 0.0);
    for ((to, sizes), sum) in rows.into_iter().zip(sums) {
        points.push(Point::new(sizes, sum / f64::from(to)));
        let cost = sum - before;
        groups.push(Calls {
            from,
            to,
            before,
            cost,
        });
        (from, before) = (to, sum);
    }
    Ok((points, dearest(driver, function, groups)?))
}

/// The groups are halved, the one that seems to hide the dearest call first. No call costs more than
/// the group that it is in, which can show that none was missed.
fn dearest(
    driver: &Driver,
    function: &Function,
    mut groups: Vec<Calls>,
) -> Result<Option<Dearest>, Failure> {
    let side_by_side = thread::available_parallelism().map_or(1, usize::from);
    let mut compared = 0_usize;
    loop {
        let single = groups.iter().filter(|group| group.count() == 1);
        let single = single.max_by(|a, b| a.cost.total_cmp(&b.cost)).copied();
        let dearest = single.map_or(0.0, |single| single.cost);
        // Each of the first groups may hide a dear call: only once some are halved do the others
        // show what is usual.
        let usual = if compared == 0 {
            0.0
        } else {
            let each = groups.iter().map(|group| group.each());
            each.fold(f64::INFINITY, f64::min).max(0.0)
        };
        let hides = |group: &Calls| group.count() > 1 && group.cost > dearest;
        let seems = |group: &Calls| hides(group) && group.without(usual) > dearest;
        let over = |found| {
            single.map(|single| Dearest {
                call: single.to,
                cost: single.cost,
                found,
            })
        };
        if !groups.iter().any(hides) {
            return Ok(over(Found::Surely));
        }
        if compared >= SUMS || !groups.iter().any(seems) {
            return Ok(over(Found::SoFar));
        }
        let (mut split, rest): (Vec<_>, Vec<_>) = groups.into_iter().partition(seems);
        groups = rest;
        split.sort_by(|a, b| b.without(usual).total_cmp(&a.without(usual)));
        groups.extend(split.split_off(side_by_side.min(split.len())));
        let middle = |group: &Calls| Job::Row(function, u32::midpoint(group.from, group.to));
        let jobs: Vec<_> = split.iter().map(middle).collect();
        compared = compared.saturating_add(jobs.len());
        let sums = costs(driver, &jobs)?;
        let halved = split.into_iter().zip(sums);
        groups.extend(halved.flat_map(|(group, sum)| group.halves(sum)));
    }
}
