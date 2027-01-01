//! What a function says it costs.
//!
//! It is written like this:
//!
//! ```text
//! declaration = item { "," item } [ "," ]
//! item    = ranged                                  the average cost, only as the first item
//!         | ( "average" | "expected" | "amortized" ) ":" ranged
//!         | "worst" ":" ( ranged | "?" )
//!         | ( "max" | "half" | "fixed" ) ":" number
//!         | "every" "(" number ")" ":" sum          what is added once in so many calls
//!         | "solves" ":" name "(" [ sum { "," sum } ] ")"     the problem, by a known name
//!         | "keep" "(" name ")" ":" text            why it calls that function all the same
//!         | "constant_time" ":" name                an input that what it does must not depend on
//! ranged  = sum
//!         | "if" name when "{" sum "}" "else" ( ranged | "{" sum "}" )
//! when    = ( "<=" | "<" ) number
//!         | "%" number ( "==" | "!=" ) number       the remainder of the size
//! sum     = [ "-" ] product { ( "+" | "-" ) product }
//! product = power { "*" power }
//! power   = atom [ "^" whole number ]
//! atom    = number | "(" sum ")" | "log" "(" sum ")" | "sqrt" "(" sum ")"
//!         | name "(" [ sum { "," sum } ] ")"        a function called
//!         | name                                    a size
//! text    = '"' any characters, with a backslash before each '"' and backslash '"'
//! number  = digits [ "." digits ] | constant
//! constant = a name with "::", or whose part after the last "." is in capitals
//! name    = letters, digits, "_", "." and "::", not starting with a digit
//! ```
//!
//! `log` is to the base 2; `log2` says the same.

use std::cell::RefCell;
use std::collections::BTreeMap;

use super::every::Every;
use super::formula::{Call, ExpandError, Formula};
use super::metric::Metric;
use super::ranged::Ranged;
use super::reader::{ParseError, Reader};
use crate::cost::Cost;
use crate::sizes::Sizes;

/// Which of a function's costs is meant.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Case {
    /// Over the inputs that the function usually meets.
    Average,
    /// For the dearest input of a size.
    Worst,
    /// For each of many calls made in a row, each on what the one before left.
    Amortized,
}

/// What a mean cost is the mean over.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Mean {
    /// Over the inputs, on some assumption of which are usual.
    Average,
    /// Over the random choices that the function makes itself, whatever the input.
    Expected,
}

/// What is declared of the dearest input.
#[derive(Clone, Debug, PartialEq)]
enum Worst {
    /// It grows as the average does, with every function called at its own worst.
    AsAverage,
    /// Nobody knows.
    Unknown,
    /// It grows like this.
    Like(Ranged),
}

/// Numbers that a function promises to stay below, whatever machine they are counted on.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Limits {
    max: Option<f64>,
    half: Option<f64>,
    fixed: Option<f64>,
}

impl Limits {
    /// The most that a call costs, on average or in a row.
    #[must_use]
    pub fn max(&self) -> Option<f64> {
        self.max
    }

    /// The greatest [`half`](Cost::half) of its average cost.
    #[must_use]
    pub fn half(&self) -> Option<f64> {
        self.half
    }

    /// The greatest fixed part of its average cost.
    #[must_use]
    pub fn fixed(&self) -> Option<f64> {
        self.fixed
    }
}

/// The problem that a function solves, as if it were a function called: `convex_hull(n)`.
#[derive(Clone, Debug, PartialEq)]
pub enum Problem {
    /// It says so.
    Said(Call),
    /// Its own name may be that of a problem.
    Named(Call),
}

/// A function that is called on purpose, though another way is known to cost less.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Kept {
    callee: String,
    reason: String,
}

impl Kept {
    /// Reads `(slice::contains): "never more than 16"`.
    fn read(from: &mut Reader<'_>) -> Result<Self, ParseError> {
        from.need("(", "`(`")?;
        let callee = from.name().to_owned();
        from.need(")", "`)`")?;
        from.need(":", "`:`")?;
        let reason = from.quoted()?;
        if reason.trim().is_empty() {
            return Err(ParseError::NoReason(callee));
        }
        Ok(Self { callee, reason })
    }

    /// The function's name.
    #[must_use]
    pub fn callee(&self) -> &str {
        &self.callee
    }

    /// Why it is called.
    #[must_use]
    pub fn reason(&self) -> &str {
        &self.reason
    }
}

