//! What a person reads, in the notation of mathematics: `T(n)` is the cost on an input of size
//! `n`.

mod adversary;
mod answer;
mod compare;
mod html;
mod json;
mod leaning;
mod proof;
mod sarif;
mod secret;
mod signature;
mod svg;
mod switch;

use std::fmt::Write as _;

use landaulet_core::{
    Case, Class, Cost, Declaration, Explained, Formula, Kept, Math, Mean, Order, Piece, Point,
    Shape, Sizes, number,
};

use crate::advice::advisor::Advised;
use crate::advice::answer::Answered;
use crate::advice::leaning::Leaning;
use crate::advice::problems::Solved;
use crate::advice::way::Advice;
use crate::args::Format;
use crate::finding::adversary::Adversary;
use crate::finding::limits::{Limit, Stands, What};
use crate::finding::proof::Proof;
use crate::finding::recurring::{Holds, Often, Recurring};
use crate::finding::signature::Signature;
use crate::finding::versions::{Comparison, Facts};
use crate::finding::{Finding, MetricFinding, Part, Verdict};
use crate::measured::row::again::Pace;
use crate::measured::row::{Dearest, Found};
use crate::measured::tried::secret::Secrecy;
use crate::outcome::Outcome;
use crate::report::switch::Told;

/// Everything measured and checked for one function.
pub(crate) struct Checked {
    pub(crate) declaration: Declaration,
    pub(crate) findings: Vec<Finding>,
    pub(crate) metrics: Vec<MetricFinding>,
    pub(crate) signatures: Vec<Signature>,
    pub(crate) within: Vec<Answered>,
    /// What a search for dearer inputs came to, if there was one.
    pub(crate) adversary: Option<Adversary>,
    /// What it does with each input that it is to keep secret.
    pub(crate) secrets: Vec<Secrecy>,
    pub(crate) leanings: Vec<Leaning>,
    pub(crate) recurring: Option<Recurring>,
    pub(crate) limits: Vec<Limit>,
    pub(crate) advised: Advised,
    pub(crate) facts: Facts,
}

impl Checked {
    pub(crate) fn outcome(&self) -> Outcome {
        let findings = self.findings.iter().map(Finding::outcome);
        let metrics = self.metrics.iter().map(MetricFinding::outcome);
        let recurring = self.recurring.iter().map(Recurring::outcome);
        let limits = self.limits.iter().map(Limit::outcome);
        findings
            .chain(metrics)
            .chain(recurring)
            .chain(limits)
            .chain(self.adversary.iter().map(Adversary::outcome))
            .chain(self.secrets.iter().map(Secrecy::outcome))
            .collect()
    }
}

impl Checked {
    /// How it is put what a search for dearer inputs came to.
    fn searched(&self) -> Option<adversary::Told> {
        let sizes = self.declaration.sizes().iter().map(String::as_str);
        let cost = cost_of(sizes);
        self.adversary
            .as_ref()
            .map(|it| adversary::Told::of(it, &cost))
    }
}

/// Renders a `measure` run as pretty-printed JSON.
pub(crate) fn measure_json(
    outcome: Outcome,
    checked: &[Checked],
    unchanged: &[&str],
) -> Result<String, serde_json::Error> {
    json::measure(outcome, checked, unchanged)
}

/// Renders a `measure` run as a SARIF 2.1.0 log.
pub(crate) fn measure_sarif(checked: &[Checked]) -> Result<String, serde_json::Error> {
    sarif::measure(checked)
}

/// Fitted parts of one function from `landaulet fit`.
pub(crate) struct Fitted {
    pub(crate) name: String,
    pub(crate) parts: Vec<(Vec<Class>, Vec<Piece>)>,
}

/// Renders a `fit` run as pretty-printed JSON.
pub(crate) fn fit_json(functions: &[Fitted]) -> Result<String, serde_json::Error> {
    json::fit(functions)
}

