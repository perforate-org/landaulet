//! The command line.

use std::path::PathBuf;

use landaulet_core::Metric;

use crate::Failure;
use crate::advice::guesser::Guesser;
use crate::measured::asked::Program;
use crate::measured::cargo::{CargoTarget, TargetKind};
use crate::measured::count::{Backend, Before, Driver, Isolation, Metrics};

const USAGE: &str = "usage:
  landaulet measure [OPTIONS] -- DRIVER [ARGUMENT ...]
  landaulet measure [OPTIONS] (--example NAME | --bin NAME) [--package PKG] [--profile PROFILE]
  landaulet fit [--format text|json] TABLE
  landaulet report [--against BASE.json] [--output FILE] REPORT.json
  landaulet compare [--format text|json] BEFORE.json AFTER.json
  landaulet compare --since REVISION [OPTIONS] (--example NAME | --bin NAME) [--package PKG] [--profile PROFILE]
  landaulet prove --with COMMAND [--report REPORT.json] [--only NAME] [--format text|json] SOURCE
  landaulet check-driver -- DRIVER [ARGUMENT ...]

measure       counts the instructions of the driver's functions with Valgrind, and fails when one grows
              faster than it declares
  --record FILE    writes the costs to FILE
  --against FILE   fails too when a function costs over 5% more than FILE says
  --only NAME      measures this function, taking the cost of what it calls from the file
  --guess COMMAND  runs COMMAND to learn which known problem a function solves whose name does not
                   tell. It is given the function's code: see the README
  --search         looks for inputs that cost more than those of the driver, and fails when some
                   that are like them make a function grow faster than it declares at worst
  --format FORMAT  writes the result as `text` (default), `json` or `sarif`
  --backend NAME   counting backend: `valgrind` (default) or `driver` (driver's own `count` command)
  --metric NAME    also measures a metric (`l1_misses`, `ll_misses`, `branches`, `mispredicts`,
                   `space`, `allocs`, and with `--backend driver` also `calls`, `states`,
                   `solved`, `nodes`, `live` and the driver's own); repeatable
  --anew           counts again what did not change since it was counted
  --batch          measures several sizes per Valgrind process when the driver supports `batch`
  --no-batch       spawns a fresh Valgrind process for every run
  --example NAME   builds and measures a Cargo example (release profile by default)
  --bin NAME       builds and measures a Cargo binary (release profile by default)
  --package PKG    package containing the Cargo target
  --profile NAME   Cargo profile to build with instead of `release`
fit           fits a formula to each function of a tab-separated table: the function, its sizes and
              last its cost, under a line that names the columns
  --format FORMAT  writes the result as `text` (default) or `json`
report        renders a self-contained HTML/SVG report from a JSON report produced by `measure --format json`
  --against FILE   overlays and compares against a baseline JSON report
  --output FILE    writes the HTML to FILE instead of stdout
compare       tells whether functions still keep what an earlier version of them promised, and fails when
              one does not. Both are given as JSON reports produced by `measure --format json`
  --since REVISION  measures the Cargo target as it was where the current commit and REVISION parted,
                    and as it is now, in place of reading reports. OPTIONS are those of `measure`
  --format FORMAT  writes the result as `text` (default) or `json`
prove         (experimental) tells for which functions in SOURCE it is proved how many steps they take at
              most, whatever they are given, which are only measured, and which never end for some input
  --with COMMAND   the program that proves it, `python3 prove/rust.py` for Rust: see the README
  --report FILE    what the functions are measured to cost, as written by `measure --format json`
  --only NAME      looks at this function alone
  --format FORMAT  writes the result as `text` (default) or `json`
check-driver  runs the protocol conformance test suite against a driver without Valgrind";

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
    Compare(Compare),
    Prove(Prove),
    CheckDriver(Driver),
}

/// What to render as HTML/SVG.
pub(crate) struct Report {
    pub(crate) input: PathBuf,
    pub(crate) against: Option<PathBuf>,
    pub(crate) output: Option<PathBuf>,
}

/// What to prove, and with what.
pub(crate) struct Prove {
    pub(crate) source: PathBuf,
    pub(crate) prover: Program,
    pub(crate) report: Option<PathBuf>,
    pub(crate) only: Option<String>,
    pub(crate) format: Format,
}

/// Which versions to set against each other.
pub(crate) struct Compare {
    pub(crate) versions: Versions,
    pub(crate) format: Format,
}

pub(crate) enum Versions {
    /// Reports of what was measured.
    Reports { before: PathBuf, after: PathBuf },
    /// Where the current commit and a revision parted, and the files at hand.
    Since {
        revision: String,
        target: CargoTarget,
        measure: Box<Measure>,
    },
}

/// How to obtain the driver executable to measure.
pub(crate) enum Source {
    Driver(Driver),
    Cargo(CargoTarget),
}

impl Source {
    pub(crate) fn driver(&self) -> Result<Driver, Failure> {
        match self {
            Self::Driver(driver) => Ok(driver.clone()),
            Self::Cargo(target) => target.build(),
        }
    }
}

/// What to measure and what to do with the costs.
pub(crate) struct Measure {
    pub(crate) source: Source,
    pub(crate) file: Option<File>,
    pub(crate) only: Option<String>,
    pub(crate) guesser: Option<Guesser>,
    pub(crate) inputs: Inputs,
    pub(crate) before: Before,
    pub(crate) isolation: Isolation,
    pub(crate) backend: Backend,
    pub(crate) metrics: Metrics,
    pub(crate) format: Format,
}

/// Which inputs to look at.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Inputs {
    /// Those that the driver makes.
    Own,
    /// Dearer ones too, if there are any.
    Searched,
}

