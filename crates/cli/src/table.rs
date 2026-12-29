//! Costs that something else counted, such as the fuel of a Wasm runtime.

use std::fmt::Write as _;

use landaulet_core::{Point, Sizes, pieces};

use crate::args::Format;
use crate::known::by_class;
use crate::{Failure, report};

/// The formula of each function in a tab-separated table, whose first line names the columns: the
/// function, its sizes and its cost. A size that a function does not have is left empty.
pub(crate) fn fit(table: &str, format: Format) -> Result<String, Failure> {
    let functions = read_rows(table)?;
    match format {
        Format::Text => fit_text(functions),
        Format::Json => fit_json(functions),
        Format::Sarif => Err("`fit` supports `text` and `json` formats only".into()),
    }
}

fn read_rows(table: &str) -> Result<Vec<(&str, Vec<Point>)>, Failure> {
    let mut lines = table
        .lines()
        .enumerate()
        .filter(|(_, line)| !line.trim().is_empty());
    let (_, header) = lines.next().ok_or("the table is empty")?;
    let names: Vec<_> = header.split('\t').skip(1).collect();
    let mut functions: Vec<(&str, Vec<Point>)> = Vec::new();
    for (at, line) in lines {
        let wrong = |what: &str| format!("line {}: {what}", at.saturating_add(1));
        let mut cells = line.split('\t');
        let name = cells.next().unwrap_or_default();
        let mut sizes = Vec::new();
        for (name, cell) in names.iter().zip(cells).filter(|(_, cell)| !cell.is_empty()) {
            let value: f64 = cell
                .parse()
                .map_err(|_| wrong(&format!("`{cell}` is no number")))?;
            sizes.push((*name, value));
        }
        let cost = names
            .last()
            .zip(sizes.pop())
            .filter(|(last, (name, _))| *last == name);
        let (_, (_, cost)) = cost.ok_or_else(|| wrong("no cost in the last column"))?;
        let point = Point::new(Sizes::from_iter(sizes), cost);
        match functions.iter_mut().find(|(function, _)| *function == name) {
            Some((_, points)) => points.push(point),
            None => functions.push((name, vec![point])),
        }
    }
    Ok(functions)
}

fn fit_text(functions: Vec<(&str, Vec<Point>)>) -> Result<String, Failure> {
    let mut out = String::new();
    for (name, points) in functions {
        _ = writeln!(out, "{name}");
        let sizes = points
            .first()
            .into_iter()
            .flat_map(|point| point.sizes().iter());
        let cost = report::cost_of(sizes.map(|(name, _)| name));
        let classes = by_class(Vec::new(), points)?;
        let parts = classes.len();
        for (class, points) in classes {
            for line in report::pieces(&pieces(&points)?, &cost, parts, &class) {
                _ = writeln!(out, "  {line}");
            }
        }
    }
    Ok(out)
}

fn fit_json(functions: Vec<(&str, Vec<Point>)>) -> Result<String, Failure> {
    let mut fitted = Vec::new();
    for (name, points) in functions {
        let mut parts = Vec::new();
        for (class, points) in by_class(Vec::new(), points)? {
            parts.push((class, pieces(&points)?));
        }
        fitted.push(report::Fitted {
            name: name.to_owned(),
            parts,
        });
    }
    Ok(report::fit_json(&fitted)?)
}
