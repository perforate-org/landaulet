//! The whole tool on a driver, which needs Valgrind.

#![expect(clippy::unwrap_used, reason = "a test stops at the first surprise")]

use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::LazyLock;

fn landaulet(args: &[&str]) -> Output {
    landaulet_on("driver", args)
}

fn landaulet_on(example: &str, args: &[&str]) -> Output {
    let tool = Path::new(env!("CARGO_BIN_EXE_landaulet"));
    let driver = tool.parent().unwrap().join("examples").join(example);
    measure(args, &[driver.as_path()])
}

fn measure(args: &[&str], driver: &[&Path]) -> Output {
    let mut command = Command::new(env!("CARGO_BIN_EXE_landaulet"));
    command.args(["measure", "--anew"]).args(args);
    command.arg("--").args(driver);
    command.env(
        "PYTHONPATH",
        concat!(env!("CARGO_MANIFEST_DIR"), "/../../python"),
    );
    // Not where the counts are that whoever runs the tests keeps.
    command.env("XDG_CACHE_HOME", file("cache"));
    command.output().unwrap()
}

fn said(output: &Output) -> String {
    String::from_utf8(output.stdout.clone()).unwrap() + &String::from_utf8_lossy(&output.stderr)
}

/// What is said of the whole driver, which takes a while to measure.
static OF_ALL: LazyLock<String> = LazyLock::new(|| said(&landaulet(&[])));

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
fn a_cost_that_depends_on_random_values_exceeds_only_what_it_outgrows() {
    let output = landaulet_on("fluctuating", &["--batch"]);
    let said = said(&output);
    let faster = said.split("GROWS FASTER");
    let names = |part: &str| {
        let mut lines = part.lines().filter(|line| !line.starts_with(' '));
        lines.next_back().unwrap_or_default().to_owned()
    };
    let broken: Vec<_> = faster.map(names).collect();
    assert_eq!(broken.len(), 2, "{said}");
    assert_eq!(broken[0], "liar_insertion", "{said}");
    assert_eq!(output.status.code(), Some(1), "{said}");
}

