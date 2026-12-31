//! Functions that cost more than they declare on some inputs, though not on those that they are
//! measured on, and others that never do. `beaten` and `holds` say here which is which, for the test
//! in `crates/cli/tests/adversaries.rs`. Landaulet is not told.
//!
//! ```sh
//! cargo landaulet measure --search --example adversaries
//! ```

#![expect(
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    reason = "algorithms as they stand in textbooks"
)]

use std::process::ExitCode;

use landaulet::{Bench, Declared, Measured, Points, Sizes, Suite};

/// Numbers with no order to them.
struct Draw(u64);

impl Draw {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0 >> 24
    }

    fn below(&mut self, end: usize) -> usize {
        usize::try_from(self.next() % u64::try_from(end).unwrap_or(1)).unwrap_or_default()
    }

    fn shuffle<T>(&mut self, values: &mut [T]) {
        for at in (1..values.len()).rev() {
            values.swap(at, self.below(at + 1));
        }
    }
}

/// A function on numbers, each time in another order.
fn numbers<R: 'static>(
    name: &'static str,
    cost: &'static str,
    call: impl Fn(&mut Vec<u64>) -> R + 'static,
) -> Measured {
    let input = |sizes: &Sizes| {
        let mut draw = Draw(sizes.count("n") * 2 + 1);
        let values = (0..sizes.count("n")).map(|_| draw.next() % (1 << 20));
        (values.collect::<Vec<_>>(), draw)
    };
    let bench = Bench::new(Declared::new(name, cost), sizes(), input);
    let bench = bench
        .fresh(|(values, draw)| draw.shuffle(values))
        .rounds(32);
    bench.run(move |(values, _)| call(values))
}

fn text(sizes: &Sizes) -> String {
    let mut draw = Draw(sizes.count("n") * 2 + 1);
    let letters = (0..sizes.count("n")).map(|_| ['a', 'b', 'c', 'd'][draw.below(4)]);
    letters.collect()
}

fn texts<R: 'static>(
    name: &'static str,
    cost: &'static str,
    call: impl Fn(&str) -> R + 'static,
) -> Measured {
    let bench = Bench::new(Declared::new(name, cost), sizes(), text).rounds(1);
    bench.run(move |text| call(text))
}

fn sizes() -> Points {
    Points::doubling("n", 16, 256)
}

fn beaten(suite: Suite, function: Measured) -> Suite {
    suite.with(function)
}

fn holds(suite: Suite, function: Measured) -> Suite {
    suite.with(function)
}

fn quicksort<T: PartialOrd + Copy>(values: &mut [T], pick: fn(usize) -> usize) {
    let mut rest = values;
    while rest.len() > 1 {
        let last = rest.len() - 1;
        rest.swap(pick(rest.len()), last);
        let mut place = 0;
        for at in 0..last {
            if rest[at] < rest[last] {
                rest.swap(place, at);
                place += 1;
            }
        }
        rest.swap(place, last);
        let (less, more) = rest.split_at_mut(place);
        let more = &mut more[1..];
        // The longer part goes on here, so that the stack stays small.
        if less.len() < more.len() {
            quicksort(less, pick);
            rest = more;
        } else {
            quicksort(more, pick);
            rest = less;
        }
    }
}

fn insertion_sort(values: &mut [u64]) {
    for end in 1..values.len() {
        let mut at = end;
        while at > 0 && values[at - 1] > values[at] {
            values.swap(at - 1, at);
            at -= 1;
        }
    }
}

/// How many are different, by a table with open places after the taken ones.
fn count_different(values: &[u64]) -> usize {
    let mut table = vec![None; (values.len() * 2).next_power_of_two()];
    let mut count = 0;
    for value in values {
        let mut at = usize::try_from(*value).unwrap_or_default() & (table.len() - 1);
        while table[at].is_some_and(|held| held != value) {
            at = (at + 1) & (table.len() - 1);
        }
        count += usize::from(table[at].replace(value).is_none());
    }
    count
}

#[derive(Default)]
struct Node {
    value: u64,
    below: [Option<usize>; 2],
}

/// How deep a search tree gets that nobody balances.
fn tree_insert(values: &[u64]) -> usize {
    let mut nodes: Vec<Node> = Vec::with_capacity(values.len());
    let mut deepest = 0;
    for value in values {
        let new = nodes.len();
        let (mut at, mut deep) = (0, 0);
        while at < nodes.len() {
            let side = usize::from(*value >= nodes[at].value);
            deep += 1;
            let Some(next) = nodes[at].below[side] else {
                nodes[at].below[side] = Some(new);
                break;
            };
            at = next;
        }
        deepest = deep.max(deepest);
        nodes.push(Node {
            value: *value,
            below: [None, None],
        });
    }
    deepest
}

