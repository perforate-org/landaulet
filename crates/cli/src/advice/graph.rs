//! How well-known problems stand to each other: what solves one solves each that is a case of it, and
//! what no way to solve that can do, none for the wider one can.

use std::collections::BTreeSet;

use landaulet_core::{Formula, Order};
use serde::Deserialize;

use crate::Failure;
use crate::advice::way::Way;
use crate::measured::seen::Ask;

/// The problems that landaulet knows, which are the same in every language.
pub(crate) struct Graph {
    problems: Vec<Problem>,
}

/// A problem as the file has it.
#[derive(Deserialize)]
pub(crate) struct Problem {
    /// Its name with the sizes that its cost depends on: `edit_distance(m, n)`.
    #[serde(rename = "problem")]
    call: String,
    /// What it is to solve it: `sorts all suffixes`.
    pub(crate) means: String,
    /// Other names of it, or of what is solved in the same way.
    #[serde(default)]
    also: Vec<String>,
    /// The names of those that it is a case of, which have the same sizes.
    #[serde(default)]
    within: Vec<String>,
    /// The loops that ask for this, each for another of the last size, of data of the first.
    #[serde(default)]
    asks: Vec<Ask>,
    /// The best first.
    ways: Vec<Costing>,
    #[serde(default)]
    limits: Vec<Limit>,
}

/// A way with what it costs.
#[derive(Clone, Deserialize)]
pub(crate) struct Costing {
    pub(crate) cost: String,
    #[serde(flatten)]
    pub(crate) way: Way,
}

/// What no way to solve a problem can do.
#[derive(Clone, Deserialize)]
pub(crate) struct Limit {
    /// The cost that none grows more slowly than.
    cost: String,
    /// On which inputs.
    #[serde(rename = "if")]
    only_if: String,
    #[serde(flatten)]
    holds: Holds,
    /// Where it is shown.
    source: String,
}

/// How far a [`Limit`] holds.
#[derive(Clone, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Holds {
    /// It is proved of all that go by this alone.
    By(String),
    /// Of any way, but for factors below every power, unless something widely believed is false.
    Unless(String),
}

impl Graph {
    pub(crate) fn read() -> Result<Self, Failure> {
        let problems = serde_json::from_str(include_str!("../../advice/problems.json"))?;
        Ok(Self { problems })
    }

    pub(crate) fn problems(&self) -> impl Iterator<Item = &Problem> {
        self.problems.iter()
    }

    /// The problem that a loop asks for again and again.
    pub(crate) fn asked(&self, ask: Ask) -> Option<&Problem> {
        self.problems().find(|it| it.is_asked_by(ask))
    }

    /// All that a problem is a case of, the nearest first.
    fn wider(&self, problem: &Problem) -> Vec<&Problem> {
        self.reached(problem, Problem::is_case_of)
    }

    /// All the cases of a problem, the nearest first.
    fn narrower(&self, problem: &Problem) -> Vec<&Problem> {
        self.reached(problem, |from, to| to.is_case_of(from))
    }

    /// The ways to solve a problem: those known of it, the best first, and those of all that it is a
    /// case of.
    pub(crate) fn ways(&self, problem: &Problem) -> Vec<Costing> {
        let all = [problem].into_iter().chain(self.wider(problem));
        all.flat_map(Problem::own_ways).cloned().collect()
    }

    /// The ways to solve the cases of a problem, if it is one of them.
    pub(crate) fn ways_of_cases(&self, problem: &Problem) -> Vec<Costing> {
        let cases = self.narrower(problem).into_iter();
        let ways = cases.flat_map(|case| case.own_ways().map(|it| it.if_it(&case.means)));
        ways.collect()
    }

    /// What no way to solve a problem can do. If nothing is known of it, what none can for its cases
    /// holds of it too.
    pub(crate) fn limits(&self, problem: &Problem) -> Vec<Limit> {
        let cases = self.narrower(problem);
        let mut all = [problem].into_iter().chain(cases);
        let known = all.find_map(Problem::own_limits);
        known.unwrap_or_default().to_vec()
    }

    fn reached(&self, from: &Problem, leads: impl Fn(&Problem, &Problem) -> bool) -> Vec<&Problem> {
        let mut seen = BTreeSet::from([from.name()]);
        let mut found: Vec<&Problem> = Vec::new();
        let mut at = Some(from);
        let mut next = 0;
        while let Some(problem) = at {
            for to in self.problems() {
                if leads(problem, to) && seen.insert(to.name()) {
                    found.push(to);
                }
            }
            at = found.get(next).copied();
            next += 1;
        }
        found
    }
}

impl Problem {
    pub(crate) fn name(&self) -> &str {
        self.call
            .split_once('(')
            .map_or(&self.call, |(name, _)| name)
    }

    /// It as a call of another of its names.
    pub(crate) fn named(&self, name: &str) -> String {
        let sizes = self.call.split_once('(').unwrap_or_default().1;
        format!("{name}({sizes}")
    }

