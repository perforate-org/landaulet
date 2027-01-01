//! Self-contained HTML/SVG report rendered from `landaulet measure --format json`.

use std::collections::BTreeMap;
use std::fmt::Write as _;

use landaulet_core::Metric;
use serde::Deserialize;

use crate::finding::signature::Kind;
use crate::report::signature::words;
use crate::report::svg::{escape, plot};
use crate::report::switch::Told;
use crate::report::{adversary, leaning, secret};

const STYLE: &str = r"
:root {
  --bg: #ffffff; --fg: #1f2328; --muted: #59636e; --border: #d1d9e0; --card: #f6f8fa;
  --ok: #1a7f37; --ok-bg: #dafbe1; --bad: #cf222e; --bad-bg: #ffebe9;
  --warn: #9a6700; --warn-bg: #fff8c5; --accent: #0969da;
}
@media (prefers-color-scheme: dark) {
  :root {
    --bg: #0d1117; --fg: #e6edf3; --muted: #8b949e; --border: #30363d; --card: #161b22;
    --ok: #3fb950; --ok-bg: #12261e; --bad: #f85149; --bad-bg: #2d1418;
    --warn: #d29922; --warn-bg: #2b2111; --accent: #58a6ff;
  }
}
body { font-family: system-ui, -apple-system, sans-serif; background: var(--bg); color: var(--fg); max-width: 980px; margin: 2rem auto; padding: 0 1.25rem; line-height: 1.5; }
h1, h2, h3 { margin: 0 0 .5rem; }
.summary { display: flex; flex-wrap: wrap; gap: 1rem; margin: 1rem 0 2rem; }
.stat { background: var(--card); border: 1px solid var(--border); border-radius: 8px; padding: .75rem 1rem; min-width: 120px; }
.stat .label { font-size: .8rem; color: var(--muted); }
.stat .value { font-size: 1.35rem; font-weight: 600; }
.card { background: var(--card); border: 1px solid var(--border); border-radius: 10px; padding: 1rem 1.25rem; margin-bottom: 1.25rem; }
.card-head { display: flex; justify-content: space-between; align-items: center; margin-bottom: .75rem; }
.badge { display: inline-block; padding: .15rem .55rem; border-radius: 999px; font-size: .78rem; font-weight: 600; text-transform: uppercase; }
.badge.holds { background: var(--ok-bg); color: var(--ok); }
.badge.broken, .badge.exceeds, .badge.untold { background: var(--bad-bg); color: var(--bad); }
.badge.unclear, .badge.bounded, .badge.undeclared { background: var(--warn-bg); color: var(--warn); }
table { width: 100%; border-collapse: collapse; margin: .5rem 0 1rem; font-size: .9rem; }
th, td { text-align: left; padding: .4rem .6rem; border-bottom: 1px solid var(--border); }
th { color: var(--muted); font-weight: 600; }
code { font-family: ui-monospace, SFMono-Regular, monospace; font-size: .88em; }
.delta-up { color: var(--bad); font-weight: 600; }
.delta-down { color: var(--ok); font-weight: 600; }
.chart { width: 100%; max-width: 580px; height: auto; display: block; margin: .75rem 0; }
.grid { stroke: var(--border); stroke-width: 1; }
.split { stroke: var(--warn); stroke-width: 1.2; stroke-dasharray: 4 3; }
.half { stroke: var(--ok); stroke-width: 1.2; stroke-dasharray: 2 2; }
.tick, .axis-label { fill: var(--muted); font-size: 11px; }
.half-label { fill: var(--ok); font-size: 11px; font-weight: 600; }
.line-current { stroke: var(--accent); stroke-width: 2; }
.dot-current { fill: var(--accent); }
.line-baseline { stroke: var(--muted); stroke-width: 1.5; stroke-dasharray: 5 3; }
.dot-baseline { fill: var(--muted); }
.muted { color: var(--muted); font-size: .9rem; }
";

#[derive(Deserialize)]
struct ReportDoc {
    outcome: String,
    #[serde(default)]
    unchanged: Vec<String>,
    functions: Vec<FunctionDoc>,
}

#[derive(Deserialize)]
struct FunctionDoc {
    name: String,
    outcome: String,
    #[serde(default)]
    cases: Vec<CaseDoc>,
    #[serde(default)]
    limits: Vec<LimitDoc>,
    overlap: Option<SignatureDoc>,
    headroom: Option<SignatureDoc>,
    rescan: Option<SignatureDoc>,
    #[serde(default)]
    within: Vec<WithinDoc>,
    search: Option<adversary::Told>,
    #[serde(default)]
    secrets: Vec<secret::Told>,
    #[serde(default)]
    advice: Vec<AdviceDoc>,
    #[serde(default)]
    switches: Vec<Told>,
    #[serde(default)]
    leans: Vec<leaning::Told>,
}

