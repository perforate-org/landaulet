//! The sizes to measure a function at.

/// The sizes of one input.
#[derive(Clone, Debug, PartialEq)]
pub struct Sizes(landaulet_core::Sizes);

impl Sizes {
    pub(crate) fn new(sizes: landaulet_core::Sizes) -> Self {
        Self(sizes)
    }

    /// The size called `name` as a number of things, 0 if the input has no such size.
    #[must_use]
    #[expect(
        clippy::as_conversions,
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "a size is a count that was a whole number before it was an f64"
    )]
    pub fn count(&self, name: &str) -> u64 {
        self.share(name).round() as u64
    }

    /// The size called `name` as it is, 0 if the input has no such size: a share of hits.
    #[must_use]
    pub fn share(&self, name: &str) -> f64 {
        self.0.get(name).unwrap_or_default()
    }
}

/// The inputs to measure a function on, each by its sizes.
#[derive(Clone, Debug, PartialEq)]
pub struct Points(Vec<landaulet_core::Sizes>);

impl Points {
    /// One size at each of the values given.
    #[must_use]
    pub fn at(name: &str, values: impl IntoIterator<Item = f64>) -> Self {
        let sizes = values
            .into_iter()
            .map(|value| [(name, value)].into_iter().collect());
        Self(sizes.collect())
    }

    /// One size, doubled from `from` for as long as it is no more than `to`.
    #[must_use]
    pub fn doubling(name: &str, from: u32, to: u32) -> Self {
        let next = |size: &u32| size.checked_mul(2).filter(|size| *size > 0);
        let values = std::iter::successors(Some(from), next).take_while(|size| *size <= to);
        Self::at(name, values.map(f64::from))
    }

    /// Every input of these with every one of `other`, whose sizes have other names.
    #[must_use]
    pub fn by(&self, other: &Self) -> Self {
        let pairs = self
            .0
            .iter()
            .flat_map(|a| other.0.iter().map(move |b| a.iter().chain(b.iter())));
        Self(pairs.map(Iterator::collect).collect())
    }

    pub(crate) fn sizes(&self) -> &[landaulet_core::Sizes] {
        &self.0
    }
}
