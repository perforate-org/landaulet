//! Prototype: which functions cost what they declare only as long as the functions that they call
//! cost less than these declare.
//!
//! A declaration is what the callers of a function may rely on. Each call that is seen is charged
//! what the function called declares for the sizes that it is given, not what it took. Where that
//! comes to more than the caller declares, the caller leans on something that nobody promised.
//!
//! What is never called on the inputs measured cannot be charged so. The machine code tells of it.

mod code;
mod sizing;

use std::collections::{BTreeMap, BTreeSet};

use landaulet_core::{Case, Cost, Declaration, Monomial, Order, Point, Sizes};
use landaulet_protocol::Function;

use crate::Failure;
use crate::finding::{Part, Verdict};
use crate::known::Known;
use crate::measured::count::{Backend, Before, Counting, Driver, Isolation, Manner, Metrics};
use crate::measured::seen::{Observed, ObservedCall};
use crate::outcome::Outcome;
use crate::record::{Entry, Record};
use crate::{finding::Finding, measured};
use code::Code;
use sizing::Sizing;

/// The most inputs to look at of a function.
const MOST: usize = 24;

type Functions<'a> = [(&'a Function, Declaration)];

/// How the calls of a function in another were charged.
#[derive(Default)]
struct Charges {
    points: Vec<Point>,
    calls: f64,
    /// On how many inputs some were given something of no known size.
    untold: u32,
}

/// All that is needed to charge a call.
struct Contracts<'a> {
    known: &'a Known,
    /// The declared function that each symbol stands for.
    of_symbol: BTreeMap<String, String>,
    sizing: BTreeMap<String, Sizing>,
}

pub(crate) fn check(driver: &Driver) -> Result<Outcome, Failure> {
    let description = driver.describe()?;
    let mut known = Known::default();
    for (name, entry) in &Record::of_language(description.language())?.functions {
        known.learn(name, entry.clone())?;
    }
    let functions = description.declared()?;
    for (_, declaration) in &functions {
        known.declare(declaration.clone());
    }
    let manner = Manner {
        backend: Backend::Valgrind,
        isolation: Isolation::Auto,
        before: Before::Used,
        metrics: Metrics::default(),
    };
    let counting = Counting::new(driver, &description, manner)?;
    let Some(program) = counting.watchable() else {
        return Err("only compiled programs with debug information can be looked at so far".into());
    };
    let code = Code::read(program)?;
    let measured = measured::all(&counting, &functions)?;
    _ = counting.keep();

    let mut own = BTreeMap::new();
    for ((function, declaration), measured) in functions.iter().zip(&measured) {
        let findings = known.find(declaration, measured, None)?;
        let entry = Entry::new(function.declared().clone(), |case| {
            let of_case = findings.iter().find(|finding| finding.case == case);
            of_case.map(Finding::costs).unwrap_or_default()
        });
        known.learn(function.name(), entry)?;
        own.insert(function.name().to_owned(), findings);
    }

    let inputs: Vec<_> = measured.iter().map(|it| spread(&it.average)).collect();
    let contracts = Contracts::new(&counting, &code, &known, &functions, &inputs)?;
    let symbols: BTreeSet<_> = contracts.of_symbol.keys().cloned().collect();
    for (((function, declaration), inputs), measured) in
        functions.iter().zip(&inputs).zip(&measured)
    {
        println!("{}", function.name());
        let Some(symbol) = contracts.symbols(function.name()).next() else {
            println!("  not seen: the compiler put it into others, or its name is not found");
            continue;
        };
        let mut called = BTreeSet::new();
        let mut told = BTreeSet::new();
        let worst = spread(&measured.worst);
        for (case, on, inputs) in [
            (Case::Average, Case::Average, inputs),
            (
                Case::Worst,
                if worst.is_empty() {
                    Case::Average
                } else {
                    Case::Worst
                },
                if worst.is_empty() { inputs } else { &worst },
            ),
        ] {
            if declaration.cost(case).is_none() {
                continue;
            }
            let seen = counting.see(function, on, inputs, &symbols)?;
            let mut charges: BTreeMap<String, Charges> = BTreeMap::new();
            for (sizes, seen) in inputs.iter().zip(&seen) {
                let Some(seen) = seen else { continue };
                contracts.charge(function.name(), case, sizes, seen, &mut charges);
            }
            for (callee, charges) in &charges {
                called.insert(callee.clone());
                let parts = known.charged_parts(declaration, case, &charges.points)?;
                // The worst is worth a word where only it is too dear.
                let exceeds =
                    matches!(parts.last(), Some(it) if matches!(it.verdict, Verdict::Exceeds(_)));
                if case == Case::Average || exceeds && !told.contains(callee) {
                    tell(&contracts, declaration, case, callee, charges, &parts, &own);
                }
                if exceeds {
                    told.insert(callee.clone());
                }
            }
        }
        for (callee, path) in code.reaches(symbol, |it| {
            contracts
                .of_symbol
                .get(it)
                .filter(|it| *it != function.name())
                .cloned()
        }) {
            if !called.contains(&callee) {
                contracts.tell_uncalled(declaration, &callee, &path);
            }
        }
    }
    Ok(Outcome::Holds)
}

