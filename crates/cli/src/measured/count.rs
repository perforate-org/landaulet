//! Counting the instructions of a driver's runs.

mod batch;
mod dhat;
mod events;
pub(crate) mod followed;
mod history;
mod image;
pub(crate) mod looking;
mod memory;
mod past;
mod trace;
mod varied;

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;
use std::process::Command;
use std::sync::atomic::{AtomicU32, AtomicUsize, Ordering};
use std::sync::{Mutex, PoisonError};
use std::thread;

use landaulet_core::{Case, Metric, Point, Sizes};
use landaulet_protocol::{Counted, Description, Function, Instead, Part, Run, Varying};
use serde::de::DeserializeOwned;

use crate::Failure;
use crate::measured::native::Program;
use events::Counts;
use followed::Followed;
use past::Past;
use trace::Trace;

pub(crate) use events::Metrics;
pub(crate) use memory::place;
pub(crate) use past::Before;
pub(crate) use varied::By;
use varied::Variation;

/// Has the C library copy and fill memory with the same instructions whatever the length and the
/// machine's caches. Left to itself it changes to `rep movsb` at some length, each byte of which
/// Valgrind counts as an instruction.
const COPYING: &str = "glibc.cpu.x86_rep_movsb_threshold=0x7fffffffffff:\
    glibc.cpu.x86_rep_stosb_threshold=0x7fffffffffff:\
    glibc.cpu.x86_non_temporal_threshold=0x0fffffffffffffff";

/// How driver runs are counted.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Backend {
    /// Counts native machine instructions (and cache/branch/DHAT metrics) with Valgrind.
    #[default]
    Valgrind,
    /// Uses the driver's own deterministic `count` subcommand (e.g. Python bytecode or Wasm fuel).
    Driver,
}

impl Backend {
    pub(crate) fn read(text: &str) -> Option<Self> {
        match text {
            "valgrind" => Some(Self::Valgrind),
            "driver" => Some(Self::Driver),
            _ => None,
        }
    }
}

/// How driver runs are isolated under Valgrind.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Isolation {
    /// Uses single-process `batch` mode for interpreted drivers (those listing `sources`) and
    /// per-run processes for native binaries so allocator state does not carry across sizes.
    #[default]
    Auto,
    /// Runs several sizes per Valgrind process when the driver advertises `batch_marker`.
    Batch,
    /// Spawns one Valgrind process per run even when the driver supports `batch`.
    PerRun,
}

/// How to count.
pub(crate) struct Manner {
    pub(crate) backend: Backend,
    pub(crate) isolation: Isolation,
    pub(crate) before: Before,
    pub(crate) metrics: Metrics,
}

/// The program that holds the functions.
#[derive(Clone)]
pub(crate) struct Driver {
    program: String,
    arguments: Vec<String>,
}

/// A driver whose runs are counted, unless they were before and nothing changed since.
pub(crate) struct Counting<'a> {
    driver: &'a Driver,
    past: Past,
    backend: Backend,
    /// Optional Callgrind `--dump-before` symbol advertised by the driver for `batch` mode.
    batch_marker: Option<String>,
    /// Extra deterministic metrics (Callgrind cache/branch and DHAT heap) requested.
    metrics: Metrics,
    /// What the driver observes calls with, if it can.
    observer: Option<String>,
    /// How to put other values into the inputs, if there is a way.
    varying: Variation<'a>,
    /// The functions that the driver calls with each input, and before and after each run.
    marks: Option<[String; 2]>,
    /// The program, if its functions can be looked at from outside.
    program: Option<Program>,
    /// The runs counted: sums of calls in a row all start from the same.
    counted: Mutex<BTreeMap<Vec<String>, Counts>>,
}

impl Driver {
    pub(crate) fn new(program: String, arguments: Vec<String>) -> Self {
        Self { program, arguments }
    }

