//! All that is known of a function after it was measured. It is written down, so that what a later
//! version of it does can be set against it.

use std::collections::BTreeSet;

use landaulet_core::{Declaration, Order};
use serde::{Deserialize, Serialize};

use super::ceiling::Ceiling;
use super::change::{Change, What};
use super::fact::Fact;

/// What is known of a function.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) struct Facts {
    sizes: Vec<String>,
    each: Vec<Fact>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    limits: Vec<Ceiling>,
    /// The functions that its declaration names.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    names: BTreeSet<String>,
    /// The declared functions that its code leads to. None if its code was not looked into.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    leads_to: Option<BTreeSet<String>>,
}

impl Facts {
    pub(crate) fn new(
        declaration: &Declaration,
        each: Vec<Fact>,
        limits: Vec<Ceiling>,
        leads_to: Option<BTreeSet<String>>,
    ) -> Self {
        Self {
            sizes: declaration.sizes().to_vec(),
            each,
            limits,
            names: declaration.calls().map(str::to_owned).collect(),
            leads_to,
        }
    }

    /// How a call is measured to grow: at worst if that was measured, and else on average.
    pub(super) fn measured(&self) -> Vec<Order> {
        let of = |is: fn(&Fact) -> bool| self.each.iter().find(|it| is(it)).map(Fact::measured);
        let worst = of(Fact::is_worst).filter(|orders| !orders.is_empty());
        worst.or_else(|| of(Fact::is_mean)).unwrap_or_default()
    }

    /// The functions that it is known to call.
    pub(super) fn calls(&self) -> impl Iterator<Item = &str> {
        let names = self.names.iter().chain(self.leads_to.iter().flatten());
        names.map(String::as_str)
    }

    /// Whether its code was looked into.
    pub(super) fn is_seen(&self) -> bool {
        self.leads_to.is_some()
    }

    /// What there is to say of it if it was not there before.
    pub(super) fn alone(&self) -> Vec<Change> {
        let each = self.each.iter().filter_map(Fact::alone);
        together(each, Ceiling::changes(&[], &self.limits))
    }

    /// What became of it since it was `was`.
    pub(super) fn since(&self, was: &Self) -> Vec<Change> {
        let known = |sizes: &str| self.sizes.iter().any(|it| it == sizes);
        let sizes = was.sizes.iter().map(String::as_str);
        let sizes: BTreeSet<_> = sizes.filter(|it| known(it)).collect();
        let kept = was.each.iter().flat_map(|was| {
            let now = self.each.iter().find(|now| now.is_like(was));
            match now {
                Some(now) => now.since(was, &sizes),
                None => Vec::from_iter(was.gone()),
            }
        });
        let is_added = |now: &&Fact| was.each.iter().all(|was| !was.is_like(now));
        let added = self.each.iter().filter(is_added);
        together(
            kept.chain(added.filter_map(Fact::alone)),
            Ceiling::changes(&was.limits, &self.limits),
        )
    }
}

/// The same is often so of several costs, as where the worst grows as the average does.
fn together(each: impl Iterator<Item = Change>, others: Vec<What>) -> Vec<Change> {
    let mut changes: Vec<Change> = Vec::new();
    for one in each {
        if !changes.iter_mut().any(|change| change.takes(&one)) {
            changes.push(one);
        }
    }
    let others = others.into_iter();
    changes.extend(others.map(|what| Change::new(Vec::new(), what)));
    changes
}
