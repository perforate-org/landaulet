//! Measuring a driver's functions and checking what they cost.

use std::collections::BTreeSet;

use landaulet_core::{Case, Declaration, Sizes};

use crate::args::{File, Measure};
use crate::finding::Finding;
use crate::known::Known;
use crate::limits::Limit;
use crate::record::{Entry, Record};
use crate::{Failure, measured, report};

/// Whether every function costs what it declares.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Outcome {
    Holds,
    Broken,
}

/// Measures a driver's functions and reports what they cost.
pub(crate) fn measure(measure: &Measure) -> Result<Outcome, Failure> {
    let description = measure.driver.describe()?;
    let recorded = match &measure.file {
        Some(File::Against(path)) => Record::read(path)?,
        // Recording one function anew keeps the others.
        Some(File::Record(path)) if measure.only.is_some() => Record::read(path)?,
        _ => Record::default(),
    };
    let mut known = Known::default();
    for (name, entry) in Record::of_language(description.language())?.functions {
        known.learn(&name, entry)?;
    }
    for (name, entry) in &recorded.functions {
        known.learn(name, entry.clone())?;
    }
    let mut functions = Vec::new();
    for function in description.functions() {
        let declaration = function.declared().read(function.name())?;
        let sizes: Vec<_> = function.points().take(1).collect();
        let sizes = sizes.iter().flat_map(Sizes::iter).map(|(name, _)| name);
        let declaration = declaration.on(sizes);
        known.declare(declaration.clone());
        functions.push((function, declaration));
    }
    let chosen = |name: &str| measure.only.as_ref().is_none_or(|only| only == name);
    functions.retain(|(function, _)| chosen(function.name()));
    if functions.is_empty() {
        return Err("the driver has no such function".into());
    }
    let functions = callees_first(functions, |(_, declaration)| declaration);
    let measured = measured::all(&measure.driver, &functions)?;

    let mut outcome = Outcome::Holds;
    let mut record = match &measure.file {
        Some(File::Record(_)) => recorded.clone(),
        _ => Record::default(),
    };
    if measure.only.is_none() {
        record = Record::default();
    }
    for ((function, declaration), measured) in functions.iter().zip(measured) {
        let before = match &measure.file {
            Some(File::Against(_)) => recorded.functions.get(function.name()),
            _ => None,
        };
        let findings = known.find(declaration, &measured, before)?;
        let limits = Limit::all(declaration, &findings);
        print!("{}", report::function(declaration, &findings, &limits));
        let of_findings = findings.iter().map(Finding::outcome);
        let mut outcomes = of_findings.chain(limits.iter().map(Limit::outcome));
        if outcomes.any(|outcome| outcome == Outcome::Broken) {
            outcome = Outcome::Broken;
        }
        let ranges = |case| {
            let of_case = findings.iter().filter(move |finding| finding.case == case);
            let ranges = of_case.map(Finding::ranges);
            Ok::<_, Failure>(ranges.collect::<Result<Vec<_>, _>>()?.concat())
        };
        let entry = Entry {
            declares: function.declared().clone(),
            average: ranges(Case::Average)?,
            worst: ranges(Case::Worst)?,
            amortized: ranges(Case::Amortized)?,
        };
        known.learn(function.name(), entry.clone())?;
        record.functions.insert(function.name().to_owned(), entry);
    }
    if let Some(File::Record(path)) = &measure.file {
        record.write(path)?;
    }
    Ok(outcome)
}

/// The functions in an order in which each comes after those it calls.
fn callees_first<T>(functions: Vec<T>, declaration: impl Fn(&T) -> &Declaration) -> Vec<T> {
    let mut waiting = functions;
    let mut sorted = Vec::new();
    while !waiting.is_empty() {
        let names: BTreeSet<_> = waiting
            .iter()
            .map(|f| declaration(f).name().to_owned())
            .collect();
        let ready = |f: &T| {
            let own = declaration(f).name();
            declaration(f)
                .calls()
                .all(|name| name == own || !names.contains(name))
        };
        let (next, rest): (Vec<_>, Vec<_>) = waiting.into_iter().partition(ready);
        // Functions that call each other come in any order.
        let stuck = next.is_empty();
        sorted.extend(next);
        waiting = rest;
        if stuck {
            sorted.append(&mut waiting);
        }
    }
    sorted
}
