//! Looking for inputs on which a function costs more than on those that its driver makes.
//!
//! An input is not found as such, but as a recipe that makes one of any size: sorted values that are
//! rearranged in a few steps. So what is found on a small input can be measured on larger ones, and
//! be told in words.

mod habits;
mod ladder;
mod plan;
pub(crate) mod recipe;
mod search;

use std::collections::BTreeSet;

use landaulet_core::{Point, Sizes};
use landaulet_protocol::{Function, Given};

use crate::Failure;
use crate::measured::count::{By, Counting};
use search::{DEARER, Search};

pub(crate) use habits::Unlike;
pub(crate) use plan::Plan;

/// How much dearer an input has to be to be shown as an example.
const NOTABLE: f64 = 1.5;
/// The fewest inputs of different sizes to look at.
const FEWEST: usize = 3;

/// What a search came to.
pub(crate) struct Sought {
    /// How many inputs were tried.
    pub(crate) tried: usize,
    /// The dearest, those like the driver's own first.
    pub(crate) hard: Vec<Hard>,
}

/// A recipe for inputs that cost more than the usual ones.
pub(crate) struct Hard {
    pub(crate) plan: Plan,
    /// In what way they are unlike all that the driver makes, by the name of the sequence.
    pub(crate) unlike: BTreeSet<(String, Unlike)>,
    /// What they cost.
    pub(crate) points: Vec<Point>,
    pub(crate) most: Times,
    /// The smallest that shows it, if one does.
    pub(crate) example: Option<Example>,
}

/// How many times as much as the usual input of the same sizes one costs.
#[derive(Clone, Debug)]
pub(crate) struct Times {
    pub(crate) at: Sizes,
    pub(crate) times: f64,
}

/// An input.
pub(crate) struct Example {
    pub(crate) times: Times,
    pub(crate) given: Given,
}

/// The inputs of a function that its driver makes.
struct Own {
    sizes: Sizes,
    given: Given,
    cost: f64,
    /// The same as the driver counts it.
    steps: f64,
}

/// Searches the inputs of a function. None if there is nothing in them to change.
pub(crate) fn seek(
    counting: &Counting<'_>,
    function: &Function,
) -> Result<Option<Sought>, Failure> {
    let points: Vec<_> = function.points().collect();
    let own = own(counting, function, &ladder::sizes(&points))?;
    let givens: Vec<_> = own.iter().map(|own| own.given.clone()).collect();
    let usual = plan::Usual::of(&givens);
    let Some(probe) = own.get(own.len() / 2).filter(|_| own.len() >= FEWEST) else {
        return Ok(None);
    };
    let costs = |by, inputs: &[Given]| {
        let inputs = inputs.iter().map(|it| (&probe.sizes, Some(it)));
        Ok(counting.costs_with(by, function, &inputs.collect::<Vec<_>>())?)
    };
    // The driver counts far faster than Valgrind, though not all: so it leads the way, and what it
    // comes to is weighed in the end.
    let mut search = Search::new(&usual, &probe.given, |inputs| costs(By::Driver, inputs));
    search.start([])?;
    search.go_on()?;
    let tried = search.count();
    let mut plans = search.bests(probe.steps)?;
    if counting.counts_by() == By::Asked {
        let mut search = Search::new(&usual, &probe.given, |inputs| costs(By::Asked, inputs));
        search.start(plans)?;
        plans = search.bests(probe.cost)?;
    }
    let mut hard = Vec::new();
    for plan in plans {
        hard.extend(measured(counting, function, &own, &usual, plan)?);
    }
    Ok((tried > 0).then_some(Sought { tried, hard }))
}

/// The driver's inputs with what they cost, the cheapest first, without those that it cannot make.
fn own(counting: &Counting<'_>, function: &Function, sizes: &[Sizes]) -> Result<Vec<Own>, Failure> {
    let givens = counting.given(function, sizes)?;
    let inputs: Vec<_> = sizes.iter().map(|sizes| (sizes, None)).collect();
    let costs = counting.costs_with(By::Asked, function, &inputs)?;
    let steps = counting.costs_with(By::Driver, function, &inputs)?;
    let all = sizes.iter().zip(givens).zip(costs.into_iter().zip(steps));
    let own = all.filter_map(|((sizes, given), (cost, steps))| {
        Some(Own {
            sizes: sizes.clone(),
            given: given?,
            cost: cost?,
            steps: steps?,
        })
    });
    let mut own: Vec<_> = own.collect();
    own.sort_by(|a, b| a.cost.total_cmp(&b.cost));
    Ok(own)
}

/// What the inputs that a plan makes cost.
fn measured(
    counting: &Counting<'_>,
    function: &Function,
    own: &[Own],
    usual: &plan::Usual,
    plan: Plan,
) -> Result<Option<Hard>, Failure> {
    let made = own
        .iter()
        .filter_map(|own| Some((own, usual.make(&plan, &own.given)?)));
    let made: Vec<_> = made.collect();
    let inputs = made
        .iter()
        .map(|(own, made)| (&own.sizes, Some(&made.given)));
    let costs = counting.costs_with(By::Asked, function, &inputs.collect::<Vec<_>>())?;
    let unlike = made.iter().flat_map(|(_, made)| made.unlike.clone());
    let unlike = unlike.collect();
    let mut points = Vec::new();
    let mut examples = Vec::new();
    let mut usual_costs = Vec::new();
    for ((own, made), cost) in made.into_iter().zip(costs) {
        let Some(cost) = cost else { continue };
        points.push(Point::new(own.sizes.clone(), cost));
        usual_costs.push(own.cost);
        examples.push(Example {
            times: Times {
                at: own.sizes.clone(),
                times: cost / own.cost.max(1.0),
            },
            given: made.given,
        });
    }
    let usual: f64 = usual_costs.iter().sum();
    let hard: f64 = points.iter().map(Point::cost).sum();
    if hard <= usual * DEARER {
        // Dear at the size that the search went by, and nowhere else.
        return Ok(None);
    }
    let times = examples.iter().map(|it| &it.times);
    let most = times.max_by(|a, b| a.times.total_cmp(&b.times)).cloned();
    let example = examples.into_iter().find(|it| it.times.times >= NOTABLE);
    Ok(most.map(|most| Hard {
        plan,
        unlike,
        points: ladder::large(points),
        most,
        example,
    }))
}
