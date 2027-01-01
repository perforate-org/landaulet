//! Finding what a function could do for less.

use landaulet_core::{Call, Case, Declaration, Formula, Kept, Point, Rule};
use landaulet_protocol::{Function, Guess, Questions};
use serde::Deserialize;

use crate::Failure;
use crate::advice::answer::Answered;
use crate::advice::graph::Graph;
use crate::advice::problems::{Problems, Solved};
use crate::advice::switch::Switch;
use crate::advice::way::{Advice, Way, is_lower};
use crate::finding::Finding;
use crate::finding::within::Within;
use crate::known::Known;

/// The least share of a function's cost that is worth a change.
const WORTH: f64 = 0.1;

/// The ways to do the same for less that are known for a language.
pub(crate) struct Advisor {
    rules: Vec<(Rule, Way)>,
    problems: Problems,
    graph: Graph,
}

/// A rule as its file has it.
#[derive(Deserialize)]
struct Written {
    many: String,
    instead: String,
    #[serde(flatten)]
    way: Way,
}

/// What to say of the calls that could cost less.
pub(crate) struct Advised {
    pub(crate) faster: Vec<Advice>,
    pub(crate) switches: Vec<Switch>,
    pub(crate) problem: Solved,
    /// The functions called all the same, and the constants left as they are, on purpose.
    pub(crate) kept: Vec<Kept>,
    /// Those said to be called on purpose for which nothing better is known any more.
    pub(crate) stale: Vec<Kept>,
}

impl Advisor {
    /// What is known for a language, nothing for one that has no file yet.
    pub(crate) fn of_language(language: &str) -> Result<Self, Failure> {
        let written: Vec<Written> = match language {
            "rust" => serde_json::from_str(include_str!("../../advice/rust.json"))?,
            "python" => serde_json::from_str(include_str!("../../advice/python.json"))?,
            "cpp" => serde_json::from_str(include_str!("../../advice/cpp.json"))?,
            "c" => serde_json::from_str(include_str!("../../advice/c.json"))?,
            "go" => serde_json::from_str(include_str!("../../advice/go.json"))?,
            _ => Vec::new(),
        };
        let rules = written.into_iter().map(|written| {
            let rule = Rule::read(&written.many, &written.instead)?;
            Ok::<_, Failure>((rule, written.way))
        });
        let rules = rules.collect::<Result<_, _>>()?;
        let graph = Graph::read()?;
        let problems = Problems::of(&graph)?;
        Ok(Self {
            rules,
            problems,
            graph,
        })
    }

    /// What is known of what the functions within another ask, those of which nothing better is sure
    /// last.
    pub(crate) fn answers(&self, within: Vec<Within>) -> Result<Vec<Answered>, Failure> {
        let answered = within.into_iter().map(|it| Answered::new(&self.graph, it));
        let mut answered: Vec<_> = answered.collect::<Result<_, _>>()?;
        answered.sort_by_key(Answered::may_need_all);
        Ok(answered)
    }

    /// What to ask about the functions of which nobody says what they solve.
    pub(crate) fn questions(&self, functions: &[(&Function, Declaration)]) -> Questions {
        let unknown = functions
            .iter()
            .filter(|(_, declaration)| !self.problems.is_told(declaration));
        let code = unknown.filter_map(|(function, _)| {
            Some((function.name().to_owned(), function.code()?.into()))
        });
        Questions::new(self.problems.means(), code)
    }

    /// What would make a function cost less, but for what it says that it does on purpose.
    pub(crate) fn advise(
        &self,
        known: &Known,
        declaration: &Declaration,
        findings: &[Finding],
        guess: Option<&Guess>,
    ) -> Advised {
        let mut switches = Switch::all(known, declaration, findings);
        let (mut faster, problem) = self.problems.advise(declaration, findings, guess);
        faster.extend(self.of_calls(known, declaration, findings));
        let dear = faster.iter().map(|it| it.call.name());
        let dear: Vec<_> = dear
            .chain(switches.iter().filter_map(Switch::misplaced))
            .collect();
        let (kept, stale) = declaration.kept_among(&dear);
        let is_kept = |name: &str| kept.iter().any(|kept| kept.callee() == name);
        faster.retain(|it| !is_kept(it.call.name()));
        switches.retain(|it| !it.misplaced().is_some_and(is_kept));
        Advised {
            faster,
            switches,
            problem,
            kept,
            stale,
        }
    }

    /// What to call in place of what is called many times, to cost less on the inputs measured, the
    /// most first.
    fn of_calls(
        &self,
        known: &Known,
        declaration: &Declaration,
        findings: &[Finding],
    ) -> Vec<Advice> {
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
    if !is_lower(&to, &from) {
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
            guessed: None,
        })
}

#[cfg(test)]
mod tests {
    use super::Advisor;

    #[test]
    fn bundled_language_advice_loads() {
        for language in ["rust", "python", "cpp", "c", "go"] {
            let advisor = Advisor::of_language(language);
            assert!(advisor.is_ok(), "{language} advice failed to load");
            assert!(
                !advisor.is_ok_and(|advisor| advisor.rules.is_empty()),
                "{language} advice rules should not be empty"
            );
        }
    }
}
