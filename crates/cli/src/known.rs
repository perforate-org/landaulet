//! What functions are known to cost, and what that says of the ones that call them.

use std::cell::Cell;
use std::collections::BTreeMap;

use landaulet_core::{
    Bound, Call, Case, Class, Cost, Declaration, Every, ExpandError, Explained, Fit, Formula, Mean,
    Metric, MissingSize, Order, Piece, Point, Ranged, Sizes, TOLERANCE, explain, outgrows, peaks,
    pieces_with, split,
};

use crate::Failure;
use crate::finding::recurring::Recurring;
use crate::finding::versions::{Fact, Of, Promise};
use crate::finding::{Finding, MetricFinding, Part, Verdict, dearer, growth};
use crate::measured::Measured;
use crate::measured::row::again::Again;
use crate::record::Entry;

/// What is known of functions: the driver's own, the recorded and the standard library's.
#[derive(Default)]
pub(crate) struct Known {
    declarations: BTreeMap<String, Declaration>,
    costs: BTreeMap<String, Entry>,
}

impl Known {
    pub(crate) fn declare(&mut self, declaration: Declaration) {
        self.declarations
            .insert(declaration.name().to_owned(), declaration);
    }

    pub(crate) fn learn(&mut self, name: &str, entry: Entry) -> Result<(), Failure> {
        self.declare(entry.declaration(name)?);
        self.costs.insert(name.to_owned(), entry);
        Ok(())
    }

    pub(crate) fn find(
        &self,
        declaration: &Declaration,
        measured: &Measured,
        before: Option<&Entry>,
    ) -> Result<Vec<Finding>, Failure> {
        let mut findings = Vec::new();
        let cases = [
            (Case::Average, &measured.average),
            (Case::Worst, &measured.worst),
            (Case::Amortized, &measured.row.points),
        ];
        for (case, points) in cases {
            if points.is_empty() {
                continue;
            }
            let parts = self.parts(declaration, case, points)?;
            findings.push(Finding {
                case,
                parts,
                dearest: measured
                    .row
                    .dearest
                    .clone()
                    .filter(|_| case == Case::Amortized),
                dearer: before.map_or_else(Vec::new, |entry| dearer(entry, case, points)),
            });
        }
        Ok(findings)
    }

    /// Fits and checks every extra deterministic metric measured for `declaration`.
    pub(crate) fn find_metrics(
        &self,
        declaration: &Declaration,
        measured: &Measured,
    ) -> Result<Vec<MetricFinding>, Failure> {
        let find = |name: &str| self.declarations.get(name);
        let mut findings = Vec::new();
        for (metric, points) in &measured.metrics {
            if points.is_empty() {
                continue;
            }
            let cost = declaration.metric(metric);
            let parts = self.parts_of(cost, points, Case::Average, |part| {
                declaration.expand_metric(metric, part, &find)
            })?;
            findings.push(MetricFinding {
                metric: metric.clone(),
                parts,
            });
        }
        Ok(findings)
    }

    /// Fits metrics for which nothing is declared.
    pub(crate) fn fit_metrics(
        &self,
        metrics: &BTreeMap<Metric, Vec<Point>>,
    ) -> Result<Vec<MetricFinding>, Failure> {
        let fit = |(metric, points): (&Metric, &Vec<Point>)| {
            let part = self.judged(None, Case::Average, points)?;
            Ok(MetricFinding {
                metric: metric.clone(),
                parts: vec![part],
            })
        };
        metrics.iter().map(fit).collect()
    }

    /// What one in many calls costs more, and how often one does.
    pub(crate) fn recurring(
        &self,
        declaration: &Declaration,
        again: Option<&Again>,
    ) -> Result<Option<Recurring>, Failure> {
        let find = |name: &str| self.declarations.get(name);
        let (every, declared) = declaration
            .expand_every(&find)
            .map(|(every, extra)| (every, (every.extra(), extra)))
            .unzip();
        let points = again.map_or(&[][..], |again| &again.extra);
        let extra = self.judged(declared, Case::Average, points)?;
        Ok(Recurring::new(every.map(Every::calls), again, extra))
    }

