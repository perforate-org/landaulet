//! A cost: terms and their coefficients.

use std::collections::BTreeMap;
use std::fmt;

use crate::monomial::{EXP_SCALE, Monomial, round_u32};
use crate::notation::three_digits;
use crate::order::Order;
use crate::sizes::{MissingSize, Sizes};

/// A sum of terms, each with a coefficient: `9 * n * log2(n) + 14`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Cost(BTreeMap<Monomial, f64>);

/// A cost of one size cannot be written in terms of another.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum SubstituteError {
    /// The logarithm of a sum, or of a logarithm.
    #[error("log2({0}) is not a sum of products of sizes and their logarithms")]
    Log(String),
    /// The square root of a sum, or of an odd power.
    #[error("sqrt({0}) is not a sum of products of sizes and their logarithms")]
    Sqrt(String),
    /// An exponential whose base is below 1 or whose exponent is not a non-negative linear
    /// combination of sizes.
    #[error("{0} is not a sum of products of exponentials, sizes and their logarithms")]
    Exp(String),
}

impl Cost {
    /// The same cost for every input.
    #[must_use]
    pub fn constant(cost: f64) -> Self {
        Self::term(cost, Monomial::one())
    }

    /// One term.
    #[must_use]
    pub fn term(coefficient: f64, monomial: Monomial) -> Self {
        [(monomial, coefficient)].into_iter().collect()
    }

    /// The size called `name`.
    #[must_use]
    pub fn size(name: &str) -> Self {
        Self::term(1.0, Monomial::size(name))
    }

    /// Both costs together.
    #[must_use]
    pub fn plus(&self, other: &Self) -> Self {
        self.terms()
            .chain(other.terms())
            .map(|(term, by)| (term.clone(), by))
            .collect()
    }

    /// Every term of one with every term of the other.
    #[must_use]
    pub fn times(&self, other: &Self) -> Self {
        let pairs = self
            .terms()
            .flat_map(|left| other.terms().map(move |right| (left, right)));
        pairs
            .map(|((left, a), (right, b))| (left.times(right), a * b))
            .collect()
    }

    /// The cost multiplied with itself, `exponent` factors in all.
    #[must_use]
    pub fn powi(&self, exponent: u32) -> Self {
        (0..exponent).fold(Self::constant(1.0), |power, _| power.times(self))
    }

    /// A constant base raised to a linear cost: `base^(c + k * n + ...)`.
    ///
    /// # Errors
    ///
    /// When `base < 1`, is not finite, or `exponent` is not a non-negative linear combination of
    /// sizes plus a constant.
    pub fn exp(base: f64, exponent: &Self) -> Result<Self, SubstituteError> {
        let unsupported = || SubstituteError::Exp(format!("{base}^({exponent})"));
        if !base.is_finite() || base < 1.0 {
            return Err(unsupported());
        }
        let rate = base.log2() * f64::from(EXP_SCALE);
        exponent.exp_with_rate(rate, unsupported)
    }

    fn exp_with_rate(
        &self,
        rate: f64,
        unsupported: impl Fn() -> SubstituteError,
    ) -> Result<Self, SubstituteError> {
        let mut coefficient = 1.0;
        let mut product = Monomial::one();
        for (term, by) in self.terms() {
            if term.is_one() {
                let scale = (rate / f64::from(EXP_SCALE) * by).exp2();
                if !scale.is_finite() {
                    return Err(unsupported());
                }
                coefficient *= scale;
                continue;
            }
            let Some(name) = linear_size(term) else {
                return Err(unsupported());
            };
            if by < 0.0 {
                return Err(unsupported());
            }
            let scaled = round_u32(rate * by).ok_or_else(&unsupported)?;
            product = product.times(&Monomial::exp_rate(name, scaled));
        }
        Ok(Self::term(coefficient, product))
    }

    /// The square root.
    ///
    /// # Errors
    ///
    /// When it is no sum of products of sizes and their logarithms.
    pub fn sqrt(&self) -> Result<Self, SubstituteError> {
        let unsupported = || SubstituteError::Sqrt(self.to_string());
        let (term, by) = self.single().ok_or_else(unsupported)?;
        let term = term.sqrt().filter(|_| by >= 0.0).ok_or_else(unsupported)?;
        Ok(Self::term(by.sqrt(), term))
    }

    /// The logarithm to base 2.
    ///
    /// # Errors
    ///
    /// When it is no sum of products of sizes and their logarithms.
    pub fn log2(&self) -> Result<Self, SubstituteError> {
        let unsupported = || SubstituteError::Log(self.to_string());
        let (term, by) = self
            .single()
            .filter(|&(_, by)| by > 0.0)
            .ok_or_else(unsupported)?;
        term.factors()
            .try_fold(Self::constant(by.log2()), |sum, factor| {
                if factor.logs != 0 {
                    return Err(unsupported());
                }
                let mut next = sum;
                if factor.exp > 0 {
                    let rate = f64::from(factor.exp) / f64::from(EXP_SCALE);
                    next = next.plus(&Self::term(rate, Monomial::size(factor.name)));
                }
                if factor.halves > 0 {
                    let half =
                        Self::term(f64::from(factor.halves) / 2.0, Monomial::log2(factor.name));
                    next = next.plus(&half);
                }
                Ok(next)
            })
    }

    fn single(&self) -> Option<(&Monomial, f64)> {
        let mut terms = self.terms();
        terms.next().filter(|_| terms.next().is_none())
    }

