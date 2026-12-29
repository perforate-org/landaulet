//! Deterministic resource metrics that a function can declare alongside instructions.

use std::fmt;

/// A named deterministic resource metric that a function can declare a cost for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[non_exhaustive]
pub enum Metric {
    /// L1 instruction and data cache misses (`I1mr + D1mr + D1mw`).
    L1Misses,
    /// Last-level cache misses (`ILmr + DLmr + DLmw`).
    LlMisses,
    /// Conditional and indirect branches executed (`Bc + Bi`).
    Branches,
    /// Conditional and indirect branch mispredictions (`Bcm + Bim`).
    Mispredicts,
    /// Peak heap memory usage in bytes.
    Space,
    /// Heap allocation count.
    Allocs,
}

impl Metric {
    /// Parses a metric name as written in a declaration or CLI flag.
    #[must_use]
    pub fn parse(name: &str) -> Option<Self> {
        match name {
            "l1_misses" => Some(Self::L1Misses),
            "ll_misses" => Some(Self::LlMisses),
            "branches" => Some(Self::Branches),
            "mispredicts" => Some(Self::Mispredicts),
            "space" => Some(Self::Space),
            "allocs" => Some(Self::Allocs),
            _ => None,
        }
    }

    /// The canonical name of this metric as written in declarations and reports.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::L1Misses => "l1_misses",
            Self::LlMisses => "ll_misses",
            Self::Branches => "branches",
            Self::Mispredicts => "mispredicts",
            Self::Space => "space",
            Self::Allocs => "allocs",
        }
    }
}

impl fmt::Display for Metric {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        out.write_str(self.as_str())
    }
}
