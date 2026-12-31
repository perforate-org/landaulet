//! Measuring a driver's functions and checking what they cost.

use std::collections::{BTreeMap, BTreeSet};

use landaulet_core::{Declaration, Metric};
use landaulet_protocol::{Description, Function};

use crate::advice::advisor::Advisor;
use crate::advice::leaning::{self, Subject};
use crate::args::{File, Format, Inputs, Measure};
use crate::finding::Finding;
use crate::finding::adversary::Adversary;
use crate::finding::limits::Limit;
use crate::finding::signature::{Kind, Signature};
use crate::finding::within::Within;
use crate::known::Known;
use crate::measured::Measured;
use crate::measured::adversary::seek;
use crate::measured::count::{Backend, Counting, Manner};
use crate::measured::observed::behaviours;
use crate::outcome::Outcome;
use crate::record::{Entry, Record};
use crate::report::Checked;
use crate::{Failure, measured, report};

/// Measures a driver's functions and reports what they cost.
pub(crate) fn measure(measure: &Measure) -> Result<Outcome, Failure> {
    let driver = measure.source.driver()?;
    let description = driver.describe()?;
    let (recorded, mut record) = records(measure)?;
    let mut known = Known::default();
    let library = Record::of_language(description.language())?;
    for (name, entry) in library.functions.iter().chain(&recorded.functions) {
        known.learn(name, entry.clone())?;
    }
    let advisor = Advisor::of_language(description.language())?;
    let functions = declared(&description, measure.only.as_deref(), &mut known)?;
    let metrics = requested_metrics(measure, &functions);
    let counting = Counting::new(
        &driver,
        &description,
        Manner {
            backend: measure.backend,
            isolation: measure.isolation,
            before: measure.before,
            metrics,
        },
    )?;
    can_search(measure, &counting)?;
    let measured = measured::all(&counting, &functions)?;
    if let Err(error) = counting.keep() {
        eprintln!("what was counted is not kept for the next time: {error}");
    }

    let described = description.declared()?;
    let described: Vec<_> = described.iter().map(|(function, _)| *function).collect();
    let subjects = functions.iter().zip(&measured);
    let subjects: Vec<_> = subjects
        .map(|((function, declaration), measured)| Subject {
            function,
            declaration,
            measured,
        })
        .collect();
    let leanings = leaning::all(&counting, &known, &described, &subjects)?;

    let guesses = match &measure.guesser {
        Some(guesser) => guesser.ask(&advisor.questions(&functions))?,
        None => BTreeMap::new(),
    };

    let against = matches!(measure.file, Some(File::Against(_)));
    let mut outcomes = Vec::new();
    let mut collected = Vec::new();
    for (((function, declaration), measured), leanings) in
        functions.iter().zip(measured).zip(leanings)
    {
        let before = recorded.functions.get(function.name());
        let findings = known.find(declaration, &measured, before.filter(|_| against))?;
        let metrics = known.find_metrics(declaration, &measured)?;
        let signatures = Signature::all(&metrics);
        let within = within(&counting, &known, function, &measured, &signatures)?;
        let adversary = match measure.inputs {
            Inputs::Own => None,
            Inputs::Searched => adversary(&counting, &known, function, declaration, &findings)?,
        };
        let recurring = known.recurring(declaration, measured.row.again.as_ref())?;
        let limits = Limit::all(declaration, &findings);
        let advised = advisor.advise(&known, declaration, &findings, guesses.get(function.name()));
        let entry = Entry::new(function.declared().clone(), |case| {
            let of_case = findings.iter().find(|finding| finding.case == case);
            of_case.map(Finding::costs).unwrap_or_default()
        });
        known.learn(function.name(), entry.clone())?;
        record.functions.insert(function.name().to_owned(), entry);
        let item = Checked {
            declaration: declaration.clone(),
            findings,
            metrics,
            signatures,
            within,
            adversary,
            leanings,
            recurring,
            limits,
            advised,
        };
        outcomes.push(item.outcome());
        if measure.format == Format::Text {
            print!("{}", report::checked(&item));
        } else {
            collected.push(item);
        }
    }
    let outcome: Outcome = outcomes.into_iter().collect();
    let names = functions.iter().map(|(function, _)| function.name());
    let as_before: Vec<_> = names.filter(|it| counting.is_as_before(it)).collect();
    match measure.format {
        Format::Text => print!("{}", report::as_before(&as_before)),
        Format::Json => print!("{}", report::measure_json(outcome, &collected, &as_before)?),
        Format::Sarif => print!("{}", report::measure_sarif(&collected)?),
    }
    if let Some(File::Record(path)) = &measure.file {
        record.write(path)?;
    }
    Ok(outcome)
}

