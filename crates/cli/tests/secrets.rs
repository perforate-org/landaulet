//! Whether landaulet finds out which functions of the examples `secrets` and `secrets_more`, in Rust, C
//! and C++, give their secret away, as `secrets.md` says. It needs Valgrind, and the examples as they are
//! released: without that, they do other things.

#![expect(clippy::unwrap_used, reason = "a test stops at the first surprise")]

#[path = "shared/built.rs"]
mod built;

use std::collections::BTreeMap;
use std::path::Path;
use std::process::Command;

use built::Compiler;
use serde_json::Value;

const TOLD: &str = include_str!("secrets.md");

/// How landaulet is asked about an example in Rust.
fn in_rust(example: &str) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_cargo-landaulet"));
    command
        .args(["landaulet", "measure", "--batch", "--format", "json"])
        .args(["--package", "landaulet-cli", "--example", example])
        .env(
            "XDG_CACHE_HOME",
            Path::new(env!("CARGO_TARGET_TMPDIR")).join(example),
        );
    command
}

/// The same about one in C or C++, built for that.
fn built_by(compiler: Compiler, example: &str) -> Command {
    compiler.build(example);
    let driver = compiler.built(example);
    let mut command = Command::new(env!("CARGO_BIN_EXE_landaulet"));
    command
        .args(["measure", "--batch", "--format", "json", "--"])
        .arg(&driver)
        .env("XDG_CACHE_HOME", driver.with_extension("cache"));
    command
}

/// What landaulet says of each function, by its name.
fn measured(mut command: Command) -> BTreeMap<String, Value> {
    let output = command.output().unwrap();
    let report: Value = serde_json::from_slice(&output.stdout).unwrap_or_else(|error| {
        let said = String::from_utf8_lossy(&output.stderr);
        panic!("{error}: {said}")
    });
    let functions = report
        .pointer("/functions")
        .unwrap()
        .as_array()
        .unwrap()
        .iter();
    let secret = |it: &Value| {
        (
            it.pointer("/name").unwrap().as_str().unwrap().to_owned(),
            it.pointer("/secrets/0").unwrap().clone(),
        )
    };
    functions.map(secret).collect()
}

/// What `secrets.md` says is found, by the name of the function, in the tables under a title.
fn told(title: &str) -> BTreeMap<String, String> {
    let after = TOLD.split_once(&format!("## {title}\n")).unwrap().1;
    let part = after.split("\n## ").next().unwrap();
    let rows = part.lines().filter_map(|line| {
        let cells: Vec<_> = line.split('|').map(str::trim).collect();
        let ["", name, _, found, _, ""] = cells[..] else {
            return None;
        };
        let name = name.strip_prefix('`')?.strip_suffix('`')?;
        Some((name.to_owned(), found.to_owned()))
    });
    rows.collect()
}

fn found(secret: &Value) -> &'static str {
    match secret.pointer("/verdict").unwrap().as_str().unwrap() {
        "leaks" => "yes",
        "holds" => "no",
        _ => "not told",
    }
}

fn check(command: Command, title: &str) {
    let measured = measured(command);
    let each = measured.iter();
    let found: BTreeMap<_, _> = each
        .map(|(name, secret)| (name.clone(), found(secret).to_owned()))
        .collect();
    assert_eq!(found, told(title), "{measured:#?}");
}

#[test]
#[cfg_attr(debug_assertions, ignore = "slow unless with --release")]
fn those_it_was_made_for() {
    check(in_rust("secrets"), "Rust: what it was made for");
}

#[test]
#[cfg_attr(debug_assertions, ignore = "slow unless with --release")]
fn those_written_later() {
    check(in_rust("secrets_more"), "Rust: what was written later");
}

#[test]
#[cfg_attr(debug_assertions, ignore = "slow unless with --release")]
fn those_it_was_made_for_in_c() {
    check(built_by(Compiler::C, "secrets"), "C: what it was made for");
}

#[test]
#[cfg_attr(debug_assertions, ignore = "slow unless with --release")]
fn those_written_later_in_c() {
    check(
        built_by(Compiler::C, "secrets_more"),
        "C: what was written later",
    );
}

#[test]
#[cfg_attr(debug_assertions, ignore = "slow unless with --release")]
fn those_it_was_made_for_in_cpp() {
    check(
        built_by(Compiler::Cpp, "secrets"),
        "C++: what it was made for",
    );
}

#[test]
#[cfg_attr(debug_assertions, ignore = "slow unless with --release")]
fn those_written_later_in_cpp() {
    check(
        built_by(Compiler::Cpp, "secrets_more"),
        "C++: what was written later",
    );
}
