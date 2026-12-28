//! Which of many calls in a row cost far more than the others, and how often one does.

use landaulet_core::Point;
use landaulet_protocol::Function;

use super::SUMS;
use super::calls::{Calls, Dear, usual};
use crate::Failure;
use crate::measured::count::{Counting, Job, costs};

/// How many times what is usual a dear call costs.
const DEAR: f64 = 2.0;

/// How many dear calls to look for, the last ones, to see how much one costs.
const ENOUGH: usize = 4;

/// How many to look for in the shorter rows.
const FEW: usize = 2;

/// At how many numbers of calls to look how much a dear one costs, to see how that grows.
const ENDS: usize = 4;

/// How many calls there are for each dear one.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Pace {
    pub(crate) calls: f64,
    /// By how much that may be off, as a standard error.
    pub(crate) error: f64,
}

/// The calls at the end of a row, where some may cost far more than the others.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Again {
    /// How many calls were looked at, the last of the row.
    pub(crate) among: u32,
    /// The dear ones among them.
    pub(crate) dear: Vec<Dear>,
    /// In how many calls there is a dear one, by what the whole second half of the row costs.
    pub(crate) pace: Option<Pace>,
    /// What a dear one costs more than the others, by the size at the end of a row.
    pub(crate) extra: Vec<Point>,
}

impl Again {
    /// Looks at the end of the longest row, and for how much a dear call costs at those of others.
    /// None for a function that is not called in a row.
    pub(super) fn find(
        counting: &Counting<'_>,
        function: &Function,
    ) -> Result<Option<Self>, Failure> {
        let mut rows: Vec<_> = function.rows().filter(|(to, _)| *to >= 16).collect();
        let Some((longest, sizes)) = rows.pop() else {
            return Ok(None);
        };
        let seen = Seen::at_the_end(counting, function, longest, ENOUGH)?;
        let mut again = Self {
            among: longest.saturating_sub(seen.from()),
            dear: seen.dear().iter().map(|it| it.dear()).collect(),
            pace: seen.pace(counting, function, longest)?,
            extra: Vec::new(),
        };
        let Some(extra) = seen.extra() else {
            return Ok(Some(again));
        };
        again.extra.push(Point::new(sizes, extra));
        for (to, sizes) in rows.into_iter().rev().take(ENDS.saturating_sub(1)) {
            let extra = Seen::at_the_end(counting, function, to, FEW)?.extra();
            again
                .extra
                .extend(extra.map(|extra| Point::new(sizes, extra)));
        }
        again.extra.reverse();
        Ok(Some(again))
    }
}

/// The calls at the end of a row, in groups.
struct Seen {
    groups: Vec<Calls>,
    /// How many sums were counted.
    sums: usize,
}

impl Seen {
    /// Looks at more and more calls before the end, until there are enough dear ones among them or
    /// half of the row is seen: before that, a call may cost something else.
    fn at_the_end(
        counting: &Counting<'_>,
        function: &Function,
        to: u32,
        enough: usize,
    ) -> Result<Self, Failure> {
        let sum = |calls: &u32| Job::Row(function, *calls);
        // One by one at first, or what is dear every few calls would seem usual.
        let ends: Vec<_> = (to.saturating_sub(8)..=to).collect();
        let sums = costs(counting, &ends.iter().map(sum).collect::<Vec<_>>())?;
        let steps = ends.iter().zip(&sums).zip(ends.iter().zip(&sums).skip(1));
        let groups = steps.map(|((from, before), (to, sum))| Calls {
            from: *from,
            to: *to,
            before: *before,
            cost: sum - before,
        });
        let mut seen = Self {
            groups: groups.collect(),
            sums: sums.len(),
        };
        while seen.dear().len() < enough && seen.from() > to / 2 && seen.sums < SUMS {
            seen.look_before(counting, function, to)?;
        }
        Ok(seen)
    }

