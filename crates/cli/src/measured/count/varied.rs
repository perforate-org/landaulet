//! Calling a function on other inputs than those that the driver makes.

use landaulet_core::{Case, Sizes};
use landaulet_protocol::{Counted, Function, Given, Part, Run};

use super::{Backend, Counting, Driver, Runs, Written, at_once, batch, float, steady, workers};
use std::fs::File;

/// What counts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum By {
    /// What was asked for.
    Asked,
    /// The driver itself, whatever was asked for.
    Driver,
}

/// How many steps to count at least. What Python does now and then, as making room or looking for
/// garbage, falls on one call or the other, and weighs little among so many.
const STEPS: f64 = 8192.0;
/// The most calls to count for that.
const CALLS: [u32; 4] = [1, 4, 16, 64];

/// How many calls of a function that takes this many steps to count.
fn calls(steps: f64) -> u32 {
    let is_enough = |calls: &&u32| steps * f64::from(**calls) >= STEPS;
    let enough = CALLS.iter().find(is_enough);
    enough.or(CALLS.last()).copied().unwrap_or(1)
}

impl Counting<'_> {
    /// Whether what was asked for is not the driver itself.
    pub(crate) fn counts_by(&self) -> By {
        match self.backend {
            Backend::Valgrind => By::Asked,
            Backend::Driver => By::Driver,
        }
    }

    /// Whether it can.
    pub(crate) fn can_vary(&self) -> bool {
        self.giver.is_some()
    }

    /// The sequences that the function is given on inputs of these sizes. None for one that the
    /// driver cannot make.
    pub(crate) fn given(
        &self,
        function: &Function,
        sizes: &[Sizes],
    ) -> Result<Vec<Option<Given>>, String> {
        at_once(sizes, |sizes| {
            let run = Run::new(
                function.name(),
                Case::Average,
                Part::Fresh,
                1,
                sizes.clone(),
            );
            Ok(self.driver.ask("given", &run.to_args()).ok())
        })
    }

    /// What a call costs on each input of some sizes, in which the sequences given took the place of
    /// its own. None where the function fails or does not end soon.
    pub(crate) fn costs_with(
        &self,
        by: By,
        function: &Function,
        inputs: &[(&Sizes, Option<&Given>)],
    ) -> Result<Vec<Option<f64>>, String> {
        let runs: Vec<_> = inputs
            .iter()
            .map(|(sizes, given)| Runs::once(function, sizes, *given))
            .collect();
        let steps = self.steps(&runs)?;
        if by == By::Driver || self.counts_by() == By::Driver {
            return Ok(steps);
        }
        // Valgrind is not asked for those that end badly: that would end the others with them.
        let good = runs.iter().zip(&steps);
        let good = good.filter_map(|(runs, steps)| Some(runs.repeated(calls((*steps)?))));
        let good: Vec<_> = good.collect();
        let costs = self.count_each(&good.iter().collect::<Vec<_>>())?;
        let mut costs = good
            .iter()
            .zip(costs)
            .map(|(runs, cost)| cost / float(runs.from.into()));
        let cost = |steps: Option<f64>| steps.and_then(|_| costs.next());
        Ok(steps.into_iter().map(cost).collect())
    }

    /// What a call costs as the driver counts it.
    fn steps(&self, runs: &[Runs]) -> Result<Vec<Option<f64>>, String> {
        let each = runs.len().div_ceil(workers()).max(1);
        let chunks: Vec<_> = runs.chunks(each).collect();
        let counts = at_once(&chunks, |chunk| {
            let parts = [Part::Work, Part::Fresh];
            let of = |runs: &Runs| parts.map(|part| runs.with(part, 1));
            let runs: Vec<_> = chunk.iter().flat_map(of).collect();
            self.driver.count_each(&runs)
        })?;
        let counts: Vec<_> = counts.into_iter().flatten().collect();
        let cost = |pair: &[Option<Counted>]| match pair {
            [Some(work), Some(fresh)] => {
                Some(float(work.instructions()) - float(fresh.instructions()))
            }
            _ => None,
        };
        Ok(counts.chunks(2).map(cost).collect())
    }
}

impl Driver {
    /// What the driver counts in each of the runs. None for one that fails.
    pub(crate) fn count_each(&self, runs: &[Run]) -> Result<Vec<Option<Counted>>, String> {
        let output = self.answer("counts", &batch::encode_runs(runs)?)?;
        let lines = output.lines().map(serde_json::from_str);
        let counts: Vec<_> = lines
            .collect::<Result<_, _>>()
            .map_err(|error| format!("`counts`: {error}"))?;
        if counts.len() == runs.len() {
            Ok(counts)
        } else {
            Err("`counts` does not answer for every run".to_owned())
        }
    }

    /// What it prints when it is given a command and a text to read.
    fn answer(&self, command: &str, text: &str) -> Result<String, String> {
        let failed = |error: std::io::Error| format!("`{command}` failed: {error}");
        // Read from a file: it may answer before it has read all.
        let written = Written::new();
        std::fs::write(&written.0, text).map_err(failed)?;
        let output = steady(self.command().arg(command))
            .stdin(File::open(&written.0).map_err(failed)?)
            .output()
            .map_err(failed)?;
        if !output.status.success() {
            let said = String::from_utf8_lossy(&output.stderr);
            return Err(format!("`{command}` failed: {said}"));
        }
        String::from_utf8(output.stdout).map_err(|error| error.to_string())
    }
}