/// Fails if a search is asked for that the driver cannot take part in.
fn can_search(measure: &Measure, counting: &Counting<'_>) -> Result<(), Failure> {
    if measure.inputs == Inputs::Own || counting.can_vary() {
        return Ok(());
    }
    Err(
        "`--search` needs a driver that can put other values into its inputs, as one in Python \
         3.12 or later"
            .into(),
    )
}

/// What the calls that a function makes show.
fn within(
    counting: &Counting<'_>,
    known: &Known,
    function: &Function,
    measured: &Measured,
    signatures: &[Signature],
) -> Result<Vec<Within>, Failure> {
    let mut within = Vec::new();
    for behaviour in behaviours(&counting.observe(function, &measured.average)?) {
        let metrics = known.fit_metrics(&behaviour.metrics)?;
        within.extend(Within::of(behaviour, &metrics, signatures));
    }
    Ok(within)
}

/// What a search for dearer inputs comes to. None where the function already costs more than it
/// declares on the driver's own.
fn adversary(
    counting: &Counting<'_>,
    known: &Known,
    function: &Function,
    declaration: &Declaration,
    findings: &[Finding],
) -> Result<Option<Adversary>, Failure> {
    let outcome: Outcome = findings.iter().map(Finding::outcome).collect();
    if outcome == Outcome::Broken {
        return Ok(None);
    }
    let sought = seek(counting, function)?;
    let judge = |points| {
        let worst = Measured {
            worst: points,
            ..Measured::default()
        };
        known.find(declaration, &worst, None)
    };
    sought.map(|it| Adversary::of(it, judge)).transpose()
}

/// Extra metrics requested on the CLI or declared by any measured function, and those of the
/// signatures, which a driver may count unasked.
fn requested_metrics(
    measure: &Measure,
    functions: &[(&Function, Declaration)],
) -> measured::count::Metrics {
    let mut metrics = measure.metrics.clone();
    if measure.backend == Backend::Driver {
        let counted = Kind::ALL.into_iter().flat_map(Kind::metrics);
        for metric in counted.chain([Metric::Calls]) {
            metrics.insert(metric);
        }
    }
    for (_, declaration) in functions {
        for (metric, _) in declaration.metrics() {
            metrics.insert(metric.clone());
        }
    }
    metrics
}

/// What the file says, and the record to add to: recording one function anew keeps the others.
fn records(measure: &Measure) -> Result<(Record, Record), Failure> {
    match &measure.file {
        Some(File::Against(path)) => Ok((Record::read(path)?, Record::default())),
        Some(File::Record(path)) if measure.only.is_some() => {
            let recorded = Record::read(path)?;
            Ok((recorded.clone(), recorded))
        }
        Some(File::Record(_)) | None => Ok((Record::default(), Record::default())),
    }
}

/// The functions to measure, each after those it calls. What all of the driver's declare is known
/// from then on.
fn declared<'a>(
    description: &'a Description,
    only: Option<&str>,
    known: &mut Known,
) -> Result<Vec<(&'a Function, Declaration)>, Failure> {
    let mut functions = description.declared()?;
    for (_, declaration) in &functions {
        known.declare(declaration.clone());
    }
    functions.retain(|(function, _)| only.is_none_or(|only| only == function.name()));
    if functions.is_empty() {
        return Err("the driver has no such function".into());
    }
    Ok(callees_first(functions, |(_, declaration)| declaration))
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
