//! Functions that go about a small input in another way than about a large one: landaulet finds out
//! where they switch, and where they should.
//!
//! ```sh
//! cargo landaulet measure --package landaulet-cli --example switches
//! ```

use std::hint::black_box;
use std::process::ExitCode;

use landaulet::{Bench, Declared, Measured, Points, Suite, cost, of};

/// The largest input that [`lookup`] goes through one by one, chosen long ago.
const SCAN_MAX: usize = 48;

/// The same, kept on purpose.
const KEPT_MAX: usize = 48;

/// Looks at one after the other.
#[cost(n)]
#[inline(never)]
fn scan(all: &[u64], wanted: u64) -> bool {
    all.iter().any(|it| *black_box(it) == wanted)
}

/// Halves what is left.
#[cost(log(n))]
#[inline(never)]
fn halve(all: &[u64], wanted: u64) -> bool {
    let (mut from, mut len) = (0, all.len());
    while len > 1 {
        let half = len / 2;
        if all
            .get(from + half)
            .is_some_and(|it| *black_box(it) <= wanted)
        {
            from += half;
        }
        len -= half;
    }
    all.get(from) == Some(&wanted)
}

/// One of the two, by a constant that it names.
#[cost(if n <= SCAN_MAX { scan(n) } else { halve(n) })]
#[inline(never)]
fn lookup(all: &[u64], wanted: u64) -> bool {
    if all.len() <= SCAN_MAX {
        scan(all, wanted)
    } else {
        halve(all, wanted)
    }
}

/// The same with a reason.
#[cost(
    if n <= KEPT_MAX { scan(n) } else { halve(n) },
    keep(KEPT_MAX): "a scan mispredicts no branch",
)]
#[inline(never)]
fn lookup_on_purpose(all: &[u64], wanted: u64) -> bool {
    if all.len() <= KEPT_MAX {
        scan(all, wanted)
    } else {
        halve(all, wanted)
    }
}

/// One of the two, up to `most` the first, of which nothing is said.
#[inline(never)]
fn either(all: &[u64], wanted: u64, most: usize) -> bool {
    if all.len() <= most {
        all.iter().any(|it| *black_box(it) == wanted)
    } else {
        halve(all, wanted)
    }
}

/// Whether one is there twice, by comparing each two.
#[inline(never)]
fn twice_by_pairs(all: &[u64]) -> bool {
    let mut before = all.iter().enumerate();
    before.any(|(at, it)| all.iter().take(at).any(|other| black_box(other) == it))
}

/// The same with a mark for each number that was there, all of which have to be cleared first.
#[inline(never)]
fn twice_by_marks(all: &[u64]) -> bool {
    let mut marks = [true; 1024];
    for mark in &mut marks {
        *black_box(mark) = false;
    }
    let mut numbers = all.iter().filter_map(|it| usize::try_from(*it).ok());
    numbers.any(|it| {
        let mark = marks.get_mut(it);
        mark.is_some_and(|mark| std::mem::replace(black_box(mark), true))
    })
}

/// Adds them up, eight at a time and then those that are left over one by one: no other way.
#[inline(never)]
fn sum_by_eight(all: &[u64]) -> u64 {
    let (steps, left) = all.as_chunks::<8>();
    let add = |sum: u64, it: &u64| sum.wrapping_add(*black_box(it));
    let left = left.iter().fold(0, add);
    steps.iter().fold(left, |sum, [first, ..]| add(sum, first))
}

/// Copies them, from 17 on to memory that it has to ask for: that costs more, but it has to.
#[inline(never)]
fn copy(all: &[u64]) -> u64 {
    let mut near = [0; 16];
    let mut far = Vec::new();
    let to = if all.len() <= near.len() {
        &mut near[..]
    } else {
        far.resize(all.len(), 0);
        &mut far[..]
    };
    for (to, from) in to.iter_mut().zip(all) {
        *to = *black_box(from);
    }
    black_box(to).iter().copied().max().unwrap_or_default()
}

/// Every even number up to twice as many.
fn evens(count: u64) -> Vec<u64> {
    (0..count).map(|at| at * 2).collect()
}

/// The sizes, every one of them asked for a number that is not there.
fn on(declared: Declared, call: impl Fn(&[u64], u64) -> bool + 'static) -> Measured {
    let sizes = Points::at("n", [4, 8, 16, 20, 32, 64, 128, 256].map(f64::from));
    let bench = Bench::new(declared, sizes, |sizes| evens(sizes.count("n"))).rounds(16);
    bench.run(move |all| call(all, 1))
}

fn main() -> ExitCode {
    let up_to = |name, most| {
        on(Declared::new(name, "log(n)"), move |all, wanted| {
            either(all, wanted, most)
        })
    };
    Suite::default()
        .with(on(of!(scan), scan))
        .with(on(of!(halve), halve))
        .with(on(of!(lookup), lookup))
        .with(on(of!(lookup_on_purpose), lookup_on_purpose))
        .with(up_to("switches_at_4", 4))
        .with(up_to("switches_at_12", 12))
        .with(up_to("switches_at_20", 20))
        .with(up_to("switches_at_100", 100))
        .with(up_to("never_scans", 0))
        .with(up_to("always_scans", 1000))
        .with(on(Declared::new("sum_by_eight", "n"), |all, _| {
            sum_by_eight(all) > 0
        }))
        .with(on(Declared::new("copy", "n"), |all, _| copy(all) > 0))
        .with(on(Declared::new("twice_by_pairs", "n^2"), |all, _| {
            twice_by_pairs(all)
        }))
        .with(on(Declared::new("twice_by_marks", "n"), |all, _| {
            twice_by_marks(all)
        }))
        .with(on(
            Declared::new("twice_from_17_by_marks", "n"),
            |all, _| {
                if all.len() <= 16 {
                    twice_by_pairs(all)
                } else {
                    twice_by_marks(all)
                }
            },
        ))
        .main()
}
