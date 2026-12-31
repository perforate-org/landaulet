//! Which cost of a function, or number that it promises, is meant, and how it stands.

use serde::{Deserialize, Serialize};

/// Which cost is meant.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Of {
    /// Over the usual inputs.
    Average,
    /// Over the function's own random choices, whatever the input.
    Expected,
    Worst,
    /// Each of many calls in a row.
    Amortized,
    Metric(String),
}

/// How the measurements of all inputs stand to what is declared, the worst last.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Stands {
    /// There is no measurement, or nothing is declared.
    #[default]
    Unchecked,
    Holds,
    Unsettled,
    Broken,
}

/// What a number is the most of.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Limited {
    /// The cost of a call, on average or in a row.
    Max,
    /// The size at which the growing part costs as much as the fixed one.
    Half,
    /// The part that a call costs whatever its input.
    Fixed,
}