#[test]
fn a_caller_is_set_against_what_it_calls() {
    let said = &*OF_ALL;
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
    let mut costs: serde_json::Value = serde_json::from_str(&text).unwrap();
    costs["functions"]["sum"]["average"]["measured"]["n = 256"] = 100.into();
    std::fs::write(&record, costs.to_string()).unwrap();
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
fn what_one_in_many_calls_costs_more_is_found() {
    let output = landaulet(&["--only", "Ledger::add"]);
    let kept = said(&output);
    assert!(kept.contains("once in 16 calls"), "{kept}");
    assert!(
        kept.contains("at most once in 16 calls, as declared"),
        "{kept}"
    );
    assert!(kept.contains("ΔT(n) ∈ O(1), as declared"), "{kept}");
    assert_eq!(output.status.code(), Some(0), "{kept}");

    let output = landaulet(&["--only", "Ledger::add_liar"]);
    let broken = said(&output);
    assert!(
        broken.contains("MORE OFTEN than once in 32 calls, as declared"),
        "{broken}"
    );
    assert_eq!(output.status.code(), Some(1), "{broken}");
}

/// What is said of one function of the driver, when all of them are measured.
fn said_of(function: &str, said: &str) -> String {
    let rest = said.lines().skip_while(|line| *line != function).skip(1);
    let lines: Vec<_> = rest.take_while(|line| line.starts_with(' ')).collect();
    lines.join("\n")
}

#[test]
fn a_way_to_do_it_for_less_is_named_unless_it_is_kept_on_purpose() {
    let said = &*OF_ALL;
    let count = said_of("count", said);
    let place = |what: &str| count.find(what);
    let hashed = place("O(n) expected in place of O(n²) for n · T_slice::contains(n)");
    assert!(hashed.is_some(), "{said}");
    assert!(
        place("put the elements in a hash set once").is_some(),
        "{said}"
    );
    assert!(place("use binary search").is_some(), "{said}");
    assert!(place("less at n = 257").is_some(), "{said}");
    assert!(place("so keep(slice::sort) can go").is_some(), "{said}");

    let few = said_of("count_few", said);
    assert!(!few.contains("in place of"), "{said}");
    assert!(
        few.contains("slice::contains on purpose: never more than 16, \"really\""),
        "{said}"
    );
    assert!(few.contains("intersection on purpose: the same"), "{said}");
    assert!(!said_of("among", said).contains("in place of"), "{said}");

    let best = said_of("most_of", said);
    assert!(
        best.contains("majority(n), for which landaulet knows nothing faster"),
        "{said}"
    );
    assert!(
        best.contains("no way grows more slowly than O(n), as on some"),
        "{said}"
    );

    let named = said_of("longest_increasing_subsequence", said);
    assert!(
        named.contains("O(n log n) in place of O(n²) to solve longest_increasing_subsequence(n)")
            && named.contains("if it finds the longest rising subsequence"),
        "{said}"
    );

    for (function, even, odd) in [("pairs", "O(n)", "O(1)"), ("pairs_unsaid", "O(n)", "O(n)")] {
        let lines = said_of(function, said);
        let (first, second) = lines.split_once("n ≡ 0 (mod 2)").unwrap_or_default();
        assert!(first.contains("T(n) = "), "{said}");
        let (of_even, of_odd) = second
            .split_once("n ≡ 1 (mod 2)  (±0.0%)")
            .unwrap_or_default();
        for (half, order) in [(of_even, even), (of_odd, odd)] {
            let holds = format!("T(n) ∈ {order}, as declared");
            assert!(half.contains(&holds), "{said}");
        }
    }
}

#[test]
fn a_guess_is_told_as_one() {
    let guesser = file("guesser.sh");
    let answer = |probability: &str| {
        let guess = format!(r#"{{"problem": "mode", "probability": {probability}}}"#);
        // It is given the code of the function and the problems to choose from.
        let script = format!(
            "asked=$(cat)\n\
             case $asked in *'\"mode\":\"finds the most frequent element\"'*'fn count'*)\n\
             echo '{{\"count\": {guess}}}';; esac\n"
        );
        std::fs::write(&guesser, script).unwrap();
        let command = format!("sh {}", guesser.display());
        said(&landaulet(&["--only", "count", "--guess", &command]))
    };
    let sure = answer("0.93");
    assert!(
        sure.contains("O(n) expected in place of O(n²) to solve mode(n)")
            && sure.contains("if it finds the most frequent element")
            && sure.contains("93% sure: say `solves: mode(n)` if so, else `keep(mode): \"...\"`"),
        "{sure}"
    );
    let unsure = answer("0.6");
    assert!(!unsure.contains("to solve"), "{unsure}");
    assert!(unsure.contains("as declared"), "{unsure}");
}

#[test]
fn what_did_not_change_is_not_counted_again() {
    let tool = Path::new(env!("CARGO_BIN_EXE_landaulet"));
    let original = tool.parent().unwrap().join("examples/driver");
    let driver = file("driver");
    std::fs::copy(original, &driver).unwrap();
    let cache = file("cache-of-one");
    _ = std::fs::remove_dir_all(&cache);
    let measure = |more: &[&str]| {
        let mut command = Command::new(tool);
        command.args(["measure", "--only", "sum"]).args(more);
        command.arg("--").arg(&driver).env("XDG_CACHE_HOME", &cache);
        said(&command.output().unwrap())
    };
    let unchanged = "unchanged and not counted again (--anew counts them): sum\n";

    let first = measure(&[]);
    assert!(!first.contains("unchanged"), "{first}");
    assert_eq!(measure(&[]), first.clone() + unchanged);
    assert_eq!(measure(&["--anew"]), first);

    // Another program with the same code.
    let mut bytes = std::fs::read(&driver).unwrap();
    bytes.push(0);
    std::fs::write(&driver, bytes).unwrap();
    assert_eq!(measure(&[]), first + unchanged);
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

    let json_output = Command::new(env!("CARGO_BIN_EXE_landaulet"))
        .args(["fit", "--format", "json"])
        .arg(&table)
        .output()
        .unwrap();
    assert_eq!(json_output.status.code(), Some(0), "{}", said(&json_output));
    let parsed: serde_json::Value = serde_json::from_slice(&json_output.stdout).unwrap();
    assert_eq!(parsed["version"], 1);
    assert_eq!(parsed["functions"][0]["name"], "read");
    assert_eq!(
        parsed["functions"][0]["parts"][0]["pieces"][0]["order"],
        "O(degree)"
    );
    assert_eq!(parsed["functions"][1]["name"], "add");
    assert_eq!(
        parsed["functions"][1]["parts"][0]["pieces"][0]["order"],
        "O(1)"
    );

    let bad_format = Command::new(env!("CARGO_BIN_EXE_landaulet"))
        .args(["fit", "--format", "sarif"])
        .arg(&table)
        .output()
        .unwrap();
    assert_eq!(bad_format.status.code(), Some(2));
}

#[test]
fn measure_outputs_json_and_sarif() {
    let ok_json = landaulet(&["--only", "sum", "--format", "json"]);
    assert_eq!(ok_json.status.code(), Some(0), "{}", said(&ok_json));
    let parsed: serde_json::Value = serde_json::from_slice(&ok_json.stdout).unwrap();
    assert_eq!(parsed["version"], 1);
    assert_eq!(parsed["outcome"], "holds");
    assert_eq!(parsed["functions"][0]["name"], "sum");
    assert_eq!(parsed["functions"][0]["outcome"], "holds");
    assert_eq!(
        parsed["functions"][0]["cases"][0]["parts"][0]["verdict"],
        "holds"
    );

    let fail_json = landaulet(&["--only", "liar", "--format", "json"]);
    assert_eq!(fail_json.status.code(), Some(1), "{}", said(&fail_json));
    let parsed: serde_json::Value = serde_json::from_slice(&fail_json.stdout).unwrap();
    assert_eq!(parsed["outcome"], "broken");
    assert_eq!(parsed["functions"][0]["name"], "liar");
    assert_eq!(
        parsed["functions"][0]["cases"][0]["parts"][0]["verdict"],
        "exceeds"
    );

    let fail_sarif = landaulet(&["--only", "liar", "--format", "sarif"]);
    assert_eq!(fail_sarif.status.code(), Some(1), "{}", said(&fail_sarif));
    let sarif: serde_json::Value = serde_json::from_slice(&fail_sarif.stdout).unwrap();
    assert_eq!(sarif["version"], "2.1.0");
    assert_eq!(sarif["runs"][0]["tool"]["driver"]["name"], "landaulet");
    assert_eq!(
        sarif["runs"][0]["results"][0]["ruleId"],
        "landaulet/exceeds-order"
    );
    assert_eq!(sarif["runs"][0]["results"][0]["level"], "error");
    assert_eq!(
        sarif["runs"][0]["results"][0]["locations"][0]["logicalLocations"][0]["name"],
        "liar"
    );
}

#[test]
fn renders_html_svg_report() {
    let report_json = file("report.json");
    let base_json = file("base.json");
    let out_html = file("report.html");
    let sample = serde_json::json!({
        "version": 1,
        "outcome": "holds",
        "unchanged": ["cached_fn"],
        "functions": [{
            "name": "look<T>",
            "outcome": "holds",
            "cases": [{
                "case": "average",
                "outcome": "holds",
                "parts": [{
                    "verdict": "holds",
                    "declared_order": "O(log n)",
                    "measured_orders": ["O(log n)"],
                    "pieces": [{
                        "from": { "n": 16.0 },
                        "to": { "n": 256.0 },
                        "shape": "known",
                        "formula": "9 log2 n + 16",
                        "order": "O(log n)",
                        "error": 0.001,
                        "half": 3.5
                    }],
                    "points": [
                        { "sizes": { "n": 16.0 }, "cost": 52.0 },
                        { "sizes": { "n": 64.0 }, "cost": 70.0 },
                        { "sizes": { "n": 256.0 }, "cost": 88.0 }
                    ]
                }]
            }],
            "limits": [{ "kind": "max", "allowed": 200.0, "outcome": "holds" }],
            "advice": [],
            "kept": []
        }]
    });
    let mut base = sample.clone();
    base["functions"][0]["cases"][0]["parts"][0]["points"][2]["cost"] = 80.0.into();
    std::fs::write(&report_json, sample.to_string()).unwrap();
    std::fs::write(&base_json, base.to_string()).unwrap();

    let output = Command::new(env!("CARGO_BIN_EXE_landaulet"))
        .args(["report", "--against"])
        .arg(&base_json)
        .arg("--output")
        .arg(&out_html)
        .arg(&report_json)
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(0), "{}", said(&output));
    let html = std::fs::read_to_string(&out_html).unwrap();
    assert!(html.contains("<!doctype html>"));
    assert!(
        html.contains("look&lt;T&gt;"),
        "HTML must escape function name"
    );
    assert!(
        html.contains("<svg class=\"chart\""),
        "expected inline SVG chart"
    );
    assert!(html.contains("line-baseline"), "expected baseline overlay");
    assert!(html.contains("+10.0%"), "expected delta table row");
    assert!(html.contains("cached_fn"), "expected unchanged summary");
}

#[test]
fn cargo_subcommand_builds_and_measures_example() {
    let tool = Path::new(env!("CARGO_BIN_EXE_cargo-landaulet"));
    let output = Command::new(tool)
        .args([
            "landaulet",
            "measure",
            "--anew",
            "--only",
            "first",
            "--format",
            "json",
            "--example",
            // Not one that other tests measure meanwhile: Cargo puts another program in its place.
            "leaning",
            "--package",
            "landaulet-cli",
            "--profile",
            "dev",
        ])
        .env("XDG_CACHE_HOME", file("cache-cargo"))
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(0), "{}", said(&output));
    let parsed: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(parsed["outcome"], "holds");
    assert_eq!(parsed["functions"][0]["name"], "first");
}