    /// A process command ready to invoke the driver with extra subcommand arguments.
    pub(crate) fn command(&self) -> Command {
        let mut command = Command::new(&self.program);
        command.args(&self.arguments);
        command
    }

    /// What it prints when asked to do something else with the arguments of a run.
    pub(crate) fn ask<T: DeserializeOwned>(
        &self,
        command: &str,
        run: &[String],
    ) -> Result<T, String> {
        let args = run.get(1..).unwrap_or_default();
        let output = steady(self.command().arg(command).args(args))
            .output()
            .map_err(|error| format!("`{}` does not start: {error}", self.program))?;
        if !output.status.success() {
            let said = String::from_utf8_lossy(&output.stderr);
            return Err(format!("`{command} {}` failed: {said}", args.join(" ")));
        }
        serde_json::from_slice(&output.stdout)
            .map_err(|error| format!("`{command} {}`: {error}", args.join(" ")))
    }

    /// The functions it holds.
    pub(crate) fn describe(&self) -> Result<Description, Failure> {
        let output = self
            .command()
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
}

/// Has a driver do the same each time that it is run.
fn steady(command: &mut Command) -> &mut Command {
    // Python seeds the hashes of strings at random; Go's SIGURG async preemption breaks Callgrind.
    command
        .env("PYTHONHASHSEED", "0")
        .env("GODEBUG", "asyncpreemptoff=1")
        .env("GOMAXPROCS", "1")
        .env("GOGC", "off")
}

/// What to take from a run under Valgrind.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Wanted {
    Counts,
    /// Also which functions ran.
    Trace,
}

/// A file for callgrind to write to, gone when dropped.
struct Written(PathBuf);

impl Written {
    fn new() -> Self {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let number = NEXT.fetch_add(1, Ordering::Relaxed);
        let name = format!("landaulet-{}-{number}", std::process::id());
        Self(std::env::temp_dir().join(name))
    }
}

impl Drop for Written {
    fn drop(&mut self) {
        // What is left behind is only a file among the temporary ones.
        _ = std::fs::remove_file(&self.0);
    }
}

impl<'a> Counting<'a> {
    /// Readies counting the runs of a driver.
    pub(crate) fn new(
        driver: &'a Driver,
        description: &'a Description,
        manner: Manner,
    ) -> Result<Self, Failure> {
        let Manner {
            backend,
            isolation,
            before,
            metrics,
        } = manner;
        if backend == Backend::Driver && description.counter().is_none() {
            return Err(format!(
                "`{}` does not advertise a self-counting `counter` backend",
                driver.program
            )
            .into());
        }
        if backend == Backend::Valgrind
            && let Some(metric) = metrics.driver_only()
        {
            return Err(format!("`{}` requires `--backend driver`", metric.as_str()).into());
        }
        let words = [&driver.program].into_iter().chain(&driver.arguments);
        let words: Vec<_> = words.cloned().collect();
        let sources: Vec<PathBuf> = description.sources().map(PathBuf::from).collect();
        let use_batch = match (backend, isolation) {
            (Backend::Driver, _) | (_, Isolation::PerRun) => false,
            (Backend::Valgrind, Isolation::Auto) => !sources.is_empty(),
            (Backend::Valgrind, Isolation::Batch) => true,
        };
        let batch_marker = use_batch
            .then(|| description.batch_marker().map(str::to_owned))
            .flatten();
        // When extra Callgrind cache/branch metrics or a self-counting driver backend is used,
        // measure anew rather than serving from the Valgrind instruction-only cache.
        let past_before = if backend == Backend::Driver || metrics.has_callgrind() {
            Before::Forgotten
        } else {
            before
        };
        Ok(Self {
            driver,
            past: Past::open(&words, sources, past_before)?,
            backend,
            batch_marker,
            metrics,
            observer: description.observer().map(str::to_owned),
            varying: Variation::of(description, backend, isolation),
            marks: marks(description),
            program: Program::open(&driver.program, &driver.arguments),
            counted: Mutex::default(),
        })
    }
}

