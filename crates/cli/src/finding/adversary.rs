//! How inputs that a search came to stand to what a function declares.

use landaulet_core::{Cost, Order, Point};

use crate::Failure;
use crate::finding::{Finding, Part, Verdict};
use crate::measured::tried::adversary::{Hard, Lead, Sought};
use crate::outcome::Outcome;

/// How many times as far above what is declared the largest input has to be as the smallest, to show
/// that the cost grows faster where no formula fits.
const BEHIND: f64 = 2.0;
/// The same where the measurements seem to agree with what is declared, or where some of the inputs
/// do not cost as much as smaller ones do.
const FAR_BEHIND: f64 = 8.0;
/// How many times as far it has to be at least where a formula fits. A factor of log n cannot be told
/// from what an allocator does now and then.
const CLOSE: f64 = 1.3;
/// Up to how many times as far it is not further at all, whatever formula fits.
const EVEN: f64 = 1.05;
/// The fewest inputs for that.
const ENOUGH: usize = 3;
/// The power of what is declared that the cost has to grow as at least beyond it, all the way.
const FASTER: f64 = 0.2;
/// The same that is enough in the end, where the cost does not grow ever faster. One that only starts
/// late seems to grow fast at first, but never so for long.
const SQUARED: f64 = 1.0;

/// What a search for dearer inputs says of a function.
pub(crate) struct Adversary {
    /// How many inputs it was called on.
    pub(crate) tried: usize,
    /// The dearest of them that says the most, if any costs more than the usual ones.
    pub(crate) found: Option<Found>,
}

/// Inputs found.
pub(crate) struct Found {
    pub(crate) hard: Hard,
    pub(crate) stands: Stands,
}

/// How they stand to the order declared for the dearest input.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Stands {
    /// They grow faster than the first, as the others. None if there are several sizes: these grew
    /// side by side, so which of them it is that costs more is not known.
    Faster(Order, Vec<Order>),
    /// They do not.
    Within(Order),
    Unclear(Order),
    /// Nothing is declared for it, and they grow like one of these.
    Undeclared(Vec<Order>),
}

impl Adversary {
    /// `judge` says how measurements stand to what is declared of the worst.
    pub(crate) fn of(
        sought: Sought,
        judge: impl Fn(Vec<Point>) -> Result<Vec<Finding>, Failure>,
    ) -> Result<Self, Failure> {
        let mut found = Vec::new();
        for hard in sought.hard {
            let findings = judge(hard.points.clone())?;
            let stands = findings.iter().find_map(Stands::of);
            let stands =
                stands.map(|stands| stands.by_far(&hard.points).given(hard.lead, &hard.points));
            found.extend(stands.map(|stands| Found { hard, stands }));
        }
        Ok(Self {
            tried: sought.tried,
            // The first of equals: those like the driver's own come first.
            found: found.into_iter().rev().max_by_key(Found::weight),
        })
    }

    /// Whether the declaration is wrong. Inputs unlike all that the driver makes do not show that:
    /// the function may not be meant for them.
    pub(crate) fn outcome(&self) -> Outcome {
        match &self.found {
            Some(found) if found.is_faster() && found.hard.unlike.is_empty() => Outcome::Broken,
            Some(_) | None => Outcome::Holds,
        }
    }
}

impl Found {
    pub(crate) fn is_faster(&self) -> bool {
        matches!(self.stands, Stands::Faster(..))
    }

    fn weight(&self) -> u8 {
        match self.stands {
            Stands::Faster(..) => 2,
            Stands::Unclear(_) => 1,
            Stands::Within(_) | Stands::Undeclared(_) => 0,
        }
    }
}

impl Stands {
    /// What grows exponentially does not do so evenly, as a rule, and neither does a small part that
    /// grows faster than the rest: no formula fits, and still it is plain that it grows faster than
    /// declared.
    fn by_far(self, points: &[Point]) -> Self {
        let beside = |order: &Order| Beside::all(points, order);
        match self {
            Self::Unclear(order) if leaves_behind(&beside(&order), BEHIND) => {
                Self::Faster(order, Vec::new())
            }
            Self::Within(order) if leaves_behind(&beside(&order), FAR_BEHIND) => {
                Self::Faster(order, Vec::new())
            }
            Self::Faster(order, _) if is_within(&beside(&order), EVEN) => Self::Within(order),
            Self::Faster(order, _) if is_within(&beside(&order), CLOSE) => Self::Unclear(order),
            stands @ (Self::Faster(..)
            | Self::Within(_)
            | Self::Unclear(_)
            | Self::Undeclared(_)) => stands,
        }
    }

