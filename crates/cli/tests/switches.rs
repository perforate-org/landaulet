//! Whether the switches told of in `examples/switches.rs` are those out of place, and whether the
//! places told instead are better, by what both ways cost on their own. It needs Valgrind.

#![expect(clippy::unwrap_used, reason = "a test stops at the first surprise")]

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::LazyLock;

use serde_json::Value;

/// What the tool says of the example, as JSON.
static TOLD: LazyLock<String> = LazyLock::new(|| told(&["--format", "json"]));

fn told(options: &[&str]) -> String {
    let driver = Path::new(env!("CARGO_BIN_EXE_landaulet"));
    let driver = driver.parent().unwrap().join("examples/switches");
    let output = Command::new(env!("CARGO_BIN_EXE_landaulet"))
        .args(["measure", "--batch"])
        .args(options)
        .arg("--")
        .arg(driver)
        .env("XDG_CACHE_HOME", file("switches-cache"))
        .output()
        .unwrap();
    String::from_utf8(output.stdout).unwrap()
}

fn file(name: &str) -> PathBuf {
    Path::new(env!("CARGO_TARGET_TMPDIR")).join(name)
}

fn functions() -> Vec<Value> {
    let told: Value = serde_json::from_str(&TOLD).unwrap();
    told.pointer("/functions")
        .unwrap()
        .as_array()
        .unwrap()
        .clone()
}

fn function(name: &str) -> Value {
    let mut functions = functions().into_iter();
    functions.find(|it| it["name"] == name).unwrap()
}

/// What a function costs, by size.
fn costs(name: &str) -> BTreeMap<u64, f64> {
    let function = function(name);
    let parts = function.pointer("/cases/0/parts").unwrap().clone();
    let parts = parts.as_array().unwrap().iter();
    let points = parts.flat_map(|part| part["points"].as_array().unwrap());
    let cost = |point: &Value| {
        let size = point.pointer("/sizes/n").unwrap().as_f64().unwrap();
        (
            format!("{size}").parse().unwrap(),
            point["cost"].as_f64().unwrap(),
        )
    };
    points.map(cost).collect()
}

#[test]
fn only_what_is_out_of_place_is_told() {
    let mut found = Vec::new();
    for function in functions() {
        for switch in function["switches"].as_array().into_iter().flatten() {
            let name = function["name"].as_str().unwrap().to_owned();
            let verdict = switch["verdict"].as_str().unwrap().to_owned();
            found.push((name, verdict, switch["after"].as_f64().unwrap().to_string()));
        }
    }
    let of = |name: &str, verdict: &str, after: &str| {
        (name.to_owned(), verdict.to_owned(), after.to_owned())
    };
    let expected = [
        of("switches_at_12", "too_late", "12"),
        of("switches_at_20", "too_late", "20"),
        of("switches_at_100", "too_late", "100"),
        of("twice_from_17_by_marks", "too_early", "16"),
        of("lookup", "too_late", "48"),
    ];
    assert_eq!(found, expected);
}

/// Where both were measured, `first` costs no more up to the size told, and `second` less from
/// there to the switch.
#[test]
fn the_place_told_is_better() {
    let better = |name: &str| {
        function(name)["switches"][0]["better_after"]
            .as_f64()
            .unwrap()
    };
    let [scan, halve] = ["scan", "halve"].map(costs);
    let last = better("lookup");
    for (size, scan) in &scan {
        if let Some(halve) = halve.get(size).filter(|_| *size <= 48) {
            let size = f64::from(u32::try_from(*size).unwrap());
            assert_eq!(
                scan <= halve,
                size <= last,
                "{size}: {scan}, {halve}, {last}"
            );
        }
    }
    // Without the two by themselves it is only known to be there or below.
    assert!(better("switches_at_20") >= last);
    assert!(better("switches_at_100") >= last);
    let [pairs, marks] = ["twice_by_pairs", "twice_by_marks"].map(costs);
    let last = better("twice_from_17_by_marks");
    let sizes = pairs
        .iter()
        .filter_map(|(size, cost)| Some((size, cost, marks.get(size)?)));
    let mut compared = 0;
    for (size, pairs, marks) in sizes {
        let size = f64::from(u32::try_from(*size).unwrap());
        if (17.0..=last).contains(&size) {
            compared += 1;
            assert!(pairs < marks, "{size}: {pairs}, {marks}, {last}");
        }
    }
    assert!(compared > 0);
}

#[test]
fn a_constant_is_told_unless_it_is_kept() {
    assert_eq!(function("lookup")["switches"][0]["constant"], "SCAN_MAX");
    let kept = function("lookup_on_purpose");
    assert_eq!(kept["kept"][0]["callee"], "KEPT_MAX");
    assert_eq!(kept["kept"][0]["status"], "active");
}

#[test]
fn a_switch_is_a_warning_and_in_the_report() {
    let sarif = told(&["--format", "sarif", "--only", "switches_at_20"]);
    let sarif: Value = serde_json::from_str(&sarif).unwrap();
    let result = &sarif["runs"][0]["results"][0];
    assert_eq!(result["ruleId"], "landaulet/switch-out-of-place");
    assert_eq!(result["level"], "warning");

    let report = file("switches.json");
    std::fs::write(&report, &*TOLD).unwrap();
    let html = Command::new(env!("CARGO_BIN_EXE_landaulet"))
        .arg("report")
        .arg(&report)
        .output()
        .unwrap();
    let html = String::from_utf8(html.stdout).unwrap();
    assert_eq!(html.matches("Where it goes another way").count(), 5);
    assert!(html.contains("SWITCHES TOO LATE"), "{html}");
}
