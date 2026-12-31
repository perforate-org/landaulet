//! What was counted before of a driver, and what of it still holds.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Mutex, MutexGuard, PoisonError};

use super::history::History;
use super::image::{Code, Image};
use super::memory::{self, Memory, Standing};
use super::trace::Trace;
use crate::Failure;

/// Whether to use what was counted before.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Before {
    #[default]
    Used,
    /// It is counted anew, for the next time.
    Forgotten,
}

/// The costs counted before and now.
pub(super) struct Past {
    program: PathBuf,
    image: Option<Image>,
    /// The files, besides the program, that the driver is known to be made of.
    files: Vec<PathBuf>,
    counted_by: String,
    file: Option<PathBuf>,
    known: Mutex<Known>,
}

/// What is known by the name of the function.
#[derive(Default)]
struct Known {
    memory: Memory,
    /// What each did in the runs counted now.
    histories: BTreeMap<String, History>,
    /// The files, besides the program, whose code ran.
    libraries: BTreeSet<PathBuf>,
    /// Those of which something was counted now.
    anew: BTreeSet<String>,
}

impl Past {
    /// `words` run the driver: its program and the arguments. `sources` are the files that it says
    /// it is made of, none if it is only its machine code.
    pub(super) fn open(
        words: &[String],
        sources: Vec<PathBuf>,
        before: Before,
    ) -> Result<Self, Failure> {
        let program = words.first().map(String::as_str).unwrap_or_default();
        let program = found(program).ok_or_else(|| format!("`{program}` is not found"))?;
        let bytes = std::fs::read(&program)?;
        let counted_by = counted_by()?;
        let is_code = sources.is_empty();
        let arguments = words.iter().skip(1).map(PathBuf::from);
        let mut files = sources;
        files.extend(arguments.filter(|path| path.is_file()));
        let file = memory::file(words);
        let memory = Memory::new(memory::print_of(&bytes));
        let memory = match (&file, before) {
            (Some(file), Before::Used) => memory.read(file, &counted_by, &files),
            _ => memory,
        };
        Ok(Self {
            image: Image::read(&bytes).filter(|_| is_code),
            program,
            files,
            counted_by,
            file,
            known: Mutex::new(Known {
                memory,
                ..Known::default()
            }),
        })
    }

    fn known(&self) -> MutexGuard<'_, Known> {
        self.known.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Whether the trace of one more run would say more: what code of the program it ran, or which
    /// libraries.
    pub(super) fn wants_trace(&self) -> bool {
        self.image.is_some() || self.known().libraries.is_empty()
    }

    /// Sees whether what was counted of a function still holds, if need be by what runs cost now.
    pub(super) fn recall(&self, function: &str, count: impl Fn(&str) -> Option<f64>) {
        let has = |code: &Code| self.image.as_ref().is_some_and(|image| image.has(code));
        let standing = self.known().memory.recall(function, has);
        if let Standing::Unsure(runs, before) = standing {
            let same = count(&runs).is_some_and(|now| now.total_cmp(&before).is_eq());
            let memory = &mut self.known().memory;
            if same {
                memory.confirm(function);
            } else {
                memory.forget(function);
            }
        }
    }

    /// The functions that the code of one leads to, by symbol. None if the code cannot be read.
    pub(super) fn leads_to(&self, symbol: &str) -> Vec<String> {
        let found = self.image.as_ref().map(|it| it.leads_to(symbol));
        let found = found.into_iter().flatten();
        found.map(str::to_owned).collect()
    }

    /// The symbols of the program's functions for which that holds.
    pub(super) fn symbols(&self, is: impl Fn(&str) -> bool) -> BTreeSet<String> {
        let all = self.image.iter().flat_map(Image::symbols);
        all.filter(|it| is(it)).map(str::to_owned).collect()
    }

    pub(super) fn cost(&self, function: &str, runs: &str) -> Option<f64> {
        self.known().memory.cost(function, runs)
    }

    pub(super) fn learn(&self, function: &str, runs: String, cost: f64) {
        let mut known = self.known();
        known.anew.insert(function.to_owned());
        known.memory.learn(function, runs, cost);
    }

    pub(super) fn add(&self, function: &str, trace: Trace) {
        let mut known = self.known();
        let files = trace.functions.keys().map(|place| Path::new(&place.file));
        let files = files.filter(|file| file.is_absolute() && *file != self.program);
        known.libraries.extend(files.map(Path::to_owned));
        let history = known.histories.entry(function.to_owned());
        history.or_default().add(trace);
    }

    /// Whether nothing was counted now of a function.
    pub(super) fn is_all(&self, function: &str) -> bool {
        !self.known().anew.contains(function)
    }

    /// Writes down what is known, for the next time.
    pub(super) fn close(&self) -> std::io::Result<()> {
        let known = self.known();
        let Some(file) = &self.file else {
            return Ok(());
        };
        let mut memory = known.memory.clone();
        for function in &known.anew {
            let history = known.histories.get(function);
            memory.depends(function, history.and_then(|it| self.code(it)));
        }
        let made_of = known.libraries.iter().chain(&self.files).cloned();
        memory.write(file, &self.counted_by, made_of)
    }

    /// The code of the program that a cost depends on. None if some has no name.
    fn code(&self, history: &History) -> Option<Vec<Code>> {
        let image = self.image.as_ref()?;
        let matters = history.matters().into_iter();
        let own = matters.filter(|(place, _)| Path::new(&place.file) == self.program);
        own.map(|(place, at)| image.code(&place.symbol, at))
            .collect()
    }
}

/// Where a program is that a command starts.
fn found(program: &str) -> Option<PathBuf> {
    let paths = std::env::var_os("PATH").unwrap_or_default();
    let mut places: Vec<_> = std::env::split_paths(&paths)
        .map(|path| path.join(program))
        .collect();
    if program.contains('/') {
        places = vec![program.into()];
    }
    places.iter().find(|it| it.is_file())?.canonicalize().ok()
}

/// What the counts depend on besides the driver: landaulet, Valgrind and the processor, of which
/// the C library chooses its code.
fn counted_by() -> Result<String, Failure> {
    let output = Command::new("valgrind").arg("--version").output();
    let output = output.map_err(|error| format!("`valgrind` does not start: {error}"))?;
    let valgrind = String::from_utf8_lossy(&output.stdout);
    let processor = std::fs::read_to_string("/proc/cpuinfo").unwrap_or_default();
    let flags = processor.lines().find(|line| line.starts_with("flags"));
    let flags = memory::print_of(flags.unwrap_or_default().as_bytes());
    let own = env!("CARGO_PKG_VERSION");
    Ok(format!("landaulet {own}, {}, {flags}", valgrind.trim()))
}
