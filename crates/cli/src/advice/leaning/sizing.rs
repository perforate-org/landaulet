//! Which sizes a call is given, learned from what a function is given on its own inputs.

use landaulet_core::Sizes;

use crate::measured::seen::{Observed, ObservedCall};

/// What of a parameter tells a size.
#[derive(Clone, Copy)]
enum What {
    /// How many parts it has, whatever these hold.
    Parts,
    Elements,
    Number,
}

/// How one size is told.
struct Told {
    name: String,
    parameter: usize,
    what: What,
    /// What the parameter held at each size, rising.
    at: Vec<(f64, f64)>,
}

/// How the sizes of a function are told.
pub(super) struct Sizing(Vec<Told>);

impl What {
    fn of(self, seen: &Observed, call: &ObservedCall, parameter: usize) -> Option<f64> {
        let value = (*call.inputs().get(parameter)?)?;
        match self {
            Self::Parts => seen.long(value),
            Self::Elements => seen.held(value),
            Self::Number => seen.single(value),
        }
    }
}

impl Sizing {
    /// None if some size cannot be told from any parameter.
    pub(super) fn of(symbol: &str, on: &[(&Sizes, &Observed)]) -> Option<Self> {
        let mut calls = Vec::new();
        for (sizes, seen) in on {
            let number = seen
                .functions()
                .iter()
                .position(|it| it.symbol() == symbol)?;
            // The input may be built by the function too: the last is the one measured.
            let mut outermost = seen.calls()?.iter().filter(|call| {
                let within = call.within().and_then(|at| seen.calls()?.get(at));
                call.function() == number && within.is_none_or(|it| it.function() != number)
            });
            calls.push((*sizes, *seen, outermost.next_back()?));
        }
        let (first, _, call) = calls.first()?;
        let mut told = Vec::new();
        for (name, _) in first.iter() {
            let ways = (0..call.inputs().len())
                .flat_map(|it| [What::Parts, What::Elements, What::Number].map(|what| (it, what)));
            let mut ways: Vec<_> = ways
                .filter_map(|(parameter, what)| {
                    // What is too large to read is left out.
                    let at = calls.iter().filter_map(|(sizes, seen, call)| {
                        Some((what.of(seen, call, parameter)?, sizes.get(name)?))
                    });
                    let (at, error) = rising(at.collect())?;
                    let name = name.to_owned();
                    Some((
                        error,
                        Told {
                            name,
                            parameter,
                            what,
                            at,
                        },
                    ))
                })
                .collect();
            ways.sort_by(|(a, _), (b, _)| a.total_cmp(b));
            told.push(ways.into_iter().next()?.1);
        }
        Some(Self(told))
    }

    pub(super) fn sizes(&self, seen: &Observed, call: &ObservedCall) -> Option<Sizes> {
        let size = |told: &Told| {
            let held = told.what.of(seen, call, told.parameter)?;
            Some((told.name.clone(), told.size(held)?))
        };
        self.0.iter().map(size).collect()
    }
}

impl Told {
    /// The size by the two nearest known, on the line through them.
    fn size(&self, held: f64) -> Option<f64> {
        let next = self.at.partition_point(|(known, _)| *known < held);
        let to = next.clamp(1, self.at.len().checked_sub(1)?);
        let (a, b) = (self.at.get(to.checked_sub(1)?)?, self.at.get(to)?);
        let size = a.1 + (held - a.0) * (b.1 - a.1) / (b.0 - a.0);
        Some(size.max(0.0))
    }
}

/// What was held by size, if it rises with it and with nothing else, and how far it is off a line.
fn rising(mut at: Vec<(f64, f64)>) -> Option<(Vec<(f64, f64)>, f64)> {
    at.sort_by(|a, b| a.1.total_cmp(&b.1).then(a.0.total_cmp(&b.0)));
    at.dedup();
    let rises = at
        .windows(2)
        .all(|it| matches!(it, [a, b] if a.0 < b.0 && a.1 < b.1));
    let (first, last) = (at.first()?, at.last()?);
    if at.len() < 2 || !rises || !last.0.is_finite() {
        return None;
    }
    let on_line = |held: f64| first.1 + (held - first.0) * (last.1 - first.1) / (last.0 - first.0);
    let off = at
        .iter()
        .map(|(held, size)| (on_line(*held) - size).abs() / size.max(1.0));
    let error = off.fold(0.0, f64::max);
    Some((at, error))
}