    /// What grows faster than declared leaves the usual inputs behind. Where it does not, the
    /// measurements contradict each other, or only follow no formula: what stays as close to the
    /// order as to the usual inputs is as they are.
    fn given(self, lead: Lead, points: &[Point]) -> Self {
        match (self, lead) {
            (Self::Faster(order, _), Lead::Stays) => Self::Unclear(order),
            (Self::Unclear(order), Lead::Stays)
                if is_within(&Beside::all(points, &order), CLOSE) =>
            {
                Self::Within(order)
            }
            (stands, Lead::Grows | Lead::Stays) => stands,
        }
    }

    /// None if there is nothing to tell.
    fn of(finding: &Finding) -> Option<Self> {
        let is_faster = |part: &&Part| matches!(part.verdict, Verdict::Exceeds(_));
        let part = finding.parts.iter().find(is_faster);
        let part = part.or_else(|| finding.large().last())?;
        let is_single = |point: &Point| point.sizes().iter().nth(1).is_none();
        let orders = || {
            if part.points.iter().all(is_single) {
                part.orders()
            } else {
                Vec::new()
            }
        };
        Some(match &part.verdict {
            Verdict::Exceeds(order) => Self::Faster(order.clone(), orders()),
            Verdict::Holds(order) | Verdict::Bounded(order, _) => Self::Within(order.clone()),
            Verdict::Unclear(order) => Self::Unclear(order.clone()),
            Verdict::Undeclared => Self::Undeclared(orders()),
            Verdict::Untold(_) => return None,
        })
    }
}

/// What one input costs next to what an order says of its sizes.
#[derive(Clone, Copy)]
struct Beside {
    declared: f64,
    cost: f64,
}

impl Beside {
    /// Of all inputs, the smallest first. None at all if the order is of other sizes.
    fn all(points: &[Point], order: &Order) -> Vec<Self> {
        let declared = Cost::from(order);
        let beside = points.iter().map(|point| {
            let declared = declared.eval(point.sizes()).ok()?;
            let cost = point.cost();
            Some(Self { declared, cost })
        });
        let mut all = beside.collect::<Option<Vec<_>>>().unwrap_or_default();
        all.sort_by(|a, b| a.declared.total_cmp(&b.declared));
        all
    }

    fn times(self) -> f64 {
        self.cost / self.declared
    }
}

/// Whether the cost of the largest input is less than so many times as far from an order as that of the
/// smallest.
fn is_within(all: &[Beside], most: f64) -> bool {
    let ends = all.first().zip(all.last());
    ends.is_some_and(|(first, last)| {
        last.declared > first.declared && last.times() < first.times() * most
    })
}

/// Whether the cost grows away from an order, and ever faster or fast to the end, so that in the end
/// it is at least so many times as far from it as in the beginning.
fn leaves_behind(all: &[Beside], least: f64) -> bool {
    // An input that costs less than a smaller one says nothing of the dearest of its size.
    let mut dearest: Vec<Beside> = Vec::new();
    for one in all {
        if dearest.last().is_none_or(|last| one.cost > last.cost) {
            dearest.push(*one);
        }
    }
    let least = if dearest.len() == all.len() {
        least
    } else {
        FAR_BEHIND
    };
    let ends = dearest.first().zip(dearest.last());
    let is_far = ends.is_some_and(|(first, last)| last.times() >= first.times() * least);
    let powers: Vec<_> = dearest
        .iter()
        .zip(dearest.iter().skip(1))
        .map(|(a, b)| (b.times() / a.times()).ln() / (b.declared / a.declared).ln())
        .collect();
    let (former, latter) = powers.split_at(powers.len() / 2);
    let mean =
        |powers: &[f64]| powers.iter().sum::<f64>() / powers.iter().map(|_| 1.0).sum::<f64>();
    dearest.len() >= ENOUGH
        && is_far
        && powers.iter().all(|power| *power >= FASTER)
        && mean(latter) >= mean(former).min(SQUARED)
}

