//! Setting what functions cost against what they declare.

use std::collections::{BTreeMap, BTreeSet};

use landaulet_core::{
    Call, Case, Cost, Declaration, ExpandError, Explained, Fit, Formula, Order, Piece, Point,
    Shape, Sizes, TOLERANCE, Worst, explain, pieces,
};

use crate::Failure;
use crate::args::{File, Measure};
use crate::count::{Measured, count};
use crate::record::{Entry, Range, Record};
use crate::report;

/// How much dearer, as a share of the cost recorded, a function may become.
const DRIFT: f64 = 0.05;

/// Whether every function costs what it declares.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Outcome {
    Holds,
    Broken,
}

/// How the measurements in a case stand to the order declared for it.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Verdict {
    /// The cost grows as declared, or slower.
    Holds,
    /// Some of the formulas that the measurements allow do, others do not; or none follows them.
    Unclear,
    /// It grows faster than this.
    Exceeds(Order),
    /// The order declared cannot be told.
    Untold(String),
    /// None is declared.
    Undeclared,
}

/// What was found of a function in one case.
pub(crate) struct Finding {
    pub(crate) case: Case,
    pub(crate) points: Vec<Point>,
    pub(crate) pieces: Vec<Piece>,
    pub(crate) verdict: Verdict,
    /// The formula declared, filled in with what the functions called cost, where that is known.
    pub(crate) explained: Option<Explained>,
    /// Where it costs more than recorded, the inputs and by what share.
    pub(crate) dearer: Vec<(Sizes, f64)>,
}

impl Finding {
    /// The formula declared, where the measurements alone point to none and it follows them.
    pub(crate) fn declared(&self) -> Option<&Explained> {
        let shape = self.pieces.last()?.shape();
        let told = matches!(shape, Shape::Known(_));
        self.explained
            .as_ref()
            .filter(|explained| !told && explained.error() <= TOLERANCE)
    }

    /// What to keep of the cost.
    fn ranges(&self) -> Vec<Range> {
        match (self.declared(), self.pieces.last()) {
            (Some(explained), Some(last)) => vec![Range::new(last.to(), explained.cost())],
            _ => self.pieces.iter().filter_map(Range::of).collect(),
        }
    }

    fn outcome(&self) -> Outcome {
        match self.verdict {
            Verdict::Exceeds(_) | Verdict::Untold(_) => Outcome::Broken,
            _ if !self.dearer.is_empty() => Outcome::Broken,
            Verdict::Holds | Verdict::Unclear | Verdict::Undeclared => Outcome::Holds,
        }
    }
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
    let chosen: Vec<_> = functions.iter().map(|(function, _)| *function).collect();
    let measured = count(&measure.driver, &chosen)?;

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
        print!("{}", report::function(declaration, &findings));
        if findings
            .iter()
            .any(|finding| finding.outcome() == Outcome::Broken)
        {
            outcome = Outcome::Broken;
        }
        let ranges = |case| {
            let of_case = findings.iter().filter(move |finding| finding.case == case);
            of_case.flat_map(Finding::ranges).collect()
        };
        let entry = Entry {
            declares: function.declared().clone(),
            average: ranges(Case::Average),
            worst: ranges(Case::Worst),
        };
        known.learn(function.name(), entry.clone())?;
        record.functions.insert(function.name().to_owned(), entry);
    }
    if let Some(File::Record(path)) = &measure.file {
        record.write(path)?;
    }
    Ok(outcome)
}

/// What is known of functions: the driver's own, the recorded and the standard library's.
#[derive(Default)]
struct Known {
    declarations: BTreeMap<String, Declaration>,
    costs: BTreeMap<String, Entry>,
}

impl Known {
    fn declare(&mut self, declaration: Declaration) {
        self.declarations
            .insert(declaration.name().to_owned(), declaration);
    }

    fn learn(&mut self, name: &str, entry: Entry) -> Result<(), Failure> {
        self.declare(entry.declares.read(name)?.on(entry.sizes()));
        self.costs.insert(name.to_owned(), entry);
        Ok(())
    }

    fn find(
        &self,
        declaration: &Declaration,
        measured: &Measured,
        before: Option<&Entry>,
    ) -> Result<Vec<Finding>, Failure> {
        let mut findings = Vec::new();
        let cases = [
            (Case::Average, &measured.average),
            (Case::Worst, &measured.worst),
        ];
        for (case, points) in cases {
            if points.is_empty() {
                continue;
            }
            let pieces = pieces(points)?;
            let explained = self.explain(declaration, case, points)?;
            findings.push(Finding {
                case,
                verdict: self.verdict(declaration, case, &pieces, explained.as_ref()),
                explained,
                points: points.clone(),
                dearer: before.map_or(Ok(Vec::new()), |entry| dearer(entry, case, points))?,
                pieces,
            });
        }
        Ok(findings)
    }

