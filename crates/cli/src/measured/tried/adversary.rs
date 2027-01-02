//! Looking for inputs on which a function costs more than on those that its driver makes.
//!
//! An input is not found as such, but as a recipe that makes one of any size: sorted values that are
//! rearranged in a few steps. So what is found on a small input can be measured on larger ones, and
//! be told in words.

mod habits;
mod ladder;
mod pieces;
mod plan;
pub(crate) mod recipe;
mod search;

use std::collections::{BTreeMap, BTreeSet};

use landaulet_core::{Point, Sizes};
use landaulet_protocol::{Function, Given};

use crate::Failure;
use crate::measured::count::{By, Counting};
use ladder::Reach;
use search::{DEARER, Search};

pub(crate) use habits::Unlike;
pub(crate) use plan::Plan;

/// How much dearer an input has to be to be shown as an example.
const NOTABLE: f64 = 1.5;
/// The fewest inputs of different sizes to look at.
const FEWEST: usize = 3;
/// How many of those that grow the most to measure.
const GROWN: usize = 3;

/// What a search came to.
pub(crate) struct Sought {
    /// How many inputs were tried: 0 if nothing that can be changed was seen in the driver's own.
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
    pub(crate) lead: Lead,
    /// The smallest that shows it, if one does.
    pub(crate) example: Option<Example>,
}

/// How what they cost moves away from what the usual inputs of the same sizes cost.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Lead {
    /// The larger they are, the more times as much they cost.
    Grows,
    /// About as many times as much at any size, as where the cost goes up and down by chance.
    Stays,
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
}

impl Lead {
    /// By how the larger half compares with the smaller.
    fn of<'a>(times: impl Iterator<Item = &'a Times>) -> Self {
        let mut times: Vec<_> = times.collect();
        let size = |it: &Times| it.at.iter().map(|(_, size)| size).fold(0.0, f64::max);
        times.sort_by(|a, b| size(a).total_cmp(&size(b)));
        let (smaller, larger) = times.split_at(times.len() / 2);
        let sum = |half: &[&Times]| half.iter().map(|it| it.times).sum::<f64>();
        let count = |half: &[&Times]| half.iter().map(|_| 1.0).sum::<f64>();
        // Each half's mean, without a division by none.
        if sum(larger) * count(smaller) > sum(smaller) * count(larger) * DEARER {
            Self::Grows
        } else {
            Self::Stays
        }
    }
}

/// Searches the inputs of a function.
pub(crate) fn seek(counting: &Counting<'_>, function: &Function) -> Result<Sought, Failure> {
    let points: Vec<_> = function.points().collect();
    let reach = if counting.stops_long_calls() {
        Reach::Far
    } else {
        Reach::Near
    };
    let own = own(counting, function, &ladder::sizes(&points, reach))?;
    let givens: Vec<_> = own.iter().map(|own| own.given.clone()).collect();
    let usual = plan::Usual::of(&givens);
    let (near, far): (Vec<_>, Vec<_>) = own.iter().partition(|it| ladder::is_near(&it.sizes));
    let mut sought = Sought {
        tried: 0,
        hard: Vec::new(),
    };
    if own.len() < FEWEST {
        return Ok(sought);
    }
    // On a small input, whatever explodes still ends. On a large one, what each letter costs does not
    // hide what grows faster.
    let probes = [near, far];
    let probes = probes.iter().filter_map(|it| it.get(it.len() / 2));
    let looks = probes.map(|probe| Look::at(counting, function, &usual, probe));
    let looks = looks.collect::<Result<Vec<_>, _>>()?;
    let mut plans: Vec<_> = looks.iter().flat_map(|it| it.dearest.clone()).collect();
    if let [near, far] = looks.as_slice() {
        plans.extend(far.grown_since(near));
    }
    for look in &looks {
        sought.tried = sought.tried.saturating_add(look.costs.len());
    }
    let mut seen = BTreeSet::new();
    plans.retain(|plan| seen.insert(plan.clone()));
    for plan in plans {
        let hard = measured(counting, function, &own, &usual, plan)?;
        sought.hard.extend(hard);
    }
    Ok(sought)
}