#[test]
fn measure_with_batch_runs_in_single_process() {
    let output = landaulet(&["--batch", "--only", "sum", "--format", "json"]);
    assert_eq!(output.status.code(), Some(0), "{}", said(&output));
    let parsed: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(parsed["outcome"], "holds");
    assert_eq!(parsed["functions"][0]["name"], "sum");
}

#[test]
fn measure_with_cache_and_branch_metrics() {
    let output = landaulet(&[
        "--batch",
        "--only",
        "sum",
        "--metric",
        "branches",
        "--metric",
        "l1_misses",
        "--format",
        "json",
    ]);
    assert_eq!(output.status.code(), Some(0), "{}", said(&output));
    let parsed: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(parsed["outcome"], "holds");
    let metrics = parsed["functions"][0]["metrics"].as_array().unwrap();
    let names: Vec<&str> = metrics
        .iter()
        .filter_map(|item| item["metric"].as_str())
        .collect();
    assert_eq!(names, vec!["l1_misses", "branches"]);
    assert!(
        metrics
            .iter()
            .all(|item| !item["parts"][0]["points"].as_array().unwrap().is_empty())
    );
}

#[test]
fn measure_with_dhat_space_and_allocs_metrics() {
    let output = landaulet(&[
        "--batch",
        "--only",
        "longest_increasing_subsequence",
        "--metric",
        "space",
        "--metric",
        "allocs",
        "--format",
        "json",
    ]);
    assert_eq!(output.status.code(), Some(0), "{}", said(&output));
    let parsed: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(parsed["outcome"], "holds");
    let metrics = parsed["functions"][0]["metrics"].as_array().unwrap();
    let names: Vec<&str> = metrics
        .iter()
        .filter_map(|item| item["metric"].as_str())
        .collect();
    assert_eq!(names, vec!["space", "allocs"]);
    // `longest_increasing_subsequence` allocates one `Vec<usize>` of length `n` per call.
    let space_points = metrics[0]["parts"][0]["points"].as_array().unwrap();
    let alloc_points = metrics[1]["parts"][0]["points"].as_array().unwrap();
    assert!(!space_points.is_empty());
    assert!(
        alloc_points
            .iter()
            .all(|p| (p["cost"].as_f64().unwrap() - 1.0).abs() < 1e-6)
    );
}

