//! One term of a cost without its coefficient: `n * log2(n)`, `m * n`, `1`.

mod hull;
mod mean;
mod simplex;

use std::collections::BTreeMap;
use std::fmt;

use hull::Dimension;
use mean::{Growing, reaches};

use crate::sizes::{MissingSize, Sizes};

/// How fast a term grows with one size: `n^(halves / 2) * log2(n)^logs`.
///
/// The order of the fields makes the derived order that of growth.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
struct Power {
    halves: u32,
    logs: u32,
}

impl Power {
    fn plus(self, other: Self) -> Self {
        Self {
            halves: self.halves.saturating_add(other.halves),
            logs: self.logs.saturating_add(other.logs),
        }
    }

    fn eval(self, size: f64) -> f64 {
        let grown = size.powf(f64::from(self.halves) / 2.0);
        grown * size.max(1.0).log2().powf(f64::from(self.logs))
    }
}

/// A product of powers of sizes and of their logarithms.
#[derive(Clone, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Monomial(BTreeMap<String, Power>);

impl Monomial {
    /// The term that does not grow.
    #[must_use]
    pub fn one() -> Self {
        Self::default()
    }

    /// The size itself.
    #[must_use]
    pub fn size(name: &str) -> Self {
        Self::power(name, Power { halves: 2, logs: 0 })
    }

    /// The logarithm of the size, to base 2.
    #[must_use]
    pub fn log2(name: &str) -> Self {
        Self::power(name, Power { halves: 0, logs: 1 })
    }

    fn power(name: &str, power: Power) -> Self {
        Self(BTreeMap::from([(name.to_owned(), power)]))
    }

    /// The product of the two terms.
    #[must_use]
    pub fn times(&self, other: &Self) -> Self {
        let mut product = self.0.clone();
        for (name, power) in &other.0 {
            let grown = product.entry(name.clone()).or_default();
            *grown = grown.plus(*power);
        }
        Self(product)
    }

    /// The square root of the term, if it has no odd power left to halve.
    #[must_use]
    pub fn sqrt(&self) -> Option<Self> {
        let halved = self.0.iter().map(|(name, power)| {
            let whole = power.halves % 2 == 0 && power.logs % 2 == 0;
            let half = Power {
                halves: power.halves / 2,
                logs: power.logs / 2,
            };
            whole.then(|| (name.clone(), half))
        });
        halved.collect::<Option<_>>().map(Self)
    }

    /// Whether the term is the same for every input.
    #[must_use]
    pub fn is_one(&self) -> bool {
        self.0.is_empty()
    }

    fn power_of(&self, name: &str) -> Power {
        self.0.get(name).copied().unwrap_or_default()
    }

    /// Whether the sum of two terms grows at least as fast as this, though neither may do alone:
    /// `n * m` is at most `n^2 + m^2`.
    ///
    /// It does if a mean of the two does, `one^share * other^(1 - share)`, as the larger of two is at
    /// least each of their means.
    #[must_use]
    pub(crate) fn is_within_both(&self, one: &Self, other: &Self) -> bool {
        let sizes = self.0.iter().map(|(name, &term)| Growing {
            term,
            one: one.power_of(name),
            other: other.power_of(name),
        });
        reaches(&sizes.collect::<Vec<_>>())
    }

    /// Whether a convex combination of `terms` grows at least as fast as this in every size.
    ///
    /// For at most two sizes (or two terms), pairwise checks are already complete; for three or
    /// more sizes and terms, this falls back to linear programming over the convex hull.
    #[must_use]
    pub(crate) fn is_within_sum(&self, terms: &[&Self]) -> bool {
        let mut pairs = terms
            .iter()
            .flat_map(|one| terms.iter().map(move |other| (one, other)));
        if pairs.any(|(one, other)| self.is_within_both(one, other)) {
            return true;
        }
        if self.0.len() <= 2 || terms.len() <= 2 {
            return false;
        }
        let dimensions: Vec<_> = self
            .0
            .iter()
            .map(|(name, &term)| Dimension {
                term,
                terms: terms.iter().map(|other| other.power_of(name)).collect(),
            })
            .collect();
        hull::reaches(&dimensions)
    }

    /// The term's value at the sizes given.
    ///
    /// # Errors
    ///
    /// When the term names a size that `sizes` lacks.
    pub fn eval(&self, sizes: &Sizes) -> Result<f64, MissingSize> {
        self.0.iter().try_fold(1.0, |product, (name, power)| {
            let size = sizes.of(name)?;
            Ok(product * power.eval(size))
        })
    }

    /// The sizes the term depends on.
    pub fn sizes(&self) -> impl Iterator<Item = &str> {
        self.0.keys().map(String::as_str)
    }

    /// Each size with how often the product holds its square root and its logarithm.
    pub(crate) fn factors(&self) -> impl Iterator<Item = (&str, u32, u32)> {
        self.0
            .iter()
            .map(|(name, power)| (name.as_str(), power.halves, power.logs))
    }
}

impl fmt::Display for Monomial {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.is_one() {
            return out.write_str("1");
        }
        let mut times = "";
        for (name, power) in &self.0 {
            let whole = power.halves / 2;
            let mut factor = |text: String, exponent: u32| {
                let shown = match exponent {
                    0 => return Ok(()),
                    1 => text,
                    _ => format!("{text}^{exponent}"),
                };
                write!(out, "{times}{shown}")?;
                times = " * ";
                Ok(())
            };
            factor(name.clone(), whole)?;
            factor(format!("sqrt({name})"), power.halves % 2)?;
            factor(format!("log2({name})"), power.logs)?;
        }
        Ok(())
    }
}
