//! Machine-readable JSON output for `measure` and `fit`.

use std::collections::BTreeMap;

use landaulet_core::{Case, Mean, Piece, Point, Shape, Sizes};
use serde::Serialize;

use crate::advice::answer::Answered;
use crate::advice::way::{Advice, Bound};
use crate::finding::limits::{Limit, Stands, What};
use crate::finding::recurring::{Holds, Often, Recurring};
use crate::finding::signature::{Growth, Kind, Signature};
use crate::finding::versions::Facts;
use crate::finding::{Finding, MetricFinding, Part, Verdict};
use crate::outcome::Outcome;
use crate::report::signature::{how, notes, times, way_str, words};
use crate::report::switch::Told;
use crate::report::{Checked, adversary, leaning, secret};

const VERSION: u32 = 1;

/// Full JSON report for `landaulet measure --format json`.
#[derive(Serialize)]
struct MeasureReport<'a> {
    version: u32,
    outcome: &'static str,
    unchanged: &'a [&'a str],
    functions: Vec<FunctionJson>,
}

/// Full JSON report for `landaulet fit --format json`.
#[derive(Serialize)]
struct FitReport {
    version: u32,
    functions: Vec<FitFunction>,
}

#[derive(Serialize)]
struct FitFunction {
    name: String,
    parts: Vec<FitPart>,
}

#[derive(Serialize)]
struct FitPart {
    classes: Vec<String>,
    pieces: Vec<PieceJson>,
}

#[derive(Serialize)]
struct FunctionJson {
    name: String,
    outcome: &'static str,
    cases: Vec<CaseJson>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    metrics: Vec<MetricJson>,
    #[serde(skip_serializing_if = "Option::is_none")]
    overlap: Option<SignatureJson>,
    #[serde(skip_serializing_if = "Option::is_none")]
    headroom: Option<SignatureJson>,
    #[serde(skip_serializing_if = "Option::is_none")]
    rescan: Option<SignatureJson>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    within: Vec<WithinJson>,
    #[serde(skip_serializing_if = "Option::is_none")]
    search: Option<adversary::Told>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    secrets: Vec<secret::Told>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    leans: Vec<leaning::Told>,
    limits: Vec<LimitJson>,
    #[serde(skip_serializing_if = "Option::is_none")]
    recurring: Option<RecurringJson>,
    advice: Vec<AdviceJson>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    switches: Vec<Told>,
    kept: Vec<KeptJson>,
    /// What `landaulet compare` sets against another version.
    facts: Facts,
}

#[derive(Serialize)]
struct MetricJson {
    metric: String,
    outcome: &'static str,
    parts: Vec<PartJson>,
}

#[derive(Serialize)]
struct SignatureJson {
    verdict: &'static str,
    /// How each of the two metrics grows, where one grows faster.
    #[serde(flatten)]
    orders: BTreeMap<String, String>,
    /// How many there are for each one needed.
    #[serde(skip_serializing_if = "Option::is_none")]
    times: Option<f64>,
    at: BTreeMap<String, f64>,
}

/// What was seen of a function called within the one measured.
#[derive(Serialize)]
struct WithinJson {
    function: String,
    /// The input that many calls go through though it is much the same.
    #[serde(skip_serializing_if = "Option::is_none")]
    scanned: Option<String>,
    /// What it could be kept as instead, "problem" if what the calls do with it solves a
    /// well-known one, "unknown" if it is anything else that is more than to compare, and in words.
    #[serde(skip_serializing_if = "Option::is_none")]
    way: Option<&'static str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    how: Option<String>,
    /// The name of the well-known problem that the calls solve together, for `q` of them on `n`
    /// elements.
    #[serde(skip_serializing_if = "Option::is_none")]
    problem: Option<String>,
    /// How the cost of the first better way to solve it grows.
    #[serde(skip_serializing_if = "Option::is_none")]
    better: Option<String>,
    /// Where that is shown, and what no way to solve it can do.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    notes: Vec<String>,
    /// The inputs that did not matter to its result, though they told states apart.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    without: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    overlap: Option<SignatureJson>,
    #[serde(skip_serializing_if = "Option::is_none")]
    headroom: Option<SignatureJson>,
    #[serde(skip_serializing_if = "Option::is_none")]
    rescan: Option<SignatureJson>,
}

#[derive(Serialize)]
struct CaseJson {
    case: &'static str,
    outcome: &'static str,
    parts: Vec<PartJson>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    dearer: Vec<DearerJson>,
}

#[derive(Serialize)]
struct PartJson {
    #[serde(skip_serializing_if = "Vec::is_empty")]
    classes: Vec<String>,
    verdict: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    declared_order: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    detail: Option<String>,
    measured_orders: Vec<String>,
    pieces: Vec<PieceJson>,
    points: Vec<PointJson>,
}

#[derive(Serialize)]
struct PieceJson {
    from: BTreeMap<String, f64>,
    to: BTreeMap<String, f64>,
    shape: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    formula: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    order: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    error: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    half: Option<f64>,
}

#[derive(Serialize)]
struct PointJson {
    sizes: BTreeMap<String, f64>,
    cost: f64,
}