#[cfg(test)]
mod tests {
    use landaulet_core::{Formula, Point};

    use super::{BEHIND, Beside, CLOSE, FAR_BEHIND, Stands, is_within, leaves_behind};

    fn beside(order: &str, costs: &[(f64, f64)]) -> Vec<Beside> {
        let point = |&(n, cost): &(f64, f64)| Point::new([("n", n)].into_iter().collect(), cost);
        let points: Vec<_> = costs.iter().map(point).collect();
        let order = order.parse::<Formula>().unwrap().own_order();
        Beside::all(&points, &order)
    }

    fn is_behind(order: &str, least: f64, costs: &[(f64, f64)]) -> bool {
        leaves_behind(&beside(order, costs), least)
    }

    #[test]
    fn what_is_no_further_from_the_order_in_the_end_keeps_to_it() {
        let costs = [(64.0, 32085.0), (128.0, 63873.0), (256.0, 126_117.0)];
        let point = |(n, cost)| Point::new([("n", n)].into_iter().collect(), cost);
        let order = "n".parse::<Formula>().unwrap().own_order();
        let faster = Stands::Faster(order.clone(), Vec::new());
        assert_eq!(faster.by_far(&costs.map(point)), Stands::Within(order));
    }

    #[test]
    fn a_logarithm_more_is_too_little_to_tell() {
        let costs = |of: fn(f64) -> f64| [2048.0, 512.0, 1024.0].map(|n| (n, of(n)));
        assert!(is_within(
            &beside("n", &costs(|n| 40.0 * n * n.log2())),
            CLOSE
        ));
        assert!(!is_within(
            &beside("n", &costs(|n| 40.0 * n * n.sqrt())),
            CLOSE
        ));
        // Nothing is said of a cost that should not grow at all.
        assert!(!is_within(&beside("1", &costs(f64::log2)), CLOSE));
        assert!(!is_within(&beside("m", &costs(|n| n)), CLOSE));
    }

    #[test]
    fn what_explodes_unevenly_leaves_any_order_behind() {
        let costs = [(48.0, 6e5), (96.0, 2e8), (64.0, 3e6)];
        assert!(is_behind("n^2", FAR_BEHIND, &costs));
        // Larger ones on which it ends at once do not make up for it.
        let costs = [&costs[..], &[(112.0, 7e3), (160.0, 9e3)]].concat();
        assert!(is_behind("n^2", FAR_BEHIND, &costs));
        assert!(!is_behind("n^2", BEHIND, &costs[..2]));
        // Faster at first than later, and still far too fast.
        let costs = [
            (64.0, 9e3),
            (80.0, 4e4),
            (128.0, 1e6),
            (192.0, 9e6),
            (256.0, 6e7),
        ];
        assert!(is_behind("n^2", FAR_BEHIND, &costs));
        assert!(!is_behind("n^2", BEHIND, &[]));
    }

    #[test]
    fn a_small_part_that_grows_faster_leaves_the_others_behind() {
        let sizes = [512.0, 768.0, 1024.0, 1536.0, 2048.0];
        let costs = |of: fn(f64) -> f64| sizes.map(|n| (n, of(n)));
        assert!(is_behind("n", BEHIND, &costs(|n| 800.0 * n + 1.5 * n * n)));
        // It only starts late, and then grows as declared.
        assert!(!is_behind("n", BEHIND, &costs(|n| 9.0 * (n - 400.0))));
        assert!(!is_behind("n", BEHIND, &costs(|n| 9.0 * (n - 500.0))));
        assert!(!is_behind("n", BEHIND, &costs(|n| 800.0 * n + 9000.0)));
        assert!(!is_behind(
            "n^2",
            BEHIND,
            &costs(|n| 800.0 * n + 1.5 * n * n)
        ));
        // One of them is dear by chance.
        let mut costs = costs(|n| 800.0 * n);
        costs[4].1 *= 3.0;
        assert!(!is_behind("n", BEHIND, &costs));
    }
}