#[derive(Deserialize)]
struct WithinDoc {
    function: String,
    /// What to do about data gone through again, if that is known.
    how: Option<String>,
    /// Where that is shown, and what no way can do.
    #[serde(default)]
    notes: Vec<String>,
    overlap: Option<SignatureDoc>,
    headroom: Option<SignatureDoc>,
    rescan: Option<SignatureDoc>,
}

#[derive(Deserialize)]
struct SignatureDoc {
    /// With how the two metrics grow, by their names, where one grows faster.
    #[serde(flatten)]
    fields: BTreeMap<String, serde_json::Value>,
}

#[derive(Deserialize)]
struct CaseDoc {
    case: String,
    outcome: String,
    #[serde(default)]
    parts: Vec<PartDoc>,
}

#[derive(Deserialize)]
struct PartDoc {
    verdict: String,
    #[serde(default)]
    declared_order: Option<String>,
    #[serde(default)]
    pieces: Vec<PieceDoc>,
    #[serde(default)]
    points: Vec<PointDoc>,
}

#[derive(Deserialize)]
struct PieceDoc {
    to: BTreeMap<String, f64>,
    #[serde(default)]
    formula: Option<String>,
    #[serde(default)]
    order: Option<String>,
    #[serde(default)]
    error: Option<f64>,
    #[serde(default)]
    half: Option<f64>,
}

#[derive(Deserialize)]
struct PointDoc {
    sizes: BTreeMap<String, f64>,
    cost: f64,
}

#[derive(Deserialize)]
struct LimitDoc {
    kind: String,
    allowed: f64,
    #[serde(default)]
    measured: Option<f64>,
    outcome: String,
}

#[derive(Deserialize)]
struct AdviceDoc {
    call: String,
    from: String,
    to: String,
    how: String,
    #[serde(default)]
    only_if: Option<String>,
    #[serde(default)]
    source: Option<String>,
}

/// Renders a self-contained HTML report from `measure --format json` output, optionally comparing
/// against a baseline JSON report.
pub(super) fn render(input: &str, against: Option<&str>) -> Result<String, serde_json::Error> {
    let report: ReportDoc = serde_json::from_str(input)?;
    let baseline: Option<ReportDoc> = against.map(serde_json::from_str).transpose()?;
    let base_map = baseline_index(baseline.as_ref());
    let title = if baseline.is_some() {
        "landaulet report (with baseline diff)"
    } else {
        "landaulet report"
    };
    let mut out = String::new();
    write_head(&mut out, &report, title);
    for function in &report.functions {
        write_function(
            &mut out,
            function,
            base_map.get(function.name.as_str()).copied(),
        );
    }
    out.push_str("</body>\n</html>\n");
    Ok(out)
}

fn baseline_index(baseline: Option<&ReportDoc>) -> BTreeMap<&str, &FunctionDoc> {
    let Some(doc) = baseline else {
        return BTreeMap::new();
    };
    doc.functions
        .iter()
        .map(|function| (function.name.as_str(), function))
        .collect()
}

fn write_head(out: &mut String, report: &ReportDoc, mode: &str) {
    let total = report.functions.len();
    let broken = report
        .functions
        .iter()
        .filter(|it| it.outcome == "broken")
        .count();
    let advice_count: usize = report.functions.iter().map(|it| it.advice.len()).sum();
    let outcome = escape(&report.outcome);
    let passing = total.saturating_sub(broken);
    _ = write!(
        out,
        "<!doctype html>\n<html lang=\"en\">\n<head>\n<meta charset=\"utf-8\">\n\
         <meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\n\
         <title>{mode}</title>\n<style>{STYLE}</style>\n</head>\n<body>\n\
         <h1>{mode} <span class=\"badge {outcome}\">{outcome}</span></h1>\n\
         <div class=\"summary\">\n\
           <div class=\"stat\"><div class=\"label\">Functions</div><div class=\"value\">{total}</div></div>\n\
           <div class=\"stat\"><div class=\"label\">Passing</div><div class=\"value\">{passing}</div></div>\n\
           <div class=\"stat\"><div class=\"label\">Failing</div><div class=\"value\">{broken}</div></div>\n\
           <div class=\"stat\"><div class=\"label\">Advice</div><div class=\"value\">{advice_count}</div></div>\n\
         </div>\n",
    );
    if !report.unchanged.is_empty() {
        let names = report.unchanged.join(", ");
        _ = writeln!(
            out,
            "<p class=\"muted\">Unchanged (cached): <code>{}</code></p>",
            escape(&names)
        );
    }
}

