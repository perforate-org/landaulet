//! Which functions cost what they declare only as long as those that they call cost less than these
//! declare.
//!
//! A declaration is what the callers of a function may rely on. So each call seen is charged what
//! the function called declares at the sizes that it is given, not what it took. Where that comes
//! to more than the caller declares, the caller leans on something that nobody promised. Calls that
//! are in the machine code, but that no input measured came to, are told apart.

mod charges;
mod contracts;
mod sizing;

use std::collections::{BTreeMap, BTreeSet};

use landaulet_core::{Case, Declaration, Order, Point, Sizes};
use landaulet_protocol::Function;

use crate::Failure;
use crate::finding::{Part, Verdict};
use crate::known::Known;
use crate::measured::Measured;
use crate::measured::count::Counting;
use crate::measured::count::looking::callees::Way;
use crate::measured::seen::Observed;
use charges::Charges;
use contracts::Contracts;

/// The most inputs to look at of a function.
const MOST: usize = 24;

/// A function called that costs its caller less than it promises, or would if it were called.
pub(crate) struct Leaning {
    pub(crate) callee: String,
    /// What the caller declares.
    pub(crate) declared: Order,
    pub(crate) on: On,
}

/// What a function leans on.
pub(crate) enum On {
    /// On the calls costing less than the function called declares.
    Slack {
        case: Case,
        /// How many calls there were at most on an input.
        calls: f64,
        /// What they would come to, by the formulas that the charges allow.
        comes_to: Vec<Order>,
        whose: Slack,
    },
    /// It cannot be told what they would come to.
    Unsettled {
        case: Case,
        calls: f64,
        why: Unsettled,
    },
    /// On the calls not being made, as they are on no input measured.
    Absence {
        /// What one call with all of the input would cost.
        comes_to: Order,
        /// The functions that lead there, the one called last.
        way: Vec<String>,
    },
}

/// Why it cannot be told what calls would come to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Unsettled {
    /// The sizes that they are given are not known.
    Sizes,
    /// No formula follows the charges.
    Formula,
}

/// Why a function called costs less than it declares.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Slack {
    /// It does on its own inputs as well.
    Everywhere,
    /// Only on those that it is given by this caller.
    Here,
}

/// What was found of the calls that a function makes.
pub(crate) struct Calls {
    pub(crate) leanings: Vec<Leaning>,
    /// The declared functions that its code leads to. None if its code was not looked into.
    pub(crate) lead_to: Option<BTreeSet<String>>,
}

/// A function with what it declares and what was measured of it.
pub(crate) struct Subject<'a> {
    pub(crate) function: &'a Function,
    pub(crate) declaration: &'a Declaration,
    pub(crate) measured: &'a Measured,
}

/// What the calls of each of the functions come to, given all that the driver declares.
pub(crate) fn all(
    counting: &Counting<'_>,
    known: &Known,
    declared: &[&Function],
    subjects: &[Subject<'_>],
) -> Result<Vec<Calls>, Failure> {
    let contracts = Contracts::new(counting, known, declared)?;
    let measured = subjects.iter();
    let measured = measured.map(|it| (it.function.name(), it.measured.average.as_slice()));
    let looking = Looking {
        counting,
        known,
        contracts,
        measured: measured.collect(),
    };
    let calls = |subject: &Subject<'_>| {
        let name = subject.function.name();
        let to = || {
            let reached = looking.contracts.reached_from(name);
            reached.into_keys().map(str::to_owned).collect()
        };
        Ok(Calls {
            leanings: looking.of(subject)?,
            lead_to: looking.contracts.is_known(name).then(to),
        })
    };
    subjects.iter().map(calls).collect()
}

/// What was seen on each input, if anything was.
type Runs = Vec<(Sizes, Option<Observed>)>;

struct Looking<'a> {
    counting: &'a Counting<'a>,
    known: &'a Known,
    contracts: Contracts<'a>,
    /// On the usual inputs, by function.
    measured: BTreeMap<&'a str, &'a [Point]>,
}

