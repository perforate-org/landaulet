//! The numbers that a function promises to stay below.

use landaulet_core::{Case, Cost, Declaration, Point, Sizes};

use crate::finding::versions::{self, Ceiling};
use crate::finding::{Finding, Part};
use crate::outcome::Outcome;
pub(crate) use versions::Limited as What;

/// How the measurements stand to a limit.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Stands {
    Holds,
    /// It is this much instead, on the input given if it is about one.
    Broken(f64, Option<Sizes>),
    /// The measurements point to no formula, or to several that say different things.
    Untold,
}

/// A limit declared and how the measurements stand to it.
pub(crate) struct Limit {
    pub(crate) what: What,
    pub(crate) most: f64,
    pub(crate) stands: Stands,
}

impl Limit {
    /// Every limit that a function declares.
    pub(crate) fn all(declaration: &Declaration, findings: &[Finding]) -> Vec<Self> {
        let declared = declaration.limits();
        let large = average(findings);
        let limit = |what, most: Option<f64>, stands: &dyn Fn(f64) -> Stands| {
            let most = most?;
            Some(Self {
                what,
                most,
                stands: stands(most),
            })
        };
        let limits = [
            limit(What::Max, declared.max(), &|most| max(findings, most)),
            limit(What::Half, declared.half(), &|most| {
                of_formulas(&large, Cost::half, most)
            }),
            limit(What::Fixed, declared.fixed(), &|most| {
                of_formulas(&large, |cost| Some(cost.fixed()), most)
            }),
        ];
        limits.into_iter().flatten().collect()
    }

    /// The same for a later version to be set against.
    pub(crate) fn ceiling(&self) -> Ceiling {
        let stands = match self.stands {
            Stands::Holds => versions::Stands::Holds,
            Stands::Broken(..) => versions::Stands::Broken,
            Stands::Untold => versions::Stands::Unsettled,
        };
        Ceiling::new(self.what, self.most, stands)
    }

    pub(crate) fn outcome(&self) -> Outcome {
        match self.stands {
            Stands::Broken(..) => Outcome::Broken,
            Stands::Holds | Stands::Untold => Outcome::Holds,
        }
    }
}

/// The formulas that the measurements allow for the average cost of large inputs, of each part that
/// has some.
fn average(findings: &[Finding]) -> Vec<Vec<Cost>> {
    let average = findings
        .iter()
        .find(|finding| finding.case == Case::Average);
    let large = average.into_iter().flat_map(Finding::large);
    large.map(Part::allowed).collect()
}

fn max(findings: &[Finding], most: f64) -> Stands {
    let points = findings.iter().flat_map(|finding| {
        // What each of only a few calls in a row costs is mostly what the first one does.
        let points: Vec<_> = finding.points().collect();
        let from = match finding.case {
            Case::Average => 0,
            Case::Worst => points.len(),
            Case::Amortized => points.len().saturating_sub(1),
        };
        points.into_iter().skip(from)
    });
    match points.max_by(|a: &&Point, b| a.cost().total_cmp(&b.cost())) {
        None => Stands::Untold,
        Some(point) if point.cost() > most => {
            Stands::Broken(point.cost(), Some(point.sizes().clone()))
        }
        Some(_) => Stands::Holds,
    }
}

/// The limit holds if it does for every part.
fn of_formulas(parts: &[Vec<Cost>], of: impl Fn(&Cost) -> Option<f64>, most: f64) -> Stands {
    let stands = parts.iter().map(|costs| of_part(costs, &of, most));
    let worse = |one: Stands, other: Stands| match (&one, &other) {
        (Stands::Broken(is, _), Stands::Broken(also, _)) if is < also => other,
        (Stands::Broken(..), _) | (Stands::Untold, Stands::Holds | Stands::Untold) => one,
        (Stands::Untold | Stands::Holds, _) => other,
    };
    stands.reduce(worse).unwrap_or(Stands::Untold)
}

fn of_part(costs: &[Cost], of: impl Fn(&Cost) -> Option<f64>, most: f64) -> Stands {
    let Some(numbers) = costs.iter().map(of).collect::<Option<Vec<_>>>() else {
        return Stands::Untold;
    };
    let least = numbers.iter().copied().fold(f64::INFINITY, f64::min);
    let above = numbers.iter().filter(|number| **number > most).count();
    match (above, numbers.len()) {
        (_, 0) => Stands::Untold,
        (0, _) => Stands::Holds,
        (above, all) if above == all => Stands::Broken(least, None),
        _ => Stands::Untold,
    }
}