fn write_function(out: &mut String, function: &FunctionDoc, base: Option<&FunctionDoc>) {
    _ = writeln!(
        out,
        "<section class=\"card\">\n  <div class=\"card-head\"><h2><code>{}</code></h2>\
         <span class=\"badge {1}\">{1}</span></div>",
        escape(&function.name),
        escape(&function.outcome)
    );
    for case in &function.cases {
        let base_case = base.and_then(|b| b.cases.iter().find(|c| c.case == case.case));
        write_case(out, case, base_case);
    }
    write_limits(out, &function.limits);
    write_signature(out, Kind::Overlap, function.overlap.as_ref(), None);
    write_signature(out, Kind::Headroom, function.headroom.as_ref(), None);
    write_signature(out, Kind::Rescan, function.rescan.as_ref(), None);
    for within in &function.within {
        write_signature(out, Kind::Overlap, within.overlap.as_ref(), Some(within));
        write_signature(out, Kind::Headroom, within.headroom.as_ref(), Some(within));
        write_signature(out, Kind::Rescan, within.rescan.as_ref(), Some(within));
    }
    if let Some(told) = &function.search {
        write_lines(out, "Search for dearer inputs", &told.lines());
    }
    for told in &function.secrets {
        write_lines(out, "What it does with a secret", &told.lines());
    }
    write_advice(out, &function.advice);
    let leans = function.leans.iter();
    let leans = leans.map(|it| (it.found.as_str(), Some(it.advice.as_str())));
    write_told(out, "What it leans on", leans);
    let switches = function.switches.iter();
    let switches = switches.map(|it| (it.found.as_str(), it.advice.as_deref()));
    write_told(out, "Where it goes another way", switches);
    out.push_str("</section>\n");
}

fn write_case(out: &mut String, case: &CaseDoc, base_case: Option<&CaseDoc>) {
    _ = writeln!(
        out,
        "  <h3>{} <span class=\"badge {1}\">{1}</span></h3>",
        escape(&case.case),
        escape(&case.outcome)
    );
    write_parts_table(out, &case.parts);
    if let Some((var, current)) = single_var_series(&case.parts) {
        let baseline = base_case
            .and_then(|b| single_var_series(&b.parts))
            .filter(|(bvar, _)| bvar == &var)
            .map(|(_, pts)| pts)
            .unwrap_or_default();
        let splits = split_points(&case.parts, &var);
        let half = case
            .parts
            .last()
            .and_then(|p| p.pieces.last())
            .and_then(|piece| piece.half);
        out.push_str(&plot(&var, &current, &baseline, &splits, half));
        if !baseline.is_empty() {
            write_diff_table(out, &var, &current, &baseline);
        }
    }
}

fn write_parts_table(out: &mut String, parts: &[PartDoc]) {
    out.push_str(
        "  <table><thead><tr><th>Verdict</th><th>Declared</th><th>Measured</th><th>Formula</th><th>Error</th><th>n&#189;</th></tr></thead><tbody>\n",
    );
    for part in parts {
        let declared = part.declared_order.as_deref().unwrap_or("-");
        let piece = part.pieces.last();
        let order = piece.and_then(|p| p.order.as_deref()).unwrap_or("-");
        let formula = piece.and_then(|p| p.formula.as_deref()).unwrap_or("-");
        let error = piece
            .and_then(|p| p.error)
            .map_or_else(|| "-".to_owned(), |e| format!("±{:.1}%", e * 100.0));
        let half = piece
            .and_then(|p| p.half)
            .map_or_else(|| "-".to_owned(), |h| format!("{h:.1}"));
        let verdict = escape(&part.verdict);
        let declared = escape(declared);
        let order = escape(order);
        let formula = escape(formula);
        _ = writeln!(
            out,
            "    <tr><td><span class=\"badge {verdict}\">{verdict}</span></td><td><code>{declared}</code></td>\
             <td><code>{order}</code></td><td><code>{formula}</code></td><td>{error}</td><td>{half}</td></tr>",
        );
    }
    out.push_str("  </tbody></table>\n");
}

fn write_diff_table(out: &mut String, var: &str, current: &[(f64, f64)], baseline: &[(f64, f64)]) {
    let base_by_x: BTreeMap<u64, f64> = baseline.iter().map(|&(x, y)| (x.to_bits(), y)).collect();
    let rows: Vec<_> = current
        .iter()
        .filter_map(|&(x, now)| Some((x, *base_by_x.get(&x.to_bits())?, now)))
        .collect();
    if rows.is_empty() {
        return;
    }
    _ = writeln!(
        out,
        "  <table><thead><tr><th>{}</th><th>Baseline</th><th>Current</th><th>Delta</th></tr></thead><tbody>",
        escape(var)
    );
    for (x, before, now) in rows {
        let pct = ((now - before) / before.max(1.0)) * 100.0;
        let class = if pct > 5.0 {
            "delta-up"
        } else if pct < -5.0 {
            "delta-down"
        } else {
            ""
        };
        _ = writeln!(
            out,
            "    <tr><td>{x:.0}</td><td>{before:.1}</td><td>{now:.1}</td><td class=\"{class}\">{pct:+.1}%</td></tr>"
        );
    }
    out.push_str("  </tbody></table>\n");
}

