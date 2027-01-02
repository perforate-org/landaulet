//! How often the search for dearer inputs finds one where there is one: over the programs named
//! `adversaries` and `adversaries_more` in the examples of Python, Rust, C and C++, which say what is
//! known of each. What comes out is in `adversaries.md`.

#![expect(clippy::unwrap_used, reason = "a test stops at the first surprise")]

#[path = "shared/built.rs"]
mod built;

use std::fmt::Write as _;
use std::path::Path;
use std::process::{Command, Output};
use std::thread;

use built::Compiler;
use serde_json::Value;

/// How many functions to search at once.
const AT_ONCE: usize = 3;

/// Examples of a language.
#[derive(Clone, Copy)]
enum Language {
    Python,
    Rust,
    Compiled(Compiler),
}

impl Language {
    fn source(self, example: &str) -> String {
        let path = match self {
            Self::Python => format!("../../python/examples/{example}.py"),
            Self::Rust => format!("../rust/examples/{example}.rs"),
            Self::Compiled(compiler) => compiler.source(example),
        };
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(path);
        std::fs::read_to_string(path).unwrap()
    }

    /// The functions in an example, as it says of them.
    fn all(self, example: &str) -> Vec<(Known, String)> {
        let source = self.source(example);
        match self {
            Self::Python => Known::all(&source),
            Self::Rust => {
                let calls = source.split("let suite = ").skip(1);
                let calls = calls.filter_map(|call| {
                    let known = if call.starts_with("beaten(") {
                        Known::Beaten
                    } else if call.starts_with("holds(") {
                        Known::Holds
                    } else {
                        return None;
                    };
                    Some((known, call.split('"').nth(1)?.to_owned()))
                });
                calls.collect()
            }
            Self::Compiled(_) => {
                let lines = source.lines().filter_map(|line| {
                    let is = |known: &str| line.trim_start().contains(known);
                    let known = if is("beaten(") {
                        Known::Beaten
                    } else if is("holds(") {
                        Known::Holds
                    } else {
                        return None;
                    };
                    Some((known, line.split('"').nth(1)?.to_owned()))
                });
                lines.collect()
            }
        }
    }

    fn search(self, example: &str, name: &str) -> Output {
        let args = ["--format", "json", "--only", name];
        match self {
            Self::Python => {
                let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../python/examples");
                let driver = root.join(example).with_extension("py");
                search()
                    .args(args)
                    .args(["--backend", "driver", "--", "python3"])
                    .arg(driver)
                    .output()
                    .unwrap()
            }
            // Built by the tool itself, which asks for debug information.
            Self::Rust => search()
                .args(args)
                // One after the other in a run of Valgrind, which is far faster.
                .args(["--batch", "--example", example, "--package", "landaulet"])
                .output()
                .unwrap(),
            Self::Compiled(compiler) => search()
                .args(args)
                .args(["--batch", "--"])
                .arg(compiler.built(example))
                .output()
                .unwrap(),
        }
    }
}

/// What the example says of a function, some lines before it.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Known {
    Beaten,
    Holds,
}

impl Known {
    /// Of all the functions in the source of an example, by their names.
    fn all(source: &str) -> Vec<(Self, String)> {
        let mut last = None;
        let mut all = Vec::new();
        for line in source.lines() {
            if line.starts_with("@beaten(") {
                last = Some(Self::Beaten);
            } else if line.starts_with("@holds(") {
                last = Some(Self::Holds);
            } else if let Some(rest) = line.strip_prefix("def ")
                && let Some(known) = last.take()
            {
                all.push((known, rest.split('(').next().unwrap().to_owned()));
            }
        }
        all
    }

    const fn as_str(self) -> &'static str {
        match self {
            Self::Beaten => "yes",
            Self::Holds => "no",
        }
    }
}

fn search() -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_landaulet"));
    command
        .args(["measure", "--anew", "--search"])
        .env(
            "PYTHONPATH",
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../python"),
        )
        .env(
            "XDG_CACHE_HOME",
            Path::new(env!("CARGO_TARGET_TMPDIR")).join("adversaries"),
        );
    command
}

