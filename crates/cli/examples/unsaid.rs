//! Recursions that say nothing of what they do: landaulet finds out what they solve again and what
//! they search in vain.
//!
//! ```sh
//! cargo landaulet measure --package landaulet-cli --example unsaid
//! ```

use std::collections::HashMap;
use std::process::ExitCode;

use landaulet::{Bench, Declared, Points, Suite};

fn fibonacci(n: u64) -> u64 {
    if n < 2 {
        return n;
    }
    fibonacci(n - 1) + fibonacci(n - 2)
}

/// The fewest letters to change, add or leave out to get from one word to the other.
fn distance(from: &[u8], to: &[u8]) -> usize {
    let ([first, rest_of_from @ ..], [other, rest_of_to @ ..]) = (from, to) else {
        return from.len() + to.len();
    };
    let changed = distance(rest_of_from, rest_of_to) + usize::from(first != other);
    let left_out = distance(rest_of_from, to) + 1;
    changed.min(left_out).min(distance(from, rest_of_to) + 1)
}

/// The most that a rod sells for, cut up, given what each length does.
fn cut(prices: &[u64], left: usize, kept: &mut HashMap<usize, u64>) -> u64 {
    if let Some(known) = kept.get(&left) {
        return *known;
    }
    let each = prices.iter().take(left).enumerate();
    let each = each.map(|(at, price)| price + cut(prices, left - at - 1, kept));
    let best = each.max().unwrap_or_default();
    kept.insert(left, best);
    best
}

/// The same, but the cuts so far are part of what a result is kept under.
fn cut_with_a_wrong_key(
    prices: &[u64],
    left: usize,
    cuts: &mut Vec<usize>,
    kept: &mut HashMap<(usize, Vec<usize>), u64>,
) -> u64 {
    if let Some(known) = kept.get(&(left, cuts.clone())) {
        return *known;
    }
    let mut best = 0;
    for (at, price) in prices.iter().take(left).enumerate() {
        cuts.push(at);
        best = best.max(price + cut_with_a_wrong_key(prices, left - at - 1, cuts, kept));
        cuts.pop();
    }
    kept.insert((left, cuts.clone()), best);
    best
}

/// Whether some of the steps add up to `left`, found by trying all.
fn reach(steps: &[u32], left: i64) -> bool {
    let Some((first, rest)) = steps.split_first() else {
        return left == 0;
    };
    reach(rest, left - i64::from(*first)) || reach(rest, left)
}

/// All ways to put a queen in each row so that none can take another.
fn queens(size: usize, columns: &mut Vec<usize>, found: &mut Vec<Vec<usize>>) {
    let row = columns.len();
    if row == size {
        found.push(columns.clone());
        return;
    }
    for column in 0..size {
        let mut others = columns.iter().rev().zip(1..);
        if others.all(|(other, apart)| *other != column && other.abs_diff(column) != apart) {
            columns.push(column);
            queens(size, columns, found);
            columns.pop();
        }
    }
}

fn prices(count: usize) -> Vec<u64> {
    let some = (1..).step_by(31).map(|price| price * price % 101);
    some.take(count).collect()
}

/// One on each size, of the least to the most in steps.
fn on<I: 'static>(
    declared: Declared,
    sizes: (u32, u32, usize),
    ready: impl Fn(usize) -> I + 'static,
) -> Bench<I> {
    let (least, most, step) = sizes;
    let sizes = Points::at("n", (least..=most).step_by(step).map(f64::from));
    Bench::new(declared, sizes, move |sizes| {
        ready(usize::try_from(sizes.count("n")).unwrap_or_default())
    })
    .rounds(1)
}

/// Two words that have nothing in common.
fn words(count: usize) -> (Vec<u8>, Vec<u8>) {
    let of = |first: u8| (first..).step_by(2).take(count).collect();
    (of(b'a'), of(b'b'))
}

fn main() -> ExitCode {
    let small = (4, 11, 1);
    let index = |n| u64::try_from(n).unwrap_or_default();
    Suite::default()
        .with(on(Declared::new("fibonacci", "1.618^n"), (6, 18, 2), index).run(|n| fibonacci(*n)))
        .with(
            on(Declared::new("distance", "5.83^n"), (2, 6, 1), words)
                .run(|(from, to)| distance(from, to)),
        )
        .with(
            on(Declared::new("cut", "n^2"), (4, 24, 2), prices)
                .run(|prices| cut(prices, prices.len(), &mut HashMap::new())),
        )
        .with(
            on(
                Declared::new("cut_with_a_wrong_key", "n * 2^n"),
                small,
                prices,
            )
            .run(|prices| {
                cut_with_a_wrong_key(prices, prices.len(), &mut Vec::new(), &mut HashMap::new())
            }),
        )
        .with(
            // Only the last step fits.
            on(Declared::new("reach", "2^n"), (4, 12, 1), |count| {
                let mut steps = vec![2; count];
                steps.extend([1]);
                steps
            })
            .run(|steps| reach(steps, 1)),
        )
        .with(
            on(Declared::new("queens", "3^n"), (4, 8, 1), |size| size).run(|size| {
                let mut found = Vec::new();
                queens(*size, &mut Vec::new(), &mut found);
                found
            }),
        )
        .main()
}
