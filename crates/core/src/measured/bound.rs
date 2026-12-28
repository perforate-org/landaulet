//! Bounds of costs that no formula follows.

use super::fit::{FEWEST_EQUAL, Fit, TOLERANCE, mean};
use super::line::larger_half;
use super::point::{Point, varying};
use crate::cost::Cost;
use crate::monomial::Monomial;
use crate::order::Order;
use crate::sizes::MissingSize;

/// How a cost that no formula follows stays between two multiples of some growth, as where it rises
/// and falls.
#[derive(Clone, Debug, PartialEq)]
pub struct Bound {
    growth: Cost,
    least: f64,
    mean: f64,
    most: f64,
}

impl Bound {
    /// The bounds of a cost that stays below a multiple of an order: the closest of two constants,
    /// two multiples of the order with a fixed part of 1, and two of the order with the fixed part
    /// that suits the larger half of the inputs, by doubling sizes, best. None if the multiple is
    /// still rising in the last quarter of them, or there are too few to tell.
    ///
    /// # Errors
    ///
    /// When a measurement lacks a size that the order names.
    pub fn find(points: &[Point], order: &Order) -> Result<Option<Self>, MissingSize> {
        let growth = Cost::from(order);
        let growth = if growth.fixed() > 0.0 {
            growth
        } else {
            growth.plus(&Cost::constant(1.0))
        };
        let larger = larger_half(points);
        let order = growth.order();
        let terms = order.terms().cloned().chain([Monomial::one()]);
        let suited = Fit::of(terms, &larger)?;
        let mut bounds = Vec::new();
        for growth in [Cost::constant(1.0), growth, suited.cost().clone()] {
            bounds.extend(Self::of(points, growth)?);
        }
        let closest = bounds.into_iter();
        Ok(closest.min_by(|a, b| a.spread().total_cmp(&b.spread())))
    }

    /// The bounds as multiples of `growth`. None also if that is no cost at all for some input, as
    /// where the fixed part that suits the larger ones takes off.
    fn of(points: &[Point], growth: Cost) -> Result<Option<Self>, MissingSize> {
        let varying = varying(points);
        let [name] = varying.as_slice() else {
            return Ok(None);
        };
        let mut multiples = Vec::new();
        for point in points {
            let size = point.sizes().get(name).unwrap_or_default();
            let by = growth.eval(point.sizes())?;
            if by <= 0.0 {
                return Ok(None);
            }
            multiples.push((size.max(1.0).log2(), point.cost() / by));
        }
        multiples.sort_by(|(a, _), (b, _)| a.total_cmp(b));
        let (Some((first, _)), Some((last, _))) = (multiples.first(), multiples.last()) else {
            return Ok(None);
        };
        let (middle, late) = (f64::midpoint(*first, *last), first + (last - first) * 0.75);
        // At least three late ones: fewer may be low by chance.
        let split = multiples.partition_point(|(size, _)| *size <= late);
        let split = split.min(multiples.len().saturating_sub(FEWEST_EQUAL));
        let (early, late) = multiples.split_at(split);
        // The smallest inputs are apart: what the first call readies makes them dear.
        let small = early.partition_point(|(size, _)| *size <= middle);
        let small = small.min(early.len().saturating_sub(1));
        let before = early.get(small..).unwrap_or_default();
        let mean_of = |of: &[(f64, f64)]| mean(of.iter().map(|(_, by)| *by));
        let rises = mean_of(late) > mean_of(before) * (1.0 + TOLERANCE);
        if early.len() < FEWEST_EQUAL || rises {
            return Ok(None);
        }
        let all = multiples.iter().map(|(_, by)| *by);
        Ok(Some(Self {
            least: all.clone().fold(f64::INFINITY, f64::min),
            mean: mean(all.clone()),
            most: all.fold(f64::NEG_INFINITY, f64::max),
            growth,
        }))
    }

    /// How many times the least multiple the most is.
    fn spread(&self) -> f64 {
        self.most / self.least.max(f64::MIN_POSITIVE)
    }

    /// The least that it costs.
    #[must_use]
    pub fn least(&self) -> Cost {
        self.growth.times(&Cost::constant(self.least))
    }

    /// The mean of the multiples measured.
    #[must_use]
    pub fn mean(&self) -> Cost {
        self.growth.times(&Cost::constant(self.mean))
    }

    /// The most that it costs.
    #[must_use]
    pub fn most(&self) -> Cost {
        self.growth.times(&Cost::constant(self.most))
    }
}
