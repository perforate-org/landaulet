//! Which calls of a recursion led to a result.

use std::collections::HashMap;

use crate::measured::seen::ObservedCall;

use super::calls::Calls;

/// How often what is said of a result has to hold.
const MOSTLY: f64 = 0.9;

/// How many calls led to a result, themselves or by a call within. None if that cannot be told.
pub(super) fn live(calls: &Calls<'_>) -> Option<usize> {
    if !calls.is_recursive() {
        return None;
    }
    let nothing = Some(ObservedCall::NOTHING);
    if calls.iter().all(|call| call.seen.result() == nothing) {
        // What they found is in what they changed.
        let changed: Option<Vec<_>> = calls.iter().map(|call| call.seen.changed()).collect();
        return Some(changed?.into_iter().filter(|changed| *changed).count());
    }
    let in_vain = in_vain(calls)?;
    let led = calls
        .iter()
        .filter(|call| call.seen.result() != Some(in_vain));
    Some(led.count())
}

/// The calls within one.
#[derive(Clone, Copy)]
enum Within {
    None,
    /// All gave this.
    Same(Option<u32>),
    Different,
}

/// The result of a call that found nothing: the one that a call gives where all the calls within it
/// did, and only there.
fn in_vain(calls: &Calls<'_>) -> Option<u32> {
    let mut parents = 0.0;
    let mut tallies: HashMap<_, Tally> = HashMap::new();
    for (call, within) in calls.iter().zip(within_each(calls)) {
        let result = call.seen.result();
        let own = tallies.entry(result).or_default();
        own.calls += 1.0;
        if matches!(within, Within::None) {
            continue;
        }
        parents += 1.0;
        own.parents += 1.0;
        if let Within::Same(same) = within {
            let of_same = tallies.entry(same).or_default();
            of_same.alike += 1.0;
            of_same.alike_and_own += if same == result { 1.0 } else { 0.0 };
        }
    }
    let found = tallies
        .into_iter()
        .filter(|(_, tally)| tally.is_in_vain(parents))
        .filter_map(|(result, tally)| Some((result?, tally.calls)));
    let most = found.max_by(|(a, often), (b, other)| often.total_cmp(other).then(a.cmp(b)));
    most.map(|(result, _)| result)
}

/// What the calls right within each gave.
fn within_each(calls: &Calls<'_>) -> Vec<Within> {
    let mut within = vec![Within::None; calls.count()];
    for call in calls.iter() {
        if let Some(parent) = call.parent.and_then(|parent| within.get_mut(parent)) {
            *parent = parent.and(call.seen.result());
        }
    }
    within
}

impl Within {
    fn and(self, result: Option<u32>) -> Self {
        match self {
            Self::None => Self::Same(result),
            Self::Same(same) if same == result => self,
            Self::Same(_) | Self::Different => Self::Different,
        }
    }
}

/// The calls that have to do with one result.
#[derive(Default)]
struct Tally {
    /// Those that gave it.
    calls: f64,
    /// Those of them with calls within.
    parents: f64,
    /// Those within which all calls gave it.
    alike: f64,
    /// Those of them that gave it themselves.
    alike_and_own: f64,
}

impl Tally {
    /// Given how many calls have calls within.
    fn is_in_vain(&self, parents: f64) -> bool {
        let others = parents - self.alike;
        let others_and_own = self.parents - self.alike_and_own;
        self.alike >= 2.0
            && others >= 1.0
            && self.alike_and_own >= MOSTLY * self.alike
            && others - others_and_own >= MOSTLY * others
    }
}
