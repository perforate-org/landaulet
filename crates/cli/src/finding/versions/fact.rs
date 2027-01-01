//! What is known of one cost of a function.

use std::collections::BTreeSet;

use landaulet_core::Order;
use serde::{Deserialize, Serialize};

use super::change::{Change, Unsettled, What};
use super::growth::{Growth, Measured, Promise, Step};
use super::meant::{Of, Stands};

/// What is promised of a cost, how it is measured to grow, and whether that fits.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) struct Fact {
    of: Of,
    #[serde(default, skip_serializing_if = "Promise::is_empty")]
    promised: Promise,
    #[serde(default, skip_serializing_if = "Growth::is_empty")]
    measured: Growth,
    stands: Stands,
}

impl Fact {
    pub(crate) fn new(of: Of, promised: Promise, measured: Growth, stands: Stands) -> Self {
        Self {
            of,
            promised,
            measured,
            stands,
        }
    }

    /// Whether it is about the same cost. Either mean may stand for the other.
    pub(super) fn is_like(&self, other: &Self) -> bool {
        self.of == other.of || self.is_mean() && other.is_mean()
    }

    pub(super) fn is_mean(&self) -> bool {
        matches!(self.of, Of::Average | Of::Expected)
    }

    pub(super) fn is_worst(&self) -> bool {
        self.of == Of::Worst
    }

    /// How it is measured to grow.
    pub(super) fn measured(&self) -> Vec<Order> {
        self.measured.orders()
    }

    /// What there is to say of it if it was not there before.
    pub(super) fn alone(&self) -> Option<Change> {
        let what = match self.stands {
            Stands::Broken => self.exceeds(),
            Stands::Unsettled => self.unsettled(),
            Stands::Holds | Stands::Unchecked => return None,
        };
        Some(self.changed(what))
    }

    /// What there is to say of it if it is not there any more.
    pub(super) fn gone(&self) -> Option<Change> {
        let nothing = Promise::default();
        let weakened = || self.changed(self.weakened(&nothing, Measured::Untold));
        (!self.promised.is_empty()).then(weakened)
    }

    fn changed(&self, what: What) -> Change {
        Change::new(vec![self.of.clone()], what)
    }

    /// What became of it since it was `was`. `sizes` are those that both can name.
    pub(super) fn since(&self, was: &Self, sizes: &BTreeSet<&str>) -> Vec<Change> {
        let promise = self.promise_since(was, sizes);
        let is_weaker = matches!(promise, Some(What::Weakened { .. }));
        let mut found = Vec::from_iter(promise);
        if was.of == Of::Expected && self.of == Of::Average {
            found.push(What::OnlyUsual);
        }
        let measured = match (was.stands, self.stands) {
            (Stands::Broken, Stands::Broken) => Some(What::StillExceeds),
            // What it declares cannot be told, which is said already.
            (_, Stands::Broken) if is_weaker && self.promised.is_empty() => None,
            (_, Stands::Broken) => Some(self.exceeds()),
            _ if is_weaker => None,
            (Stands::Holds, Stands::Unsettled) => Some(self.unsettled()),
            _ if !was.measured.is_empty() && self.measured.is_empty() => {
                Some(What::Unsettled(Unsettled::Unmeasured))
            }
            _ => self.grew_since(was, sizes),
        };
        found.extend(measured);
        found.into_iter().map(|what| was.changed(what)).collect()
    }

    fn promise_since(&self, was: &Self, sizes: &BTreeSet<&str>) -> Option<What> {
        if was.promised.is_empty() {
            return None;
        }
        let weakened = || {
            let measured = was.promised.set_against(&self.measured, sizes);
            was.weakened(&self.promised, measured)
        };
        if self.promised.is_empty() {
            return Some(weakened());
        }
        let (from, to) = (was.promised.orders(), self.promised.orders());
        match was.promised.step_to(&self.promised, sizes) {
            Step::Same => None,
            Step::Less => Some(What::Strengthened { from, to }),
            Step::More => Some(weakened()),
            Step::Incomparable => Some(What::Unsettled(Unsettled::Incomparable { from, to })),
        }
    }

    /// Whether it surely grows faster than it did.
    fn grew_since(&self, was: &Self, sizes: &BTreeSet<&str>) -> Option<What> {
        let (from, to) = (was.measured.sure()?, self.measured.sure()?);
        let grew = from.step_to(&to, sizes) == Step::More;
        grew.then(|| What::Grew {
            from: from.orders(),
            to: to.orders(),
        })
    }

    fn weakened(&self, now: &Promise, measured: Measured) -> What {
        What::Weakened {
            promised: self.promised.orders(),
            now: now.orders(),
            measured,
        }
    }

    fn exceeds(&self) -> What {
        What::Exceeds {
            declared: self.promised.orders(),
            measured: self.measured.orders(),
        }
    }

    fn unsettled(&self) -> What {
        What::Unsettled(Unsettled::Measurements(self.promised.orders()))
    }
}