fn subproblems(args: &[&str]) -> Output {
    landaulet_on("subproblems", &[&["--backend", "driver"], args].concat())
}

#[test]
fn solving_the_same_again_is_told_and_fails_nothing() {
    let output = subproblems(&["--only", "fibonacci"]);
    let said = said(&output);
    assert_eq!(output.status.code(), Some(0), "{said}");
    let told = "SOLVES THE SAME AGAIN: O(1.618^n) solutions for O(n) states";
    assert!(said.contains(told), "{said}");
}

#[test]
fn a_result_kept_under_a_wrong_key_is_solved_again() {
    let read = |name| -> serde_json::Value {
        let output = subproblems(&["--only", name, "--format", "json"]);
        serde_json::from_slice(&output.stdout).unwrap()
    };
    let (kept, wrong) = (read("kept"), read("wrong_key"));
    assert_eq!(kept["outcome"], "holds");
    assert_eq!(kept["functions"][0]["overlap"]["verdict"], "bounded");
    // Its calls were declared.
    assert_eq!(wrong["outcome"], "broken");
    let overlap = &wrong["functions"][0]["overlap"];
    assert_eq!(overlap["verdict"], "overlapping");
    assert_eq!(overlap["states"], "O(n²)");

    let report = file("overlap.json");
    std::fs::write(&report, wrong.to_string()).unwrap();
    let tool = Command::new(env!("CARGO_BIN_EXE_landaulet"))
        .arg("report")
        .arg(&report)
        .output()
        .unwrap();
    assert!(said(&tool).contains("Overlapping subproblems"));

    let sarif = said(&subproblems(&["--only", "wrong_key", "--format", "sarif"]));
    assert!(
        sarif.contains("landaulet/overlapping-subproblems"),
        "{sarif}"
    );
}

