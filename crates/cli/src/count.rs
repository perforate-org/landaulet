//! Counting the instructions of a driver's runs.

use std::collections::BTreeMap;
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Mutex, PoisonError};
use std::thread;

use landaulet_core::{Case, Sizes};
use landaulet_protocol::{Description, Function, Part, Run};

use crate::Failure;

/// Has the C library copy and fill memory with the same instructions whatever the length and the
/// machine's caches. Left to itself it changes to `rep movsb` at some length, each byte of which
/// Valgrind counts as an instruction.
const COPYING: &str = "glibc.cpu.x86_rep_movsb_threshold=0x7fffffffffff:\
    glibc.cpu.x86_rep_stosb_threshold=0x7fffffffffff:\
    glibc.cpu.x86_non_temporal_threshold=0x0fffffffffffffff";

/// The program that holds the functions.
pub(crate) struct Driver {
    program: String,
    arguments: Vec<String>,
    /// The runs counted: sums of calls in a row all start from the same.
    counted: Mutex<BTreeMap<Vec<String>, u64>>,
}

impl Driver {
    pub(crate) fn new(program: String, arguments: Vec<String>) -> Self {
        Self {
            program,
            arguments,
            counted: Mutex::default(),
        }
    }

    /// The functions it holds.
    pub(crate) fn describe(&self) -> Result<Description, Failure> {
        let output = Command::new(&self.program)
            .args(&self.arguments)
            .arg("describe")
            .output()
            .map_err(|error| format!("`{}` does not start: {error}", self.program))?;
        if !output.status.success() {
            let said = String::from_utf8_lossy(&output.stderr);
            return Err(format!("`{} describe` failed: {said}", self.program).into());
        }
        let read = serde_json::from_slice(&output.stdout);
        Ok(read.map_err(|error| format!("`{} describe`: {error}", self.program))?)
    }

    /// The instructions of a whole run of the program, the same for every run of a program that
    /// does the same.
    fn count(&self, run: &Run) -> Result<u64, String> {
        let counted = || self.counted.lock().unwrap_or_else(PoisonError::into_inner);
        let arguments = run.to_args();
        if let Some(count) = counted().get(&arguments) {
            return Ok(*count);
        }
        let count = self.count_anew(&arguments)?;
        counted().insert(arguments, count);
        Ok(count)
    }

    fn count_anew(&self, run: &[String]) -> Result<u64, String> {
        let output = Command::new("valgrind")
            .args(["--tool=callgrind", "--callgrind-out-file=/dev/null"])
            .arg(&self.program)
            .args(&self.arguments)
            .args(run)
            .env("GLIBC_TUNABLES", COPYING)
            // Python seeds the hashes of strings at random.
            .env("PYTHONHASHSEED", "0")
            .output()
            .map_err(|error| format!("`valgrind` does not start: {error}"))?;
        let said = String::from_utf8_lossy(&output.stderr);
        let count = said.lines().find_map(|line| {
            let (_, count) = line.split_once("Collected : ")?;
            count.trim().parse().ok()
        });
        let failed = || format!("`{}` failed: {said}", run.join(" "));
        count.filter(|_| output.status.success()).ok_or_else(failed)
    }
}

/// One cost to find.
pub(crate) enum Job<'a> {
    /// What a call of the function costs on an input.
    Call(&'a Function, Case, Sizes),
    /// What the first calls in a row cost together.
    Row(&'a Function, u32),
}

/// Finds the costs, several at a time: they are counts of instructions, so neighbours do not
/// disturb them.
pub(crate) fn costs(driver: &Driver, jobs: &[Job<'_>]) -> Result<Vec<f64>, Failure> {
    let next = AtomicUsize::new(0);
    let work = || {
        let mut done = Vec::new();
        while let Some((at, job)) = {
            let at = next.fetch_add(1, Ordering::Relaxed);
            jobs.get(at).map(|job| (at, job))
        } {
            done.push((at, cost(driver, job)?));
        }
        Ok::<_, String>(done)
    };
    let workers = thread::available_parallelism().map_or(1, usize::from);
    let mut costs = Vec::new();
    thread::scope(|scope| {
        let workers: Vec<_> = (0..workers).map(|_| scope.spawn(work)).collect();
        for worker in workers {
            let done = worker.join().map_err(|_| "a worker panicked".to_owned())?;
            costs.extend(done?);
        }
        Ok::<_, String>(())
    })?;
    costs.sort_by_key(|(at, _)| *at);
    Ok(costs.into_iter().map(|(_, cost)| cost).collect())
}

/// See the documentation of `landaulet_protocol`.
fn cost(driver: &Driver, job: &Job<'_>) -> Result<f64, String> {
    let (function, case, sizes, from, to) = match job {
        Job::Call(function, case, sizes) => {
            let rounds = function.rounds().max(1);
            (
                function,
                *case,
                sizes.clone(),
                rounds,
                rounds.saturating_mul(2),
            )
        }
        Job::Row(function, calls) => (function, Case::Amortized, Sizes::default(), 0, *calls),
    };
    let more = |part| -> Result<f64, String> {
        let count = |rounds| {
            let run = Run::new(function.name(), case, part, rounds, sizes.clone());
            driver.count(&run).map(float)
        };
        Ok(count(to)? - count(from)?)
    };
    let calls = match job {
        Job::Call(..) => f64::from(to.saturating_sub(from)),
        Job::Row(..) => 1.0,
    };
    Ok((more(Part::Work)? - more(Part::Fresh)?) / calls)
}

#[expect(
    clippy::as_conversions,
    clippy::cast_precision_loss,
    reason = "a count past 2^53 would take months to reach"
)]
fn float(count: u64) -> f64 {
    count as f64
}
