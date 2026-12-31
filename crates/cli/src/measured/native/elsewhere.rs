//! Where a compiled program cannot be watched: nothing is ever seen.

use std::collections::{BTreeMap, BTreeSet};

use landaulet_protocol::{Patch, Values};

use crate::measured::seen::Observed;

pub(crate) const MOST_CALLS: usize = 0;
pub(crate) const MOST_OF_ONE: usize = 0;

/// There is none.
pub(crate) enum Program {}

/// There is none.
pub(crate) struct Watched<'a> {
    program: &'a Program,
}

/// There is none.
pub(crate) struct Shown<'a> {
    program: &'a Program,
}

/// There is none.
pub(crate) struct Sequence {
    pub(crate) name: String,
}

impl Sequence {
    pub(crate) fn values(&self) -> Option<Values> {
        None
    }

    pub(crate) fn patches(&self, _: &Values) -> Option<Vec<Patch>> {
        None
    }
}

impl Shown<'_> {
    pub(crate) fn sequences(&self, _: &[String]) -> Option<Vec<Sequence>> {
        match *self.program {}
    }
}

impl Program {
    pub(crate) fn shown(&self, _: &str) -> Option<Shown<'_>> {
        match *self {}
    }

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