    /// The cost with each size that `with` names replaced by the cost beside it.
    ///
    /// # Errors
    ///
    /// When a logarithm, square root, or exponential of a replacement cannot be written as a
    /// [`Cost`].
    pub fn substitute(&self, with: &BTreeMap<String, Self>) -> Result<Self, SubstituteError> {
        let mut sum = Self::default();
        for (term, by) in self.terms() {
            let mut product = Self::constant(by);
            for factor in term.factors() {
                let size = with
                    .get(factor.name)
                    .cloned()
                    .unwrap_or_else(|| Self::size(factor.name));
                product = product.times(&size.substitute_factor(factor)?);
            }
            sum = sum.plus(&product);
        }
        Ok(sum)
    }

    fn substitute_factor(
        &self,
        factor: crate::monomial::Factor<'_>,
    ) -> Result<Self, SubstituteError> {
        let mut product = self.powi(factor.halves / 2);
        if factor.exp > 0 {
            let exp_part = self.exp_with_rate(f64::from(factor.exp), || {
                SubstituteError::Exp(format!("2^({self})"))
            })?;
            product = product.times(&exp_part);
        }
        if factor.halves % 2 == 1 {
            product = product.times(&self.sqrt()?);
        }
        if factor.logs > 0 {
            product = product.times(&self.log2()?.powi(factor.logs));
        }
        Ok(product)
    }

    /// The cost at the sizes given.
    ///
    /// # Errors
    ///
    /// When the cost names a size that `sizes` lacks.
    pub fn eval(&self, sizes: &Sizes) -> Result<f64, MissingSize> {
        self.terms()
            .try_fold(0.0, |sum, (term, by)| Ok(sum + by * term.eval(sizes)?))
    }

    /// The part that does not grow with the input.
    #[must_use]
    pub fn fixed(&self) -> f64 {
        self.coefficient(&Monomial::one())
    }

    /// The size at which the growing part costs as much as the fixed one, called n½: how much
    /// input it takes to make up for what a call costs whatever its input. 0 without a fixed part.
    /// None unless the cost grows with just one size.
    ///
    /// The name is from R. W. Hockney, who used it where the growth is linear.
    #[must_use]
    pub fn half(&self) -> Option<f64> {
        let fixed = self.fixed();
        let mut names = self.terms().flat_map(|(term, _)| term.sizes());
        let name = names.next()?;
        if names.any(|other| other != name) {
            return None;
        }
        if fixed <= 0.0 {
            return Some(0.0);
        }
        let grown = |size: f64| {
            let whole = self.eval(&[(name, size)].into_iter().collect());
            whole.is_ok_and(|whole| whole >= 2.0 * fixed)
        };
        let doubled = std::iter::successors(Some(1.0), |size| Some(size * 2.0));
        let mut high = doubled.take(64).find(|size| grown(*size))?;
        let mut low = 0.0;
        for _ in 0..64 {
            let middle = f64::midpoint(low, high);
            if grown(middle) {
                high = middle;
            } else {
                low = middle;
            }
        }
        Some(high)
    }

    /// The terms and their coefficients.
    pub fn terms(&self) -> impl Iterator<Item = (&Monomial, f64)> + Clone {
        self.0.iter().map(|(term, &by)| (term, by))
    }

    /// The terms themselves, with their coefficients.
    pub(crate) fn into_terms(self) -> impl Iterator<Item = (Monomial, f64)> {
        self.0.into_iter()
    }

    /// The coefficient of a term, 0 if the cost does not have it.
    #[must_use]
    pub fn coefficient(&self, term: &Monomial) -> f64 {
        self.0.get(term).copied().unwrap_or_default()
    }

    /// How the cost grows.
    #[must_use]
    pub fn order(&self) -> Order {
        self.terms()
            .filter(|&(_, by)| by > 0.0)
            .map(|(term, _)| term.clone())
            .collect()
    }
}

impl From<&Order> for Cost {
    /// The sum of the terms, each once.
    fn from(order: &Order) -> Self {
        order.terms().map(|term| (term.clone(), 1.0)).collect()
    }
}

impl FromIterator<(Monomial, f64)> for Cost {
    fn from_iter<I: IntoIterator<Item = (Monomial, f64)>>(terms: I) -> Self {
        let mut sum = BTreeMap::new();
        for (term, by) in terms {
            *sum.entry(term).or_insert(0.0) += by;
        }
        sum.retain(|_, by| *by != 0.0);
        Self(sum)
    }
}

impl fmt::Display for Cost {
    /// The fastest growing term first, each coefficient to three digits or to the whole number.
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.0.is_empty() {
            return out.write_str("0");
        }
        for (at, (term, by)) in self.0.iter().rev().enumerate() {
            let sign = match (at, *by < 0.0) {
                (0, false) => "",
                (0, true) => "-",
                (_, false) => " + ",
                (_, true) => " - ",
            };
            out.write_str(sign)?;
            let by = three_digits(by.abs());
            if term.is_one() {
                out.write_str(&by)?;
            } else if by == "1" {
                write!(out, "{term}")?;
            } else {
                write!(out, "{by} * {term}")?;
            }
        }
        Ok(())
    }
}

/// The single size name if `term` is purely `name^1`, otherwise `None`.
fn linear_size(term: &Monomial) -> Option<&str> {
    let mut factors = term.factors();
    let factor = factors.next()?;
    if factors.next().is_some() {
        return None;
    }
    (factor.exp == 0 && factor.halves == 2 && factor.logs == 0).then_some(factor.name)
}
