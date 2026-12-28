//! The file of costs: what each function was measured to cost, and what it declared.
//!
//! The standard libraries' costs, which landaulet brings along, are such files too.

use std::collections::BTreeMap;
use std::path::Path;

use landaulet_core::{Case, Cost, Declaration, DeclarationError, Piece, Point, Sizes};
use landaulet_protocol::Declared;
use serde::{Deserialize, Serialize};

use crate::Failure;

/// The costs of the functions of a program or a library.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub(crate) struct Record {
    pub(crate) functions: BTreeMap<String, Entry>,
}

/// The cost of one function.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) struct Entry {
    declares: Declared,
    average: Costs,
    #[serde(default, skip_serializing_if = "Costs::is_empty")]
    worst: Costs,
    /// Each of many calls in a row.
    #[serde(default, skip_serializing_if = "Costs::is_empty")]
    amortized: Costs,
}

/// What a function costs in one case.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub(crate) struct Costs {
    /// The formulas, by rising size.
    ranges: Vec<Range>,
    /// The measurements, each under its sizes. A later one is set against that of the same sizes: a
    /// formula is off by some percent itself.
    measured: BTreeMap<String, f64>,
}

/// The cost over a part of the sizes measured.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) struct Range {
    /// The largest input of the part.
    to: BTreeMap<String, f64>,
    #[serde(with = "formula")]
    cost: Cost,
}

impl Costs {
    pub(crate) fn new<'a>(ranges: Vec<Range>, points: impl Iterator<Item = &'a Point>) -> Self {
        let measured = points.map(|point| (point.sizes().to_string(), point.cost()));
        Self {
            ranges,
            measured: measured.collect(),
        }
    }

    fn is_empty(&self) -> bool {
        self.ranges.is_empty() && self.measured.is_empty()
    }
}

impl Record {
    pub(crate) fn read(path: &Path) -> Result<Self, Failure> {
        let text = std::fs::read_to_string(path);
        let text = text.map_err(|error| format!("{}: {error}", path.display()))?;
        Ok(serde_json::from_str(&text).map_err(|error| format!("{}: {error}", path.display()))?)
    }

    pub(crate) fn write(&self, path: &Path) -> Result<(), Failure> {
        std::fs::write(path, serde_json::to_string_pretty(self)? + "\n")?;
        Ok(())
    }

    /// The costs of a language's standard library, empty for a language that has none yet.
    pub(crate) fn of_language(language: &str) -> Result<Self, Failure> {
        match language {
            "rust" => Ok(serde_json::from_str(include_str!("../costs/rust.json"))?),
            _ => Ok(Self::default()),
        }
    }
}

impl Entry {
    pub(crate) fn new(declares: Declared, costs: impl Fn(Case) -> Costs) -> Self {
        Self {
            declares,
            average: costs(Case::Average),
            worst: costs(Case::Worst),
            amortized: costs(Case::Amortized),
        }
    }

    fn costs(&self, case: Case) -> &Costs {
        match case {
            Case::Average => &self.average,
            Case::Worst => &self.worst,
            Case::Amortized => &self.amortized,
        }
    }

    /// What it declared, with every size that it was measured at.
    pub(crate) fn declaration(&self, name: &str) -> Result<Declaration, DeclarationError> {
        let ranges = self.average.ranges.iter().chain(&self.worst.ranges).take(1);
        let sizes = ranges.flat_map(|range| range.to.keys()).map(String::as_str);
        Ok(self.declares.read(name)?.on(sizes))
    }

    /// The cost for large inputs. Where the dearest input was not measured, nothing is known of
    /// its cost.
    pub(crate) fn at_large(&self, case: Case) -> Option<Cost> {
        self.costs(case)
            .ranges
            .last()
            .map(|range| range.cost.clone())
    }

    /// The cost at an input: that of the first part of the range that reaches it.
    pub(crate) fn at(&self, case: Case, sizes: &Sizes) -> Option<Cost> {
        self.range(case, sizes).map(|range| range.cost.clone())
    }

    /// What it was measured to cost at just these sizes.
    pub(crate) fn measured(&self, case: Case, sizes: &Sizes) -> Option<f64> {
        self.costs(case).measured.get(&sizes.to_string()).copied()
    }

    fn range(&self, case: Case, sizes: &Sizes) -> Option<&Range> {
        let ranges = &self.costs(case).ranges;
        let reaches = |range: &&Range| {
            sizes
                .iter()
                .all(|(name, size)| range.to.get(name).is_none_or(|to| size <= *to))
        };
        ranges.iter().find(reaches).or(ranges.last())
    }
}

impl Range {
    pub(crate) fn new(to: &Sizes, cost: Cost) -> Self {
        let to = to.iter().map(|(name, size)| (name.to_owned(), size));
        Self {
            to: to.collect(),
            cost,
        }
    }

    pub(crate) fn of(piece: &Piece) -> Option<Self> {
        let fit = piece.shape().closest()?;
        Some(Self::new(piece.to(), fit.cost().clone()))
    }
}

/// A cost is written as a formula.
mod formula {
    use landaulet_core::{Cost, Formula};
    use serde::{Deserialize, Deserializer, Serializer, de};

    pub(super) fn serialize<S: Serializer>(cost: &Cost, to: S) -> Result<S::Ok, S::Error> {
        to.collect_str(cost)
    }

    pub(super) fn deserialize<'de, D: Deserializer<'de>>(from: D) -> Result<Cost, D::Error> {
        let formula: Formula = String::deserialize(from)?
            .parse()
            .map_err(de::Error::custom)?;
        Ok(formula.own().clone())
    }
}
