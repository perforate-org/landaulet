//! How large an input is.

use std::collections::BTreeMap;
use std::fmt;

/// The sizes of one input, by name.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Sizes(BTreeMap<String, f64>);

impl Sizes {
    /// The size called `name`, if the input has one.
    #[must_use]
    pub fn get(&self, name: &str) -> Option<f64> {
        self.0.get(name).copied()
    }

    /// The size called `name`.
    pub(crate) fn of(&self, name: &str) -> Result<f64, MissingSize> {
        self.get(name).ok_or_else(|| MissingSize(name.to_owned()))
    }

    /// Every size and its name, by name.
    pub fn iter(&self) -> impl Iterator<Item = (&str, f64)> {
        self.0.iter().map(|(name, &size)| (name.as_str(), size))
    }
}

impl<N: Into<String>> FromIterator<(N, f64)> for Sizes {
    fn from_iter<I: IntoIterator<Item = (N, f64)>>(sizes: I) -> Self {
        Self(
            sizes
                .into_iter()
                .map(|(name, size)| (name.into(), size))
                .collect(),
        )
    }
}

impl fmt::Display for Sizes {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (at, (name, size)) in self.iter().enumerate() {
            let comma = if at == 0 { "" } else { ", " };
            write!(out, "{comma}{name} = {size}")?;
        }
        Ok(())
    }
}

/// A formula names a size that the input does not have.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
#[error("the input has no size `{0}`")]
pub struct MissingSize(String);