    /// Looks at as many calls again, those before.
    fn look_before(
        &mut self,
        counting: &Counting<'_>,
        function: &Function,
        to: u32,
    ) -> Result<(), Failure> {
        let end = self.from();
        let from = end.saturating_sub(to.saturating_sub(end));
        let sums = costs(
            counting,
            &[Job::Row(function, from), Job::Row(function, end)],
        )?;
        if let [before, sum] = sums.as_slice() {
            self.sums = self.sums.saturating_add(1);
            self.groups.push(Calls {
                from,
                to: end,
                before: *before,
                cost: sum - before,
            });
        }
        self.halve(counting, function)
    }

    /// Halves the groups that seem to hide a dear call, until each such call is alone.
    fn halve(&mut self, counting: &Counting<'_>, function: &Function) -> Result<(), Failure> {
        loop {
            let usual = usual(&self.groups);
            let hides = |group: &Calls| group.count() > 1 && is_dear(group.without(usual), usual);
            let (split, rest): (Vec<_>, Vec<_>) = self.groups.iter().copied().partition(hides);
            if split.is_empty() || self.sums >= SUMS {
                return Ok(());
            }
            self.sums = self.sums.saturating_add(split.len());
            let jobs = split.iter().map(|group| Job::Row(function, group.middle()));
            let sums = costs(counting, &jobs.collect::<Vec<_>>())?;
            let halved = split.into_iter().zip(sums);
            self.groups = rest;
            self.groups
                .extend(halved.flat_map(|(group, sum)| group.halves(sum)));
        }
    }

    /// The call after which those looked at start.
    fn from(&self) -> u32 {
        self.groups
            .iter()
            .map(|group| group.from)
            .min()
            .unwrap_or(0)
    }

    fn dear(&self) -> Vec<Calls> {
        let usual = usual(&self.groups);
        let dear = |group: &&Calls| group.count() == 1 && is_dear(group.cost, usual);
        self.groups.iter().filter(dear).copied().collect()
    }

    /// What a dear call costs more than the others do on average. None without one.
    fn extra(&self) -> Option<f64> {
        let dear = Mean::of(&self.dear())?;
        Some(dear.each - self.others()?.each)
    }

    /// What those that are not dear cost.
    fn others(&self) -> Option<Mean> {
        let usual = usual(&self.groups);
        let hides = |group: &&Calls| !is_dear(group.without(usual), usual);
        Mean::of(
            &self
                .groups
                .iter()
                .filter(hides)
                .copied()
                .collect::<Vec<_>>(),
        )
    }

    /// What the second half of the row costs more than if no call were dear says how many are.
    fn pace(
        &self,
        counting: &Counting<'_>,
        function: &Function,
        to: u32,
    ) -> Result<Option<Pace>, Failure> {
        let half = to / 2;
        let sums = costs(
            counting,
            &[Job::Row(function, half), Job::Row(function, to)],
        )?;
        let means = Mean::of(&self.dear()).zip(self.others());
        let (&[before, sum], Some((dear, others))) = (sums.as_slice(), means) else {
            return Ok(None);
        };
        let calls = f64::from(to.saturating_sub(half));
        let (extra, all) = (dear.each - others.each, sum - before - others.each * calls);
        let off = (dear.error / extra).hypot(others.error * calls / all);
        let pace = calls * extra / all;
        Ok((all > 0.0).then_some(Pace {
            calls: pace,
            error: pace * off,
        }))
    }
}

/// What each of some calls costs.
struct Mean {
    each: f64,
    /// By how much that may be off for all the calls that are like them, as a standard error.
    error: f64,
}

impl Mean {
    /// None of no calls.
    fn of(groups: &[Calls]) -> Option<Self> {
        let calls: f64 = groups.iter().map(|group| f64::from(group.count())).sum();
        let each = groups.iter().map(|group| group.cost).sum::<f64>() / calls;
        let off = |group: &Calls| f64::from(group.count()) * (group.each() - each).powi(2);
        let squares: f64 = groups.iter().map(off).sum();
        let groups: f64 = groups.iter().map(|_| 1.0).sum();
        // One alone says nothing of how much they differ.
        let error = match groups {
            0.0 => return None,
            1.0 => each,
            _ => (squares / calls / (groups - 1.0)).sqrt(),
        };
        Some(Self { each, error })
    }
}

fn is_dear(cost: f64, usual: f64) -> bool {
    cost >= DEAR * usual.max(1.0)
}
