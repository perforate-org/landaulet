//! Whether a program still keeps what an earlier version of it promised.
//!
//! What a function declares is what others may rely on. `measure` tells whether it is kept, but not
//! whether the promise itself became weaker: a function that now declares O(n) and costs O(n) passes,
//! though a caller may have relied on the O(log n) that it declared before. So the promises of both
//! versions are set against each other, each with the functions called filled in. What was added may
//! lean on more than others promise, and that is told too.

mod callees;
mod ceiling;
mod change;
mod fact;
mod facts;
mod growth;
mod meant;

use std::collections::{BTreeMap, BTreeSet};

use landaulet_core::Order;
use serde::{Deserialize, Serialize};

use crate::Failure;
use crate::outcome::Outcome;
pub(crate) use callees::callees_first;
pub(crate) use ceiling::Ceiling;
pub(crate) use change::{Change, Unsettled, What};
pub(crate) use fact::Fact;
pub(crate) use facts::Facts;
pub(crate) use growth::{Growth, Measured, Promise};
pub(crate) use meant::{Limited, Of, Stands};

/// A version of a program, as `landaulet measure --format json` tells of it.
#[derive(Deserialize)]
pub(crate) struct Version {
    functions: Vec<Function>,
}

#[derive(Deserialize)]
struct Function {
    name: String,
    facts: Facts,
    #[serde(default)]
    leans: Vec<Leaning>,
}

/// What a function leans on that nobody promised.
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub(crate) struct Leaning {
    pub(crate) callee: String,
    pub(crate) verdict: Kind,
    /// The same in words, and what to do about it.
    pub(crate) found: String,
    pub(crate) advice: String,
}

/// How a function leans on another.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Kind {
    /// The calls cost less than is declared for them.
    Unpromised,
    /// No input measured makes the call.
    Unmeasured,
    Unclear,
}

/// Whether a function was there before.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Presence {
    Both,
    Added,
    /// It is not there any more, or has another name: which of the two cannot be told.
    Gone,
}

/// What became of a function.
#[derive(Debug)]
pub(crate) struct Changed {
    pub(crate) name: String,
    pub(crate) presence: Presence,
    pub(crate) changes: Vec<Change>,
    /// The functions that it calls whose changes may be why.
    pub(crate) because: Vec<String>,
}

/// How a version stands to the one before, the worst last.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Standing {
    /// All that was promised still is, and nothing new relies on more than that.
    Keeps,
    /// It cannot be told whether it does.
    Unsettled,
    /// Something now relies on what nobody promised.
    Leans,
    /// Something promised no longer is, or no longer holds.
    Breaks,
}

/// All that became of a program.
pub(crate) struct Comparison {
    /// The functions of which there is something to say, each after those that may be why.
    pub(crate) changed: Vec<Changed>,
    /// Those that were there before and keep all they promised.
    pub(crate) kept: usize,
    /// Those added of which there is nothing to say.
    pub(crate) added: Vec<String>,
    /// How many functions there are of whose code nobody looked at what it leans on.
    pub(crate) unseen: usize,
}

impl Version {
    pub(crate) fn read(text: &str) -> Result<Self, Failure> {
        let read = serde_json::from_str(text);
        Ok(read.map_err(|error| {
            format!("not what this version of `landaulet measure --format json` writes: {error}")
        })?)
    }

    /// How each function is measured to grow: one of these orders, or several where inputs differ.
    pub(crate) fn measured(&self) -> BTreeMap<String, Vec<Order>> {
        let functions = self.functions.iter();
        functions
            .map(|it| (it.name.clone(), it.facts.measured()))
            .filter(|(_, orders)| !orders.is_empty())
            .collect()
    }

    fn by_name(&self) -> BTreeMap<&str, &Function> {
        let functions = self.functions.iter();
        functions.map(|it| (it.name.as_str(), it)).collect()
    }
}

