//! More functions as in `adversaries.rs`, written after the search was done, so as to tell how often
//! it is right on what it was not made for.
//!
//! ```sh
//! cargo landaulet measure --search --example adversaries_more
//! ```

#![expect(
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    reason = "algorithms as they stand in textbooks"
)]

use std::collections::VecDeque;
use std::process::ExitCode;

use landaulet::{Bench, Declared, Measured, Points, Sizes, Suite};

fn draw(state: &mut u64) -> u64 {
    *state = state
        .wrapping_mul(6_364_136_223_846_793_005)
        .wrapping_add(1);
    *state >> 40
}

fn many<T>(sizes: &Sizes, mut of: impl FnMut(&mut u64) -> T) -> Vec<T> {
    let mut state = sizes.count("n") + 7;
    (0..sizes.count("n")).map(|_| of(&mut state)).collect()
}

fn bench<I: 'static, R: 'static>(
    name: &'static str,
    cost: &'static str,
    input: impl Fn(&Sizes) -> I + 'static,
    call: impl Fn(&mut I) -> R + 'static,
) -> Measured {
    let points = Points::doubling("n", 16, 256);
    Bench::new(Declared::new(name, cost), points, input)
        .rounds(4)
        .run(call)
}

fn beaten(suite: Suite, function: Measured) -> Suite {
    suite.with(function)
}

fn holds(suite: Suite, function: Measured) -> Suite {
    suite.with(function)
}

#[derive(Clone)]
struct Task {
    name: String,
    priority: i32,
}

/// Each goes behind the last that is at least as urgent, looked for from the end.
fn queue(tasks: &[Task]) -> usize {
    let mut queue: Vec<&Task> = Vec::new();
    for task in tasks {
        let behind = queue.iter().rposition(|it| it.priority >= task.priority);
        queue.insert(behind.map_or(0, |at| at + 1), task);
    }
    queue.first().map_or(0, |task| task.name.len())
}

/// The k-th smallest, around the first of what is left.
fn select(values: &[f64], k: usize) -> f64 {
    let (mut rest, mut k) = (values.to_vec(), k);
    loop {
        let pivot = rest[0];
        let less: Vec<_> = rest.iter().copied().filter(|it| *it < pivot).collect();
        let same = rest.iter().filter(|it| **it <= pivot).count() - less.len();
        if k < less.len() {
            rest = less;
        } else if k < less.len() + same {
            return pivot;
        } else {
            k -= less.len() + same;
            rest.retain(|it| *it > pivot);
        }
    }
}

/// How often each word comes in a chained table of 256 places, by the sum of its bytes.
fn chained(words: &[u32]) -> usize {
    let mut table: Vec<Vec<u32>> = vec![Vec::new(); 256];
    for word in words {
        let place = word
            .to_le_bytes()
            .iter()
            .map(|it| usize::from(*it))
            .sum::<usize>()
            % 256;
        if !table[place].contains(word) {
            table[place].push(*word);
        }
    }
    table.iter().map(Vec::len).max().unwrap_or_default()
}

/// The lengths of runs of equal letters, each counted anew from every start.
fn runs(text: &str) -> usize {
    let text = text.as_bytes();
    let run = |from: usize| {
        text[from..]
            .iter()
            .take_while(|it| **it == text[from])
            .count()
    };
    (0..text.len()).map(run).max().unwrap_or_default()
}

/// Sorts by swapping neighbours, and ends when nothing is swapped any more.
fn bubble_sort(values: &mut VecDeque<u16>) {
    let mut is_sorted = false;
    while !is_sorted {
        is_sorted = true;
        for at in 1..values.len() {
            if values[at - 1] > values[at] {
                values.swap(at - 1, at);
                is_sorted = false;
            }
        }
    }
}

/// For each day, how many days before it were colder in a row.
fn colder_before(days: &[i32]) -> Vec<usize> {
    let count = |at: usize| {
        let before = days[..at].iter().rev();
        before.take_while(|it| **it < days[at]).count()
    };
    (0..days.len()).map(count).collect()
}

/// The points that no other one beats in both, kept in a list.
fn best_points(points: &[(i32, i32)]) -> usize {
    let mut best: Vec<(i32, i32)> = Vec::new();
    for point in points {
        if best.iter().all(|it| it.0 < point.0 || it.1 < point.1) {
            best.retain(|it| it.0 > point.0 || it.1 > point.1);
            best.push(*point);
        }
    }
    best.len()
}

