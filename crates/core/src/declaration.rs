//! What a function says it costs.

use std::collections::BTreeMap;

use crate::cost::Cost;
use crate::formula::{Call, ExpandError, Formula, ParseError};

/// Which of a function's costs is meant.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Case {
    /// Over the inputs that the function usually meets.
    Average,
    /// For the dearest input of a size.
    Worst,
}

/// What is declared of the dearest input.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub enum Worst {
    /// It grows as the average does, with every function called at its own worst.
    AsAverage,
    /// Nobody knows.
    Unknown,
    /// It grows like this.
    Like(Formula),
}

/// What a function says it costs.
#[derive(Clone, Debug, PartialEq)]
pub struct Declaration {
    name: String,
    average: Formula,
    worst: Worst,
    amortized: Option<Formula>,
    /// Sizes of the input that no formula names.
    others: Vec<String>,
}

/// One of the formulas declared cannot be read.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
#[error("the {part} cost of `{name}`: {error}")]
pub struct DeclarationError {
    name: String,
    part: &'static str,
    error: ParseError,
}

impl Declaration {
    /// Reads the formulas a function declares.
    ///
    /// Without `worst`, the worst cost grows as the average does; `"unknown"` says that nobody
    /// knows. `amortized` is what each call costs at most when many are made in a row.
    ///
    /// # Errors
    ///
    /// When one of the formulas cannot be read.
    pub fn new(
        name: &str,
        average: &str,
        worst: Option<&str>,
        amortized: Option<&str>,
    ) -> Result<Self, DeclarationError> {
        let read = |part, text: &str| {
            text.parse::<Formula>().map_err(|error| DeclarationError {
                name: name.to_owned(),
                part,
                error,
            })
        };
        Ok(Self {
            name: name.to_owned(),
            average: read("average", average)?,
            worst: match worst {
                None => Worst::AsAverage,
                Some("unknown") => Worst::Unknown,
                Some(worst) => Worst::Like(read("worst", worst)?),
            },
            amortized: amortized.map(|each| read("amortized", each)).transpose()?,
            others: Vec::new(),
        })
    }

    /// The declaration of a function whose input has the sizes given. Those that no formula names,
    /// as the cost does not grow with them, come last in a call.
    #[must_use]
    pub fn on<'a>(mut self, sizes: impl IntoIterator<Item = &'a str>) -> Self {
        for size in sizes {
            if !self.sizes().iter().any(|known| known == size) {
                self.others.push(size.to_owned());
            }
        }
        self
    }

    /// The function's name.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// What it declares of the dearest input.
    #[must_use]
    pub fn worst(&self) -> &Worst {
        &self.worst
    }

    /// The formula declared for a case, if one is known.
    #[must_use]
    pub fn formula(&self, case: Case) -> Option<&Formula> {
        match (case, &self.worst) {
            (Case::Average, _) | (Case::Worst, Worst::AsAverage) => Some(&self.average),
            (Case::Worst, Worst::Like(formula)) => Some(formula),
            (Case::Worst, Worst::Unknown) => None,
        }
    }

    /// The names of the sizes in the order in which the formulas first name them, the average
    /// first, and then the others. A call gives them in this order.
    #[must_use]
    pub fn sizes(&self) -> Vec<String> {
        let worst = match &self.worst {
            Worst::Like(formula) => Some(formula),
            Worst::AsAverage | Worst::Unknown => None,
        };
        let formulas = [Some(&self.average), worst, self.amortized.as_ref()];
        let mut names = Vec::new();
        let named = formulas.into_iter().flatten().flat_map(Formula::sizes);
        for name in named.chain(self.others.iter().cloned()) {
            if !names.contains(&name) {
                names.push(name);
            }
        }
        names
    }

    /// The functions called in either case, by name.
    pub fn calls(&self) -> impl Iterator<Item = &str> {
        let worst = match &self.worst {
            Worst::Like(formula) => Some(formula),
            Worst::AsAverage | Worst::Unknown => None,
        };
        let formulas = [Some(&self.average), worst].into_iter().flatten();
        formulas.flat_map(Formula::calls).map(Call::name)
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
            .sizes()
            .into_iter()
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

    /// The cost declared, with every function called filled in from what it declares itself.
    ///
    /// Its coefficients mean nothing; its [`order`](Cost::order) does.
    ///
    /// # Errors
    ///
    /// When it, or a function it calls, declares no cost for the case, or calls itself.
    pub fn expand<'a>(
        &'a self,
        case: Case,
        find: &dyn Fn(&str) -> Option<&'a Self>,
    ) -> Result<Cost, ExpandError> {
        let formula = self.formula(case);
        self.expand_formula(formula, case, find, &mut vec![self.name.as_str()])
    }

    fn expand_formula<'a>(
        &'a self,
        formula: Option<&'a Formula>,
        case: Case,
        find: &dyn Fn(&str) -> Option<&'a Self>,
        within: &mut Vec<&'a str>,
    ) -> Result<Cost, ExpandError> {
        let unknown = |name: &str| ExpandError::Unknown(name.to_owned());
        let formula = formula.ok_or_else(|| unknown(&self.name))?;
        formula.expand(|call| {
            let callee = find(call.name()).ok_or_else(|| unknown(call.name()))?;
            if within.contains(&callee.name.as_str()) {
                return Err(unknown(call.name()));
            }
            let amortized = callee.amortized.as_ref().filter(|_| callee.amortizes(call));
            let formula = match case {
                Case::Average => callee.formula(case),
                Case::Worst => amortized.or(callee.formula(case)),
            };
            within.push(&callee.name);
            let cost = callee.expand_formula(formula, case, find, within);
            within.pop();
            callee.at_call(call, &cost?)
        })
    }
}
