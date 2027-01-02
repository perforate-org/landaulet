//! Following a function one instruction after the other.

pub(crate) mod path;
mod trace;

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::io::Write;
use std::path::Path as FilePath;
use std::process::{Child, Command, Stdio};

use landaulet_protocol::{Instead, Patch, Run};

use super::{Driver, at_once, batch, steady};
use crate::measured::native::{Kind, Line, Program, Sequence, Shown, start_of};
use path::Path;
use trace::{Ended, Marks, Reader};

/// The most divisions of a call to look at: the program stops at each.
const DIVISIONS: usize = 4096;

/// What is called on one of the driver's own inputs, and how to have a look at it.
pub(crate) struct Followed<'a> {
    driver: &'a Driver,
    program: &'a Program,
    shown: Shown<'a>,
    symbols: BTreeSet<String>,
    run: Run,
    marks: Marks,
}

/// How often to call it on the driver's own values before all others, and after how many calls to do
/// so again.
pub(crate) const WARM: usize = 12;
const EVERY: usize = 16;
/// How often to call it on the driver's own values before a single other one: what is readied once is
/// there by then.
const BEFORE: usize = 2;
/// How much of what Valgrind tells to read in all on an input, but for the fewest calls.
const MOST: usize = 24_000_000;
const FEWEST: usize = 48;
/// How many times to start again behind one that did not end.
const LOST: usize = 16;

/// Has glibc put memory that is given back together at once: then all that is lent after a call lies
/// where it lay after the one before. It usually keeps small pieces apart and lends them again last
/// first, which takes long to come round, if it ever does.
const TIDY: &str = "glibc.malloc.tcache_count=0:glibc.malloc.mxfast=0";

/// The process, gone when dropped.
struct Running(Child);

impl Drop for Running {
    fn drop(&mut self) {
        // It may have ended by itself.
        _ = self.0.kill();
        _ = self.0.wait();
    }
}

impl<'a> Followed<'a> {
    /// Readies following what a run calls. `marks` are the names of the functions that the driver
    /// gives its inputs to, and that it calls before and after a run, and `symbols` those of the
    /// function itself. None if the program does not say enough.
    pub(super) fn new(
        driver: &'a Driver,
        program: &'a Program,
        [input, end]: &[String; 2],
        symbols: BTreeSet<String>,
        run: Run,
    ) -> Option<Self> {
        Some(Self {
            driver,
            program,
            shown: program.shown(input)?,
            symbols,
            run,
            marks: Marks {
                shows: program.starts(input)?,
                ends: program.starts(end)?,
            },
        })
    }
}

