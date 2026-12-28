//! Known ways to do the same for less.

use std::collections::BTreeMap;

use super::formula::{Call, Formula};
use super::reader::ParseError;
use crate::cost::{Cost, SubstituteError};

/// Another way to do what many calls of one function do: `m * slice::contains(n)` can become
/// `n * HashMap::insert(n) + m * HashMap::get(n)`. Or another way to do what one call does.
#[derive(Clone, Debug, PartialEq)]
pub struct Rule {
    callee: String,
    /// The names that the count of calls, if there must be many, and the sizes of each have in
    /// `instead`.
    times: Option<String>,
    sizes: Vec<String>,
    instead: Formula,
}

/// A rule cannot be read.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum RuleError {
    /// One of its formulas is none.
    #[error(transparent)]
    Formula(#[from] ParseError),
    /// It is not about many calls of one function.
    #[error("`{0}` is not of the form `m * function(n)` or `function(n)`")]
    NotCalls(String),
}

impl Rule {
    /// Reads what to replace, `m * function(n)` or `function(n)`, and what with.
    ///
    /// # Errors
    ///
    /// When one of them is no formula, or the first is not of that form.
    pub fn read(many: &str, instead: &str) -> Result<Self, RuleError> {
        let formula: Formula = many.parse()?;
        let not_calls = || RuleError::NotCalls(many.to_owned());
        let call = formula.only_call().ok_or_else(not_calls)?;
        let sizes = call.sizes().iter().map(name).collect::<Option<_>>();
        let times = name(call.times());
        if times.is_none() && !call.is_single() {
            return Err(not_calls());
        }
        Ok(Self {
            callee: call.name().to_owned(),
            times,
            sizes: sizes.ok_or_else(not_calls)?,
            instead: instead.parse()?,
        })
    }

    /// Whether it is that function that the rule is about.
    #[must_use]
    pub fn is_about(&self, name: &str) -> bool {
        self.callee == name
    }

    /// What can stand in place of a call. None if the rule is about another function, or about many
    /// calls, while this one is not made more often the larger the input is.
    ///
    /// # Errors
    ///
    /// When the cost of that is no [`Cost`] in the sizes of the caller.
    pub fn instead_of(&self, call: &Call) -> Result<Option<Formula>, SubstituteError> {
        let fits = call.name() == self.callee && call.sizes().len() == self.sizes.len();
        if !fits || (self.times.is_some() && !call.is_repeated()) {
            return Ok(None);
        }
        let names = self.sizes.iter().chain(&self.times).cloned();
        let given = call.sizes().iter().chain([call.times()]).cloned();
        let with: BTreeMap<_, _> = names.zip(given).collect();
        self.instead.substitute(&with).map(Some)
    }
}

/// The name of the size that a cost is, if it is just one.
fn name(cost: &Cost) -> Option<String> {
    let mut names = cost.terms().flat_map(|(term, _)| term.sizes());
    let name = names.next()?;
    (*cost == Cost::size(name)).then(|| name.to_owned())
}
