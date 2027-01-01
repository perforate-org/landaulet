//! Where a compiled program cannot be watched: nothing is ever seen.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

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

/// What an instruction does that matters here.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Kind {
    Call,
    Division,
}

/// Which numbers may be put into a sequence.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[expect(dead_code, reason = "there are no sequences here")]
pub(crate) enum Domain {
    All(i128, i128),
    Held,
}

/// A line of a program's text.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Line {
    pub(crate) file: String,
    pub(crate) number: u32,
    pub(crate) by: By,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[expect(dead_code, reason = "no lines are found here")]
pub(crate) enum By {
    Itself,
    Called,
}

/// There is no telling.
pub(crate) fn start_of(_: u32, _: &Path) -> Option<u64> {
    None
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

    pub(crate) fn len(&self) -> usize {
        0
    }

    pub(crate) fn numbers(&self) -> Option<(Vec<i128>, Domain)> {
        None
    }

    pub(crate) fn holding(&self, _: &[i128]) -> Option<Vec<Patch>> {
        None
    }
}

impl Shown<'_> {
    pub(crate) fn sequences(&self, _: &[String]) -> Option<Vec<Sequence>> {
        match *self.program {}
    }

    pub(crate) fn numbers(&self, _: &str) -> Option<Vec<Sequence>> {
        match *self.program {}
    }

    pub(crate) fn divided(
        &self,
        _: &str,
        _: &BTreeSet<u64>,
        _: &BTreeSet<u64>,
        _: usize,
    ) -> Option<Vec<(u64, u64)>> {
        match *self.program {}
    }

    pub(crate) fn given_as(&self, _: &str, _: &BTreeSet<String>, _: &str) -> Option<Vec<usize>> {
        match *self.program {}
    }
}

impl Program {
    pub(crate) fn shown(&self, _: &str) -> Option<Shown<'_>> {
        match *self {}
    }

    pub(crate) fn starts(&self, _: &str) -> Option<BTreeSet<u64>> {
        match *self {}
    }

    pub(crate) fn lines(&self, _: &[&[u64]]) -> Vec<Option<Line>> {
        match *self {}
    }

    pub(crate) fn kind(&self, _: u64) -> Option<Kind> {
        match *self {}
    }

    pub(crate) fn constants(&self, _: &BTreeSet<u64>) -> BTreeSet<u64> {
        match *self {}
    }

    pub(crate) fn holds(&self, _: u64) -> bool {
        match *self {}
    }

    pub(crate) fn moved(&self, _: u64) -> u64 {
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
