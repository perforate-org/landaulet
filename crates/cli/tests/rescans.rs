//! How often it is right that data is gone through again though that could be saved: over the
//! programs in `python/examples/rescans.py` and `rescans_more.py`, which say what is known of each.
//! What comes out is in `rescans.md`.

#![expect(clippy::unwrap_used, reason = "a test stops at the first surprise")]

use std::path::Path;
use std::process::Command;

use serde_json::Value;

/// What is found of a function that goes through data again.
enum Found {
    /// In what way the data could be kept instead, or which problem is solved, and whether that is
    /// settled.
    Way(String),
    /// The problem, if no better way is known, and that none can be much better.
    Hard(String),
}

impl Found {
    /// None if nothing was found.
    fn of(within: &Value) -> Option<Self> {
        let way = match at(within, "/way") {
            "problem" => at(within, "/problem"),
            way => way,
        };
        let told = match at(within, "/rescan/verdict") {
            "rescanned" => way.to_owned(),
            "unclear" => format!("{way} (unsettled)"),
            _ => return None,
        };
        let has = |key| within.get(key).is_some();
        let is_hard = has("problem") && has("notes") && !has("better");
        Some(if is_hard {
            Self::Hard(told)
        } else {
            Self::Way(told)
        })
    }

    fn as_str(&self) -> &str {
        let (Self::Way(told) | Self::Hard(told)) = self;
        told
    }
}

/// What the example says of a function, in the line before the function.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Known {
    Savable,
    Needed,
}

impl Known {
    /// Of all the functions in the source of an example, by their names.
    fn all(source: &str) -> Vec<(Self, String)> {
        let pairs = source.lines().zip(source.lines().skip(1));
        let told = pairs.filter_map(|(first, second)| {
            let known = if first.starts_with("@savable(") {
                Self::Savable
            } else if first.starts_with("@needed(") {
                Self::Needed
            } else {
                return None;
            };
            let name = second.strip_prefix("def ")?.split('(').next()?;
            Some((known, name.to_owned()))
        });
        told.collect()
    }

    /// Whether what is found of a function is the truth.
    const fn judged(self, found: &[Found]) -> &'static str {
        match (self, found) {
            (Self::Savable, []) => "WRONG: missed",
            (Self::Savable, [Found::Hard(_)]) => "WRONG: said to need all",
            (Self::Needed, [Found::Hard(_)]) => "right: said to need all",
            (Self::Savable, _) | (Self::Needed, []) => "right",
            (Self::Needed, _) => "WRONG: false alarm",
        }
    }

    const fn as_str(self) -> &'static str {
        match self {
            Self::Savable => "yes",
            Self::Needed => "no",
        }
    }
}

fn at<'a>(value: &'a Value, pointer: &str) -> &'a str {
    let found = value.pointer(pointer).and_then(Value::as_str);
    found.unwrap_or_default()
}

/// One for each time that something was found.
fn found(function: &Value) -> Vec<Found> {
    let within = function.get("within").and_then(Value::as_array);
    within.into_iter().flatten().filter_map(Found::of).collect()
}

fn table(example: &str) -> String {
    let examples = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../python/examples");
    let path = examples.join(example);
    let output = Command::new(env!("CARGO_BIN_EXE_landaulet"))
        .args(["measure", "--anew", "--backend", "driver"])
        .args(["--format", "json", "--", "python3"])
        .arg(&path)
        .env("PYTHONPATH", examples.join(".."))
        .env(
            "XDG_CACHE_HOME",
            Path::new(env!("CARGO_TARGET_TMPDIR")).join(example),
        )
        .output()
        .unwrap();
    let told: Value = serde_json::from_slice(&output.stdout).unwrap();
    let functions = told.get("functions").and_then(Value::as_array).unwrap();
    let known = Known::all(&std::fs::read_to_string(path).unwrap());
    assert_eq!(known.len(), functions.len());
    let rows = known.iter().map(|(known, name)| {
        let is_it = |it: &&Value| at(it, "/name") == name;
        let all = found(functions.iter().find(is_it).unwrap());
        let found = if all.is_empty() {
            "nothing".to_owned()
        } else {
            let told = all.iter().map(Found::as_str);
            told.collect::<Vec<_>>().join(", ")
        };
        let judged = known.judged(&all);
        format!("| `{name}` | {} | {found} | {judged} |\n", known.as_str())
    });
    let rows: String = rows.collect();
    format!("| Program | To save | Found | |\n| --- | --- | --- | --- |\n{rows}")
}

/// Checks a table against the one written down.
fn check(example: &str) {
    let table = table(example);
    assert!(
        include_str!("rescans.md").contains(&table),
        "write into tests/rescans.md:\n{table}"
    );
}

#[test]
fn what_it_was_made_for() {
    check("rescans.py");
}

#[test]
fn what_it_was_not_made_for() {
    check("rescans_more.py");
}

#[test]
fn what_asks_for_known_problems() {
    check("rescans_asked.py");
}