/// What was tried in the place of one input.
struct Look {
    costs: BTreeMap<Plan, f64>,
    dearest: Vec<Plan>,
}

impl Look {
    fn at(
        counting: &Counting<'_>,
        function: &Function,
        usual: &plan::Usual,
        probe: &Own,
    ) -> Result<Self, Failure> {
        let steps = counting.costs_with(By::Fastest, function, &[(&probe.sizes, None)])?;
        let Some(steps) = steps.into_iter().next().flatten() else {
            return Ok(Self {
                costs: BTreeMap::new(),
                dearest: Vec::new(),
            });
        };
        let costs = |by, inputs: &[Given]| {
            let inputs = inputs.iter().map(|it| (&probe.sizes, Some(it)));
            Ok(counting.costs_with(by, function, &inputs.collect::<Vec<_>>())?)
        };
        // The driver counts far faster than Valgrind, though not all: so it leads the way, and what
        // it comes to is weighed in the end.
        let mut search = Search::new(usual, &probe.given, |inputs| costs(By::Fastest, inputs));
        search.start([])?;
        search.go_on()?;
        let all = search.costs();
        let mut dearest = search.bests(steps)?;
        if counting.leads() {
            let mut search = Search::new(usual, &probe.given, |inputs| costs(By::Asked, inputs));
            search.start(dearest)?;
            dearest = search.bests(probe.cost)?;
        }
        Ok(Self {
            costs: all,
            dearest,
        })
    }

    /// The plans whose cost has grown the most since a look at a smaller input. One may still be
    /// cheaper there than another that only costs more for each letter, and overtake it later.
    fn grown_since(&self, smaller: &Self) -> impl Iterator<Item = Plan> {
        let both = self.costs.iter().filter_map(|(plan, cost)| {
            let before = smaller.costs.get(plan)?;
            Some((plan, cost / before.max(1.0)))
        });
        let mut both: Vec<_> = both.collect();
        both.sort_by(|(_, a), (_, b)| b.total_cmp(a));
        let most = both.into_iter().take(GROWN);
        most.map(|(plan, _)| plan.clone())
    }
}

/// The driver's inputs with what they cost, the cheapest first, without those that it cannot make.
fn own(counting: &Counting<'_>, function: &Function, sizes: &[Sizes]) -> Result<Vec<Own>, Failure> {
    let givens = counting.given(function, sizes)?;
    let inputs: Vec<_> = sizes.iter().map(|sizes| (sizes, None)).collect();
    let costs = counting.costs_with(By::Asked, function, &inputs)?;
    let all = sizes.iter().zip(givens).zip(costs);
    let own = all.filter_map(|((sizes, given), cost)| {
        Some(Own {
            sizes: sizes.clone(),
            given: given?,
            cost: cost?,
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
    let lead = Lead::of(examples.iter().map(|it| &it.times));
    let example = examples.into_iter().find(|it| it.times.times >= NOTABLE);
    Ok(most.map(|most| Hard {
        plan,
        unlike,
        points: ladder::large(points),
        most,
        lead,
        example,
    }))
}

#[cfg(test)]
mod tests {
    use super::{Lead, Times};

    fn lead(times: &[f64]) -> Lead {
        let sizes = (4..).map(|power| f64::from(1 << power));
        let all = sizes.zip(times).map(|(size, times)| Times {
            at: [("n", size)].into_iter().collect(),
            times: *times,
        });
        // In any order.
        Lead::of(all.collect::<Vec<_>>().iter().rev())
    }

    #[test]
    fn what_is_dearer_only_when_small_does_not_grow_faster() {
        assert_eq!(lead(&[1.49, 1.33, 0.94, 1.12, 1.07, 1.03]), Lead::Stays);
        assert_eq!(lead(&[1.3, 1.27, 1.37, 1.38, 1.17, 1.34]), Lead::Stays);
    }

    #[test]
    fn what_leaves_the_usual_behind_grows_faster() {
        assert_eq!(lead(&[2.5, 3.7, 9.1, 22.7, 49.8]), Lead::Grows);
        assert_eq!(lead(&[1.1, 1.2, 1.3, 1.4, 1.5]), Lead::Grows);
    }
}
