//! How often the signatures are right, next to a threshold on the share of one input that could be
//! saved, as `LDoctor` has it for redundant work (Song and Lu, ICSE 2017): over the programs in
//! `examples/subproblems.rs` and `examples/searches.rs`. What comes out is in `signatures.md`.

#![expect(clippy::unwrap_used, reason = "a test stops at the first surprise")]

use std::fmt::Write as _;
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
    /// What counts all, and what those needed.
    metrics: [&'static str; 2],
    /// Whether there is something to save, known without either of the two that are judged.
    truth: fn(&Value) -> ToSave,
}

const OVERLAP: Comparison = Comparison {
    driver: "subproblems",
    signature: "overlap",
    metrics: ["calls", "states"],
    truth: |function| ToSave::if_over(last(function, "solved"), last(function, "states")),
};

const HEADROOM: Comparison = Comparison {
    driver: "searches",
    signature: "headroom",
    metrics: ["nodes", "live"],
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

/// What a metric comes to at each input, from the smallest on.
fn costs(function: &Value, metric: &str) -> Vec<f64> {
    let metrics = field(function, "metrics").as_array().unwrap();
    let found = metrics
        .iter()
        .find(|it| field(it, "metric") == metric)
        .unwrap();
    let points = found
        .pointer("/parts/0/points")
        .unwrap()
        .as_array()
        .unwrap();
    let cost = |point: &Value| field(point, "cost").as_f64().unwrap();
    points.iter().map(cost).collect()
}

fn last(function: &Value, metric: &str) -> f64 {
    costs(function, metric).last().copied().unwrap()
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
        command.args(["--metric", "solved", "--format", "json", "--"]);
        let cache = Path::new(env!("CARGO_TARGET_TMPDIR")).join("signatures-cache");
        let output = command.arg(driver).env("XDG_CACHE_HOME", cache);
        let told: Value = serde_json::from_slice(&output.output().unwrap().stdout).unwrap();
        serde_json::from_value(field(&told, "functions").clone()).unwrap()
    }

    fn row(&self, function: &Value) -> String {
        let [all, needed] = self.metrics.map(|metric| costs(function, metric));
        let counts = all.iter().zip(&needed);
        let shares: Vec<_> = counts.map(|(all, needed)| 1.0 - needed / all).collect();
        let (first, last) = (shares.first().unwrap(), shares.last().unwrap());
        let truth = (self.truth)(function);
        let verdict = field(field(function, self.signature), "verdict")
            .as_str()
            .unwrap();
        let said = match verdict {
            "overlapping" | "in_vain" => Some(ToSave::Yes),
            "bounded" => Some(ToSave::No),
            _ => None,
        };
        format!(
            "| `{}` | {} | {:.1}% | {:.1}% | {} | {verdict} | {} |\n",
            field(function, "name").as_str().unwrap(),
            truth.as_str(),
            first * 100.0,
            last * 100.0,
            judged(Some(ToSave::if_over(*last, THRESHOLD)), truth),
            judged(said, truth),
        )
    }

    fn table(&self) -> String {
        let mut table = "| Program | To save | Share, smallest input | Share, largest input \
                         | Threshold | Verdict | Signature |\n\
                         | --- | --- | --- | --- | --- | --- | --- |\n"
            .to_owned();
        for function in self.functions() {
            write!(table, "{}", self.row(&function)).unwrap();
        }
        table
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
