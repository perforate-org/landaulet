//! Cutting the range measured where the growth changes.

use super::fit::{Fit, Shape, explore};
use super::line::Line;
use super::point::{Point, varying};
use crate::monomial::{MissingSize, Sizes};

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
        let size = |point: &Point| point.sizes().get(name).unwrap_or_default();
        points.sort_by(|a, b| size(a).total_cmp(&size(b)));
        return cut(&points);
    }
    let shape = explore(&points)?;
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
