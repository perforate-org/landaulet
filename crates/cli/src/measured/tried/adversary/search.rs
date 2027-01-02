//! The search for the plan whose input costs the most.

use std::collections::{BTreeMap, BTreeSet};

use landaulet_protocol::Given;

use super::plan::{Made, Plan, Usual};
use crate::Failure;

/// How many plans to go on from at once: the dearest whose inputs are like the usual ones, and the
/// dearest of all.
const BEAM: usize = 6;
/// How many times to add a step.
const DEPTH: usize = 4;
/// The share of the cost of the dearest from which on the plan with the least to say is taken.
const ABOUT_AS_DEAR: f64 = 0.75;
/// How much dearer than the usual input one must be to be worth a word.
pub(super) const DEARER: f64 = 1.05;

/// Which inputs a plan may make.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    /// Those that are like the driver's own in all that these have in common.
    Like,
    Any,
}

/// What an input made by a plan costs.
struct Tried {
    cost: f64,
    kind: Kind,
}

/// The plans tried on one input.
pub(super) struct Search<'a, F> {
    usual: &'a Usual,
    input: &'a Given,
    /// What each of some inputs costs, and None for one that the function cannot be given.
    costs: F,
    /// None for one that came to nothing.
    tried: BTreeMap<Plan, Option<Tried>>,
}

impl<'a, F: Fn(&[Given]) -> Result<Vec<Option<f64>>, Failure>> Search<'a, F> {
    pub(super) fn new(usual: &'a Usual, input: &'a Given, costs: F) -> Self {
        Self {
            usual,
            input,
            costs,
            tried: BTreeMap::new(),
        }
    }

    /// What each plan costs.
    pub(super) fn costs(&self) -> BTreeMap<Plan, f64> {
        let known = self.tried.iter();
        let costs = known.filter_map(|(plan, tried)| Some((plan.clone(), tried.as_ref()?.cost)));
        costs.collect()
    }

    /// Tries sorted sequences, and these plans.
    pub(super) fn start(&mut self, plans: impl IntoIterator<Item = Plan>) -> Result<(), Failure> {
        let starts = self.usual.starts().into_iter();
        self.try_all(starts.chain(plans).collect())
    }

    /// Goes on from the dearest again and again.
    pub(super) fn go_on(&mut self) -> Result<(), Failure> {
        for _ in 0..DEPTH {
            let mut next: Vec<_> = self.dearest(Kind::Like).take(BEAM).collect();
            next.extend(self.dearest(Kind::Any).take(BEAM / 2));
            let next = next
                .into_iter()
                .flat_map(|(plan, _)| self.usual.next(plan))
                .collect();
            self.try_all(next)?;
        }
        Ok(())
    }

    fn try_all(&mut self, plans: Vec<Plan>) -> Result<(), Failure> {
        let mut new: BTreeMap<Plan, Made> = BTreeMap::new();
        for plan in plans {
            if self.tried.contains_key(&plan) {
                continue;
            }
            match self.usual.make(&plan, self.input) {
                Some(made) => _ = new.insert(plan, made),
                None => _ = self.tried.insert(plan, None),
            }
        }
        let inputs: Vec<_> = new.values().map(|made| made.given.clone()).collect();
        let costs = (self.costs)(&inputs)?;
        for ((plan, made), cost) in new.into_iter().zip(costs) {
            let kind = if made.unlike.is_empty() {
                Kind::Like
            } else {
                Kind::Any
            };
            self.tried
                .insert(plan, cost.map(|cost| Tried { cost, kind }));
        }
        Ok(())
    }

    /// The plans that may be taken with what they cost, the dearest first and of equally dear ones
    /// the simplest.
    fn dearest(&self, kind: Kind) -> impl Iterator<Item = (&Plan, f64)> {
        let known = self.tried.iter();
        let known = known.filter_map(|(plan, tried)| Some((plan, tried.as_ref()?)));
        let of_kind = known.filter(|(_, tried)| kind == Kind::Any || tried.kind == kind);
        let mut plans: Vec<_> = of_kind.map(|(plan, tried)| (plan, tried.cost)).collect();
        plans.sort_by(|(a, dear), (b, dearer)| {
            let simpler = || a.length().cmp(&b.length());
            dearer.total_cmp(dear).then_with(simpler)
        });
        plans.into_iter()
    }

    /// The dearest that are like the usual inputs, and the dearest of all. Beside each stands the
    /// dearest of those that are only sorted: what it costs may be easier to make out.
    pub(super) fn bests(&mut self, usual: f64) -> Result<Vec<Plan>, Failure> {
        let mut plans = Vec::new();
        for kind in [Kind::Like, Kind::Any] {
            plans.extend(self.best(kind, |_| true, usual)?);
            plans.extend(self.best(kind, Plan::is_sorted, usual)?);
        }
        let mut seen = BTreeSet::new();
        plans.retain(|plan| seen.insert(plan.clone()));
        Ok(plans)
    }

    /// The simplest of some plans that are about as dear as the dearest of them, if that costs more
    /// than the usual input.
    fn best(
        &mut self,
        kind: Kind,
        is_one: impl Fn(&Plan) -> bool,
        usual: f64,
    ) -> Result<Option<Plan>, Failure> {
        let of = |(plan, _): &(&Plan, f64)| is_one(plan);
        let Some((_, most)) = self.dearest(kind).find(of) else {
            return Ok(None);
        };
        if most <= usual * DEARER {
            return Ok(None);
        }
        let least = (most * ABOUT_AS_DEAR).max(usual * DEARER);
        let mut length = usize::MAX;
        loop {
            let about = self.dearest(kind).filter(of);
            let about = about.filter(|(_, cost)| *cost >= least);
            let Some((plan, _)) = about.min_by_key(|(plan, _)| plan.length()) else {
                return Ok(None);
            };
            if plan.length() >= length {
                return Ok(Some(plan.clone()));
            }
            length = plan.length();
            let simpler = plan.simpler().collect();
            self.try_all(simpler)?;
        }
    }
}
