//! What no way to solve a problem can do.

use landaulet_core::{Call, Formula, Order, Rule, RuleError};
use serde::Deserialize;

use crate::Failure;
#[cfg(test)]
use crate::advice::way::Way;

/// What no way to solve a problem can do, as the file has it.
#[derive(Clone, Deserialize)]
pub(super) struct Limit {
    /// The cost that none grows more slowly than.
    cost: String,
    /// On which inputs, if not on some of every kind.
    #[serde(rename = "if")]
    only_if: Option<String>,
    #[serde(flatten)]
    holds: Holds,
    /// Where it is shown, if it takes more than a look.
    source: Option<String>,
}

/// How far a [`Limit`] holds.
#[derive(Clone, PartialEq, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Holds {
    /// Of any way, which on some inputs has to do this: `read every element`.
    Must(String),
    /// It is proved of all that go by this alone.
    By(String),
    /// Of any way, but for factors below every power, unless something widely believed is false.
    Unless(String),
}

/// Another problem that is solved with little more than one call of this one, so that none can do
/// for this what none can for that.
#[derive(Deserialize)]
pub(super) struct Gives {
    /// It with its sizes, given those of this one: `sort(k)`.
    problem: String,
    /// How to solve it so.
    how: String,
    /// Where that is shown, if it takes more than a look.
    source: Option<String>,
}

/// A [`Limit`] of a problem, be it known of that or of one that it gives.
#[derive(Clone)]
pub(crate) struct Least {
    limit: Limit,
    /// The cost in the sizes of the problem.
    cost: Formula,
    /// What the problem that the limit is known of is, and how it is solved, if it is another.
    given: Option<Given>,
}

#[derive(Clone)]
struct Given {
    means: String,
    /// The first is done with the problem at hand.
    steps: Vec<String>,
    sources: Vec<String>,
}

impl Gives {
    /// The other problem.
    pub(super) fn call(&self) -> Result<Call, Failure> {
        let problem: Formula = self.problem.parse()?;
        let call = problem.only_call().cloned();
        Ok(call.ok_or_else(|| RuleError::NotCalls(self.problem.clone()))?)
    }
}

impl Least {
    pub(super) fn own(limit: &Limit) -> Result<Self, Failure> {
        Ok(Self {
            cost: limit.cost.parse()?,
            limit: limit.clone(),
            given: None,
        })
    }

    /// The same of a problem that gives the one that this is of: `sort(n)`, which means that. None
    /// for what has to be read or written, which each problem says of its own.
    pub(super) fn through(
        self,
        gives: &Gives,
        problem: &str,
        means: &str,
    ) -> Result<Option<Self>, Failure> {
        if let Holds::Must(_) = self.limit.holds {
            return Ok(None);
        }
        let rule = Rule::read(problem, &self.cost.to_string())?;
        let Some(cost) = rule.instead_of(&gives.call()?)? else {
            return Ok(None);
        };
        let mut given = self.given.unwrap_or_else(|| Given {
            means: means.to_owned(),
            steps: Vec::new(),
            sources: Vec::new(),
        });
        given.steps.insert(0, gives.how.clone());
        given.sources.extend(gives.source.clone());
        Ok(Some(Self {
            cost,
            given: Some(given),
            ..self
        }))
    }

    pub(super) fn order(&self) -> Order {
        self.cost.own_order()
    }

    /// Whether another says the same, for whatever reason.
    pub(super) fn is_as(&self, other: &Self) -> bool {
        self.limit.holds == other.limit.holds && self.order() == other.order()
    }

    /// For a person.
    pub(crate) fn told(&self) -> String {
        let (order, only_if) = (self.order(), self.limit.only_if.as_ref());
        let only_if = only_if.map_or_else(String::new, |it| format!(", if {it}"));
        let least = match &self.limit.holds {
            Holds::Must(what) => format!(
                "no way grows more slowly than {order}{only_if}, as on some inputs it has to {what}"
            ),
            Holds::By(means) => {
                format!("no way by {means} grows more slowly than {order}{only_if}")
            }
            Holds::Unless(belief) => format!(
                "no way is faster than {order} by a power of n{only_if}, unless {belief} is false"
            ),
        };
        let given = self.given.as_ref().map(Given::told).unwrap_or_default();
        let sources = self.given.iter().flat_map(|it| &it.sources);
        let sources: Vec<_> = sources.chain(&self.limit.source).cloned().collect();
        let see = match sources.as_slice() {
            [] => String::new(),
            sources => format!(": see {}", sources.join(" and ")),
        };
        format!("{least}{given}{see}")
    }

    /// Whether a way is known to be bound by it. One on what some ways go by does not bind others: to
    /// hash is not to compare.
    #[cfg(test)]
    pub(super) const fn binds(&self, way: &Way) -> bool {
        match self.limit.holds {
            Holds::Must(_) => true,
            Holds::By(_) => false,
            Holds::Unless(_) => way.only_if.is_none(),
        }
    }

    #[cfg(test)]
    pub(super) fn cost(&self) -> String {
        self.cost.to_string()
    }

    /// Whether it is said where it is shown, unless that takes no more than a look.
    #[cfg(test)]
    pub(super) fn is_shown(&self) -> bool {
        matches!(self.limit.holds, Holds::Must(_)) || self.limit.source.is_some()
    }
}

impl Given {
    fn told(&self) -> String {
        let (means, steps) = (&self.means, self.steps.join("; then "));
        format!(", as what solves this also {means} ({steps})")
    }
}
