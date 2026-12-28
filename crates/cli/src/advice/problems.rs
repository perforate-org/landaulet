//! Well-known problems and the best ways to solve them.

use std::collections::BTreeMap;

use landaulet_core::{Call, Case, Declaration, Problem, Rule};
use landaulet_protocol::Guess;
use serde::Deserialize;

use crate::Failure;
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
    /// What it is to solve it: `it sorts all suffixes`.
    means: String,
    ways: Vec<(Rule, Way)>,
}

/// A problem as the file has it.
#[derive(Deserialize)]
struct Written {
    /// Its name with the sizes that its cost depends on: `edit_distance(m, n)`.
    problem: String,
    means: String,
    /// Other names of it, or of what is solved in the same way.
    #[serde(default)]
    also: Vec<String>,
    /// The best first.
    ways: Vec<WrittenWay>,
}

#[derive(Deserialize)]
struct WrittenWay {
    cost: String,
    #[serde(flatten)]
    way: Way,
}

/// How a function stands to the problem that it says it solves.
pub(crate) enum Solved {
    /// It names none, or something faster is known.
    Nothing,
    /// Nothing faster is known.
    Best(Call),
    /// No such problem is known.
    Unknown(Call),
}

impl Problems {
    pub(crate) fn read() -> Result<Self, Failure> {
        let written: Vec<Written> =
            serde_json::from_str(include_str!("../../advice/problems.json"))?;
        let (mut problems, mut means) = (Vec::new(), BTreeMap::new());
        for problem in written {
            let (name, sizes) = problem.problem.split_once('(').unwrap_or_default();
            means.insert(name.to_owned(), problem.means.clone());
            for name in problem.also.iter().map(String::as_str).chain([name]) {
                let ways = problem.ways.iter().map(|written| {
                    let rule = Rule::read(&format!("{name}({sizes}"), &written.cost)?;
                    Ok::<_, Failure>((rule, written.way.clone()))
                });
                problems.push(Known {
                    means: problem.means.clone(),
                    ways: ways.collect::<Result<_, _>>()?,
                });
            }
        }
        Ok(Self {
            known: problems,
            means,
        })
    }

    /// Each with what it is to solve it.
    pub(crate) fn means(&self) -> BTreeMap<String, String> {
        self.means.clone()
    }

    /// Whether a function says which problem it solves, or is named as one.
    pub(crate) fn is_told(&self, declaration: &Declaration) -> bool {
        match declaration.problem() {
            Problem::Said(_) => true,
            Problem::Named(call) => self.find(&call).is_some(),
        }
    }

    fn find(&self, call: &Call) -> Option<&Known> {
        let is_about = |(rule, _): &(Rule, Way)| rule.is_about(call.name());
        let mut known = self.known.iter();
        known.find(|known| known.ways.iter().any(is_about))
    }

    /// The ways to solve the problem of a function that grow more slowly than it does.
    pub(crate) fn advise(
        &self,
        declaration: &Declaration,
        findings: &[Finding],
        guess: Option<&Guess>,
    ) -> (Vec<Advice>, Solved) {
        let (calls, told) = match (declaration.problem(), guess) {
            (Problem::Said(call), _) => (vec![call], Told::Said),
            (Problem::Named(_), Some(guess)) => (
                declaration.solving(guess.problem()),
                Told::Guessed(guess.probability()),
            ),
            (Problem::Named(call), None) => (vec![call], Told::Named),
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
        let ways = known.ways.iter().filter_map(|way| {
            let found = calls.iter().map(|call| advise(way, call, &large));
            let found: Vec<_> = found.collect::<Option<_>>()?;
            Some(known.told(found.into_iter().next()?, told))
        });
        let advice: Vec<_> = ways.collect();
        let is_told = large.iter().any(|part| !part.orders().is_empty());
        let stands = match told {
            Told::Said if is_told && advice.is_empty() => Solved::Best(call.clone()),
            Told::Said | Told::Named | Told::Guessed(_) => Solved::Nothing,
        };
        (advice, stands)
    }
}

impl Known {
    /// The advice, with the condition that this is the problem, unless the function says so.
    fn told(&self, mut advice: Advice, told: Told) -> Advice {
        advice.guessed = match told {
            Told::Said => return advice,
            Told::Named => None,
            Told::Guessed(by) => Some(by),
        };
        advice.way.only_if = Some(match advice.way.only_if.take() {
            Some(also) => format!("it {} and {also}", self.means),
            None => format!("it {}", self.means),
        });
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
    fn each_name_is_of_one_problem_and_its_ways_come_best_first() {
        let written: Vec<Written> =
            serde_json::from_str(include_str!("../../advice/problems.json")).unwrap();
        let mut names = BTreeSet::new();
        for problem in written {
            let (name, _) = problem.problem.split_once('(').unwrap();
            for name in problem.also.iter().map(String::as_str).chain([name]) {
                assert!(names.insert(name.to_owned()), "{name} is there twice");
            }
            let declared = format!("1, solves: {}", problem.problem);
            let declaration = Declaration::read(name, &declared, &|_| None).unwrap();
            let (Problem::Said(call) | Problem::Named(call)) = declaration.problem();
            let mut before = None;
            for WrittenWay { cost, way } in &problem.ways {
                assert!(way.source.is_some(), "{cost} of {name} has no source");
                let rule = Rule::read(&problem.problem, cost).unwrap();
                let way = rule.instead_of(&call).unwrap().unwrap();
                let sizes: BTreeSet<_> = way.sizes().into_iter().collect();
                assert!(
                    sizes
                        .iter()
                        .all(|size| call.sizes().contains(&Cost::size(size))),
                    "{name} costs {cost}"
                );
                let order = way.own_order();
                let better = before.is_some_and(|before| is_lower(&order, &before));
                assert!(!better, "{cost} of {name} comes late");
                before = Some(order);
            }
        }
        assert!(Problems::read().unwrap().known.len() >= names.len());
    }
}
