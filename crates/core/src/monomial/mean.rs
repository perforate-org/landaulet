//! Whether some mean of two terms grows at least as fast as a third.

use std::cmp::Ordering;

use super::Power;

/// How fast three terms grow with one size.
pub(super) struct Growing {
    pub(super) term: Power,
    pub(super) one: Power,
    pub(super) other: Power,
}

/// How much of a mean is the first of two terms: a fraction from 0 to 1.
#[derive(Clone, Copy)]
struct Share {
    part: u64,
    of: u64,
}

/// Whether there is one share with which the mean `one^share * other^(1 - share)` grows at least as
/// fast as the term in every size.
pub(super) fn reaches(sizes: &[Growing]) -> bool {
    let mut shares = vec![Share { part: 0, of: 1 }, Share { part: 1, of: 1 }];
    shares.extend(sizes.iter().flat_map(Growing::turns));
    shares.sort_by(Share::compare);
    // In which sizes a mean grows fast enough changes only at these shares, so one between each two
    // stands for all.
    let next = shares.iter().skip(1);
    let between = shares.iter().zip(next).map(|(low, high)| low.between(high));
    let mut all = shares.iter().copied().chain(between);
    all.any(|share| sizes.iter().all(|size| size.holds(share)))
}

impl Growing {
    /// The shares at which the mean has the same exponential rate, powers, or logarithms as the
    /// term.
    fn turns(&self) -> impl Iterator<Item = Share> {
        let exps = Share::turn(self.term.exp, self.one.exp, self.other.exp);
        let halves = Share::turn(self.term.halves, self.one.halves, self.other.halves);
        let logs = Share::turn(self.term.logs, self.one.logs, self.other.logs);
        exps.into_iter().chain(halves).chain(logs)
    }

    fn holds(&self, share: Share) -> bool {
        let mean = |of: fn(Power) -> u32| {
            let one = product(share.part, of(self.one));
            let other = product(share.of.saturating_sub(share.part), of(self.other));
            one.saturating_add(other)
        };
        let term = |of: fn(Power) -> u32| product(share.of, of(self.term));
        let exps = mean(|power| power.exp).cmp(&term(|power| power.exp));
        let powers = mean(|power| power.halves).cmp(&term(|power| power.halves));
        let logs = mean(|power| power.logs).cmp(&term(|power| power.logs));
        exps.then(powers).then(logs).is_ge()
    }
}

impl Share {
    /// Where a mean of `one` and `other` is `term`. None if it is nowhere, or everywhere.
    fn turn(term: u32, one: u32, other: u32) -> Option<Self> {
        let within = one.min(other) <= term && term <= one.max(other);
        (within && one != other).then(|| Self {
            part: term.abs_diff(other).into(),
            of: one.abs_diff(other).into(),
        })
    }

    fn compare(&self, other: &Self) -> Ordering {
        let across = |one: &Self, other: &Self| u128::from(one.part) * u128::from(other.of);
        across(self, other).cmp(&across(other, self))
    }

    /// A share between the two.
    fn between(&self, other: &Self) -> Self {
        Self {
            part: self.part.saturating_add(other.part),
            of: self.of.saturating_add(other.of),
        }
    }
}

fn product(share: u64, exponent: u32) -> u128 {
    u128::from(share) * u128::from(exponent)
}
