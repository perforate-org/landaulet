//! Functions as they were, before they became those in `after.rs`.

use std::hint::black_box;
use std::process::ExitCode;

// Each function gives another result: the compiler makes one of those that do the same.
use landaulet::{Bench, Declared, Measured, Points, Suite};

fn on(name: &'static str, cost: &'static str, run: fn(&[u64]) -> usize) -> Measured {
    let points = Points::doubling("n", 8, 256);
    Bench::new(Declared::new(name, cost), points, move |sizes| {
        (0..sizes.count("n")).collect::<Vec<_>>()
    })
    .rounds(1)
    .run(move |all| run(all))
}

fn scan(all: &[u64], wanted: u64) -> usize {
    all.iter()
        .take_while(|it| **black_box(it) != wanted)
        .count()
}

#[inline(never)]
fn look(all: &[u64]) -> usize {
    let wanted = black_box(all.len()) + 1;
    let (mut from, mut to) = (0, all.len());
    while from < to {
        let middle = from.midpoint(to);
        if black_box(all[middle]) < u64::try_from(wanted).unwrap() {
            from = middle + 1;
        } else {
            to = middle;
        }
    }
    from ^ black_box(1)
}

#[inline(never)]
fn counts(all: &[u64]) -> usize {
    let each = all.iter().map(|it| look(all) ^ usize::from(*it == 7));
    each.sum::<usize>() ^ black_box(2)
}

#[inline(never)]
fn tag(all: &[u64]) -> usize {
    black_box(all).len() ^ black_box(3)
}

#[inline(never)]
fn tags(all: &[u64]) -> usize {
    let each = all.iter().map(|it| tag(all) ^ usize::from(*it == 7));
    each.sum::<usize>() ^ black_box(4)
}

#[inline(never)]
fn total(all: &[u64]) -> usize {
    black_box(all).len() ^ black_box(5)
}

#[inline(never)]
fn totals(all: &[u64]) -> usize {
    let each = all.iter().map(|it| total(all) ^ usize::from(*it == 7));
    each.sum::<usize>() ^ black_box(6)
}

#[inline(never)]
fn sooner(all: &[u64]) -> usize {
    scan(all, u64::MAX) ^ black_box(7)
}

#[inline(never)]
fn same(all: &[u64]) -> usize {
    scan(all, u64::MAX) ^ black_box(8)
}

#[inline(never)]
fn roomy(all: &[u64]) -> usize {
    black_box(all).len() ^ black_box(9)
}

#[inline(never)]
fn nobody_knows(all: &[u64]) -> usize {
    black_box(all).len() ^ black_box(10)
}

#[inline(never)]
fn worse(all: &[u64]) -> usize {
    black_box(all).len() ^ black_box(11)
}

#[inline(never)]
fn later(all: &[u64]) -> usize {
    scan(&all[..all.len().min(16)], u64::MAX) ^ black_box(12)
}

#[inline(never)]
fn longer(all: &[u64]) -> usize {
    black_box(all).len() ^ black_box(13)
}

#[inline(never)]
fn starts_to_lean(all: &[u64]) -> usize {
    scan(all, u64::MAX) ^ black_box(14)
}

fn main() -> ExitCode {
    Suite::default()
        .with(on("look", "log(n)", look))
        .with(on("counts", "n * look(n)", counts))
        .with(on("tag", "1", tag))
        .with(on("tags", "n", tags))
        .with(on("total", "n", total))
        .with(on("totals", "n", totals))
        .with(on("sooner", "n", sooner))
        .with(on("same", "n", same))
        .with(on("roomy", "n", roomy))
        .with(on("nobody_knows", "1, worst: n", nobody_knows))
        .with(on("worse", "1", worse))
        .with(on("later", "if n <= 16 { n } else { 1 }", later))
        .with(on("longer", "1, max: 1000", longer))
        .with(on("starts_to_lean", "n", starts_to_lean))
        .main()
}