fn write_limits(out: &mut String, limits: &[LimitDoc]) {
    if limits.is_empty() {
        return;
    }
    out.push_str(
        "  <h3>Limits</h3>\n  <table><thead><tr><th>Kind</th><th>Allowed</th><th>Measured</th><th>Outcome</th></tr></thead><tbody>\n",
    );
    for limit in limits {
        let measured = limit
            .measured
            .map_or_else(|| "-".to_owned(), |v| format!("{v:.1}"));
        _ = writeln!(
            out,
            "    <tr><td><code>{}</code></td><td>{:.1}</td><td>{measured}</td>\
             <td><span class=\"badge {2}\">{2}</span></td></tr>",
            escape(&limit.kind),
            limit.allowed,
            escape(&limit.outcome)
        );
    }
    out.push_str("  </tbody></table>\n");
}

/// `within` is the function that it is of, if not the one measured.
fn write_signature(
    out: &mut String,
    kind: Kind,
    signature: Option<&SignatureDoc>,
    within: Option<&WithinDoc>,
) {
    let order = |metric: Metric| {
        let order = signature?.fields.get(metric.as_str())?.as_str()?;
        Some(format!("<code>{}</code>", escape(order)))
    };
    if let [Some(all), Some(needed)] = kind.metrics().map(order) {
        let words = words(kind);
        let growth = words.growth(&all, &needed);
        let of = within.map_or_else(String::new, |it| {
            format!("<code>{}</code>: ", escape(&it.function))
        });
        let how = within.filter(|_| kind == Kind::Rescan);
        let how = how.and_then(|it| {
            let how = it.how.iter().chain(&it.notes).cloned();
            it.how.as_ref().map(|_| how.collect::<Vec<_>>().join("; "))
        });
        _ = writeln!(
            out,
            "  <h3>{}</h3>\n  <p>{of}{growth}: {}</p>",
            words.title,
            escape(how.as_deref().unwrap_or(words.advice))
        );
    }
}

fn write_advice(out: &mut String, advice: &[AdviceDoc]) {
    if advice.is_empty() {
        return;
    }
    out.push_str("  <h3>Faster ways</h3>\n  <ul>\n");
    for item in advice {
        let cond = item
            .only_if
            .as_deref()
            .map_or_else(String::new, |it| format!(", if {}", escape(it)));
        let link = item.source.as_deref().map_or_else(String::new, |url| {
            format!(" (<a href=\"{0}\">source</a>)", escape(url))
        });
        _ = writeln!(
            out,
            "    <li><code>{}</code> in place of <code>{}</code> for <code>{}</code>: {}{cond}{link}</li>",
            escape(&item.to),
            escape(&item.from),
            escape(&item.call),
            escape(&item.how),
        );
    }
    out.push_str("  </ul>\n");
}

/// What was found, line by line.
fn write_lines(out: &mut String, title: &str, lines: &[String]) {
    _ = writeln!(out, "  <h3>{title}</h3>\n  <ul>");
    for line in lines {
        _ = writeln!(out, "    <li>{}</li>", escape(line));
    }
    out.push_str("  </ul>\n");
}

/// What was found, each with what to do about it.
fn write_told<'a>(
    out: &mut String,
    title: &str,
    told: impl ExactSizeIterator<Item = (&'a str, Option<&'a str>)>,
) {
    if told.len() == 0 {
        return;
    }
    _ = writeln!(out, "  <h3>{title}</h3>\n  <ul>");
    for (found, advice) in told {
        let advice = advice.map_or_else(String::new, |it| format!(": {}", escape(it)));
        _ = writeln!(out, "    <li>{}{advice}</li>", escape(found));
    }
    out.push_str("  </ul>\n");
}

fn single_var_series(parts: &[PartDoc]) -> Option<(String, Vec<(f64, f64)>)> {
    let mut name: Option<String> = None;
    let mut series = Vec::new();
    for point in parts.iter().flat_map(|part| &part.points) {
        if point.sizes.len() != 1 {
            return None;
        }
        let (key, &val) = point.sizes.iter().next()?;
        if let Some(existing) = &name
            && existing != key
        {
            return None;
        }
        name = Some(key.clone());
        series.push((val, point.cost));
    }
    series.sort_by(|a, b| a.0.total_cmp(&b.0));
    name.map(|var| (var, series))
}

fn split_points(parts: &[PartDoc], var: &str) -> Vec<f64> {
    let mut splits = Vec::new();
    for part in parts {
        for piece in part.pieces.iter().take(part.pieces.len().saturating_sub(1)) {
            if let Some(&edge) = piece.to.get(var) {
                splits.push(edge);
            }
        }
    }
    splits
}
