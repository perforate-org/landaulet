//! A cost as a person writes it: sizes, numbers, and the functions called.

use std::fmt;
use std::str::FromStr;

use crate::cost::{Cost, SubstituteError};
use crate::parse::{Parser, is_name};

/// A function that a formula calls.
#[derive(Clone, Debug, PartialEq)]
pub struct Call {
    name: String,
    times: Cost,
    sizes: Vec<Cost>,
}

impl Call {
    /// The function's name.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// How often it is called.
    #[must_use]
    pub fn times(&self) -> &Cost {
        &self.times
    }

    /// The sizes of what it is given, in the order in which it declares them.
    #[must_use]
    pub fn sizes(&self) -> &[Cost] {
        &self.sizes
    }
}

/// A cost that may name other functions: `sort(m) + m * look(n) + 3`.
#[derive(Clone, Debug, PartialEq)]
pub struct Formula {
    text: String,
    own: Cost,
    calls: Vec<Call>,
}

/// A formula that cannot be read.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum ParseError {
    /// Something else stands where a part of the formula should.
    #[error("expected {expected} at `{found}`")]
    Expected {
        /// What the formula needs there.
        expected: &'static str,
        /// The rest of the formula.
        found: String,
    },
    /// A call inside a call, a logarithm, a power or another call's count.
    #[error("the cost of `{0}` can only be added, or multiplied by sizes")]
    CallInside(String),
    /// A constant whose value is not given.
    #[error("the value of the constant `{0}` is not known")]
    Constant(String),
    /// A part of a declaration that is there already.
    #[error("`{0}` is given twice")]
    Twice(String),
    /// A logarithm or square root of a sum.
    #[error(transparent)]
    Unsupported(#[from] SubstituteError),
}

/// The functions called by a formula could not be filled in.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum ExpandError {
    /// Nothing is known of the function's cost.
    #[error("the cost of `{0}` is not known")]
    Unknown(String),
    /// The call leaves out a size that the function's cost depends on.
    #[error("the call of `{name}` does not give its `{size}`")]
    MissingSize {
        /// The function called.
        name: String,
        /// The size left out.
        size: String,
    },
    /// The function's cost at such a size is no [`Cost`].
    #[error(transparent)]
    Unsupported(#[from] SubstituteError),
}

impl Call {
    pub(crate) fn new(name: &str, sizes: Vec<Cost>) -> Self {
        Self {
            name: name.to_owned(),
            times: Cost::constant(1.0),
            sizes,
        }
    }

    pub(crate) fn repeated(self, by: &Cost) -> Self {
        Self {
            times: self.times.times(by),
            ..self
        }
    }
}

impl Formula {
    pub(crate) fn new(text: &str, own: Cost, calls: Vec<Call>) -> Self {
        Self {
            text: text.to_owned(),
            own,
            calls,
        }
    }

    /// The formula without the functions it calls.
    #[must_use]
    pub fn own(&self) -> &Cost {
        &self.own
    }

    /// The functions called.
    #[must_use]
    pub fn calls(&self) -> &[Call] {
        &self.calls
    }

    /// The names of the sizes, in the order in which the formula first names them.
    #[must_use]
    pub fn sizes(&self) -> Vec<String> {
        let counts = self
            .calls
            .iter()
            .flat_map(|call| call.sizes.iter().chain([&call.times]));
        let terms = counts.chain([&self.own]).flat_map(Cost::terms);
        let mut names: Vec<_> = terms.flat_map(|(term, _)| term.sizes()).collect();
        names.sort_unstable();
        names.dedup();
        names.sort_by_key(|name| first_word(&self.text, name));
        names.into_iter().map(str::to_owned).collect()
    }

    /// The cost with each function called replaced by what `cost_of` says that the call costs.
    ///
    /// # Errors
    ///
    /// The first error of `cost_of`.
    pub fn expand<E>(&self, mut cost_of: impl FnMut(&Call) -> Result<Cost, E>) -> Result<Cost, E> {
        self.calls.iter().try_fold(self.own.clone(), |sum, call| {
            Ok(sum.plus(&call.times.times(&cost_of(call)?)))
        })
    }
}

/// Where `text` first holds `name` as a whole word.
fn first_word(text: &str, name: &str) -> usize {
    let mut at = 0;
    for word in text.split_inclusive(|c| !is_name(c)) {
        if word.trim_end_matches(|c| !is_name(c)) == name {
            return at;
        }
        at += word.len();
    }
    text.len()
}

impl fmt::Display for Formula {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        out.write_str(&self.text)
    }
}

impl FromStr for Formula {
    type Err = ParseError;

    fn from_str(text: &str) -> Result<Self, ParseError> {
        let mut parser = Parser::new(text, &|_| None);
        let formula = parser.formula()?;
        parser.end("`+`, `-`, `*`, `^` or the end")?;
        Ok(formula)
    }
}
