//! Declares what Rust functions cost, and runs them for `landaulet` to measure.
//!
//! A function declares how its cost grows; how many instructions that takes is measured, not
//! written down:
//!
//! ```
//! use landaulet::cost;
//!
//! // The worst grows as the average does: `worst` is left out.
//! #[cost(log(y.len))]
//! fn look(y: &[u64], key: u64) -> bool {
//!     y.binary_search(&key).is_ok()
//! }
//!
//! #[cost(x.len, worst: x.len^2)]
//! fn sort(x: &mut [u64]) {
//!     # x.sort_unstable();
//! }
//!
//! // Nobody knows the worst.
//! #[cost(text.len, worst: ?)]
//! fn parse(text: &str) -> usize {
//!     # text.len()
//! }
//!
//! // A caller names what it calls, with the sizes in the order the callee first names them.
//! #[cost(sort(x.len) + x.len * look(y.len))]
//! fn count(x: &mut [u64], y: &[u64]) -> usize {
//!     sort(x);
//!     x.iter().filter(|key| look(y, **key)).count()
//! }
//!
//! // Another way for larger inputs. A name in capitals, or with `::`, is a constant.
//! const FEW: usize = 32;
//!
//! #[cost(if y.len <= FEW { y.len } else { log(y.len) })]
//! fn find(y: &[u64], key: u64) -> bool {
//!     if y.len() <= FEW { y.contains(&key) } else { look(y, key) }
//! }
//! ```
//!
//! The first cost is the average over the usual inputs. After it can come:
//!
//! - `worst: n`, for the dearest input of a size.
//! - `amortized: 1`, for each of many calls made in a row, where a single one can cost more, as with
//!   `Vec::push`. The average can then be left out.
//! - `expected: 1`, in place of the average: the mean over random choices that the function makes
//!   itself, whatever the input, as with a hash map with a random seed.
//! - `max: 2000`, the most instructions that a call takes on average, or each of many in a row.
//! - `fixed: 500`, the most instructions that a call takes whatever the size of the input.
//! - `half: 22`, the greatest n½: the size at which the growing part costs as much as the fixed one.
//! - `name: Table::get`, the function's name in other formulas, where it is not enough by itself.
//!
//! A driver is a program that says how to build the input of each function:
//!
//! ```no_run
//! use landaulet::{Bench, Points, Suite, of};
//! # #[landaulet::cost(log(y.len))]
//! # fn look(y: &[u64], key: u64) -> bool { y.binary_search(&key).is_ok() }
//!
//! fn main() -> std::process::ExitCode {
//!     let look = Bench::new(of!(look), Points::doubling("y.len", 64, 65_536), |sizes| {
//!         ((0..sizes.count("y.len")).collect::<Vec<u64>>(), 0)
//!     });
//!     let look = look.fresh(|(y, key)| *key = (*key + 7919) % y.len() as u64);
//!     Suite::default().with(look.run(|(y, key)| look_up(y, *key))).main()
//! }
//! # fn look_up(y: &[u64], key: u64) -> bool { look(y, key) }
//! ```
//!
//! `landaulet measure -- path/to/driver` then measures it.
//!
//! With `default-features = false`, the crate is `#![no_std]` (no `alloc` required) and exposes
//! [`cost`], [`of`], [`Declared`], and [`Constant`] so `no_std` libraries can annotate functions
//! directly.

#![cfg_attr(not(feature = "std"), no_std)]

#[cfg(feature = "std")]
pub mod adapt;
#[cfg(feature = "std")]
mod bench;
mod declared;
#[cfg(feature = "std")]
mod instead;
#[cfg(feature = "std")]
mod metrics;
#[cfg(feature = "std")]
mod points;
#[cfg(feature = "std")]
mod search;
#[cfg(feature = "std")]
mod states;
#[cfg(feature = "std")]
mod suite;

#[cfg(feature = "std")]
pub use bench::{Bench, Measured};
pub use declared::{Constant, Declared};
/// Declares what a function costs: see the [crate](self).
pub use landaulet_macros::cost;
/// The [`Declared`] cost of a function that has the [`cost`] attribute: `of!(look)`,
/// `of!(Table::get)`.
pub use landaulet_macros::of;
#[cfg(feature = "std")]
pub use metrics::{is_counting, record};
#[cfg(feature = "std")]
pub use points::{Points, Sizes};
#[cfg(feature = "std")]
pub use search::{Node, node, useful};
#[cfg(feature = "std")]
pub use states::state;
#[cfg(feature = "std")]
pub use suite::Suite;

/// Returns whether the current thread is inside a `driver count` run (always `false` under `no_std`).
#[cfg(not(feature = "std"))]
#[inline]
#[must_use]
pub const fn is_counting() -> bool {
    false
}

/// Records a deterministic domain metric value (compiled away to a no-op under `no_std`).
#[cfg(not(feature = "std"))]
#[inline]
pub fn record(_metric: &str, _value: u64) {}

/// Says that the function got to a state of its problem (compiled away to a no-op under `no_std`).
#[cfg(not(feature = "std"))]
#[inline]
pub fn state<K: Eq + core::hash::Hash + 'static>(_key: K) {}

/// A node of a search (nothing under `no_std`).
#[cfg(not(feature = "std"))]
#[derive(Debug)]
#[must_use]
#[non_exhaustive]
pub struct Node;

/// Says that a search got to a node (compiled away to a no-op under `no_std`).
#[cfg(not(feature = "std"))]
#[inline]
pub const fn node() -> Node {
    Node
}

/// Says that a search found a result (compiled away to a no-op under `no_std`).
#[cfg(not(feature = "std"))]
#[inline]
pub const fn useful() {}

/// Runs measurement-only ("ghost") code solely during `driver count` (`--backend driver`).
///
/// With `default-features = false` (production / `no_std` builds), the entire block is erased at
/// compile time: none of its expressions are evaluated or emitted into the binary.
#[cfg(feature = "std")]
#[macro_export]
macro_rules! ghost {
    ($($body:tt)*) => {
        if $crate::is_counting() {
            $($body)*
        }
    };
}

/// Runs measurement-only ("ghost") code solely during `driver count` (`--backend driver`).
///
/// With `default-features = false` (production / `no_std` builds), the entire block is erased at
/// compile time: none of its expressions are evaluated or emitted into the binary.
#[cfg(not(feature = "std"))]
#[macro_export]
macro_rules! ghost {
    ($($body:tt)*) => {};
}
