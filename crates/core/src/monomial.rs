//! One term of a cost without its coefficient: `n * log2(n)`, `m * n`, `1`.

mod hull;
mod mean;
mod simplex;

use std::collections::BTreeMap;
use std::fmt;

use hull::Dimension;
use mean::{Growing, reaches};

use crate::sizes::{MissingSize, Sizes};

/// Scale factor for exponential growth rates: `exp` stores `round(log2(base) * EXP_SCALE)`.
///
/// With `1_000_000`, `2^n` is exact (`1_000_000`), `sqrt(2^n)` is exact (`500_000`), and any
/// branching factor `b > 1` is represented to six decimal places of `log2(b)`.
pub(crate) const EXP_SCALE: u32 = 1_000_000;

/// How fast a term grows with one size: `2^(exp / EXP_SCALE * n) * n^(halves / 2) * log2(n)^logs`.
///
/// The order of the fields makes the derived order that of growth.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
struct Power {
    exp: u32,
    halves: u32,
    logs: u32,
}

impl Power {
    fn plus(self, other: Self) -> Self {
        Self {
            exp: self.exp.saturating_add(other.exp),
            halves: self.halves.saturating_add(other.halves),
            logs: self.logs.saturating_add(other.logs),
        }
    }

    fn eval(self, size: f64) -> f64 {
        let exp = if self.exp == 0 {
            1.0
        } else {
            let rate = f64::from(self.exp) / f64::from(EXP_SCALE);
            (rate * size).exp2()
        };
        let grown = size.powf(f64::from(self.halves) / 2.0);
        exp * grown * size.max(1.0).log2().powf(f64::from(self.logs))
    }
}

/// One size's contribution to a [`Monomial`].
#[derive(Clone, Copy, Debug)]
pub(crate) struct Factor<'a> {
    pub(crate) name: &'a str,
    pub(crate) exp: u32,
    pub(crate) halves: u32,
    pub(crate) logs: u32,
}

/// A product of exponentials, powers of sizes, and their logarithms.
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
        Self::power(
            name,
            Power {
                exp: 0,
                halves: 2,
                logs: 0,
            },
        )
    }

    /// The logarithm of the size, to base 2.
    #[must_use]
    pub fn log2(name: &str) -> Self {
        Self::power(
            name,
            Power {
                exp: 0,
                halves: 0,
                logs: 1,
            },
        )
    }

    /// An exponential in the size: `base^name`, for any finite `base >= 1`.
    ///
    /// Returns `None` if `base` is less than `1`, not finite, or too large to represent.
    #[must_use]
    pub fn exp(name: &str, base: f64) -> Option<Self> {
        if !base.is_finite() || base < 1.0 {
            return None;
        }
        let exp = round_u32(base.log2() * f64::from(EXP_SCALE))?;
        Some(Self::exp_rate(name, exp))
    }

    /// An exponential in the size from its scaled `log2(base)` rate.
    pub(crate) fn exp_rate(name: &str, exp: u32) -> Self {
        if exp == 0 {
            return Self::one();
        }
        Self::power(
            name,
            Power {
                exp,
                halves: 0,
                logs: 0,
            },
        )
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
            let whole = power.exp % 2 == 0 && power.halves % 2 == 0 && power.logs % 2 == 0;
            let half = Power {
                exp: power.exp / 2,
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

    /// Whether the term has an exponential factor in any size.
    #[must_use]
    pub fn is_exponential(&self) -> bool {
        self.0.values().any(|power| power.exp > 0)
    }

    fn power_of(&self, name: &str) -> Power {
        self.0.get(name).copied().unwrap_or_default()
    }

    /// Whether a convex combination of `terms` grows at least as fast as this in every size, though
    /// none may do alone: `n * m` is at most `n^2 + m^2`.
    ///
    /// Their sum does if a mean of two does, `one^share * other^(1 - share)`, as the larger of two is
    /// at least each of their means. For at most two sizes (or two terms), pairwise checks are
    /// already complete; for three or more sizes and terms, this falls back to linear programming
    /// over the convex hull.
    #[must_use]
    pub(crate) fn is_within_sum(&self, terms: &[&Self]) -> bool {
        // Only the sizes of this one matter, in which many terms may be the same.
        let in_own_sizes = |term: &&Self| self.0.keys().map(|name| term.power_of(name)).collect();
        let mut terms: Vec<Vec<Power>> = terms.iter().map(in_own_sizes).collect();
        terms.sort_unstable();
        terms.dedup();
        let mut pairs = terms
            .iter()
            .enumerate()
            .flat_map(|(at, one)| terms.iter().skip(at).map(move |other| (one, other)));
        if pairs.any(|(one, other)| self.is_within_both(one, other)) {
            return true;
        }
        if self.0.len() <= 2 || terms.len() <= 2 {
            return false;
        }
        let dimensions: Vec<_> = self
            .0
            .values()
            .enumerate()
            .map(|(at, &term)| Dimension {
                term,
                terms: terms.iter().filter_map(|it| it.get(at).copied()).collect(),
            })
            .collect();
        hull::reaches(&dimensions)
    }

    /// Whether a mean of two terms grows at least as fast, given their powers of its sizes.
    fn is_within_both(&self, one: &[Power], other: &[Power]) -> bool {
        let powers = self.0.values().zip(one.iter().zip(other));
        let sizes = powers.map(|(&term, (&one, &other))| Growing { term, one, other });
        reaches(&sizes.collect::<Vec<_>>())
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

    /// Each size with its exponential rate, half-powers, and logarithm count.
    pub(crate) fn factors(&self) -> impl Iterator<Item = Factor<'_>> {
        self.0.iter().map(|(name, power)| Factor {
            name: name.as_str(),
            exp: power.exp,
            halves: power.halves,
            logs: power.logs,
        })
    }
}

/// Formats an exponential base `2^(exp / EXP_SCALE)` cleanly (e.g. `2`, `1.5`, `1.618`).
pub(crate) fn format_base(exp: u32) -> String {
    let base = (f64::from(exp) / f64::from(EXP_SCALE)).exp2();
    let shown = format!("{base:.3}");
    shown.trim_end_matches('0').trim_end_matches('.').to_owned()
}

/// Rounds a non-negative finite `f64` to `u32` without lossy `as` casts.
pub(crate) fn round_u32(value: f64) -> Option<u32> {
    let rounded = value.round();
    if !rounded.is_finite() || rounded < 0.0 || rounded > f64::from(u32::MAX) {
        return None;
    }
    let mut remaining = rounded;
    let mut out = 0_u32;
    for shift in (0_u32..32).rev() {
        let bit = 1_u32 << shift;
        let step = f64::from(bit);
        if remaining >= step {
            remaining -= step;
            out |= bit;
        }
    }
    Some(out)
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
            if power.exp > 0 {
                let base = format_base(power.exp);
                write!(out, "{times}{base}^{name}")?;
                times = " * ";
            }
        }
        Ok(())
    }
}
