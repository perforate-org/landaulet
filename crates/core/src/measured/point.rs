//! Measurements.

use std::collections::BTreeSet;

use crate::sizes::Sizes;

/// What one input cost.
#[derive(Clone, Debug, PartialEq)]
pub struct Point {
    sizes: Sizes,
    cost: f64,
}

impl Point {
    /// A cost measured on an input of the sizes given.
    #[must_use]
    pub fn new(sizes: Sizes, cost: f64) -> Self {
        Self { sizes, cost }
    }

    /// The input's sizes.
    #[must_use]
    pub fn sizes(&self) -> &Sizes {
        &self.sizes
    }

    /// What it cost.
    #[must_use]
    pub fn cost(&self) -> f64 {
        self.cost
    }

    /// A cost as a share of this one.
    pub(crate) fn share(&self, cost: f64) -> f64 {
        cost / self.cost.abs().max(1.0)
    }
}

/// The sizes that are not the same at every point.
#[must_use]
pub fn varying(points: &[Point]) -> Vec<String> {
    let mut names = BTreeSet::new();
    if let Some(first) = points.first() {
        for point in points {
            let differs = |&(name, size): &(&str, f64)| first.sizes.get(name) != Some(size);
            let differing = point.sizes.iter().filter(differs);
            names.extend(differing.map(|(name, _)| name.to_owned()));
        }
    }
    names.into_iter().collect()
}
