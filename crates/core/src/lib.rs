//! What a function costs, as a formula in the sizes of its input.
//!
//! - [`Cost`] is a sum of terms such as `9 * n * log2(n) + 14`, and [`Order`] is what is left of it
//!   for large inputs.
//! - [`Formula`] is a cost as a person writes it, which may name other functions:
//!   `sort(m) + m * look(n)`.
//! - [`Declaration`] is what a function says it costs: on average, at worst, and each time when it
//!   is called many times in a row. It may change with the size of the input.
//! - [`explore`] and [`pieces`] find the formula that measurements follow, and say so when several
//!   follow them equally well.
//! - [`explain`] sets the measurements of a function against the functions it calls.
//! - A [`Rule`] is a known way to do for less what many calls of a function do.
//!
//! Nothing here knows of a programming language or of how a cost was counted.

mod compose;
mod cost;
mod declared;
mod math;
mod measured;
mod monomial;
mod notation;
mod order;
mod sizes;

pub use compose::{Explained, explain};
pub use cost::{Cost, SubstituteError};
pub use declared::class::Class;
pub use declared::declaration::{Case, Declaration, DeclarationError, Kept, Limits, Mean, Problem};
pub use declared::every::Every;
pub use declared::formula::{Call, ExpandError, Formula};
pub use declared::metric::Metric;
pub use declared::ranged::{End, Ranged};
pub use declared::reader::ParseError;
pub use declared::rule::{Rule, RuleError};
pub use math::Math;
pub use measured::bound::Bound;
pub use measured::fit::{Fit, Shape, TOLERANCE, explore, explore_with};
pub use measured::next::{apart, beside, between};
pub use measured::peak::peaks;
pub use measured::piece::{Piece, pieces, pieces_with};
pub use measured::point::{Point, varying};
pub use measured::scatter::outgrows;
pub use measured::split::split;
pub use monomial::Monomial;
pub use notation::number;
pub use order::Order;
pub use sizes::{MissingSize, Sizes};
