//! The formula that measurements follow.

use std::collections::BTreeSet;

use super::point::{Point, varying};
use super::solve::least_squares;
use crate::cost::Cost;
use crate::monomial::Monomial;
use crate::order::Order;
use crate::sizes::MissingSize;

/// How far, as a share of the cost, a formula may be from the measurements on average.
pub const TOLERANCE: f64 = 0.03;

/// Formulas whose errors differ by less than this share of the cost follow the measurements
/// equally well.
const NOISE: f64 = 0.001;

/// A term that adds less than this share of the cost over the whole range is no growth.
const NEGLIGIBLE: f64 = 0.01;

/// Fewer points than this let a formula with two terms fit anything.
const FEWEST: usize = 5;

/// Fewer points than this may cost the same by chance.
pub(crate) const FEWEST_EQUAL: usize = 3;

/// A formula and how well it follows the measurements.
#[derive(Clone, Debug, PartialEq)]
pub struct Fit {
    cost: Cost,
    error: f64,
}

impl Fit {
    /// The formula.
    #[must_use]
    pub fn cost(&self) -> &Cost {
        &self.cost
    }

    /// How far it is from the measurements on average, as a share of the cost. Each is set
    /// against the formula found without it.
    #[must_use]
    pub fn error(&self) -> f64 {
        self.error
    }

    /// The best sum of the terms given, and nothing else.
    pub(crate) fn of(
        terms: impl IntoIterator<Item = Monomial>,
        points: &[Point],
    ) -> Result<Self, MissingSize> {
        let terms: Vec<_> = terms.into_iter().collect();
        let rows = points.iter().map(|point| {
            let values = terms
                .iter()
                .map(|term| Ok(point.share(term.eval(point.sizes())?)));
            Ok((values.collect::<Result<_, _>>()?, point.share(point.cost())))
        });
        let rows = rows.collect::<Result<Vec<Row>, _>>()?;
        let squares = rows.iter().enumerate().map(|(out, (values, target))| {
            let others = rows.iter().enumerate().filter(|(at, _)| *at != out);
            let by = solve(terms.len(), others.map(|(_, row)| row));
            let guess: f64 = by.iter().zip(values).map(|(by, value)| by * value).sum();
            (guess - target).powi(2)
        });
        let error = mean(squares).sqrt();
        let by = solve(terms.len(), rows.iter());
        Ok(Self {
            cost: terms.into_iter().zip(by).collect(),
            error,
        })
    }
}

/// The value of each term at one point and the point's cost, both as shares of that cost.
type Row = (Vec<f64>, f64);

fn solve<'a>(terms: usize, rows: impl Iterator<Item = &'a Row>) -> Vec<f64> {
    let mut columns = vec![Vec::new(); terms];
    let mut target = Vec::new();
    for (values, cost) in rows {
        for (column, value) in columns.iter_mut().zip(values) {
            column.push(*value);
        }
        target.push(*cost);
    }
    least_squares(&columns, &target)
}

pub(crate) fn mean(values: impl ExactSizeIterator<Item = f64>) -> f64 {
    let count = u32::try_from(values.len()).map_or(f64::INFINITY, f64::from);
    values.sum::<f64>() / count.max(1.0)
}

/// What the measurements say of how a cost grows.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub enum Shape {
    /// One formula follows them.
    Known(Fit),
    /// Formulas of different orders follow them equally well: the closest first.
    Unclear(Vec<Fit>),
    /// No formula follows them. The closest, if there were enough points to look for one.
    Unfit(Option<Fit>),
}

impl Shape {
    /// The formulas that the measurements allow.
    #[must_use]
    pub fn allowed(&self) -> &[Fit] {
        match self {
            Self::Known(fit) => std::slice::from_ref(fit),
            Self::Unclear(fits) => fits,
            Self::Unfit(_) => &[],
        }
    }

    /// Whether a formula follows the measurements.
    pub(crate) fn is_followed(&self) -> bool {
        !matches!(self, Self::Unfit(_))
    }

