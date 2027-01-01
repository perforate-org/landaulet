//! A driver's `main`.

use std::io::BufRead;
use std::process::ExitCode;

use landaulet_protocol::{Counted, Description, Part, Run};

use crate::bench::Measured;
use crate::instead::INPUT_MARKER;

/// Callgrind `--dump-before` / `--zero-before` pattern matching `landaulet_batch_boundary`.
const BATCH_MARKER: &str = "*landaulet_batch_boundary*";

/// The functions of a driver.
#[derive(Debug, Default)]
pub struct Suite {
    functions: Vec<Measured>,
}

impl Suite {
    /// The functions with one more.
    #[must_use]
    pub fn with(mut self, function: Measured) -> Self {
        self.functions.push(function);
        self
    }

    /// Does what the program's arguments ask for.
    pub fn main(&self) -> ExitCode {
        let args: Vec<_> = std::env::args().skip(1).collect();
        match self.answer(&args) {
            Ok(answer) => {
                print!("{answer}");
                ExitCode::SUCCESS
            }
            Err(error) => {
                eprintln!("{error}");
                ExitCode::FAILURE
            }
        }
    }

    fn answer(&self, args: &[String]) -> Result<String, String> {
        match args.first().map(String::as_str) {
            Some("describe") => self.describe(),
            Some("batch") => {
                self.run_batch(std::io::stdin().lock())?;
                Ok(String::new())
            }
            Some("count") => self.count_run(args.get(1..).unwrap_or_default()),
            _ => {
                let run = Run::from_args(args)
                    .map_err(|error| format!("{error}, `count ...`, `batch`, or `describe`"))?;
                self.find(run.function())?.go(&run);
                Ok(String::new())
            }
        }
    }

    fn describe(&self) -> Result<String, String> {
        let functions = self
            .functions
            .iter()
            .map(|function| function.described().clone());
        let description = Description::new("rust", functions.collect())
            .with_markers(BATCH_MARKER, INPUT_MARKER)
            .with_counter("driver");
        serde_json::to_string_pretty(&description).map_err(|error| error.to_string())
    }

    fn count_run(&self, tail: &[String]) -> Result<String, String> {
        let mut run_args = Vec::with_capacity(tail.len().saturating_add(1));
        run_args.push("run".to_owned());
        run_args.extend_from_slice(tail);
        let run = Run::from_args(&run_args).map_err(|error| error.to_string())?;
        let function = self.find(run.function())?;
        let mut recorded = crate::metrics::collect(|| function.go(&run));
        let default_instructions = match run.part() {
            Part::Work => u64::from(run.rounds()),
            Part::Fresh => 0,
        };
        let instructions = recorded
            .remove("instructions")
            .unwrap_or(default_instructions);
        let mut counted = Counted::new(instructions);
        for (name, value) in recorded {
            counted = counted.with_metric(name, value);
        }
        let mut json = serde_json::to_string(&counted).map_err(|error| error.to_string())?;
        json.push('\n');
        Ok(json)
    }

    fn find(&self, name: &str) -> Result<&Measured, String> {
        self.functions
            .iter()
            .find(|function| function.described().name() == name)
            .ok_or_else(|| format!("no function `{name}`"))
    }