#[derive(Serialize)]
struct DearerJson {
    sizes: BTreeMap<String, f64>,
    share: f64,
}

#[derive(Serialize)]
struct LimitJson {
    kind: &'static str,
    allowed: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    measured: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    at: Option<BTreeMap<String, f64>>,
    outcome: &'static str,
}

#[derive(Serialize)]
struct RecurringJson {
    outcome: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    declared_every: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    measured_every: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    error: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pace_holds: Option<&'static str>,
    extra: PartJson,
}

#[derive(Serialize)]
struct AdviceJson {
    call: String,
    from: String,
    to: String,
    bound: &'static str,
    how: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    only_if: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    source: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    guessed: Option<f64>,
}

#[derive(Serialize)]
struct KeptJson {
    callee: String,
    reason: String,
    status: &'static str,
}

/// Renders a `measure` run as pretty-printed JSON.
pub(super) fn measure(
    outcome: Outcome,
    checked: &[Checked],
    unchanged: &[&str],
) -> Result<String, serde_json::Error> {
    let report = MeasureReport {
        version: VERSION,
        outcome: outcome_str(outcome),
        unchanged,
        functions: checked.iter().map(function_json).collect(),
    };
    serde_json::to_string_pretty(&report).map(|text| format!("{text}\n"))
}

/// Renders a `fit` run as pretty-printed JSON.
pub(super) fn fit(functions: &[crate::report::Fitted]) -> Result<String, serde_json::Error> {
    let functions = functions
        .iter()
        .map(|item| FitFunction {
            name: item.name.clone(),
            parts: item
                .parts
                .iter()
                .map(|(classes, pieces)| FitPart {
                    classes: classes.iter().map(ToString::to_string).collect(),
                    pieces: pieces.iter().map(piece_json).collect(),
                })
                .collect(),
        })
        .collect();
    serde_json::to_string_pretty(&FitReport {
        version: VERSION,
        functions,
    })
    .map(|text| format!("{text}\n"))
}

fn outcome_str(outcome: Outcome) -> &'static str {
    match outcome {
        Outcome::Holds => "holds",
        Outcome::Broken => "broken",
    }
}

fn sizes_map(sizes: &Sizes) -> BTreeMap<String, f64> {
    sizes
        .iter()
        .map(|(name, value)| (name.to_owned(), value))
        .collect()
}

fn function_json(checked: &Checked) -> FunctionJson {
    let mean = checked.declaration.mean();
    let cases = checked
        .findings
        .iter()
        .map(|finding| case_json(finding, mean))
        .collect();
    let metrics = checked.metrics.iter().map(metric_json).collect();
    let limits = checked.limits.iter().map(limit_json).collect();
    let recurring = checked.recurring.as_ref().map(recurring_json);
    let advice = checked.advised.faster.iter().map(advice_json).collect();
    let kept = kept_json(&checked.advised);
    FunctionJson {
        name: checked.declaration.name().to_owned(),
        outcome: outcome_str(checked.outcome()),
        cases,
        metrics,
        overlap: signature_json(&checked.signatures, Kind::Overlap),
        headroom: signature_json(&checked.signatures, Kind::Headroom),
        rescan: signature_json(&checked.signatures, Kind::Rescan),
        within: checked.within.iter().map(within_json).collect(),
        search: checked.searched(),
        secrets: checked.secrets.iter().map(secret::Told::of).collect(),
        leans: checked.leanings.iter().map(leaning::Told::of).collect(),
        limits,
        recurring,
        advice,
        switches: checked.advised.switches.iter().map(Told::of).collect(),
        kept,
        facts: checked.facts.clone(),
    }
}

fn metric_json(finding: &MetricFinding) -> MetricJson {
    MetricJson {
        metric: finding.metric.as_str().to_owned(),
        outcome: outcome_str(finding.outcome()),
        parts: finding.parts.iter().map(part_json).collect(),
    }
}

fn within_json(answered: &Answered) -> WithinJson {
    let Answered { within, answer } = answered;
    let scan = within.scanned.as_ref();
    let better = answer.as_ref().and_then(|it| it.better.first());
    WithinJson {
        function: within.function.clone(),
        without: within.without.clone(),
        overlap: signature_json(&within.signatures, Kind::Overlap),
        headroom: signature_json(&within.signatures, Kind::Headroom),
        scanned: scan.map(|it| it.input.clone()),
        way: way_str(answered),
        how: how(answered),
        problem: answer.as_ref().map(|it| it.problem.clone()),
        better: better.map(|it| it.to.to_string()),
        notes: notes(answered),
        rescan: signature_json(&within.signatures, Kind::Rescan),
    }
}

fn signature_json(signatures: &[Signature], kind: Kind) -> Option<SignatureJson> {
    let signature = signatures.iter().find(|signature| signature.kind == kind)?;
    let mut orders = BTreeMap::new();
    let verdict = match &signature.growth {
        Growth::Faster(all, needed) => {
            let metrics = kind.metrics().into_iter().zip([all, needed]);
            orders.extend(metrics.map(|(it, order)| (it.as_str().to_owned(), order.to_string())));
            words(kind).verdict
        }
        Growth::Bounded => "bounded",
        Growth::Unclear => "unclear",
        Growth::NoneNeeded => "none_needed",
    };
    Some(SignatureJson {
        verdict,
        orders,
        times: times(signature),
        at: sizes_map(&signature.at),
    })
}

