//! Functions that cost what they declare, some only because what they call costs less than it
//! declares. Which of them do is known, and written beside each.
//!
//! ```sh
//! cargo landaulet measure --package landaulet-cli --example leaning
//! ```

use std::hint::black_box;
use std::process::ExitCode;

use landaulet::{Bench, Declared, Measured, Points, Suite};

fn numbers(count: u64) -> Vec<u64> {
    (0..count).collect()
}

/// Declares `n`, and is `n`.
#[inline(never)]
fn find(all: &[u64], wanted: u64) -> usize {
    all.iter()
        .take_while(|it| **black_box(it) != wanted)
        .count()
}

/// Declares `n`, and is 1.
#[inline(never)]
fn length(all: &[u64]) -> usize {
    black_box(all).len()
}

/// Declares 1, and is 1.
#[inline(never)]
fn first(all: &[u64]) -> u64 {
    black_box(all).first().copied().unwrap_or_default()
}

/// Declares nothing: it is not in the suite.
#[inline(never)]
fn helper(all: &[u64]) -> usize {
    black_box(length(all)) + 1
}

/// LEANS: each search ends at the first element.
#[inline(never)]
fn finds_first(all: &[u64]) -> usize {
    all.iter().map(|it| find(all, *it & black_box(0))).sum()
}

/// LEANS: `length` promises only `n`.
#[inline(never)]
fn length_in_loop(all: &[u64]) -> usize {
    all.iter()
        .map(|it| length(all) ^ usize::from(*it == 7))
        .sum()
}

/// LEANS: the same by a function that declares nothing.
#[inline(never)]
fn by_helper(all: &[u64]) -> usize {
    all.iter()
        .map(|it| helper(all) ^ usize::from(*it == 7))
        .sum()
}

/// LEANS: a single call.
#[inline(never)]
fn once(all: &[u64]) -> usize {
    length(all) + 1
}

/// Fine: the function called promises 1.
#[inline(never)]
fn first_in_loop(all: &[u64]) -> u64 {
    all.iter().map(|it| first(all) ^ it).sum()
}

/// Fine: `n + n/2 + n/4 ...` is `n`, though it is called `log n` times.
#[inline(never)]
fn halves(all: &[u64]) -> usize {
    let mut rest = all;
    let mut sum = 0;
    while !rest.is_empty() {
        sum += find(rest, u64::MAX);
        rest = rest.get(..rest.len() / 2).unwrap_or_default();
    }
    sum
}

/// Fine: never given more than 16.
#[inline(never)]
fn chunks(all: &[u64]) -> usize {
    all.chunks(16).map(length).sum()
}

/// Fine: declares `n^2`, as it comes to by what is promised.
#[inline(never)]
fn says_so(all: &[u64]) -> usize {
    all.iter()
        .map(|it| length(all) ^ usize::from(*it == 9))
        .sum()
}

/// UNSEEN: only an input that is not among those measured makes it search each.
#[inline(never)]
fn seldom(all: &[u64]) -> usize {
    if all.first() == Some(&1) {
        return pairs(all);
    }
    all.iter().filter(|it| **black_box(it) == 3).count()
}

/// Declares `n^2`, and is.
#[inline(never)]
fn pairs(all: &[u64]) -> usize {
    all.iter()
        .map(|it| all.iter().filter(|other| *black_box(other) < it).count())
        .sum()
}

/// Declares `a + b`, and is.
#[inline(never)]
fn both(one: &[u64], other: &[u64]) -> u64 {
    one.iter()
        .chain(other)
        .fold(0, |sum, it| sum ^ black_box(*it))
}

/// Fine: each half once.
#[inline(never)]
fn by_halves(all: &[u64]) -> u64 {
    let (one, other) = all.split_at(all.len() / 2);
    both(one, other)
}

/// Declares `k`, and is 1. Its size is a number, not how much there is of something.
#[inline(never)]
fn sum_to(k: u64) -> u64 {
    black_box(k) * (k + 1) / 2
}

/// LEANS: each is promised to cost `n` only.
#[inline(never)]
fn sums(all: &[u64]) -> u64 {
    let count = u64::try_from(all.len()).unwrap_or_default();
    all.iter().map(|it| sum_to(count) ^ it).sum()
}

/// Fine: declares `n * length(n)`.
#[inline(never)]
fn names_it(all: &[u64]) -> usize {
    all.iter()
        .map(|it| length(all) ^ usize::from(*it == 11))
        .sum()
}

