//! A program's machine code, told apart from where it happens to lie.
//!
//! Each change of a program moves what comes after it. The code of a function that did not change
//! then differs in the distances to what it calls and reads. Those are left out, and what is there
//! takes their place: a function by its name, and data by what it holds.

mod print;
mod program;

use std::collections::BTreeSet;
use std::fmt::Write;

use serde::{Deserialize, Serialize};

use print::print;
use program::Program;

/// The code of a function that a run went through.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(super) struct Code {
    symbol: String,
    /// Where it lies in the function, each part with its start and its length.
    parts: Vec<(u64, u64)>,
    print: String,
}

/// The code of a program.
pub(super) struct Image(Program);

impl Image {
    /// None if it is no program for x86-64 with the names of its functions.
    pub(super) fn read(bytes: &[u8]) -> Option<Self> {
        Program::read(bytes).map(Self)
    }

    /// The code at the addresses, which are those of instructions of the function.
    pub(super) fn code(&self, symbol: &str, at: &BTreeSet<u64>) -> Option<Code> {
        let holds = |(from, to): &(u64, u64)| at.iter().all(|at| (*from..*to).contains(at));
        let function = self.0.functions(symbol).find(holds)?;
        let mut parts: Vec<(u64, u64)> = Vec::new();
        for at in at {
            let length = self.0.step(*at)?.next.checked_sub(*at)?;
            let from = at.checked_sub(function.0)?;
            match parts.last_mut() {
                Some((last, long)) if last.checked_add(*long) == Some(from) => {
                    *long = long.checked_add(length)?;
                }
                _ => parts.push((from, length)),
            }
        }
        Some(Code {
            symbol: symbol.to_owned(),
            print: print(&self.0, function, &parts)?,
            parts,
        })
    }

    /// Whether the program holds the same code, wherever it lies.
    pub(super) fn has(&self, code: &Code) -> bool {
        let functions = self.0.functions(&code.symbol);
        let mut prints = functions.map(|function| print(&self.0, function, &code.parts));
        prints.any(|print| print.as_ref() == Some(&code.print))
    }
}

pub(super) fn hex(bytes: &[u8]) -> String {
    bytes.iter().fold(String::new(), |mut text, byte| {
        // Writing to a string does not fail.
        _ = write!(text, "{byte:02x}");
        text
    })
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;
    use std::path::Path;
    use std::process::Command;

    use super::{Code, Image};

    /// A program, built with some of its code put in, left out or changed.
    fn image(name: &str, changes: &[&str]) -> Image {
        let source =
            Path::new(env!("CARGO_MANIFEST_DIR")).join("src/measured/count/image/sample.rs");
        let program = std::env::temp_dir().join(format!("{name}-{}", std::process::id()));
        let mut rustc = Command::new("rustc");
        rustc.args(["--edition=2024", "-Cdebuginfo=0", "-Copt-level=1"]);
        rustc.args(["-Csymbol-mangling-version=v0", "--crate-name=sample"]);
        for change in changes {
            rustc.args(["--cfg", change]);
        }
        let status = rustc.arg("-o").arg(&program).arg(source).status().unwrap();
        assert!(status.success());
        let image = Image::read(&std::fs::read(&program).unwrap()).unwrap();
        std::fs::remove_file(program).unwrap();
        image
    }

    impl Image {
        /// All the code of the function that the symbol names.
        fn whole(&self, symbol: &str) -> Code {
            let (mut next, end) = self.0.functions(symbol).next().unwrap();
            let mut at = BTreeSet::new();
            while next < end {
                at.insert(next);
                next = self.0.step(next).unwrap().next;
            }
            self.code(symbol, &at).unwrap()
        }
    }

    #[test]
    fn only_a_function_that_changed_differs() {
        let before = image("before", &[]);
        let after = image("after", &["moved", "changed"]);
        for name in ["steps", "table", "first", "leads_on", "fills"] {
            let code = before.whole(name);
            assert!(before.has(&code) && after.has(&code), "{name}");
        }
        for name in ["body", "data", "word"] {
            let code = before.whole(name);
            assert!(before.has(&code) && !after.has(&code), "{name}");
        }
    }

    #[test]
    fn what_did_not_run_may_change() {
        let before = image("ran", &[]);
        let after = image("ran-changed", &["changed"]);
        let first = BTreeSet::from([before.0.functions("body").next().unwrap().0]);
        assert!(after.has(&before.code("body", &first).unwrap()));
    }

    #[test]
    fn a_program_without_names_is_not_read() {
        assert!(Image::read(b"#!/bin/sh").is_none());
    }
}