fn case_json(finding: &Finding, mean: Mean) -> CaseJson {
    let case = match (finding.case, mean) {
        (Case::Average, Mean::Average) => "average",
        (Case::Average, Mean::Expected) => "expected",
        (Case::Worst, _) => "worst",
        (Case::Amortized, _) => "amortized",
    };
    let dearer = finding
        .dearer
        .iter()
        .map(|(sizes, share)| DearerJson {
            sizes: sizes_map(sizes),
            share: *share,
        })
        .collect();
    CaseJson {
        case,
        outcome: outcome_str(finding.outcome()),
        parts: finding.parts.iter().map(part_json).collect(),
        dearer,
    }
}

fn part_json(part: &Part) -> PartJson {
    let (verdict, declared_order, detail) = verdict_fields(&part.verdict);
    let measured_orders = part.orders().iter().map(ToString::to_string).collect();
    let pieces = part.pieces.iter().map(piece_json).collect();
    let points = part.points.iter().map(point_json).collect();
    PartJson {
        classes: part.classes.iter().map(ToString::to_string).collect(),
        verdict,
        declared_order,
        detail,
        measured_orders,
        pieces,
        points,
    }
}

fn verdict_fields(verdict: &Verdict) -> (&'static str, Option<String>, Option<String>) {
    match verdict {
        Verdict::Holds(order) => ("holds", Some(order.to_string()), None),
        Verdict::Unclear(order) => ("unclear", Some(order.to_string()), None),
        Verdict::Bounded(order, _) => ("bounded", Some(order.to_string()), None),
        Verdict::Exceeds(order) => ("exceeds", Some(order.to_string()), None),
        Verdict::Untold(reason) => ("untold", None, Some(reason.clone())),
        Verdict::Undeclared => ("undeclared", None, None),
    }
}

fn piece_json(piece: &Piece) -> PieceJson {
    let shape = match piece.shape() {
        Shape::Known(_) => "known",
        Shape::Unclear(_) => "unclear",
        Shape::Unfit(_) => "unfit",
        _ => "unknown",
    };
    let closest = piece.shape().closest();
    PieceJson {
        from: sizes_map(piece.from()),
        to: sizes_map(piece.to()),
        shape,
        formula: closest.map(|fit| fit.cost().to_string()),
        order: closest.map(|fit| fit.cost().order().to_string()),
        error: closest.map(landaulet_core::Fit::error),
        half: closest.and_then(|fit| fit.cost().half()),
    }
}

fn point_json(point: &Point) -> PointJson {
    PointJson {
        sizes: sizes_map(point.sizes()),
        cost: point.cost(),
    }
}

fn limit_json(limit: &Limit) -> LimitJson {
    let kind = match limit.what {
        What::Max => "max",
        What::Half => "half",
        What::Fixed => "fixed",
    };
    let (measured, at) = match &limit.stands {
        Stands::Broken(value, sizes) => (Some(*value), sizes.as_ref().map(sizes_map)),
        Stands::Holds | Stands::Untold => (None, None),
    };
    LimitJson {
        kind,
        allowed: limit.most,
        measured,
        at,
        outcome: outcome_str(limit.outcome()),
    }
}

fn recurring_json(recurring: &Recurring) -> RecurringJson {
    let (measured_every, error, pace_holds) = match recurring.often {
        Often::Once(pace) => {
            let holds = recurring
                .declared
                .map(|declared| match pace.is_at_least(declared) {
                    Holds::Surely => "holds",
                    Holds::Unclear => "unclear",
                    Holds::Not => "broken",
                });
            (Some(pace.calls), Some(pace.error), holds)
        }
        Often::Unmeasured | Often::TooFew { .. } => (None, None, None),
    };
    RecurringJson {
        outcome: outcome_str(recurring.outcome()),
        declared_every: recurring.declared,
        measured_every,
        error,
        pace_holds,
        extra: part_json(&recurring.extra),
    }
}

fn advice_json(advice: &Advice) -> AdviceJson {
    let bound = match advice.way.bound {
        Bound::Worst => "worst",
        Bound::Expected => "expected",
    };
    AdviceJson {
        call: advice.call.to_string(),
        from: advice.from.to_string(),
        to: advice.to.to_string(),
        bound,
        how: advice.way.how.clone(),
        only_if: advice.way.only_if.clone(),
        source: advice.way.source.clone(),
        guessed: advice.guessed,
    }
}

fn kept_json(advised: &crate::advice::advisor::Advised) -> Vec<KeptJson> {
    let active = advised.kept.iter().map(|item| KeptJson {
        callee: item.callee().to_owned(),
        reason: item.reason().to_owned(),
        status: "active",
    });
    let stale = advised.stale.iter().map(|item| KeptJson {
        callee: item.callee().to_owned(),
        reason: item.reason().to_owned(),
        status: "stale",
    });
    active.chain(stale).collect()
}