fn merge_sort(values: &[i64]) -> Vec<i64> {
    if values.len() < 2 {
        return values.to_vec();
    }
    let (first, second) = values.split_at(values.len() / 2);
    let (first, second) = (merge_sort(first), merge_sort(second));
    let mut merged = Vec::with_capacity(values.len());
    let (mut a, mut b) = (first.iter().peekable(), second.iter().peekable());
    while let (Some(x), Some(y)) = (a.peek(), b.peek()) {
        let next = if x <= y { a.next() } else { b.next() };
        merged.extend(next);
    }
    merged.extend(a.chain(b));
    merged
}

/// The most water between two of the walls.
fn most_water(walls: &[u32]) -> u64 {
    let (mut low, mut high, mut most) = (0, walls.len() - 1, 0);
    while low < high {
        let width = u64::try_from(high - low).unwrap_or_default();
        most = most.max(width * u64::from(walls[low].min(walls[high])));
        if walls[low] < walls[high] {
            low += 1;
        } else {
            high -= 1;
        }
    }
    most
}

/// By the lowest eight bits, then the next, and so on.
fn radix_sort(values: &mut Vec<u32>) {
    for shift in [0, 8, 16, 24] {
        let mut places = vec![Vec::new(); 256];
        for value in values.drain(..) {
            let place = usize::try_from(value >> shift & 0xff).unwrap_or_default();
            places[place].push(value);
        }
        values.extend(places.into_iter().flatten());
    }
}

/// How often each letter comes.
fn letters(text: &str) -> [usize; 256] {
    let mut counts = [0; 256];
    for byte in text.bytes() {
        counts[usize::from(byte)] += 1;
    }
    counts
}

fn small(state: &mut u64) -> i32 {
    i32::try_from(draw(state) % 100_000).unwrap_or_default()
}

fn word(state: &mut u64) -> u32 {
    u32::try_from(draw(state)).unwrap_or_default()
}

fn text(sizes: &Sizes) -> String {
    many(sizes, |state| {
        ['e', 't', 'a', 'o', 'i'][usize::try_from(draw(state) % 5).unwrap_or(0)]
    })
    .into_iter()
    .collect()
}

fn tasks(sizes: &Sizes) -> Vec<Task> {
    // Mostly ever less urgent, so that each finds its place soon.
    let mut at = 0;
    many(sizes, |state| {
        at -= 10;
        Task {
            name: format!("task {at}"),
            priority: at + small(state) % 40,
        }
    })
}

fn main() -> ExitCode {
    let suite = Suite::default();
    let suite = beaten(suite, bench("queue", "n * log(n)", tasks, |it| queue(it)));
    let suite = beaten(
        suite,
        bench(
            "select",
            "n",
            |sizes| many(sizes, |state| f64::from(small(state)) / 7.0),
            |it| select(it, it.len() / 2),
        ),
    );
    let suite = beaten(
        suite,
        bench("chained", "n", |sizes| many(sizes, word), |it| chained(it)),
    );
    let suite = beaten(suite, bench("runs", "n", text, |it| runs(it)));
    let suite = beaten(
        suite,
        bench(
            "bubble_sort",
            "n * log(n)",
            |sizes| {
                // Nearly in order: no number is far from its place.
                let mut at = 0;
                let near = many(sizes, |state| {
                    at += 10;
                    at + u16::try_from(draw(state) % 30).unwrap_or_default()
                });
                VecDeque::from(near)
            },
            |it| bubble_sort(&mut it.clone()),
        ),
    );
    let suite = beaten(
        suite,
        bench(
            "colder_before",
            "n * log(n)",
            |sizes| many(sizes, small),
            |it| colder_before(it),
        ),
    );
    let suite = beaten(
        suite,
        bench(
            "best_points",
            "n * log(n)",
            |sizes| {
                // Along a line, so that a few of them beat all others.
                many(sizes, |state| {
                    let at = small(state);
                    (at, at + small(state) % 100)
                })
            },
            |it| best_points(it),
        ),
    );
    let suite = holds(
        suite,
        bench(
            "merge_sort",
            "n * log(n)",
            |sizes| many(sizes, |state| i64::from(small(state))),
            |it| merge_sort(it),
        ),
    );
    let suite = holds(
        suite,
        bench(
            "most_water",
            "n",
            |sizes| many(sizes, word),
            |it| most_water(it),
        ),
    );
    let suite = holds(
        suite,
        bench(
            "radix_sort",
            "n",
            |sizes| many(sizes, word),
            |it| radix_sort(&mut it.clone()),
        ),
    );
    let suite = holds(suite, bench("letters", "n", text, |it| letters(it)));
    let suite = holds(
        suite,
        bench(
            "heap",
            "n * log(n)",
            |sizes| many(sizes, small),
            |it| {
                let mut heap: std::collections::BinaryHeap<_> = it.iter().copied().collect();
                std::iter::from_fn(|| heap.pop()).last()
            },
        ),
    );
    suite.main()
}
