//! What many calls in a row cost, and the dearest of them.

pub(crate) mod again;
mod calls;

use std::thread;

use landaulet_core::Point;
use landaulet_protocol::Function;

use crate::Failure;
use crate::measured::count::{Counting, Job, costs};
use again::Again;
use calls::{Calls, Dear, usual};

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

/// What many calls in a row cost.
#[derive(Default)]
pub(crate) struct InARow {
    /// Each of them, by how many they are.
    pub(crate) points: Vec<Point>,
    pub(crate) dearest: Option<Dearest>,
    /// Those at the end that cost far more than the others.
    pub(crate) again: Option<Again>,
}

/// Measures a function called many times in a row, if its driver can.
pub(crate) fn in_a_row(counting: &Counting<'_>, function: &Function) -> Result<InARow, Failure> {
    let rows: Vec<_> = function.rows().collect();
    let jobs: Vec<_> = rows
        .iter()
        .map(|(calls, _)| Job::Row(function, *calls))
        .collect();
    let sums = costs(counting, &jobs)?;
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
    let again = Again::find(counting, function)?;
    let dear = again.iter().flat_map(|again| &again.dear);
    let dear = dear.max_by(|a, b| a.cost.total_cmp(&b.cost)).copied();
    Ok(InARow {
        points,
        dearest: dearest(counting, function, groups, dear)?,
        again,
    })
}

/// Starts from a dear call that is `known`. The groups are halved, the one that seems to hide the dearest call first. No call costs more than
/// the group that it is in, which can show that none was missed.
fn dearest(
    counting: &Counting<'_>,
    function: &Function,
    mut groups: Vec<Calls>,
    known: Option<Dear>,
) -> Result<Option<Dearest>, Failure> {
    let side_by_side = thread::available_parallelism().map_or(1, usize::from);
    let mut compared = 0_usize;
    loop {
        let single = groups.iter().filter(|group| group.count() == 1);
        let single = single.map(|group| group.dear()).chain(known);
        let single = single.max_by(|a, b| a.cost.total_cmp(&b.cost));
        let dearest = single.map_or(0.0, |single| single.cost);
        // Each of the first groups may hide a dear call: only once some are halved do the others
        // show what is usual.
        let usual = if compared == 0 { 0.0 } else { usual(&groups) };
        let hides = |group: &Calls| group.count() > 1 && group.cost > dearest;
        let seems = |group: &Calls| hides(group) && group.without(usual) > dearest;
        let over = |found| {
            single.map(|single| Dearest {
                call: single.call,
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
        let middle = |group: &Calls| Job::Row(function, group.middle());
        let jobs: Vec<_> = split.iter().map(middle).collect();
        compared = compared.saturating_add(jobs.len());
        let sums = costs(counting, &jobs)?;
        let halved = split.into_iter().zip(sums);
        groups.extend(halved.flat_map(|(group, sum)| group.halves(sum)));
    }
}
