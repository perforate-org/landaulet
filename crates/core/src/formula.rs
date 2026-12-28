//! A cost as a person writes it: sizes, numbers, and the functions called.
//!
//! ```text
//! sum     = [ "-" ] product { ( "+" | "-" ) product }
//! product = power { "*" power }
//! power   = atom [ "^" whole number ]
//! atom    = number | "(" sum ")" | "log2" "(" sum ")" | "sqrt" "(" sum ")"
//!         | name "(" [ sum { "," sum } ] ")"        a function called
//!         | name                                    a size
//! name    = letters, digits, "_", "." and "::", not starting with a digit
//! ```

use std::fmt;
use std::str::FromStr;

use crate::cost::{Cost, SubstituteError};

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

impl Formula {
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

fn is_name(c: char) -> bool {
    c.is_alphanumeric() || matches!(c, '_' | '.' | ':')
}

impl fmt::Display for Formula {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        out.write_str(&self.text)
    }
}

impl FromStr for Formula {
    type Err = ParseError;

    fn from_str(text: &str) -> Result<Self, ParseError> {
        let mut parser = Parser { rest: text.trim() };
        let sum = parser.sum()?;
        if !parser.rest.is_empty() {
            return Err(parser.expected("`+`, `-`, `*`, `^` or the end"));
        }
        Ok(Self {
            text: text.trim().to_owned(),
            own: sum.own,
            calls: sum.calls,
        })
    }
}

/// The value of a part of a formula: a cost and the calls added to it.
#[derive(Default)]
struct Part {
    own: Cost,
    calls: Vec<Call>,
}

impl Part {
    fn plus(mut self, other: Self) -> Self {
        self.own = self.own.plus(&other.own);
        self.calls.extend(other.calls);
        self
    }

    /// The product, unless it has calls on both sides.
    fn times(self, other: Self) -> Result<Self, ParseError> {
        let (sum, by) = if self.calls.is_empty() {
            (other, self)
        } else {
            (self, other)
        };
        let by = by.plain()?;
        let calls = sum.calls.into_iter().map(|call| Call {
            times: call.times.times(&by),
            ..call
        });
        Ok(Self {
            own: sum.own.times(&by),
            calls: calls.collect(),
        })
    }

    /// The cost, if nothing is called.
    fn plain(self) -> Result<Cost, ParseError> {
        match self.calls.into_iter().next() {
            Some(call) => Err(ParseError::CallInside(call.name)),
            None => Ok(self.own),
        }
    }
}

impl From<Cost> for Part {
    fn from(own: Cost) -> Self {
        Self {
            own,
            calls: Vec::new(),
        }
    }
}

struct Parser<'a> {
    rest: &'a str,
}

impl<'a> Parser<'a> {
    fn sum(&mut self) -> Result<Part, ParseError> {
        let mut sum = Part::default();
        let mut sign = if self.eat("-") { -1.0 } else { 1.0 };
        loop {
            sum = sum.plus(self.product()?.times(Cost::constant(sign).into())?);
            sign = match (self.eat("+"), self.eat("-")) {
                (false, false) => return Ok(sum),
                (_, true) => -1.0,
                (true, false) => 1.0,
            };
        }
    }

    fn product(&mut self) -> Result<Part, ParseError> {
        let mut product = self.power()?;
        while self.eat("*") {
            product = product.times(self.power()?)?;
        }
        Ok(product)
    }

    fn power(&mut self) -> Result<Part, ParseError> {
        let base = self.atom()?;
        if !self.eat("^") {
            return Ok(base);
        }
        let digits = self.take(|c| c.is_ascii_digit());
        // Past 16 no measurement tells one power from the next, and the terms of a sum's power
        // grow in number with it.
        let exponent = digits.parse().ok().filter(|exponent| *exponent <= 16);
        let exponent = exponent.ok_or_else(|| self.expected("a whole number up to 16"))?;
        Ok(base.plain()?.powi(exponent).into())
    }

    fn atom(&mut self) -> Result<Part, ParseError> {
        if self.eat("(") {
            let sum = self.sum()?;
            self.close()?;
            return Ok(sum);
        }
        if self.rest.starts_with(|c: char| c.is_ascii_digit()) {
            let from = self.rest;
            let number = self.take(|c| c.is_ascii_digit() || c == '.');
            let number = number.parse().map_err(|_| expected("a number", from))?;
            return Ok(Cost::constant(number).into());
        }
        let name = self.take(is_name);
        if name.is_empty() {
            return Err(self.expected("a size, a number or a function"));
        }
        if !self.eat("(") {
            return Ok(Cost::size(name).into());
        }
        let sizes = self.arguments()?;
        match (name, sizes.as_slice()) {
            ("log2", [of]) => Ok(of.log2()?.into()),
            ("sqrt", [of]) => Ok(of.sqrt()?.into()),
            ("log2" | "sqrt", _) => Err(expected("one argument", name)),
            _ => Ok(Part {
                own: Cost::default(),
                calls: vec![Call {
                    name: name.to_owned(),
                    times: Cost::constant(1.0),
                    sizes,
                }],
            }),
        }
    }

    fn arguments(&mut self) -> Result<Vec<Cost>, ParseError> {
        if self.eat(")") {
            return Ok(Vec::new());
        }
        let mut arguments = vec![self.sum()?.plain()?];
        while self.eat(",") {
            arguments.push(self.sum()?.plain()?);
        }
        self.close()?;
        Ok(arguments)
    }

    fn close(&mut self) -> Result<(), ParseError> {
        self.eat(")")
            .then_some(())
            .ok_or_else(|| self.expected("`)`"))
    }

    fn eat(&mut self, token: &str) -> bool {
        let Some(rest) = self.rest.strip_prefix(token) else {
            return false;
        };
        self.rest = rest.trim_start();
        true
    }

    fn take(&mut self, belongs: impl Fn(char) -> bool) -> &'a str {
        let end = self.rest.find(|c| !belongs(c)).unwrap_or(self.rest.len());
        let (taken, rest) = self.rest.split_at(end);
        self.rest = rest.trim_start();
        taken
    }

    fn expected(&self, what: &'static str) -> ParseError {
        expected(what, self.rest)
    }
}

fn expected(expected: &'static str, found: &str) -> ParseError {
    ParseError::Expected {
        expected,
        found: found.to_owned(),
    }
}
