//! What a function is given that can be put in its place.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

/// The values of a sequence, in order.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Values {
    /// Whole numbers.
    Integers(Vec<i64>),
    /// Other numbers.
    Numbers(Vec<f64>),
    /// Characters.
    Text(String),
    /// Anything else that can be sorted: for each, how many of those that the driver's own input
    /// has come before it. In another input, the rank stands for the one that has it there.
    Ranks(Vec<u32>),
}

/// The sequences in an input of a function, each by its name.
pub type Given = BTreeMap<String, Values>;
