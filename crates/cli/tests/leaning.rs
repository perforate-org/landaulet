//! How often it is right that a function leans on another costing less than it declares: over the
//! callers in `examples/leaning.rs`, which say what is known of each. What comes out is in
//! `leaning.md`. It needs Valgrind.

#![cfg(all(target_os = "linux", target_arch = "x86_64"))]
#![expect(clippy::unwrap_used, reason = "a test stops at the first surprise")]

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::LazyLock;

use serde_json::Value;

/// What the example is told, as JSON.
static TOLD: LazyLock<String> = LazyLock::new(|| told(&["--format", "json"]));

fn told(options: &[&str]) -> String {
    // Built by the tool itself, which asks for debug information.
    let output = Command::new(env!("CARGO_BIN_EXE_landaulet"))
        .arg("measure")
        .args(options)
        .args(["--example", "leaning", "--package", "landaulet-cli"])
        .env("XDG_CACHE_HOME", file("leaning-cache"))
        .output()
        .unwrap();
    String::from_utf8(output.stdout).unwrap()
}

fn file(name: &str) -> PathBuf {
    Path::new(env!("CARGO_TARGET_TMPDIR")).join(name)
}

/// The callers in the source of the example, each with the first word of what it says of it.
fn known() -> Vec<(String, String)> {
    let source = include_str!("../examples/leaning.rs");
    let mut known = Vec::new();
    let mut word = "";
    for line in source.lines() {
        if let Some(text) = line.strip_prefix("/// ") {
            let first = text.split([' ', ':', ',']).next().unwrap();
            if ["LEANS", "UNSEEN", "Fine"].contains(&first) {
                word = first;
            }
        } else if let Some(rest) = line.strip_prefix("fn ") {
            if !word.is_empty() {
                let name = rest.split(['(', '<']).next().unwrap();
                known.push((name.to_owned(), word.to_owned()));
            }
            word = "";
        }
    }
    known
}

/// The verdicts on the functions that one calls.
fn verdicts(functions: &Value, name: &str) -> String {
    let mut functions = functions["functions"].as_array().unwrap().iter();
    let function = functions.find(|it| it["name"] == name).unwrap();
    let leans = function["leans"].as_array().into_iter().flatten();
    let verdicts: Vec<_> = leans.map(|it| it["verdict"].as_str().unwrap()).collect();
    verdicts.join(", ")
}

#[test]
fn how_often_it_is_right() {
    let functions: Value = serde_json::from_str(&TOLD).unwrap();
    let rows = known().into_iter().map(|(name, word)| {
        let found = verdicts(&functions, &name);
        let (truth, expected) = match word.as_str() {
            "LEANS" => ("on less than declared", "unpromised"),
            "UNSEEN" => ("on not calling it", "unmeasured"),
            _ => ("no", ""),
        };
        let judged = match (found.as_str(), expected) {
            (found, expected) if found == expected => "right",
            ("", _) => "WRONG: missed",
            _ => "WRONG: false alarm",
        };
        let found = if found.is_empty() { "nothing" } else { &found };
        format!("| `{name}` | {truth} | {found} | {judged} |\n")
    });
    let rows: String = rows.collect();
    let table = format!("| Caller | Leans | Found | |\n| --- | --- | --- | --- |\n{rows}");
    assert!(
        include_str!("leaning.md").contains(&table),
        "write into tests/leaning.md:\n{table}"
    );
}

#[test]
fn it_is_a_warning_and_in_the_report() {
    let sarif = told(&["--format", "sarif", "--only", "once"]);
    let sarif: Value = serde_json::from_str(&sarif).unwrap();
    let result = &sarif["runs"][0]["results"][0];
    assert_eq!(result["ruleId"], "landaulet/leans-on-unpromised");
    assert_eq!(result["level"], "warning");

    let report = file("leaning.json");
    std::fs::write(&report, &*TOLD).unwrap();
    let html = Command::new(env!("CARGO_BIN_EXE_landaulet"))
        .arg("report")
        .arg(&report)
        .output()
        .unwrap();
    let html = String::from_utf8(html.stdout).unwrap();
    assert!(html.contains("What it leans on"), "{html}");
}
