//! What is proved of functions for every input, next to what is measured for some.

mod claims;

use std::collections::BTreeMap;
use std::path::Path;

use landaulet_core::{Cost, Formula, Order};

use crate::Failure;
use crate::finding::versions::Version;
use crate::measured::asked::Program;
use claims::{Answer, Claims};

/// What is known of one function.
#[derive(Debug, PartialEq)]
pub(crate) struct Proof {
    pub(crate) name: String,
    pub(crate) stands: Stands,
    /// The orders that it is measured to grow as. Empty if it was not measured.
    pub(crate) measured: Vec<Order>,
}

/// How far a proof got.
#[derive(Debug, PartialEq)]
pub(crate) enum Stands {
    /// It takes at most so many steps, for every input.
    Proved(Cost, Closeness),
    /// It never ends for this input.
    Endless(String),
    /// The bounds looked for, with why each was not found.
    Unproved(BTreeMap<String, String>),
    Unsupported(String),
}

/// How what is measured stands to what is proved.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Closeness {
    Unmeasured,
    /// Some input does cost as much as the bound allows, but for a factor.
    Same,
    /// The bound allows more: an input may cost more than those measured, or a lower bound may hold.
    Slower,
    /// It costs more than its steps tell: what is done in one of them grows too.
    Faster,
    Untold,
}

/// Asks the prover about the functions in a source.
pub(crate) fn prove(
    prover: &Program,
    source: &Path,
    only: Option<&str>,
    report: Option<&Version>,
) -> Result<Vec<Proof>, Failure> {
    let measured = report.map(Version::measured).unwrap_or_default();
    let written = |orders: &Vec<Order>| {
        let orders = orders.iter().map(|order| Cost::from(order).to_string());
        orders.collect()
    };
    let claims = Claims::new(
        &source.to_string_lossy(),
        only,
        measured
            .iter()
            .map(|(name, it)| (name.clone(), written(it))),
    );
    let answers: BTreeMap<String, Answer> = prover.ask(&claims)?;
    if answers.is_empty() {
        let what = only.unwrap_or("any function");
        return Err(format!("{}: does not have {what}", source.display()).into());
    }
    let answers = answers.into_iter();
    answers
        .map(|(name, answer)| {
            let measured = orders_of(&name, &measured);
            let stands = Stands::new(&name, answer, &measured)?;
            Ok(Proof {
                name,
                stands,
                measured,
            })
        })
        .collect()
}

/// A driver names a function without the modules that it is in, as in `sort` for `lists::sort`.
fn orders_of(name: &str, measured: &BTreeMap<String, Vec<Order>>) -> Vec<Order> {
    let last = name.rsplit("::").next().unwrap_or(name);
    let found = measured.get(name).or_else(|| measured.get(last));
    found.cloned().unwrap_or_default()
}

impl Stands {
    fn new(name: &str, answer: Answer, measured: &[Order]) -> Result<Self, Failure> {
        Ok(match answer {
            Answer::Proved { bound } => {
                let read = bound.parse::<Formula>();
                let bound = read.map_err(|error| format!("the bound of {name}: {error}"))?;
                let close = Closeness::new(&bound.own_order(), measured);
                Self::Proved(bound.own().clone(), close)
            }
            Answer::Endless { input } => Self::Endless(input),
            Answer::Unproved { tried } => Self::Unproved(tried),
            Answer::Unsupported { why } => Self::Unsupported(why),
        })
    }
}

impl Closeness {
    fn new(proved: &Order, measured: &[Order]) -> Self {
        let each =
            measured.iter().map(
                |order| match (order.is_within(proved), proved.is_within(order)) {
                    (true, true) => Self::Same,
                    (true, false) => Self::Slower,
                    (false, true) => Self::Faster,
                    (false, false) => Self::Untold,
                },
            );
        let agree = |one: Self, other| if one == other { one } else { Self::Untold };
        each.reduce(agree).unwrap_or(Self::Unmeasured)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn order(formula: &str) -> Order {
        formula.parse::<Formula>().unwrap().own_order()
    }

    #[test]
    fn what_is_measured_is_set_against_the_bound() {
        let close = |measured: &[&str]| {
            let measured: Vec<_> = measured.iter().map(|it| order(it)).collect();
            Closeness::new(&order("-8 * log2(n) + 6 * n * log2(n) + 1"), &measured)
        };
        assert_eq!(close(&[]), Closeness::Unmeasured);
        assert_eq!(close(&["n * log2(n)"]), Closeness::Same);
        assert_eq!(close(&["n", "1"]), Closeness::Slower);
        assert_eq!(close(&["n^2"]), Closeness::Faster);
        assert_eq!(close(&["m"]), Closeness::Untold);
        assert_eq!(close(&["n", "n^2"]), Closeness::Untold);
    }

    #[test]
    fn a_function_is_found_without_its_modules() {
        let measured = BTreeMap::from([("sort".to_owned(), vec![order("n")])]);
        assert_eq!(orders_of("lists::sort", &measured), [order("n")]);
        assert_eq!(orders_of("lists::sorted", &measured), []);
    }
}
