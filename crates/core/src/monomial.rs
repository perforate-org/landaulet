//! One term of a cost without its coefficient: `n * log2(n)`, `m * n`, `1`.

use std::collections::BTreeMap;
use std::fmt;

/// The sizes of one input, by name.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Sizes(BTreeMap<String, f64>);

impl Sizes {
    /// The size called `name`, if the input has one.
    #[must_use]
    pub fn get(&self, name: &str) -> Option<f64> {
        self.0.get(name).copied()
    }

    /// Every size and its name, by name.
    pub fn iter(&self) -> impl Iterator<Item = (&str, f64)> {
        self.0.iter().map(|(name, &size)| (name.as_str(), size))
    }
}

impl<N: Into<String>> FromIterator<(N, f64)> for Sizes {
    fn from_iter<I: IntoIterator<Item = (N, f64)>>(sizes: I) -> Self {
        Self(
            sizes
                .into_iter()
                .map(|(name, size)| (name.into(), size))
                .collect(),
        )
    }
}

impl fmt::Display for Sizes {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (at, (name, size)) in self.iter().enumerate() {
            let comma = if at == 0 { "" } else { ", " };
            write!(out, "{comma}{name} = {size}")?;
        }
        Ok(())
    }
}

/// A formula names a size that the input does not have.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
#[error("the input has no size `{0}`")]
pub struct MissingSize(String);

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

    /// Whether this grows at least as fast as `other` in every size.
    #[must_use]
    pub fn dominates(&self, other: &Self) -> bool {
        let of = |name| self.0.get(name).copied().unwrap_or_default();
        other.0.iter().all(|(name, &power)| of(name) >= power)
    }

    /// The term's value at the sizes given.
    ///
    /// # Errors
    ///
    /// When the term names a size that `sizes` lacks.
    pub fn eval(&self, sizes: &Sizes) -> Result<f64, MissingSize> {
        self.0.iter().try_fold(1.0, |product, (name, power)| {
            let size = sizes.get(name).ok_or_else(|| MissingSize(name.clone()))?;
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