fn marks(description: &Description) -> Option<[String; 2]> {
    let Some(Varying::Marker(input)) = description.varying() else {
        return None;
    };
    // That of runs is a pattern for the whole name.
    let run = description.batch_marker()?.trim_matches('*');
    Some([input, run].map(str::to_owned))
}

impl Counting<'_> {
    /// Readies following a function on the driver's own input. None if the driver is no compiled
    /// program that shows its inputs, or that cannot be looked at here.
    pub(crate) fn followed(&self, function: &Function, sizes: &Sizes) -> Option<Followed<'_>> {
        // One that is part of its callers has none.
        let symbols = self.symbols_of(&[function]).remove(function.name());
        let symbols = symbols.unwrap_or_default();
        let run = Run::new(function.name(), Case::Average, Part::Work, 1, sizes.clone());
        let (program, marks) = (self.program.as_ref()?, self.marks.as_ref()?);
        Followed::new(self.driver, program, marks, symbols, run)
    }

    /// Finds out which of what was counted before still holds for these functions.
    pub(crate) fn recall(&self, functions: &[&Function]) -> Result<(), String> {
        let count = |runs: &str| self.count_all(&Runs::read(runs)?).ok();
        at_once(functions, |function| {
            self.past.recall(function.name(), count);
            Ok(())
        })?;
        Ok(())
    }

    /// Whether all that was asked of a function was counted before.
    pub(crate) fn is_as_before(&self, function: &str) -> bool {
        self.past.is_all(function)
    }

    /// Keeps what was counted for the next time.
    pub(crate) fn keep(&self) -> std::io::Result<()> {
        if self.backend == Backend::Driver || self.metrics.has_callgrind() {
            return Ok(());
        }
        self.past.close()
    }

    /// Collects per-call points for every enabled Callgrind, DHAT, or driver-reported metric.
    pub(crate) fn metric_points(
        &self,
        function: &Function,
        average: &[Point],
    ) -> Result<BTreeMap<Metric, Vec<Point>>, String> {
        let mut by_metric = self.collected_metric_points(function, average);
        if self.backend == Backend::Valgrind && self.metrics.has_dhat() && !average.is_empty() {
            self.collect_dhat_points(function, average, &mut by_metric)?;
        }
        Ok(by_metric)
    }

    fn collected_metric_points(
        &self,
        function: &Function,
        average: &[Point],
    ) -> BTreeMap<Metric, Vec<Point>> {
        let enabled: Vec<&Metric> = match self.backend {
            Backend::Valgrind => self.metrics.callgrind_iter().collect(),
            Backend::Driver => self.metrics.iter().collect(),
        };
        if enabled.is_empty() {
            return BTreeMap::new();
        }
        let counted = self.counted.lock().unwrap_or_else(PoisonError::into_inner);
        let mut by_metric = BTreeMap::new();
        for metric in enabled {
            let mut points = Vec::new();
            for point in average {
                let job = Job::Call(function, Case::Average, point.sizes().clone());
                let runs = Runs::new(&job);
                if let Some(cost) = metric_cost_of(&counted, &runs, metric) {
                    points.push(Point::new(
                        point.sizes().clone(),
                        cost / f64::from(function.rounds().max(1)),
                    ));
                }
            }
            if !points.is_empty() {
                by_metric.insert(metric.clone(), points);
            }
        }
        by_metric
    }

    fn collect_dhat_points(
        &self,
        function: &Function,
        average: &[Point],
        by_metric: &mut BTreeMap<Metric, Vec<Point>>,
    ) -> Result<(), String> {
        let target = dhat::Target {
            program: &self.driver.program,
            arguments: &self.driver.arguments,
            copying: COPYING,
        };
        let measured = at_once(average, |point| {
            dhat::measure(&target, function, point.sizes())
        })?;
        if self.metrics.contains(&Metric::Space) {
            let points = average
                .iter()
                .zip(&measured)
                .map(|(point, &(bytes, _))| Point::new(point.sizes().clone(), bytes))
                .collect();
            by_metric.insert(Metric::Space, points);
        }
        if self.metrics.contains(&Metric::Allocs) {
            let points = average
                .iter()
                .zip(&measured)
                .map(|(point, &(_, blocks))| Point::new(point.sizes().clone(), blocks))
                .collect();
            by_metric.insert(Metric::Allocs, points);
        }
        Ok(())
    }

    /// The event counts of a whole run of the program, the same for every run of a program that
    /// does the same.
    fn count(&self, run: &Run) -> Result<Counts, String> {
        let counted = || self.counted.lock().unwrap_or_else(PoisonError::into_inner);
        let arguments = run.to_args();
        if let Some(counts) = counted().get(&arguments) {
            return Ok(counts.clone());
        }
        let counts = self.count_anew(run.function(), &arguments)?;
        counted().insert(arguments, counts.clone());
        Ok(counts)
    }

    fn count_anew(&self, function: &str, run: &[String]) -> Result<Counts, String> {
        match self.backend {
            Backend::Valgrind => self.count_valgrind(function, run),
            Backend::Driver => self.count_driver(run),
        }
    }

    fn count_driver(&self, run: &[String]) -> Result<Counts, String> {
        let counted: Counted = self.driver.ask("count", run)?;
        Ok(Counts::from_counted(&counted))
    }

    fn count_valgrind(&self, function: &str, run: &[String]) -> Result<Counts, String> {
        let wanted = if self.past.wants_trace() {
            Wanted::Trace
        } else {
            Wanted::Counts
        };
        let (counts, trace) = self.run_valgrind(run, wanted)?;
        if let Some(trace) = trace {
            self.past.add(function, trace);
        }
        Ok(counts)
    }

    fn run_valgrind(
        &self,
        run: &[String],
        wanted: Wanted,
    ) -> Result<(Counts, Option<Trace>), String> {
        let written = matches!(wanted, Wanted::Trace).then(Written::new);
        let to = written
            .as_ref()
            .map_or("/dev/null".into(), |file| file.0.clone());
        let output = steady(&mut Command::new("valgrind"))
            .args(["--tool=callgrind", "--dump-instr=yes", "--demangle=no"])
            .args(self.metrics.callgrind_args())
            .arg(format!("--callgrind-out-file={}", to.display()))
            .arg(&self.driver.program)
            .args(&self.driver.arguments)
            .args(run)
            .env("GLIBC_TUNABLES", COPYING)
            .output()
            .map_err(|error| format!("`valgrind` does not start: {error}"))?;
        let said = String::from_utf8_lossy(&output.stderr);
        let failed = || format!("`{}` failed: {said}", run.join(" "));
        let counts = Counts::from_stderr(&said)
            .filter(|_| output.status.success())
            .ok_or_else(failed)?;
        let trace = |file: &Written| {
            let text = std::fs::read(&file.0).map_err(|error| error.to_string())?;
            let trace = Trace::read(&String::from_utf8_lossy(&text));
            trace.ok_or_else(|| "what callgrind wrote cannot be read".to_owned())
        };
        Ok((counts, written.as_ref().map(trace).transpose()?))
    }
}

