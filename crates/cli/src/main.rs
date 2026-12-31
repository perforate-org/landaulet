//! Measures functions, fits their cost and checks it against what they declare.
//!
//! See `README.md` for how to use it.

mod advice;
mod args;
mod check;
mod finding;
mod known;
mod leaning;
mod measured;
mod outcome;
mod record;
mod report;
mod table;

use std::process::ExitCode;

use args::Command;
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
        Command::Leaning(driver) => leaning::check(driver),
        Command::CheckDriver(driver) => Ok(measured::conformance::check(driver)),
    }
}