impl Followed<'_> {
    /// The run on an input that was changed.
    fn with(&self, patches: &[Patch]) -> Run {
        let bytes = Instead::Bytes(patches.to_vec());
        self.run.clone().with(Some(bytes))
    }

    fn script(&self, patches: &[Patch]) -> Option<String> {
        batch::encode_runs(&[self.with(patches)]).ok()
    }

    /// All the numbers in the input.
    pub(crate) fn numbers(&self) -> Option<Vec<Sequence>> {
        self.shown.numbers(&self.script(&[])?, self.run.sizes())
    }

    /// Which of them the function is given as the parameter of this name.
    pub(crate) fn given_as(&self, parameter: &str) -> Option<Vec<usize>> {
        let script = self.script(&[])?;
        self.shown
            .given_as(&script, self.run.sizes(), &self.symbols, parameter)
    }

    /// Those changes with which the function ends well and soon.
    pub(crate) fn good(&self, changes: &[Vec<Patch>]) -> Result<Vec<bool>, String> {
        at_once(changes, |patches| Ok(self.driver.ends(&self.with(patches))))
    }

    /// Follows the function on the input with each of some changes, and now and then with its own
    /// values, [`WARM`] times at first. `told` is given how many calls the process made before, and the
    /// number of the change, if it is one. It says how many instructions of the next to follow at most,
    /// or None to stop.
    pub(crate) fn follow(
        &self,
        own: &[Patch],
        changes: &[Vec<Patch>],
        mut told: impl FnMut(usize, Option<usize>, Path) -> Option<usize>,
    ) -> Result<(), String> {
        let mut from = 0;
        let mut lost = 0;
        while from == 0 || from < changes.len() {
            let mut order: Vec<_> = vec![None; WARM];
            for (at, _) in changes.iter().enumerate().skip(from) {
                order.push(Some(at));
                if order.len().is_multiple_of(EVERY) {
                    order.push(None);
                }
            }
            order.push(None);
            let patches =
                |at: &Option<usize>| at.and_then(|at| changes.get(at)).map_or(own, |it| it);
            let runs: Vec<_> = order.iter().map(|at| self.with(patches(at))).collect();
            let mut wanted = true;
            let ended = self.trace(&runs, |place, path| {
                let most = told(place, order.get(place).copied().flatten(), path);
                wanted = most.is_some();
                most
            })?;
            let Ended::Within(place) = ended else {
                return Ok(());
            };
            let last = order.iter().take(place.saturating_add(1)).flatten().last();
            let (Some(last), true) = (last, wanted && lost < LOST) else {
                return Ok(());
            };
            from = last.saturating_add(1);
            lost = lost.saturating_add(1);
        }
        Ok(())
    }

    /// Follows the function on the input with a change, or with its own values if there is none, in a
    /// process of its own, after a few calls on its own values, and for so many instructions at most.
    /// None if it does not end well.
    pub(crate) fn alone(
        &self,
        own: &[Patch],
        change: Option<&[Patch]>,
        longest: usize,
    ) -> Result<Option<Path>, String> {
        let mut runs = vec![self.with(own); BEFORE];
        runs.push(self.with(change.unwrap_or(own)));
        let mut last = None;
        self.trace(&runs, |place, path| {
            if place == BEFORE {
                last = Some(path);
            }
            // The first calls may take long, to ready what is kept.
            let is_next = place.saturating_add(1) == BEFORE;
            Some(if is_next { longest } else { usize::MAX })
        })?;
        Ok(last)
    }

    /// Follows some runs in one process.
    fn trace(
        &self,
        runs: &[Run],
        told: impl FnMut(usize, Path) -> Option<usize>,
    ) -> Result<Ended, String> {
        let failed = |error: std::io::Error| format!("`valgrind` failed: {error}");
        let driver = self.driver;
        let mut command = Command::new("valgrind");
        command
            .args(["--tool=lackey", "--trace-mem=yes", "--basic-counts=no"])
            .args(["--log-fd=2", "--vgdb=no", "-q"])
            .arg(&driver.program)
            .args(&driver.arguments)
            .arg("batch")
            .env("LD_BIND_NOW", "1")
            .env("GLIBC_TUNABLES", TIDY);
        let child = steady(&mut command)
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(failed)?;
        let mut child = Running(child);
        let script = alike(&batch::encode_runs(runs)?);
        let (input, output) = (child.0.stdin.take(), child.0.stderr.take());
        let (Some(mut input), Some(output)) = (input, output) else {
            return Err("`valgrind` cannot be spoken to".to_owned());
        };
        std::thread::scope(|scope| {
            // It reads only once it has told much.
            scope.spawn(move || input.write_all(script.as_bytes()));
            let process = child.0.id();
            let mut reader = Reader::new(&self.marks, || self.moved(process));
            // It ends with a run on the driver's own values.
            let is_enough = |count: usize, lines| {
                let is_behind_own = count.saturating_sub(1).is_multiple_of(EVERY);
                is_behind_own && lines > MOST && count > FEWEST
            };
            let ended = reader.read(output, runs.len(), is_enough, told);
            // What still writes to it then stops.
            drop(child);
            ended.map_err(failed)
        })
    }

    /// Whether an address is in the program, and not in a library.
    pub(crate) fn is_own(&self, address: u64) -> bool {
        self.program.holds(address)
    }

    /// How much further than it says each address of the program is in a process.
    fn moved(&self, process: u32) -> u64 {
        let program = std::fs::canonicalize(FilePath::new(&self.driver.program)).ok();
        let start = program.and_then(|program| start_of(process, &program));
        start.map_or(0, |start| self.program.moved(start))
    }

    /// What the instructions at these addresses are, if they call or divide.
    pub(crate) fn kinds(&self, addresses: &BTreeSet<u64>) -> BTreeMap<u64, Kind> {
        let each = addresses.iter();
        let each = each.filter_map(|at| Some((*at, self.program.kind(*at)?)));
        each.collect()
    }

    /// The numbers that stand in the instructions at these addresses, for something to be compared with.
    pub(crate) fn constants(&self, addresses: &BTreeSet<u64>) -> BTreeSet<u64> {
        self.program.constants(addresses)
    }

    /// What the divisions at these addresses divide, one after the other, on the input with a change.
    /// None if that cannot be told.
    pub(crate) fn divided(
        &self,
        patches: &[Patch],
        divisions: &BTreeSet<u64>,
    ) -> Option<Vec<(u64, u64)>> {
        let script = self.script(patches)?;
        self.shown
            .divided(&script, divisions, &self.marks.ends, DIVISIONS)
    }

    pub(crate) fn lines(&self, places: &[&[u64]]) -> Vec<Option<Line>> {
        self.program.lines(places)
    }
}

/// The lines, each as long as the longest: how much is read decides where in memory things lie.
fn alike(lines: &str) -> String {
    let longest = lines.lines().map(str::len).max().unwrap_or_default();
    let mut all = String::new();
    for line in lines.lines() {
        // Writing to a string does not fail.
        _ = writeln!(all, "{line:longest$}");
    }
    all
}

#[cfg(test)]
mod tests {
    use super::alike;

    #[test]
    fn lines_are_as_long_as_the_longest() {
        assert_eq!(alike("[1]\n[100]\n"), "[1]  \n[100]\n");
    }
}
