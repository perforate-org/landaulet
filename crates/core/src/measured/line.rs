//! Measurements of inputs that differ in one size only.

use super::point::{Point, varying};
use crate::sizes::Sizes;

/// How many times as much as its neighbours a single size must cost to be a peak.
pub(crate) const PEAK: f64 = 1.1;

/// Measurements of inputs that differ in one size, a whole number.
pub(crate) struct Line<'a> {
    name: String,
    /// The size and the cost, the smallest first.
    points: Vec<(f64, f64)>,
    first: &'a Sizes,
}

impl<'a> Line<'a> {
    pub(crate) fn of(points: &'a [Point]) -> Option<Self> {
        let varying = varying(points);
        let [name] = varying.as_slice() else {
            return None;
        };
        let size = |point: &Point| (point.sizes().get(name).unwrap_or_default(), point.cost());
        let mut line: Vec<_> = points.iter().map(size).collect();
        line.sort_by(|(a, _), (b, _)| a.total_cmp(b));
        let whole = line.iter().all(|(size, _)| size.fract().abs() <= 0.0);
        whole.then_some(Self {
            name: name.clone(),
            points: line,
            first: points.first()?.sizes(),
        })
    }

    pub(crate) fn name(&self) -> &str {
        &self.name
    }

    /// The measurements, the smallest input first.
    pub(crate) fn sorted(&self, points: &[Point]) -> Vec<Point> {
        let mut points = points.to_vec();
        points.sort_by(|a, b| self.size(a.sizes()).total_cmp(&self.size(b.sizes())));
        points
    }

    /// How far each measurement is from the line between those beside it, by doubling sizes and
    /// costs, as a share of the cost.
    pub(crate) fn misses(&self) -> impl Iterator<Item = f64> {
        let at = |(size, cost): (f64, f64)| (size.max(1.0).ln(), cost.max(1.0).ln());
        self.points.windows(3).filter_map(move |around| {
            let [before, here, after] = *around else {
                return None;
            };
            let ((low, before), (size, cost), (high, after)) = (at(before), at(here), at(after));
            let share = if high > low {
                (size - low) / (high - low)
            } else {
                0.5
            };
            Some((cost - before - (after - before) * share).abs())
        })
    }

    pub(crate) fn size(&self, sizes: &Sizes) -> f64 {
        sizes.get(&self.name).unwrap_or_default()
    }

    /// The input of that size, the others being as in the rest.
    pub(crate) fn at(&self, size: f64) -> Sizes {
        let with = |(name, other)| (name, if name == self.name { size } else { other });
        self.first.iter().map(with).collect()
    }

    /// What was measured at a size.
    fn cost(&self, size: f64) -> Option<f64> {
        let at = self
            .points
            .binary_search_by(|(known, _)| known.total_cmp(&size));
        self.points.get(at.ok()?).map(|(_, cost)| *cost)
    }

    /// Whether an input was measured.
    pub(crate) fn has(&self, sizes: &Sizes) -> bool {
        self.cost(self.size(sizes)).is_some()
    }

    fn largest(&self) -> f64 {
        self.points.last().map_or(0.0, |(size, _)| *size)
    }

    /// The sizes measured, each with the next one.
    pub(crate) fn gaps(&self) -> impl Iterator<Item = (f64, f64)> {
        let next = self.points.iter().skip(1);
        self.points
            .iter()
            .zip(next)
            .map(|((low, _), (high, _))| (*low, *high))
    }

    /// The size after the largest, if nothing was measured right beside that.
    pub(crate) fn after_the_largest(&self) -> Option<Sizes> {
        let largest = self.largest();
        let alone = self.cost(largest - 1.0).is_none();
        alone.then(|| self.at(largest + 1.0))
    }

    /// Whether the cost changes a lot from one size to the one right after it.
    pub(crate) fn jumps(&self) -> bool {
        let far = |a: f64, b: f64| a.max(b) > a.min(b) * PEAK;
        let changes = |(size, cost): &(f64, f64)| {
            self.cost(size + 1.0).is_some_and(|after| far(*cost, after))
        };
        self.points.iter().any(changes)
    }

    /// A size right beside each of those measured, unless it is known. Where the one after costs
    /// much less, also the one before.
    pub(crate) fn beside_each(&self) -> Vec<Sizes> {
        let beside =
            |(size, cost): &(f64, f64)| match (self.cost(size - 1.0), self.cost(size + 1.0)) {
                (None, None) => Some(size + 1.0),
                (None, Some(after)) if *cost > after * PEAK && *size > 1.0 => Some(size - 1.0),
                _ => None,
            };
        let sizes = self.points.iter().filter_map(beside);
        sizes.map(|size| self.at(size)).collect()
    }

    /// The sizes, not measured yet, right beside those that cost more than the ones around them.
    pub(crate) fn beside_bumps(&self) -> Vec<Sizes> {
        let mut sizes = Vec::new();
        for around in self.points.windows(3) {
            let [(low, before), (size, cost), (high, after)] = *around else {
                continue;
            };
            if cost > before.max(after) * PEAK {
                let beside = [(low, size - 1.0), (high, size + 1.0)];
                let new = beside.into_iter();
                let new = new.filter(|(known, new)| known.total_cmp(new).is_ne());
                sizes.extend(new.map(|(_, new)| new));
            }
        }
        sizes.into_iter().map(|size| self.at(size)).collect()
    }

    /// Whether an input costs more than those right before and right after it, or than the one
    /// before where it is the largest.
    pub(crate) fn is_dear(&self, point: &Point) -> bool {
        let size = self.size(point.sizes());
        let beside = match (self.cost(size - 1.0), self.cost(size + 1.0)) {
            (Some(before), Some(after)) => before.max(after),
            (Some(before), None) if self.is_largest(point) => before,
            _ => return false,
        };
        point.cost() > beside * PEAK
    }

    /// Whether no larger input was measured.
    pub(crate) fn is_largest(&self, point: &Point) -> bool {
        self.largest() <= self.size(point.sizes())
    }

    /// Whether an input is in the larger half of the range, by doubling sizes.
    pub(crate) fn is_large(&self, point: &Point) -> bool {
        let least = self.points.first().map_or(0.0, |(size, _)| *size);
        self.size(point.sizes()) > (least * self.largest()).sqrt()
    }
}

/// The measurements in the larger half of the range, by doubling sizes.
pub(crate) fn larger_half(points: &[Point]) -> Vec<Point> {
    let line = Line::of(points);
    let is_large = |point: &&Point| line.as_ref().is_none_or(|line| line.is_large(point));
    points.iter().filter(is_large).cloned().collect()
}