    /// The orders that a cost may have by its measurements alone.
    pub(crate) fn orders(&self, points: &[Point]) -> Result<Vec<Order>, Failure> {
        Ok(self.judged(None, Case::Average, points)?.orders())
    }

    /// The order that a function declares for an input.
    pub(crate) fn order_at(&self, name: &str, case: Case, sizes: &Sizes) -> Option<Order> {
        let find = |name: &str| self.declarations.get(name);
        let declaration = find(name)?;
        let part = declaration.cost(case)?.part_of(sizes);
        Some(declaration.expand(case, part, &find).ok()?.order())
    }

    /// What is known of each cost of a function, for a later version to be set against.
    pub(crate) fn facts(
        &self,
        declaration: &Declaration,
        findings: &[Finding],
        metrics: &[MetricFinding],
    ) -> Vec<Fact> {
        let find = |name: &str| self.declarations.get(name);
        let fact = |of, promised, parts: &[Part]| {
            let (measured, stands) = growth(parts);
            Fact::new(of, promised, measured, stands)
        };
        let cases = [Case::Average, Case::Worst, Case::Amortized].map(|case| {
            let finding = findings.iter().find(|finding| finding.case == case);
            let of = match (case, declaration.mean()) {
                (Case::Average, Mean::Average) => Of::Average,
                (Case::Average, Mean::Expected) => Of::Expected,
                (Case::Worst, _) => Of::Worst,
                (Case::Amortized, _) => Of::Amortized,
            };
            let promised = promised(declaration.cost(case), |part| {
                declaration.expand(case, part, &find)
            });
            fact(of, promised, finding.map_or(&[], |it| &it.parts))
        });
        let metrics = metrics.iter().map(|MetricFinding { metric, parts }| {
            let promised = promised(declaration.metric(metric), |part| {
                declaration.expand_metric(metric, part, &find)
            });
            fact(Of::Metric(metric.as_str().to_owned()), promised, parts)
        });
        cases.into_iter().chain(metrics).collect()
    }

    /// What a function declares for one call that is given all of the input of another. None unless
    /// both have a single size.
    pub(crate) fn order_given_all(&self, name: &str, caller: &Declaration) -> Option<Order> {
        let order = self.order_at(name, Case::Average, &Sizes::default())?;
        let sizes = self.declarations.get(name)?.sizes();
        let ([size], [given]) = (sizes, caller.sizes()) else {
            return None;
        };
        let with = BTreeMap::from([(size.clone(), Cost::size(given))]);
        Some(Cost::from(&order).substitute(&with).ok()?.order())
    }

    /// The parts of the inputs, by the formulas declared and the remainders found to matter.
    pub(crate) fn parts(
        &self,
        declaration: &Declaration,
        case: Case,
        points: &[Point],
    ) -> Result<Vec<Part>, Failure> {
        let find = |name: &str| self.declarations.get(name);
        self.parts_of(declaration.cost(case), points, case, |part| {
            declaration.expand(case, part, &find)
        })
    }

    fn parts_of(
        &self,
        cost: Option<&Ranged>,
        points: &[Point],
        case: Case,
        expand_part: impl Fn(usize) -> Result<Cost, ExpandError>,
    ) -> Result<Vec<Part>, Failure> {
        let mut parts = Vec::new();
        for part in 0..cost.map_or(1, |cost| cost.formulas().count()) {
            let of_part =
                |point: &&Point| cost.is_none_or(|cost| cost.part_of(point.sizes()) == part);
            let points: Vec<_> = points.iter().filter(of_part).cloned().collect();
            if points.is_empty() {
                continue;
            }
            let formula = cost.and_then(|cost| cost.formulas().nth(part));
            let classes = cost.map_or_else(Vec::new, |cost| cost.classes(part));
            for (classes, points) in by_class(classes, points)? {
                let declared = formula.map(|formula| (formula, expand_part(part)));
                let found = self.judged(declared, case, &points)?;
                parts.push(Part { classes, ..found });
            }
        }
        Ok(parts)
    }

