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
        said(&output).contains("GROWS FASTER than the O(1) declared"),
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
    let cost = text
        .lines()
        .find(|line| line.contains(r#""cost""#))
        .unwrap();
    std::fs::write(&record, text.replace(cost, r#""cost": "n""#)).unwrap();
    let output = landaulet(&["--only", "sum", "--against", path]);
    assert_eq!(output.status.code(), Some(1), "{}", said(&output));
    assert!(
        said(&output).contains("dearer than recorded at n=256"),
        "{}",
        said(&output)
    );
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
        "read\n  12 * degree + 90  (±0.0%)\nadd\n  700  (±0.0%)\n"
    );
}
