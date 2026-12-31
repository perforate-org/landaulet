//! One of the ways that a function goes.

use landaulet_core::{Case, Fit, Order, Piece, Point, Sizes, TOLERANCE};

use super::better::at;
use crate::finding::Part;
use crate::known::Known;

/// What was measured where a function goes one way, as one formula follows it there.
#[derive(Clone)]
pub(super) struct Way<'a> {
    part: &'a Part,
    fits: &'a [Fit],
    /// By rising size.
    points: Vec<&'a Point>,
}

impl<'a> Way<'a> {
    /// One for each formula, by rising size. None where no formula follows the measurements.
    pub(super) fn all(parts: &'a [Part], size: &str) -> Vec<Self> {
        let of = |part: &'a Part, piece: &'a Piece| {
            let within = part.points.iter().filter(|it| piece.has(it.sizes()));
            Self {
                part,
                fits: piece.shape().allowed(),
                points: by_size(within, size),
            }
        };
        let parts = parts.iter();
        let ways = parts.flat_map(|part| part.pieces.iter().map(move |piece| of(part, piece)));
        let mut ways: Vec<_> = ways.filter(|way| !way.fits.is_empty()).collect();
        let least = |way: &Self| way.points.first().map_or(0.0, |point| at(point, size));
        ways.sort_by(|a, b| least(a).total_cmp(&least(b)));
        ways
    }

    /// The smallest input and the largest.
    pub(super) fn ends(&self) -> Option<[&'a Point; 2]> {
        Some([self.points.first()?, self.points.last()?])
    }

    /// Whether so many of its smallest inputs, or more, cost less than something.
    pub(super) fn begins_below(&self, cost: f64, inputs: usize) -> bool {
        let below = self.points.iter().take_while(|point| point.cost() < cost);
        below.count() >= inputs
    }

    /// All that the formula declared is for, by rising size.
    pub(super) fn declared_for(&self, size: &str) -> Vec<&'a Point> {
        by_size(self.part.points.iter(), size)
    }

    /// Whether another formula is declared where the other way is gone.
    pub(super) fn is_declared_apart(&self, other: &Self) -> bool {
        !std::ptr::eq(self.part, other.part)
    }

    /// The functions that it is declared to call: `T_scan(n)`.
    pub(super) fn calls(&self) -> Option<String> {
        self.part.formula.as_ref()?.composition()
    }

    /// What it costs on any input on which the functions that it calls were measured. None if it
    /// calls none, or does more than that.
    pub(super) fn cost(&self, known: &Known, sizes: &Sizes) -> Option<f64> {
        let formula = self.part.formula.as_ref()?;
        formula.callees().next()?;
        let explained = self.part.explained.as_ref();
        let explained = explained.filter(|it| it.error() <= TOLERANCE)?;
        let called = known.measured_at(formula, Case::Average, sizes)?;
        Some(called + explained.own().eval(sizes).ok()?)
    }

    /// The least that it costs, by all the formulas that the measurements allow.
    pub(super) fn at_least(&self, sizes: &Sizes) -> Option<f64> {
        let costs = self.each(sizes, |cost, error| cost * (1.0 - error));
        costs.into_iter().flatten().min_by(f64::total_cmp)
    }

    /// The most that it costs, by all of them.
    pub(super) fn at_most(&self, sizes: &Sizes) -> Option<f64> {
        let costs = self.each(sizes, |cost, error| cost * (1.0 + error));
        costs.into_iter().flatten().max_by(f64::total_cmp)
    }

    /// How much more another input costs, by the closest formula.
    pub(super) fn rise(&self, from: &Sizes, to: &Sizes) -> Option<f64> {
        let cost = self.fits.first()?.cost();
        Some(cost.eval(to).ok()? - cost.eval(from).ok()?)
    }

    fn each(&self, sizes: &Sizes, with: impl Fn(f64, f64) -> f64) -> Vec<Option<f64>> {
        let cost = |fit: &Fit| Some(with(fit.cost().eval(sizes).ok()?, fit.error()));
        self.fits.iter().map(cost).collect()
    }

    /// Whether it grows faster than another, whichever of the formulas are right.
    pub(super) fn outgrows(&self, other: &Self) -> bool {
        let orders = |way: &Self| -> Vec<Order> {
            let costs = way.fits.iter().map(Fit::cost);
            costs.map(landaulet_core::Cost::order).collect()
        };
        let others = orders(other);
        let faster = |a: &Order, b: &Order| b.is_within(a) && !a.is_within(b);
        let own = orders(self);
        own.iter().all(|a| others.iter().all(|b| faster(a, b)))
    }
}

fn by_size<'a>(points: impl Iterator<Item = &'a Point>, size: &str) -> Vec<&'a Point> {
    let mut points: Vec<_> = points.collect();
    points.sort_by(|a, b| at(a, size).total_cmp(&at(b, size)));
    points
}
