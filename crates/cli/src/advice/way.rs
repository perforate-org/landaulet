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
    #[serde(default)]
    pub(crate) bound: Bound,
    /// Where its cost is shown.
    pub(crate) source: Option<String>,
}

impl Way {
    /// The same, on the condition that what it is to do is this: `sorts all suffixes`.
    pub(crate) fn if_it(mut self, means: &str) -> Self {
        self.only_if = Some(match self.only_if {
            Some(also) => format!("it {means} and {also}"),
            None => format!("it {means}"),
        });
        self
    }
}

/// What the cost of a way holds for.
#[derive(Clone, Copy, Default, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Bound {
    /// Every input.
    #[default]
    Worst,
    /// The mean over the random choices that it makes, as those of a hash function or a pivot.
    /// It can cost more.
    Expected,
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
    /// How probable it is that the function solves the problem, if that is only a guess.
    pub(crate) guessed: Option<f64>,
}

/// Whether an order is below another, and not the same.
pub(crate) fn is_lower(order: &Order, than: &Order) -> bool {
    order.is_within(than) && !than.is_within(order)
}