fn searches(args: &[&str]) -> String {
    let output = landaulet_on("searches", &[&["--backend", "driver"], args].concat());
    let said = said(&output);
    assert_eq!(output.status.code(), Some(0), "{said}");
    said
}

#[test]
fn how_much_of_a_search_is_in_vain_is_told() {
    let everything = searches(&["--only", "everything"]);
    let told = "SEARCHES MOSTLY IN VAIN: O(2^n) nodes for O(n) nodes that led to a result";
    assert!(everything.contains(told), "{everything}");
    let sarif = searches(&["--only", "everything", "--format", "sarif"]);
    assert!(sarif.contains("landaulet/pruning-headroom\""), "{sarif}");

    let could_fit = searches(&["--only", "could_fit"]);
    let told = "the nodes grow no faster than the nodes that led to a result";
    assert!(could_fit.contains(told), "{could_fit}");

    let too_much = searches(&["--only", "too_much"]);
    let told = "there are no nodes that led to a result, on any input";
    assert!(too_much.contains(told), "{too_much}");
}

#[test]
fn the_headroom_is_in_json_and_html() {
    let read = |name| -> serde_json::Value {
        serde_json::from_str(&searches(&["--only", name, "--format", "json"])).unwrap()
    };
    let everything = read("everything");
    let headroom = &everything["functions"][0]["headroom"];
    assert_eq!(headroom["verdict"], "in_vain");
    assert_eq!(headroom["nodes"], "O(2^n)");
    assert_eq!(headroom["live"], "O(n)");
    let too_much = read("too_much");
    assert_eq!(
        too_much["functions"][0]["headroom"]["verdict"],
        "none_needed"
    );

    let report = file("headroom.json");
    std::fs::write(&report, everything.to_string()).unwrap();
    let tool = Command::new(env!("CARGO_BIN_EXE_landaulet"))
        .arg("report")
        .arg(&report)
        .output()
        .unwrap();
    assert!(said(&tool).contains("Pruning headroom"));
}

#[test]
fn valgrind_cannot_count_states() {
    let output = landaulet_on("subproblems", &[]);
    assert!(
        said(&output).contains("`calls` requires `--backend driver`"),
        "{}",
        said(&output)
    );
}

/// The recursions of `python/examples/unsaid.py`, which say nothing of what they do. Needs Python
/// 3.12.
fn unsaid(name: &str, args: &[&str]) -> String {
    let driver = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../python/examples/unsaid.py");
    let args = [&["--backend", "driver", "--only", name], args].concat();
    let output = measure(&args, &[Path::new("python3"), &driver]);
    let said = said(&output);
    assert_eq!(output.status.code(), Some(0), "{said}");
    said
}

