//! Recursions that say which state they are in, for the tests: `--backend driver`.

use std::collections::HashMap;
use std::process::ExitCode;

use landaulet::{Bench, Declared, Measured, Points, Suite, state};

/// The table of the paths found so far, under the state and what else is taken for part of it.
type Kept = HashMap<(u64, u64, usize), u64>;

fn fibonacci(n: u64) -> u64 {
    state(n);
    if n < 2 {
        n
    } else {
        fibonacci(n - 1) + fibonacci(n - 2)
    }
}

/// In how many ways a corner of a grid is reached. `extra` gives what the key has too much.
fn paths(at: (u64, u64), kept: &mut Kept, extra: fn(&Kept) -> usize) -> u64 {
    state(at);
    let (across, down) = at;
    if across == 0 || down == 0 {
        return 1;
    }
    let key = (across, down, extra(kept));
    if let Some(known) = kept.get(&key) {
        return *known;
    }
    let found = paths((across - 1, down), kept, extra) + paths((across, down - 1), kept, extra);
    kept.insert(key, found);
    found
}

fn grid(name: &'static str, to: u32, extra: fn(&Kept) -> usize) -> Measured {
    let declared = Declared::new(name, "1, calls: n^2, states: n^2");
    let sizes = Points::at("n", (3..=to).map(f64::from));
    Bench::new(declared, sizes, |sizes| sizes.count("n"))
        .rounds(2)
        .run(move |n| paths((*n, *n), &mut Kept::new(), extra))
}

fn main() -> ExitCode {
    let fibonacci = Bench::new(
        Declared::new("fibonacci", "1, states: n"),
        Points::at("n", (6..=18).step_by(2).map(f64::from)),
        |sizes| sizes.count("n"),
    )
    .rounds(2)
    .run(|n| fibonacci(*n));
    Suite::default()
        .with(fibonacci)
        .with(grid("kept", 12, |_| 0))
        .with(grid("wrong_key", 9, HashMap::len))
        .main()
}
