//! Declares what Rust functions cost, and runs them for `landaulet` to measure.
//!
//! A function declares how its cost grows; how many instructions that takes is measured, not
//! written down:
//!
//! ```
//! use landaulet::cost;
//!
//! // The worst grows as the average does: `worst` is left out.
//! #[cost(average = "log2(y.len)")]
//! fn look(y: &[u64], key: u64) -> bool {
//!     y.binary_search(&key).is_ok()
//! }
//!
//! #[cost(average = "x.len", worst = "x.len^2")]
//! fn sort(x: &mut [u64]) {
//!     # x.sort_unstable();
//! }
//!
//! // Nobody knows the worst.
//! #[cost(average = "text.len", worst = "unknown")]
//! fn parse(text: &str) -> usize {
//!     # text.len()
//! }
//!
//! // A caller names what it calls, with the sizes in the order the callee first names them.
//! #[cost(average = "sort(x.len) + x.len * look(y.len)")]
//! fn count(x: &mut [u64], y: &[u64]) -> usize {
//!     sort(x);
//!     x.iter().filter(|key| look(y, **key)).count()
//! }
//! ```
//!
//! `amortized` is what each call costs at most when many are made in a row, where a single one
//! can cost more, as with `Vec::push`. `name` replaces the function's own name.
//!
//! A driver is a program that says how to build the input of each function:
//!
//! ```no_run
//! use landaulet::{Bench, Points, Suite, of};
//! # #[landaulet::cost(average = "log2(y.len)")]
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

mod bench;
mod declared;
mod points;
mod suite;

pub use bench::{Bench, Measured};
pub use declared::Declared;
/// Declares what a function costs: see the [crate](self).
pub use landaulet_macros::cost;
/// The [`Declared`] cost of a function that has the [`cost`] attribute: `of!(look)`,
/// `of!(Table::get)`.
pub use landaulet_macros::of;
pub use points::{Points, Sizes};
pub use suite::Suite;