fn metric_cost_of(
    counted: &BTreeMap<Vec<String>, Counts>,
    runs: &Runs,
    metric: &Metric,
) -> Option<f64> {
    let at_work = |rounds| {
        counted
            .get(&runs.with(Part::Work, rounds).to_args())?
            .metric(metric)
            .map(float)
    };
    let at_fresh = |rounds| {
        let entry = counted.get(&runs.with(Part::Fresh, rounds).to_args())?;
        Some(float(entry.metric(metric).unwrap_or(0)))
    };
    let work = at_work(runs.longer.rounds())? - at_work(runs.from)?;
    let fresh = at_fresh(runs.longer.rounds())? - at_fresh(runs.from)?;
    Some(work - fresh)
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
pub(crate) fn costs(counting: &Counting<'_>, jobs: &[Job<'_>]) -> Result<Vec<f64>, String> {
    counting.prefetch_jobs(jobs)?;
    at_once(jobs, |job| counting.cost(job))
}

/// How many things to do at once.
fn workers() -> usize {
    thread::available_parallelism().map_or(1, usize::from)
}

/// Does the work on all items, on all processors, and gives the results in the same order.
pub(crate) fn at_once<T: Sync, R: Send>(
    items: &[T],
    work: impl Fn(&T) -> Result<R, String> + Sync,
) -> Result<Vec<R>, String> {
    let next = AtomicUsize::new(0);
    let work = || {
        let mut done = Vec::new();
        while let Some((at, item)) = {
            let at = next.fetch_add(1, Ordering::Relaxed);
            items.get(at).map(|item| (at, item))
        } {
            done.push((at, work(item)?));
        }
        Ok::<_, String>(done)
    };
    let workers = workers();
    let mut results = Vec::new();
    thread::scope(|scope| {
        let workers: Vec<_> = (0..workers).map(|_| scope.spawn(work)).collect();
        for worker in workers {
            let done = worker.join().map_err(|_| "a worker panicked".to_owned())?;
            results.extend(done?);
        }
        Ok::<_, String>(())
    })?;
    results.sort_by_key(|(at, _)| *at);
    Ok(results.into_iter().map(|(_, result)| result).collect())
}

