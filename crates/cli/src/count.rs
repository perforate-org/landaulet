//! Counting the instructions of a driver's runs.

use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::thread;

use landaulet_core::{Case, Point, Sizes};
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
}

impl Driver {
    pub(crate) fn new(program: String, arguments: Vec<String>) -> Self {
        Self { program, arguments }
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
        let output = Command::new("valgrind")
            .args(["--tool=callgrind", "--callgrind-out-file=/dev/null"])
            .arg(&self.program)
            .args(&self.arguments)
            .args(run.to_args())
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
        let failed = || format!("`{}` failed: {said}", run.to_args().join(" "));
        count.filter(|_| output.status.success()).ok_or_else(failed)
    }
}

/// One cost to find: a function on one input.
struct Job<'a> {
    function: &'a Function,
    case: Case,
    sizes: Sizes,
}

/// What a function cost on its usual inputs and on its dearest.
pub(crate) struct Measured {
    pub(crate) average: Vec<Point>,
    pub(crate) worst: Vec<Point>,
}

/// Measures every function given, several runs at a time: they count instructions, so neighbours
/// do not disturb them.
pub(crate) fn count(driver: &Driver, functions: &[&Function]) -> Result<Vec<Measured>, Failure> {
    let jobs: Vec<_> = functions
        .iter()
        .flat_map(|function| jobs(function))
        .collect();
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
            costs.extend(
                worker
                    .join()
                    .map_err(|_| "a worker panicked".to_owned())??,
            );
        }
        Ok::<_, String>(())
    })?;
    costs.sort_by_key(|(at, _)| *at);
    let mut points = jobs
        .iter()
        .zip(costs)
        .map(|(job, (_, cost))| Point::new(job.sizes.clone(), cost));
    let measured = functions.iter().map(|function| Measured {
        average: points.by_ref().take(function.points().count()).collect(),
        worst: points
            .by_ref()
            .take(function.worst_points().count())
            .collect(),
    });
    Ok(measured.collect())
}

fn jobs(function: &Function) -> impl Iterator<Item = Job<'_>> {
    let average = function.points().map(|sizes| (Case::Average, sizes));
    let worst = function.worst_points().map(|sizes| (Case::Worst, sizes));
    average.chain(worst).map(|(case, sizes)| Job {
        function,
        case,
        sizes,
    })
}

/// What one call costs: see the documentation of `landaulet_protocol`.
fn cost(driver: &Driver, job: &Job<'_>) -> Result<f64, String> {
    let rounds = job.function.rounds().max(1);
    let more = |part| -> Result<f64, String> {
        let count = |rounds| {
            let sizes = job.sizes.clone();
            driver.count(&Run::new(
                job.function.name(),
                job.case,
                part,
                rounds,
                sizes,
            ))
        };
        Ok(float(count(rounds.saturating_mul(2))?) - float(count(rounds)?))
    };
    Ok((more(Part::Work)? - more(Part::Fresh)?) / f64::from(rounds))
}

#[expect(
    clippy::as_conversions,
    clippy::cast_precision_loss,
    reason = "a count past 2^53 would take months to reach"
)]
fn float(count: u64) -> f64 {
    count as f64
}
