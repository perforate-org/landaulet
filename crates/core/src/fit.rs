//! The formula that measurements follow.

use std::collections::BTreeSet;

use crate::cost::Cost;
use crate::monomial::{MissingSize, Monomial, Sizes};
use crate::order::Order;
use crate::solve::least_squares;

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
const FEWEST_EQUAL: usize = 3;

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
    fn share(&self, cost: f64) -> f64 {
        cost / self.cost.abs().max(1.0)
    }
}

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
                .map(|term| Ok(point.share(term.eval(&point.sizes)?)));
            Ok((values.collect::<Result<_, _>>()?, point.share(point.cost)))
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

fn mean(values: impl ExactSizeIterator<Item = f64>) -> f64 {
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
    let values = points.iter().map(|point| term.eval(&point.sizes));
    let values = values.collect::<Result<Vec<_>, _>>()?;
    let least = values.iter().copied().fold(f64::INFINITY, f64::min);
    let shares = points
        .iter()
        .zip(values)
        .map(|(point, value)| point.share(by * (value - least)));
    Ok(shares.fold(0.0, f64::max))
}

/// The sizes that are not the same at every point.
fn varying(points: &[Point]) -> Vec<String> {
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

/// How the cost grows over a part of the range measured.
#[derive(Clone, Debug, PartialEq)]
pub struct Piece {
    from: Sizes,
    to: Sizes,
    shape: Shape,
}

impl Piece {
    /// The smallest input of the part.
    #[must_use]
    pub fn from(&self) -> &Sizes {
        &self.from
    }

    /// The largest input of the part.
    #[must_use]
    pub fn to(&self) -> &Sizes {
        &self.to
    }

    /// What the measurements in it say.
    #[must_use]
    pub fn shape(&self) -> &Shape {
        &self.shape
    }
}

/// [`explore`], but where no formula follows all the measurements and only one size differs, the
/// range is cut where the growth changes, as where a structure changes how it stores its data.
///
/// It is cut into the fewest parts that leave the fewest measurements without a formula. The last
/// part says how the cost grows for large inputs.
///
/// # Errors
///
/// When a measurement lacks a size that another has.
pub fn pieces(points: &[Point]) -> Result<Vec<Piece>, MissingSize> {
    let mut points = points.to_vec();
    if let [name] = varying(&points).as_slice() {
        let size = |point: &Point| point.sizes.get(name).unwrap_or_default();
        points.sort_by(|a, b| size(a).total_cmp(&size(b)));
        return cut(&points);
    }
    let shape = explore(&points)?;
    Ok(piece(&points, shape).into_iter().collect())
}

fn piece(points: &[Point], shape: Shape) -> Option<Piece> {
    let (first, last) = (points.first()?, points.last()?);
    Some(Piece {
        from: first.sizes.clone(),
        to: last.sizes.clone(),
        shape,
    })
}

/// A way to cut the measurements up to some point.
#[derive(Clone, Default)]
struct Cut {
    /// How many measurements no formula follows.
    without: usize,
    error: f64,
    pieces: Vec<Piece>,
}

impl Cut {
    /// This cut with one more part.
    fn and(&self, points: &[Point]) -> Result<Self, MissingSize> {
        let shape = explore(points)?;
        let without = match &shape {
            Shape::Unfit(_) => points.len(),
            Shape::Known(_) | Shape::Unclear(_) => 0,
        };
        let mut pieces = self.pieces.clone();
        let error = shape.closest().map_or(0.0, Fit::error);
        pieces.extend(piece(points, shape));
        Ok(Self {
            without: self.without.saturating_add(without),
            error: self.error + error,
            pieces,
        })
    }

    fn is_better_than(&self, other: &Self) -> bool {
        let rank = |cut: &Self| (cut.without, cut.pieces.len());
        let by_error = || self.error.total_cmp(&other.error);
        rank(self).cmp(&rank(other)).then_with(by_error).is_lt()
    }
}

fn cut(points: &[Point]) -> Result<Vec<Piece>, MissingSize> {
    // The best cut of the first 0, 1, 2 ... measurements.
    let mut cuts = vec![Cut::default()];
    for end in 1..=points.len() {
        let mut best: Option<Cut> = None;
        for (start, before) in cuts.iter().enumerate() {
            let cut = before.and(points.get(start..end).unwrap_or_default())?;
            if best.as_ref().is_none_or(|best| cut.is_better_than(best)) {
                best = Some(cut);
            }
        }
        cuts.extend(best);
    }
    Ok(cuts.pop().unwrap_or_default().pieces)
}
