//! How what a function costs stands to what it declares.

use landaulet_core::{
    Bound, Case, Cost, Explained, Fit, Formula, Order, Piece, Point, Shape, Sizes, TOLERANCE,
};

use crate::Failure;
use crate::check::Outcome;
use crate::measured::Dearest;
use crate::record::{Entry, Range};

/// How much dearer, as a share of the cost recorded, a function may become.
const DRIFT: f64 = 0.05;

/// How the measurements in a case stand to the order declared for it.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Verdict {
    /// The cost grows as declared, or slower.
    Holds(Order),
    /// Some of the formulas that the measurements allow do, others do not; or none follows them.
    Unclear(Order),
    /// No formula follows it, but it stays below a multiple of the order declared.
    Bounded(Order, Bound),
    /// It grows faster than this.
    Exceeds(Order),
    /// The order declared cannot be told.
    Untold(String),
    /// None is declared.
    Undeclared,
}

/// What was found of a function in one case.
pub(crate) struct Finding {
    pub(crate) case: Case,
    /// One for each formula declared, but for those without a measurement.
    pub(crate) parts: Vec<Part>,
    /// The dearest of the calls made in a row.
    pub(crate) dearest: Option<Dearest>,
    /// Where it costs more than recorded, the inputs and by what share.
    pub(crate) dearer: Vec<(Sizes, f64)>,
}

/// What was found over a part of the range, for which one formula is declared.
pub(crate) struct Part {
    pub(crate) points: Vec<Point>,
    /// The measurements at single sizes that cost more than right before and after.
    pub(crate) peaks: Vec<Point>,
    pub(crate) pieces: Vec<Piece>,
    pub(crate) verdict: Verdict,
    pub(crate) formula: Option<Formula>,
    /// The formula declared, filled in with what the functions called cost, where that is known.
    pub(crate) explained: Option<Explained>,
}

impl Finding {
    pub(crate) fn points(&self) -> impl Iterator<Item = &Point> {
        let parts = self.parts.iter();
        parts.flat_map(|part| part.points.iter().chain(&part.peaks))
    }

    /// What to keep of the cost.
    pub(crate) fn ranges(&self) -> Result<Vec<Range>, Failure> {
        let ranges = self.parts.iter().map(Part::ranges);
        Ok(ranges.collect::<Result<Vec<_>, _>>()?.concat())
    }

    pub(crate) fn outcome(&self) -> Outcome {
        let broken = self.parts.iter().any(|part| match part.verdict {
            Verdict::Exceeds(_) | Verdict::Untold(_) => true,
            Verdict::Holds(_)
            | Verdict::Unclear(_)
            | Verdict::Bounded(..)
            | Verdict::Undeclared => false,
        });
        if broken || !self.dearer.is_empty() {
            Outcome::Broken
        } else {
            Outcome::Holds
        }
    }
}

impl Part {
    /// The formula declared, where the measurements alone point to none and it follows them.
    pub(crate) fn declared(&self) -> Option<&Explained> {
        let shape = self.pieces.last()?.shape();
        let told = matches!(shape, Shape::Known(_));
        self.explained
            .as_ref()
            .filter(|explained| !told && explained.error() <= TOLERANCE)
    }

    /// The formulas that the measurements allow for its largest inputs.
    pub(crate) fn allowed(&self) -> Vec<Cost> {
        if let Some(explained) = self.declared() {
            return vec![explained.cost()];
        }
        let last = self.pieces.last().map(Piece::shape);
        let fits = last.map_or(&[][..], Shape::allowed);
        fits.iter().map(Fit::cost).cloned().collect()
    }

    fn ranges(&self) -> Result<Vec<Range>, Failure> {
        let mut ranges = Vec::new();
        let whole = match (self.declared(), &self.verdict) {
            (Some(explained), _) => Some(explained.cost()),
            (None, Verdict::Bounded(_, bound)) => Some(bound.mean()),
            _ => None,
        };
        if let Some((cost, last)) = whole.zip(self.pieces.last()) {
            ranges.push(Range::new(last.to(), cost).up_to(self.points.iter())?);
        } else {
            for piece in &self.pieces {
                let within = self.points.iter().filter(|point| piece.has(point.sizes()));
                if let Some(range) = Range::of(piece) {
                    ranges.push(range.up_to(within)?);
                }
            }
        }
        if let Some(last) = ranges.pop() {
            ranges.push(last.with_peaks(&self.peaks));
        }
        Ok(ranges)
    }
}

/// The inputs on which a function costs more than recorded.
pub(crate) fn dearer(
    entry: &Entry,
    case: Case,
    points: &[Point],
) -> Result<Vec<(Sizes, f64)>, Failure> {
    let mut dearer = Vec::new();
    for point in points {
        let Some(cost) = entry.most(case, point.sizes()) else {
            continue;
        };
        let by = point.cost() / cost.eval(point.sizes())?.max(1.0) - 1.0;
        if by > DRIFT {
            dearer.push((point.sizes().clone(), by));
        }
    }
    Ok(dearer)
}