/// What a function says it costs.
#[derive(Clone, Debug, PartialEq)]
pub struct Declaration {
    name: String,
    mean: Mean,
    average: Ranged,
    worst: Worst,
    amortized: Option<Ranged>,
    metrics: BTreeMap<Metric, Ranged>,
    every: Option<Every>,
    limits: Limits,
    solves: Option<Call>,
    kept: Vec<Kept>,
    secrets: Vec<String>,
    /// The sizes in the order in which a call gives them.
    sizes: Vec<String>,
}

/// A declaration cannot be read.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
#[error("the cost of `{name}`: {error}")]
pub struct DeclarationError {
    name: String,
    error: ParseError,
}

/// Puts an item of a declaration in its place.
fn put<T>(place: &mut Option<T>, item: T, name: &str) -> Result<(), ParseError> {
    match place.replace(item) {
        None => Ok(()),
        Some(_) => Err(ParseError::Twice(name.to_owned())),
    }
}

/// Puts a named metric item into `metrics`, or returns `other` if `label` is not a metric name.
fn put_metric(
    metrics: &mut BTreeMap<Metric, Ranged>,
    label: Option<&str>,
    reader: &mut Reader<'_>,
    other: ParseError,
) -> Result<(), ParseError> {
    let Some(metric) = label.and_then(Metric::parse) else {
        return Err(other);
    };
    let cost = Ranged::read(reader)?;
    let key = metric.as_str().to_owned();
    match metrics.insert(metric, cost) {
        None => Ok(()),
        Some(_) => Err(ParseError::Twice(key)),
    }
}

/// Reads `(<name>): <cost>` after the `metric` keyword for built-in or custom domain metrics.
fn put_custom_metric(
    metrics: &mut BTreeMap<Metric, Ranged>,
    from: &mut Reader<'_>,
) -> Result<(), ParseError> {
    from.need("(", "`(`")?;
    let name = from.name().to_owned();
    let metric =
        Metric::parse_custom(&name).ok_or_else(|| from.expected("a lowercase metric name"))?;
    from.need(")", "`)`")?;
    from.need(":", "`:`")?;
    let cost = Ranged::read(from)?;
    let key = metric.as_str().to_owned();
    match metrics.insert(metric, cost) {
        None => Ok(()),
        Some(_) => Err(ParseError::Twice(key)),
    }
}

impl Declaration {
    /// Reads what the function `name` declares: `if d <= INLINE_MAX { d } else { 1 }, worst: d`.
    ///
    /// The first item is the average cost. `expected` in its place is the mean over the function's
    /// own random choices, and both may be left out where `amortized` says it. `worst` is left out where it grows as the average does, and `worst: ?` says that nobody
    /// knows. `amortized` is what each call costs at most when many are made in a row.
    /// `constants` gives the value of a name in capitals or with `::`. `max`, `half` and `fixed`
    /// are [`Limits`]. `every(TAIL): merge(LEAF)` is what one in so many calls costs more than the
    /// others. Its share of that is added to the average cost, and all of it to that is the worst, if
    /// no other is given. `solves: convex_hull(n)` names the problem that it solves. `keep(find): "..."` says why it calls `find` though something else would
    /// cost less. `constant_time: key` says that nothing it does may depend on what the input `key`
    /// holds, and may be said of several.
    ///
    /// # Errors
    ///
    /// When the text is no declaration, or has a constant without a value.
    pub fn read(
        name: &str,
        text: &str,
        constants: &dyn Fn(&str) -> Option<f64>,
    ) -> Result<Self, DeclarationError> {
        Self::parse(name, text, constants).map_err(|error| DeclarationError {
            name: name.to_owned(),
            error,
        })
    }

    /// The names of the constants in a declaration.
    ///
    /// # Errors
    ///
    /// When the text is no declaration.
    pub fn constants(name: &str, text: &str) -> Result<Vec<String>, DeclarationError> {
        let found = RefCell::new(Vec::new());
        Self::read(name, text, &|constant| {
            let mut found = found.borrow_mut();
            if !found.iter().any(|known| known == constant) {
                found.push(constant.to_owned());
            }
            Some(1.0)
        })?;
        Ok(found.into_inner())
    }

