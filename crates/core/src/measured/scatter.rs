//! Costs that go up and down from one size to the next, as where they depend on values drawn at
//! random.
//!
//! Some formula follows a few of such measurements by chance, so none is looked for in a part of
//! them. What can be told is whether all of them together speak for growth faster than an order.

use super::fit::FEWEST_EQUAL;
use super::line::Line;
use super::point::Point;
use super::solve::Solution;
use crate::cost::Cost;
use crate::monomial::Monomial;
use crate::order::Order;
use crate::sizes::MissingSize;

/// Fewer measurements than this do not tell going up and down from a change of growth.
pub(crate) const FEWEST: usize = 12;

/// How far, as a share of the cost, half of the measurements at least must be from what those beside
/// them say.
const SCATTERED: f64 = 0.01;

/// How many times likelier faster growth must make the measurements than the order does.
const LIKELIER: f64 = 1000.0;

/// How often to set each measurement against the last formula found.
const ROUNDS: usize = 8;

/// The most that a fixed cost may take off, as a share of the growth of the smallest input. With more
/// off, slow growth looks like any that is faster.
const TAKEN_OFF: f64 = 0.5;

/// What a formula says is never taken to be less than this share of the cost.
const FAR_LESS: f64 = 1e-3;

/// Misses smaller than this share of the cost are rounding.
const ROUNDING: f64 = 1e-4;

/// Whether the measurements go up and down from one size to the next, all over the range.
pub(crate) fn is_scattered(points: &[Point]) -> bool {
    let Some(line) = Line::of(points).filter(|_| points.len() >= FEWEST) else {
        return false;
    };
    let mut misses: Vec<_> = line.misses().collect();
    misses.sort_by(f64::total_cmp);
    let middle = misses.get(misses.len() / 2);
    middle.is_some_and(|miss| *miss > SCATTERED)
}

/// Whether measurements that no formula settles show together that the cost grows faster than an
/// order: faster growth makes them far likelier, where both may change their constants at one size.
/// None if they are too few.
///
/// # Errors
///
/// When a measurement lacks a size that the order names.
pub fn outgrows(points: &[Point], order: &Order) -> Result<Option<bool>, MissingSize> {
    let Some(line) = Line::of(points).filter(|_| points.len() >= FEWEST) else {
        return Ok(None);
    };
    let points = line.sorted(points);
    let costs: Vec<_> = points.iter().map(Point::cost).collect();
    let growth = Cost::from(order);
    let declared = points.iter().map(|point| growth.eval(point.sizes()));
    let declared = declared.collect::<Result<Vec<_>, _>>()?;
    let as_declared = Halves::of(&declared, &costs);
    let mut grown = Vec::new();
    for more in faster(line.name()) {
        let more = points.iter().map(|point| more.eval(point.sizes()));
        let more = more.collect::<Result<Vec<_>, _>>()?;
        let growth: Vec<_> = declared.iter().zip(more).map(|(a, b)| a * b).collect();
        grown.push(Halves::of(&growth, &costs));
    }
    let faster = grown.iter().map(|it| it.least_miss(&as_declared));
    let least = faster.fold(f64::INFINITY, f64::min);
    // How the cost grows among small inputs does not matter to the order.
    let small = points.partition_point(|point| !line.is_large(point));
    let small = small.saturating_sub(FEWEST_EQUAL);
    let slower = grown.iter().map(|it| as_declared.least_after(it, small));
    let slower = slower.fold(as_declared.least_miss(&as_declared), f64::min);
    // How likely they are where misses are normal, and how large these are is not known.
    let half = costs.iter().map(|_| 0.5).sum::<f64>();
    Ok(Some(half * (slower / least).ln() > LIKELIER.ln()))
}

/// How much faster than declared a cost may grow.
fn faster(name: &str) -> impl Iterator<Item = Monomial> {
    let n = Monomial::size(name);
    let root = n.sqrt();
    let squared = n.times(&n);
    [Monomial::log2(name), n, squared].into_iter().chain(root)
}

/// How far the best multiple of some growth, beside a fixed cost, is from the measurements: from
/// all, and from those before and from each size at which the constants may change.
struct Halves {
    whole: f64,
    before: Vec<f64>,
    after: Vec<f64>,
}

impl Halves {
    fn of(growth: &[f64], costs: &[f64]) -> Self {
        let ends = FEWEST_EQUAL..=costs.len().saturating_sub(FEWEST_EQUAL);
        let halves =
            ends.filter_map(|at| growth.split_at_checked(at).zip(costs.split_at_checked(at)));
        let halves =
            halves.map(|((low, high), (small, large))| (miss(low, small), miss(high, large)));
        let (before, after) = halves.unzip();
        Self {
            whole: miss(growth, costs),
            before,
            after,
        }
    }

    /// The least that this growth misses, where `other` may be that of up to so many smaller inputs.
    fn least_after(&self, other: &Self, small: usize) -> f64 {
        let changed = other.before.iter().zip(&self.after).take(small);
        let changed = changed.map(|(before, after)| before + after);
        changed.fold(f64::INFINITY, f64::min)
    }

    /// The least that this growth misses, where `other` or this may be that of the smaller inputs.
    fn least_miss(&self, other: &Self) -> f64 {
        let before = self
            .before
            .iter()
            .zip(&other.before)
            .map(|(a, b)| a.min(*b));
        let changed = before
            .zip(&self.after)
            .map(|(before, after)| before + after);
        changed.fold(self.whole, f64::min)
    }
}

/// How far the best multiple of some growth, beside a fixed cost, is from the costs: about the sum
/// of the squares of the misses, as shares of what it says, but where that is far too little it
/// counts less. Growth that falls is none.
fn miss(growth: &[f64], costs: &[f64]) -> f64 {
    let least = growth.iter().copied().fold(f64::INFINITY, f64::min);
    let mut said = costs.to_vec();
    for _ in 0..ROUNDS {
        let share = |values: &[f64]| {
            let shares = values.iter().zip(&said).map(|(a, by)| a / by.max(1.0));
            shares.collect::<Vec<_>>()
        };
        let target = share(costs);
        let best = |columns: &[Vec<f64>]| Solution::of(columns, &target).coefficients();
        let ones = vec![1.0; costs.len()];
        let (mut fixed, mut by) = match best(&[share(&ones), share(growth)]).as_slice() {
            [fixed, by] => (*fixed, *by),
            _ => return f64::INFINITY,
        };
        if by < 0.0 {
            return f64::INFINITY;
        }
        let off = least * TAKEN_OFF;
        if fixed < -by * off {
            let growth: Vec<_> = growth.iter().map(|growth| growth - off).collect();
            by = best(&[share(&growth)]).iter().sum();
            fixed = -by * off;
        }
        let each = growth.iter().zip(costs);
        let each = each.map(|(growth, cost)| by.mul_add(*growth, fixed).max(cost * FAR_LESS));
        said = each.collect();
    }
    let misses = costs.iter().zip(&said).map(|(cost, said)| {
        let of_said = cost.max(1.0) / said.max(1.0);
        2.0 * (of_said - 1.0 - of_said.ln()) + ROUNDING * ROUNDING
    });
    misses.sum()
}
