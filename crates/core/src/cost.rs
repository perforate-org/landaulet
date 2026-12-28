//! A cost: terms and their coefficients.

use std::collections::BTreeMap;
use std::fmt;

use crate::monomial::{MissingSize, Monomial, Sizes};
use crate::order::Order;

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
            .try_fold(Self::constant(by.log2()), |sum, (name, halves, logs)| {
                let log = Self::term(f64::from(halves) / 2.0, Monomial::log2(name));
                (logs == 0).then(|| sum.plus(&log)).ok_or_else(unsupported)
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
    /// When a logarithm or a square root of a replacement cannot be written as a [`Cost`].
    pub fn substitute(&self, with: &BTreeMap<String, Self>) -> Result<Self, SubstituteError> {
        let mut sum = Self::default();
        for (term, by) in self.terms() {
            let mut product = Self::constant(by);
            for (name, halves, logs) in term.factors() {
                let size = with.get(name).cloned().unwrap_or_else(|| Self::size(name));
                product = product.times(&size.powi(halves / 2));
                if halves % 2 == 1 {
                    product = product.times(&size.sqrt()?);
                }
                if logs > 0 {
                    product = product.times(&size.log2()?.powi(logs));
                }
            }
            sum = sum.plus(&product);
        }
        Ok(sum)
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

    /// The terms and their coefficients.
    pub fn terms(&self) -> impl Iterator<Item = (&Monomial, f64)> + Clone {
        self.0.iter().map(|(term, &by)| (term, by))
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
            let by = Coefficient(by.abs());
            if term.is_one() {
                write!(out, "{by}")?;
            } else {
                write!(out, "{by} * {term}")?;
            }
        }
        Ok(())
    }
}

/// A coefficient to three digits, or to the whole number where that has more.
struct Coefficient(f64);

impl fmt::Display for Coefficient {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut digits = 0;
        let mut least = 100.0;
        while self.0 < least && digits < 15 {
            digits += 1;
            least /= 10.0;
        }
        let shown = format!("{:.digits$}", self.0);
        let short = if shown.contains('.') {
            shown.trim_end_matches('0').trim_end_matches('.')
        } else {
            &shown
        };
        out.write_str(short)
    }
}