    /// The last part of the range speaks for large inputs.
    fn verdict(
        &self,
        declaration: &Declaration,
        case: Case,
        pieces: &[Piece],
        explained: Option<&Explained>,
    ) -> Verdict {
        if case == Case::Worst && *declaration.worst() == Worst::Unknown {
            return Verdict::Undeclared;
        }
        let find = |name: &str| self.declarations.get(name);
        let declared = match declaration.expand(case, &find) {
            Ok(cost) => cost.order(),
            Err(error) => return Verdict::Untold(error.to_string()),
        };
        let Some(shape) = pieces.last().map(Piece::shape) else {
            return Verdict::Unclear;
        };
        if let Shape::Unfit(_) = shape {
            // Too many terms or sizes to find the formula, yet not to check the one declared.
            return match explained {
                Some(explained) if explained.error() <= TOLERANCE => Verdict::Holds,
                _ => Verdict::Unclear,
            };
        }
        let allowed = shape.allowed().iter();
        let within = |fit: &Fit| fit.cost().order().is_within(&declared);
        match allowed.clone().filter(|fit| within(fit)).count() {
            0 => Verdict::Exceeds(declared),
            count if count == allowed.len() => Verdict::Holds,
            _ => Verdict::Unclear,
        }
    }

    /// Splits the cost into the functions called and the rest, where the former have all been
    /// measured.
    fn explain(
        &self,
        declaration: &Declaration,
        case: Case,
        points: &[Point],
    ) -> Result<Option<Explained>, Failure> {
        let Some(formula) = declaration.formula(case) else {
            return Ok(None);
        };
        let Ok(calls) = self.called(formula, case) else {
            return Ok(None);
        };
        let called = |sizes: &Sizes| -> Result<f64, Failure> {
            // Each function called on an input of the sizes it is given there.
            let mut sum = 0.0;
            for call in formula.calls() {
                let given = call.sizes().iter().map(|size| size.eval(sizes));
                let given = given.collect::<Result<Vec<_>, _>>()?;
                let callee = self.declarations.get(call.name());
                let names = callee.map(Declaration::sizes).unwrap_or_default();
                let given: Sizes = names.into_iter().zip(given).collect();
                let entry = self.costs.get(call.name());
                let case = self.charged(call, case);
                let near = entry.and_then(|entry| entry.at(case, &given)?.eval(&given).ok());
                // The formula may leave out a size that only matters to a small input.
                let large = || {
                    entry
                        .and_then(|entry| entry.at_large(case))
                        .unwrap_or_default()
                };
                let cost = near.map_or_else(|| large().eval(&given), Ok)?;
                sum += call.times().eval(sizes)? * cost;
            }
            Ok(sum)
        };
        explain(formula, calls, called, points).map(Some)
    }

    /// What the functions called cost together.
    fn called(&self, formula: &Formula, case: Case) -> Result<Cost, ExpandError> {
        let mut sum = Cost::default();
        for call in formula.calls() {
            let unknown = || ExpandError::Unknown(call.name().to_owned());
            let callee = self.declarations.get(call.name()).ok_or_else(unknown)?;
            let entry = self.costs.get(call.name()).ok_or_else(unknown)?;
            let cost = entry
                .at_large(self.charged(call, case))
                .ok_or_else(unknown)?;
            sum = sum.plus(&call.times().times(&callee.at_call(call, &cost)?));
        }
        Ok(sum)
    }

    /// The case whose measurements say what a call costs: many calls in a row were measured in a
    /// row as well.
    fn charged(&self, call: &Call, case: Case) -> Case {
        let callee = self.declarations.get(call.name());
        if callee.is_some_and(|callee| callee.amortizes(call)) {
            Case::Average
        } else {
            case
        }
    }
}

/// The inputs on which a function costs more than recorded.
fn dearer(entry: &Entry, case: Case, points: &[Point]) -> Result<Vec<(Sizes, f64)>, Failure> {
    let mut dearer = Vec::new();
    for point in points {
        let Some(cost) = entry.at(case, point.sizes()) else {
            continue;
        };
        let by = point.cost() / cost.eval(point.sizes())?.max(1.0) - 1.0;
        if by > DRIFT {
            dearer.push((point.sizes().clone(), by));
        }
    }
    Ok(dearer)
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