#[test]
fn what_a_function_solves_again_is_seen_though_it_does_not_say() {
    let fibonacci = unsaid("fibonacci", &[]);
    let told = "fibonacci: SOLVES THE SAME AGAIN: O(1.618^n) solutions for O(n) states";
    assert!(fibonacci.contains(told), "{fibonacci}");

    let wrong = unsaid("cut_with_a_wrong_key", &[]);
    let told = "_best: SOLVES THE SAME AGAIN: O(2^n) solutions for O(n) states";
    assert!(wrong.contains(told), "{wrong}");
    assert!(wrong.contains("did not change the result: path"), "{wrong}");

    let right = unsaid("cut", &[]);
    assert!(!right.contains("overlap"), "{right}");
}

/// The functions of `python/examples/scans.py`, all at once.
#[test]
fn what_python_goes_through_again_is_seen() {
    let driver = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../python/examples/scans.py");
    let args = ["--backend", "driver", "--format", "json"];
    let output = measure(&args, &[Path::new("python3"), &driver]);
    let told: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(
        rescans(&told),
        [
            ("common", "common.<genexpr>, in theirs", "theirs"),
            ("pairs", "pairs, in numbers", "numbers"),
            ("range_sums", "_between", "numbers"),
            ("shares", "shares, max numbers", "numbers"),
            ("without_doubles", "without_doubles, in kept", "kept"),
        ]
    );
    let report = file("scans.json");
    std::fs::write(&report, &output.stdout).unwrap();
    let tool = Command::new(env!("CARGO_BIN_EXE_landaulet"))
        .arg("report")
        .arg(&report)
        .output()
        .unwrap();
    assert!(said(&tool).contains("The same data gone through again"));
}

/// Which functions are said to go through the same again: the one measured, the one within it, and
/// the data.
fn rescans(told: &serde_json::Value) -> Vec<(&str, &str, &str)> {
    let mut found = Vec::new();
    for function in told["functions"].as_array().unwrap() {
        for within in function["within"].as_array().into_iter().flatten() {
            let rescan = &within["rescan"];
            if rescan["verdict"] == "rescanned" {
                assert_eq!(rescan["scanned"], "O(n²)");
                assert_eq!(rescan["elements"], "O(n)");
                let names = [&function["name"], &within["function"], &within["scanned"]];
                let [name, of, data] = names.map(|it| it.as_str().unwrap());
                found.push((name, of, data));
            }
        }
    }
    found
}

#[test]
fn what_is_searched_in_vain_is_seen_though_it_does_not_say() {
    let reach = unsaid("reach", &[]);
    let told = "reach: SEARCHES MOSTLY IN VAIN: O(2^n) nodes for O(n) nodes that led to a result";
    assert!(reach.contains(told), "{reach}");

    let sarif = unsaid("reach", &["--format", "sarif"]);
    assert!(sarif.contains("landaulet/pruning-headroom\""), "{sarif}");

    let json = unsaid("reach", &["--format", "json"]);
    let read: serde_json::Value = serde_json::from_str(&json).unwrap();
    let within = &read["functions"][0]["within"][0];
    assert_eq!(within["function"], "reach");
    assert_eq!(within["headroom"]["live"], "O(n)");
    let report = file("unsaid.json");
    std::fs::write(&report, json).unwrap();
    let tool = Command::new(env!("CARGO_BIN_EXE_landaulet"))
        .arg("report")
        .arg(&report)
        .output()
        .unwrap();
    assert!(said(&tool).contains("Pruning headroom"));
}

/// Compiled programs that say nothing of what they do, looked at from outside.
#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
mod compiled {
    use std::path::Path;
    use std::process::Command;

    use super::{file, measure, rescans, said};

    /// `crates/cli/examples/unsaid.rs`, built by the tool itself, which asks for debug information.
    fn of_rust(name: &str) -> String {
        let output = Command::new(env!("CARGO_BIN_EXE_landaulet"))
            .args(["measure", "--anew", "--only", name])
            .args(["--example", "unsaid", "--package", "landaulet-cli"])
            .env("XDG_CACHE_HOME", file("cache-unsaid"))
            .output()
            .unwrap();
        let said = said(&output);
        assert_eq!(output.status.code(), Some(0), "{said}");
        said
    }

