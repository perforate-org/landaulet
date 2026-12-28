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
//!
//! Nothing here knows of a programming language or of how a cost was counted.

mod compose;
mod cost;
mod declaration;
mod fit;
mod formula;
mod monomial;
mod notation;
mod order;
mod parse;
mod solve;

pub use compose::{Explained, explain};
pub use cost::{Cost, SubstituteError};
pub use declaration::{Case, Declaration, DeclarationError, End, Limits, Mean, Ranged};
pub use fit::{
    Bound, Fit, Piece, Point, Shape, TOLERANCE, beside, between, explore, peaks, pieces,
};
pub use formula::{Call, ExpandError, Formula, ParseError};
pub use monomial::{MissingSize, Monomial, Sizes};
pub use notation::{Math, number};
pub use order::Order;
