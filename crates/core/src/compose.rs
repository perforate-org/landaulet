//! A function's cost set against the functions it calls.

use crate::cost::Cost;
use crate::fit::Point;

use crate::formula::Formula;
use crate::monomial::{MissingSize, Monomial};
use crate::solve::least_squares;

/// A function's cost, split into what it calls and what it does itself.
#[derive(Clone, Debug, PartialEq)]
pub struct Explained {
    calls: Cost,
    own: Cost,
    share: f64,
    error: f64,
}

impl Explained {
    /// What the functions called cost together.
    #[must_use]
    pub fn calls(&self) -> &Cost {
        &self.calls
    }

    /// What the function does beside: something each time it calls, and something once. It is
    /// negative where the functions called are cheaper inlined than on their own.
    #[must_use]
    pub fn own(&self) -> &Cost {
        &self.own
    }

    /// The whole cost.
    #[must_use]
    pub fn cost(&self) -> Cost {
        self.calls.plus(&self.own)
    }

    /// The share of the measured cost that the functions called account for, on average.
    #[must_use]
    pub fn share(&self) -> f64 {
        self.share
    }

    /// How far the whole cost is from the measurements on average, as a share of them.
    #[must_use]
    pub fn error(&self) -> f64 {
        self.error
    }
}

/// Splits measurements of a function that costs `formula` into the functions it calls, which cost
/// `calls` together, and the rest: a multiple of each count of calls and a fixed cost.
///
/// # Errors
///
/// When a measurement lacks a size that a formula names.
pub fn explain(formula: &Formula, calls: Cost, points: &[Point]) -> Result<Explained, MissingSize> {
    let counts = formula.calls().iter().flat_map(|call| call.times().terms());
    let mut terms = vec![Monomial::one()];
    for (term, _) in counts.chain(formula.own().terms()) {
        if !terms.contains(term) {
            terms.push(term.clone());
        }
    }
    let mut columns = vec![Vec::new(); terms.len()];
    let (mut left, mut shares) = (Vec::new(), Vec::new());
    for point in points {
        let measured = point.cost().abs().max(1.0);
        let called = calls.eval(point.sizes())? / measured;
        for (column, term) in columns.iter_mut().zip(&terms) {
            column.push(term.eval(point.sizes())? / measured);
        }
        left.push(point.cost() / measured - called);
        shares.push(called);
    }
    let by = least_squares(&columns, &left);
    let own: Cost = terms.into_iter().zip(by).collect();
    let whole = calls.plus(&own);
    let mut squares = 0.0;
    for point in points {
        let off = (whole.eval(point.sizes())? - point.cost()) / point.cost().abs().max(1.0);
        squares += off * off;
    }
    let count = u32::try_from(points.len())
        .map_or(f64::INFINITY, f64::from)
        .max(1.0);
    Ok(Explained {
        calls,
        own,
        share: shares.iter().sum::<f64>() / count,
        error: (squares / count).sqrt(),
    })
}
