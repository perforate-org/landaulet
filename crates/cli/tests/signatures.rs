//! How often the signatures are right, next to a threshold on the share of one input that could be
//! saved, as `LDoctor` has it for redundant work (Song and Lu, ICSE 2017): over the programs in
//! `examples/subproblems.rs` and `examples/searches.rs`. What comes out is in `signatures.md`.

#![expect(clippy::unwrap_used, reason = "a test stops at the first surprise")]

use std::path::Path;
use std::process::Command;

use serde_json::Value;

/// The share from which on the threshold says that there is something to save.
const THRESHOLD: f64 = 0.5;

/// Searches of which a tighter bound or an earlier check lowers the order, by their code.
const PRUNABLE: [&str; 4] = ["everything", "not_too_much", "too_much", "stray"];

/// One of the two comparisons.
struct Comparison {
    driver: &'static str,
    signature: &'static str,
    /// What counts all, in each way that the threshold is tried on, and what those needed.
    all: &'static [&'static str],
    needed: &'static str,
    /// Whether there is something to save, known without either of the two that are judged.
    truth: fn(&Value) -> ToSave,
}

const OVERLAP: Comparison = Comparison {
    driver: "subproblems",
    signature: "overlap",
    all: &["calls", "solved"],
    needed: "states",
    truth: |function| ToSave::if_over(times(function, "worked", "states"), 1.0),
};

const HEADROOM: Comparison = Comparison {
    driver: "searches",
    signature: "headroom",
    all: &["nodes"],
    needed: "live",
    truth: |function| match field(function, "name").as_str() {
        Some(name) if PRUNABLE.contains(&name) => ToSave::Yes,
        _ => ToSave::No,
    },
};

/// Whether there is something to save.
#[derive(Clone, Copy, PartialEq, Eq)]
enum ToSave {
    Yes,
    No,
}

impl ToSave {
    /// Where a value is over a limit.
    fn if_over(value: f64, limit: f64) -> Self {
        if value > limit { Self::Yes } else { Self::No }
    }

    const fn as_str(self) -> &'static str {
        match self {
            Self::Yes => "yes",
            Self::No => "no",
        }
    }
}

fn field<'a>(value: &'a Value, name: &str) -> &'a Value {
    value.get(name).unwrap()
}

/// How many of the one metric there are for each of the other, at the largest input where both are
/// told: a point off the formula is not among those of its part.
fn times(function: &Value, metric: &str, other: &str) -> f64 {
    let [metric, other] = [metric, other].map(|name| {
        let mut metrics = field(function, "metrics").as_array().unwrap().iter();
        let found = metrics.find(|it| field(it, "metric") == name).unwrap();
        let points = found.pointer("/parts/0/points").unwrap();
        points.as_array().unwrap()
    });
    let both = metric.iter().rev().find_map(|point| {
        let sizes = field(point, "sizes");
        let same = other.iter().find(|it| field(it, "sizes") == sizes)?;
        Some([point, same].map(|it| field(it, "cost").as_f64().unwrap()))
    });
    let [metric, other] = both.unwrap();
    metric / other
}

/// Whether what is `said` is the truth. None if nothing was settled.
fn judged(said: Option<ToSave>, truth: ToSave) -> &'static str {
    match said {
        None => "unsettled",
        Some(said) if said == truth => "right",
        Some(ToSave::Yes) => "WRONG: false alarm",
        Some(ToSave::No) => "WRONG: missed",
    }
}

impl Comparison {
    fn functions(&self) -> Vec<Value> {
        let tool = Path::new(env!("CARGO_BIN_EXE_landaulet"));
        let driver = tool.parent().unwrap().join("examples").join(self.driver);
        let mut command = Command::new(tool);
        command.args(["measure", "--anew", "--backend", "driver"]);
        command.args(["--metric", "worked", "--format", "json", "--"]);
        let cache = Path::new(env!("CARGO_TARGET_TMPDIR")).join("signatures-cache");
        let output = command.arg(driver).env("XDG_CACHE_HOME", cache);
        let told: Value = serde_json::from_slice(&output.output().unwrap().stdout).unwrap();
        serde_json::from_value(field(&told, "functions").clone()).unwrap()
    }

    /// The share of the largest input that could be saved, and whether it tells the truth.
    fn share(&self, function: &Value, all: &str, truth: ToSave) -> String {
        let share = 1.0 - times(function, self.needed, all);
        let judged = judged(Some(ToSave::if_over(share, THRESHOLD)), truth);
        format!(" {:.1}% | {judged} |", share * 100.0)
    }

    fn row(&self, function: &Value) -> String {
        let truth = (self.truth)(function);
        let shares = self.all.iter().map(|all| self.share(function, all, truth));
        let verdict = field(field(function, self.signature), "verdict");
        let verdict = verdict.as_str().unwrap();
        let said = match verdict {
            "overlapping" | "in_vain" => Some(ToSave::Yes),
            "bounded" => Some(ToSave::No),
            _ => None,
        };
        format!(
            "| `{}` | {} |{} {verdict} | {} |\n",
            field(function, "name").as_str().unwrap(),
            truth.as_str(),
            shares.collect::<String>(),
            judged(said, truth),
        )
    }

    fn table(&self) -> String {
        let shares = self.all.iter();
        let shares = shares.map(|all| format!(" Share by `{all}` | Threshold |"));
        let shares: String = shares.collect();
        let rule = " --- |".repeat(4 + 2 * self.all.len());
        let rows = self.functions();
        let rows: String = rows.iter().map(|function| self.row(function)).collect();
        format!("| Program | To save |{shares} Verdict | Signature |\n|{rule}\n{rows}")
    }
}

/// Checks a table against the one written down.
fn check(comparison: &Comparison) {
    let table = comparison.table();
    let written = include_str!("signatures.md");
    assert!(
        written.contains(&table),
        "write into tests/signatures.md:\n{table}"
    );
}

#[test]
fn overlap_next_to_a_threshold() {
    check(&OVERLAP);
}

#[test]
fn headroom_next_to_a_threshold() {
    check(&HEADROOM);
}