/// Fine: calls itself on half, and `find` on all in each.
#[inline(never)]
fn recurs(all: &[u64]) -> usize {
    if all.len() < 2 {
        return 0;
    }
    let half = all.get(..all.len() / 2).unwrap_or_default();
    find(all, u64::MAX) + recurs(half)
}

/// Declares `1, worst: n`, and is.
#[inline(never)]
fn soon(all: &[u64], wanted: u64) -> usize {
    // Not as `find`: the compiler keeps one of two functions that do the same.
    let other = all.iter().position(|it| *black_box(it) == wanted);
    other.unwrap_or(usize::MAX)
}

/// LEANS, in the worst case alone: declares `n`, which its worst is to be as well.
#[inline(never)]
fn soon_in_loop(all: &[u64]) -> usize {
    all.iter().map(|it| soon(all, it % 2) & 7).sum()
}

/// Declares `n`, and is 1. The compiler puts it into what calls it.
#[inline(always)]
#[expect(clippy::inline_always, reason = "it is there to be put into others")]
fn put_in(all: &[u64]) -> usize {
    black_box(all).len()
}

/// LEANS, but on what is not there to be seen.
#[inline(never)]
fn calls_put_in(all: &[u64]) -> usize {
    all.iter()
        .map(|it| put_in(all) ^ usize::from(*it == 7))
        .sum()
}

/// Declares `r`, how many rows, and is. Its own are of four.
#[inline(never)]
fn rows(all: &[Vec<u64>]) -> usize {
    all.iter().map(|it| black_box(it).len()).sum()
}

/// Fine: goes over the rows once, but these are longer the more there are.
#[inline(never)]
fn square(all: &[Vec<u64>]) -> usize {
    rows(all) + 1
}

fn at(name: &str) -> Points {
    Points::at(name, [32, 48, 64, 96, 128, 192, 256].map(f64::from))
}

fn on<R>(name: &'static str, cost: &'static str, run: impl Fn(&[u64]) -> R + 'static) -> Measured {
    Bench::new(Declared::new(name, cost), at("n"), |sizes| {
        // The input is built with one of them, which is no part of what is measured.
        let all = numbers(sizes.count("n"));
        black_box(length(&all));
        all
    })
    .rounds(1)
    .run(move |all| run(all))
}

fn main() -> ExitCode {
    Suite::default()
        .with(on("find", "n", |all| find(all, u64::MAX)))
        .with(on("length", "n", length))
        .with(on("first", "1", first))
        .with(on("pairs", "n^2", pairs))
        .with(on("finds_first", "n", finds_first))
        .with(on("length_in_loop", "n", length_in_loop))
        .with(on("by_helper", "n", by_helper))
        .with(on("once", "1", once))
        .with(on("first_in_loop", "n", first_in_loop))
        .with(on("halves", "n", halves))
        .with(on("chunks", "n", chunks))
        .with(on("says_so", "n^2", says_so))
        .with(on("seldom", "n", seldom))
        .with(on("by_halves", "n", by_halves))
        .with(on("sums", "n", sums))
        .with(on("names_it", "n * length(n)", names_it))
        .with(on("recurs", "n", recurs))
        .with(on("soon", "1, worst: n", |all| soon(all, 1)))
        .with(on("soon_in_loop", "n", soon_in_loop))
        .with(on("put_in", "n", put_in))
        .with(on("calls_put_in", "n", calls_put_in))
        .with(
            Bench::new(
                Declared::new("both", "a + b"),
                at("a").by(&Points::at("b", [16.0, 40.0])),
                |sizes| (numbers(sizes.count("a")), numbers(sizes.count("b"))),
            )
            .rounds(1)
            .run(|(one, other)| both(one, other)),
        )
        .with(
            Bench::new(Declared::new("sum_to", "k"), at("k"), |sizes| {
                sizes.count("k")
            })
            .rounds(1)
            .run(|k| sum_to(*k)),
        )
        .with(
            Bench::new(Declared::new("rows", "r"), at("r"), |sizes| {
                (0..sizes.count("r"))
                    .map(|_| numbers(4))
                    .collect::<Vec<_>>()
            })
            .rounds(1)
            .run(|all| rows(all)),
        )
        .with(
            Bench::new(Declared::new("square", "n"), at("n"), |sizes| {
                (0..sizes.count("n"))
                    .map(|_| numbers(sizes.count("n") / 8))
                    .collect::<Vec<_>>()
            })
            .rounds(1)
            .run(|all| square(all)),
        )
        .main()
}
