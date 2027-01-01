//! How inputs that a search came to stand to what a function declares.

use landaulet_core::{Order, Point};

use crate::Failure;
use crate::finding::{Finding, Part, Verdict};
use crate::measured::tried::adversary::{Hard, Lead, Sought};
use crate::outcome::Outcome;

/// What a search for dearer inputs says of a function.
pub(crate) struct Adversary {
    /// How many inputs it was called on.
    pub(crate) tried: usize,
    /// The dearest of them that says the most, if any costs more than the usual ones.
    pub(crate) found: Option<Found>,
}

/// Inputs found.
pub(crate) struct Found {
    pub(crate) hard: Hard,
    pub(crate) stands: Stands,
}

/// How they stand to the order declared for the dearest input.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Stands {
    /// They grow faster than the first, as the others. None if there are several sizes: these grew
    /// side by side, so which of them it is that costs more is not known.
    Faster(Order, Vec<Order>),
    /// They do not.
    Within(Order),
    Unclear(Order),
    /// Nothing is declared for it, and they grow like one of these.
    Undeclared(Vec<Order>),
}

impl Adversary {
    /// `judge` says how measurements stand to what is declared of the worst.
    pub(crate) fn of(
        sought: Sought,
        judge: impl Fn(Vec<Point>) -> Result<Vec<Finding>, Failure>,
    ) -> Result<Self, Failure> {
        let mut found = Vec::new();
        for hard in sought.hard {
            let findings = judge(hard.points.clone())?;
            let stands = findings.iter().find_map(Stands::of);
            let stands = stands.map(|stands| stands.given(hard.lead));
            found.extend(stands.map(|stands| Found { hard, stands }));
        }
        Ok(Self {
            tried: sought.tried,
            // The first of equals: those like the driver's own come first.
            found: found.into_iter().rev().max_by_key(Found::weight),
        })
    }

    /// Whether the declaration is wrong. Inputs unlike all that the driver makes do not show that:
    /// the function may not be meant for them.
    pub(crate) fn outcome(&self) -> Outcome {
        match &self.found {
            Some(found) if found.is_faster() && found.hard.unlike.is_empty() => Outcome::Broken,
            Some(_) | None => Outcome::Holds,
        }
    }
}

impl Found {
    pub(crate) fn is_faster(&self) -> bool {
        matches!(self.stands, Stands::Faster(..))
    }

    fn weight(&self) -> u8 {
        match self.stands {
            Stands::Faster(..) => 2,
            Stands::Unclear(_) => 1,
            Stands::Within(_) | Stands::Undeclared(_) => 0,
        }
    }
}

impl Stands {
    /// What grows faster than declared leaves the usual inputs behind. Where it does not, the
    /// measurements contradict each other.
    fn given(self, lead: Lead) -> Self {
        match (self, lead) {
            (Self::Faster(order, _), Lead::Stays) => Self::Unclear(order),
            (stands, Lead::Grows | Lead::Stays) => stands,
        }
    }

    /// None if there is nothing to tell.
    fn of(finding: &Finding) -> Option<Self> {
        let is_faster = |part: &&Part| matches!(part.verdict, Verdict::Exceeds(_));
        let part = finding.parts.iter().find(is_faster);
        let part = part.or_else(|| finding.large().last())?;
        let is_single = |point: &Point| point.sizes().iter().nth(1).is_none();
        let orders = || {
            if part.points.iter().all(is_single) {
                part.orders()
            } else {
                Vec::new()
            }
        };
        Some(match &part.verdict {
            Verdict::Exceeds(order) => Self::Faster(order.clone(), orders()),
            Verdict::Holds(order) | Verdict::Bounded(order, _) => Self::Within(order.clone()),
            Verdict::Unclear(order) => Self::Unclear(order.clone()),
            Verdict::Undeclared => Self::Undeclared(orders()),
            Verdict::Untold(_) => return None,
        })
    }
}
