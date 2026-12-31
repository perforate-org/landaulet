//! Deterministic resource metrics that a function can declare alongside instructions.

use std::fmt;

/// A named deterministic resource metric that a function can declare a cost for.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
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
    /// Heap memory usage in bytes.
    Space,
    /// Heap allocation count.
    Allocs,
    /// How often the function got to a state of the problem it solves, as each call of a recursion
    /// does.
    Calls,
    /// How many different states those were.
    States,
    /// How often a state was solved: the calls without those that only looked up its result.
    Solved,
    /// How many nodes of a search the function visited.
    Nodes,
    /// How many of those led to a result, or are on the way to one that did.
    Live,
    /// How many elements the calls of a function went through in data that was the same for several.
    Scanned,
    /// How many elements that data holds.
    Elements,
    /// Any user-defined deterministic domain metric (e.g. `message_bytes`, `queries`, `pages_read`).
    Custom(String),
}

impl Metric {
    /// Parses a built-in metric name as written in a bare declaration label (e.g. `space: n`).
    #[must_use]
    pub fn parse(name: &str) -> Option<Self> {
        match name {
            "l1_misses" => Some(Self::L1Misses),
            "ll_misses" => Some(Self::LlMisses),
            "branches" => Some(Self::Branches),
            "mispredicts" => Some(Self::Mispredicts),
            "space" => Some(Self::Space),
            "allocs" => Some(Self::Allocs),
            "calls" => Some(Self::Calls),
            "states" => Some(Self::States),
            "solved" => Some(Self::Solved),
            "nodes" => Some(Self::Nodes),
            "live" => Some(Self::Live),
            "scanned" => Some(Self::Scanned),
            "elements" => Some(Self::Elements),
            _ => None,
        }
    }

    /// Parses either a built-in metric or a custom lowercase ASCII metric name
    /// (as written in `metric(message_bytes): n` or `--metric queries`).
    #[must_use]
    pub fn parse_custom(name: &str) -> Option<Self> {
        if let Some(builtin) = Self::parse(name) {
            return Some(builtin);
        }
        let mut bytes = name.bytes();
        let first = bytes.next()?;
        let valid_first = first.is_ascii_lowercase();
        let valid_rest = bytes.all(|b| matches!(b, b'a'..=b'z' | b'0'..=b'9' | b'_'));
        (valid_first && valid_rest).then(|| Self::Custom(name.to_owned()))
    }

    /// The canonical name of this metric as written in declarations and reports.
    #[must_use]
    pub fn as_str(&self) -> &str {
        match self {
            Self::L1Misses => "l1_misses",
            Self::LlMisses => "ll_misses",
            Self::Branches => "branches",
            Self::Mispredicts => "mispredicts",
            Self::Space => "space",
            Self::Allocs => "allocs",
            Self::Calls => "calls",
            Self::States => "states",
            Self::Solved => "solved",
            Self::Nodes => "nodes",
            Self::Live => "live",
            Self::Scanned => "scanned",
            Self::Elements => "elements",
            Self::Custom(name) => name.as_str(),
        }
    }
}

impl fmt::Display for Metric {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        out.write_str(self.as_str())
    }
}
