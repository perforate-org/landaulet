//! How a declaration and the formulas in it are written.
//!
//! ```text
//! declaration = item { "," item } [ "," ]
//! item    = ranged                                  the average cost, only as the first item
//!         | ( "average" | "expected" | "amortized" ) ":" ranged
//!         | "worst" ":" ( ranged | "?" )
//!         | ( "max" | "half" | "fixed" ) ":" number
//! ranged  = sum
//!         | "if" name ( "<=" | "<" ) number "{" sum "}" "else" ( ranged | "{" sum "}" )
//! sum     = [ "-" ] product { ( "+" | "-" ) product }
//! product = power { "*" power }
//! power   = atom [ "^" whole number ]
//! atom    = number | "(" sum ")" | "log" "(" sum ")" | "sqrt" "(" sum ")"
//!         | name "(" [ sum { "," sum } ] ")"        a function called
//!         | name                                    a size
//! number  = digits [ "." digits ] | constant
//! constant = a name with "::", or whose part after the last "." is in capitals
//! name    = letters, digits, "_", "." and "::", not starting with a digit
//! ```
//!
//! `log` is to the base 2; `log2` says the same.

use crate::cost::Cost;
use crate::declaration::{End, Ranged, Reach};
use crate::formula::{Call, Formula, ParseError};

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
        let calls = sum.calls.into_iter().map(|call| call.repeated(&by));
        Ok(Self {
            own: sum.own.times(&by),
            calls: calls.collect(),
        })
    }

    /// The cost, if nothing is called.
    fn plain(self) -> Result<Cost, ParseError> {
        match self.calls.into_iter().next() {
            Some(call) => Err(ParseError::CallInside(call.name().to_owned())),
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

/// Whether a name stands for a constant of the program: `INLINE_MAX`, `Table::MOST`, `Table.MOST`.
fn is_constant(name: &str) -> bool {
    let last = name.rsplit('.').next().unwrap_or_default();
    let upper = |c: char| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_';
    name.contains("::") || (last.chars().all(upper) && last.contains(|c: char| c.is_alphabetic()))
}

pub(crate) fn is_name(c: char) -> bool {
    c.is_alphanumeric() || matches!(c, '_' | '.')
}

pub(crate) struct Parser<'a> {
    rest: &'a str,
    constants: &'a dyn Fn(&str) -> Option<f64>,
}

impl<'a> Parser<'a> {
    pub(crate) fn new(text: &'a str, constants: &'a dyn Fn(&str) -> Option<f64>) -> Self {
        Self {
            rest: text.trim(),
            constants,
        }
    }

    /// Checks that nothing is left.
    pub(crate) fn end(&self, else_expected: &'static str) -> Result<(), ParseError> {
        if self.rest.is_empty() {
            Ok(())
        } else {
            Err(self.expected(else_expected))
        }
    }

    pub(crate) fn is_done(&self) -> bool {
        self.rest.is_empty()
    }

    pub(crate) fn formula(&mut self) -> Result<Formula, ParseError> {
        let from = self.rest;
        let sum = self.sum()?;
        let text = from.get(..from.len().saturating_sub(self.rest.len()));
        Ok(Formula::new(
            text.unwrap_or(from).trim_end(),
            sum.own,
            sum.calls,
        ))
    }

    /// A formula, or one for each range of a size.
    pub(crate) fn ranged(&mut self) -> Result<Ranged, ParseError> {
        let mut before = Vec::new();
        while self.eat_word("if") {
            let size = self.name();
            if size.is_empty() || is_constant(size) {
                return Err(self.expected("a size"));
            }
            let reach = match (self.eat("<="), self.eat("<")) {
                (true, _) => Reach::Included,
                (false, true) => Reach::Excluded,
                (false, false) => return Err(self.expected("`<=` or `<`")),
            };
            let bound = self.number()?;
            before.push((End::new(size, bound, reach), self.block()?));
            if !self.eat_word("else") {
                return Err(self.expected("`else`"));
            }
        }
        let last = if before.is_empty() {
            self.formula()?
        } else {
            self.block()?
        };
        Ok(Ranged::new(before, last))
    }

    fn block(&mut self) -> Result<Formula, ParseError> {
        self.need("{", "`{`")?;
        let formula = self.formula()?;
        self.need("}", "`+`, `-`, `*`, `^` or `}`")?;
        Ok(formula)
    }

    /// `word:`, but not the start of `word::other`.
    pub(crate) fn label(&mut self) -> Option<&'a str> {
        let before = self.rest;
        let word = self.take(|c| c.is_ascii_alphabetic());
        if !word.is_empty() && !self.rest.starts_with("::") && self.eat(":") {
            return Some(word);
        }
        self.rest = before;
        None
    }

    fn eat_word(&mut self, word: &str) -> bool {
        let ends = |rest: &str| !rest.starts_with(is_name);
        self.rest.strip_prefix(word).is_some_and(ends) && self.eat(word)
    }

    fn need(&mut self, token: &str, what: &'static str) -> Result<(), ParseError> {
        self.eat(token)
            .then_some(())
            .ok_or_else(|| self.expected(what))
    }

    /// A name, whose parts may be joined with `::`.
    pub(crate) fn name(&mut self) -> &'a str {
        let from = self.rest;
        let mut end = 0;
        loop {
            let rest = from.get(end..).unwrap_or_default();
            end = end.saturating_add(rest.find(|c| !is_name(c)).unwrap_or(rest.len()));
            let next = from.get(end..).unwrap_or_default();
            if !next
                .strip_prefix("::")
                .is_some_and(|next| next.starts_with(is_name))
            {
                self.rest = next.trim_start();
                return from.get(..end).unwrap_or_default();
            }
            end = end.saturating_add(2);
        }
    }

    /// A number, or a constant of the program.
    pub(crate) fn number(&mut self) -> Result<f64, ParseError> {
        let from = self.rest;
        if from.starts_with(|c: char| c.is_ascii_digit()) {
            let number = self.take(|c| c.is_ascii_digit() || matches!(c, '.' | '_'));
            let number = number.replace('_', "");
            return number.parse().map_err(|_| expected("a number", from));
        }
        let name = self.name();
        if !is_constant(name) {
            return Err(expected("a number or a constant", from));
        }
        self.constant(name)
    }

    fn constant(&self, name: &str) -> Result<f64, ParseError> {
        (self.constants)(name).ok_or_else(|| ParseError::Constant(name.to_owned()))
    }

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
            return Ok(Cost::constant(self.number()?).into());
        }
        let name = self.name();
        if name.is_empty() {
            return Err(self.expected("a size, a number or a function"));
        }
        if !self.eat("(") {
            return Ok(if is_constant(name) {
                Cost::constant(self.constant(name)?).into()
            } else {
                Cost::size(name).into()
            });
        }
        let sizes = self.arguments()?;
        match (name, sizes.as_slice()) {
            ("log" | "log2", [of]) => Ok(of.log2()?.into()),
            ("sqrt", [of]) => Ok(of.sqrt()?.into()),
            ("log" | "log2" | "sqrt", _) => Err(expected("one argument", name)),
            _ => Ok(Part {
                own: Cost::default(),
                calls: vec![Call::new(name, sizes)],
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
        self.need(")", "`)`")
    }

    pub(crate) fn eat(&mut self, token: &str) -> bool {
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

    pub(crate) fn expected(&self, what: &'static str) -> ParseError {
        expected(what, self.rest)
    }
}

fn expected(expected: &'static str, found: &str) -> ParseError {
    ParseError::Expected {
        expected,
        found: found.to_owned(),
    }
}
