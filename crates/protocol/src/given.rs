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

/// What a run puts into the input each time that it is readied.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Instead {
    /// Other values for the sequences named, for a driver that knows what its inputs are made of.
    Values(Given),
    /// Bytes where they lie in memory, for one that does not.
    Bytes(Vec<Patch>),
}

/// Bytes to put into memory, and how to get there from where the input starts: so many bytes on, to
/// where what is there points, so many bytes on from there, and so forth. The last step only goes on.
pub type Patch = (Vec<u64>, Vec<u8>);