    /// Those of another language, built with its usual compiler.
    fn built(compiler: &str, language: &str, standard: &str) -> std::path::PathBuf {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let source = format!("{language}/examples/unsaid.{language}");
        let program = file(&format!("unsaid-{language}"));
        let built = Command::new(compiler)
            .current_dir(root)
            .args([standard, "-O2", "-g", "-I", language, &source, "-o"])
            .arg(&program)
            .arg("-lm")
            .status();
        assert!(built.unwrap().success());
        program
    }

    #[test]
    fn what_rust_solves_again_is_seen() {
        let fibonacci = of_rust("fibonacci");
        let told = "fibonacci: SOLVES THE SAME AGAIN: O(1.618^n) solutions for O(n) states";
        assert!(fibonacci.contains(told), "{fibonacci}");

        let wrong = of_rust("cut_with_a_wrong_key");
        let told = "wrong_key: SOLVES THE SAME AGAIN: O(2^n) solutions for O(n) states";
        assert!(wrong.contains(told), "{wrong}");
        assert!(wrong.contains("did not change the result: cuts"), "{wrong}");

        let right = of_rust("cut");
        assert!(!right.contains("overlap"), "{right}");
    }

    #[test]
    fn what_rust_searches_in_vain_is_seen() {
        let reach = of_rust("reach");
        let told = "reach: SEARCHES MOSTLY IN VAIN: O(2^n) nodes for O(1) nodes";
        assert!(reach.contains(told), "{reach}");
    }

    #[test]
    fn what_rust_goes_through_again_is_seen() {
        let output = Command::new(env!("CARGO_BIN_EXE_landaulet"))
            .args(["measure", "--anew", "--format", "json"])
            .args(["--example", "scans", "--package", "landaulet-cli"])
            .env("XDG_CACHE_HOME", file("cache-scans"))
            .output()
            .unwrap();
        let told = serde_json::from_slice(&output.stdout).unwrap();
        assert_eq!(
            rescans(&told),
            [
                ("search_each", "scans::among", "all"),
                ("sum_ranges", "scans::sum_of", "all"),
                ("rank_each", "scans::rank", "all"),
                ("without_doubles", "scans::add_new", "kept"),
            ]
        );
    }

    #[test]
    fn what_c_searches_in_vain_is_seen() {
        let program = built("cc", "c", "-std=c11");
        let reach = said(&measure(&["--only", "reach"], &[&program]));
        assert!(reach.contains("reach: SEARCHES MOSTLY IN VAIN"), "{reach}");
        let right = said(&measure(&["--only", "cut"], &[&program]));
        assert!(right.contains("as declared"), "{right}");
        assert!(!right.contains("overlap"), "{right}");
    }

    #[test]
    fn what_go_solves_again_is_seen() {
        let program = file("unsaid-go");
        let built = Command::new("go")
            .current_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/../../go"))
            .args(["build", "-o"])
            .arg(&program)
            .arg("./examples/unsaid")
            .status();
        assert!(built.unwrap().success());
        let wrong = said(&measure(&["--only", "cut_with_a_wrong_key"], &[&program]));
        let told = "WrongKey: SOLVES THE SAME AGAIN: O(2^n) solutions for O(n) states";
        assert!(wrong.contains(told), "{wrong}");
        assert!(wrong.contains("did not change the result: cuts"), "{wrong}");
        let right = said(&measure(&["--only", "cut"], &[&program]));
        assert!(right.contains("as declared"), "{right}");
        assert!(!right.contains("overlap"), "{right}");
        let search = said(&measure(&["--only", "search_each"], &[&program]));
        assert!(
            search.contains("among: GOES THROUGH THE SAME AGAIN"),
            "{search}"
        );
    }

    #[test]
    fn what_cpp_solves_again_is_seen() {
        let program = built("c++", "cpp", "-std=c++17");
        let wrong = said(&measure(&["--only", "cut_with_a_wrong_key"], &[&program]));
        let told = "wrong_key: SOLVES THE SAME AGAIN: O(2^n) solutions for O(n) states";
        assert!(wrong.contains(told), "{wrong}");
        assert!(wrong.contains("did not change the result: cuts"), "{wrong}");
        let search = said(&measure(&["--only", "search_each"], &[&program]));
        assert!(
            search.contains("among: GOES THROUGH THE SAME AGAIN"),
            "{search}"
        );
    }
}
