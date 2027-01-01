//! A cost as a person writes it: sizes, numbers, and the functions called.

use std::collections::BTreeMap;
use std::fmt;
use std::str::FromStr;

use super::reader::{ParseError, Reader, is_constant, is_name};
use crate::cost::{Cost, SubstituteError};
use crate::math::Math;
use crate::monomial::Monomial;
use crate::order::Order;
use crate::sizes::{MissingSize, Sizes};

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

/// The value of a part of a formula: a cost and the calls added to it.
struct Part {
    own: Cost,
    calls: Vec<Call>,
}

impl Part {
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

impl Part {
    fn sum(from: &mut Reader<'_>) -> Result<Self, ParseError> {
        // Put together once at the end: a cost is copied to add another to it.
        let mut terms = Vec::new();
        let mut calls = Vec::new();
        let mut sign = if from.eat("-") { -1.0 } else { 1.0 };
        loop {
            let part = Self::product(from)?.times(Cost::constant(sign).into())?;
            terms.extend(part.own.into_terms());
            calls.extend(part.calls);
            sign = match (from.eat("+"), from.eat("-")) {
                (false, false) => {
                    let own = terms.into_iter().collect();
                    return Ok(Self { own, calls });
                }
                (_, true) => -1.0,
                (true, false) => 1.0,
            };
        }
    }

    fn product(from: &mut Reader<'_>) -> Result<Self, ParseError> {
        let mut product = Self::power(from)?;
        while from.eat("*") {
            product = product.times(Self::power(from)?)?;
        }
        Ok(product)
    }

    fn power(from: &mut Reader<'_>) -> Result<Self, ParseError> {
        let base = Self::atom(from)?;
        if !from.eat("^") {
            return Ok(base);
        }
        let plain = base.plain()?;
        if !from.is_at_digit()
            && let Some(constant) = constant_of(&plain)
        {
            let exponent = Self::atom(from)?.plain()?;
            return Ok(Cost::exp(constant, &exponent)?.into());
        }
        let digits = from.take(|c| c.is_ascii_digit());
        // Past 16 no measurement tells one power from the next, and the terms of a sum's power
        // grow in number with it.
        let exponent = digits.parse().ok().filter(|exponent| *exponent <= 16);
        let exponent = exponent.ok_or_else(|| from.expected("a whole number up to 16"))?;
        Ok(plain.powi(exponent).into())
    }

    fn atom(from: &mut Reader<'_>) -> Result<Self, ParseError> {
        if from.eat("(") {
            let sum = Self::sum(from)?;
            from.need(")", "`)`")?;
            return Ok(sum);
        }
        if from.is_at_digit() {
            return Ok(Cost::constant(from.number()?).into());
        }
        let name = from.name();
        if name.is_empty() {
            return Err(from.expected("a size, a number or a function"));
        }
        if !from.eat("(") {
            return Ok(if is_constant(name) {
                Cost::constant(from.constant(name)?).into()
            } else {
                Cost::size(name).into()
            });
        }
        let sizes = Self::arguments(from)?;
        match (name, sizes.as_slice()) {
            ("log" | "log2", [of]) => Ok(of.log2()?.into()),
            ("sqrt", [of]) => Ok(of.sqrt()?.into()),
            ("log" | "log2" | "sqrt", _) => Err(ParseError::Expected {
                expected: "one argument",
                found: name.to_owned(),
            }),
            _ => Ok(Self {
                own: Cost::default(),
                calls: vec![Call::new(name, sizes)],
            }),
        }
    }

    fn arguments(from: &mut Reader<'_>) -> Result<Vec<Cost>, ParseError> {
        if from.eat(")") {
            return Ok(Vec::new());
        }
        let mut arguments = vec![Self::sum(from)?.plain()?];
        while from.eat(",") {
            arguments.push(Self::sum(from)?.plain()?);
        }
        from.need(")", "`)`")?;
        Ok(arguments)
    }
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
    /// One call.
    pub(crate) fn new(name: &str, sizes: Vec<Cost>) -> Self {
        Self {
            name: name.to_owned(),
            times: Cost::constant(1.0),
            sizes,
        }
    }

    /// Whether it is made more often the larger the input is.
    #[must_use]
    pub fn is_repeated(&self) -> bool {
        !self.times.order().is_within(&Cost::default().order())
    }

    /// Whether it is made just once.
    pub(crate) fn is_single(&self) -> bool {
        self.times == Cost::constant(1.0)
    }

    /// The call in the sizes of a caller: each that `with` names is replaced by the cost beside it.
    pub(crate) fn substitute(
        &self,
        with: &BTreeMap<String, Cost>,
    ) -> Result<Self, SubstituteError> {
        let sizes = self.sizes.iter().map(|size| size.substitute(with));
        Ok(Self {
            name: self.name.clone(),
            times: self.times.substitute(with)?,
            sizes: sizes.collect::<Result<_, _>>()?,
        })
    }

