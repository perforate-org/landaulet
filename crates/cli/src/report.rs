//! What a person reads.

use std::fmt::Write as _;

use landaulet_core::{Case, Declaration, Piece, Point, Shape};

use crate::check::{Finding, Verdict};

/// A function's costs and how they stand to what it declares.
pub(crate) fn function(declaration: &Declaration, findings: &[Finding]) -> String {
    let mut out = format!("{}\n", declaration.name());
    for finding in findings {
        let case = match finding.case {
            Case::Average => "average",
            Case::Worst => "worst",
        };
        let mut lines = match finding.declared() {
            Some(explained) => vec![format!(
                "{}  (±{:.1}%), the formula declared",
                explained.cost(),
                explained.error() * 100.0
            )],
            None => pieces(&finding.pieces),
        };
        let unfit = |piece: &Piece| matches!(piece.shape(), Shape::Unfit(_));
        if finding.declared().is_none() && finding.pieces.iter().any(unfit) {
            lines.push(measured(&finding.points));
        }
        lines.push(verdict(&finding.verdict));
        let called = declaration
            .formula(finding.case)
            .is_some_and(|formula| !formula.calls().is_empty());
        if let Some(explained) = finding.explained.as_ref().filter(|_| called) {
            lines.push(format!(
                "calls {:.0}% of it, own {}  (±{:.1}%)",
                explained.share() * 100.0,
                explained.own(),
                explained.error() * 100.0,
            ));
        }
        let dearer = finding.dearer.iter();
        lines.extend(
            dearer.map(|(sizes, by)| format!("{:.0}% dearer than recorded at {sizes}", by * 100.0)),
        );
        for (at, line) in lines.iter().enumerate() {
            let case = if at == 0 { case } else { "" };
            // Writing to a string does not fail.
            _ = writeln!(out, "  {case:<8} {line}");
        }
    }
    out
}

/// The formula of each part of the range, with where it ends if there are several.
pub(crate) fn pieces(pieces: &[Piece]) -> Vec<String> {
    let line = |piece: &Piece| {
        let to = match pieces {
            [_] => String::new(),
            _ => format!("  for {} to {}", piece.from(), piece.to()),
        };
        format!("{}{to}", shape(piece.shape()))
    };
    pieces.iter().map(line).collect()
}

fn shape(shape: &Shape) -> String {
    let Some(closest) = shape.closest() else {
        return "too few inputs to tell".to_owned();
    };
    let formula = format!("{}  (±{:.1}%)", closest.cost(), closest.error() * 100.0);
    match shape {
        Shape::Unclear(fits) => {
            let others = fits.iter().skip(1).map(|fit| fit.cost().to_string());
            format!(
                "{formula}, or as well {}",
                others.collect::<Vec<_>>().join(", or ")
            )
        }
        Shape::Unfit(_) => format!("no formula fits, the closest is {formula}"),
        Shape::Known(_) | _ => formula,
    }
}

/// What was counted, for a person to look at where no formula says it.
fn measured(points: &[Point]) -> String {
    let point = |point: &Point| format!("{:.0} at {}", point.cost(), point.sizes());
    let points: Vec<_> = points.iter().map(point).collect();
    format!("measured {}", points.join(", "))
}

fn verdict(verdict: &Verdict) -> String {
    match verdict {
        Verdict::Holds => "as declared".to_owned(),
        Verdict::Unclear => "the measurements do not tell whether it is as declared".to_owned(),
        Verdict::Exceeds(order) => format!("GROWS FASTER than the {order} declared"),
        Verdict::Untold(why) => format!("NOTHING TO CHECK AGAINST: {why}"),
        Verdict::Undeclared => "declared as unknown".to_owned(),
    }
}