impl Changed {
    pub(crate) fn standing(&self) -> Standing {
        let each = self.changes.iter().map(Change::standing);
        let gone = (self.presence == Presence::Gone).then_some(Standing::Unsettled);
        each.chain(gone).max().unwrap_or(Standing::Keeps)
    }
}

impl Comparison {
    pub(crate) fn new(before: &Version, after: &Version) -> Self {
        let (was, is) = (before.by_name(), after.by_name());
        let mut comparison = Self {
            changed: Vec::new(),
            kept: 0,
            added: Vec::new(),
            unseen: is.values().filter(|it| !it.facts.is_seen()).count(),
        };
        for (name, now) in &is {
            let earlier = was.get(name);
            let changes = changes(earlier.copied(), now, &was);
            if !changes.is_empty() {
                let presence = earlier.map_or(Presence::Added, |_| Presence::Both);
                comparison.add(name, presence, changes);
            } else if earlier.is_some() {
                comparison.kept += 1;
            } else {
                comparison.added.push((*name).to_owned());
            }
        }
        for name in was.keys().filter(|name| !is.contains_key(*name)) {
            comparison.add(name, Presence::Gone, Vec::new());
        }
        comparison.explain(&is);
        comparison
    }

    fn add(&mut self, name: &str, presence: Presence, changes: Vec<Change>) {
        self.changed.push(Changed {
            name: name.to_owned(),
            presence,
            changes,
            because: Vec::new(),
        });
    }

    /// Finds which changes may be why of others, and puts the former first.
    fn explain(&mut self, is: &BTreeMap<&str, &Function>) {
        let dearer = self.changed.iter().filter(|it| {
            let mut changes = it.changes.iter();
            changes.any(|it| it.what.is_dearer())
        });
        let dearer: BTreeSet<_> = dearer.map(|it| it.name.clone()).collect();
        for changed in &mut self.changed {
            let (Some(now), Standing::Leans | Standing::Breaks) =
                (is.get(changed.name.as_str()), changed.standing())
            else {
                continue;
            };
            let called: BTreeSet<_> = now.facts.calls().collect();
            let why = called.into_iter().filter(|it| *it != changed.name);
            let why = why.filter(|it| dearer.contains(*it));
            changed.because = why.map(str::to_owned).collect();
        }
        self.changed = callees_first(
            std::mem::take(&mut self.changed),
            |it| it.name.clone(),
            |it| it.because.iter().cloned().collect(),
        );
    }

    pub(crate) fn standing(&self) -> Standing {
        let each = self.changed.iter().map(Changed::standing);
        each.max().unwrap_or(Standing::Keeps)
    }

    /// Only what is broken fails: the rest is for a person to judge.
    pub(crate) fn outcome(&self) -> Outcome {
        match self.standing() {
            Standing::Breaks => Outcome::Broken,
            Standing::Keeps | Standing::Unsettled | Standing::Leans => Outcome::Holds,
        }
    }
}

/// What became of a function that is still there.
fn changes(
    earlier: Option<&Function>,
    now: &Function,
    was: &BTreeMap<&str, &Function>,
) -> Vec<Change> {
    let mut changes = match earlier {
        Some(earlier) => now.facts.since(&earlier.facts),
        None => now.facts.alone(),
    };
    let leanings = now.leans.iter().filter(|it| {
        let known = |earlier: &Function| {
            let mut known = earlier.leans.iter();
            known.any(|was| was.callee == it.callee && was.verdict == it.verdict)
        };
        !earlier.is_some_and(known)
    });
    changes.extend(leanings.map(|it| {
        // If the code was not looked into before, it may have been the same.
        let is_new = earlier.is_none_or(|earlier| earlier.facts.is_seen())
            || !was.contains_key(it.callee.as_str());
        let what = if is_new {
            What::Leans(it.clone())
        } else {
            What::Unsettled(Unsettled::LeantBefore(it.callee.clone()))
        };
        Change::new(Vec::new(), what)
    }));
    changes
}

#[cfg(test)]
mod tests;
