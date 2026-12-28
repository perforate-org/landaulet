//! What a function could do for less.

use landaulet_core::{Call, Case, Declaration, Formula, Kept, Order, Point, Rule, Sizes};
use serde::Deserialize;

use crate::Failure;
use crate::finding::Finding;
use crate::known::Known;

/// The least share of a function's cost that is worth a change.
const WORTH: f64 = 0.1;

/// The ways to do the same for less that are known for a language.
pub(crate) struct Advisor {
    rules: Vec<(Rule, Way)>,
}

/// A rule as its file has it.
#[derive(Deserialize)]
struct Written {
    many: String,
    instead: String,
    #[serde(flatten)]
    way: Way,
}

/// What to do instead, in words.
#[derive(Clone, Deserialize)]
pub(crate) struct Way {
    pub(crate) how: String,
    /// What must hold, which no measurement can tell.
    #[serde(rename = "if")]
    pub(crate) only_if: String,
}

/// What to say of the calls that could cost less.
pub(crate) struct Advised {
    pub(crate) faster: Vec<Advice>,
    /// The functions called all the same, on purpose.
    pub(crate) kept: Vec<Kept>,
    /// Those said to be called on purpose for which nothing better is known any more.
    pub(crate) stale: Vec<Kept>,
}

/// A way to make a function cost less.
pub(crate) struct Advice {
    pub(crate) call: Call,
    pub(crate) way: Way,
    /// How what the calls cost grows now, and how it would.
    pub(crate) from: Order,
    pub(crate) to: Order,
    /// The inputs measured, each with the share of its cost that would be saved, the dearest last.
    pub(crate) saves: Vec<(Sizes, f64)>,
}

impl Advisor {
    /// What is known for a language, nothing for one that has no file yet.
    pub(crate) fn of_language(language: &str) -> Result<Self, Failure> {
        let written: Vec<Written> = match language {
            "rust" => serde_json::from_str(include_str!("../advice/rust.json"))?,
            _ => Vec::new(),
        };
        let rules = written.into_iter().map(|written| {
            let rule = Rule::read(&written.many, &written.instead)?;
            Ok::<_, Failure>((rule, written.way))
        });
        let rules = rules.collect::<Result<_, _>>()?;
        Ok(Self { rules })
    }

    /// What would make a function cost less, but for what it says that it does on purpose.
    pub(crate) fn advise(
        &self,
        known: &Known,
        declaration: &Declaration,
        findings: &[Finding],
    ) -> Advised {
        let mut faster = self.all(known, declaration, findings);
        let dear: Vec<_> = faster.iter().map(|it| it.call.name()).collect();
        let (kept, stale) = declaration.kept_among(&dear);
        faster.retain(|it| !kept.iter().any(|kept| kept.callee() == it.call.name()));
        Advised {
            faster,
            kept,
            stale,
        }
    }

    /// What would make a function cost less on the inputs measured, the most first.
    fn all(&self, known: &Known, declaration: &Declaration, findings: &[Finding]) -> Vec<Advice> {
        let average = findings.iter().find(|it| it.case == Case::Average);
        let large = average.into_iter().flat_map(Finding::large);
        let points: Vec<_> = large.flat_map(|part| &part.points).collect();
        let mut advice = Vec::new();
        for call in known.reached(declaration) {
            let rules = self.rules.iter();
            let all = rules.filter_map(|it| advise(known, it, &call, &points));
            advice.extend(all);
        }
        let most = |advice: &Advice| advice.saves.last().map_or(0.0, |(_, by)| *by);
        advice.sort_by(|a, b| most(b).total_cmp(&most(a)));
        advice
    }
}

/// What a rule says of a call. None unless the cost then grows more slowly, by what the functions
/// were measured to cost, and is less on an input measured.
fn advise(
    known: &Known,
    (rule, way): &(Rule, Way),
    call: &Call,
    points: &[&Point],
) -> Option<Advice> {
    let instead = rule.instead_of(call).ok()??;
    let now = Formula::from(call.clone());
    let order = |formula| Some(known.called(formula, Case::Average).ok()?.order());
    let (from, to) = (order(&now)?, order(&instead)?);
    if from.is_within(&to) || !to.is_within(&from) {
        return None;
    }
    let mut points = points.to_vec();
    points.sort_by(|a, b| a.cost().total_cmp(&b.cost()));
    let saves = points.into_iter().map(|point| {
        let cost = |formula| known.called_at(formula, Case::Average, point.sizes()).ok();
        let (now, then) = (cost(&now)?, cost(&instead)?);
        // What is called can cost less inside the function than on its own.
        let share = (now.min(point.cost()) - then) / point.cost().max(1.0);
        Some((point.sizes().clone(), share))
    });
    let saves: Vec<_> = saves.collect::<Option<_>>()?;
    saves
        .iter()
        .any(|(_, share)| *share >= WORTH)
        .then(|| Advice {
            call: call.clone(),
            way: way.clone(),
            from,
            to,
            saves,
        })
}