    /// `d · T_look(d)`.
    fn math(&self) -> String {
        let sizes: Vec<_> = self
            .sizes
            .iter()
            .map(|size| Math::sum(size).to_string())
            .collect();
        let one = format!("T_{}({})", self.name, sizes.join(", "));
        match &self.times {
            _ if self.is_single() => one,
            times if times.terms().count() == 1 => format!("{} · {one}", Math::sum(times)),
            times => format!("({}) · {one}", Math::sum(times)),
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
    /// Reads the formula that comes next.
    pub(crate) fn read(from: &mut Reader<'_>) -> Result<Self, ParseError> {
        let (text, Part { own, calls }) = from.text_of(Part::sum)?;
        Ok(Self {
            text: text.to_owned(),
            own,
            calls,
        })
    }

    /// The formula without the functions it calls.
    #[must_use]
    pub fn own(&self) -> &Cost {
        &self.own
    }

    /// How the formula grows without the functions it calls.
    #[must_use]
    pub fn own_order(&self) -> Order {
        self.own.order()
    }

    /// The function called, if the formula is nothing but calls of one.
    #[must_use]
    pub fn only_call(&self) -> Option<&Call> {
        let [call] = self.calls.as_slice() else {
            return None;
        };
        (self.own == Cost::default()).then_some(call)
    }

    /// What it calls.
    pub(crate) fn each_call(&self) -> impl Iterator<Item = &Call> {
        self.calls.iter()
    }

    /// The formula in other sizes: each that `with` names is replaced by the cost beside it.
    pub(crate) fn substitute(
        &self,
        with: &BTreeMap<String, Cost>,
    ) -> Result<Self, SubstituteError> {
        let calls = self.calls.iter().map(|call| call.substitute(with));
        Ok(Self::from_parts(
            self.own.substitute(with)?,
            calls.collect::<Result<_, _>>()?,
        ))
    }

    /// The sum with a share of another formula.
    pub(crate) fn plus(&self, share: f64, other: &Self) -> Self {
        let share = Cost::constant(share);
        let calls = other.calls.iter().cloned();
        let calls = calls.map(|call| call.repeated(&share));
        Self::from_parts(
            self.own.plus(&other.own.times(&share)),
            self.calls.iter().cloned().chain(calls).collect(),
        )
    }

    fn from_parts(own: Cost, calls: Vec<Call>) -> Self {
        let mut parts: Vec<_> = calls.iter().map(Call::to_string).collect();
        if own != Cost::default() || parts.is_empty() {
            parts.push(own.to_string());
        }
        Self {
            text: parts.join(" + "),
            own,
            calls,
        }
    }

    /// The names of the functions called, each as often as the formula calls it.
    pub fn callees(&self) -> impl Iterator<Item = &str> {
        self.calls.iter().map(Call::name)
    }

    /// The terms that make up what the function itself may cost: something once, something for
    /// each call that it makes, and whatever else the formula names.
    pub(crate) fn own_terms(&self) -> Vec<Monomial> {
        let counts = self.calls.iter().map(Call::times);
        let mut terms = vec![Monomial::one()];
        for (term, _) in counts.chain([&self.own]).flat_map(Cost::terms) {
            if !terms.contains(term) {
                terms.push(term.clone());
            }
        }
        terms
    }

    /// The functions called as mathematics writes it: `T_sort(m) + m · T_look(n)`. None if it
    /// calls none.
    #[must_use]
    pub fn composition(&self) -> Option<String> {
        let calls: Vec<_> = self.calls.iter().map(Call::math).collect();
        (!calls.is_empty()).then(|| calls.join(" + "))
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
    pub fn expand<E>(&self, cost_of: impl FnMut(&Call) -> Result<Cost, E>) -> Result<Cost, E> {
        Ok(self.own.plus(&self.called(cost_of)?))
    }

    /// What the functions called cost together, where each call costs what `cost_of` says.
    ///
    /// # Errors
    ///
    /// The first error of `cost_of`.
    pub fn called<E>(&self, mut cost_of: impl FnMut(&Call) -> Result<Cost, E>) -> Result<Cost, E> {
        let costs = self.calls.iter();
        let costs = costs.map(|call| Ok(call.times.times(&cost_of(call)?)));
        let costs: Vec<_> = costs.collect::<Result<_, E>>()?;
        Ok(costs.into_iter().flat_map(Cost::into_terms).collect())
    }

    /// What the functions called cost together on an input, where each call costs what `cost_of`
    /// says for the sizes that it is given there.
    ///
    /// # Errors
    ///
    /// When the input lacks a size, and the first error of `cost_of`.
    pub fn called_at<E: From<MissingSize>>(
        &self,
        input: &Sizes,
        mut cost_of: impl FnMut(&Call, &[f64]) -> Result<f64, E>,
    ) -> Result<f64, E> {
        self.calls.iter().try_fold(0.0, |sum, call| {
            let given = call.sizes.iter().map(|size| size.eval(input));
            let given = given.collect::<Result<Vec<_>, _>>()?;
            Ok(sum + call.times.eval(input)? * cost_of(call, &given)?)
        })
    }
}

/// The constant value of `cost` if it has no growing terms, otherwise `None`.
fn constant_of(cost: &Cost) -> Option<f64> {
    let mut terms = cost.terms();
    match (terms.next(), terms.next()) {
        (None, _) => Some(0.0),
        (Some((term, by)), None) if term.is_one() => Some(by),
        _ => None,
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

impl From<Call> for Formula {
    /// The call and nothing else.
    fn from(call: Call) -> Self {
        Self::from_parts(Cost::default(), vec![call])
    }
}

impl fmt::Display for Call {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.times != Cost::constant(1.0) {
            write!(out, "({}) * ", self.times)?;
        }
        let sizes: Vec<_> = self.sizes.iter().map(Cost::to_string).collect();
        write!(out, "{}({})", self.name, sizes.join(", "))
    }
}

impl fmt::Display for Formula {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        out.write_str(&self.text)
    }
}

impl FromStr for Formula {
    type Err = ParseError;

    fn from_str(text: &str) -> Result<Self, ParseError> {
        let mut reader = Reader::new(text, &|_| None);
        let formula = Self::read(&mut reader)?;
        reader.end("`+`, `-`, `*`, `^` or the end")?;
        Ok(formula)
    }
}
