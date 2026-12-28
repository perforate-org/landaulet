//! A driver's `main`.

use std::process::ExitCode;

use landaulet_protocol::{Description, Run};

use crate::bench::Measured;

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
        if args.first().is_some_and(|first| first == "describe") {
            let functions = self
                .functions
                .iter()
                .map(|function| function.described().clone());
            let description = Description::new("rust", functions.collect());
            return serde_json::to_string_pretty(&description).map_err(|error| error.to_string());
        }
        let run = Run::from_args(args).map_err(|error| format!("{error}, or `describe`"))?;
        let named = |function: &&Measured| function.described().name() == run.function();
        let function = self.functions.iter().find(named);
        let function = function.ok_or_else(|| format!("no function `{}`", run.function()))?;
        function.go(&run);
        Ok(String::new())
    }
}
