//! How a cost grows, without its coefficients.

use std::collections::BTreeSet;
use std::fmt;

use crate::monomial::Monomial;
use crate::notation::Factors;

/// The terms of a cost that no other term of it outgrows: `O(m log n + m log m)`.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Order(BTreeSet<Monomial>);

impl Order {
    /// The terms.
    pub fn terms(&self) -> impl Iterator<Item = &Monomial> {
        self.0.iter()
    }

    /// Whether a cost of this order stays below some multiple of one of the order `bound`.
    ///
    /// It holds for sizes that are large enough, all of them together: `n + n * m` is within
    /// `n * m`, though not where `m` is 0. With more than two sizes it may be within and not be told
    /// so, as `n * m * k` is within `n^3 + m^3 + k^3`.
    #[must_use]
    pub fn is_within(&self, bound: &Self) -> bool {
        let bound: Vec<_> = bound.0.iter().collect();
        self.0.iter().all(|term| covers(&bound, term))
    }
}

/// Whether the sum of two of `terms` grows at least as fast as `term`. For powers of two sizes no
/// more than two are ever needed: how fast terms grow makes a plane, and what a sum covers there has
/// straight edges, each from one term to another.
fn covers(terms: &[&Monomial], term: &Monomial) -> bool {
    let mut pairs = terms
        .iter()
        .flat_map(|one| terms.iter().map(move |other| (one, other)));
    pairs.any(|(one, other)| term.is_within_both(one, other))
}

impl FromIterator<Monomial> for Order {
    /// The order of the sum of the terms. A sum of nothing costs a constant.
    fn from_iter<I: IntoIterator<Item = Monomial>>(terms: I) -> Self {
        let terms: BTreeSet<_> = terms.into_iter().chain([Monomial::one()]).collect();
        let outgrown = |term: &Monomial| {
            let others: Vec<_> = terms.iter().filter(|other| *other != term).collect();
            covers(&others, term)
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
