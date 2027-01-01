//! What is known of what a loop asks again and again.

use landaulet_core::{Monomial, Order};

use crate::Failure;
use crate::advice::graph::{Costing, Graph, Problem};
use crate::advice::limit::Least;
use crate::advice::way::Way;
use crate::finding::within::Within;
use crate::measured::observed;

/// What was found of a function called within the one measured, with what is known of what it asks.
pub(crate) struct Answered {
    pub(crate) within: Within,
    pub(crate) answer: Option<Answer>,
}

/// What is known of a problem that going through all of the data solves, but slowly.
pub(crate) struct Answer {
    /// Its name.
    pub(crate) problem: String,
    /// What it is to solve it.
    pub(crate) means: String,
    /// Going through all of the `n` elements for each of `q`.
    pub(crate) from: Order,
    /// Ways that grow more slowly where enough are asked for, up to the first that always can be
    /// gone.
    pub(crate) better: Vec<Better>,
    /// The same for its cases, if there is none of those that always can.
    pub(crate) of_cases: Vec<Better>,
    /// What no way can do, for a person.
    pub(crate) limits: Vec<String>,
}

/// A way with how its cost grows.
pub(crate) struct Better {
    pub(crate) to: Order,
    pub(crate) way: Way,
}

impl Answered {
    pub(crate) fn new(graph: &Graph, within: Within) -> Result<Self, Failure> {
        let ask = within.scanned.as_ref().and_then(|it| match it.way {
            Some(observed::Way::More(_, ask)) => ask,
            _ => None,
        });
        let problem = ask.and_then(|ask| graph.asked(ask));
        let answer = problem.map(|it| Answer::of(graph, it)).transpose()?;
        Ok(Self { within, answer })
    }

    /// Whether each call may have to go through all of the data, as far as is known.
    pub(crate) fn may_need_all(&self) -> bool {
        let scan = self.within.scanned.as_ref();
        let is_more = scan.is_some_and(|it| matches!(it.way, Some(observed::Way::More(..))));
        is_more && !self.answer.as_ref().is_some_and(Answer::is_sure)
    }
}

impl Answer {
    fn of(graph: &Graph, problem: &Problem) -> Result<Self, Failure> {
        let each = Monomial::size("n").times(&Monomial::size("q"));
        let mut better = graph.ways(problem);
        // What comes after one that always can be gone says nothing more.
        let sure = better.iter().position(|it| it.way.only_if.is_none());
        let of_cases = match sure {
            Some(at) => {
                better.truncate(at + 1);
                Vec::new()
            }
            None => graph.ways_of_cases(problem),
        };
        let limits = graph.limits(problem)?;
        Ok(Self {
            problem: problem.name().to_owned(),
            means: problem.means.clone(),
            from: [each].into_iter().collect(),
            better: better
                .into_iter()
                .map(Better::of)
                .collect::<Result<_, _>>()?,
            of_cases: of_cases
                .into_iter()
                .map(Better::of)
                .collect::<Result<_, _>>()?,
            limits: limits.iter().map(Least::told).collect(),
        })
    }

    /// Whether some way is better whatever the data holds.
    fn is_sure(&self) -> bool {
        self.better.iter().any(|it| it.way.only_if.is_none())
    }
}

impl Better {
    fn of(costing: Costing) -> Result<Self, Failure> {
        Ok(Self {
            to: costing.order()?,
            way: costing.way,
        })
    }
}
