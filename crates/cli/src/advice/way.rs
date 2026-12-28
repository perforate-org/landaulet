//! What a function could do for less.

use landaulet_core::{Call, Order, Sizes};
use serde::Deserialize;

/// What to do instead, in words.
#[derive(Clone, Deserialize)]
pub(crate) struct Way {
    pub(crate) how: String,
    /// What must hold, if anything, which no measurement can tell.
    #[serde(rename = "if")]
    pub(crate) only_if: Option<String>,
}

/// A way to make a function cost less.
pub(crate) struct Advice {
    /// What can be done in another way: many calls, or the problem that the function solves, as if
    /// that were a call.
    pub(crate) call: Call,
    pub(crate) way: Way,
    /// How what the calls cost grows now, and how it would.
    pub(crate) from: Order,
    pub(crate) to: Order,
    /// The inputs measured, each with the share of its cost that would be saved, the dearest last.
    /// Empty where that is not known.
    pub(crate) saves: Vec<(Sizes, f64)>,
}

/// Whether an order is below another, and not the same.
pub(crate) fn is_lower(order: &Order, than: &Order) -> bool {
    order.is_within(than) && !than.is_within(order)
}