    fn parse(
        name: &str,
        text: &str,
        constants: &dyn Fn(&str) -> Option<f64>,
    ) -> Result<Self, ParseError> {
        let mut reader = Reader::new(text, constants);
        let (mut mean, mut worst, mut amortized) = (None, None, None);
        let mut metrics = BTreeMap::new();
        let mut limits = Limits::default();
        let mut kept = Vec::new();
        let mut secrets = Vec::new();
        let (mut solves, mut every) = (None, None);
        let mut first = true;
        while first || !reader.is_done() {
            let other = reader.expected(
                "`average`, `expected`, `amortized`, `worst`, `max`, `half`, `fixed`, \
                 `every`, `solves`, `keep`, `constant_time`, or a metric name",
            );
            match reader.label() {
                None if !first && reader.eat_word("keep") => kept.push(Kept::read(&mut reader)?),
                None if !first && reader.eat_word("every") => {
                    put(&mut every, Every::read(&mut reader)?, "every")?;
                }
                None if !first && reader.eat_word("metric") => {
                    put_custom_metric(&mut metrics, &mut reader)?;
                }
                None if first => mean = Some((Mean::Average, Ranged::read(&mut reader)?)),
                Some("average") => put(
                    &mut mean,
                    (Mean::Average, Ranged::read(&mut reader)?),
                    "average",
                )?,
                Some("expected") => put(
                    &mut mean,
                    (Mean::Expected, Ranged::read(&mut reader)?),
                    "average",
                )?,
                Some("worst") if reader.eat("?") => put(&mut worst, Worst::Unknown, "worst")?,
                Some("worst") => put(&mut worst, Worst::Like(Ranged::read(&mut reader)?), "worst")?,
                Some("amortized") => put(&mut amortized, Ranged::read(&mut reader)?, "amortized")?,
                Some("max") => put(&mut limits.max, reader.number()?, "max")?,
                Some("half") => put(&mut limits.half, reader.number()?, "half")?,
                Some("solves") => put(&mut solves, problem(&mut reader)?, "solves")?,
                Some("constant_time") => secrets.push(secret(&mut reader)?),
                Some("fixed") => put(&mut limits.fixed, reader.number()?, "fixed")?,
                label => put_metric(&mut metrics, label, &mut reader, other)?,
            }
            first = false;
            if !reader.eat(",") {
                reader.end("`+`, `-`, `*`, `^`, `,` or the end")?;
            }
        }
        let mean = mean.or_else(|| Some((Mean::Average, amortized.clone()?)));
        let (mean, average) =
            mean.ok_or_else(|| Reader::new(text, constants).expected("the average cost"))?;
        let average = match &every {
            Some(every) => {
                let with = |share| average.plus(share, every.extra());
                worst.get_or_insert_with(|| Worst::Like(with(1.0)));
                let average = with(every.calls().recip());
                amortized.get_or_insert_with(|| average.clone());
                average
            }
            None => average,
        };
        let declaration = Self {
            name: name.to_owned(),
            mean,
            average,
            worst: worst.unwrap_or(Worst::AsAverage),
            amortized,
            metrics,
            every,
            limits,
            solves,
            kept,
            secrets,
            sizes: Vec::new(),
        };
        let mut named = Vec::new();
        for ranged in declaration.costs() {
            named.extend(ranged.told_by().map(str::to_owned));
            named.extend(ranged.formulas().flat_map(Formula::sizes));
        }
        Ok(declaration.on(named.iter().map(String::as_str)))
    }

