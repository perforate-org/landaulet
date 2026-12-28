//! What the tests measure: functions that tell the truth, and one that does not.

use std::process::ExitCode;

use landaulet::{Bench, Points, Sizes, Suite, cost, of};

#[cost(n)]
#[inline(never)]
fn sum(numbers: &[u64]) -> u64 {
    numbers.iter().fold(0, |sum, number| sum ^ number)
}

#[cost(1)]
#[inline(never)]
fn liar(numbers: &[u64]) -> u64 {
    sum(numbers)
}

#[cost(2 * sum(n), worst: ?)]
#[inline(never)]
fn twice(numbers: &[u64]) -> u64 {
    sum(numbers) ^ sum(numbers)
}

/// How many of the numbers are among them, which they all are.
#[cost(n * among(n), keep(slice::sort): "it was sorted once")]
#[inline(never)]
fn count(numbers: &[u64]) -> usize {
    let is_among = |number: &&u64| among(numbers, **number);
    numbers.iter().filter(is_among).count()
}

#[cost(slice::contains(n))]
#[inline(never)]
fn among(numbers: &[u64], number: u64) -> bool {
    contains(numbers, number)
}

/// Stands in for the standard library's, which costs much more in a build for tests.
#[cost(n, name: slice::contains)]
#[inline(never)]
fn contains(numbers: &[u64], number: u64) -> bool {
    numbers.iter().filter(|other| **other == number).count() > 0
}

/// The sum, if each of the numbers has another beside it.
#[cost(if n % 2 == 0 { n } else { 1 })]
#[inline(never)]
fn pairs(numbers: &[u64]) -> u64 {
    if numbers.len() % 2 == 1 {
        return 0;
    }
    sum(numbers)
}

/// The same, which does not say that it differs.
#[cost(n)]
#[inline(never)]
fn pairs_unsaid(numbers: &[u64]) -> u64 {
    pairs(numbers)
}

/// The same, knowing better.
#[cost(
    n * among(n),
    solves: intersection(n, n),
    keep(slice::contains): "never more than 16, \"really\"",
    keep(intersection): "the same",
)]
#[inline(never)]
fn count_few(numbers: &[u64]) -> usize {
    count(numbers)
}

/// Named as what it is.
#[cost(n^2)]
#[inline(never)]
fn longest_increasing_subsequence(numbers: &[u64]) -> usize {
    let mut lengths: Vec<usize> = Vec::with_capacity(numbers.len());
    for (at, number) in numbers.iter().enumerate() {
        let before = numbers.iter().take(at).zip(&lengths);
        let shorter = before.filter(|(other, _)| *other < number);
        let longest = shorter.map(|(_, length)| *length).max();
        lengths.push(longest.unwrap_or(0).saturating_add(1));
    }
    lengths.into_iter().max().unwrap_or(0)
}

const MOST: usize = 24;

/// The sum of the first numbers.
#[cost(if n <= MOST { sum(n) } else { 1 }, max: 100_000, fixed: 1)]
#[inline(never)]
fn capped(numbers: &[u64]) -> u64 {
    sum(numbers.get(..MOST).unwrap_or(numbers))
}

/// Numbers that move to a place twice as large when there is no room.
#[derive(Default)]
struct Pile {
    numbers: Vec<u64>,
    room: usize,
}

impl Pile {
    #[cost(amortized: 1, worst: ?, name: Pile::add)]
    #[inline(never)]
    fn add(&mut self, number: u64) {
        if self.numbers.len() >= self.room {
            self.room = self.room.saturating_mul(2).max(1);
            let mut moved = Vec::with_capacity(1024);
            for number in &self.numbers {
                moved.push(std::hint::black_box(*number));
            }
            self.numbers = moved;
        }
        self.numbers.push(number);
    }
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
    let count = Bench::new(of!(count), points(), input).rounds(8);
    let count_few = Bench::new(of!(count_few), points(), input).rounds(8);
    let among = Bench::new(of!(among), points(), input).rounds(8);
    let contains = Bench::new(of!(contains), points(), input).rounds(8);
    let pairs = Bench::new(of!(pairs), points(), input).rounds(8);
    let pairs_unsaid = Bench::new(of!(pairs_unsaid), points(), input).rounds(8);
    let rising = Bench::new(of!(longest_increasing_subsequence), points(), input).rounds(8);
    let capped = Bench::new(of!(capped), Points::doubling("n", 4, 256), input).rounds(8);
    let roomy = |sizes: &Sizes| Pile {
        numbers: Vec::with_capacity(1024),
        room: usize::try_from(sizes.count("n")).map_or(0, |n| n.saturating_add(1024)),
    };
    let add = Bench::new(of!(Pile::add), points(), roomy).rounds(64);
    let add = add.in_a_row("n", 128, Pile::default);
    Suite::default()
        .with(capped.run(|numbers| self::capped(numbers)))
        .with(add.run(|pile| pile.add(1)))
        .with(twice.run(|numbers| self::twice(numbers)))
        .with(liar.run(|numbers| self::liar(numbers)))
        .with(count.run(|numbers| self::count(numbers)))
        .with(count_few.run(|numbers| self::count_few(numbers)))
        .with(among.run(|numbers| self::among(numbers, 1)))
        .with(pairs.run(|numbers| self::pairs(numbers)))
        .with(pairs_unsaid.run(|numbers| self::pairs_unsaid(numbers)))
        .with(rising.run(|numbers| longest_increasing_subsequence(numbers)))
        .with(contains.run(|numbers| self::contains(numbers, 1)))
        .with(sum.run(|numbers| self::sum(numbers)))
        .main()
}
