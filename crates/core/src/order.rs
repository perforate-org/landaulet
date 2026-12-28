//! How a cost grows, without its coefficients.

use std::collections::BTreeSet;
use std::fmt;

use crate::monomial::Monomial;

/// The terms of a cost that no other term of it outgrows: `O(m * log2(n) + m * log2(m))`.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Order(BTreeSet<Monomial>);

impl Order {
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
        let terms: Vec<_> = self.0.iter().rev().map(ToString::to_string).collect();
        write!(out, "O({})", terms.join(" + "))
    }
}
