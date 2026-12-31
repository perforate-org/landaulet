//! Numbers that a function promises to stay below.

use serde::{Deserialize, Serialize};

use super::change::What;
use super::meant::{Limited, Stands};

/// A number promised, and how the measurements stand to it.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) struct Ceiling {
    what: Limited,
    most: f64,
    stands: Stands,
}

impl Ceiling {
    pub(crate) fn new(what: Limited, most: f64, stands: Stands) -> Self {
        Self { what, most, stands }
    }

    fn among(self, others: &[Self]) -> Option<Self> {
        others.iter().copied().find(|it| it.what == self.what)
    }

    /// What became of those that there were before.
    pub(super) fn changes(before: &[Self], after: &[Self]) -> Vec<What> {
        let raised = before.iter().filter_map(|was| {
            let to = was.among(after).map(|now| now.most);
            let is_raised = to.is_none_or(|to| to > was.most);
            is_raised.then_some(What::LimitRaised {
                what: was.what,
                from: was.most,
                to,
            })
        });
        let exceeded = after.iter().filter(|now| {
            let was = now.among(before).map(|was| was.stands);
            now.stands == Stands::Broken && was != Some(Stands::Broken)
        });
        let exceeded = exceeded.map(|now| What::LimitExceeded {
            what: now.what,
            most: now.most,
        });
        raised.chain(exceeded).collect()
    }
}
