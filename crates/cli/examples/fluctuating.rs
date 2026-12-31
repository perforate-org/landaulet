//! Functions whose cost depends on values drawn at random, so that it goes up and down from one size
//! to the next. The names of those that grow faster than declared start with `liar`.

#![expect(
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    reason = "algorithms as they stand in textbooks"
)]

use std::process::ExitCode;

use landaulet::{Bench, Declared, Measured, Points, Sizes, Suite};

fn draw(state: &mut u64) -> u64 {
    *state = state
        .wrapping_mul(6_364_136_223_846_793_005)
        .wrapping_add(1);
    *state >> 40
}

/// A number below `most` in place of a random one.
fn below(random: u64, most: usize) -> usize {
    usize::try_from(random).unwrap_or(0) % most
}

/// As many numbers as `n`, drawn anew for each size. `SEED` draws others.
fn numbers(sizes: &Sizes) -> Vec<u64> {
    let seed = std::env::var("SEED")
        .ok()
        .and_then(|seed| seed.parse().ok());
    let mut state = sizes.count("n") + 7 + 1_000_003 * seed.unwrap_or(0_u64);
    (0..sizes.count("n")).map(|_| draw(&mut state)).collect()
}

fn bench<R: 'static>(
    name: &'static str,
    cost: &'static str,
    call: impl Fn(&mut Vec<u64>) -> R + 'static,
) -> Measured {
    let points = Points::doubling("n", 16, 512);
    Bench::new(Declared::new(name, cost), points, numbers)
        .rounds(4)
        .run(call)
}

/// The points that no other one beats in both, kept in a list: about `log(n)` of them.
#[inline(never)]
fn best_points(numbers: &[u64]) -> usize {
    let mut best: Vec<(u64, u64)> = Vec::new();
    for number in numbers {
        let point = (number % 4096, number / 4096);
        if best.iter().all(|it| it.0 < point.0 || it.1 < point.1) {
            best.retain(|it| it.0 > point.0 || it.1 > point.1);
            best.push(point);
        }
    }
    best.len()
}

/// The number in the middle by size, by quickselect with the first as the pivot.
#[inline(never)]
fn median(numbers: &[u64]) -> u64 {
    let mut left = numbers.to_vec();
    let mut at = left.len() / 2;
    loop {
        let pivot = left[0];
        let (low, high): (Vec<u64>, Vec<u64>) = left[1..].iter().partition(|it| **it < pivot);
        if at == low.len() {
            return pivot;
        }
        if at < low.len() {
            left = low;
        } else {
            at -= low.len() + 1;
            left = high;
        }
    }
}

/// Where one of the numbers is.
#[inline(never)]
fn place(numbers: &[u64]) -> Option<usize> {
    let sought = below(numbers[numbers.len() - 1], numbers.len());
    numbers.iter().position(|it| *it == numbers[sought])
}

/// How many pairs are in the wrong order, of a random share of the numbers.
#[inline(never)]
fn insertion(numbers: &[u64]) -> usize {
    let share = numbers.len() * (75 + below(numbers[0], 25)) / 100;
    let before = |at: usize| numbers[..at].iter().filter(|it| **it > numbers[at]).count();
    (0..share).map(before).sum()
}

fn main() -> ExitCode {
    Suite::default()
        .with(bench("best_points", "n * log(n)", |it| best_points(it)))
        .with(bench("median", "n", |it| median(it)))
        .with(bench("place", "n", |it| place(it)))
        .with(bench("liar_insertion", "n * log(n)", |it| insertion(it)))
        .main()
}