/// At most so many of the inputs, the smallest and the largest among them.
fn spread(points: &[Point]) -> Vec<Sizes> {
    let mut all: Vec<_> = points.iter().map(|it| it.sizes().clone()).collect();
    all.sort_by(|a, b| {
        let product = |it: &Sizes| it.iter().map(|(_, size)| size.max(1.0)).product::<f64>();
        product(a).total_cmp(&product(b))
    });
    let every = all.len().div_ceil(MOST).max(1);
    let last = all.len().saturating_sub(1);
    let kept = all.into_iter().enumerate();
    let kept = kept.filter(|(at, _)| last.saturating_sub(*at).is_multiple_of(every));
    kept.map(|(_, sizes)| sizes).collect()
}

fn tell(
    contracts: &Contracts<'_>,
    declaration: &Declaration,
    case: Case,
    callee: &str,
    charges: &Charges,
    parts: &[Part],
    own: &BTreeMap<String, Vec<Finding>>,
) {
    let case_name = match case {
        Case::Average => "average",
        Case::Worst => "worst",
        Case::Amortized => "amortized",
    };
    let Some(part) = parts.last() else {
        println!("  {case_name:<9} {callee}: not told, its sizes are not seen");
        return;
    };
    let grows: Vec<_> = part
        .allowed()
        .iter()
        .map(|it| it.order().to_string())
        .collect();
    let grows = if grows.is_empty() {
        "no formula".to_owned()
    } else {
        grows.join(" or ")
    };
    let note = if charges.untold > 0 {
        " (some calls not seen)"
    } else {
        ""
    };
    let calls = charges.calls;
    match &part.verdict {
        Verdict::Holds(order) | Verdict::Bounded(order, _) => println!(
            "  {case_name:<9} {callee}: fine, as declared it comes to {grows} within {order}, {calls} calls{note}"
        ),
        Verdict::Exceeds(order) => {
            let promised = contracts.known.declared_at(callee, case, &Sizes::default());
            let measured = own.get(callee).into_iter().flatten();
            let measured = measured
                .filter(|it| it.case == case)
                .flat_map(Finding::large);
            let measured: Vec<_> = measured.flat_map(Part::orders).collect();
            // Whether it was measured to grow slower than it declares.
            let is_loose = promised.is_some_and(|promised| {
                !measured.is_empty() && measured.iter().all(|it| !promised.is_within(it))
            });
            let why = if is_loose {
                "it is measured to grow slower than it declares: declare that, and it is promised"
            } else {
                "it costs what it declares on its own inputs, but less on those that it is given here"
            };
            println!(
                "  {case_name:<9} {callee}: LEANS ON IT: with what {callee} declares, {} comes to {grows}, not {order}, {calls} calls{note}\n            {why}",
                declaration.name()
            );
        }
        Verdict::Unclear(_) => println!(
            "  {case_name:<9} {callee}: unsettled, the charges follow no formula, {calls} calls{note}"
        ),
        Verdict::Untold(error) => println!("  {case_name:<9} {callee}: not told, {error}"),
        Verdict::Undeclared => {}
    }
}

impl<'a> Contracts<'a> {
    fn new(
        counting: &Counting<'_>,
        code: &Code,
        known: &'a Known,
        functions: &Functions<'_>,
        inputs: &[Vec<Sizes>],
    ) -> Result<Self, Failure> {
        // Of those that lead to a function, the one that runs the least beside it stands for it.
        let mut led: Vec<Vec<(String, u64)>> = Vec::new();
        let mut of_symbol: BTreeMap<String, (u64, String)> = BTreeMap::new();
        for ((function, _), inputs) in functions.iter().zip(inputs) {
            let symbols = code.symbols_of(function.name());
            let leads = match inputs.last() {
                Some(largest) => counting.leads(function, largest, &symbols)?,
                None => Vec::new(),
            };
            let all = leads.first().map_or(0, |(_, count)| *count);
            for (symbol, count) in &leads {
                let beside = all.saturating_sub(*count);
                let one = (beside, function.name().to_owned());
                let known = of_symbol
                    .entry(symbol.clone())
                    .or_insert_with(|| one.clone());
                if one.0 < known.0 {
                    *known = one;
                }
            }
            led.push(leads);
        }
        let of_symbol = of_symbol
            .into_iter()
            .map(|(symbol, (_, name))| (symbol, name));
        let mut contracts = Self {
            known,
            of_symbol: of_symbol.collect(),
            sizing: BTreeMap::new(),
        };
        for (((function, _), inputs), leads) in functions.iter().zip(inputs).zip(led) {
            let is_own = |it: &String| {
                contracts
                    .of_symbol
                    .get(it)
                    .is_some_and(|it| it == function.name())
            };
            let symbols: BTreeSet<_> = leads.into_iter().map(|it| it.0).filter(is_own).collect();
            let seen = counting.see(function, Case::Average, inputs, &symbols)?;
            let seen = inputs.iter().zip(&seen);
            let seen: Vec<_> = seen.filter_map(|(a, b)| Some((a, b.as_ref()?))).collect();
            for symbol in symbols {
                if let Some(sizing) = Sizing::of(&symbol, &seen) {
                    contracts.sizing.insert(symbol, sizing);
                }
            }
        }
        Ok(contracts)
    }