/// The file of recorded costs.
pub(crate) enum File {
    Record(PathBuf),
    Against(PathBuf),
}

impl Command {
    pub(crate) fn from_args(args: &[String]) -> Result<Self, Failure> {
        // When invoked as `cargo landaulet ...`, Cargo passes `"landaulet"` as the first argument.
        let args = match args.first().map(String::as_str) {
            Some("landaulet") => args.get(1..).unwrap_or_default(),
            _ => args,
        };
        let mut args = args.iter().cloned();
        match args.next().as_deref() {
            Some("measure") => Ok(Self::Measure(Measure::from_args(args)?)),
            Some("fit") => fit_args(args),
            Some("report") => Ok(Self::Report(report_args(args)?)),
            Some("compare") => Ok(Self::Compare(compare_args(args.collect())?)),
            Some("prove") => Ok(Self::Prove(prove_args(args)?)),
            Some("check-driver") => Ok(Self::CheckDriver(check_driver_args(args)?)),
            _ => Err(USAGE.into()),
        }
    }
}

fn check_driver_args(mut args: impl Iterator<Item = String>) -> Result<Driver, Failure> {
    if args.next().as_deref() != Some("--") {
        return Err(USAGE.into());
    }
    let program = args.next().ok_or(USAGE)?;
    Ok(Driver::new(program, args.collect()))
}