    /// The closest formula, whether or not it follows the measurements.
    #[must_use]
    pub fn closest(&self) -> Option<&Fit> {
        match self {
            Self::Known(fit) => Some(fit),
            Self::Unclear(fits) => fits.first(),
            Self::Unfit(fit) => fit.as_ref(),
        }
    }
}

/// Looks for the formula the measurements follow: a fixed cost, and growth in the one or two
/// sizes that differ between them.
///
/// # Errors
///
/// When a measurement lacks a size that another has.
pub fn explore(points: &[Point]) -> Result<Shape, MissingSize> {
    if points.len() < FEWEST_EQUAL {
        return Ok(Shape::Unfit(None));
    }
    let fixed = Fit::of([Monomial::one()], points)?;
    if fixed.error < NEGLIGIBLE {
        return Ok(Shape::Known(fixed));
    }
    if points.len() < FEWEST {
        return Ok(Shape::Unfit(None));
    }
    let mut fits = Vec::new();
    for terms in hypotheses(&varying(points)) {
        let fit = Fit::of(terms.iter().cloned().chain([Monomial::one()]), points)?;
        let mut grows = true;
        for term in &terms {
            grows &= adds(fit.cost.coefficient(term), term, points)? > NEGLIGIBLE;
        }
        if grows {
            fits.push(fit);
        }
    }
    // Noise that a formula follows better by chance is no growth.
    if fixed.error <= TOLERANCE {
        fits.push(fixed.clone());
    }
    fits.sort_by(|a, b| a.error.total_cmp(&b.error));
    let Some(best) = fits.first().filter(|best| best.error <= TOLERANCE) else {
        return Ok(Shape::Unfit(fits.into_iter().next().or(Some(fixed))));
    };
    let near = (best.error * 1.5).max(best.error + NOISE);
    fits.retain(|fit| fit.error <= near);
    let orders: BTreeSet<Order> = fits.iter().map(|fit| fit.cost.order()).collect();
    if orders.len() > 1 {
        return Ok(Shape::Unclear(fits));
    }
    Ok(fits
        .into_iter()
        .next()
        .map_or(Shape::Unfit(None), Shape::Known))
}

/// The most that a term adds between two of the points, as a share of the cost there.
fn adds(by: f64, term: &Monomial, points: &[Point]) -> Result<f64, MissingSize> {
    let values = points.iter().map(|point| term.eval(point.sizes()));
    let values = values.collect::<Result<Vec<_>, _>>()?;
    let least = values.iter().copied().fold(f64::INFINITY, f64::min);
    let shares = points
        .iter()
        .zip(values)
        .map(|(point, value)| point.share(by * (value - least)));
    Ok(shares.fold(0.0, f64::max))
}

/// How a cost may grow with one size.
fn growths(name: &str) -> [Monomial; 7] {
    let (n, log) = (Monomial::size(name), Monomial::log2(name));
    let squared = n.times(&n);
    [
        log.clone(),
        n.sqrt().unwrap_or_default(),
        n.clone(),
        n.times(&log),
        squared.clone(),
        squared.times(&log),
        squared.times(&n),
    ]
}

/// The sets of growing terms that a cost may consist of, beside a fixed cost.
fn hypotheses(names: &[String]) -> Vec<Vec<Monomial>> {
    match names {
        [n] => growths(n).into_iter().map(|term| vec![term]).collect(),
        [m, n] => {
            let mut sets: Vec<_> = [m, n]
                .iter()
                .flat_map(|name| growths(name))
                .map(|t| vec![t])
                .collect();
            for a in growths(m) {
                for b in growths(n) {
                    let both = a.times(&b);
                    sets.push(vec![both.clone()]);
                    sets.push(vec![a.clone(), b.clone()]);
                    sets.push(vec![a.clone(), both.clone()]);
                    sets.push(vec![b, both]);
                }
            }
            sets
        }
        _ => Vec::new(),
    }
}