/// How a program stands to an earlier version of it.
pub(crate) fn comparison(
    comparison: &Comparison,
    format: Format,
) -> Result<String, serde_json::Error> {
    match format {
        Format::Json => compare::json(comparison),
        Format::Text | Format::Sarif => Ok(compare::text(comparison)),
    }
}

/// What is proved of functions, and what is not.
pub(crate) fn proofs(proofs: &[Proof], format: Format) -> Result<String, serde_json::Error> {
    match format {
        Format::Json => proof::json(proofs),
        Format::Text | Format::Sarif => Ok(proof::text(proofs)),
    }
}

/// Renders a self-contained HTML/SVG report from JSON report text.
pub(crate) fn html(input: &str, against: Option<&str>) -> Result<String, serde_json::Error> {
    html::render(input, against)
}

/// A function's costs and how they stand to what it declares.
pub(crate) fn checked(item: &Checked) -> String {
    let declaration = &item.declaration;
    let cost = cost_of(declaration.sizes().iter().map(String::as_str));
    let mut out = format!("{}\n", declaration.name());
    for finding in &item.findings {
        let case = match (finding.case, declaration.mean()) {
            (Case::Average, Mean::Average) => "average",
            (Case::Average, Mean::Expected) => "expected",
            (Case::Worst, _) => "worst",
            (Case::Amortized, _) => "amortized",
        };
        let parts = finding.parts.len();
        let mut lines: Vec<_> = finding
            .parts
            .iter()
            .flat_map(|it| part(it, finding.case, &cost, parts))
            .collect();
        lines.extend(finding.dearest.as_ref().map(dearest));
        let dearer = finding.dearer.iter();
        lines.extend(
            dearer.map(|(sizes, by)| format!("{:.0}% DEARER than recorded at {sizes}", by * 100.0)),
        );
        write(&mut out, case, &lines);
    }
    for metric in &item.metrics {
        let parts = metric.parts.len();
        let lines: Vec<_> = metric
            .parts
            .iter()
            .flat_map(|it| part(it, Case::Average, &cost, parts))
            .collect();
        write(&mut out, metric.metric.as_str(), &lines);
    }
    for signature in &item.signatures {
        let words = signature::words(signature.kind);
        write(&mut out, words.label, &words.lines(signature));
    }
    for within in &item.within {
        for signature in &within.within.signatures {
            let words = signature::words(signature.kind);
            write(&mut out, words.label, &signature::within(within, signature));
        }
    }
    let searched = item.searched().map(|told| told.lines());
    write(&mut out, "search", &searched.unwrap_or_default());
    for kept in &item.secrets {
        write(&mut out, "secret", &secret::Told::of(kept).lines());
    }
    for leaning in &item.leanings {
        write(&mut out, "leans", &leaning::Told::of(leaning).lines());
    }
    let sizes = declaration.sizes().iter().map(String::as_str);
    let extra = format!("Δ{}", cost_of(sizes));
    let recurring = item.recurring.as_ref().map(|it| recurring(it, &extra));
    write(&mut out, "every", &recurring.unwrap_or_default());
    let limits: Vec<_> = item.limits.iter().map(|it| limit(it, &cost)).collect();
    write(&mut out, "limits", &limits);
    let problem = match &item.advised.problem {
        Solved::Nothing => Vec::new(),
        Solved::Best(call, limits) => {
            let best = format!("{call}, for which landaulet knows nothing faster");
            [best].into_iter().chain(limits.iter().cloned()).collect()
        }
        Solved::Unknown(call) => vec![format!("{call}, of which landaulet knows nothing")],
    };
    write(&mut out, "solves", &problem);
    let faster: Vec<_> = item.advised.faster.iter().flat_map(faster).collect();
    write(&mut out, "faster", &faster);
    let switches = item.advised.switches.iter();
    write(
        &mut out,
        "switch",
        &switches
            .flat_map(|it| Told::of(it).lines())
            .collect::<Vec<_>>(),
    );
    let kept = item.advised.kept.iter();
    let kept = kept.map(|it| format!("{} on purpose: {}", it.callee(), it.reason()));
    let stale = item.advised.stale.iter().map(Kept::callee);
    let stale = stale.map(|it| format!("nothing faster is known now, so keep({it}) can go"));
    write(&mut out, "kept", &kept.chain(stale).collect::<Vec<_>>());
    out
}

