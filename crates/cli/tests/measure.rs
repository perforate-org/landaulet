//! The whole tool on a driver, which needs Valgrind.

#![expect(clippy::unwrap_used, reason = "a test stops at the first surprise")]

use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn landaulet(args: &[&str]) -> Output {
    let tool = Path::new(env!("CARGO_BIN_EXE_landaulet"));
    let driver = tool.parent().unwrap().join("examples/driver");
    let mut command = Command::new(tool);
    command.arg("measure").args(args).arg("--").arg(driver);
    command.output().unwrap()
}

fn said(output: &Output) -> String {
    String::from_utf8(output.stdout.clone()).unwrap() + &String::from_utf8_lossy(&output.stderr)
}

fn file(name: &str) -> PathBuf {
    Path::new(env!("CARGO_TARGET_TMPDIR")).join(name)
}

#[test]
fn a_function_that_grows_faster_than_declared_fails() {
    let output = landaulet(&["--only", "liar"]);
    assert_eq!(output.status.code(), Some(1), "{}", said(&output));
    assert!(
        said(&output).contains("GROWS FASTER than T(n) ∈ O(1), as declared"),
        "{}",
        said(&output)
    );
}

#[test]
fn a_caller_is_set_against_what_it_calls() {
    let record = file("caller.json");
    let output = landaulet(&["--record", record.to_str().unwrap()]);
    let said = said(&output);
    let place = |name: &str| said.lines().position(|line| line == name).unwrap();
    assert!(place("sum") < place("twice"), "{said}");
    let twice = said
        .lines()
        .skip(place("twice"))
        .collect::<Vec<_>>()
        .join("\n");
    assert!(twice.contains("as declared"), "{said}");
    assert!(twice.contains("T(n) = 2 · T_sum(n)"), "{said}");
    assert!(twice.contains("calls 100% of it"), "{said}");
    assert!(twice.contains("declared as unknown"), "{said}");
}

#[test]
fn a_function_dearer_than_recorded_fails() {
    let record = file("record.json");
    let path = record.to_str().unwrap();
    std::fs::write(&record, r#"{"functions":{}}"#).unwrap();
    let output = landaulet(&["--only", "sum", "--record", path]);
    assert_eq!(output.status.code(), Some(0), "{}", said(&output));
    let output = landaulet(&["--only", "sum", "--against", path]);
    assert_eq!(output.status.code(), Some(0), "{}", said(&output));

    let text = std::fs::read_to_string(&record).unwrap();
    // The formula measured comes after the one declared.
    let cost = text
        .lines()
        .rfind(|line| line.contains(r#""cost""#))
        .unwrap();
    std::fs::write(&record, text.replace(cost, r#""cost": "n""#)).unwrap();
    let output = landaulet(&["--only", "sum", "--against", path]);
    assert_eq!(output.status.code(), Some(1), "{}", said(&output));
    assert!(
        said(&output).contains("DEARER than recorded at n = 256"),
        "{}",
        said(&output)
    );
}

#[test]
fn a_cost_is_checked_on_each_side_of_where_it_changes() {
    let output = landaulet(&["--only", "capped"]);
    let said = said(&output);
    assert!(said.contains("for 4 ≤ n ≤ 24"), "{said}");
    assert!(said.contains("for 25 ≤ n ≤ 256"), "{said}");
    assert!(said.contains("T(n) ∈ O(n), as declared"), "{said}");
    assert!(said.contains("T(n) ∈ O(1), as declared"), "{said}");
    assert!(said.contains("T(n) ≤ 100000, as declared"), "{said}");
    assert!(
        said.contains("MORE than the fixed part ≤ 1, as declared"),
        "{said}"
    );
    assert_eq!(output.status.code(), Some(1), "{said}");
}

#[test]
fn the_dearest_of_many_calls_in_a_row_is_found() {
    let output = landaulet(&["--only", "Pile::add"]);
    let said = said(&output);
    // The 65th call moves the 64 before it, the 33rd only 32.
    assert!(
        said.contains("the dearest single call is number 65:"),
        "{said}"
    );
    assert!(said.contains("T(n) ∈ O(1), as declared"), "{said}");
    assert_eq!(output.status.code(), Some(0), "{said}");
}

#[test]
fn a_wrong_command_is_no_failed_check() {
    let output = landaulet(&["--only", "nothing"]);
    assert_eq!(output.status.code(), Some(2));
    assert!(said(&output).contains("no such function"));
    let output = Command::new(env!("CARGO_BIN_EXE_landaulet"))
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(2));
    assert!(said(&output).contains("usage:"));
}

#[test]
fn fits_a_table_counted_elsewhere() {
    let table = file("table.tsv");
    let mut text = "operation\tdegree\tfuel\n".to_owned();
    for degree in [1, 2, 4, 8, 16, 32] {
        _ = write!(
            text,
            "read\t{degree}\t{}\nadd\t{degree}\t700\n",
            12 * degree + 90
        );
    }
    std::fs::write(&table, text).unwrap();
    let mut command = Command::new(env!("CARGO_BIN_EXE_landaulet"));
    let output = command.arg("fit").arg(&table).output().unwrap();
    assert_eq!(
        said(&output),
        "read\n  T(degree) = 12(degree + 7.5)  (±0.0%, n½ = 7.5)\nadd\n  T(degree) = 700  (±0.0%)\n"
    );
}
