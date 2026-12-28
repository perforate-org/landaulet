//! A function that calls others, and how its cost is made up of theirs:
//!
//! ```sh
//! cargo build --release --example lookup
//! landaulet measure -- target/release/examples/lookup
//! ```

use std::process::ExitCode;

use landaulet::{Bench, Points, Suite, cost, of};

/// How many of `x` are in `y`, which is sorted.
#[cost(average = "x.len * look(y.len)")]
#[inline(never)]
fn count(x: &[u64], y: &[u64]) -> usize {
    x.iter().filter(|key| look(y, **key)).count()
}

#[cost(average = "slice::binary_search(y.len)")]
#[inline(never)]
fn look(y: &[u64], key: u64) -> bool {
    y.binary_search(&key).is_ok()
}

/// The numbers of `x` that are in `y`, in order.
#[cost(average = "slice::sort_unstable(x.len) + x.len * look(y.len) + x.len * Vec::push(x.len)")]
#[inline(never)]
fn common(x: &mut [u64], y: &[u64]) -> Vec<u64> {
    x.sort_unstable();
    let mut common = Vec::new();
    for key in x {
        if look(y, *key) {
            common.push(*key);
        }
    }
    common
}

/// `count` numbers spread over 0 to `4 * count`, every fourth of which is in [`table`].
fn numbers(count: u64) -> Vec<u64> {
    let end = count.saturating_mul(4).max(1);
    let spread = |at: u64| at.wrapping_mul(0x9e37_79b9_7f4a_7c15).rotate_left(31);
    (0..count)
        .filter_map(|at| spread(at).checked_rem(end))
        .collect()
}

fn table(count: u64) -> Vec<u64> {
    (0..count).map(|at| at.saturating_mul(4)).collect()
}

fn main() -> ExitCode {
    let lengths = Points::doubling("y.len", 256, 65_536);
    let both = Points::at("x.len", [64.0, 256.0, 1024.0, 4096.0])
        .by(&Points::at("y.len", [256.0, 1024.0, 4096.0, 16_384.0]));
    let look = Bench::new(of!(look), lengths, |sizes| {
        let len = sizes.count("y.len");
        (table(len), numbers(len), 0)
    });
    let look = look.fresh(|(_, keys, key)| {
        keys.rotate_left(1);
        *key = keys.first().copied().unwrap_or_default();
    });
    let input = |sizes: &landaulet::Sizes| {
        let (x, y) = (sizes.count("x.len"), sizes.count("y.len"));
        let end = y.saturating_mul(4).max(1);
        let keys: Vec<_> = numbers(x)
            .iter()
            .map(|key| key.wrapping_mul(2_654_435_761))
            .collect();
        let keys: Vec<_> = keys.iter().filter_map(|key| key.checked_rem(end)).collect();
        (keys.clone(), keys, table(y))
    };
    let count = Bench::new(of!(count), both.clone(), input).rounds(4);
    let common = Bench::new(of!(common), both, input).rounds(4);
    let common = common.fresh(|(keys, x, _)| x.clone_from(keys));
    Suite::default()
        .with(look.run(|(y, _, key)| self::look(y, *key)))
        .with(count.run(|(_, x, y)| self::count(x, y)))
        .with(common.run(|(_, x, y)| self::common(x, y)))
        .main()
}
