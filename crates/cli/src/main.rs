//! Measures functions, fits their cost and checks it against what they declare.
//!
//! See `README.md` for how to use it.

mod advice;
mod args;
mod check;
mod finding;
mod known;
mod measured;
mod outcome;
mod record;
mod report;
mod table;

use std::process::ExitCode;

use args::{Command, Versions};
use finding::proof::prove;
use finding::versions::{Comparison, Version};
use measured::checkout::Checkout;
use outcome::Outcome;

/// Anything that stops the program, already in words.
type Failure = Box<dyn std::error::Error>;

fn main() -> ExitCode {
    let args: Vec<_> = std::env::args().skip(1).collect();
    match Command::from_args(&args).and_then(|command| go(&command)) {
        Ok(Outcome::Holds) => ExitCode::SUCCESS,
        Ok(Outcome::Broken) => ExitCode::FAILURE,
        Err(error) => {
            eprintln!("landaulet: {error}");
            ExitCode::from(2)
        }
    }
}

fn go(command: &Command) -> Result<Outcome, Failure> {
    match command {
        Command::Measure(measure) => check::measure(measure),
        Command::Fit(file, format) => {
            print!("{}", table::fit(&std::fs::read_to_string(file)?, *format)?);
            Ok(Outcome::Holds)
        }
        Command::Report(spec) => {
            let input = std::fs::read_to_string(&spec.input)?;
            let against = spec
                .against
                .as_ref()
                .map(std::fs::read_to_string)
                .transpose()?;
            let rendered = report::html(&input, against.as_deref())?;
            if let Some(output) = &spec.output {
                std::fs::write(output, rendered)?;
            } else {
                print!("{rendered}");
            }
            Ok(Outcome::Holds)
        }
        Command::Compare(spec) => {
            let (before, after) = match &spec.versions {
                Versions::Reports { before, after } => (
                    std::fs::read_to_string(before)?,
                    std::fs::read_to_string(after)?,
                ),
                Versions::Since {
                    revision,
                    target,
                    measure,
                } => {
                    let checkout = Checkout::since(revision)?;
                    let before = check::json(measure, &checkout.build(target)?)?;
                    (before, check::json(measure, &target.build()?)?)
                }
            };
            let comparison = Comparison::new(&Version::read(&before)?, &Version::read(&after)?);
            print!("{}", report::comparison(&comparison, spec.format)?);
            Ok(comparison.outcome())
        }
        Command::Prove(spec) => {
            let report = spec.report.as_ref().map(std::fs::read_to_string);
            let measured = report.transpose()?.as_deref().map(Version::read);
            let (source, only) = (&spec.source, spec.only.as_deref());
            let proofs = prove(&spec.prover, source, only, measured.transpose()?.as_ref())?;
            print!("{}", report::proofs(&proofs, spec.format)?);
            Ok(Outcome::Holds)
        }
        Command::CheckDriver(driver) => Ok(measured::conformance::check(driver)),
    }
}