/// Two numbers of rounds of a function on an input. What the runs differ by is what the rounds from
/// the one to the other cost.
#[derive(Clone)]
struct Runs {
    /// The one with more rounds, calling the function.
    longer: Run,
    from: u32,
}

impl Runs {
    fn new(job: &Job<'_>) -> Self {
        let (function, case, sizes, from, to) = match job {
            Job::Call(function, case, sizes) => {
                let rounds = function.rounds().max(1);
                let to = rounds.saturating_mul(2);
                (function, *case, sizes.clone(), rounds, to)
            }
            Job::Row(function, calls) => (function, Case::Amortized, Sizes::default(), 0, *calls),
        };
        Self {
            longer: Run::new(function.name(), case, Part::Work, to, sizes),
            from,
        }
    }

    /// One call on an input in which the sequences given took the place of its own.
    fn once(function: &Function, sizes: &Sizes, instead: Option<Instead>) -> Self {
        let longer = Run::new(function.name(), Case::Average, Part::Work, 2, sizes.clone());
        Self {
            longer: longer.with(instead),
            from: 1,
        }
    }

    /// The same for so many calls on the same input.
    fn repeated(&self, calls: u32) -> Self {
        Self {
            longer: self.with(Part::Work, calls.saturating_mul(2)),
            from: calls,
        }
    }

    /// The runs in a text that [`read`](Self::read) reads.
    fn written(&self) -> String {
        serde_json::json!([self.from, self.longer.to_args()]).to_string()
    }

    fn read(text: &str) -> Option<Self> {
        let (from, longer): (u32, Vec<String>) = serde_json::from_str(text).ok()?;
        Some(Self {
            longer: Run::from_args(&longer).ok()?,
            from,
        })
    }

    fn with(&self, part: Part, rounds: u32) -> Run {
        self.longer.again(part, rounds)
    }

    fn members(&self) -> [Run; 4] {
        [
            self.with(Part::Fresh, self.from),
            self.with(Part::Fresh, self.longer.rounds()),
            self.with(Part::Work, self.from),
            self.with(Part::Work, self.longer.rounds()),
        ]
    }
}

