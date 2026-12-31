//! What became of the functions in `before.rs`. Whether each still keeps what it promised is known, and
//! written beside it.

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

/// BREAKS: it goes through all of it now, and says so.
#[inline(never)]
fn look(all: &[u64]) -> usize {
    scan(all, u64::MAX) ^ black_box(1)
}

/// BREAKS: it is what it was, but `look`, which it names, costs more.
#[inline(never)]
fn counts(all: &[u64]) -> usize {
    let each = all.iter().map(|it| look(all) ^ usize::from(*it == 7));
    each.sum::<usize>() ^ black_box(2)
}

/// BREAKS: it promises less, though it costs what it did.
#[inline(never)]
fn tag(all: &[u64]) -> usize {
    black_box(all).len() ^ black_box(3)
}

/// LEANS: on `tag` costing what that no longer promises.
#[inline(never)]
fn tags(all: &[u64]) -> usize {
    let each = all.iter().map(|it| tag(all) ^ usize::from(*it == 7));
    each.sum::<usize>() ^ black_box(4)
}

/// KEEPS: it costs more than it did, but no more than it promised.
#[inline(never)]
fn total(all: &[u64]) -> usize {
    scan(all, u64::MAX) ^ black_box(5)
}

/// BREAKS: it relied on `total` costing less than that promises.
#[inline(never)]
fn totals(all: &[u64]) -> usize {
    let each = all.iter().map(|it| total(all) ^ usize::from(*it == 7));
    each.sum::<usize>() ^ black_box(6)
}

/// KEEPS: it promises more than it did.
#[inline(never)]
fn sooner(all: &[u64]) -> usize {
    black_box(all).len() ^ black_box(7)
}

/// KEEPS: nothing changed.
#[inline(never)]
fn same(all: &[u64]) -> usize {
    scan(all, u64::MAX) ^ black_box(8)
}

/// KEEPS: nothing changed: it promises less than it does.
#[inline(never)]
fn roomy(all: &[u64]) -> usize {
    black_box(all).len() ^ black_box(9)
}

/// BREAKS: nothing is said of the worst any more.
#[inline(never)]
fn nobody_knows(all: &[u64]) -> usize {
    black_box(all).len() ^ black_box(10)
}

/// BREAKS: the worst is said to be worse.
#[inline(never)]
fn worse(all: &[u64]) -> usize {
    black_box(all).len() ^ black_box(11)
}

/// KEEPS: only small inputs cost more.
#[inline(never)]
fn later(all: &[u64]) -> usize {
    scan(&all[..all.len().min(32)], u64::MAX) ^ black_box(12)
}

/// BREAKS: the number that it stays below is greater.
#[inline(never)]
fn longer(all: &[u64]) -> usize {
    black_box(all).len() ^ black_box(13)
}

/// LEANS: on `roomy`, which it did not call.
#[inline(never)]
fn starts_to_lean(all: &[u64]) -> usize {
    let each = all.iter().map(|it| roomy(all) ^ usize::from(*it == 7));
    each.sum::<usize>() ^ black_box(14)
}

/// LEANS: on `roomy` costing less than that promises.
#[inline(never)]
fn added(all: &[u64]) -> usize {
    let each = all.iter().map(|it| roomy(all) ^ usize::from(*it == 7));
    each.sum::<usize>() ^ black_box(15)
}

/// KEEPS: it promises what comes of what `roomy` does.
#[inline(never)]
fn added_too(all: &[u64]) -> usize {
    let each = all.iter().map(|it| roomy(all) ^ usize::from(*it == 7));
    each.sum::<usize>() ^ black_box(16)
}

fn main() -> ExitCode {
    Suite::default()
        .with(on("look", "n", look))
        .with(on("counts", "n * look(n)", counts))
        .with(on("tag", "n", tag))
        .with(on("tags", "n", tags))
        .with(on("total", "n", total))
        .with(on("totals", "n", totals))
        .with(on("sooner", "1", sooner))
        .with(on("same", "n", same))
        .with(on("roomy", "n", roomy))
        .with(on("nobody_knows", "1, worst: ?", nobody_knows))
        .with(on("worse", "1, worst: n", worse))
        .with(on("later", "if n <= 32 { n } else { 1 }", later))
        .with(on("longer", "1, max: 2000", longer))
        .with(on("starts_to_lean", "n", starts_to_lean))
        .with(on("added", "n", added))
        .with(on("added_too", "n^2", added_too))
        .main()
}
