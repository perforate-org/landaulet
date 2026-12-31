//! Functions that are given the same data in many calls: landaulet finds out which of them go
//! through all of it each time.
//!
//! ```sh
//! cargo landaulet measure --package landaulet-cli --example scans
//! ```

use std::hint::black_box;
use std::process::ExitCode;

use landaulet::{Bench, Declared, Measured, Points, Suite};

/// Numbers in no order.
fn numbers(count: u64) -> Vec<u64> {
    (0..count).map(|at| at * 7919 % 10_007).collect()
}

/// Whether the number is among them, found by looking at one after the other.
#[inline(never)]
fn among(all: &[u64], wanted: u64) -> bool {
    all.contains(&wanted)
}

/// The same in sorted numbers.
#[inline(never)]
fn among_sorted(all: &[u64], wanted: u64) -> bool {
    all.binary_search(&wanted).is_ok()
}

/// The sum of a range.
#[inline(never)]
fn sum_of(all: &[u64], from: usize, to: usize) -> u64 {
    let range = all.iter().take(to).skip(from);
    range.fold(0, |sum, it| sum ^ black_box(*it))
}

/// How many are less.
#[inline(never)]
fn rank(all: &[u64], than: u64) -> usize {
    all.iter().filter(|it| **black_box(it) < than).count()
}

/// The product of two vectors, both as long.
#[inline(never)]
fn dot(row: &[u64], column: &[u64]) -> u64 {
    let pairs = row.iter().zip(column);
    pairs.fold(0, |sum, (a, b)| sum + black_box(a * b))
}

/// Adds the number if it is new.
#[inline(never)]
fn add_new(kept: &mut Vec<u64>, number: u64) {
    if !kept.contains(&number) {
        kept.push(number);
    }
}

/// Those next to one in a graph.
#[inline(never)]
fn degree(next: &[Vec<usize>], node: usize) -> usize {
    let next = next.get(node).into_iter().flatten();
    next.filter(|it| **black_box(it) != node).count()
}

/// A number for each input of `n` numbers, half of which are asked for.
fn on(name: &'static str, order: &'static str, run: impl Fn(&[u64]) -> u64 + 'static) -> Measured {
    let sizes = Points::at("n", [32, 64, 96, 128, 192, 256, 384].map(f64::from));
    Bench::new(Declared::new(name, order), sizes, |sizes| {
        numbers(sizes.count("n"))
    })
    .rounds(1)
    .run(move |all| run(all))
}

fn index(at: usize) -> u64 {
    u64::try_from(at).unwrap_or_default()
}

fn main() -> ExitCode {
    let count = |all: &[u64], is: &dyn Fn(u64) -> bool| {
        let wanted = (0..index(all.len())).map(|at| at * 31);
        index(wanted.filter(|it| is(*it)).count())
    };
    Suite::default()
        .with(on("search_each", "n^2", move |all| {
            count(all, &|wanted| among(all, wanted))
        }))
        .with(on("search_each_in_sorted", "n * log(n)", move |all| {
            let mut sorted = all.to_vec();
            sorted.sort_unstable();
            count(all, &|wanted| among_sorted(&sorted, wanted))
        }))
        .with(on("sum_ranges", "n^2", |all| {
            let ranges = (0..all.len()).map(|from| sum_of(all, from / 2, all.len() - from / 3));
            ranges.fold(0, |sum, it| sum ^ it)
        }))
        .with(on("rank_each", "n^2", |all| {
            index(all.iter().map(|it| rank(all, *it)).sum())
        }))
        .with(on("multiply", "n^2", |all| {
            let column = |by: usize| all.iter().map(|it| it * index(by)).collect::<Vec<_>>();
            (0..all.len()).fold(0, |sum, by| sum ^ dot(all, &column(by)))
        }))
        .with(on("without_doubles", "n^2", |all| {
            let mut kept = Vec::new();
            for it in all {
                add_new(&mut kept, it % 5_003);
            }
            index(kept.len())
        }))
        .with(on("search_few_times", "n", |all| {
            index((0..3).filter(|it| among(all, *it)).count())
        }))
        .with(on("degrees", "n", |all| {
            let next = |at: usize| (0..4).map(|by| at * by % all.len()).collect();
            let next: Vec<Vec<_>> = (0..all.len()).map(next).collect();
            index((0..all.len()).map(|node| degree(&next, node)).sum())
        }))
        .main()
}
