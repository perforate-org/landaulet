//! How large inputs grow, and how that stands to how others do.

use std::collections::BTreeSet;

use landaulet_core::{Class, Cost, Formula, Order, ParseError};
use serde::{Deserialize, Serialize};

use crate::record::classes;

/// What large inputs may cost, one for each remainder that matters. Empty if nothing is known.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub(crate) struct Promise(Vec<Within<Written>>);

/// How large inputs are measured to grow: for each remainder that matters, one of these orders.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub(crate) struct Growth(Vec<Within<Vec<Written>>>);

/// What is known of the inputs that have these remainders in common.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct Within<T> {
    #[serde(default, skip_serializing_if = "Vec::is_empty", with = "classes")]
    when: Vec<Class>,
    grows: T,
}

/// An order, written as a formula that can be read again.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
struct Written(Order);

/// How what is allowed now stands to what was before.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Step {
    Same,
    Less,
    /// More for some remainder.
    More,
    Incomparable,
}

/// How what is measured stands to a promise.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Measured {
    /// It grows no faster than that.
    Within,
    Beyond,
    Untold,
}

impl TryFrom<String> for Written {
    type Error = ParseError;

    fn try_from(text: String) -> Result<Self, Self::Error> {
        Ok(Self(text.parse::<Formula>()?.own_order()))
    }
}

impl From<Written> for String {
    fn from(order: Written) -> Self {
        Cost::from(&order.0).to_string()
    }
}

impl FromIterator<(Vec<Class>, Order)> for Promise {
    fn from_iter<I: IntoIterator<Item = (Vec<Class>, Order)>>(each: I) -> Self {
        let each = each.into_iter().map(|(when, order)| Within {
            when,
            grows: Written(order),
        });
        Self(each.collect())
    }
}

impl FromIterator<(Vec<Class>, Vec<Order>)> for Growth {
    fn from_iter<I: IntoIterator<Item = (Vec<Class>, Vec<Order>)>>(each: I) -> Self {
        let each = each.into_iter().map(|(when, orders)| Within {
            when,
            grows: orders.into_iter().map(Written).collect(),
        });
        Self(each.collect())
    }
}

impl Promise {
    pub(super) fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// The orders without the remainders that they are for.
    pub(super) fn orders(&self) -> Vec<Order> {
        distinct(self.0.iter().map(|it| &it.grows))
    }

    /// How `now` stands to this. `sizes` are those that both can name.
    pub(super) fn step_to(&self, now: &Self, sizes: &BTreeSet<&str>) -> Step {
        if !self.names_only(sizes) || !now.names_only(sizes) {
            return Step::Incomparable;
        }
        let one_for_all = self.0.len() == 1 || now.0.len() == 1;
        let mut steps = Vec::new();
        for part in &now.0 {
            let is_same = |was: &&Within<Written>| one_for_all || was.when == part.when;
            let were: Vec<_> = self.0.iter().filter(is_same).collect();
            if were.is_empty() {
                return Step::Incomparable;
            }
            steps.extend(were.into_iter().map(|was| was.grows.step_to(&part.grows)));
        }
        let worst = [Step::More, Step::Less].into_iter();
        let mut worst = worst.filter(|step| steps.contains(step));
        worst.next().unwrap_or(Step::Same)
    }

    /// How what is measured stands to this.
    pub(super) fn set_against(&self, measured: &Growth, sizes: &BTreeSet<&str>) -> Measured {
        let parts = measured.0.iter();
        let each = parts.flat_map(|part| part.grows.iter().map(|order| (&part.when, order)));
        let steps: Vec<_> = each
            .map(|(when, order)| {
                let one = [(when.clone(), order.0.clone())].into_iter().collect();
                self.step_to(&one, sizes)
            })
            .collect();
        let count = |step| steps.iter().filter(|it| **it == step).count();
        if steps.is_empty() || count(Step::Incomparable) > 0 {
            return Measured::Untold;
        }
        match count(Step::More) {
            0 => Measured::Within,
            beyond if beyond == steps.len() => Measured::Beyond,
            _ => Measured::Untold,
        }
    }

    fn names_only(&self, sizes: &BTreeSet<&str>) -> bool {
        let mut terms = self.0.iter().flat_map(|it| it.grows.0.terms());
        terms.all(|term| term.sizes().all(|size| sizes.contains(size)))
    }
}

impl Growth {
    pub(super) fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub(super) fn orders(&self) -> Vec<Order> {
        distinct(self.0.iter().flat_map(|it| &it.grows))
    }

    /// How it grows, if there is no doubt.
    pub(super) fn sure(&self) -> Option<Promise> {
        let each = self.0.iter().map(|part| match part.grows.as_slice() {
            [order] => Some((part.when.clone(), order.0.clone())),
            _ => None,
        });
        let sure: Promise = each.collect::<Option<_>>()?;
        (!sure.is_empty()).then_some(sure)
    }
}

impl Written {
    fn step_to(&self, now: &Self) -> Step {
        match (now.0.is_within(&self.0), self.0.is_within(&now.0)) {
            (true, true) => Step::Same,
            (true, false) => Step::Less,
            (false, _) => Step::More,
        }
    }
}

fn distinct<'a>(orders: impl Iterator<Item = &'a Written>) -> Vec<Order> {
    let mut found: Vec<Order> = Vec::new();
    for order in orders {
        if !found.contains(&order.0) {
            found.push(order.0.clone());
        }
    }
    found
}
