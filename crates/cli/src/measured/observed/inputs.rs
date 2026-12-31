//! Which inputs of a function its result depends on.

use std::collections::{BTreeSet, HashMap};

use landaulet_core::Sizes;

use crate::measured::seen::ObservedCall;

use super::calls::{Calls, States};

/// In how many calls a result has to agree, though an input differs, to say that the input does not
/// matter. The most frequent result does not count: it agrees by chance.
const AGREEING: usize = 8;
/// How many results have to agree so. A function that says only yes or no agrees by chance too often.
const RESULTS: usize = 2;

/// What an input that the results can do without holds in the calls for the same state.
enum Variety {
    /// Always the same, so it tells no states apart.
    Same,
    /// Different values, but too few results agree to say that it does not matter.
    Untold,
    /// Different values, and the results agree.
    Agrees,
}

/// The inputs that tell the states of a function apart.
pub(super) struct Needed {
    /// Those that do, by their places.
    pub(super) kept: BTreeSet<usize>,
    /// The others that do not hold the same in all calls.
    pub(super) without: Vec<String>,
}

/// None if the calls do not tell: a function that gives no result, or whose result depends on more
/// than can be seen.
pub(super) fn needed(on: &[(Sizes, Calls<'_>)]) -> Option<Needed> {
    let (_, largest) = on.last()?;
    let of_same_inputs = |(_, calls): &(Sizes, Calls<'_>)| calls.are_of_same_inputs_as(largest);
    if !on.iter().all(of_same_inputs) || !gives_results(largest) {
        return None;
    }
    let all: Vec<_> = on.iter().map(|(_, calls)| calls).collect();
    let mut kept = largest.inputs();
    if !all.iter().all(|calls| is_enough(calls, &kept)) {
        return None;
    }
    let left_out = without_effect(&all, largest);
    for input in &left_out {
        kept.remove(input);
    }
    // Those of which there is no telling that they do not matter are taken to.
    let states = largest.states(&kept);
    let (mut without, mut unsure) = (Vec::new(), Vec::new());
    for input in left_out {
        match variety(largest, &states, input) {
            Variety::Same => {}
            Variety::Untold => unsure.push(input),
            Variety::Agrees => without.extend(largest.name(input)),
        }
    }
    kept.extend(unsure);
    Some(Needed { kept, without })
}

/// Whether what the calls return says what they did. Where it cannot be told what a call changed, a
/// result that is always the same, or that is one of the inputs as in C's `memcpy`, does not.
fn gives_results(calls: &Calls<'_>) -> bool {
    let nothing = Some(ObservedCall::NOTHING);
    if calls.iter().all(|call| call.seen.result() == nothing) {
        return false;
    }
    if calls.iter().all(|call| call.seen.changed().is_some()) {
        return true;
    }
    let mut results = calls.iter().map(|call| call.seen.result());
    let first = results.next();
    let is_given = |input: &usize| {
        calls.iter().all(|call| {
            let held = call.seen.inputs().get(*input).copied().flatten();
            held.is_some() && held == call.seen.result()
        })
    };
    results.any(|result| Some(result) != first) && !calls.inputs().iter().any(is_given)
}

/// The inputs without which the calls for a state still give the same, on all inputs measured. Of two
/// that stand for each other, the one that holds the more different values is left out.
fn without_effect(all: &[&Calls<'_>], largest: &Calls<'_>) -> Vec<usize> {
    let mut kept = largest.inputs();
    let mut inputs: Vec<_> = kept.iter().copied().collect();
    inputs.sort_by_cached_key(|input| {
        std::cmp::Reverse(largest.states(&BTreeSet::from([*input])).count())
    });
    inputs.retain(|input| {
        kept.remove(input);
        let is_without = all.iter().all(|calls| is_enough(calls, &kept));
        if !is_without {
            kept.insert(*input);
        }
        is_without
    });
    inputs
}

/// Whether all calls for a state gave the same.
fn is_enough(calls: &Calls<'_>, kept: &BTreeSet<usize>) -> bool {
    let states = calls.states(kept);
    let mut results = HashMap::new();
    calls.iter().zip(states.iter()).all(|(call, state)| {
        let result = call.seen.result();
        let known = results.insert(state, result);
        known.is_none_or(|known| known.is_some() && known == result)
    })
}

fn variety(calls: &Calls<'_>, states: &States, input: usize) -> Variety {
    let mut first = HashMap::new();
    let mut agreeing: HashMap<_, usize> = HashMap::new();
    for (call, state) in calls.iter().zip(states.iter()) {
        let held = call.seen.inputs().get(input).copied().flatten();
        let first = *first.entry(state).or_insert(held);
        if held.is_none() || first != held {
            count(&mut agreeing, call.seen.result());
        }
    }
    if agreeing.is_empty() {
        return Variety::Same;
    }
    let mut often = HashMap::new();
    for call in calls.iter() {
        count(&mut often, call.seen.result());
    }
    let usual = often
        .into_iter()
        .max_by_key(|(result, count)| (*count, *result));
    if let Some((usual, _)) = usual {
        agreeing.remove(&usual);
    }
    if agreeing.len() >= RESULTS && agreeing.values().sum::<usize>() >= AGREEING {
        Variety::Agrees
    } else {
        Variety::Untold
    }
}

fn count(often: &mut HashMap<Option<u32>, usize>, result: Option<u32>) {
    let count = often.entry(result).or_default();
    *count = count.saturating_add(1);
}
