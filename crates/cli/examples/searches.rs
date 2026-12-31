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

/// Whether what was chosen so far leads to the result.
#[derive(Clone, Copy)]
enum Way {
    Right,
    Wrong,
}

/// Reads `left` digits, of which only the first of four fits: the others are left at once.
fn digits(left: u64, way: Way) {
    let _node = node();
    match (way, left) {
        (Way::Wrong, _) => {}
        (Way::Right, 0) => useful(),
        (Way::Right, _) => {
            digits(left - 1, Way::Right);
            (1..4).for_each(|_| digits(left - 1, Way::Wrong));
        }
    }
}

/// Goes the right way and a wrong one at each step, and sees only at the end which it was.
fn stray(left: u64, way: Way) {
    let _node = node();
    match (way, left) {
        (Way::Right, 0) => useful(),
        (Way::Wrong, 0) => {}
        (Way::Right, _) => {
            stray(left - 1, Way::Right);
            stray(left - 1, Way::Wrong);
        }
        (Way::Wrong, _) => stray(left - 1, Way::Wrong),
    }
}

fn walking(name: &'static str, walk: fn(u64, Way)) -> Measured {
    let sizes = Points::at("n", (4..=28).step_by(4).map(f64::from));
    Bench::new(Declared::new(name, "1"), sizes, |sizes| sizes.count("n"))
        .rounds(2)
        .run(move |left| walk(*left, Way::Right))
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
    let not_too_much: Bound = |left, _| 0 <= left;
    let could_fit: Bound = |left, sizes| 0 <= left && left <= sizes.iter().sum();
    Suite::default()
        .with(filling(Declared::new("everything", "1"), 0, everything))
        .with(filling(Declared::new("not_too_much", "1"), 0, not_too_much))
        .with(filling(Declared::new("could_fit", "1"), 0, could_fit))
        .with(filling(Declared::new("too_much", "1"), 1 << 40, everything))
        .with(walking("digits", digits))
        .with(walking("stray", stray))
        .main()
}
