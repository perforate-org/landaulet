//! Whether a function works out the same subproblems again.

use landaulet_core::{Cost, Metric, Order, Sizes};

use crate::finding::{MetricFinding, Part, large, points};

/// How many times as often each state must come at the largest input as at the smallest, to say
/// that it comes ever more often. Two formulas close to each other can differ in order by chance.
const MORE: f64 = 2.0;

/// How often a function gets to a state of its problem, set against how many states there are.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Overlap {
    pub(crate) again: Again,
    /// The input with the most states.
    pub(crate) at: Sizes,
    /// How often each state came there on average.
    pub(crate) times: f64,
}

/// Whether the states come again.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Again {
    /// Ever more often the larger the input. The calls grow as the first, the states as the second.
    Ever(Order, Order),
    /// No more than some number of times, whatever the input.
    Bounded,
    /// The measurements do not tell.
    Unclear,
}

/// How often each state came on an input.
struct Visited<'a> {
    at: &'a Sizes,
    states: f64,
    times: f64,
}

impl Overlap {
    /// None unless the driver counts the states.
    pub(crate) fn of(metrics: &[MetricFinding]) -> Option<Self> {
        let of = |metric| metrics.iter().find(|finding| finding.metric == metric);
        let (calls, states) = (of(Metric::Calls)?, of(Metric::States)?);
        let visited: Vec<_> = visited(calls, states).collect();
        let by_states = |a: &&Visited<'_>, b: &&Visited<'_>| a.states.total_cmp(&b.states);
        let least = visited.iter().min_by(by_states)?;
        let most = visited.iter().max_by(by_states)?;
        let again = match Again::of(&orders(calls), &orders(states)) {
            Again::Ever(..) if most.times < least.times * MORE => Again::Unclear,
            again @ (Again::Ever(..) | Again::Bounded | Again::Unclear) => again,
        };
        Some(Self {
            again,
            at: most.at.clone(),
            times: most.times,
        })
    }
}

impl Again {
    /// What all the orders that the measurements allow agree on.
    fn of(calls: &[Order], states: &[Order]) -> Self {
        let (Some(call), Some(state)) = (calls.first(), states.first()) else {
            return Self::Unclear;
        };
        let all = |holds: fn(&Order, &Order) -> bool| {
            calls
                .iter()
                .all(|call| states.iter().all(|state| holds(call, state)))
        };
        if all(Order::is_within) {
            Self::Bounded
        } else if all(|call, state| state.is_within(call) && !call.is_within(state)) {
            Self::Ever(call.clone(), state.clone())
        } else {
            Self::Unclear
        }
    }
}

fn visited<'a>(
    calls: &'a MetricFinding,
    states: &'a MetricFinding,
) -> impl Iterator<Item = Visited<'a>> {
    points(&states.parts).filter_map(|point| {
        let mut calls = points(&calls.parts);
        let calls = calls.find(|calls| calls.sizes() == point.sizes())?;
        (point.cost() > 0.0).then(|| Visited {
            at: point.sizes(),
            states: point.cost(),
            times: calls.cost() / point.cost(),
        })
    })
}

/// How a metric may grow, by the measurements alone.
fn orders(finding: &MetricFinding) -> Vec<Order> {
    let allowed = large(&finding.parts).flat_map(Part::allowed);
    allowed.map(|cost: Cost| cost.order()).collect()
}

#[cfg(test)]
mod tests {
    use landaulet_core::{Formula, Order};

    use super::Again;

    fn orders(texts: &[&str]) -> Vec<Order> {
        let read = |text: &&str| text.parse::<Formula>().unwrap().own_order();
        texts.iter().map(read).collect()
    }

    #[test]
    fn calls_and_states_are_told_apart_only_where_all_orders_agree() {
        let of = |calls: &[&str], states: &[&str]| Again::of(&orders(calls), &orders(states));
        let ever = |calls, states| Again::Ever(calls, states);
        let [fast, slow] = [orders(&["1.618^n"]), orders(&["n"])].map(|mut it| it.remove(0));
        assert_eq!(of(&["1.618^n"], &["n"]), ever(fast, slow));
        assert_eq!(of(&["n * m"], &["n * m"]), Again::Bounded);
        assert_eq!(of(&["n", "n * log(n)"], &["n"]), Again::Unclear);
        assert_eq!(of(&[], &["n"]), Again::Unclear);
    }
}
