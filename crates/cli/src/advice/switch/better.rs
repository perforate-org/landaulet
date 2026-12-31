//! How far another way costs less.

use landaulet_core::{Point, Sizes};

/// Where the way not taken costs less.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Better {
    /// It does so from the switch up or down to this size.
    pub(crate) until: f64,
    pub(crate) reach: Reach,
    /// How much less right at the switch, as a share.
    pub(crate) saves: f64,
    pub(crate) basis: Basis,
}

/// Whether the way not taken costs less any further.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Reach {
    /// Not on the next size, or that is not sure.
    Ends,
    /// Nothing is known of the next size.
    AsMeasured,
}

/// How it is known what the way not taken costs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Basis {
    /// Both ways are functions that were measured on such inputs themselves.
    Measured,
    /// It costs no more on a smaller input than on a larger one, or goes on as it was measured.
    Followed,
}

/// The inputs from one to another, of which only one size differs.
pub(super) struct Along<'a> {
    pub(super) size: &'a str,
    pub(super) from: &'a Point,
    pub(super) to: &'a Point,
}

impl Along<'_> {
    /// How far it costs less, which it does at the start. `costs_less` says so of an input, and None
    /// where that is not known.
    pub(super) fn better(
        &self,
        saves: f64,
        basis: Basis,
        costs_less: impl Fn(&Sizes) -> Option<bool>,
    ) -> Better {
        let steps = (at(self.to, self.size) - at(self.from, self.size)).abs();
        let is_less = |step: f64| costs_less(&self.after(step));
        // In doubled steps first, and then by halves.
        let doubled = std::iter::successors(Some(1.0), |step| Some(step * 2.0));
        let doubled = doubled.take_while(|step| *step < steps);
        let (mut less, mut not) = (0.0, steps + 1.0);
        for step in doubled.chain([steps]) {
            if is_less(step) != Some(true) {
                not = step;
                break;
            }
            less = step;
        }
        while not - less > 1.0 {
            let middle = f64::midpoint(less, not).floor();
            if is_less(middle) == Some(true) {
                less = middle;
            } else {
                not = middle;
            }
        }
        let reach = if not <= steps && is_less(not).is_some() {
            Reach::Ends
        } else {
            Reach::AsMeasured
        };
        Better {
            until: at_step(self, less),
            reach,
            saves,
            basis,
        }
    }

    /// The input so many sizes further.
    pub(super) fn after(&self, step: f64) -> Sizes {
        let there = at_step(self, step);
        let with = |(name, size)| (name, if name == self.size { there } else { size });
        self.from.sizes().iter().map(with).collect()
    }
}

fn at_step(along: &Along<'_>, step: f64) -> f64 {
    let [from, to] = [along.from, along.to].map(|point| at(point, along.size));
    step.mul_add((to - from).signum(), from)
}

/// A size of the input that a measurement is of.
pub(super) fn at(point: &Point, size: &str) -> f64 {
    point.sizes().get(size).unwrap_or_default()
}
