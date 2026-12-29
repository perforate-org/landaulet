//! Reads what a person writes: names, numbers and signs, one after the other.

use crate::cost::SubstituteError;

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
    /// What a function solves is not named like a function called once.
    #[error("`{0}` names no problem, such as `convex_hull(n)`")]
    NoProblem(String),
    /// A function is kept as it is for no reason.
    #[error("say why `{0}` is kept")]
    NoReason(String),
    /// A logarithm or square root of a sum.
    #[error(transparent)]
    Unsupported(#[from] SubstituteError),
}

/// Whether a name stands for a constant of the program: `INLINE_MAX`, `Table::MOST`, `Table.MOST`.
pub(crate) fn is_constant(name: &str) -> bool {
    let last = name.rsplit('.').next().unwrap_or_default();
    let upper = |c: char| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_';
    name.contains("::") || (last.chars().all(upper) && last.contains(|c: char| c.is_alphabetic()))
}

pub(crate) fn is_name(c: char) -> bool {
    c.is_alphanumeric() || matches!(c, '_' | '.')
}

/// The text that is left to read.
pub(crate) struct Reader<'a> {
    rest: &'a str,
    constants: &'a dyn Fn(&str) -> Option<f64>,
}

impl<'a> Reader<'a> {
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

    pub(crate) fn eat(&mut self, token: &str) -> bool {
        let Some(rest) = self.rest.strip_prefix(token) else {
            return false;
        };
        self.rest = rest.trim_start();
        true
    }

    pub(crate) fn eat_word(&mut self, word: &str) -> bool {
        let ends = |rest: &str| !rest.starts_with(is_name);
        self.rest.strip_prefix(word).is_some_and(ends) && self.eat(word)
    }

    pub(crate) fn need(&mut self, token: &str, what: &'static str) -> Result<(), ParseError> {
        self.eat(token)
            .then_some(())
            .ok_or_else(|| self.expected(what))
    }

    /// `word:`, but not the start of `word::other`.
    pub(crate) fn label(&mut self) -> Option<&'a str> {
        let before = self.rest;
        if !self.rest.starts_with(|c: char| c.is_ascii_alphabetic()) {
            return None;
        }
        let word = self.take(|c| c.is_ascii_alphanumeric() || c == '_');
        if !word.is_empty() && !self.rest.starts_with("::") && self.eat(":") {
            return Some(word);
        }
        self.rest = before;
        None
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
        if self.is_at_digit() {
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

    pub(crate) fn constant(&self, name: &str) -> Result<f64, ParseError> {
        (self.constants)(name).ok_or_else(|| ParseError::Constant(name.to_owned()))
    }

    pub(crate) fn take(&mut self, belongs: impl Fn(char) -> bool) -> &'a str {
        let end = self.rest.find(|c| !belongs(c)).unwrap_or(self.rest.len());
        let (taken, rest) = self.rest.split_at(end);
        self.rest = rest.trim_start();
        taken
    }

    pub(crate) fn expected(&self, what: &'static str) -> ParseError {
        expected(what, self.rest)
    }

    pub(crate) fn is_at_digit(&self) -> bool {
        self.rest.starts_with(|c: char| c.is_ascii_digit())
    }

    /// Text between quotation marks, where a backslash stands before one that belongs to it.
    pub(crate) fn quoted(&mut self) -> Result<String, ParseError> {
        let from = self.rest;
        let mut text = String::new();
        let mut left = from.strip_prefix('"').unwrap_or_default().chars();
        loop {
            match left.next() {
                Some('"') => break,
                Some('\\') => text.extend(left.next()),
                Some(other) => text.push(other),
                None => return Err(expected("text between quotation marks", from)),
            }
        }
        self.rest = left.as_str().trim_start();
        Ok(text)
    }

    /// What `read` reads, with the text of it.
    pub(crate) fn text_of<T>(
        &mut self,
        read: impl FnOnce(&mut Self) -> Result<T, ParseError>,
    ) -> Result<(&'a str, T), ParseError> {
        let from = self.rest;
        let found = read(self)?;
        let text = from.get(..from.len().saturating_sub(self.rest.len()));
        Ok((text.unwrap_or(from).trim_end(), found))
    }
}

fn expected(expected: &'static str, found: &str) -> ParseError {
    ParseError::Expected {
        expected,
        found: found.to_owned(),
    }
}
