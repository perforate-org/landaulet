//! Inputs told apart by the remainder of a size.

use std::fmt;
use std::str::FromStr;

use super::reader::{ParseError, Reader};
use crate::monomial::Sizes;

/// The largest divisor: a larger one leaves too few of the inputs in a class to measure.
const MOST: f64 = 4096.0;

/// How many sizes in a row to look at for how many of them are in a class.
const IN_A_ROW: u16 = 4096;

/// Whether the remainder is the one named.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Relation {
    Is,
    IsNot,
}

/// The inputs whose size leaves some remainder, or any but that: `n % 2 == 0`.
#[derive(Clone, Debug, PartialEq)]
pub struct Class {
    size: String,
    divisor: f64,
    remainder: f64,
    relation: Relation,
}

impl Class {
    /// Every class of a size by its remainder.
    pub(crate) fn all(size: &str, divisor: u16) -> impl Iterator<Item = Self> {
        (0..divisor).map(move |remainder| Self {
            size: size.to_owned(),
            divisor: f64::from(divisor),
            remainder: f64::from(remainder),
            relation: Relation::Is,
        })
    }

    /// Reads what follows the `%` of `n % 2 == 0`.
    pub(crate) fn read(size: &str, from: &mut Reader<'_>) -> Result<Self, ParseError> {
        let error = from.expected("a whole number from 2 to 4096");
        let divisor = from.number()?;
        if divisor.fract() > 0.0 || !(2.0..=MOST).contains(&divisor) {
            return Err(error);
        }
        let relation = match (from.eat("=="), from.eat("!=")) {
            (true, _) => Relation::Is,
            (false, true) => Relation::IsNot,
            (false, false) => return Err(from.expected("`==` or `!=`")),
        };
        let error = from.expected("a whole number below the divisor");
        let remainder = from.number()?;
        if remainder.fract() > 0.0 || remainder >= divisor {
            return Err(error);
        }
        let class = Self {
            size: size.to_owned(),
            divisor,
            remainder,
            relation,
        };
        Ok(class.by_what_it_is())
    }

    /// The name of the size.
    #[must_use]
    pub fn size(&self) -> &str {
        &self.size
    }

    fn has_size(&self, size: f64) -> bool {
        let is = (size.rem_euclid(self.divisor) - self.remainder).abs() <= 0.0;
        match self.relation {
            Relation::Is => is,
            Relation::IsNot => !is,
        }
    }

    /// Whether an input is in the class.
    #[must_use]
    pub fn has(&self, sizes: &Sizes) -> bool {
        sizes
            .get(&self.size)
            .is_some_and(|size| self.has_size(size))
    }

    /// All the other inputs.
    pub(crate) fn others(&self) -> Self {
        let relation = match self.relation {
            Relation::Is => Relation::IsNot,
            Relation::IsNot => Relation::Is,
        };
        let others = Self {
            relation,
            ..self.clone()
        };
        others.by_what_it_is()
    }

    /// Of two classes, the one that is not the first is the second.
    fn by_what_it_is(self) -> Self {
        if self.relation == Relation::Is || self.divisor > 2.0 {
            return self;
        }
        Self {
            remainder: 1.0 - self.remainder,
            relation: Relation::Is,
            ..self
        }
    }

    /// Whether every input of this class is in the other.
    pub(crate) fn is_within(&self, other: &Self) -> bool {
        let divides = self.divisor.rem_euclid(other.divisor) <= 0.0;
        self.size == other.size
            && self.relation == Relation::Is
            && divides
            && other.has_size(self.remainder)
    }

    /// The input nearest to one that is in all the classes, with only their sizes changed. None if
    /// there is none near, or a size is no whole number.
    pub(crate) fn nearest(classes: &[Self], sizes: &Sizes) -> Option<Sizes> {
        let mut near = sizes.clone();
        for name in classes.iter().map(Self::size) {
            let size = sizes.get(name).filter(|size| size.fract() <= 0.0)?;
            let of_size = |size: f64| {
                let mut classes = classes.iter().filter(|class| class.size == name);
                size >= 0.0 && classes.all(|class| class.has_size(size))
            };
            let mut away = (0..IN_A_ROW).map(f64::from);
            let found = away.find_map(|by| {
                let mut sides = [size + by, size - by].into_iter();
                sides.find(|size| of_size(*size))
            })?;
            let with = |(other, size)| (other, if other == name { found } else { size });
            near = near.iter().map(with).collect();
        }
        Some(near)
    }

    /// How many of all inputs are in all the classes, as a share.
    #[must_use]
    pub fn share(classes: &[Self]) -> f64 {
        let mut share = 1.0;
        for (at, class) in classes.iter().enumerate() {
            let before = classes.get(..at).unwrap_or_default();
            let mut left = 0.0;
            let mut of = 0.0;
            for size in (0..IN_A_ROW).map(f64::from) {
                let mut same = before.iter().filter(|other| other.size == class.size);
                if same.all(|other| other.has_size(size)) {
                    of += 1.0;
                    left += if class.has_size(size) { 1.0 } else { 0.0 };
                }
            }
            share *= left / f64::max(of, 1.0);
        }
        share
    }

    /// The class as mathematics writes it: `n ≡ 0 (mod 2)`.
    #[must_use]
    pub fn math(&self) -> String {
        let is = match self.relation {
            Relation::Is => "≡",
            Relation::IsNot => "≢",
        };
        format!(
            "{} {is} {} (mod {})",
            self.size, self.remainder, self.divisor
        )
    }
}

/// As it is read.
impl fmt::Display for Class {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        let is = match self.relation {
            Relation::Is => "==",
            Relation::IsNot => "!=",
        };
        write!(
            out,
            "{} % {} {is} {}",
            self.size, self.divisor, self.remainder
        )
    }
}

impl FromStr for Class {
    type Err = ParseError;

    fn from_str(text: &str) -> Result<Self, ParseError> {
        let mut reader = Reader::new(text, &|_| None);
        let size = reader.name();
        reader.need("%", "`%`")?;
        let class = Self::read(size, &mut reader)?;
        reader.end("the end")?;
        Ok(class)
    }
}