    /// The symbols of a function: its own and those that it only leads to.
    fn symbols(&self, name: &str) -> impl Iterator<Item = &str> {
        let all = self.of_symbol.iter();
        all.filter(move |(_, of)| *of == name)
            .map(|(symbol, _)| symbol.as_str())
    }

    /// Adds what the functions called in a run come to by what they declare.
    fn charge(
        &self,
        name: &str,
        case: Case,
        sizes: &Sizes,
        seen: &Observed,
        charges: &mut BTreeMap<String, Charges>,
    ) {
        let Some(calls) = seen.calls() else { return };
        let of = |call: &ObservedCall| {
            let function = seen.functions().get(call.function())?;
            Some((
                function.symbol(),
                self.of_symbol.get(function.symbol())?.as_str(),
            ))
        };
        // Within the function itself, and in no other that is declared.
        let mut open = Vec::with_capacity(calls.len());
        let mut sums: BTreeMap<&str, (f64, f64, bool)> = BTreeMap::new();
        for call in calls {
            let within = call
                .within()
                .and_then(|at| open.get(at).copied())
                .unwrap_or(false);
            let Some((symbol, callee)) = of(call) else {
                open.push(within);
                continue;
            };
            open.push(callee == name && (within || call.within().is_none()));
            if !within || callee == name {
                continue;
            }
            let (sum, count, untold) = sums.entry(callee).or_default();
            *count += 1.0;
            let given = self.sizing.get(symbol).and_then(|it| it.sizes(seen, call));
            let cost = given.and_then(|given| self.cost(callee, case, &given));
            match cost {
                Some(cost) => *sum += cost,
                None => *untold = true,
            }
        }
        for (callee, (sum, count, untold)) in sums {
            let charges = charges.entry(callee.to_owned()).or_default();
            charges.calls = charges.calls.max(count);
            if untold {
                charges.untold = charges.untold.saturating_add(1);
            } else {
                charges.points.push(Point::new(sizes.clone(), sum));
            }
        }
    }

    /// What one of many calls declares to cost at the sizes, each term once.
    fn cost(&self, name: &str, case: Case, sizes: &Sizes) -> Option<f64> {
        let order = self.known.declared_at(name, case, sizes)?;
        let cost = Cost::from(&order).eval(sizes).ok()?;
        Some(cost.max(1.0))
    }

    /// Tells of a call in the code that no input measured came to, if it alone would be too dear.
    fn tell_uncalled(&self, declaration: &Declaration, callee: &str, path: &[String]) {
        let (Some(order), Some(own)) = (
            self.known
                .declared_at(callee, Case::Average, &Sizes::default()),
            self.known
                .declared_at(declaration.name(), Case::Average, &Sizes::default()),
        ) else {
            return;
        };
        let way = path.join(" > ");
        let mut names: Vec<_> = order.terms().flat_map(Monomial::sizes).collect();
        names.dedup();
        let ([size], [given]) = (declaration.sizes(), names.as_slice()) else {
            println!(
                "  unseen    {callee}: in the code but never called, sizes not told, by {way}"
            );
            return;
        };
        let with = BTreeMap::from([((*given).to_owned(), Cost::size(size))]);
        let Ok(as_given) = Cost::from(&order).substitute(&with) else {
            return;
        };
        let as_given: Order = as_given.order();
        if as_given.is_within(&own) {
            println!(
                "  unseen    {callee}: in the code but never called; one call is within {own}"
            );
        } else {
            println!(
                "  unseen    {callee}: NEVER CALLED ON THE INPUTS MEASURED: one call with all of the input is {as_given}, not {own}\n            by {way}"
            );
        }
    }
}
