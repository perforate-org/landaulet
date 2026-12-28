//! What many calls in a row cost, and the dearest of them.

use std::thread;

use landaulet_core::Point;
use landaulet_protocol::Function;

use crate::Failure;
use crate::count::{Driver, Job, costs};

/// The most sums of calls in a row to compare in search of the dearest.
const SUMS: usize = 96;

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
pub(crate) fn in_a_row(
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