    /// What the measurements of a cost say of the formula declared for it, given with what it
    /// comes to when the functions called are filled in.
    fn judged(
        &self,
        declared: Option<(&Formula, Result<Cost, ExpandError>)>,
        case: Case,
        points: &[Point],
    ) -> Result<Part, Failure> {
        let (points, peaks) = peaks(points);
        let extra: Vec<_> = match &declared {
            Some((_, Ok(cost))) => cost.order().terms().cloned().collect(),
            Some((_, Err(_))) | None => Vec::new(),
        };
        let pieces = pieces_with(&points, &extra)?;
        let formula = declared.as_ref().map(|(formula, _)| *formula);
        let explained = match formula {
            Some(formula) => self.explain(formula, case, &points)?,
            None => None,
        };
        let verdict = match declared {
            None => Verdict::Undeclared,
            Some((_, Err(error))) => Verdict::Untold(error.to_string()),
            Some((_, Ok(cost))) => verdict(cost.order(), &points, &pieces, explained.as_ref())?,
        };
        Ok(Part {
            classes: Vec::new(),
            points,
            peaks,
            pieces,
            verdict,
            formula: formula.cloned(),
            explained,
        })
    }

    /// Splits the cost into the functions called and the rest, where the former have all been
    /// measured.
    fn explain(
        &self,
        formula: &Formula,
        case: Case,
        points: &[Point],
    ) -> Result<Option<Explained>, Failure> {
        let Ok(calls) = self.called(formula, case) else {
            return Ok(None);
        };
        let called = |sizes: &Sizes| self.called_at(formula, case, sizes);
        Ok(explain(formula, calls, called, points).map(Some)?)
    }

    /// Every call that a function makes, itself or in one that it calls. None if they cannot be
    /// told.
    pub(crate) fn reached(&self, declaration: &Declaration) -> Vec<Call> {
        let find = |name: &str| self.declarations.get(name);
        self.declarations
            .get(declaration.name())
            .and_then(|known| known.reached(&find).ok())
            .unwrap_or_default()
    }

    /// What the functions called cost together on an input.
    pub(crate) fn called_at(
        &self,
        formula: &Formula,
        case: Case,
        sizes: &Sizes,
    ) -> Result<f64, MissingSize> {
        formula.called_at(sizes, |call, given| self.called_on(call, case, given))
    }

    /// The same, if they were all measured on inputs as small and as large as those that they are
    /// given.
    pub(crate) fn measured_at(&self, formula: &Formula, case: Case, sizes: &Sizes) -> Option<f64> {
        let reaches = Cell::new(true);
        let cost = formula.called_at(sizes, |call, given| {
            let entry = self.costs.get(call.name());
            let named = self.given(call, given);
            let within = entry.is_some_and(|entry| entry.reaches(self.charged(call, case), &named));
            reaches.set(reaches.get() && within);
            self.called_on(call, case, given)
        });
        cost.ok().filter(|_| reaches.get())
    }

    /// What a call is given, by the names that the function called has for it.
    fn given(&self, call: &Call, given: &[f64]) -> Sizes {
        let callee = self.declarations.get(call.name());
        let names = callee.map_or(&[][..], Declaration::sizes);
        names.iter().cloned().zip(given.iter().copied()).collect()
    }

    /// What a call costs on an input of the sizes that it is given.
    fn called_on(&self, call: &Call, case: Case, given: &[f64]) -> Result<f64, MissingSize> {
        let given = self.given(call, given);
        let entry = self.costs.get(call.name());
        let case = self.charged(call, case);
        let near = entry.and_then(|entry| entry.at(case, &given)?.eval(&given).ok());
        // The formula may leave out a size that only matters to a small input.
        let large = || entry.and_then(|entry| entry.at_large(case));
        near.map_or_else(|| large().unwrap_or_default().eval(&given), Ok)
    }

