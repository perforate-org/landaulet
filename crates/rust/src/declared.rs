//! The formulas that the attribute leaves beside a function.

/// The cost that a function declares, as written.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Declared {
    name: &'static str,
    average: &'static str,
    worst: Option<&'static str>,
    amortized: Option<&'static str>,
}

impl Declared {
    /// A declaration for a function that cannot have the attribute.
    #[must_use]
    pub const fn new(
        name: &'static str,
        average: &'static str,
        worst: Option<&'static str>,
        amortized: Option<&'static str>,
    ) -> Self {
        Self {
            name,
            average,
            worst,
            amortized,
        }
    }

    /// The function's name.
    #[must_use]
    pub const fn name(&self) -> &'static str {
        self.name
    }

    pub(crate) fn formulas(&self) -> landaulet_protocol::Declared {
        landaulet_protocol::Declared::new(self.average, self.worst, self.amortized)
    }
}