/// Which functions were not counted again.
pub(crate) fn as_before(functions: &[&str]) -> String {
    if functions.is_empty() {
        return String::new();
    }
    let names = functions.join(", ");
    format!("unchanged and not counted again (--anew counts them): {names}\n")
}

/// What could be done for less, what must hold for that, and what it saves.
fn faster(advice: &Advice) -> Vec<String> {
    let Advice {
        call,
        way,
        from,
        to,
        saves,
        guessed,
    } = advice;
    let what = if saves.is_empty() {
        format!("to solve {call}")
    } else {
        let calls = Formula::from(call.clone()).composition();
        format!("for {}", calls.unwrap_or_default())
    };
    let mut lines = vec![
        format!("{to}{} in place of {from} {what}:", answer::bound(way)),
        answer::done(way),
    ];
    let less = saves.iter().filter(|(_, by)| *by > 0.0).count();
    let most = saves.last().map(|(sizes, by)| (sizes, by * 100.0));
    lines.extend(most.map(|(sizes, by)| {
        format!(
            "costs about {by:.0}% less at {sizes}, and less at {less} of {} inputs measured",
            saves.len()
        )
    }));
    lines.extend(guessed.map(|by| {
        format!(
            "guessed from its code, {:.0}% sure: say `solves: {call}` if so, else `keep({}): \"...\"`",
            by * 100.0,
            call.name()
        )
    }));
    lines.extend(way.source.iter().map(|it| format!("see {it}")));
    lines
}

/// How often a call costs more than the others, and how much more, which is `cost`.
fn recurring(recurring: &Recurring, cost: &str) -> Vec<String> {
    let declared = recurring.declared.map(number);
    let pace = match recurring.often {
        Often::Unmeasured => {
            return vec!["not measured: call it many times in a row for that".to_owned()];
        }
        Often::TooFew { dear: 0, among } => {
            return vec![format!(
                "none of the last {among} calls in a row costs far more than the others"
            )];
        }
        Often::TooFew { dear, among } => {
            let most = recurring.most().unwrap_or_default();
            return vec![format!(
                "+{} at {dear} of the last {among} calls in a row, too few to tell how often",
                number(most.round())
            )];
        }
        Often::Once(pace) => pace,
    };
    let most = recurring.most().unwrap_or_default();
    let mut lines = vec![format!(
        "+{} once in {} calls ({} each on average)",
        number(most.round()),
        calls_of(pace),
        number((most / pace.calls).round()),
    )];
    let Some((declared, calls)) = declared.zip(recurring.declared) else {
        lines.push(format!(
            "say `every({}): ...` to have that checked",
            number((pace.calls - pace.error).floor())
        ));
        return lines;
    };
    lines.push(match pace.is_at_least(calls) {
        Holds::Surely => format!("at most once in {declared} calls, as declared"),
        Holds::Unclear => format!(
            "the measurements do not tell whether that is at most once in {declared} calls, as \
             declared"
        ),
        Holds::Not => format!("MORE OFTEN than once in {declared} calls, as declared"),
    });
    lines.extend(part(&recurring.extra, Case::Average, cost, 1));
    lines
}

/// `16`, or `61 ± 4` where that is not certain.
fn calls_of(pace: Pace) -> String {
    let (calls, error) = (pace.calls.round(), pace.error.ceil());
    if pace.error < 0.5 {
        number(calls)
    } else {
        format!("{} ± {}", number(calls), number(error))
    }
}

/// `O(n) or O(n²)`.
fn either(orders: &[Order]) -> String {
    let orders: Vec<_> = orders.iter().map(Order::to_string).collect();
    if orders.is_empty() {
        return "nothing known".to_owned();
    }
    orders.join(" or ")
}