/// What is found of a function, and whether that is right.
fn found(
    language: Language,
    example: &str,
    (known, name): &(Known, String),
) -> (String, &'static str) {
    let output = language.search(example, name);
    let told: Value = serde_json::from_slice(&output.stdout).unwrap();
    let at = |pointer: &str| told.pointer(pointer).and_then(Value::as_str);
    let orders = "/functions/0/search/orders/0";
    let order = at(orders).unwrap_or("more than declared");
    let verdict = at("/functions/0/search/verdict");
    let verdict = verdict.unwrap_or_else(|| panic!("no search of {name}: {told}"));
    let is_beaten = *known == Known::Beaten;
    let judged = |is_right| if is_right { "right" } else { "WRONG" };
    match verdict {
        "broken" => {
            assert_eq!(output.status.code(), Some(1), "{name}");
            (order.to_owned(), judged(is_beaten))
        }
        "broken_if_allowed" => (format!("{order}, on unusual values"), judged(is_beaten)),
        "unclear" => ("not settled".to_owned(), "unsettled"),
        _ => ("nothing".to_owned(), judged(!is_beaten)),
    }
}

fn table(language: Language, example: &str) -> String {
    let known = language.all(example);
    if let Language::Compiled(compiler) = language {
        compiler.build(example);
    }
    let mut rows = String::new();
    for some in known.chunks(AT_ONCE) {
        let results: Vec<_> = thread::scope(|scope| {
            let each = some.iter();
            let searches: Vec<_> = each
                .map(|function| scope.spawn(|| found(language, example, function)))
                .collect();
            let results = searches.into_iter().map(|it| it.join().unwrap());
            results.collect()
        });
        for ((known, name), (found, judged)) in some.iter().zip(results) {
            writeln!(
                rows,
                "| `{name}` | {} | {found} | {judged} |",
                known.as_str()
            )
            .unwrap();
        }
    }
    format!("| Program | Costs more on some | Found | |\n| --- | --- | --- | --- |\n{rows}")
}

/// Checks a table against the one written down.
fn check(language: Language, example: &str) {
    let table = table(language, example);
    assert!(
        include_str!("adversaries.md").contains(&table),
        "write into tests/adversaries.md:\n{table}"
    );
}

#[test]
fn what_it_was_made_for() {
    check(Language::Python, "adversaries");
}

#[test]
fn what_it_was_not_made_for() {
    check(Language::Python, "adversaries_more");
}

#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
#[test]
fn what_it_was_made_for_in_rust() {
    check(Language::Rust, "adversaries");
}

#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
#[test]
fn what_it_was_not_made_for_in_rust() {
    check(Language::Rust, "adversaries_more");
}

#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
#[test]
fn what_it_was_made_for_in_c() {
    check(Language::Compiled(Compiler::C), "adversaries");
}

#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
#[test]
fn what_it_was_not_made_for_in_c() {
    check(Language::Compiled(Compiler::C), "adversaries_more");
}

#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
#[test]
fn what_it_was_made_for_in_cpp() {
    check(Language::Compiled(Compiler::Cpp), "adversaries");
}

#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
#[test]
fn what_it_was_not_made_for_in_cpp() {
    check(Language::Compiled(Compiler::Cpp), "adversaries_more");
}

#[test]
fn what_is_built_in_is_counted_by_valgrind() {
    let driver = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/dedupe.py");
    let output = search()
        .args(["--", "python3"])
        .arg(driver)
        .output()
        .unwrap();
    let said = String::from_utf8(output.stdout).unwrap();
    for part in [
        "GROWS FASTER than T(n) ∈ O(n), as declared, where xs is ",
        ": T(n) ∈ O(n²)",
        "unlike the driver's own inputs, where xs holds no numbers as large or small",
    ] {
        assert!(said.contains(part), "{said}");
    }
    // They may be none that the function is meant for.
    assert_eq!(output.status.code(), Some(0), "{said}");
}
