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

/// Says what it solves, though nothing can do that faster.
#[cost(n, solves: majority(n))]
#[inline(never)]
fn most_of(numbers: &[u64]) -> Option<u64> {
    let (mut held, mut more) = (None, 0_usize);
    for number in numbers {
        match more.checked_sub(1) {
            None => (held, more) = (Some(*number), 1),
            Some(_) if held == Some(*number) => more = more.saturating_add(1),
            Some(fewer) => more = fewer,
        }
    }
    held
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

/// Sums whose newest numbers wait at the end until there are enough of them to add them up.
struct Ledger {
    sums: [u64; 256],
    waiting: Vec<u64>,
}

impl Default for Ledger {
    fn default() -> Self {
        Self {
            sums: [0; 256],
            waiting: Vec::with_capacity(Self::MOST),
        }
    }
}

impl Ledger {
    const MOST: usize = 16;

    #[cost(1, every(Self::MOST): Ledger::merge(), name: Ledger::add)]
    #[inline(never)]
    fn add(&mut self, number: u64) {
        self.waiting.push(number);
        if self.waiting.len() >= Self::MOST {
            self.merge();
        }
    }

    /// Says that it merges half as often as it does.
    #[cost(1, every(32): Ledger::merge(), name: Ledger::add_liar)]
    #[inline(never)]
    fn add_liar(&mut self, number: u64) {
        self.add(number);
    }

    #[cost(1, name: Ledger::merge)]
    #[inline(never)]
    fn merge(&mut self) {
        let new: u64 = self.waiting.drain(..).sum();
        for sum in &mut self.sums {
            *sum = std::hint::black_box(sum.wrapping_add(new));
        }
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
    let most_of = Bench::new(of!(most_of), points(), input).rounds(8);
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
    let ledger = |_: &Sizes| Ledger::default();
    let once = || Points::doubling("n", 1, 1);
    let merge = Bench::new(of!(Ledger::merge), once(), ledger);
    let entry = Bench::new(of!(Ledger::add), once(), ledger).rounds(64);
    let entry = entry.in_a_row("n", 128, Ledger::default);
    let entry_liar = Bench::new(of!(Ledger::add_liar), once(), ledger).rounds(64);
    let entry_liar = entry_liar.in_a_row("n", 128, Ledger::default);
    Suite::default()
        .with(entry.run(|ledger| ledger.add(1)))
        .with(entry_liar.run(|ledger| ledger.add_liar(1)))
        .with(merge.run(Ledger::merge))
        .with(capped.run(|numbers| self::capped(numbers)))
        .with(add.run(|pile| pile.add(1)))
        .with(twice.run(|numbers| self::twice(numbers)))
        .with(liar.run(|numbers| self::liar(numbers)))
        .with(count.run(|numbers| self::count(numbers)))
        .with(most_of.run(|numbers| self::most_of(numbers)))
        .with(count_few.run(|numbers| self::count_few(numbers)))
        .with(among.run(|numbers| self::among(numbers, 1)))
        .with(pairs.run(|numbers| self::pairs(numbers)))
        .with(pairs_unsaid.run(|numbers| self::pairs_unsaid(numbers)))
        .with(rising.run(|numbers| longest_increasing_subsequence(numbers)))
        .with(contains.run(|numbers| self::contains(numbers, 1)))
        .with(sum.run(|numbers| self::sum(numbers)))
        .main()
}
