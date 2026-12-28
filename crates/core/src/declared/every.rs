//! What only some of many calls cost.

use super::formula::Formula;
use super::reader::{ParseError, Reader};

/// What is added to the cost once in a number of calls, as where a buffer is full and is merged.
#[derive(Clone, Debug, PartialEq)]
pub struct Every {
    calls: f64,
    extra: Formula,
}

impl Every {
    /// Reads `(TAIL): merge(LEAF)`.
    pub(crate) fn read(from: &mut Reader<'_>) -> Result<Self, ParseError> {
        from.need("(", "`(`")?;
        let below_one = from.expected("a number of calls, at least 1");
        let calls = from.number()?;
        if calls < 1.0 {
            return Err(below_one);
        }
        from.need(")", "`)`")?;
        from.need(":", "`:`")?;
        let extra = Formula::read(from)?;
        Ok(Self { calls, extra })
    }

    /// In how many calls it is added once, on average.
    #[must_use]
    pub fn calls(&self) -> f64 {
        self.calls
    }

    /// What is added.
    #[must_use]
    pub fn extra(&self) -> &Formula {
        &self.extra
    }
}
