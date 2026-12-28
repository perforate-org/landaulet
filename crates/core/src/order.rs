//! How a cost grows, without its coefficients.

use std::collections::BTreeSet;
use std::fmt;

use crate::cost::Cost;
use crate::monomial::Monomial;
use crate::notation::Factors;

/// The terms of a cost that no other term of it outgrows: `O(m log n + m log m)`.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Order(BTreeSet<Monomial>);

impl Order {
    /// The sum of the terms, each once.
    #[must_use]
    pub fn to_cost(&self) -> Cost {
        self.0.iter().map(|term| (term.clone(), 1.0)).collect()
    }

    /// The terms.
    pub(crate) fn into_terms(self) -> impl Iterator<Item = Monomial> {
        self.0.into_iter()
    }

    /// Whether a cost of this order stays below some multiple of one of the order `bound`.
    ///
    /// It holds for sizes that are large enough, all of them together: `n + n * m` is within
    /// `n * m`, though not where `m` is 0.
    #[must_use]
    pub fn is_within(&self, bound: &Self) -> bool {
        self.0
            .iter()
            .all(|term| bound.0.iter().any(|above| above.dominates(term)))
    }
}

impl FromIterator<Monomial> for Order {
    /// The order of the sum of the terms. A sum of nothing costs a constant.
    fn from_iter<I: IntoIterator<Item = Monomial>>(terms: I) -> Self {
        let terms: BTreeSet<_> = terms.into_iter().chain([Monomial::one()]).collect();
        let outgrown = |term: &Monomial| {
            terms
                .iter()
                .any(|other| other != term && other.dominates(term))
        };
        Self(
            terms
                .iter()
                .filter(|term| !outgrown(term))
                .cloned()
                .collect(),
        )
    }
}

impl fmt::Display for Order {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        let shown = |term| Factors::in_an_order(term).to_string();
        let terms: Vec<_> = self.0.iter().rev().map(shown).collect();
        write!(out, "O({})", terms.join(" + "))
    }
}
