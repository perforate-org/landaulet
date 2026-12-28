//! What the program ends with.

/// Whether every function costs what it declares.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Outcome {
    Holds,
    Broken,
}

impl FromIterator<Outcome> for Outcome {
    /// Whether all of them hold.
    fn from_iter<I: IntoIterator<Item = Self>>(outcomes: I) -> Self {
        if outcomes.into_iter().any(|outcome| outcome == Self::Broken) {
            Self::Broken
        } else {
            Self::Holds
        }
    }
}
