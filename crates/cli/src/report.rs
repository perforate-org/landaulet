//! What a person reads, in the notation of mathematics: `T(n)` is the cost on an input of size
//! `n`.

use std::fmt::Write as _;

use landaulet_core::{
    Call, Case, Cost, Declaration, Explained, Formula, Mean, Piece, Point, Shape, Sizes, number,
};

use crate::finding::{Finding, Part, Verdict};
use crate::limits::{Limit, Stands, What};
use crate::measured::{Dearest, Found};

/// A function's costs and how they stand to what it declares.
pub(crate) fn function(
    declaration: &Declaration,
    findings: &[Finding],
    limits: &[Limit],
) -> String {
    let cost = cost_of(declaration.sizes().iter().map(String::as_str));
    let mut out = format!("{}\n", declaration.name());
    for finding in findings {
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
    let limits: Vec<_> = limits.iter().map(|it| limit(it, &cost)).collect();
    write(&mut out, "limits", &limits);
    out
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
        (Some(first), Some(last)) if parts > 1 => within(first.from(), last.to()),
        _ => String::new(),
    };
    let mut lines = match (part.declared(), &part.verdict) {
        (Some(explained), _) => vec![format!(
            "{cost} = {}{}  ({}), the formula declared",
            explained.cost().math(),
            whole(),
            quality(&explained.cost(), explained.error()),
        )],
        (None, Verdict::Bounded(_, bound)) => vec![format!(
            "{} ≤ {cost} ≤ {}{}, rising and falling",
            bound.least().math(),
            bound.most().math(),
            whole(),
        )],
        (None, _) => {
            let shown = after_the_start(case, &part.pieces);
            let mut lines = pieces(shown, cost, parts.max(part.pieces.len()));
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
    let formula = part.formula.as_ref();
    let calls = formula.filter(|formula| !formula.calls().is_empty());
    if let Some((explained, formula)) = part.explained.as_ref().zip(calls) {
        lines.push(made_up(formula, explained, cost));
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
pub(crate) fn pieces(pieces: &[Piece], cost: &str, parts: usize) -> Vec<String> {
    let line = |piece: &Piece| {
        let range = if parts > 1 || pieces.len() > 1 {
            within(piece.from(), piece.to())
        } else {
            String::new()
        };
        shape(piece.shape(), cost, &range)
    };
    pieces.iter().map(line).collect()
}

/// ` for 1 ≤ d ≤ 32`.
fn within(from: &Sizes, to: &Sizes) -> String {
    let ranges = from.iter().zip(to.iter()).map(|((name, from), (_, to))| {
        if from.total_cmp(&to).is_eq() {
            format!("{name} = {from}")
        } else {
            format!("{from} ≤ {name} ≤ {to}")
        }
    });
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
                found.math()
            )
        }
        Shape::Unfit(_) => format!(
            "no formula fits{range}, the closest is {}  ({quality})",
            found.math()
        ),
        Shape::Known(_) | _ => format!("{cost} = {}{range}  ({quality})", found.math()),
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
fn made_up(formula: &Formula, explained: &Explained, cost: &str) -> String {
    let calls: Vec<_> = formula.calls().iter().map(call).collect();
    let own = explained.own().sum();
    let own = match own.strip_prefix('−') {
        Some(less) => format!(" − {less}"),
        None if own == "0" => String::new(),
        None => format!(" + {own}"),
    };
    format!(
        "{cost} = {}{own}  (±{:.1}%), calls {:.0}% of it",
        calls.join(" + "),
        explained.error() * 100.0,
        explained.share() * 100.0,
    )
}

/// `d · T_look(d)`.
fn call(call: &Call) -> String {
    let sizes = call.sizes().iter().map(Cost::sum).collect::<Vec<_>>();
    let one = format!("T_{}({})", call.name(), sizes.join(", "));
    match call.times() {
        times if *times == Cost::constant(1.0) => one,
        times if times.terms().count() == 1 => format!("{} · {one}", times.sum()),
        times => format!("({}) · {one}", times.sum()),
    }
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
