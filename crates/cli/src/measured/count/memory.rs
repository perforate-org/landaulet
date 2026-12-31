//! What was counted before, kept in a file to be used again while it still holds.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use super::image::{Code, hex};

/// What was counted of one driver.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub(super) struct Memory {
    /// The tools that counted, and what they took the processor for.
    counted_by: String,
    /// What each file held that the driver was made of, but for the program itself.
    made_of: BTreeMap<PathBuf, String>,
    functions: BTreeMap<String, Kept>,
    /// What the program holds now.
    #[serde(skip)]
    program: String,
}

/// What was counted of one function.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
struct Kept {
    /// What the program held.
    program: String,
    /// The code that the costs depend on, if it can be told.
    code: Option<Vec<Code>>,
    /// Each by the runs that it is the difference of.
    costs: BTreeMap<String, f64>,
}

/// Whether what was counted of a function still holds.
pub(super) enum Standing {
    /// It does, or nothing was.
    Settled,
    /// Its code is the same in another program. The runs with the highest cost tell whether they
    /// cost the same there.
    Unsure(String, f64),
}

impl Memory {
    /// What is known of a program, by what it holds, if nothing was counted.
    pub(super) fn new(program: String) -> Self {
        Self {
            program,
            ..Self::default()
        }
    }

    /// What the file holds, nothing if it cannot be read or something changed around the program.
    pub(super) fn read(self, file: &Path, counted_by: &str, sources: &[PathBuf]) -> Self {
        let text = std::fs::read(file).unwrap_or_default();
        let memory: Self = serde_json::from_slice(&text).unwrap_or_default();
        let same = |(path, held): (&PathBuf, &String)| print(path).as_ref() == Some(held);
        let holds = memory.counted_by == counted_by
            && sources.iter().all(|path| memory.made_of.contains_key(path))
            && memory.made_of.iter().all(same);
        if holds {
            Self {
                program: self.program,
                ..memory
            }
        } else {
            self
        }
    }

    /// Forgets what was counted of a function if its code is another now.
    pub(super) fn recall(&mut self, function: &str, has: impl Fn(&Code) -> bool) -> Standing {
        let Some(kept) = self.functions.get(function) else {
            return Standing::Settled;
        };
        if kept.program == self.program {
            return Standing::Settled;
        }
        let same = kept.code.as_ref().is_some_and(|code| code.iter().all(has));
        let highest = kept.costs.iter().max_by(|(_, a), (_, b)| a.total_cmp(b));
        if let Some((runs, cost)) = highest.filter(|_| same) {
            return Standing::Unsure(runs.clone(), *cost);
        }
        self.forget(function);
        Standing::Settled
    }

    /// Takes what was counted of a function to hold for the program as it is now.
    pub(super) fn confirm(&mut self, function: &str) {
        if let Some(kept) = self.functions.get_mut(function) {
            self.program.clone_into(&mut kept.program);
        }
    }

    pub(super) fn forget(&mut self, function: &str) {
        self.functions.remove(function);
    }

    pub(super) fn cost(&self, function: &str, runs: &str) -> Option<f64> {
        let kept = self.functions.get(function)?;
        let cost = kept.costs.get(runs).copied();
        cost.filter(|_| kept.program == self.program)
    }

    pub(super) fn learn(&mut self, function: &str, runs: String, cost: f64) {
        let functions = self.functions.entry(function.to_owned());
        let kept = functions.or_insert_with(|| Kept {
            program: self.program.clone(),
            code: Some(Vec::new()),
            costs: BTreeMap::new(),
        });
        kept.costs.insert(runs, cost);
    }

    /// Adds the code that new costs of a function depend on. None if it cannot be told.
    pub(super) fn depends(&mut self, function: &str, code: Option<Vec<Code>>) {
        if let Some(kept) = self.functions.get_mut(function) {
            kept.code = kept.code.take().zip(code).map(|(mut all, code)| {
                for one in code {
                    if !all.contains(&one) {
                        all.push(one);
                    }
                }
                all
            });
        }
    }

    /// Writes it down, with the files that the driver was made of.
    pub(super) fn write(
        mut self,
        file: &Path,
        counted_by: &str,
        made_of: impl IntoIterator<Item = PathBuf>,
    ) -> std::io::Result<()> {
        counted_by.clone_into(&mut self.counted_by);
        for path in made_of {
            if let Some(held) = print(&path) {
                self.made_of.insert(path, held);
            }
        }
        if let Some(directory) = file.parent() {
            std::fs::create_dir_all(directory)?;
        }
        // Put in place whole, whoever else reads or writes it.
        let new = file.with_extension(std::process::id().to_string());
        std::fs::write(&new, serde_json::to_vec(&self)?)?;
        std::fs::rename(new, file)
    }
}

/// Tells what a file holds from anything else. None if it cannot be read.
pub(super) fn print(path: &Path) -> Option<String> {
    Some(print_of(&std::fs::read(path).ok()?))
}

pub(super) fn print_of(bytes: &[u8]) -> String {
    hex(&Sha256::digest(bytes))
}

/// The file for a driver, by the words that run it. None without a home to keep it in.
pub(super) fn file(words: &[String]) -> Option<PathBuf> {
    Some(place(&words.join("\0"))?.with_extension("json"))
}

/// Where to keep what belongs to `name`. None without a home for it.
pub(crate) fn place(name: &str) -> Option<PathBuf> {
    let set =
        |name: &str| Some(PathBuf::from(std::env::var_os(name)?)).filter(|it| it.is_absolute());
    let cache = set("XDG_CACHE_HOME").or_else(|| Some(set("HOME")?.join(".cache")));
    Some(cache?.join("landaulet").join(print_of(name.as_bytes())))
}