    /// The declaration of a function whose input has the sizes given. Those that no formula names,
    /// as the cost does not grow with them, come last in a call.
    #[must_use]
    pub fn on<'a>(mut self, sizes: impl IntoIterator<Item = &'a str>) -> Self {
        for size in sizes {
            if !self.sizes.iter().any(|known| known == size) {
                self.sizes.push(size.to_owned());
            }
        }
        self
    }

    /// The function's name.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// What its average cost is the mean over.
    #[must_use]
    pub fn mean(&self) -> Mean {
        self.mean
    }

    /// The numbers that it promises to stay below.
    #[must_use]
    pub fn limits(&self) -> Limits {
        self.limits
    }

    /// The problem that it solves.
    #[must_use]
    pub fn problem(&self) -> Problem {
        if let Some(call) = &self.solves {
            return Problem::Said(call.clone());
        }
        let name = self.name.rsplit(['.', ':']).next().unwrap_or_default();
        let sizes = self.sizes.iter().map(|size| Cost::size(size));
        Problem::Named(Call::new(name, sizes.collect()))
    }

    /// A problem that it may solve, with its own sizes in every order: which is which is not known.
    /// The first has them as the declaration does.
    #[must_use]
    pub fn solving(&self, problem: &str) -> Vec<Call> {
        let sizes = self.sizes.iter().map(|size| Cost::size(size)).collect();
        let orders = orders(sizes).into_iter();
        orders.map(|sizes| Call::new(problem, sizes)).collect()
    }

    /// The functions that it calls on purpose: those among the ones given, for which something
    /// would cost less, and the rest, whose reason is no longer needed.
    #[must_use]
    pub fn kept_among(&self, dear: &[&str]) -> (Vec<Kept>, Vec<Kept>) {
        let kept = self.kept.iter().cloned();
        kept.partition(|kept| dear.contains(&kept.callee()))
    }

    /// The inputs that it keeps secret: what it does must not depend on what they hold.
    #[must_use]
    pub fn secrets(&self) -> &[String] {
        &self.secrets
    }

    /// The cost declared for a case, if one is known. Without one for calls in a row, each of them
    /// costs what a call does on average.
    #[must_use]
    pub fn cost(&self, case: Case) -> Option<&Ranged> {
        match (case, &self.worst) {
            (Case::Amortized, _) => Some(self.amortized.as_ref().unwrap_or(&self.average)),
            (Case::Average, _) | (Case::Worst, Worst::AsAverage) => Some(&self.average),
            (Case::Worst, Worst::Like(cost)) => Some(cost),
            (Case::Worst, Worst::Unknown) => None,
        }
    }

    /// The cost declared for a named metric, if any.
    #[must_use]
    pub fn metric(&self, metric: &Metric) -> Option<&Ranged> {
        self.metrics.get(metric)
    }

    /// All named metrics declared for this function.
    pub fn metrics(&self) -> impl Iterator<Item = (&Metric, &Ranged)> {
        self.metrics.iter()
    }

    /// Expands a part of the cost declared for `metric`.
    ///
    /// # Errors
    ///
    /// When the metric is not declared or calls a function whose cost cannot be expanded.
    pub fn expand_metric<'a>(
        &'a self,
        metric: &Metric,
        part: usize,
        find: &dyn Fn(&str) -> Option<&'a Self>,
    ) -> Result<Cost, ExpandError> {
        let cost = self.metric(metric).ok_or_else(|| unknown(&self.name))?;
        let (formula, largest) = cost.part(part);
        expand(
            formula,
            &largest,
            Case::Average,
            find,
            &mut vec![&self.name],
        )
    }

    fn costs(&self) -> impl Iterator<Item = &Ranged> {
        let worst = match &self.worst {
            Worst::Like(cost) => Some(cost),
            Worst::AsAverage | Worst::Unknown => None,
        };
        [Some(&self.average), worst, self.amortized.as_ref()]
            .into_iter()
            .flatten()
            .chain(self.metrics.values())
    }

    /// The names of the sizes in the order in which the declaration first names them, the average
    /// cost first, and then the others. A call gives them in this order.
    #[must_use]
    pub fn sizes(&self) -> &[String] {
        &self.sizes
    }

    /// The functions called in any case and on any input, by name.
    pub fn calls(&self) -> impl Iterator<Item = &str> {
        let formulas = self.costs().flat_map(Ranged::formulas);
        formulas.flat_map(Formula::callees)
    }

    /// Whether a call made so often is charged what each of many calls costs, in place of the
    /// worst that a single one can.
    #[must_use]
    pub fn amortizes(&self, call: &Call) -> bool {
        self.amortized.is_some() && call.is_repeated()
    }

    /// Every call that it makes on average and on large inputs, itself or in a function that it
    /// calls, in its own sizes.
    ///
    /// # Errors
    ///
    /// When a call leaves out a size that the function called needs, or one of them is no [`Cost`].
    pub fn reached<'a>(
        &'a self,
        find: &dyn Fn(&str) -> Option<&'a Self>,
    ) -> Result<Vec<Call>, ExpandError> {
        let mut calls = Vec::new();
        self.reach(find, &mut vec![&self.name], &mut calls)?;
        Ok(calls)
    }

    fn reach<'a>(
        &'a self,
        find: &dyn Fn(&str) -> Option<&'a Self>,
        within: &mut Vec<&'a str>,
        calls: &mut Vec<Call>,
    ) -> Result<(), ExpandError> {
        for call in self.average.calls_when_large() {
            calls.push(call.clone());
            let Some(callee) = find(call.name()).filter(|it| !within.contains(&it.name.as_str()))
            else {
                continue;
            };
            let mut inner = Vec::new();
            within.push(&callee.name);
            callee.reach(find, within, &mut inner)?;
            within.pop();
            let given = callee.sizes.iter().cloned().zip(call.sizes().to_vec());
            let given = given.collect();
            for inner in inner {
                calls.push(inner.substitute(&given)?.repeated(call.times()));
            }
        }
        Ok(())
    }

    /// What a call costs, where the function costs `cost` in its own sizes.
    ///
    /// # Errors
    ///
    /// When the call leaves out a size that `cost` depends on, or the result is no [`Cost`].
    pub fn at_call(&self, call: &Call, cost: &Cost) -> Result<Cost, ExpandError> {
        let given: BTreeMap<_, _> = self
            .sizes
            .iter()
            .cloned()
            .zip(call.sizes().to_vec())
            .collect();
        let mut needed = cost.terms().flat_map(|(term, _)| term.sizes());
        if let Some(size) = needed.find(|size| !given.contains_key(*size)) {
            return Err(ExpandError::MissingSize {
                name: self.name.clone(),
                size: size.to_owned(),
            });
        }
        Ok(cost.substitute(&given)?)
    }

    /// What is added once in a number of calls, and what that comes to with every function called
    /// filled in as in [`expand`](Self::expand). None if nothing is.
    #[must_use]
    pub fn expand_every<'a>(
        &'a self,
        find: &dyn Fn(&str) -> Option<&'a Self>,
    ) -> Option<(&'a Every, Result<Cost, ExpandError>)> {
        let every = self.every.as_ref()?;
        let (large, within) = (Sizes::default(), &mut vec![self.name.as_str()]);
        let extra = expand(every.extra(), &large, Case::Average, find, within);
        Some((every, extra))
    }

    /// A part of the cost declared for a case, with every function called filled in from what it
    /// declares itself for what it is given on the largest input of the part.
    ///
    /// Its coefficients mean nothing; its [`order`](Cost::order) does.
    ///
    /// # Errors
    ///
    /// When it, or a function it calls, declares no cost for the case, or calls itself.
    pub fn expand<'a>(
        &'a self,
        case: Case,
        part: usize,
        find: &dyn Fn(&str) -> Option<&'a Self>,
    ) -> Result<Cost, ExpandError> {
        let cost = self.cost(case).ok_or_else(|| unknown(&self.name))?;
        let (formula, largest) = cost.part(part);
        expand(formula, &largest, case, find, &mut vec![&self.name])
    }
}

