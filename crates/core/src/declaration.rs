//! What a function says it costs.

use std::cell::RefCell;
use std::collections::BTreeMap;

use crate::cost::Cost;
use crate::formula::{Call, ExpandError, Formula, ParseError};
use crate::monomial::Sizes;
use crate::parse::Parser;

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

/// Whether the bound itself is still within a range.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum Reach {
    Included,
    Excluded,
}

/// Where a part of the range of a size ends.
#[derive(Clone, Debug, PartialEq)]
pub struct End {
    size: String,
    bound: f64,
    reach: Reach,
}

impl End {
    pub(crate) fn new(size: &str, bound: f64, reach: Reach) -> Self {
        Self {
            size: size.to_owned(),
            bound,
            reach,
        }
    }

    /// The name of the size.
    #[must_use]
    pub fn size(&self) -> &str {
        &self.size
    }

    /// The largest whole number within the part, and the one after it.
    #[must_use]
    pub fn both_sides(&self) -> [f64; 2] {
        let last = match self.reach {
            Reach::Included => self.bound.floor(),
            Reach::Excluded => self.bound.ceil() - 1.0,
        };
        [last, last + 1.0]
    }

    fn has(&self, sizes: &Sizes) -> bool {
        sizes.get(&self.size).is_some_and(|size| match self.reach {
            Reach::Included => size <= self.bound,
            Reach::Excluded => size < self.bound,
        })
    }

    /// The largest input of the part, as far as this end says it.
    fn largest(&self) -> Sizes {
        let [last, _] = self.both_sides();
        [(self.size.as_str(), last)].into_iter().collect()
    }
}

/// A formula that may change with the size of the input, as where a structure changes how it
/// stores its data.
#[derive(Clone, Debug, PartialEq)]
pub struct Ranged {
    before: Vec<(End, Formula)>,
    last: Formula,
}

impl Ranged {
    pub(crate) fn new(before: Vec<(End, Formula)>, last: Formula) -> Self {
        Self { before, last }
    }

    /// The formula for large inputs, which says how the cost grows.
    #[must_use]
    pub fn last(&self) -> &Formula {
        &self.last
    }

    /// The formulas, that for large inputs last.
    pub fn formulas(&self) -> impl Iterator<Item = &Formula> {
        self.before
            .iter()
            .map(|(_, formula)| formula)
            .chain([&self.last])
    }

    /// Where all the parts but the last end.
    pub fn ends(&self) -> impl Iterator<Item = &End> {
        self.before.iter().map(|(end, _)| end)
    }

    /// Which of the [`formulas`](Self::formulas) holds for an input.
    #[must_use]
    pub fn part_of(&self, sizes: &Sizes) -> usize {
        let part = self.ends().position(|end| end.has(sizes));
        part.unwrap_or(self.before.len())
    }

    /// The formula of a part, and the largest input of it: nothing is known of that of the last.
    fn part(&self, part: usize) -> (&Formula, Sizes) {
        match self.before.get(part) {
            Some((end, formula)) => (formula, end.largest()),
            None => (&self.last, Sizes::default()),
        }
    }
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

/// What a function says it costs.
#[derive(Clone, Debug, PartialEq)]
pub struct Declaration {
    name: String,
    mean: Mean,
    average: Ranged,
    worst: Worst,
    amortized: Option<Ranged>,
    limits: Limits,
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

impl Declaration {
    /// Reads what the function `name` declares: `if d <= INLINE_MAX { d } else { 1 }, worst: d`.
    ///
    /// The first item is the average cost. `expected` in its place is the mean over the function's
    /// own random choices, and both may be left out where `amortized` says it. `worst` is left out where it grows as the average does, and `worst: ?` says that nobody
    /// knows. `amortized` is what each call costs at most when many are made in a row.
    /// `constants` gives the value of a name in capitals or with `::`. `max`, `half` and `fixed`
    /// are [`Limits`].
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
        let mut parser = Parser::new(text, constants);
        let (mut mean, mut worst, mut amortized) = (None, None, None);
        let mut limits = Limits::default();
        let mut first = true;
        while first || !parser.is_done() {
            let other = parser
                .expected("`average`, `expected`, `amortized`, `worst`, `max`, `half` or `fixed`");
            match parser.label() {
                None if first => mean = Some((Mean::Average, parser.ranged()?)),
                Some("average") => put(&mut mean, (Mean::Average, parser.ranged()?), "average")?,
                Some("expected") => put(&mut mean, (Mean::Expected, parser.ranged()?), "average")?,
                Some("worst") if parser.eat("?") => put(&mut worst, Worst::Unknown, "worst")?,
                Some("worst") => put(&mut worst, Worst::Like(parser.ranged()?), "worst")?,
                Some("amortized") => put(&mut amortized, parser.ranged()?, "amortized")?,
                Some("max") => put(&mut limits.max, parser.number()?, "max")?,
                Some("half") => put(&mut limits.half, parser.number()?, "half")?,
                Some("fixed") => put(&mut limits.fixed, parser.number()?, "fixed")?,
                _ => return Err(other),
            }
            first = false;
            if !parser.eat(",") {
                parser.end("`+`, `-`, `*`, `^`, `,` or the end")?;
            }
        }
        let mean = mean.or_else(|| Some((Mean::Average, amortized.clone()?)));
        let (mean, average) =
            mean.ok_or_else(|| Parser::new(text, constants).expected("the average cost"))?;
        let declaration = Self {
            name: name.to_owned(),
            mean,
            average,
            worst: worst.unwrap_or(Worst::AsAverage),
            amortized,
            limits,
            sizes: Vec::new(),
        };
        let mut named = Vec::new();
        for ranged in declaration.costs() {
            named.extend(ranged.ends().map(|end| end.size().to_owned()));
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

    fn costs(&self) -> impl Iterator<Item = &Ranged> {
        let worst = match &self.worst {
            Worst::Like(cost) => Some(cost),
            Worst::AsAverage | Worst::Unknown => None,
        };
        [Some(&self.average), worst, self.amortized.as_ref()]
            .into_iter()
            .flatten()
    }

    /// The names of the sizes in the order in which the declaration first names them, the average
    /// cost first, and then the others. A call gives them in this order.
    #[must_use]
    pub fn sizes(&self) -> &[String] {
        &self.sizes
    }

    /// The functions called in any case and on any input, by name.
    pub fn calls(&self) -> impl Iterator<Item = &str> {
        let calls = self
            .costs()
            .flat_map(Ranged::formulas)
            .flat_map(Formula::calls);
        calls.map(Call::name)
    }

    /// Whether a call made so often is charged what each of many calls costs, in place of the
    /// worst that a single one can.
    #[must_use]
    pub fn amortizes(&self, call: &Call) -> bool {
        self.amortized.is_some() && !call.times().order().is_within(&Cost::default().order())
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
        let (formula, _) = cost.part(cost.part_of(&given));
        within.push(&callee.name);
        let cost = expand(formula, &given, case, find, within);
        within.pop();
        callee.at_call(call, &cost?)
    })
}