fn fit_args(mut args: impl Iterator<Item = String>) -> Result<Command, Failure> {
    let mut format = Format::Text;
    let first = args.next().ok_or(USAGE)?;
    let table = if first == "--format" {
        format = report_format(&args.next().ok_or(USAGE)?)?;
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

fn prove_args(mut args: impl Iterator<Item = String>) -> Result<Prove, Failure> {
    let (mut source, mut prover, mut report, mut only) = (None, None, None, None);
    let mut format = Format::Text;
    while let Some(arg) = args.next() {
        if !arg.starts_with("--") && source.is_none() {
            source = Some(arg.into());
            continue;
        }
        let value = args.next().ok_or(USAGE)?;
        match arg.as_str() {
            "--with" => prover = Some(Program::new(&value).ok_or(USAGE)?),
            "--report" => report = Some(value.into()),
            "--only" => only = Some(value),
            "--format" => format = report_format(&value)?,
            _ => return Err(USAGE.into()),
        }
    }
    Ok(Prove {
        source: source.ok_or(USAGE)?,
        prover: prover.ok_or(USAGE)?,
        report,
        only,
        format,
    })
}

/// One of the formats of what is no list of findings in files.
fn report_format(name: &str) -> Result<Format, Failure> {
    let format = Format::read(name).filter(|it| *it != Format::Sarif);
    Ok(format.ok_or(USAGE)?)
}

fn compare_args(mut args: Vec<String>) -> Result<Compare, Failure> {
    let since = args.iter().position(|arg| arg == "--since");
    let Some(since) = since else {
        return compare_reports_args(args.into_iter());
    };
    args.remove(since);
    if since >= args.len() {
        return Err(USAGE.into());
    }
    let revision = args.remove(since);
    let measure = Measure::from_args(args.into_iter())?;
    let Source::Cargo(target) = &measure.source else {
        return Err("`--since` builds what it measures: name an `--example` or a `--bin`".into());
    };
    if measure.inputs == Inputs::Searched {
        return Err("what `--search` finds is not compared: give it to `measure`".into());
    }
    if measure.format == Format::Sarif || measure.file.is_some() {
        return Err(USAGE.into());
    }
    Ok(Compare {
        format: measure.format,
        versions: Versions::Since {
            revision,
            target: target.clone(),
            measure: Box::new(measure),
        },
    })
}

fn compare_reports_args(mut args: impl Iterator<Item = String>) -> Result<Compare, Failure> {
    let mut format = Format::Text;
    let mut reports = Vec::new();
    while let Some(arg) = args.next() {
        if arg == "--format" {
            format = report_format(&args.next().ok_or(USAGE)?)?;
        } else {
            reports.push(PathBuf::from(arg));
        }
    }
    let [before, after] = <[PathBuf; 2]>::try_from(reports).map_err(|_| USAGE)?;
    Ok(Compare {
        versions: Versions::Reports { before, after },
        format,
    })
}

#[derive(Default)]
struct CargoSpec {
    target: Option<(TargetKind, String)>,
    package: Option<String>,
    profile: Option<String>,
}

impl CargoSpec {
    fn take_option(&mut self, option: &str, value: String) -> bool {
        match option {
            "--example" if self.target.is_none() => {
                self.target = Some((TargetKind::Example, value));
                true
            }
            "--bin" if self.target.is_none() => {
                self.target = Some((TargetKind::Bin, value));
                true
            }
            "--package" | "-p" if self.package.is_none() => {
                self.package = Some(value);
                true
            }
            "--profile" if self.profile.is_none() => {
                self.profile = Some(value);
                true
            }
            _ => false,
        }
    }

    fn is_empty(&self) -> bool {
        self.target.is_none() && self.package.is_none() && self.profile.is_none()
    }

    fn into_target(self) -> Option<CargoTarget> {
        let (kind, name) = self.target?;
        Some(CargoTarget::new(kind, name, self.package, self.profile))
    }
}

impl Measure {
    fn from_args(mut args: impl Iterator<Item = String>) -> Result<Self, Failure> {
        let mut measure = Self {
            source: Source::Driver(Driver::new(String::new(), Vec::new())),
            file: None,
            only: None,
            guesser: None,
            inputs: Inputs::Own,
            before: Before::Used,
            isolation: Isolation::Auto,
            backend: Backend::Valgrind,
            metrics: Metrics::default(),
            format: Format::Text,
        };
        let mut cargo = CargoSpec::default();
        let mut explicit_driver = None;
        while let Some(option) = args.next() {
            if option == "--" {
                let program = args.next().ok_or(USAGE)?;
                explicit_driver = Some(Driver::new(program, args.collect()));
                break;
            }
            if measure.take_flag(&option) {
                continue;
            }
            let value = args.next().ok_or(USAGE)?;
            if !cargo.take_option(&option, value.clone()) {
                measure.take_option(&option, value)?;
            }
        }
        measure.source = resolve_source(explicit_driver, cargo)?;
        Ok(measure)
    }

    fn take_flag(&mut self, option: &str) -> bool {
        match option {
            "--anew" => self.before = Before::Forgotten,
            "--search" => self.inputs = Inputs::Searched,
            "--batch" => self.isolation = Isolation::Batch,
            "--no-batch" => self.isolation = Isolation::PerRun,
            _ => return false,
        }
        true
    }

    fn take_option(&mut self, option: &str, value: String) -> Result<(), Failure> {
        match option {
            "--record" if self.file.is_none() => self.file = Some(File::Record(value.into())),
            "--against" if self.file.is_none() => self.file = Some(File::Against(value.into())),
            "--only" => self.only = Some(value),
            "--guess" => self.guesser = Some(Guesser::new(Program::new(&value).ok_or(USAGE)?)),
            "--format" => self.format = Format::read(&value).ok_or(USAGE)?,
            "--backend" => self.backend = Backend::read(&value).ok_or(USAGE)?,
            "--metric" => {
                let metric = Metric::parse_custom(&value).ok_or(USAGE)?;
                self.metrics.insert(metric);
            }
            _ => return Err(USAGE.into()),
        }
        Ok(())
    }
}

fn resolve_source(explicit: Option<Driver>, cargo: CargoSpec) -> Result<Source, Failure> {
    match explicit {
        Some(driver) if cargo.is_empty() => Ok(Source::Driver(driver)),
        None => Ok(Source::Cargo(cargo.into_target().ok_or(USAGE)?)),
        Some(_) => Err(USAGE.into()),
    }
}
