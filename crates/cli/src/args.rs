//! The command line.

use std::path::PathBuf;

use crate::Failure;
use crate::advice::guesser::Guesser;
use crate::measured::count::{Before, Driver};

const USAGE: &str = "usage:
  landaulet measure [--record FILE | --against FILE] [--only NAME] [--guess COMMAND] [--anew] -- DRIVER [ARGUMENT ...]
  landaulet fit TABLE

measure  counts the instructions of the driver's functions with Valgrind, and fails when one grows
         faster than it declares
  --record FILE   writes the costs to FILE
  --against FILE  fails too when a function costs over 5% more than FILE says
  --only NAME     measures this function, taking the cost of what it calls from the file
  --guess COMMAND  runs COMMAND to learn which known problem a function solves whose name does not
                  tell. It is given the function's code: see the README
  --anew          counts again what did not change since it was counted
fit      fits a formula to each function of a tab-separated table: the function, its sizes and
         last its cost, under a line that names the columns";

/// What to do.
pub(crate) enum Command {
    Measure(Measure),
    Fit(PathBuf),
}

/// What to measure and what to do with the costs.
pub(crate) struct Measure {
    pub(crate) driver: Driver,
    pub(crate) file: Option<File>,
    pub(crate) only: Option<String>,
    pub(crate) guesser: Option<Guesser>,
    pub(crate) before: Before,
}

/// The file of recorded costs.
pub(crate) enum File {
    Record(PathBuf),
    Against(PathBuf),
}

impl Command {
    pub(crate) fn from_args(args: &[String]) -> Result<Self, Failure> {
        let mut args = args.iter().cloned();
        match args.next().as_deref() {
            Some("measure") => Ok(Self::Measure(Measure::from_args(args)?)),
            Some("fit") => match (args.next(), args.next()) {
                (Some(table), None) => Ok(Self::Fit(table.into())),
                _ => Err(USAGE.into()),
            },
            _ => Err(USAGE.into()),
        }
    }
}

impl Measure {
    fn from_args(mut args: impl Iterator<Item = String>) -> Result<Self, Failure> {
        let (mut file, mut only, mut guesser) = (None, None, None);
        let mut before = Before::Used;
        loop {
            let option = args.next().ok_or(USAGE)?;
            if option == "--" {
                break;
            }
            if option == "--anew" {
                before = Before::Forgotten;
                continue;
            }
            let value = args.next().ok_or(USAGE)?;
            match option.as_str() {
                "--record" if file.is_none() => file = Some(File::Record(value.into())),
                "--against" if file.is_none() => file = Some(File::Against(value.into())),
                "--only" => only = Some(value),
                "--guess" => guesser = Some(Guesser::new(&value).ok_or(USAGE)?),
                _ => return Err(USAGE.into()),
            }
        }
        Ok(Self {
            driver: Driver::new(args.next().ok_or(USAGE)?, args.collect()),
            file,
            only,
            guesser,
            before,
        })
    }
}