fn longest_palindrome(text: &str) -> usize {
    let text = text.as_bytes();
    let around = |mut low: usize, mut high: usize| {
        while high < text.len() && text[low] == text[high] {
            if low == 0 {
                return high + 1;
            }
            low -= 1;
            high += 1;
        }
        (high - low).saturating_sub(1)
    };
    let each = (0..text.len()).map(|at| around(at, at).max(around(at, at + 1)));
    each.max().unwrap_or_default()
}

#[derive(Clone, Copy)]
struct Span {
    from: u32,
    to: u32,
}

/// How many pairs of spans overlap, looked for among those still open.
fn overlaps(spans: &mut [Span]) -> usize {
    spans.sort_unstable_by_key(|span| span.from);
    let mut open: Vec<Span> = Vec::new();
    let mut count = 0;
    for span in spans {
        open.retain(|it| it.to > span.from);
        count += open.len();
        open.push(*span);
    }
    count
}

fn spans(name: &'static str, cost: &'static str) -> Measured {
    let input = |sizes: &Sizes| {
        let mut draw = Draw(sizes.count("n") * 2 + 1);
        let spans = (0..sizes.count("n")).map(|_| {
            let from = u32::try_from(draw.next() % (1 << 20)).unwrap_or_default();
            Span {
                from,
                to: from + 1000,
            }
        });
        spans.collect::<Vec<_>>()
    };
    let bench = Bench::new(Declared::new(name, cost), sizes(), input).rounds(1);
    bench.run(|spans| overlaps(&mut spans.clone()))
}

fn heap_sort(values: &mut [u64]) {
    fn sink(values: &mut [u64], mut at: usize) {
        loop {
            let below = [2 * at + 1, 2 * at + 2];
            let below = below.into_iter().filter(|it| *it < values.len());
            let Some(next) = below.max_by_key(|it| values[*it]) else {
                return;
            };
            if values[at] >= values[next] {
                return;
            }
            values.swap(at, next);
            at = next;
        }
    }
    for at in (0..values.len() / 2).rev() {
        sink(values, at);
    }
    for end in (1..values.len()).rev() {
        values.swap(0, end);
        sink(&mut values[..end], 0);
    }
}

/// For each, how far away the next greater one is.
fn next_greater(values: &[u64]) -> Vec<usize> {
    let mut found = vec![0; values.len()];
    let mut open: Vec<usize> = Vec::new();
    for (at, value) in values.iter().enumerate() {
        while let Some(last) = open.pop_if(|last| values[*last] < *value) {
            found[last] = at - last;
        }
        open.push(at);
    }
    found
}

fn best_sum(values: &[u64]) -> i64 {
    let signed = values
        .iter()
        .map(|it| i64::try_from(*it).unwrap_or(0) - (1 << 19));
    let sums = signed.scan(0, |sum, value| {
        *sum = value.max(*sum + value);
        Some(*sum)
    });
    sums.max().unwrap_or_default()
}

fn main() -> ExitCode {
    let suite = Suite::default();
    let suite = beaten(
        suite,
        numbers("quicksort_by_the_first", "n * log(n)", |it| {
            quicksort(it, |_| 0);
        }),
    );
    let suite = beaten(
        suite,
        numbers("quicksort_by_the_middle", "n * log(n)", |it| {
            quicksort(it, |count| count / 2);
        }),
    );
    let suite = beaten(
        suite,
        numbers("quicksort_of_floats", "n * log(n)", |it| {
            let each = it
                .iter()
                .map(|it| f64::from(u32::try_from(*it).unwrap_or(0)));
            quicksort(&mut each.collect::<Vec<_>>(), |count| count - 1);
        }),
    );
    let suite = beaten(
        suite,
        numbers("tree_insert", "n * log(n)", |it| tree_insert(it)),
    );
    let suite = beaten(
        suite,
        numbers("count_different", "n", |it| count_different(it)),
    );
    let suite = beaten(suite, texts("longest_palindrome", "n", longest_palindrome));
    let suite = beaten(suite, spans("overlaps", "n * log(n)"));
    let suite = holds(
        suite,
        numbers("insertion_sort", "n^2", |it| insertion_sort(it)),
    );
    let suite = holds(
        suite,
        numbers("heap_sort", "n * log(n)", |it| heap_sort(it)),
    );
    let suite = holds(
        suite,
        numbers("sort", "n * log(n)", |it| it.sort_unstable()),
    );
    let suite = holds(suite, numbers("next_greater", "n", |it| next_greater(it)));
    let suite = holds(suite, numbers("best_sum", "n", |it| best_sum(it)));
    suite.main()
}
