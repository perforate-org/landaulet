//! What a function's own behaviour says of how it could do with less, whatever it is called: two
//! counts of which one can be saved down to the other.

use landaulet_core::{Metric, Order, Sizes};

use crate::finding::{MetricFinding, Part, large, points};

/// How many times as many there must be for each at the largest input as at the smallest, to say
/// that they become ever more. Two formulas close to each other can differ in order by chance.
const MORE: f64 = 2.0;

/// What is counted.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Kind {
    /// How often a state was solved, against how many there are: a subproblem solved before need not
    /// be solved again. Not how often one was asked for, as each may well ask for ever more others.
    Overlap,
    /// The nodes of a search, against those that led to a result: only the others can be pruned.
    Headroom,
    /// The elements that calls went through in data that was the same for several, against those that
    /// it holds: what is known of the data after the first call can be kept.
    Rescan,
}

/// The one count set against the other.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Signature {
    pub(crate) kind: Kind,
    pub(crate) growth: Growth,
    /// The input where there are the most.
    pub(crate) at: Sizes,
    /// How many there are.
    pub(crate) all: f64,
    /// How many of them are needed.
    pub(crate) needed: f64,
}

/// How all of them grow next to those needed.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Growth {
    /// All as the first, those needed as the second, which is slower.
    Faster(Order, Order),
    /// There are no more than some number of times as many, whatever the input.
    Bounded,
    /// The measurements do not tell.
    Unclear,
    /// None was needed on any input.
    NoneNeeded,
}

/// Both counts on an input.
struct Counts<'a> {
    at: &'a Sizes,
    all: f64,
    needed: f64,
}

impl Kind {
    pub(crate) const ALL: [Self; 3] = [Self::Overlap, Self::Headroom, Self::Rescan];

    /// What counts all of them, and what those needed.
    pub(crate) fn metrics(self) -> [Metric; 2] {
        match self {
            Self::Overlap => [Metric::Solved, Metric::States],
            Self::Headroom => [Metric::Nodes, Metric::Live],
            Self::Rescan => [Metric::Scanned, Metric::Elements],
        }
    }
}

impl Signature {
    /// Those of which the driver counts both.
    pub(crate) fn all(metrics: &[MetricFinding]) -> Vec<Self> {
        let of = |kind| Self::of(kind, metrics);
        Kind::ALL.into_iter().filter_map(of).collect()
    }

    fn of(kind: Kind, metrics: &[MetricFinding]) -> Option<Self> {
        let find = |metric| metrics.iter().find(|finding| finding.metric == metric);
        let [all, needed] = kind.metrics().map(find);
        let (all, needed) = (all?, needed?);
        let counts: Vec<_> = counts(all, needed).collect();
        let most = counts.iter().max_by(|a, b| a.all.total_cmp(&b.all))?;
        Some(Self {
            kind,
            growth: match Growth::of(&orders(all), &orders(needed)) {
                _ if counts.iter().all(|counts| counts.needed <= 0.0) => Growth::NoneNeeded,
                Growth::Faster(..) if !become_more(&counts) => Growth::Unclear,
                growth @ (Growth::Faster(..)
                | Growth::Bounded
                | Growth::Unclear
                | Growth::NoneNeeded) => growth,
            },
            at: most.at.clone(),
            all: most.all,
            needed: most.needed,
        })
    }
}

impl Growth {
    /// What all the orders that the measurements allow agree on.
    fn of(all: &[Order], needed: &[Order]) -> Self {
        let (Some(first), Some(second)) = (all.first(), needed.first()) else {
            return Self::Unclear;
        };
        let agree = |holds: fn(&Order, &Order) -> bool| {
            all.iter()
                .all(|all| needed.iter().all(|needed| holds(all, needed)))
        };
        if agree(Order::is_within) {
            Self::Bounded
        } else if agree(|all, needed| needed.is_within(all) && !all.is_within(needed)) {
            Self::Faster(first.clone(), second.clone())
        } else {
            Self::Unclear
        }
    }
}

/// Whether there are clearly more for each one needed at the largest input than at the smallest,
/// of those where any is.
fn become_more(counts: &[Counts<'_>]) -> bool {
    let some = || counts.iter().filter(|counts| counts.needed > 0.0);
    let least = some().min_by(|a, b| a.all.total_cmp(&b.all));
    let most = some().max_by(|a, b| a.all.total_cmp(&b.all));
    let times = |counts: &Counts<'_>| counts.all / counts.needed;
    least
        .zip(most)
        .is_some_and(|(least, most)| times(most) >= times(least) * MORE)
}

fn counts<'a>(
    all: &'a MetricFinding,
    needed: &'a MetricFinding,
) -> impl Iterator<Item = Counts<'a>> {
    points(&all.parts).filter_map(|point| {
        let mut needed = points(&needed.parts);
        let needed = needed.find(|needed| needed.sizes() == point.sizes())?;
        (point.cost() > 0.0).then(|| Counts {
            at: point.sizes(),
            all: point.cost(),
            needed: needed.cost(),
        })
    })
}

/// How a metric may grow, by the measurements alone.
fn orders(finding: &MetricFinding) -> Vec<Order> {
    let allowed = large(&finding.parts).flat_map(Part::allowed);
    allowed.map(|cost| cost.order()).collect()
}

#[cfg(test)]
mod tests {
    use landaulet_core::{Formula, Order, Sizes};

    use super::{Counts, Growth, become_more};

    fn orders(texts: &[&str]) -> Vec<Order> {
        let read = |text: &&str| text.parse::<Formula>().unwrap().own_order();
        texts.iter().map(read).collect()
    }

    #[test]
    fn counts_are_told_apart_only_where_all_orders_agree() {
        let of = |all: &[&str], needed: &[&str]| Growth::of(&orders(all), &orders(needed));
        let faster = |all, needed| Growth::Faster(all, needed);
        let [fast, slow] = [orders(&["1.618^n"]), orders(&["n"])].map(|mut it| it.remove(0));
        assert_eq!(of(&["1.618^n"], &["n"]), faster(fast, slow));
        assert_eq!(of(&["n * m"], &["n * m"]), Growth::Bounded);
        assert_eq!(of(&["n", "n * log(n)"], &["n"]), Growth::Unclear);
        assert_eq!(of(&[], &["n"]), Growth::Unclear);
    }

    #[test]
    fn inputs_without_any_needed_do_not_say_that_they_become_more() {
        let at = Sizes::default();
        let more = |counts: &[(f64, f64)]| {
            let counts = counts.iter().map(|&(all, needed)| Counts {
                at: &at,
                all,
                needed,
            });
            become_more(&counts.collect::<Vec<_>>())
        };
        assert!(more(&[(10.0, 5.0), (100.0, 5.0)]));
        assert!(!more(&[(10.0, 5.0), (100.0, 40.0)]));
        assert!(!more(&[(10.0, 5.0), (100.0, 0.0)]));
    }
}
