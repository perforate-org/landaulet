//! The command line.

use std::path::PathBuf;

use crate::Failure;
use crate::advice::guesser::Guesser;
use crate::measured::count::{Before, Driver};

const USAGE: &str = "usage:
  landaulet measure [--record FILE | --against FILE] [--only NAME] [--guess COMMAND] [--format FORMAT] [--anew] -- DRIVER [ARGUMENT ...]
  landaulet fit [--format text|json] TABLE
  landaulet report [--against BASE.json] [--output FILE] REPORT.json

measure  counts the instructions of the driver's functions with Valgrind, and fails when one grows
         faster than it declares
  --record FILE    writes the costs to FILE
  --against FILE   fails too when a function costs over 5% more than FILE says
  --only NAME      measures this function, taking the cost of what it calls from the file
  --guess COMMAND  runs COMMAND to learn which known problem a function solves whose name does not
                   tell. It is given the function's code: see the README
  --format FORMAT  writes the result as `text` (default), `json` or `sarif`
  --anew           counts again what did not change since it was counted
fit      fits a formula to each function of a tab-separated table: the function, its sizes and
         last its cost, under a line that names the columns
  --format FORMAT  writes the result as `text` (default) or `json`
report   renders a self-contained HTML/SVG report from a JSON report produced by `measure --format json`
  --against FILE   overlays and compares against a baseline JSON report
  --output FILE    writes the HTML to FILE instead of stdout";

/// How to write the result.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Format {
    Text,
    Json,
    Sarif,
}

impl Format {
    fn read(text: &str) -> Option<Self> {
        match text {
            "text" => Some(Self::Text),
            "json" => Some(Self::Json),
            "sarif" => Some(Self::Sarif),
            _ => None,
        }
    }
}

/// What to do.
pub(crate) enum Command {
    Measure(Measure),
    Fit(PathBuf, Format),
    Report(Report),
}

/// What to render as HTML/SVG.
pub(crate) struct Report {
    pub(crate) input: PathBuf,
    pub(crate) against: Option<PathBuf>,
    pub(crate) output: Option<PathBuf>,
}

/// What to measure and what to do with the costs.
pub(crate) struct Measure {
    pub(crate) driver: Driver,
    pub(crate) file: Option<File>,
    pub(crate) only: Option<String>,
    pub(crate) guesser: Option<Guesser>,
    pub(crate) before: Before,
    pub(crate) format: Format,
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
            Some("fit") => fit_args(args),
            Some("report") => Ok(Self::Report(report_args(args)?)),
            _ => Err(USAGE.into()),
        }
    }
}

fn fit_args(mut args: impl Iterator<Item = String>) -> Result<Command, Failure> {
    let mut format = Format::Text;
    let first = args.next().ok_or(USAGE)?;
    let table = if first == "--format" {
        let chosen = args.next().as_deref().and_then(Format::read).ok_or(USAGE)?;
        if chosen == Format::Sarif {
            return Err(USAGE.into());
        }
        format = chosen;
        args.next().ok_or(USAGE)?
    } else {
        first
    };
    if args.next().is_some() {
        return Err(USAGE.into());
    }
    Ok(Command::Fit(table.into(), format))
}

fn report_args(mut args: impl Iterator<Item = String>) -> Result<Report, Failure> {
    let (mut against, mut output, mut input) = (None, None, None);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--against" if against.is_none() => against = Some(args.next().ok_or(USAGE)?.into()),
            "--output" if output.is_none() => output = Some(args.next().ok_or(USAGE)?.into()),
            other if !other.starts_with("--") && input.is_none() => input = Some(arg.into()),
            _ => return Err(USAGE.into()),
        }
    }
    Ok(Report {
        input: input.ok_or(USAGE)?,
        against,
        output,
    })
}

impl Measure {
    fn from_args(mut args: impl Iterator<Item = String>) -> Result<Self, Failure> {
        let (mut file, mut only, mut guesser) = (None, None, None);
        let (mut before, mut format) = (Before::Used, Format::Text);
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
                "--format" => format = Format::read(&value).ok_or(USAGE)?,
                _ => return Err(USAGE.into()),
            }
        }
        Ok(Self {
            driver: Driver::new(args.next().ok_or(USAGE)?, args.collect()),
            file,
            only,
            guesser,
            before,
            format,
        })
    }
}
