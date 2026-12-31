//! Looking at what the calls within a function are given and give.

mod shares;

use std::collections::{BTreeMap, BTreeSet};

use landaulet_core::{Case, Point, Sizes};
use landaulet_protocol::{Function, Part, Run};

use super::trace::Trace;
use super::{Counting, Wanted, at_once};
use crate::measured::native::{Program, Watched};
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
        let seen = at_once(&points, |sizes| {
            let look = if *sizes == *largest {
                at_largest.as_ref()
            } else {
                Some(&all)
            };
            let cost = average.iter().find(|point| point.sizes() == sizes);
            let observed = look.and_then(|look| {
                let run = run(Part::Work, sizes);
                look.watched.observe(&run, &look.each)
            });
            let observed = observed.map(|it| it.with_cost(cost.map(Point::cost)));
            Ok((sizes.clone(), observed))
        })?;
        let seen = seen.into_iter();
        Ok(seen.filter_map(|(sizes, it)| Some((sizes, it?))).collect())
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
