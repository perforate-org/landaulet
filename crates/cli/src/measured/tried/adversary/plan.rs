//! What to put in the place of which sequence of an input.

use std::collections::{BTreeMap, BTreeSet};

use landaulet_protocol::Given;

use super::habits::{Habits, Unlike};
use super::pieces;
use super::recipe::{AllEnds, Fill, Move, Recipe, Scope, Start, Step};

/// A recipe for some of the sequences. The others stay as they are.
#[derive(Clone, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Plan(BTreeMap<String, Recipe>);

/// What the plans are made for.
pub(super) struct Usual {
    /// By the name of each sequence.
    habits: BTreeMap<String, Habits>,
    /// Those of each text that come again most often.
    pieces: BTreeMap<String, Vec<String>>,
}

/// An input made by a plan.
pub(super) struct Made {
    pub(super) given: Given,
    /// In what way which sequence is unlike the driver's own.
    pub(super) unlike: BTreeSet<(String, Unlike)>,
}

impl Usual {
    /// The sequences that all of these inputs of a function have.
    pub(super) fn of(inputs: &[Given]) -> Self {
        let mut usual = Self {
            habits: BTreeMap::new(),
            pieces: BTreeMap::new(),
        };
        for name in inputs.iter().take(1).flat_map(Given::keys) {
            let all: Option<Vec<_>> = inputs.iter().map(|given| given.get(name)).collect();
            let Some(all) = all else { continue };
            let habits = Habits::of(all.iter().copied());
            usual.habits.insert(name.clone(), habits);
            usual.pieces.insert(name.clone(), pieces::of(&all));
        }
        usual
    }

    /// The plans to start from: each sequence sorted in some way, alone or two of them at once.
    pub(super) fn starts(&self) -> Vec<Plan> {
        let single: Vec<_> = self
            .habits
            .keys()
            .flat_map(|name| starts_of(name))
            .collect();
        let pairs = single.iter().enumerate().flat_map(|(at, first)| {
            let others = single.iter().skip(at);
            others.filter_map(|second| first.and(second))
        });
        let pairs: Vec<_> = pairs.collect();
        let pieces = self.of_pieces();
        single.into_iter().chain(pairs).chain(pieces).collect()
    }

    /// Each text made of one of its pieces, in all or from the middle on, alone or with another sequence all the same.
    fn of_pieces(&self) -> Vec<Plan> {
        let each = self.pieces.iter();
        let each = each.flat_map(|(name, pieces)| pieces.iter().map(move |it| (name, it)));
        let single = each.flat_map(|(name, piece)| {
            [Start::Same, Start::Own].map(|start| {
                let again = Fill::Again(start, piece.clone());
                Plan::of(name, Recipe::sorted(again))
            })
        });
        let same = self.habits.keys();
        let same: Vec<_> = same
            .map(|name| Plan::of(name, Recipe::sorted(Fill::Same)))
            .collect();
        let with_others = |plan: Plan| {
            let pairs: Vec<_> = same.iter().filter_map(|other| plan.and(other)).collect();
            [plan].into_iter().chain(pairs)
        };
        single.flat_map(with_others).collect()
    }

    /// The plans to go on to from one: the same with one step more.
    pub(super) fn next(&self, plan: &Plan) -> Vec<Plan> {
        let recipes = plan.0.iter();
        let next = recipes.flat_map(|(name, recipe)| {
            let pieces = self.pieces.get(name).map_or(&[][..], Vec::as_slice);
            let next = recipe.next(pieces).into_iter();
            next.map(move |it| plan.put(name, it))
        });
        next.collect()
    }

    /// What a plan makes of an input. None if nothing that the function may be given.
    pub(super) fn make(&self, plan: &Plan, input: &Given) -> Option<Made> {
        let ends = AllEnds::of(input.values());
        let mut unlike = BTreeSet::new();
        let mut given = Vec::new();
        for (name, recipe) in &plan.0 {
            let values = recipe.make(input.get(name)?, &ends)?;
            let in_what = self.habits.get(name)?.unlike(&values)?;
            unlike.extend(in_what.into_iter().map(|it| (name.clone(), it)));
            given.push((name.clone(), values));
        }
        Some(Made {
            given: given.into_iter().collect(),
            unlike,
        })
    }
}

fn starts_of(name: &str) -> impl Iterator<Item = Plan> {
    let last_first = Step {
        scope: Scope::All,
        how: Move::Reverse,
    };
    let fills = Fill::ALL.into_iter().map(Recipe::sorted);
    let turned =
        [Fill::Own, Fill::OneOther, Fill::Close].map(|it| Recipe::sorted(it).then(last_first));
    let recipes = fills.chain(turned);
    recipes.map(|recipe| Plan::of(name, recipe))
}

impl Plan {
    fn of(name: &str, recipe: Recipe) -> Self {
        Self([(name.to_owned(), recipe)].into())
    }

    /// The recipe for each sequence that does not stay as it is.
    pub(crate) fn recipes(&self) -> impl Iterator<Item = (&str, &Recipe)> {
        self.0.iter().map(|(name, recipe)| (name.as_str(), recipe))
    }

    /// Whether no sequence is rearranged once it is sorted.
    pub(super) fn is_sorted(&self) -> bool {
        self.0.values().all(Recipe::is_sorted)
    }

    /// How much there is to say about it.
    pub(super) fn length(&self) -> usize {
        self.0.values().map(Recipe::length).sum()
    }

    /// Both at once. None if they are about the same sequence.
    fn and(&self, other: &Self) -> Option<Self> {
        let is_apart = other.0.keys().all(|name| !self.0.contains_key(name));
        let both = self.0.iter().chain(&other.0);
        is_apart.then(|| Self(both.map(|(name, it)| (name.clone(), it.clone())).collect()))
    }

    /// The same with one step or one sequence less.
    pub(super) fn simpler(&self) -> impl Iterator<Item = Self> {
        self.0.iter().flat_map(move |(name, recipe)| {
            let mut without = self.clone();
            without.0.remove(name);
            let simpler = recipe.simpler().map(move |it| self.put(name, it));
            let without = Some(without).filter(|it| !it.0.is_empty());
            without.into_iter().chain(simpler)
        })
    }

    fn put(&self, name: &str, recipe: Recipe) -> Self {
        let mut new = self.clone();
        new.0.insert(name.to_owned(), recipe);
        new
    }
}
