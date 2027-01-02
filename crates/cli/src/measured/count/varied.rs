//! Calling a function on other inputs than those that the driver makes.

use std::collections::BTreeMap;
use std::fs::File;
use std::process::Stdio;
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use landaulet_core::{Case, Sizes};
use landaulet_protocol::{Counted, Description, Function, Given, Instead, Part, Run, Varying};

use super::{
    Backend, Counting, Driver, Isolation, Runs, Written, at_once, batch, float, steady, workers,
};
use crate::measured::native::{SHOWS, Sequence};

/// What counts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum By {
    /// What was asked for.
    Asked,
    /// Whatever is fastest: the driver itself, if it can.
    Fastest,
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

/// How to put other values into the inputs of a driver.
pub(super) struct Variation<'a> {
    /// None if there is no way.
    way: Option<Varying<'a>>,
    batch_marker: Option<&'a str>,
    /// What was found in the inputs of a run.
    seen: Mutex<BTreeMap<Vec<String>, Arc<[Sequence]>>>,
}

impl<'a> Variation<'a> {
    pub(super) fn of(description: &'a Description, backend: Backend, isolation: Isolation) -> Self {
        // A driver that counts itself does not count what is put into memory.
        let varying = description.varying();
        let way =
            varying.filter(|way| matches!(way, Varying::Giver(_)) || backend == Backend::Valgrind);
        // So many inputs are too many for a run of Valgrind each, unless that is asked for.
        let marker = description.batch_marker();
        let batch_marker = marker.filter(|_| isolation != Isolation::PerRun);
        Self {
            way,
            batch_marker,
            seen: Mutex::default(),
        }
    }

    pub(super) const fn batch_marker(&self) -> Option<&str> {
        self.batch_marker
    }
}

/// How long a call may keep the processor busy on values that are not the driver's own. Under
/// Valgrind it takes some fifty times as long.
const LONGEST: Duration = Duration::from_millis(100);
/// The same where hundreds of inputs are tried. One on which a small input takes longer is not worth
/// the minutes: there are others, hard enough to tell, that take less.
const LONGEST_TRIED: Duration = Duration::from_millis(10);
/// How long it may take in all, as one that waits for something does.
const LONGEST_WAIT: Duration = Duration::from_secs(5);
/// The longest that a call may take for more than one to be counted. What falls on one or the other
/// weighs nothing in one that takes longer, and many of those take minutes under Valgrind.
const LONGEST_REPEATED: Duration = Duration::from_micros(500);
/// The most calls to count where Valgrind does so, to tell what one costs. What the allocator does
/// now and then falls on one or the other.
const MOST_CALLS: u32 = 16;

