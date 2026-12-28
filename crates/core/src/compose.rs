//! A function's cost set against the functions it calls.

use crate::cost::Cost;
use crate::fit::Point;
use crate::formula::Formula;
use crate::monomial::{MissingSize, Monomial, Sizes};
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

    /// The whole cost, for large inputs.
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

/// Splits measurements of a function that costs `formula` into the functions it calls and the rest:
/// a multiple of each count of calls, whatever else the formula names and a fixed cost.
///
/// `calls` is what the functions called cost together for large inputs. `called` is what they cost
/// at a point, which differs where one of them costs something else for small inputs.
///
/// # Errors
///
/// When a measurement lacks a size that a formula names, and those of `called`.
pub fn explain<E: From<MissingSize>>(
    formula: &Formula,
    calls: Cost,
    mut called: impl FnMut(&Sizes) -> Result<f64, E>,
    points: &[Point],
) -> Result<Explained, E> {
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
        let called = called(point.sizes())? / measured;
        for (column, term) in columns.iter_mut().zip(&terms) {
            column.push(term.eval(point.sizes())? / measured);
        }
        left.push(point.cost() / measured - called);
        shares.push(called);
    }
    let by = least_squares(&columns, &left);
    let mut squares = 0.0;
    for (at, left) in left.iter().enumerate() {
        let column = columns
            .iter()
            .map(|column| column.get(at).copied().unwrap_or_default());
        let own: f64 = column.zip(&by).map(|(value, by)| value * by).sum();
        squares += (own - left).powi(2);
    }
    let count = u32::try_from(points.len())
        .map_or(f64::INFINITY, f64::from)
        .max(1.0);
    Ok(Explained {
        calls,
        own: terms.into_iter().zip(by).collect(),
        share: shares.iter().sum::<f64>() / count,
        error: (squares / count).sqrt(),
    })
}
