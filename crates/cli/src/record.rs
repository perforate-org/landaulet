//! The file of costs: what each function was measured to cost, and what it declared.
//!
//! The standard libraries' costs, which landaulet brings along, are such files too.

use std::collections::BTreeMap;
use std::path::Path;

use landaulet_core::{Case, Cost, MissingSize, Piece, Point, Sizes};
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
    pub(crate) declares: Declared,
    pub(crate) average: Vec<Range>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) worst: Vec<Range>,
    /// Each of many calls in a row.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) amortized: Vec<Range>,
}

/// The cost over a part of the sizes measured.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) struct Range {
    /// The largest input of the part.
    to: BTreeMap<String, f64>,
    #[serde(with = "formula")]
    cost: Cost,
    /// How many times the formula the dearest measurement was, which no formula meets exactly.
    #[serde(default = "exactly", skip_serializing_if = "is_exact")]
    up_to: f64,
    /// The single sizes, in this part or one before, that cost more than those beside them.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    peaks: Vec<Peak>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct Peak {
    at: BTreeMap<String, f64>,
    cost: f64,
}

fn exactly() -> f64 {
    1.0
}

#[expect(
    clippy::trivially_copy_pass_by_ref,
    reason = "serde passes a reference"
)]
fn is_exact(up_to: &f64) -> bool {
    *up_to <= 1.0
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
    fn ranges(&self, case: Case) -> &[Range] {
        match case {
            Case::Average => &self.average,
            Case::Worst => &self.worst,
            Case::Amortized => &self.amortized,
        }
    }

    /// The names of the sizes it was measured at.
    pub(crate) fn sizes(&self) -> impl Iterator<Item = &str> {
        let ranges = self.average.iter().chain(&self.worst).take(1);
        ranges.flat_map(|range| range.to.keys()).map(String::as_str)
    }

    /// The cost for large inputs. Where the dearest input was not measured, nothing is known of
    /// its cost.
    pub(crate) fn at_large(&self, case: Case) -> Option<Cost> {
        self.ranges(case).last().map(|range| range.cost.clone())
    }

    /// The cost at an input: that of the first part of the range that reaches it.
    pub(crate) fn at(&self, case: Case, sizes: &Sizes) -> Option<Cost> {
        self.range(case, sizes).map(|range| range.cost.clone())
    }

    /// The most that it cost at an input.
    pub(crate) fn most(&self, case: Case, sizes: &Sizes) -> Option<Cost> {
        let plain = plain(sizes);
        let mut peaks = self.ranges(case).iter().flat_map(|range| &range.peaks);
        if let Some(peak) = peaks.find(|peak| peak.at == plain) {
            return Some(Cost::constant(peak.cost));
        }
        let range = self.range(case, sizes)?;
        Some(range.cost.times(&Cost::constant(range.up_to)))
    }

    fn range(&self, case: Case, sizes: &Sizes) -> Option<&Range> {
        let ranges = self.ranges(case);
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
        Self {
            to: plain(to),
            cost,
            up_to: exactly(),
            peaks: Vec::new(),
        }
    }

    pub(crate) fn with_peaks(self, peaks: &[Point]) -> Self {
        let peak = |point: &Point| Peak {
            at: plain(point.sizes()),
            cost: point.cost(),
        };
        Self {
            peaks: peaks.iter().map(peak).collect(),
            ..self
        }
    }

    /// The cost with how far above it any of the measurements is.
    pub(crate) fn up_to<'a>(
        self,
        points: impl Iterator<Item = &'a Point>,
    ) -> Result<Self, MissingSize> {
        let mut up_to = exactly();
        for point in points {
            let times = point.cost() / self.cost.eval(point.sizes())?.max(1.0);
            up_to = times.max(up_to);
        }
        Ok(Self {
            up_to: (up_to * 1000.0).ceil() / 1000.0,
            ..self
        })
    }

    pub(crate) fn of(piece: &Piece) -> Option<Self> {
        let fit = piece.shape().closest()?;
        Some(Self::new(piece.to(), fit.cost().clone()))
    }
}

fn plain(sizes: &Sizes) -> BTreeMap<String, f64> {
    let sizes = sizes.iter();
    sizes.map(|(name, size)| (name.to_owned(), size)).collect()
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
