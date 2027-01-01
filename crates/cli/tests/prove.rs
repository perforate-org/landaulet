//! `landaulet prove`, with a prover that always says the same. `prove/tests` has those of the real one.

#![cfg(unix)]
#![expect(clippy::unwrap_used, reason = "a test stops at the first surprise")]

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use serde_json::{Value, json};

fn answers() -> Value {
    json!({
        "halve": {"proved": {"bound": "log2(xs.len) + 3"}},
        "lists::sort": {"proved": {"bound": "xs.len^2 + 4 * xs.len + 1"}},
        "plain": {"proved": {"bound": "2"}},
        "stride": {"endless": {"input": "xs = [0], step = 0"}},
        "sieve": {"unproved": {"tried": {"n": "there is none"}}},
        "collatz": {"unproved": {"tried": {}}},
        "joined": {"unsupported": {"why": "a slice of strings"}},
    })
}

fn report() -> Value {
    let functions = [
        ("halve", "log2(xs.len)"),
        ("sort", "xs.len * log2(xs.len)"),
        ("stride", "xs.len"),
        ("sieve", "n * log2(n)"),
    ];
    let functions = functions.map(|(name, grows)| {
        let fact =
            json!({"of": "average", "measured": [{"grows": [grows]}], "stands": "unchecked"});
        json!({"name": name, "facts": {"sizes": [], "each": [fact]}})
    });
    json!({ "functions": functions })
}

/// Writes a file for the test of this name.
fn written(test: &str, name: &str, text: &str) -> PathBuf {
    let path = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("prove-{test}-{name}"));
    std::fs::write(&path, text).unwrap();
    path
}

/// Runs the command with a prover that notes what it is asked beside the test's other files, and
/// answers that.
fn prove(test: &str, answers: &str, args: &[&str]) -> (Output, String) {
    let answers = written(test, "answers.json", answers);
    let asked = written(test, "asked.json", "");
    let script = format!("cat > {}\ncat {}\n", asked.display(), answers.display());
    let prover = written(test, "prover.sh", &script);
    let output = Command::new(env!("CARGO_BIN_EXE_landaulet"))
        .args(["prove", "--with", &format!("sh {}", prover.display())])
        .args(args)
        .output()
        .unwrap();
    (output, std::fs::read_to_string(asked).unwrap())
}

#[test]
fn what_is_proved_is_told_apart_from_what_is_measured() {
    let report = written("text", "report.json", &report().to_string());
    let args = ["--report", report.to_str().unwrap(), "src/lib.rs"];
    let (output, asked) = prove("text", &answers().to_string(), &args);
    assert!(output.status.success());
    let expected = "\
collatz
  unproved  no bound was found for every input
halve
  proved    T(xs.len) ≤ log₂ xs.len + 3 steps for every input, which is O(log xs.len)
            measured as O(log xs.len) too
lists::sort
  proved    T(xs.len) ≤ xs.len² + 4 xs.len + 1 steps for every input, which is O(xs.len²)
            measured as O(xs.len log xs.len): some input may cost more than those measured, the \
compiler may do away with steps, or the bound is not the closest
plain
  proved    T() ≤ 2 steps for every input, which is O(1)
sieve
  measured  no bound was found for every input
            only measured, as O(n log n): other inputs may cost more
stride
  endless   NEVER ENDS for xs = [0], step = 0
            measured as O(xs.len), for inputs for which it ends
not understood, a slice of strings: joined
of the functions, 3 proved for every input; 1 NEVER END for some input; 1 only measured; \
1 without a proof; 1 not understood
";
    assert_eq!(String::from_utf8(output.stdout).unwrap(), expected);
    let asked: Value = serde_json::from_str(&asked).unwrap();
    assert_eq!(asked["source"], "src/lib.rs");
    assert_eq!(asked["only"], Value::Null);
    assert_eq!(asked["measured"]["sort"], json!(["xs.len * log2(xs.len)"]));
}

#[test]
fn json_has_the_bounds_as_formulas() {
    let args = ["--format", "json", "--only", "halve", "src/lib.rs"];
    let (output, asked) = prove("json", &answers().to_string(), &args);
    let told: Value = serde_json::from_slice(&output.stdout).unwrap();
    let of = |name: &str| {
        let mut functions = told["functions"].as_array().unwrap().iter();
        functions.find(|it| it["name"] == name).unwrap()
    };
    assert_eq!(of("halve")["verdict"], "proved");
    assert_eq!(of("halve")["bound"], "log2(xs.len) + 3");
    assert_eq!(of("stride")["input"], "xs = [0], step = 0");
    assert_eq!(of("sieve")["verdict"], "unproved");
    assert_eq!(of("sieve")["tried"]["n"], "there is none");
    let asked: Value = serde_json::from_str(&asked).unwrap();
    assert_eq!(asked["only"], "halve");
}

#[test]
fn an_answer_that_cannot_be_read_is_no_proof() {
    let cases = [
        (r#"{"f": {"proved": {"bound": "n +"}}}"#, "the bound of f: "),
        (r#"{"f": {"certain": {}}}"#, "`sh`: unknown variant"),
        ("{}", "src/lib.rs: does not have any function"),
    ];
    for (answers, error) in cases {
        let (output, _) = prove("errors", answers, &["src/lib.rs"]);
        let said = String::from_utf8(output.stderr).unwrap();
        assert_eq!(output.status.code(), Some(2), "{said}");
        assert!(said.contains(error), "{said}");
        assert!(output.stdout.is_empty());
    }
}