impl Counting<'_> {
    fn prefetch_jobs(&self, jobs: &[Job<'_>]) -> Result<(), String> {
        let Some(marker) = self.batch_marker.as_deref() else {
            return Ok(());
        };
        let uncached: Vec<Runs> = jobs
            .iter()
            .map(Runs::new)
            .filter(|runs| {
                self.past
                    .cost(runs.longer.function(), &runs.written())
                    .is_none()
            })
            .collect();
        self.prefetch(marker, &uncached.iter().collect::<Vec<_>>())
    }

    /// What each of the runs costs, though any may have been counted before.
    fn count_each(&self, runs: &[&Runs]) -> Result<Vec<f64>, String> {
        if let Some(marker) = self.varying.batch_marker() {
            self.prefetch(marker, runs)?;
        }
        at_once(runs, |runs| self.count_all(runs))
    }

    fn prefetch(&self, marker: &str, runs: &[&Runs]) -> Result<(), String> {
        let workers = workers();
        let chunk_size = runs.len().div_ceil(workers).max(1);
        let chunks: Vec<_> = runs.chunks(chunk_size).collect();
        at_once(&chunks, |chunk| self.prefetch_chunk(marker, chunk))?;
        Ok(())
    }

    fn prefetch_chunk(&self, marker: &str, chunk: &[&Runs]) -> Result<(), String> {
        let pending = self.pending_runs(chunk);
        if pending.is_empty() {
            return Ok(());
        }
        let written = Written::new();
        let extra_args = self.metrics.callgrind_args();
        let target = batch::Target {
            program: &self.driver.program,
            arguments: &self.driver.arguments,
            marker,
            out: &written.0,
            copying: COPYING,
            extra_args: &extra_args,
        };
        let detail = if self.past.wants_trace() {
            batch::Detail::WithTraces
        } else {
            batch::Detail::CountsOnly
        };
        let Some(results) = batch::run(&target, &pending, detail)? else {
            return Ok(());
        };
        let mut counted = self.counted.lock().unwrap_or_else(PoisonError::into_inner);
        for (run, (counts, trace)) in pending.into_iter().zip(results) {
            counted.insert(run.to_args(), counts);
            if let Some(trace) = trace {
                self.past.add(run.function(), trace);
            }
        }
        Ok(())
    }

    fn pending_runs(&self, chunk: &[&Runs]) -> Vec<Run> {
        let counted = self.counted.lock().unwrap_or_else(PoisonError::into_inner);
        let mut seen = BTreeSet::new();
        let mut pending = Vec::new();
        for run in chunk.iter().flat_map(|runs| runs.members()) {
            let args = run.to_args();
            if !counted.contains_key(&args) && seen.insert(args) {
                pending.push(run);
            }
        }
        pending
    }

    /// See the documentation of `landaulet_protocol`.
    fn count_all(&self, runs: &Runs) -> Result<f64, String> {
        if let Some(marker) = self.batch_marker.as_deref() {
            self.prefetch_chunk(marker, &[runs])?;
        }
        let more = |part| -> Result<f64, String> {
            let count = |rounds| {
                self.count(&runs.with(part, rounds))
                    .map(|counts| float(counts.instructions()))
            };
            Ok(count(runs.longer.rounds())? - count(runs.from)?)
        };
        Ok(more(Part::Work)? - more(Part::Fresh)?)
    }

    fn cost(&self, job: &Job<'_>) -> Result<f64, String> {
        let runs = Runs::new(job);
        let (function, written) = (runs.longer.function(), runs.written());
        let cost = if let Some(cost) = self.past.cost(function, &written) {
            cost
        } else {
            let cost = self.count_all(&runs)?;
            self.past.learn(function, written, cost);
            cost
        };
        Ok(match job {
            Job::Call(function, ..) => cost / f64::from(function.rounds().max(1)),
            Job::Row(..) => cost,
        })
    }
}

#[expect(
    clippy::as_conversions,
    clippy::cast_precision_loss,
    reason = "a count past 2^53 would take months to reach"
)]
pub(crate) fn float(count: u64) -> f64 {
    count as f64
}
