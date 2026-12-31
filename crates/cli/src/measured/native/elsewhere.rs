//! Where a compiled program cannot be watched: nothing is ever seen.

use std::collections::{BTreeMap, BTreeSet};

use crate::measured::seen::Observed;

pub(crate) const MOST_CALLS: usize = 0;
pub(crate) const MOST_OF_ONE: usize = 0;

/// There is none.
pub(crate) enum Program {}

/// There is none.
pub(crate) struct Watched<'a> {
    program: &'a Program,
}

impl Program {
    pub(crate) fn open(_: &str, _: &[String]) -> Option<Self> {
        None
    }

    pub(crate) fn watch(&self, _: &BTreeSet<String>) -> Option<Watched<'_>> {
        match *self {}
    }
}

impl Watched<'_> {
    pub(crate) fn names(&self) -> BTreeMap<String, String> {
        match *self.program {}
    }

    pub(crate) fn symbols(&self) -> BTreeSet<String> {
        match *self.program {}
    }

    pub(crate) fn observe(&self, _: &[String], _: &BTreeMap<String, f64>) -> Option<Observed> {
        match *self.program {}
    }
}
