//! The formula that measurements follow.

use std::collections::BTreeSet;

use super::exp;
use super::point::{Point, varying};
use super::solve::Solution;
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
        // The value of each term at every point, and the points' costs, all as shares of the cost.
        let column = |term: &Monomial| {
            let shares = points.iter();
            let shares = shares.map(|point| Ok(point.share(term.eval(point.sizes())?)));
            shares.collect::<Result<Vec<_>, _>>()
        };
        let columns = terms.iter().map(column).collect::<Result<Vec<_>, _>>()?;
        let target: Vec<_> = points.iter().map(|p| p.share(p.cost())).collect();
        let solution = Solution::of(&columns, &target);
        let error = mean(solution.misses().map(|miss| miss * miss)).sqrt();
        let by = solution.coefficients();
        Ok(Self {
            cost: terms.into_iter().zip(by).collect(),
            error,
        })
    }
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
    explore_with(points, &[])
}

/// Like [`explore`], also trying the non-constant terms in `extra` (such as those from a
/// declaration: `log(n)^2`, `n^4`, or terms in three or more sizes).
///
/// # Errors
///
/// When a measurement lacks a size that another has.
pub fn explore_with(points: &[Point], extra: &[Monomial]) -> Result<Shape, MissingSize> {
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
    let candidates = all_hypotheses(points, extra);
    let mut seen: BTreeSet<Vec<Monomial>> =
        candidates.iter().map(|terms| sorted_terms(terms)).collect();
    for terms in candidates {
        if let Some(fit) = fit_candidate(&terms, points)? {
            fits.push(fit);
        }
    }
    add_exponential_fits(points, &mut seen, &mut fits)?;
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

fn add_exponential_fits(
    points: &[Point],
    seen: &mut BTreeSet<Vec<Monomial>>,
    fits: &mut Vec<Fit>,
) -> Result<(), MissingSize> {
    if fits.iter().any(|fit| fit.error <= NOISE) {
        return Ok(());
    }
    let names = varying(points);
    let [name] = names.as_slice() else {
        return Ok(());
    };
    let declared_exp = best_declared_exp(fits);
    let min_cost = points
        .iter()
        .map(Point::cost)
        .fold(f64::INFINITY, f64::min)
        .max(0.0);
    let score = |term: &Monomial| {
        Fit::of([term.clone(), Monomial::one()], points).map_or(f64::INFINITY, |fit| fit.error())
    };
    for term in exp::candidates(points, name, TOLERANCE * 2.0, score) {
        let candidate = vec![term];
        if seen.insert(candidate.clone())
            && let Some(fit) = fit_candidate(&candidate, points)?
            && is_plausible_exponential(&fit, min_cost, declared_exp)
        {
            fits.push(fit);
        }
    }
    Ok(())
}

fn is_plausible_exponential(fit: &Fit, min_cost: f64, declared_exp: f64) -> bool {
    // A large negative constant lets `a * b^n - c` cancel its Taylor expansion and mimic a
    // polynomial on a narrow range; real exponential costs have non-negative setup overhead.
    if fit.cost.fixed() < -TOLERANCE * min_cost {
        return false;
    }
    !(declared_exp <= TOLERANCE && fit.error + NOISE >= declared_exp)
}

fn best_declared_exp(fits: &[Fit]) -> f64 {
    fits.iter()
        .filter(|fit| fit.cost.terms().any(|(term, _)| term.is_exponential()))
        .map(Fit::error)
        .fold(f64::INFINITY, f64::min)
}

fn fit_candidate(terms: &[Monomial], points: &[Point]) -> Result<Option<Fit>, MissingSize> {
    if points.len() < terms.len().saturating_add(FEWEST_EQUAL) {
        return Ok(None);
    }
    let fit = Fit::of(terms.iter().cloned().chain([Monomial::one()]), points)?;
    for term in terms {
        if adds(fit.cost.coefficient(term), term, points)? <= NEGLIGIBLE {
            return Ok(None);
        }
    }
    Ok(Some(fit))
}

/// Standard hypotheses plus any valid non-constant candidate terms from `extra`.
fn all_hypotheses(points: &[Point], extra: &[Monomial]) -> Vec<Vec<Monomial>> {
    let mut sets = hypotheses(&varying(points));
    let Some(first) = points.first() else {
        return sets;
    };
    let usable: Vec<Monomial> = extra
        .iter()
        .filter(|term| !term.is_one() && term.eval(first.sizes()).is_ok())
        .cloned()
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect();
    if usable.is_empty() {
        return sets;
    }
    let mut seen: BTreeSet<Vec<Monomial>> = sets.iter().map(|terms| sorted_terms(terms)).collect();
    let mut push = |candidate: Vec<Monomial>| {
        let key = sorted_terms(&candidate);
        if seen.insert(key) {
            sets.push(candidate);
        }
    };
    for term in &usable {
        push(vec![term.clone()]);
    }
    if usable.len() > 1 {
        push(usable);
    }
    sets
}

fn sorted_terms(terms: &[Monomial]) -> Vec<Monomial> {
    let mut sorted = terms.to_vec();
    sorted.sort();
    sorted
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
