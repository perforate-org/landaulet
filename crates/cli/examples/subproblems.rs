//! Recursions that say which state they are in, for the tests: `--backend driver`.
//!
//! Those below the table only say how a state is solved by others. [`Table::solve`] says which
//! state it is, so that another way to tell can be tried on the same recursions.

use std::collections::HashMap;
use std::process::ExitCode;

use landaulet::{Bench, Declared, Measured, Points, Suite, record, state};

type State = (u64, u64);

/// How a state is solved, given the results of others.
type Solve = fn(State, &mut Table) -> u64;

/// What a result is kept under.
#[derive(Clone, Copy)]
enum Key {
    /// Nothing is kept.
    Nothing,
    State,
    /// The key has how deep the recursion is, which does not change the result.
    AndDepth,
    /// The key has how many results are kept, so that it is never found again.
    AndKept,
    /// Under the state, but all are thrown away once there are so many.
    AtMost(usize),
}

/// The results found so far.
struct Table {
    key: Key,
    depth: usize,
    kept: HashMap<(State, usize), u64>,
}

impl Table {
    fn new(key: Key) -> Self {
        let kept = HashMap::new();
        Self {
            key,
            depth: 0,
            kept,
        }
    }

    fn solve(&mut self, at: State, solve: Solve) -> u64 {
        state(at);
        let extra = match self.key {
            Key::Nothing | Key::State | Key::AtMost(_) => 0,
            Key::AndDepth => self.depth,
            Key::AndKept => self.kept.len(),
        };
        if let Some(known) = self.kept.get(&(at, extra)) {
            return *known;
        }
        // What `solved` has to find out by itself, but for states that ask for no other.
        record("worked", 1);
        self.depth += 1;
        let found = solve(at, self);
        self.depth -= 1;
        match self.key {
            Key::Nothing => return found,
            Key::AtMost(most) if self.kept.len() >= most => self.kept.clear(),
            Key::State | Key::AndDepth | Key::AndKept | Key::AtMost(_) => {}
        }
        self.kept.insert((at, extra), found);
        found
    }
}

fn fibonacci((n, _): State, table: &mut Table) -> u64 {
    if n < 2 {
        n
    } else {
        table.solve((n - 1, 0), fibonacci) + table.solve((n - 2, 0), fibonacci)
    }
}

/// In how many ways a corner of a grid is reached.
fn paths((across, down): State, table: &mut Table) -> u64 {
    if across == 0 || down == 0 {
        1
    } else {
        table.solve((across - 1, down), paths) + table.solve((across, down - 1), paths)
    }
}

/// How many edits make the first letters of one text those of another.
fn edits((one, other): State, table: &mut Table) -> u64 {
    if one == 0 || other == 0 {
        return one + other;
    }
    let differ = u64::from(one * 7 % 3 != other * 5 % 3);
    let changed = table.solve((one - 1, other - 1), edits) + differ;
    let removed = table.solve((one - 1, other), edits) + 1;
    let added = table.solve((one, other - 1), edits) + 1;
    changed.min(removed).min(added)
}

/// What a rod is worth, cut in the best way: each state asks for all the shorter ones.
fn rods((length, _): State, table: &mut Table) -> u64 {
    let worth = |cut: u64| cut * 3 - cut / 4;
    let cuts = (1..=length).map(|cut| worth(cut) + table.solve((length - cut, 0), rods));
    cuts.max().unwrap_or(0)
}

/// The least it costs to multiply the matrices of a chain, from one up to another.
fn chain((from, to): State, table: &mut Table) -> u64 {
    let side = |at: u64| at * 7 % 5 + 1;
    let splits = (from..to).map(|at| {
        let halves = table.solve((from, at), chain) + table.solve((at + 1, to), chain);
        halves + side(from) * side(at + 1) * side(to + 1)
    });
    splits.min().unwrap_or(0)
}

/// How deep the nodes of a heap are together.
fn depths((n, _): State, table: &mut Table) -> u64 {
    (1..=n).map(|node| table.solve((node, 1), depth)).sum()
}

fn depth((node, _): State, table: &mut Table) -> u64 {
    if node <= 1 {
        0
    } else {
        table.solve((node / 2, 1), depth) + 1
    }
}

/// The same, three times over.
fn thrice(at: State, table: &mut Table) -> u64 {
    let again = (0..3).map(|_| Table::new(table.key).solve(at, fibonacci));
    again.sum()
}

fn bench(
    declared: Declared,
    sizes: impl IntoIterator<Item = u32>,
    start: fn(u64) -> State,
    (key, solve): (Key, Solve),
) -> Measured {
    let sizes = Points::at("n", sizes.into_iter().map(f64::from));
    Bench::new(declared, sizes, |sizes| sizes.count("n"))
        .rounds(2)
        .run(move |n| Table::new(key).solve(start(*n), solve))
}

/// Recursions over a number.
fn lines() -> [Measured; 8] {
    let line = |name, sizes: &[u32], how| {
        let declared = Declared::new(name, "1");
        bench(declared, sizes.iter().copied(), |n| (n, 0), how)
    };
    let [few, even] = [[6, 8, 10, 12, 14, 16, 18], [8, 16, 24, 32, 40, 48, 56]];
    let doubled = [8, 16, 32, 64, 128, 256, 512];
    let declared = Declared::new("fibonacci", "1, states: n");
    [
        bench(declared, few, |n| (n, 0), (Key::Nothing, fibonacci)),
        line("fibonacci_kept", &even, (Key::State, fibonacci)),
        line("fibonacci_thrice", &even, (Key::State, thrice)),
        line("depths", &doubled, (Key::Nothing, depths)),
        line("depths_kept", &doubled, (Key::State, depths)),
        line("rods", &[4, 5, 6, 7, 8, 9, 10], (Key::Nothing, rods)),
        line("rods_kept", &even, (Key::State, rods)),
        line("rods_forgotten", &few, (Key::AtMost(8), rods)),
    ]
}

/// Recursions over two.
fn squares() -> [Measured; 8] {
    let grid = |name, to: u32, key| {
        let declared = Declared::new(name, "1, calls: n^2, states: n^2");
        bench(declared, 3..=to, |n| (n, n), (key, paths))
    };
    let square = |name, to: u32, how| bench(Declared::new(name, "1"), 2..=to, |n| (n, n), how);
    let chained = |name, to: u32, key| {
        let declared = Declared::new(name, "1");
        bench(declared, 3..=to, |n| (1, n), (key, chain))
    };
    [
        grid("kept", 12, Key::State),
        grid("wrong_key", 9, Key::AndKept),
        square("edits", 8, (Key::Nothing, edits)),
        square("edits_kept", 16, (Key::State, edits)),
        square("edits_by_depth", 16, (Key::AndDepth, edits)),
        square("edits_forgotten", 9, (Key::AtMost(16), edits)),
        chained("chain", 11, Key::Nothing),
        chained("chain_kept", 16, Key::State),
    ]
}

fn main() -> ExitCode {
    let all = lines().into_iter().chain(squares());
    all.fold(Suite::default(), Suite::with).main()
}
