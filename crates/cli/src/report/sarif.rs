//! SARIF 2.1.0 output for CI code scanning and editor integration.

use landaulet_core::Case;
use serde::Serialize;

use crate::advice::way::Advice;
use crate::finding::limits::{Limit, Stands, What};
use crate::finding::recurring::{Holds, Often, Recurring};
use crate::finding::signature::{Growth, Kind, Signature};
use crate::finding::{Finding, Part, Verdict};
use crate::report::Checked;
use crate::report::signature::{advice, words};
use crate::report::switch::Told;
use crate::report::{leaning, secret};

const SCHEMA: &str = "https://json.schemastore.org/sarif-2.1.0.json";
const SARIF_VERSION: &str = "2.1.0";

const RULE_EXCEEDS: &str = "landaulet/exceeds-order";
const RULE_UNTOLD: &str = "landaulet/untold-order";
const RULE_REGRESSION: &str = "landaulet/regression";
const RULE_LIMIT: &str = "landaulet/limit-exceeded";
const RULE_RECURRING: &str = "landaulet/recurring-exceeded";
const RULE_FASTER: &str = "landaulet/faster-way";
const RULE_SWITCH: &str = "landaulet/switch-out-of-place";
const RULE_ADVERSARY: &str = "landaulet/worst-case-input";
const RULE_SECRET: &str = "landaulet/gives-secret-away";
const RULE_LEANS: &str = "landaulet/leans-on-unpromised";
const RULE_STALE_KEEP: &str = "landaulet/stale-keep";

#[derive(Serialize)]
struct SarifLog {
    #[serde(rename = "$schema")]
    schema: &'static str,
    version: &'static str,
    runs: Vec<SarifRun>,
}

#[derive(Serialize)]
struct SarifRun {
    tool: SarifTool,
    results: Vec<SarifResult>,
}

#[derive(Serialize)]
struct SarifTool {
    driver: SarifDriver,
}

#[derive(Serialize)]
struct SarifDriver {
    name: &'static str,
    version: &'static str,
    rules: Vec<SarifRule>,
}

#[derive(Serialize)]
struct SarifRule {
    id: &'static str,
    #[serde(rename = "shortDescription")]
    short_description: SarifMessage,
}

#[derive(Serialize)]
struct SarifResult {
    #[serde(rename = "ruleId")]
    rule_id: &'static str,
    level: &'static str,
    message: SarifMessage,
    locations: Vec<SarifLocation>,
}

#[derive(Serialize)]
struct SarifMessage {
    text: String,
}

#[derive(Serialize)]
struct SarifLocation {
    #[serde(rename = "logicalLocations")]
    logical_locations: Vec<LogicalLocation>,
}

#[derive(Serialize)]
struct LogicalLocation {
    name: String,
    kind: &'static str,
}

/// Renders a `measure` run as a SARIF 2.1.0 log.
pub(super) fn measure(checked: &[Checked]) -> Result<String, serde_json::Error> {
    let mut results = Vec::new();
    for item in checked {
        collect_function(item, &mut results);
    }
    let log = SarifLog {
        schema: SCHEMA,
        version: SARIF_VERSION,
        runs: vec![SarifRun {
            tool: SarifTool {
                driver: SarifDriver {
                    name: "landaulet",
                    version: env!("CARGO_PKG_VERSION"),
                    rules: rules(),
                },
            },
            results,
        }],
    };
    serde_json::to_string_pretty(&log).map(|text| format!("{text}\n"))
}

fn rules() -> Vec<SarifRule> {
    let rule = |id, text: &str| SarifRule {
        id,
        short_description: SarifMessage {
            text: text.to_owned(),
        },
    };
    let signatures = Kind::ALL.map(|kind| rule(words(kind).rule, words(kind).title));
    let mut rules = vec![
        rule(RULE_EXCEEDS, "Function grows faster than declared"),
        rule(RULE_UNTOLD, "Declared order could not be resolved"),
        rule(RULE_REGRESSION, "Function costs more than recorded"),
        rule(RULE_LIMIT, "Function exceeds a declared numeric limit"),
        rule(
            RULE_RECURRING,
            "Recurring dear calls exceed declared frequency or cost",
        ),
        rule(RULE_FASTER, "A faster known way or call exists"),
        rule(
            RULE_SWITCH,
            "Another way begins to cost less at another size",
        ),
        rule(
            RULE_ADVERSARY,
            "An input makes the function grow faster than declared",
        ),
        rule(
            RULE_SECRET,
            "What the function does depends on an input that it is to keep secret",
        ),
        rule(
            RULE_LEANS,
            "Holds only as long as a function called costs less than it declares",
        ),
        rule(RULE_STALE_KEEP, "Declared keep(...) is no longer needed"),
    ];
    rules.extend(signatures);
    rules
}

fn push_result(
    results: &mut Vec<SarifResult>,
    rule_id: &'static str,
    level: &'static str,
    function: &str,
    text: String,
) {
    results.push(SarifResult {
        rule_id,
        level,
        message: SarifMessage { text },
        locations: vec![SarifLocation {
            logical_locations: vec![LogicalLocation {
                name: function.to_owned(),
                kind: "function",
            }],
        }],
    });
}