fn write(out: &mut String, label: &str, lines: &[String]) {
    for (at, line) in lines.iter().enumerate() {
        let label = if at == 0 { label } else { "" };
        // Writing to a string does not fail.
        _ = writeln!(out, "  {label:<9} {line}");
    }
}

/// `T(m, n)`.
pub(crate) fn cost_of<'a>(sizes: impl Iterator<Item = &'a str>) -> String {
    format!("T({})", sizes.collect::<Vec<_>>().join(", "))
}

/// What was found over one of the `parts` of the range.
fn part(part: &Part, case: Case, cost: &str, parts: usize) -> Vec<String> {
    let whole = || match (part.pieces.first(), part.pieces.last()) {
        (Some(first), Some(last)) if parts > 1 => within(first.from(), last.to(), &part.classes),
        _ => String::new(),
    };
    let mut lines = match (part.declared(), &part.verdict) {
        (Some(explained), _) => vec![format!(
            "{cost} = {}{}  ({}), the formula declared",
            Math::of(&explained.cost()),
            whole(),
            quality(&explained.cost(), explained.error()),
        )],
        (None, Verdict::Bounded(_, bound)) => vec![format!(
            "{} ≤ {cost} ≤ {}{}, rising and falling",
            Math::sum(&bound.least()),
            Math::sum(&bound.most()),
            whole(),
        )],
        (None, _) => {
            let shown = after_the_start(case, &part.pieces);
            let mut lines = pieces(shown, cost, parts.max(part.pieces.len()), &part.classes);
            let unfit = shown.iter();
            let unfit = unfit.filter(|piece| matches!(piece.shape(), Shape::Unfit(_)));
            lines.extend(unfit.map(|piece| measured(&part.points, piece)));
            lines
        }
    };
    if !part.peaks.is_empty() {
        let peaks = listed(part.peaks.iter().collect());
        lines.push(format!("but dearer at single sizes: {peaks}"));
    }
    let calls = part.formula.as_ref().and_then(Formula::composition);
    if let Some((explained, calls)) = part.explained.as_ref().zip(calls) {
        lines.push(made_up(&calls, explained, cost));
    }
    lines.push(verdict(&part.verdict, cost));
    lines
}

/// Of a few calls in a row, each has a large share of what the first ones ready: no formula is needed
/// for that where many have one.
fn after_the_start(case: Case, pieces: &[Piece]) -> &[Piece] {
    let fits = |piece: &Piece| !matches!(piece.shape(), Shape::Unfit(_));
    let first = pieces.iter().position(fits).unwrap_or(0);
    match case {
        Case::Amortized => pieces.get(first..).unwrap_or(pieces),
        Case::Average | Case::Worst => pieces,
    }
}

/// The formula of each piece of one of the `parts` of the range, with where it holds unless it is
/// the only one.
pub(crate) fn pieces(pieces: &[Piece], cost: &str, parts: usize, classes: &[Class]) -> Vec<String> {
    let line = |piece: &Piece| {
        let range = if parts > 1 || pieces.len() > 1 {
            within(piece.from(), piece.to(), classes)
        } else {
            String::new()
        };
        shape(piece.shape(), cost, &range)
    };
    pieces.iter().map(line).collect()
}

/// ` for 1 ≤ d ≤ 32, d ≡ 0 (mod 2)`.
fn within(from: &Sizes, to: &Sizes, classes: &[Class]) -> String {
    let ranges = from.iter().zip(to.iter()).map(|((name, from), (_, to))| {
        if from.total_cmp(&to).is_eq() {
            format!("{name} = {from}")
        } else {
            format!("{from} ≤ {name} ≤ {to}")
        }
    });
    let ranges = ranges.chain(classes.iter().map(Class::math));
    format!("  for {}", ranges.collect::<Vec<_>>().join(", "))
}