    fn run_batch(&self, input: impl BufRead) -> Result<(), String> {
        let mut plan = Vec::new();
        for line in input.lines() {
            let line = line.map_err(|error| error.to_string())?;
            let trimmed = line.trim();
            if trimmed.is_empty() {
                continue;
            }
            let args: Vec<String> =
                serde_json::from_str(trimmed).map_err(|error| format!("bad batch run: {error}"))?;
            let run = Run::from_args(&args).map_err(|error| error.to_string())?;
            let function = self.find(run.function())?;
            plan.push((function, run, args, line));
        }
        // All that was read is kept until the end. Small gaps in memory would be filled in turn, so that
        // the same input lay elsewhere each time.
        for (function, run, ..) in &plan {
            // In one place, as a program that is not optimized reads it during the run.
            function.go_batch(&run.clone());
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;
    use std::rc::Rc;

    use landaulet_core::Case;
    use landaulet_protocol::{Counted, Description, Part, Run};

    use crate::{Bench, Declared, Points, Suite, record, state};

    #[test]
    fn describes_batch_marker_and_runs_batch() {
        let calls = Rc::new(Cell::new(0_usize));
        let seen = Rc::clone(&calls);
        let suite = Suite::default().with(
            Bench::new(Declared::new("bump", "1"), Points::at("n", [1.0]), |_| ()).run(move |()| {
                seen.set(seen.get() + 1);
            }),
        );
        let described: Description = serde_json::from_str(&suite.describe().unwrap_or_default())
            .unwrap_or_else(|_| Description::new("", Vec::new()));
        assert!(described.batch_marker().is_some());
        assert_eq!(described.counter(), Some("driver"));

        let first = Run::new(
            "bump",
            Case::Average,
            Part::Work,
            3,
            [("n", 1.0)].into_iter().collect(),
        );
        let second = Run::new(
            "bump",
            Case::Average,
            Part::Fresh,
            5,
            [("n", 1.0)].into_iter().collect(),
        );
        let batch = format!(
            "{}\n\n{}\n",
            serde_json::to_string(&first.to_args()).unwrap_or_default(),
            serde_json::to_string(&second.to_args()).unwrap_or_default(),
        );
        assert!(suite.run_batch(batch.as_bytes()).is_ok());
        assert_eq!(calls.get(), 3);
    }

    #[test]
    fn counts_recorded_domain_metrics() {
        let ghost_runs = Rc::new(Cell::new(0_usize));
        let seen = Rc::clone(&ghost_runs);
        let suite = Suite::default().with(
            Bench::new(
                Declared::new("sync", "1, metric(queries): 1, metric(message_bytes): n"),
                Points::at("n", [16.0]),
                |sizes| sizes.count("n"),
            )
            .run(move |n| {
                crate::ghost! {
                    seen.set(seen.get() + 1);
                    record("queries", 1);
                    record("message_bytes", *n * 4);
                }
            }),
        );
        let run_args: Vec<String> = ["run", "sync", "average", "work", "2", "n=16"]
            .into_iter()
            .map(str::to_owned)
            .collect();
        assert!(suite.answer(&run_args).is_ok());
        assert_eq!(ghost_runs.get(), 0);

        let args: Vec<String> = ["count", "sync", "average", "work", "3", "n=16"]
            .into_iter()
            .map(str::to_owned)
            .collect();
        let output = suite.answer(&args).unwrap_or_default();
        let counted: Counted = serde_json::from_str(&output).unwrap_or_default();
        assert_eq!(ghost_runs.get(), 3);
        assert_eq!(counted.instructions(), 3);
        assert_eq!(counted.metric("queries"), Some(3));
        assert_eq!(counted.metric("message_bytes"), Some(192));
    }

    #[test]
    fn counts_the_states_of_each_call_by_themselves() {
        let suite = Suite::default().with(
            Bench::new(
                Declared::new("walk", "1"),
                Points::at("n", [3.0]),
                |sizes| sizes.count("n"),
            )
            .fresh(|_| state("readied"))
            .run(|n| {
                for step in 0..*n {
                    state(step);
                    state(step);
                }
                // Another type of key is another state.
                state((0_u8, 'a'));
            }),
        );
        let count = |part: &str| -> Counted {
            let args = ["count", "walk", "average", part, "2", "n=3"].map(str::to_owned);
            serde_json::from_str(&suite.answer(&args).unwrap_or_default()).unwrap_or_default()
        };
        let (work, fresh) = (count("work"), count("fresh"));
        let of = |name| (work.metric(name), fresh.metric(name));
        assert_eq!(of("calls"), (Some(16), Some(2)));
        assert_eq!(of("states"), (Some(10), Some(2)));
        // None asks for another, so nothing tells that any was only looked up.
        assert_eq!(of("solved"), (Some(16), Some(2)));
    }

    #[test]
    fn a_result_looked_up_is_not_solved_again() {
        fn rods(length: u64, kept: &mut [Option<u64>]) -> u64 {
            state(length);
            let at = usize::try_from(length).unwrap_or(usize::MAX);
            if let Some(Some(known)) = kept.get(at) {
                return *known;
            }
            let found = (0..length).map(|rest| rods(rest, kept)).sum::<u64>() + 1;
            if let Some(slot) = kept.get_mut(at) {
                *slot = Some(found);
            }
            found
        }
        let solved = |keeps: usize| {
            let points = Points::at("n", [6.0]);
            let bench = Bench::new(Declared::new("rods", "1"), points, |sizes| sizes.count("n"));
            let suite = Suite::default().with(bench.run(move |n| rods(*n, &mut vec![None; keeps])));
            let args = ["count", "rods", "average", "work", "2", "n=6"].map(str::to_owned);
            let output = suite.answer(&args).unwrap_or_default();
            let counted: Counted = serde_json::from_str(&output).unwrap_or_default();
            ["calls", "states", "solved"].map(|name| counted.metric(name))
        };
        // Those of length 0 ask for none, and are solved each time: 6 of them, and the 6 others once.
        assert_eq!(solved(7), [Some(44), Some(14), Some(24)]);
        assert_eq!(solved(0), [Some(128), Some(14), Some(128)]);
    }
}
