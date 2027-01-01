//! Well-known problems and the best ways to solve them.

use std::collections::BTreeMap;

use landaulet_core::{Call, Case, Declaration, Problem as Solves, Rule};
use landaulet_protocol::Guess;

use crate::Failure;
use crate::advice::graph::{Graph, Problem};
use crate::advice::limit::Least;
use crate::advice::way::{Advice, Way, is_lower};
use crate::finding::{Finding, Part};

/// The problems that landaulet knows, which are the same in every language.
pub(crate) struct Problems {
    known: Vec<Known>,
    /// What each is, by the first of its names.
    means: BTreeMap<String, String>,
}

/// How it is known which problem a function solves.
#[derive(Clone, Copy)]
enum Told {
    Said,
    Named,
    Guessed(f64),
}

/// A problem under one of its names.
struct Known {
    name: String,
    /// What it is to solve it: `sorts all suffixes`.
    means: String,
    ways: Vec<(Rule, Way)>,
    /// What no way can do, for a person.
    limits: Vec<String>,
}

/// How a function stands to the problem that it says it solves.
pub(crate) enum Solved {
    /// It names none, or something faster is known.
    Nothing,
    /// Nothing faster is known, and this is what is known that nothing can do.
    Best(Call, Vec<String>),
    /// No such problem is known.
    Unknown(Call),
}

impl Problems {
    pub(crate) fn of(graph: &Graph) -> Result<Self, Failure> {
        let (mut known, mut means) = (Vec::new(), BTreeMap::new());
        for problem in graph.problems() {
            means.insert(problem.name().to_owned(), problem.means.clone());
            for name in problem.names() {
                known.push(Known::of(graph, problem, name)?);
            }
        }
        Ok(Self { known, means })
    }

    /// Each with what it is to solve it.
    pub(crate) fn means(&self) -> BTreeMap<String, String> {
        self.means.clone()
    }

    /// Whether a function says which problem it solves, or is named as one.
    pub(crate) fn is_told(&self, declaration: &Declaration) -> bool {
        match declaration.problem() {
            Solves::Said(_) => true,
            Solves::Named(call) => self.find(&call).is_some(),
        }
    }

    fn find(&self, call: &Call) -> Option<&Known> {
        self.known.iter().find(|known| known.name == call.name())
    }

    /// The ways to solve the problem of a function that grow more slowly than it does.
    pub(crate) fn advise(
        &self,
        declaration: &Declaration,
        findings: &[Finding],
        guess: Option<&Guess>,
    ) -> (Vec<Advice>, Solved) {
        let (calls, told) = match (declaration.problem(), guess) {
            (Solves::Said(call), _) => (vec![call], Told::Said),
            (Solves::Named(_), Some(guess)) => (
                declaration.solving(guess.problem()),
                Told::Guessed(guess.probability()),
            ),
            (Solves::Named(call), None) => (vec![call], Told::Named),
        };
        let Some(call) = calls.first() else {
            return (Vec::new(), Solved::Nothing);
        };
        let Some(known) = self.find(call) else {
            let stands = match told {
                Told::Said => Solved::Unknown(call.clone()),
                Told::Named | Told::Guessed(_) => Solved::Nothing,
            };
            return (Vec::new(), stands);
        };
        let average = findings.iter().filter(|it| it.case == Case::Average);
        let large: Vec<_> = average.flat_map(Finding::large).collect();
        let advice = known.advise(&calls, &large, told);
        let is_told = large.iter().any(|part| !part.orders().is_empty());
        let stands = match told {
            Told::Said if is_told && advice.is_empty() => {
                Solved::Best(call.clone(), known.limits.clone())
            }
            Told::Said | Told::Named | Told::Guessed(_) => Solved::Nothing,
        };
        (advice, stands)
    }
}

impl Known {
    fn of(graph: &Graph, problem: &Problem, name: &str) -> Result<Self, Failure> {
        let ways = graph.ways(problem).into_iter();
        let ways = ways.chain(graph.ways_of_cases(problem)).map(|it| {
            let rule = Rule::read(&problem.named(name), &it.cost)?;
            Ok::<_, Failure>((rule, it.way))
        });
        let limits = graph.limits(problem)?;
        Ok(Self {
            name: name.to_owned(),
            means: problem.means.clone(),
            ways: ways.collect::<Result<_, _>>()?,
            limits: limits.iter().map(Least::told).collect(),
        })
    }

    /// The ways that would change something for each of the calls, as the first of them.
    fn advise(&self, calls: &[Call], large: &[&Part], told: Told) -> Vec<Advice> {
        let ways = self.ways.iter().filter_map(|way| {
            let found = calls.iter().map(|call| advise(way, call, large));
            let found: Vec<_> = found.collect::<Option<_>>()?;
            Some(self.told(found.into_iter().next()?, told))
        });
        ways.collect()
    }

    /// The advice, with the condition that this is the problem, unless the function says so.
    fn told(&self, mut advice: Advice, told: Told) -> Advice {
        advice.guessed = match told {
            Told::Said => return advice,
            Told::Named => None,
            Told::Guessed(by) => Some(by),
        };
        advice.way = advice.way.if_it(&self.means);
        advice
    }
}

/// What a way would change. None unless it grows more slowly than the function does on some large
/// inputs, by every formula that the measurements allow.
fn advise((rule, way): &(Rule, Way), call: &Call, large: &[&Part]) -> Option<Advice> {
    let to = rule.instead_of(call).ok()??.own_order();
    let from = large.iter().find_map(|part| {
        let orders = part.orders();
        let all = orders.iter().all(|from| is_lower(&to, from));
        orders.into_iter().next().filter(|_| all)
    })?;
    Some(Advice {
        call: call.clone(),
        way: way.clone(),
        from,
        to,
        saves: Vec::new(),
        guessed: None,
    })
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use landaulet_core::Cost;

    use super::*;

    #[test]
    fn each_name_is_of_one_problem_and_its_ways_go_by_its_sizes() {
        let graph = Graph::read().unwrap();
        let mut names = BTreeSet::new();
        for known in Problems::of(&graph).unwrap().known {
            let name = &known.name;
            assert!(names.insert(name.clone()), "{name} is there twice");
            let problem = graph.problems().find(|it| it.names().any(|it| it == name));
            let declared = format!("1, solves: {}", problem.unwrap().named(name));
            let declaration = Declaration::read(name, &declared, &|_| None).unwrap();
            let (Solves::Said(call) | Solves::Named(call)) = declaration.problem();
            for (rule, way) in &known.ways {
                assert!(way.source.is_some(), "a way of {name} has no source");
                let way = rule.instead_of(&call).unwrap().unwrap();
                let sizes: BTreeSet<_> = way.sizes().into_iter().collect();
                assert!(
                    sizes
                        .iter()
                        .all(|size| call.sizes().contains(&Cost::size(size))),
                    "a way of {name} goes by other sizes"
                );
            }
        }
    }
}
