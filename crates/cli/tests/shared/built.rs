//! The examples in C and C++, built as the README says.

use std::path::{Path, PathBuf};
use std::process::Command;

/// What makes a program of an example.
#[derive(Clone, Copy)]
pub(crate) enum Compiler {
    C,
    Cpp,
}

impl Compiler {
    /// Where the source of an example is, from this package on.
    pub(crate) fn source(self, example: &str) -> String {
        match self {
            Self::C => format!("../../c/examples/{example}.c"),
            Self::Cpp => format!("../../cpp/examples/{example}.cpp"),
        }
    }

    /// Where the program goes.
    pub(crate) fn built(self, example: &str) -> PathBuf {
        let language = match self {
            Self::C => "c",
            Self::Cpp => "cpp",
        };
        Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("{example}-in-{language}"))
    }

    pub(crate) fn build(self, example: &str) {
        let (compiler, standard, headers) = match self {
            Self::C => ("gcc", "-std=c11", "../../c"),
            Self::Cpp => ("g++", "-std=c++17", "../../cpp"),
        };
        let built = Command::new(compiler)
            .current_dir(env!("CARGO_MANIFEST_DIR"))
            .args([
                standard, "-Wall", "-Wextra", "-Werror", "-O2", "-g", "-I", headers,
            ])
            .args([&self.source(example), "-o"])
            .arg(self.built(example))
            .arg("-lm")
            .status();
        assert!(built.unwrap().success(), "{example} is not built");
    }
}