fn shape(shape: &Shape, cost: &str, range: &str) -> String {
    let Some(closest) = shape.closest() else {
        return format!("too few inputs to tell{range}");
    };
    let (found, quality) = (closest.cost(), quality(closest.cost(), closest.error()));
    match shape {
        Shape::Unclear(fits) => {
            let mut orders: Vec<_> = fits.iter().map(|fit| fit.cost().order()).collect();
            let shown = orders.remove(0);
            orders.sort();
            orders.dedup();
            let others = orders.iter().filter(|order| **order != shown);
            let others: Vec<_> = others.map(ToString::to_string).collect();
            let others = others.join(", ");
            format!(
                "{cost} = {}{range}  ({quality}), or as well one in {others}",
                Math::of(found)
            )
        }
        Shape::Unfit(_) => format!(
            "no formula fits{range}, the closest is {}  ({quality})",
            Math::of(found)
        ),
        Shape::Known(_) | _ => format!("{cost} = {}{range}  ({quality})", Math::of(found)),
    }
}

/// How close a formula is, and how much input its fixed part stands for.
fn quality(cost: &Cost, error: f64) -> String {
    let error = format!("±{:.1}%", error * 100.0);
    match cost.half().filter(|half| *half > 0.0) {
        Some(half) => format!("{error}, n½ = {}", number(half)),
        None => error,
    }
}

/// The cost as a sum of those of the functions called and the rest.
fn made_up(calls: &str, explained: &Explained, cost: &str) -> String {
    let own = Math::sum(explained.own()).to_string();
    let own = match own.strip_prefix('−') {
        Some(less) => format!(" − {less}"),
        None if own == "0" => String::new(),
        None => format!(" + {own}"),
    };
    format!(
        "{cost} = {calls}{own}  (±{:.1}%), calls {:.0}% of it",
        explained.error() * 100.0,
        explained.share() * 100.0,
    )
}

/// What was counted, for a person to look at where no formula says it.
fn measured(points: &[Point], piece: &Piece) -> String {
    let within = |point: &&Point| piece.has(point.sizes());
    format!(
        "measured {}",
        listed(points.iter().filter(within).collect())
    )
}

fn listed(mut points: Vec<&Point>) -> String {
    let size = |point: &Point| {
        point
            .sizes()
            .iter()
            .map(|(_, size)| size)
            .collect::<Vec<_>>()
    };
    points.sort_by(|a, b| {
        size(a)
            .partial_cmp(&size(b))
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    let point = |point: &&Point| format!("{:.0} at {}", point.cost(), point.sizes());
    let points: Vec<_> = points.iter().map(point).collect();
    points.join(", ")
}

fn dearest(dearest: &Dearest) -> String {
    let so_far = match dearest.found {
        Found::Surely => "",
        Found::SoFar => ", if none was missed",
    };
    format!(
        "the dearest single call is number {}: {}{so_far}",
        dearest.call,
        number(dearest.cost.round())
    )
}

fn verdict(verdict: &Verdict, cost: &str) -> String {
    match verdict {
        Verdict::Holds(order) | Verdict::Bounded(order, _) => {
            format!("{cost} ∈ {order}, as declared")
        }
        Verdict::Unclear(order) => {
            format!("the measurements do not tell whether {cost} ∈ {order}, as declared")
        }
        Verdict::Exceeds(order) => format!("GROWS FASTER than {cost} ∈ {order}, as declared"),
        Verdict::Untold(why) => format!("NOTHING TO CHECK AGAINST: {why}"),
        Verdict::Undeclared => "declared as unknown".to_owned(),
    }
}

fn limit(limit: &Limit, cost: &str) -> String {
    let what = match limit.what {
        What::Max => cost,
        What::Half => "n½",
        What::Fixed => "the fixed part",
    };
    let most = number(limit.most);
    match &limit.stands {
        Stands::Holds => format!("{what} ≤ {most}, as declared"),
        Stands::Broken(is, at) => {
            let at = at
                .as_ref()
                .map_or_else(String::new, |at| format!(" at {at}"));
            format!(
                "MORE than {what} ≤ {most}, as declared: {}{at}",
                number(*is)
            )
        }
        Stands::Untold => {
            format!("the measurements do not tell whether {what} ≤ {most}, as declared")
        }
    }
}
