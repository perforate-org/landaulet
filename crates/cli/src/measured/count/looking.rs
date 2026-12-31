//! Looking at what the calls within a function are given and give.

mod shares;

use std::collections::{BTreeMap, BTreeSet};

use landaulet_core::{Case, Point, Sizes};
use landaulet_protocol::{Function, Part, Run};

use super::trace::Trace;
use super::{Counting, Wanted, at_once};
use crate::measured::native::{Program, Watched};
use crate::measured::observed::may_scan;
use crate::measured::seen::Observed;
use shares::Shares;

impl Counting<'_> {
    /// What the calls within the function do on its usual inputs, given what it cost on them.
    /// Nothing if there is no telling.
    pub(crate) fn observe(
        &self,
        function: &Function,
        average: &[Point],
    ) -> Result<Vec<(Sizes, Observed)>, String> {
        let points: Vec<_> = function.points().collect();
        let run = |part, sizes: &Sizes| {
            Run::new(function.name(), Case::Average, part, 1, sizes.clone()).to_args()
        };
        if self.observer.is_some() {
            return at_once(&points, |sizes| {
                let observed = self.driver.ask("observe", &run(Part::Work, sizes))?;
                Ok((sizes.clone(), observed))
            });
        }
        let (Some(program), Some(largest)) = (&self.program, points.last()) else {
            return Ok(Vec::new());
        };
        let traces = at_once(&[Part::Work, Part::Fresh], |part| {
            let (_, trace) = self.run_valgrind(&run(*part, largest), Wanted::Trace)?;
            trace.ok_or_else(|| "callgrind wrote nothing".to_owned())
        })?;
        let Ok([work, fresh]) = <[Trace; 2]>::try_from(traces) else {
            return Ok(Vec::new());
        };
        let shares = Shares::new(work, fresh);
        let Some(all) = Look::at(program, &shares, &shares.symbols()) else {
            return Ok(Vec::new());
        };
        // How often each is called there is known, so nothing is looked at for nothing.
        let at_largest = Look::at(program, &shares, &shares.seldom(&all.watched.symbols()));
        let look_at = |sizes: &Sizes| {
            if sizes == largest {
                at_largest.as_ref()
            } else {
                Some(&all)
            }
        };
        let seen_on = |sizes: &Sizes, each: Option<BTreeMap<String, f64>>| {
            let look = look_at(sizes)?;
            let each = each.as_ref().unwrap_or(&look.each);
            let observed = look.watched.observe(&run(Part::Work, sizes), each)?;
            let cost = average.iter().find(|point| point.sizes() == sizes);
            Some((sizes.clone(), observed.with_cost(cost.map(Point::cost))))
        };
        let seen = at_once(&points, |sizes| Ok(seen_on(sizes, None)))?;
        let seen: Vec<_> = seen.into_iter().flatten().collect();
        if !may_scan(&seen) {
            return Ok(seen);
        }
        // So far a call costs on all of them what it does on the largest.
        let seen = at_once(&points, |sizes| {
            let (_, trace) = self.run_valgrind(&run(Part::Work, sizes), Wanted::Trace)?;
            let each = trace.zip(look_at(sizes)).map(|(trace, look)| {
                Shares::new(trace, Trace::default()).each(&look.watched.symbols())
            });
            Ok(seen_on(sizes, each))
        })?;
        Ok(seen.into_iter().flatten().collect())
    }
}

impl Counting<'_> {
    /// The path of the program, if its functions can be looked at from outside.
    pub(crate) fn watchable(&self) -> Option<&str> {
        self.program.as_ref().map(|_| self.driver.program.as_str())
    }

    /// Which of the symbols a function has, the one in which most runs, and then the functions that
    /// it leads to: each once in each call of the one before, with but for one in a hundred
    /// instructions all in it. Each has beside it what runs in it.
    pub(crate) fn leads(
        &self,
        function: &Function,
        sizes: &Sizes,
        symbols: &BTreeSet<String>,
    ) -> Result<Vec<(String, u64)>, String> {
        let run = Run::new(function.name(), Case::Average, Part::Work, 1, sizes.clone());
        let (_, trace) = self.run_valgrind(&run.to_args(), Wanted::Trace)?;
        let shares = Shares::new(trace.unwrap_or_default(), Trace::default());
        let mut found: Vec<(String, u64)> = shares.dearest(symbols).into_iter().collect();
        while let Some((last, _)) = found.last()
            && let Some(next) = shares.only_call(last)
            && !found.iter().any(|(known, _)| *known == next.0)
        {
            found.push(next);
        }
        Ok(found)
    }

    /// What the functions with the symbols do on each of the inputs. None where that is not seen.
    pub(crate) fn see(
        &self,
        function: &Function,
        case: Case,
        inputs: &[Sizes],
        symbols: &BTreeSet<String>,
    ) -> Result<Vec<Option<Observed>>, String> {
        let watched = self.program.as_ref().and_then(|it| it.watch(symbols));
        at_once(inputs, |sizes| {
            let run = Run::new(function.name(), case, Part::Work, 1, sizes.clone()).to_args();
            Ok(watched
                .as_ref()
                .and_then(|it| it.observe(&run, &BTreeMap::new())))
        })
    }
}

/// Functions to look at.
struct Look<'a> {
    watched: Watched<'a>,
    /// What a call of each costs by itself.
    each: BTreeMap<String, f64>,
}

impl<'a> Look<'a> {
    fn at(program: &'a Program, shares: &Shares, symbols: &BTreeSet<String>) -> Option<Self> {
        let watched = program.watch(symbols)?;
        let each = shares.each(&watched.symbols());
        Some(Self { watched, each })
    }
}
