//! Which functions come before which.

use std::collections::BTreeSet;

/// The functions in an order in which each comes after those it calls. `name` tells the name of one
/// and `calls` those that it calls. Functions that call each other come in any order.
pub(crate) fn callees_first<T>(
    functions: Vec<T>,
    name: impl Fn(&T) -> String,
    calls: impl Fn(&T) -> BTreeSet<String>,
) -> Vec<T> {
    let mut waiting = functions;
    let mut sorted = Vec::new();
    while !waiting.is_empty() {
        let names: BTreeSet<_> = waiting.iter().map(&name).collect();
        let ready = |function: &T| {
            let own = name(function);
            calls(function)
                .iter()
                .all(|it| *it == own || !names.contains(it))
        };
        let (next, rest): (Vec<_>, Vec<_>) = waiting.into_iter().partition(ready);
        let stuck = next.is_empty();
        sorted.extend(next);
        waiting = rest;
        if stuck {
            sorted.append(&mut waiting);
        }
    }
    sorted
}
