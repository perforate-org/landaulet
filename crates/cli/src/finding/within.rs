//! What the functions called within a measured one say of how it could do with less.

use landaulet_core::{Monomial, Order};

use crate::finding::MetricFinding;
use crate::finding::signature::{Growth, Kind, Signature};
use crate::measured::observed::{Behaviour, Scan};

/// How many times as many there have to be to say that the measurements do not tell whether there
/// are ever more.
const NOTABLE: f64 = 2.0;
/// The same for a search, some of which is always in vain.
const NOTABLE_IN_VAIN: f64 = 10.0;

/// What was found of a function without anything written in it.
pub(crate) struct Within {
    pub(crate) function: String,
    /// The inputs that did not matter to its result, though they told states apart.
    pub(crate) without: Vec<String>,
    /// The data that many calls go through though it is much the same.
    pub(crate) scanned: Option<Scan>,
    pub(crate) signatures: Vec<Signature>,
}

impl Within {
    /// None if there is nothing worth a word. `counted` are the kinds that the function says itself
    /// what to count for.
    pub(crate) fn of(
        behaviour: Behaviour,
        metrics: &[MetricFinding],
        counted: &[Signature],
    ) -> Option<Self> {
        let mut signatures = Signature::all(metrics);
        signatures.retain(|signature| {
            is_notable(signature) && counted.iter().all(|it| it.kind != signature.kind)
        });
        (!signatures.is_empty()).then_some(Self {
            function: behaviour.name,
            without: behaviour.without,
            scanned: behaviour.scanned,
            signatures,
        })
    }
}

/// Nobody asked, so what is as it should be is not told.
fn is_notable(signature: &Signature) -> bool {
    match (signature.kind, &signature.growth) {
        (Kind::Overlap | Kind::Rescan, Growth::Faster(..)) => true,
        (Kind::Overlap | Kind::Rescan, Growth::Unclear) => {
            signature.all >= NOTABLE * signature.needed
        }
        // A recursion that visits all of its input is no search.
        (Kind::Headroom, Growth::Faster(all, _)) => is_exponential(all),
        (Kind::Headroom, Growth::Unclear) => signature.all >= NOTABLE_IN_VAIN * signature.needed,
        (_, Growth::Bounded | Growth::NoneNeeded) => false,
    }
}

fn is_exponential(order: &Order) -> bool {
    order.terms().any(Monomial::is_exponential)
}
