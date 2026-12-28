//! What one in many calls costs more, and whether that happens as seldom as declared.

use crate::finding::{Part, Verdict};
use crate::measured::row::again::{Again, Pace};
use crate::outcome::Outcome;

/// By how much the pace may be off, as a share of it, to be worth telling where none is declared.
/// It is off more where the dear calls differ much: such a call is dear by what it is given.
const OFF: f64 = 0.2;

/// The least calls from one dear one to the next to be worth telling where none are declared.
const SELDOM: f64 = 4.0;

/// How many dear calls to have seen to tell how often there is one.
const ENOUGH: usize = 3;

/// How much sooner than declared a dear call may come, as a share of the calls between them.
const EVEN: f64 = 0.05;

/// The dear calls among many in a row.
pub(crate) struct Recurring {
    pub(crate) often: Often,
    /// In how many calls it may happen once, if that is declared.
    pub(crate) declared: Option<f64>,
    /// What a dear call costs more than the others.
    pub(crate) extra: Part,
}

/// How often a dear call comes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Often {
    /// The function was not called in a row.
    Unmeasured,
    /// So many among the last so many calls are not enough to tell.
    TooFew {
        dear: usize,
        among: u32,
    },
    Once(Pace),
}

/// How the pace stands to the one declared.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Holds {
    Surely,
    Unclear,
    Not,
}

impl Often {
    fn of(again: &Again) -> Self {
        match again.pace {
            Some(pace) if again.dear.len() >= ENOUGH => Self::Once(pace),
            _ => Self::TooFew {
                dear: again.dear.len(),
                among: again.among,
            },
        }
    }
}

impl Pace {
    /// Whether at least so many calls pass from one dear one to the next.
    pub(crate) fn is_at_least(self, declared: f64) -> Holds {
        // Twice the error of a mean leaves it out in one case of twenty. The rest is for a period
        // that does not divide the calls looked at.
        let off = (2.0 * self.error).max(EVEN * self.calls);
        if self.calls + off < declared {
            Holds::Not
        } else if self.calls + EVEN * self.calls >= declared {
            Holds::Surely
        } else {
            Holds::Unclear
        }
    }

    fn is_worth_telling(self) -> bool {
        self.calls >= SELDOM && self.error <= OFF * self.calls
    }
}

impl Recurring {
    /// None if nothing is declared and nothing comes back evenly.
    pub(crate) fn new(declared: Option<f64>, again: Option<&Again>, extra: Part) -> Option<Self> {
        let often = again.map_or(Often::Unmeasured, Often::of);
        let is_clear = matches!(often, Often::Once(pace) if pace.is_worth_telling());
        (declared.is_some() || is_clear).then_some(Self {
            often,
            declared,
            extra,
        })
    }

    /// What a dear call costs more, on the largest input measured.
    pub(crate) fn most(&self) -> Option<f64> {
        let points = self.extra.points.iter().chain(&self.extra.peaks);
        let most = points.max_by(|a, b| {
            let size = |point: &landaulet_core::Point| {
                point.sizes().iter().map(|(_, size)| size).sum::<f64>()
            };
            size(a).total_cmp(&size(b))
        });
        most.map(landaulet_core::Point::cost)
    }

    pub(crate) fn outcome(&self) -> Outcome {
        let more_often = match (self.often, self.declared) {
            (Often::Once(pace), Some(declared)) => pace.is_at_least(declared) == Holds::Not,
            _ => false,
        };
        if more_often || matches!(self.extra.verdict, Verdict::Exceeds(_) | Verdict::Untold(_)) {
            Outcome::Broken
        } else {
            Outcome::Holds
        }
    }
}