impl Counting<'_> {
    /// Whether the driver counts faster than what was asked for, if not as well.
    pub(crate) fn leads(&self) -> bool {
        matches!(self.varying.way, Some(Varying::Giver(_))) && self.backend != Backend::Driver
    }

    /// Whether a call that takes too long is stopped. One that the driver makes among others is not.
    pub(crate) const fn stops_long_calls(&self) -> bool {
        matches!(self.varying.way, Some(Varying::Marker(_)))
    }

    /// Fails if it cannot, with the reason.
    pub(crate) fn can_vary(&self) -> Result<(), String> {
        let said = match self.varying.way {
            Some(Varying::Giver(_)) => return Ok(()),
            Some(Varying::Marker(marker)) => {
                let program = self.program.as_ref();
                if program.is_some_and(|program| program.shown(marker).is_some()) {
                    return Ok(());
                }
                format!(
                    "`--search` reads the inputs from the memory of the driver, which takes {SHOWS}"
                )
            }
            None => {
                "`--search` needs a driver that can put other values into its inputs, as one in \
                 Rust, C, C++, or Python 3.12 or later, does"
                    .to_owned()
            }
        };
        Err(said)
    }

    /// The sequences that the function is given on inputs of these sizes. None for one that the
    /// driver cannot make.
    pub(crate) fn given(
        &self,
        function: &Function,
        sizes: &[Sizes],
    ) -> Result<Vec<Option<Given>>, String> {
        at_once(sizes, |sizes| {
            let run = first(function, sizes);
            Ok(match self.varying.way {
                Some(Varying::Giver(_)) => self.driver.ask("given", &run).ok(),
                Some(Varying::Marker(_)) | None => self.sequences(&run, sizes).map(|sequences| {
                    let named = sequences.iter();
                    let named = named.filter_map(|it| Some((it.name.clone(), it.values()?)));
                    named.collect()
                }),
            })
        })
    }

    /// The sequences in the first input of a run, from memory.
    fn sequences(&self, run: &[String], sizes: &Sizes) -> Option<Arc<[Sequence]>> {
        let Some(Varying::Marker(marker)) = self.varying.way else {
            return None;
        };
        let seen = || {
            let seen = self.varying.seen.lock();
            seen.unwrap_or_else(PoisonError::into_inner)
        };
        if let Some(known) = seen().get(run) {
            return Some(Arc::clone(known));
        }
        let found = self
            .program
            .as_ref()?
            .shown(marker)?
            .sequences(run, sizes)?;
        let found: Arc<[Sequence]> = found.into();
        seen().insert(run.to_vec(), Arc::clone(&found));
        Some(found)
    }

    /// What to tell the driver to have these values in an input. None if they do not fit in.
    fn instead(&self, function: &Function, sizes: &Sizes, given: &Given) -> Option<Instead> {
        if matches!(self.varying.way, Some(Varying::Giver(_))) {
            return Some(Instead::Values(given.clone()));
        }
        let sequences = self.sequences(&first(function, sizes), sizes)?;
        let patches = given.iter().map(|(name, values)| {
            let sequence = sequences.iter().find(|it| it.name == *name)?;
            sequence.patches(values)
        });
        let patches: Vec<_> = patches.collect::<Option<_>>()?;
        Some(Instead::Bytes(patches.concat()))
    }

    /// What to tell the driver to leave an input as it is. Where it writes into memory, it is told
    /// so too, as it readies more then: only what is counted in the same way can be compared.
    const fn nothing(&self) -> Option<Instead> {
        match self.varying.way {
            Some(Varying::Marker(_)) => Some(Instead::Bytes(Vec::new())),
            Some(Varying::Giver(_)) | None => None,
        }
    }

    /// What a call costs on each input of some sizes, in which the sequences given took the place of
    /// its own. None where the function fails or does not end soon.
    pub(crate) fn costs_with(
        &self,
        by: By,
        function: &Function,
        inputs: &[(&Sizes, Option<&Given>)],
    ) -> Result<Vec<Option<f64>>, String> {
        let runs = inputs.iter().map(|(sizes, given)| {
            let instead = match given {
                Some(given) => Some(self.instead(function, sizes, given)?),
                None => self.nothing(),
            };
            Some(Runs::once(function, sizes, instead))
        });
        let runs: Vec<_> = runs.collect();
        let good: Vec<_> = runs.iter().flatten().collect();
        let mut costs = match self.varying.way {
            Some(Varying::Giver(_)) => self.costs_by_driver(by, &good)?,
            Some(Varying::Marker(_)) | None => {
                let (calls, longest) = match by {
                    By::Asked => (function.rounds().clamp(1, MOST_CALLS), LONGEST),
                    By::Fastest => (1, LONGEST_TRIED),
                };
                self.costs_by_valgrind(calls, longest, &good)?
            }
        }
        .into_iter();
        let cost = |runs: &Option<Runs>| runs.as_ref().and_then(|_| costs.next().flatten());
        Ok(runs.iter().map(cost).collect())
    }

    fn costs_by_driver(&self, by: By, runs: &[&Runs]) -> Result<Vec<Option<f64>>, String> {
        let steps = self.steps(runs)?;
        if by == By::Fastest || self.backend == Backend::Driver {
            return Ok(steps);
        }
        // Valgrind is not asked for those that end badly: that would end the others with them.
        let repeated = runs.iter().zip(&steps);
        let repeated = repeated.map(|(runs, steps)| Some(runs.repeated(calls((*steps)?))));
        self.count_good(&repeated.collect::<Vec<_>>())
    }

    fn costs_by_valgrind(
        &self,
        calls: u32,
        longest: Duration,
        runs: &[&Runs],
    ) -> Result<Vec<Option<f64>>, String> {
        let good = at_once(runs, |runs| {
            let took = self.driver.took(&runs.with(Part::Work, 1), longest);
            let repeated = |took| {
                let calls = if took > LONGEST_REPEATED { 1 } else { calls };
                runs.repeated(calls)
            };
            Ok(took.map(repeated))
        })?;
        self.count_good(&good)
    }

    /// What a call costs in each of the runs that there are.
    fn count_good(&self, runs: &[Option<Runs>]) -> Result<Vec<Option<f64>>, String> {
        let costs = self.count_each(&runs.iter().flatten().collect::<Vec<_>>())?;
        let mut costs = costs.into_iter();
        let cost = |runs: &Option<Runs>| {
            let runs = runs.as_ref()?;
            Some(costs.next()? / float(runs.from.into()))
        };
        Ok(runs.iter().map(cost).collect())
    }

    /// What a call costs as the driver counts it.
    fn steps(&self, runs: &[&Runs]) -> Result<Vec<Option<f64>>, String> {
        let each = runs.len().div_ceil(workers()).max(1);
        let chunks: Vec<_> = runs.chunks(each).collect();
        let counts = at_once(&chunks, |chunk| {
            let parts = [Part::Work, Part::Fresh];
            let of = |runs: &&Runs| parts.map(|part| runs.with(part, 1));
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

/// The arguments of a call on an input of the driver's own.
fn first(function: &Function, sizes: &Sizes) -> Vec<String> {
    let run = Run::new(
        function.name(),
        Case::Average,
        Part::Fresh,
        1,
        sizes.clone(),
    );
    run.to_args()
}

/// How long a program has kept the processor busy.
fn busy(program: u32) -> Duration {
    let told = std::fs::read_to_string(format!("/proc/{program}/schedstat"));
    let told = told.unwrap_or_default();
    let nanoseconds = told.split(' ').next().and_then(|it| it.parse().ok());
    Duration::from_nanos(nanoseconds.unwrap_or_default())
}

impl Driver {
    /// Whether a run ends well and soon.
    pub(super) fn ends(&self, run: &Run) -> bool {
        self.took(run, LONGEST).is_some()
    }

    /// How long a run kept the processor busy. None for one that does not end well and soon.
    fn took(&self, run: &Run, longest: Duration) -> Option<Duration> {
        let mut command = self.command();
        let mut child = steady(command.args(run.to_args()))
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .ok()?;
        let start = Instant::now();
        let mut took = Duration::ZERO;
        while start.elapsed() < LONGEST_WAIT && took < longest {
            match child.try_wait() {
                Ok(Some(status)) => return status.success().then_some(took),
                Ok(None) => thread::sleep(Duration::from_millis(1)),
                Err(_) => break,
            }
            // Nothing is told of one that has ended.
            took = took.max(busy(child.id()));
        }
        // It may have ended just now.
        _ = child.kill();
        _ = child.wait();
        None
    }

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