impl Looking<'_> {
    fn of(&self, subject: &Subject<'_>) -> Result<Vec<Leaning>, Failure> {
        let mut absent = self.contracts.reached_from(subject.function.name());
        if absent.is_empty() {
            return Ok(Vec::new());
        }
        let mut found = Vec::new();
        let charged = self.charged(subject)?;
        for (case, charges) in &charged {
            absent.retain(|callee, _| !charges.has(callee));
            self.judge(subject, *case, charges, &mut found)?;
        }
        if charged.iter().all(|(_, charges)| charges.is_all_seen()) {
            let absent = absent.into_iter();
            found.extend(absent.filter_map(|(callee, way)| self.absence(subject, callee, &way)));
        }
        Ok(found)
    }

    /// The charges on the usual inputs, and on the dearest if the driver names any: else the usual
    /// ones are charged as in the worst case.
    fn charged(&self, subject: &Subject<'_>) -> Result<[(Case, Charges); 2], Failure> {
        let mut runs = self.runs(subject, Case::Average)?;
        let average = self.charges(subject, Case::Average, &runs);
        if !subject.measured.worst.is_empty() {
            runs = self.runs(subject, Case::Worst)?;
        }
        let worst = self.charges(subject, Case::Worst, &runs);
        Ok([(Case::Average, average), (Case::Worst, worst)])
    }

    /// Adds what is found of the charges in a case, if the function declares any cost for that.
    fn judge(
        &self,
        subject: &Subject<'_>,
        case: Case,
        charges: &Charges,
        found: &mut Vec<Leaning>,
    ) -> Result<(), Failure> {
        if subject.declaration.cost(case).is_none() {
            return Ok(());
        }
        for (callee, charge) in charges.of_callees() {
            // Where the average is too dear, so is the worst.
            if found.iter().all(|it| it.callee != callee) {
                found.extend(self.judged(subject, case, callee, charge)?);
            }
        }
        Ok(())
    }

    /// The runs on the inputs of a case, which are the usual ones if the driver names no others.
    fn runs(&self, subject: &Subject<'_>, case: Case) -> Result<Runs, Failure> {
        let points = if case == Case::Worst {
            &subject.measured.worst
        } else {
            &subject.measured.average
        };
        let inputs = spread(points.iter().map(|it| it.sizes().clone()).collect());
        let symbols = self.contracts.symbols_around(subject.function.name());
        let seen = self
            .counting
            .see(subject.function, case, &inputs, &symbols)?;
        Ok(inputs.into_iter().zip(seen).collect())
    }

    /// Charges the calls in the runs.
    fn charges(&self, subject: &Subject<'_>, case: Case, runs: &Runs) -> Charges {
        let mut charges = Charges::default();
        for (sizes, seen) in runs {
            charges.add(
                &self.contracts,
                subject.function.name(),
                case,
                sizes,
                seen.as_ref(),
            );
        }
        charges
    }

    fn judged(
        &self,
        subject: &Subject<'_>,
        case: Case,
        callee: &str,
        charge: &charges::Charge,
    ) -> Result<Option<Leaning>, Failure> {
        let parts = self
            .known
            .parts(subject.declaration, case, &charge.points)?;
        let leaning = |declared: &Order, on| Leaning {
            callee: callee.to_owned(),
            declared: declared.clone(),
            on,
        };
        let calls = charge.calls;
        for part in parts.iter().rev() {
            if let Verdict::Exceeds(declared) = &part.verdict {
                let on = On::Slack {
                    case,
                    calls,
                    comes_to: part.orders(),
                    whose: self.slack(callee)?,
                };
                return Ok(Some(leaning(declared, on)));
            }
        }
        let why = if charge.points.is_empty() {
            Unsettled::Sizes
        } else {
            Unsettled::Formula
        };
        let is_unsettled = parts
            .last()
            .is_none_or(|part: &Part| matches!(part.verdict, Verdict::Unclear(_)));
        let name = subject.declaration.name();
        let declared = self.known.order_at(name, case, &Sizes::default());
        let declared = declared.filter(|_| is_unsettled);
        Ok(declared.map(|declared| leaning(&declared, On::Unsettled { case, calls, why })))
    }

    /// Whether the function called was measured to grow slower than it declares.
    fn slack(&self, callee: &str) -> Result<Slack, Failure> {
        let promised = self
            .known
            .order_at(callee, Case::Average, &Sizes::default());
        let points = self.measured.get(callee).copied().unwrap_or_default();
        let grows = self.known.orders(points)?;
        let is_less = |promised: Order| grows.iter().all(|it| !promised.is_within(it));
        Ok(if !grows.is_empty() && promised.is_some_and(is_less) {
            Slack::Everywhere
        } else {
            Slack::Here
        })
    }

    /// What it would cost to call a function that no input came to, if that is too much.
    fn absence(&self, subject: &Subject<'_>, callee: &str, way: &Way) -> Option<Leaning> {
        let sizes = Sizes::default();
        let declared = subject.declaration;
        // One that is too dear for the worst case is, wherever that is known.
        let case = declared
            .cost(Case::Worst)
            .map_or(Case::Average, |_| Case::Worst);
        let own = self.known.order_at(declared.name(), case, &sizes)?;
        let comes_to = self.known.order_given_all(callee, declared)?;
        (!comes_to.is_within(&own)).then(|| Leaning {
            callee: callee.to_owned(),
            declared: own,
            on: On::Absence {
                comes_to,
                way: self.counting.written(way),
            },
        })
    }
}

/// At most [`MOST`] of the inputs, the largest among them.
fn spread(mut inputs: Vec<Sizes>) -> Vec<Sizes> {
    let product = |it: &Sizes| it.iter().map(|(_, size)| size.max(1.0)).product::<f64>();
    inputs.sort_by(|a, b| product(b).total_cmp(&product(a)));
    let every = inputs.len().div_ceil(MOST).max(1);
    let mut kept: Vec<_> = inputs.into_iter().step_by(every).collect();
    kept.reverse();
    kept
}
