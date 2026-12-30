//! Searches that say which nodes they get to and which led to a result, for the tests:
//! `--backend driver`.

use std::process::ExitCode;

use landaulet::{Bench, Declared, Measured, Points, Suite, node, useful};

/// Which of the choices left are gone into.
type Bound = fn(left: i64, sizes: &[i64]) -> bool;

/// Looks for the sizes, each at most once, that add up to `left`.
fn fill(left: i64, sizes: &[i64], bound: Bound) {
    let _node = node();
    match sizes.split_first() {
        None if left == 0 => useful(),
        Some((size, rest)) if bound(left, sizes) => {
            fill(left - size, rest, bound);
            fill(left, rest, bound);
        }
        None | Some(_) => {}
    }
}

/// Fills one less than half of `n` sizes, each twice the next: there is one way. `extra` is added
/// to what is to be filled.
fn filling(declared: Declared, extra: i64, bound: Bound) -> Measured {
    let sizes = Points::at("n", (4..=14).step_by(2).map(f64::from));
    Bench::new(declared, sizes, |sizes| {
        let count = sizes.count("n");
        (0..count).rev().map(|at| 1 << at).collect::<Vec<i64>>()
    })
    .rounds(2)
    .run(move |sizes| fill(sizes.iter().sum::<i64>() / 2 + extra, sizes, bound))
}

fn main() -> ExitCode {
    let everything: Bound = |_, _| true;
    let could_fit: Bound = |left, sizes| 0 <= left && left <= sizes.iter().sum();
    Suite::default()
        .with(filling(Declared::new("everything", "1"), 0, everything))
        .with(filling(Declared::new("could_fit", "1"), 0, could_fit))
        .with(filling(Declared::new("too_much", "1"), 1 << 40, everything))
        .main()
}