/// The same in every order, first as they are.
fn orders<T: Clone>(all: Vec<T>) -> Vec<Vec<T>> {
    if all.len() < 2 {
        return vec![all];
    }
    let mut found = Vec::new();
    for at in 0..all.len() {
        let mut rest = all.clone();
        let first = rest.remove(at);
        for mut order in orders(rest) {
            order.insert(0, first.clone());
            found.push(order);
        }
    }
    found
}

/// Reads `convex_hull(n)`.
fn problem(from: &mut Reader<'_>) -> Result<Call, ParseError> {
    let (text, formula) = from.text_of(Formula::read)?;
    let call = formula.only_call().filter(|call| call.is_single());
    call.cloned()
        .ok_or_else(|| ParseError::NoProblem(text.to_owned()))
}

/// Reads `key` or `input.0`.
fn secret(from: &mut Reader<'_>) -> Result<String, ParseError> {
    let none = from.expected("the name of an input");
    let name = from.name();
    if name.is_empty() {
        return Err(none);
    }
    Ok(name.to_owned())
}

fn unknown(name: &str) -> ExpandError {
    ExpandError::Unknown(name.to_owned())
}

/// `at` is the input, as far as it is known; a size that is not is large.
fn expand<'a>(
    formula: &'a Formula,
    at: &Sizes,
    case: Case,
    find: &dyn Fn(&str) -> Option<&'a Declaration>,
    within: &mut Vec<&'a str>,
) -> Result<Cost, ExpandError> {
    formula.expand(|call| {
        let callee = find(call.name()).ok_or_else(|| unknown(call.name()))?;
        if within.contains(&callee.name.as_str()) {
            return Err(unknown(call.name()));
        }
        let case_of_call = match case {
            Case::Worst if callee.amortizes(call) => Case::Amortized,
            Case::Average | Case::Worst | Case::Amortized => case,
        };
        let cost = callee.cost(case_of_call);
        let cost = cost.ok_or_else(|| unknown(call.name()))?;
        let given = callee.sizes.iter().zip(call.sizes());
        let given = given.filter_map(|(name, size)| Some((name.clone(), size.eval(at).ok()?)));
        let given = given.collect();
        let mut sum = Cost::default();
        for formula in cost.possible(&given) {
            within.push(&callee.name);
            let cost = expand(formula, &given, case, find, within);
            within.pop();
            sum = sum.plus(&cost?);
        }
        callee.at_call(call, &sum)
    })
}