fn collect_function(checked: &Checked, results: &mut Vec<SarifResult>) {
    let name = checked.declaration.name();
    for finding in &checked.findings {
        collect_finding(name, finding, results);
    }
    for metric in &checked.metrics {
        for part in &metric.parts {
            collect_part(name, metric.metric.as_str(), part, results);
        }
    }
    collect_signatures(name, checked, results);
    collect_search(name, checked, results);
    collect_secrets(name, checked, results);
    for limit in &checked.limits {
        collect_limit(name, limit, results);
    }
    if let Some(recurring) = &checked.recurring {
        collect_recurring(name, recurring, results);
    }
    for advice in &checked.advised.faster {
        collect_advice(name, advice, results);
    }
    for told in checked.advised.switches.iter().map(Told::of) {
        if !told.is_in_place() {
            let lines: Vec<_> = told.lines().collect();
            let text = format!("{name}: {}", lines.join(": "));
            push_result(results, RULE_SWITCH, "warning", name, text);
        }
    }
    collect_leanings(name, checked, results);
    for stale in &checked.advised.stale {
        push_result(
            results,
            RULE_STALE_KEEP,
            "note",
            name,
            format!(
                "{name}: nothing faster is known now, so keep({}) can go",
                stale.callee()
            ),
        );
    }
}

fn collect_search(name: &str, checked: &Checked, results: &mut Vec<SarifResult>) {
    if let Some(told) = checked.searched()
        && let Some(level) = told.level()
    {
        let text = format!("{name}: {}", told.lines().join(": "));
        push_result(results, RULE_ADVERSARY, level, name, text);
    }
}

fn collect_leanings(name: &str, checked: &Checked, results: &mut Vec<SarifResult>) {
    for leaning in &checked.leanings {
        let [found, advice] = leaning::Told::of(leaning).lines();
        let text = format!("{name} leans {found}: {advice}");
        push_result(results, RULE_LEANS, "warning", name, text);
    }
}

fn collect_finding(name: &str, finding: &Finding, results: &mut Vec<SarifResult>) {
    let case = match finding.case {
        Case::Average => "average",
        Case::Worst => "worst",
        Case::Amortized => "amortized",
    };
    for part in &finding.parts {
        collect_part(name, case, part, results);
    }
    for (sizes, share) in &finding.dearer {
        push_result(
            results,
            RULE_REGRESSION,
            "error",
            name,
            format!(
                "{name} ({case}): {:.0}% dearer than recorded at {sizes}",
                share * 100.0
            ),
        );
    }
}

fn collect_part(name: &str, case: &str, part: &Part, results: &mut Vec<SarifResult>) {
    match &part.verdict {
        Verdict::Exceeds(order) => push_result(
            results,
            RULE_EXCEEDS,
            "error",
            name,
            format!("{name} ({case}): grows faster than {order}, as declared"),
        ),
        Verdict::Untold(reason) => push_result(
            results,
            RULE_UNTOLD,
            "error",
            name,
            format!("{name} ({case}): {reason}"),
        ),
        Verdict::Holds(_) | Verdict::Unclear(_) | Verdict::Bounded(..) | Verdict::Undeclared => {}
    }
}

fn collect_signatures(name: &str, checked: &Checked, results: &mut Vec<SarifResult>) {
    for signature in &checked.signatures {
        let advice = words(signature.kind).advice;
        collect_signature(name, name, signature, advice, results);
    }
    for within in &checked.within {
        for signature in &within.within.signatures {
            let advice = advice(within, signature);
            collect_signature(name, &within.within.function, signature, &advice, results);
        }
    }
}

/// `of` is the function that it was found of: `name`, or one called within it.
fn collect_signature(
    name: &str,
    of: &str,
    signature: &Signature,
    advice: &str,
    results: &mut Vec<SarifResult>,
) {
    if let Growth::Faster(all, needed) = &signature.growth {
        let words = words(signature.kind);
        let growth = words.growth(&all.to_string(), &needed.to_string());
        let text = format!("{of}: {growth}: {advice}");
        push_result(results, words.rule, "note", name, text);
    }
}

fn collect_limit(name: &str, limit: &Limit, results: &mut Vec<SarifResult>) {
    let Stands::Broken(value, sizes) = &limit.stands else {
        return;
    };
    let kind = match limit.what {
        What::Max => "max",
        What::Half => "half",
        What::Fixed => "fixed",
    };
    let where_at = sizes
        .as_ref()
        .map_or_else(String::new, |sizes| format!(" at {sizes}"));
    push_result(
        results,
        RULE_LIMIT,
        "error",
        name,
        format!(
            "{name}: {kind} is {value:.1}{where_at}, exceeding declared {kind} <= {}",
            limit.most
        ),
    );
}

fn collect_recurring(name: &str, recurring: &Recurring, results: &mut Vec<SarifResult>) {
    if let (Often::Once(pace), Some(declared)) = (recurring.often, recurring.declared)
        && pace.is_at_least(declared) == Holds::Not
    {
        push_result(
            results,
            RULE_RECURRING,
            "error",
            name,
            format!(
                "{name}: dear call occurs once in {:.1} calls, more often than declared every({declared})",
                pace.calls
            ),
        );
    }
    collect_part(name, "every", &recurring.extra, results);
}

fn collect_advice(name: &str, advice: &Advice, results: &mut Vec<SarifResult>) {
    let condition = advice
        .way
        .only_if
        .as_ref()
        .map_or_else(String::new, |it| format!(", if {it}"));
    push_result(
        results,
        RULE_FASTER,
        "note",
        name,
        format!(
            "{name}: {} in place of {} for {}: {}{condition}",
            advice.to, advice.from, advice.call, advice.way.how
        ),
    );
}

fn collect_secrets(name: &str, checked: &Checked, results: &mut Vec<SarifResult>) {
    for told in checked.secrets.iter().map(secret::Told::of) {
        if let Some(level) = told.level() {
            let text = format!("{name}: {}", told.lines().join(": "));
            push_result(results, RULE_SECRET, level, name, text);
        }
    }
}
