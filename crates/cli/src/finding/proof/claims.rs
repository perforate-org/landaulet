//! What landaulet asks a prover, and what that answers.
//!
//! A prover is any program, in any language, that reads a [`Claims`] as JSON from its standard input,
//! and prints an [`Answer`] for each function in the source, by the function's name.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

/// How many steps do the functions in this source take at most?
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub(crate) struct Claims {
    /// A path: what may be there is up to the prover.
    source: String,
    /// The one function to look at. Null for all.
    only: Option<String>,
    /// How functions are measured to grow, each as formulas: what to try first.
    measured: BTreeMap<String, Vec<String>>,
}

impl Claims {
    /// Of all functions in the source, or of `only` one. `measured` has formulas by function.
    pub(crate) fn new(
        source: &str,
        only: Option<&str>,
        measured: impl IntoIterator<Item = (String, Vec<String>)>,
    ) -> Self {
        Self {
            source: source.to_owned(),
            only: only.map(str::to_owned),
            measured: measured.into_iter().collect(),
        }
    }
}

/// What a prover can say of a function, whatever it is given.
///
/// A step is the entry of a function or a turn of a loop, those of the functions called too. The
/// standard library takes one for each element that it goes over.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Answer {
    /// It takes no more steps than that, wherever each size is 1 or more.
    Proved {
        /// A formula in its sizes, without calls: `log2(xs.len) + 3`.
        bound: String,
    },
    /// It never ends for some input.
    Endless {
        /// That input, for a person to read.
        input: String,
    },
    /// No bound was found, which does not say that there is none.
    Unproved {
        /// What bounds were looked for, as `n * log2(n)`, each with why none was found.
        tried: BTreeMap<String, String>,
    },
    /// The prover does not understand the function.
    Unsupported {
        /// What it is that is not understood.
        why: String,
    },
}
