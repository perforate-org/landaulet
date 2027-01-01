//! What a function does with an input that it is to keep secret.

use crate::measured::tried::secret::{Found, Secrecy, Why};
use crate::outcome::Outcome;

impl Secrecy {
    /// Whether it breaks its word. One that cannot be looked at here does not, but one whose secret
    /// has to be named otherwise does: that is for whoever declares it to put right.
    pub(crate) fn outcome(&self) -> Outcome {
        match self.found {
            Found::Leaks(_) | Found::Unchecked(Why::Unknown(_)) => Outcome::Broken,
            Found::Same { .. } | Found::Unchecked(_) => Outcome::Holds,
        }
    }
}
