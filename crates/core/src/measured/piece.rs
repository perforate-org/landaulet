//! Cutting the range measured where the growth changes.

use super::fit::{FEWEST_EQUAL, Fit, NEGLIGIBLE, Shape, explore_with};
use super::line::Line;
use super::point::{Point, varying};
use super::scatter::is_scattered;
use crate::monomial::Monomial;
use crate::sizes::{MissingSize, Sizes};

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

    /// Whether an input is in the part. Where several sizes differ there is only one part.
    #[must_use]
    pub fn has(&self, sizes: &Sizes) -> bool {
        let ends = self.from.iter().zip(self.to.iter());
        let differing = ends.filter(|((_, from), (_, to))| from.total_cmp(to).is_ne());
        let differing: Vec<_> = differing.collect();
        let [((name, from), (_, to))] = differing.as_slice() else {
            return true;
        };
        sizes
            .get(name)
            .is_some_and(|size| (from..=to).contains(&&size))
    }

    /// Whether a formula follows it over all of a line from one size to another.
    pub(crate) fn follows(&self, line: &Line<'_>, low: f64, high: f64) -> bool {
        self.shape.is_followed() && line.size(&self.from) <= low && high <= line.size(&self.to)
    }

    /// Whether it is followed, but not closely.
    #[must_use]
    pub fn is_loose(&self) -> bool {
        let closest = self.shape.closest();
        self.shape.is_followed() && closest.is_some_and(|fit| fit.error() > NEGLIGIBLE)
    }

    /// What the measurements in it say.
    #[must_use]
    pub fn shape(&self) -> &Shape {
        &self.shape
    }
}

/// [`explore`](super::fit::explore), but where no formula follows all the measurements and only
/// one size differs, the range is cut where the growth changes, as where a structure changes how
/// it stores its data.
///
/// Measurements that go up and down from one size to the next are not cut, since some formula follows
/// a few of them by chance.
///
/// It is cut into the fewest parts that leave the fewest measurements without a formula. The last
/// part says how the cost grows for large inputs.
///
/// # Errors
///
/// When a measurement lacks a size that another has.
pub fn pieces(points: &[Point]) -> Result<Vec<Piece>, MissingSize> {
    pieces_with(points, &[])
}

/// Like [`pieces`], also trying the non-constant terms in `extra` as candidate hypotheses.
///
/// # Errors
///
/// When a measurement lacks a size that another has.
pub fn pieces_with(points: &[Point], extra: &[Monomial]) -> Result<Vec<Piece>, MissingSize> {
    let mut points = points.to_vec();
    if let [name] = varying(&points).as_slice() {
        let size = |point: &Point| point.sizes().get(name).unwrap_or_default();
        points.sort_by(|a, b| size(a).total_cmp(&size(b)));
        return cut(&points, extra);
    }
    let shape = explore_with(&points, extra)?;
    Ok(piece(&points, shape).into_iter().collect())
}

fn piece(points: &[Point], shape: Shape) -> Option<Piece> {
    let (first, last) = (points.first()?, points.last()?);
    Some(Piece {
        from: first.sizes().clone(),
        to: last.sizes().clone(),
        shape,
    })
}

/// Whether one formula follows all the measurements.
pub(crate) fn settled(pieces: &[Piece]) -> bool {
    matches!(pieces, [piece] if piece.shape.is_followed())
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
    fn and(&self, points: &[Point], extra: &[Monomial]) -> Result<Self, MissingSize> {
        let shape = if points.len() < FEWEST_EQUAL {
            Shape::Unfit(None)
        } else {
            explore_with(points, extra)?
        };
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

    /// Whether appending a segment of length `len` cannot beat `best`.
    fn cannot_beat(&self, len: usize, best: &Self) -> bool {
        let min_without = if len < FEWEST_EQUAL {
            self.without.saturating_add(len)
        } else {
            self.without
        };
        let min_rank = (min_without, self.pieces.len().saturating_add(1));
        min_rank > (best.without, best.pieces.len())
    }

    fn is_optimal_single(&self) -> bool {
        self.without == 0 && self.pieces.len() == 1
    }

    fn into_pieces(self) -> Vec<Piece> {
        self.pieces
    }

    fn is_better_than(&self, other: &Self) -> bool {
        let rank = |cut: &Self| (cut.without, cut.pieces.len());
        let by_error = || self.error.total_cmp(&other.error);
        rank(self).cmp(&rank(other)).then_with(by_error).is_lt()
    }
}

fn cut(points: &[Point], extra: &[Monomial]) -> Result<Vec<Piece>, MissingSize> {
    if points.is_empty() {
        return Ok(Vec::new());
    }
    // Fast path: one formula following all points is strictly optimal (`without == 0, pieces == 1`).
    let whole = explore_with(points, extra)?;
    if whole.is_followed() || is_scattered(points) {
        return Ok(piece(points, whole).into_iter().collect());
    }
    // The best cut of the first 0, 1, 2 ... measurements.
    let mut cuts = vec![Cut::default()];
    for end in 1..=points.len() {
        cuts.extend(best_cut(&cuts, points, end, extra)?);
    }
    Ok(cuts.pop().unwrap_or_default().into_pieces())
}

fn best_cut(
    cuts: &[Cut],
    points: &[Point],
    end: usize,
    extra: &[Monomial],
) -> Result<Option<Cut>, MissingSize> {
    let mut best: Option<Cut> = None;
    for (start, before) in cuts.iter().enumerate() {
        let len = end.saturating_sub(start);
        if best
            .as_ref()
            .is_some_and(|best| before.cannot_beat(len, best))
        {
            continue;
        }
        let cut = before.and(points.get(start..end).unwrap_or_default(), extra)?;
        let optimal = cut.is_optimal_single();
        if best.as_ref().is_none_or(|best| cut.is_better_than(best)) {
            best = Some(cut);
        }
        if optimal {
            break;
        }
    }
    Ok(best)
}
