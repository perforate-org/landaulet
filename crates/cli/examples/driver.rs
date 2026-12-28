//! What the tests measure: functions that tell the truth, and one that does not.

use std::process::ExitCode;

use landaulet::{Bench, Points, Sizes, Suite, cost, of};

#[cost(average = "n")]
#[inline(never)]
fn sum(numbers: &[u64]) -> u64 {
    numbers.iter().fold(0, |sum, number| sum ^ number)
}

#[cost(average = "1")]
#[inline(never)]
fn liar(numbers: &[u64]) -> u64 {
    sum(numbers)
}

#[cost(average = "2 * sum(n)", worst = "unknown")]
#[inline(never)]
fn twice(numbers: &[u64]) -> u64 {
    sum(numbers) ^ sum(numbers)
}

fn main() -> ExitCode {
    let input = |sizes: &Sizes| (0..sizes.count("n")).collect::<Vec<_>>();
    let points = || Points::doubling("n", 16, 256);
    // The caller comes before what it calls: measuring them puts them in order.
    let twice = Bench::new(of!(twice), points(), input)
        .worst(points(), input)
        .rounds(8);
    let liar = Bench::new(of!(liar), points(), input).rounds(8);
    let sum = Bench::new(of!(sum), points(), input).rounds(8);
    Suite::default()
        .with(twice.run(|numbers| self::twice(numbers)))
        .with(liar.run(|numbers| self::liar(numbers)))
        .with(sum.run(|numbers| self::sum(numbers)))
        .main()
}