    fn is_asked_by(&self, ask: Ask) -> bool {
        self.asks.contains(&ask)
    }

    /// Whether the other is named as one that it is a case of.
    fn is_case_of(&self, other: &Self) -> bool {
        self.within.iter().any(|name| name == other.name())
    }

    fn own_ways(&self) -> impl Iterator<Item = &Costing> {
        self.ways.iter()
    }

    /// None if nothing is known that no way can do.
    fn own_limits(&self) -> Option<&[Limit]> {
        Some(self.limits.as_slice()).filter(|it| !it.is_empty())
    }

    /// All its names.
    pub(crate) fn names(&self) -> impl Iterator<Item = &str> {
        self.also.iter().map(String::as_str).chain([self.name()])
    }
}

impl Costing {
    pub(crate) fn order(&self) -> Result<Order, Failure> {
        order(&self.cost)
    }

    /// The same, on the condition that what it is to do is this.
    fn if_it(&self, means: &str) -> Self {
        Self {
            cost: self.cost.clone(),
            way: self.way.clone().if_it(means),
        }
    }
}

impl Limit {
    /// For a person.
    pub(crate) fn told(&self) -> Result<String, Failure> {
        let (order, only_if, source) = (order(&self.cost)?, &self.only_if, &self.source);
        Ok(match &self.holds {
            Holds::By(means) => format!(
                "no way by {means} grows more slowly than {order}, if {only_if}: see {source}"
            ),
            Holds::Unless(belief) => format!(
                "no way is faster than {order} by a power of n, if {only_if}, unless {belief} is \
                 false: see {source}"
            ),
        })
    }
}

fn order(cost: &str) -> Result<Order, Failure> {
    Ok(cost.parse::<Formula>()?.own_order())
}

#[cfg(test)]
mod tests {
    use landaulet_core::{Declaration, Problem as Solves, Rule};

    use super::*;
    use crate::advice::way::is_lower;

    fn sizes(problem: &Problem) -> &str {
        problem.call.split_once('(').unwrap().1
    }

    #[test]
    fn each_problem_is_a_case_of_others_with_the_same_sizes_and_never_of_itself() {
        let graph = Graph::read().unwrap();
        for problem in graph.problems() {
            for name in &problem.within {
                let wider = graph.problems().find(|it| it.name() == name).unwrap();
                assert_eq!(sizes(wider), sizes(problem), "{}", problem.name());
                let around = graph.wider(wider);
                assert!(around.iter().all(|it| it.name() != problem.name()));
            }
        }
    }

    /// How a cost grows where as many are asked for as there are, as limits say that it is.
    fn on_as_many(problem: &Problem, cost: &str) -> Order {
        let rule = Rule::read(&problem.call, cost).unwrap();
        let many = sizes(problem).split(',').count();
        let same = format!("{}({})", problem.name(), vec!["n"; many].join(", "));
        let declared = Declaration::read("it", &format!("1, solves: {same}"), &|_| None).unwrap();
        let (Solves::Said(call) | Solves::Named(call)) = declared.problem();
        rule.instead_of(&call).unwrap().unwrap().own_order()
    }

    #[test]
    fn the_ways_to_solve_a_problem_come_best_first() {
        let graph = Graph::read().unwrap();
        for problem in graph.problems() {
            let orders = problem.ways.iter().map(|it| it.order().unwrap());
            let orders: Vec<_> = orders.collect();
            for (before, order) in orders.iter().zip(orders.iter().skip(1)) {
                assert!(!is_lower(order, before), "{order} of {}", problem.name());
            }
        }
    }

    #[test]
    fn no_way_does_what_none_can() {
        let graph = Graph::read().unwrap();
        for problem in graph.problems() {
            for limit in graph.limits(problem) {
                let least = on_as_many(problem, &limit.cost);
                let ways = graph.ways(problem);
                for sure in ways.iter().filter(|it| it.way.only_if.is_none()) {
                    let way = on_as_many(problem, &sure.cost);
                    assert!(!is_lower(&way, &least), "{}", problem.name());
                }
                assert!(limit.told().unwrap().contains("https://"));
            }
        }
    }

    #[test]
    fn what_is_asked_for_is_one_problem_that_something_is_known_of() {
        let graph = Graph::read().unwrap();
        for problem in graph.problems().filter(|it| !it.asks.is_empty()) {
            for ask in &problem.asks {
                let by = graph.problems().filter(|it| it.asks.contains(ask));
                assert_eq!(by.count(), 1, "{ask:?}");
            }
            assert_eq!(sizes(problem), "n, q)");
            assert!(!problem.ways.is_empty() || !graph.limits(problem).is_empty());
            let all = on_as_many(problem, "n * q");
            for costing in &problem.ways {
                assert!(is_lower(&on_as_many(problem, &costing.cost), &all));
            }
        }
    }
}
