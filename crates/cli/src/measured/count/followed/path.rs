//! What a function did, instruction by instruction.

use std::collections::{BTreeMap, BTreeSet};
use std::hash::{DefaultHasher, Hash, Hasher};

use crate::measured::native::Kind;

/// The instructions that ran from one place to another.
#[derive(Clone, Debug, Default)]
pub(crate) struct Path(Vec<Step>);

/// An instruction that ran.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
struct Step {
    /// Where it is, as the program says itself.
    at: u64,
    /// Where the one behind it is.
    next: u64,
    /// Stands for the places in memory that it read or wrote.
    places: u64,
}

/// What of an instruction whoever watches the processor may find out.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(crate) enum Shows {
    /// Which one comes after it.
    Way,
    /// Where in memory it reads or writes.
    Place,
    /// What it divides: that takes longer for some numbers than for others.
    Division,
}

/// Where two paths differ.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(crate) struct Difference {
    pub(crate) shows: Shows,
    /// The address of the instruction, and those of the calls that it was made in, the last first.
    pub(crate) within: Vec<u64>,
}

impl Path {
    /// How many instructions there are.
    pub(crate) fn len(&self) -> usize {
        self.0.len()
    }

    /// Adds an instruction at an address, so many bytes long.
    pub(crate) fn run(&mut self, at: u64, long: u64) {
        self.0.push(Step {
            at,
            next: at.wrapping_add(long),
            places: 0,
        });
    }

    /// Adds something that the last instruction read or wrote.
    pub(crate) fn touch(&mut self, place: impl Hash) {
        if let Some(last) = self.0.last_mut() {
            let mut hasher = DefaultHasher::new();
            (last.places, place).hash(&mut hasher);
            last.places = hasher.finish();
        }
    }

    /// The same without those instructions that are not meant, and without the places.
    pub(crate) fn way(&self, is_meant: impl Fn(u64) -> bool) -> Self {
        let steps = self.0.iter().filter(|step| is_meant(step.at));
        Self(steps.map(|step| Step { places: 0, ..*step }).collect())
    }

    /// Where the instructions that ran are.
    pub(crate) fn addresses(&self) -> BTreeSet<u64> {
        self.0.iter().map(|step| step.at).collect()
    }

    /// Stands for all that it did.
    pub(crate) fn digest(&self) -> u64 {
        let mut hasher = DefaultHasher::new();
        self.0.hash(&mut hasher);
        hasher.finish()
    }

    /// Where another differs from it, up to where that goes another way: the first time for each
    /// instruction, each with how many ran before.
    pub(crate) fn differences(
        &self,
        other: &Self,
        kinds: &BTreeMap<u64, Kind>,
    ) -> Vec<(usize, Difference)> {
        let mut seen = BTreeSet::new();
        let mut found = Vec::new();
        for (at, (one, two)) in self.0.iter().zip(&other.0).enumerate() {
            if one.at != two.at {
                // The one before sent them there.
                found.extend(at.checked_sub(1).map(|at| (at, Shows::Way)));
                break;
            }
            if one.places != two.places && seen.insert(one.at) {
                found.push((at, Shows::Place));
            }
        }
        let of = |(at, shows)| {
            let within = self.within(at, kinds);
            (at, Difference { shows, within })
        };
        found.into_iter().map(of).collect()
    }

    /// Where an instruction first ran, and the calls that it was made in.
    pub(crate) fn first(&self, address: u64, kinds: &BTreeMap<u64, Kind>) -> Option<Vec<u64>> {
        let at = self.0.iter().position(|step| step.at == address)?;
        Some(self.within(at, kinds))
    }

    /// Where a step is, and the calls that it was made in.
    fn within(&self, at: usize, kinds: &BTreeMap<u64, Kind>) -> Vec<u64> {
        // Each with where it goes on.
        let mut calls: Vec<Step> = Vec::new();
        for step in self.0.iter().take(at.saturating_add(1)) {
            // What is called may be code of which the kinds are not known, so its return is seen here.
            if let Some(back) = calls.iter().rposition(|call| call.next == step.at) {
                calls.truncate(back);
            }
            if kinds.get(&step.at) == Some(&Kind::Call) {
                calls.push(*step);
            }
        }
        let own = self.0.get(at).map(|step| step.at);
        let calls = calls.iter().rev().map(|call| call.at);
        let calls = calls.filter(|call| Some(*call) != own);
        own.into_iter().chain(calls).collect()
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use super::{Difference, Kind, Path, Shows};

    fn path(steps: &[(u64, u64)]) -> Path {
        let mut path = Path::default();
        for (at, place) in steps {
            path.run(*at, 1);
            path.touch(place);
        }
        path
    }

    #[test]
    fn what_differs_is_told_with_the_calls_around() {
        let kinds = BTreeMap::from([(1, Kind::Call), (10, Kind::Call)]);
        let usual = path(&[(1, 0), (10, 0), (20, 0), (11, 0), (12, 0), (2, 0)]);
        let same = |at, shows, within: &[u64]| {
            let within = within.to_vec();
            (at, Difference { shows, within })
        };
        let other = path(&[(1, 0), (10, 0), (20, 7), (11, 0), (13, 0), (2, 0)]);
        assert_eq!(
            usual.differences(&other, &kinds),
            [
                same(2, Shows::Place, &[20, 10, 1]),
                same(3, Shows::Way, &[11, 1])
            ]
        );
        assert_eq!(usual.differences(&usual, &kinds), []);
        assert_ne!(usual.digest(), other.digest());
        assert_eq!(usual.first(2, &kinds), Some(vec![2]));
    }
}
