//! How what a function costs stands to what it declares.

pub(crate) mod adversary;
pub(crate) mod limits;
pub(crate) mod proof;
pub(crate) mod recurring;
mod secret;
pub(crate) mod signature;
pub(crate) mod versions;
pub(crate) mod within;

use landaulet_core::{
    Bound, Case, Class, Cost, Explained, Fit, Formula, Metric, Order, Piece, Point, Shape, Sizes,
    TOLERANCE,
};

use crate::measured::row::Dearest;
use crate::outcome::Outcome;
use crate::record::{Costs, Entry, Range};
use versions::{Growth, Stands};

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

/// What was found of a function for one named resource metric.
pub(crate) struct MetricFinding {
    pub(crate) metric: Metric,
    pub(crate) parts: Vec<Part>,
}

impl MetricFinding {
    pub(crate) fn outcome(&self) -> Outcome {
        if has_broken_part(&self.parts) {
            Outcome::Broken
        } else {
            Outcome::Holds
        }
    }
}

/// What was found over a part of the inputs, for which one formula is declared.
pub(crate) struct Part {
    /// The remainders that its inputs have in common.
    pub(crate) classes: Vec<Class>,
    pub(crate) points: Vec<Point>,
    /// The measurements at single sizes that cost more than right before and after.
    pub(crate) peaks: Vec<Point>,
    pub(crate) pieces: Vec<Piece>,
    pub(crate) verdict: Verdict,
    pub(crate) formula: Option<Formula>,
    /// The formula declared, filled in with what the functions called cost, where that is known.
    pub(crate) explained: Option<Explained>,
}

/// All that was measured.
fn points(parts: &[Part]) -> impl Iterator<Item = &Point> {
    let parts = parts.iter();
    parts.flat_map(|part| part.points.iter().chain(&part.peaks))
}

/// The parts that speak for large inputs: the last for each remainder.
fn large(parts: &[Part]) -> impl Iterator<Item = &Part> {
    parts.iter().enumerate().filter_map(|(at, part)| {
        let mut later = parts.iter().skip(at.saturating_add(1));
        later
            .all(|later| later.classes != part.classes)
            .then_some(part)
    })
}

/// How large inputs are measured to grow, and how all stand to what is declared.
pub(crate) fn growth(parts: &[Part]) -> (Growth, Stands) {
    let each = large(parts).map(|part| (part.classes.clone(), part.orders()));
    let stands = parts.iter().map(Part::stands).max();
    (each.collect(), stands.unwrap_or_default())
}

fn has_broken_part(parts: &[Part]) -> bool {
    parts.iter().any(|part| part.stands() == Stands::Broken)
}

impl Finding {
    pub(crate) fn points(&self) -> impl Iterator<Item = &Point> {
        points(&self.parts)
    }

    /// The parts that speak for large inputs.
    pub(crate) fn large(&self) -> impl Iterator<Item = &Part> {
        large(&self.parts)
    }

    /// What to keep of the cost.
    pub(crate) fn costs(&self) -> Costs {
        let ranges = self.parts.iter().flat_map(Part::ranges);
        Costs::new(ranges.collect(), self.points())
    }

    pub(crate) fn outcome(&self) -> Outcome {
        if has_broken_part(&self.parts) || !self.dearer.is_empty() {
            Outcome::Broken
        } else {
            Outcome::Holds
        }
    }
}

impl Part {
    fn stands(&self) -> Stands {
        match self.verdict {
            Verdict::Holds(_) | Verdict::Bounded(..) => Stands::Holds,
            Verdict::Unclear(_) => Stands::Unsettled,
            Verdict::Exceeds(_) | Verdict::Untold(_) => Stands::Broken,
            Verdict::Undeclared => Stands::Unchecked,
        }
    }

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

    /// How it may grow, by the measurements, or if they do not tell, as declared.
    pub(crate) fn orders(&self) -> Vec<Order> {
        let allowed: Vec<_> = self.allowed().iter().map(Cost::order).collect();
        match &self.verdict {
            Verdict::Holds(order) | Verdict::Unclear(order) | Verdict::Bounded(order, _)
                if allowed.is_empty() =>
            {
                vec![order.clone()]
            }
            Verdict::Holds(_)
            | Verdict::Unclear(_)
            | Verdict::Bounded(..)
            | Verdict::Exceeds(_)
            | Verdict::Untold(_)
            | Verdict::Undeclared => allowed,
        }
    }

    fn ranges(&self) -> Vec<Range> {
        let whole = match (self.declared(), &self.verdict) {
            (Some(explained), _) => Some(explained.cost()),
            (None, Verdict::Bounded(_, bound)) => Some(bound.mean()),
            _ => None,
        };
        let of = |piece| Range::of(&self.classes, piece);
        let each = || self.pieces.iter().filter_map(of).collect();
        let whole = whole.zip(self.pieces.last());
        whole.map_or_else(each, |(cost, last)| {
            vec![Range::new(&self.classes, last.to(), cost)]
        })
    }
}

/// The inputs on which a function costs more than recorded for the same.
pub(crate) fn dearer(entry: &Entry, case: Case, points: &[Point]) -> Vec<(Sizes, f64)> {
    let by = |point: &Point| {
        let before = entry.measured(case, point.sizes())?;
        Some((point.sizes().clone(), point.cost() / before.max(1.0) - 1.0))
    };
    let mut dearer: Vec<_> = points.iter().filter_map(by).collect();
    dearer.retain(|(_, by)| *by > DRIFT);
    dearer
}