    /// What the functions called cost together.
    pub(crate) fn called(&self, formula: &Formula, case: Case) -> Result<Cost, ExpandError> {
        formula.called(|call| {
            let unknown = || ExpandError::Unknown(call.name().to_owned());
            let callee = self.declarations.get(call.name()).ok_or_else(unknown)?;
            let entry = self.costs.get(call.name()).ok_or_else(unknown)?;
            let cost = entry.at_large(self.charged(call, case));
            callee.at_call(call, &cost.ok_or_else(unknown)?)
        })
    }

    /// The case whose measurements say what a call costs, which for one of many calls is what each
    /// of many costs.
    fn charged(&self, call: &Call, case: Case) -> Case {
        let entry = self.costs.get(call.name());
        if call.is_repeated()
            && entry.is_some_and(|entry| entry.at_large(Case::Amortized).is_some())
        {
            return Case::Amortized;
        }
        let callee = self.declarations.get(call.name());
        match case {
            Case::Worst if callee.is_some_and(|callee| callee.amortizes(call)) => Case::Average,
            Case::Average | Case::Worst => case,
            Case::Amortized => Case::Average,
        }
    }
}

/// What is declared for large inputs. Nothing if that cannot be told for some.
fn promised(cost: Option<&Ranged>, expand: impl Fn(usize) -> Result<Cost, ExpandError>) -> Promise {
    let of_part = |cost: &Ranged, part| Some((cost.classes(part), expand(part).ok()?.order()));
    let each = cost.map(|cost| cost.large().map(|part| of_part(cost, part)).collect());
    each.flatten().unwrap_or_default()
}

/// Measurements, with the remainders that their inputs have in common.
pub(crate) type OfClasses = (Vec<Class>, Vec<Point>);

/// The measurements of a part, apart by the remainder of the size if the cost differs with it and
/// no remainder is declared.
pub(crate) fn by_class(
    declared: Vec<Class>,
    points: Vec<Point>,
) -> Result<Vec<OfClasses>, MissingSize> {
    let found = if declared.is_empty() {
        split(&points)?
    } else {
        Vec::new()
    };
    if found.is_empty() {
        return Ok(vec![(declared, points)]);
    }
    let of_class = |class: Class| {
        let points = points.iter().filter(|point| class.has(point.sizes()));
        let points = points.cloned().collect();
        (vec![class], points)
    };
    Ok(found.into_iter().map(of_class).collect())
}

/// How the measurements stand to an order. Their last part speaks for large inputs.
fn verdict(
    declared: Order,
    points: &[Point],
    pieces: &[Piece],
    explained: Option<&Explained>,
) -> Result<Verdict, Failure> {
    let Some(shape) = pieces.last().map(Piece::shape) else {
        return Ok(Verdict::Unclear(declared));
    };
    let allowed = shape.allowed().iter();
    let within = |fit: &&Fit| fit.cost().order().is_within(&declared);
    let count = allowed.clone().filter(within).count();
    if count > 0 && count == allowed.len() {
        return Ok(Verdict::Holds(declared));
    }
    // Over a part of the range, faster growth may be only how the cost steps up there: then all of the
    // measurements tell, if they are enough.
    let is_told = pieces.len() == 1 || !pieces.last().is_some_and(Piece::is_loose);
    let is_faster = count == 0 && allowed.len() > 0;
    if is_faster && (is_told || outgrows(points, &declared)?.is_none()) {
        return Ok(Verdict::Exceeds(declared));
    }
    // Too many terms or sizes to find the formula, yet not to check the one declared.
    if explained.is_some_and(|explained| explained.error() <= TOLERANCE) {
        return Ok(Verdict::Holds(declared));
    }
    if outgrows(points, &declared)? == Some(true) {
        return Ok(Verdict::Exceeds(declared));
    }
    Ok(match Bound::find(points, &declared)? {
        Some(bound) => Verdict::Bounded(declared, bound),
        None => Verdict::Unclear(declared),
    })
}
