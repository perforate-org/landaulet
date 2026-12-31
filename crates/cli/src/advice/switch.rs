//! Where a function goes from one way for small inputs to another for large ones, and whether that is
//! where the other begins to cost less.
//!
//! Nothing has to be declared for it: the place shows in what a call costs.

pub(crate) mod better;
mod way;

use landaulet_core::{Case, Declaration, End, Point, Ranged, Sizes, varying};

use crate::finding::Finding;
use crate::known::Known;
use better::{Along, Basis, Better, Reach, at};
use way::Way;

/// The least share of the cost at the switch that is worth a word.
const WORTH: f64 = 0.1;

/// How many inputs in a row have to cost less after a switch than right before it.
const ENOUGH: usize = 3;

/// How much of what one more element costs right before a switch it may cost right after, at most.
/// Where elements are left over from steps of several, each costs as much after a step as before it.
const SLOWER: f64 = 0.9;

/// A size after which a function goes another way.
pub(crate) struct Switch {
    pub(crate) size: String,
    /// The largest input that still goes the first way.
    pub(crate) after: f64,
    /// The constant that says so, if one is declared.
    pub(crate) constant: Option<Constant>,
    /// The two ways, if both are functions.
    pub(crate) ways: Option<[String; 2]>,
    pub(crate) place: Place,
}

/// A constant of the program that says where to switch.
pub(crate) struct Constant {
    pub(crate) name: String,
    /// What it would have to be for the switch to be in place, as far as that is known.
    pub(crate) better: Option<f64>,
}

/// How the switch stands to where the second way begins to cost less.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Place {
    /// Neither way costs much less than the other next to it.
    Right,
    /// The second way costs less on smaller inputs already.
    Late(Better),
    /// The first way costs less on larger inputs still.
    Early(Better),
}

impl Place {
    /// The largest input that should go the first way, as far as that is known.
    pub(crate) fn last(&self) -> Option<f64> {
        let last = match self {
            Self::Right => return None,
            Self::Late(better) => (better, better.until - 1.0),
            Self::Early(better) => (better, better.until),
        };
        Some(last)
            .filter(|(it, _)| it.reach == Reach::Ends)
            .map(|(_, last)| last)
    }
}

impl Switch {
    /// Every switch that is out of place, and those in place of which both ways are known.
    pub(crate) fn all(known: &Known, declaration: &Declaration, findings: &[Finding]) -> Vec<Self> {
        let average = findings.iter().find(|it| it.case == Case::Average);
        let declared = declaration.cost(Case::Average);
        average.map_or_else(Vec::new, |average| of_average(known, declared, average))
    }

    /// The constant that says to switch where another size would do better.
    pub(crate) fn misplaced(&self) -> Option<&str> {
        let constant = self.constant.as_ref()?;
        (self.place != Place::Right).then_some(constant.name.as_str())
    }
}

/// None where several sizes differ, or where a remainder matters.
fn of_average(known: &Known, declared: Option<&Ranged>, average: &Finding) -> Vec<Switch> {
    let points: Vec<_> = average.points().cloned().collect();
    let names = varying(&points);
    let has_remainders = average.parts.iter().any(|part| !part.classes.is_empty());
    let ([size], false) = (names.as_slice(), has_remainders) else {
        return Vec::new();
    };
    let ways = Way::all(&average.parts, size);
    let next_to_each_other = ways.windows(2).filter_map(|ways| match ways {
        [first, second] => Turn::of(size, first, second),
        _ => None,
    });
    let switches = next_to_each_other.filter_map(|turn| turn.switch(known, declared));
    switches.collect()
}

/// Two ways next to each other, and the inputs where the one ends and the other begins.
struct Turn<'a> {
    size: &'a str,
    first: &'a Way<'a>,
    second: &'a Way<'a>,
    last: &'a Point,
    next: &'a Point,
}

impl<'a> Turn<'a> {
    /// None if it was not found where exactly the one ends.
    fn of(size: &'a str, first: &'a Way<'a>, second: &'a Way<'a>) -> Option<Self> {
        let ([_, last], [next, _]) = (first.ends()?, second.ends()?);
        (at(next, size) - at(last, size) <= 1.0).then_some(Self {
            size,
            first,
            second,
            last,
            next,
        })
    }

    fn switch(&self, known: &Known, declared: Option<&Ranged>) -> Option<Switch> {
        let of_both = self.of_both(known);
        let ways = of_both
            .as_ref()
            .and_then(|_| Some([self.first.calls()?, self.second.calls()?]));
        let place = of_both.or_else(|| self.late()).or_else(|| self.early())?;
        let after = at(self.last, self.size);
        let is_here = |end: &&End| {
            let [last, _] = end.both_sides();
            end.size() == self.size && last.total_cmp(&after).is_eq()
        };
        let end = declared.into_iter().flat_map(Ranged::ends).find(is_here);
        let constant = end.and_then(|end| {
            Some(Constant {
                name: end.constant()?.to_owned(),
                better: place.last().map(|last| end.bound_after(last)),
            })
        });
        Some(Switch {
            size: self.size.to_owned(),
            after,
            constant,
            ways,
            place,
        })
    }

    /// From one of the two inputs to another, further away from the switch.
    fn along(&self, from: &'a Point, to: &'a Point) -> Along<'a> {
        Along {
            size: self.size,
            from,
            to,
        }
    }

    /// What two functions say that were measured themselves, where one or the other is declared to
    /// be called.
    fn of_both(&self, known: &Known) -> Option<Place> {
        if !self.first.is_declared_apart(self.second) {
            return None;
        }
        let [first, second] =
            [self.first, self.second].map(|way| move |sizes: &Sizes| way.cost(known, sizes));
        let late = saves(self.last, second(self.last.sizes())?);
        let early = saves(self.next, first(self.next.sizes())?);
        if late >= WORTH {
            let least = *self.first.declared_for(self.size).first()?;
            let less = |sizes: &Sizes| Some(second(sizes)? < first(sizes)?);
            let along = self.along(self.last, least);
            return Some(Place::Late(along.better(late, Basis::Measured, less)));
        }
        if early >= WORTH {
            let most = *self.second.declared_for(self.size).last()?;
            let less = |sizes: &Sizes| Some(first(sizes)? < second(sizes)?);
            let along = self.along(self.next, most);
            return Some(Place::Early(along.better(early, Basis::Measured, less)));
        }
        Some(Place::Right)
    }

    /// Whether a larger input costs less than a smaller one, which could have gone the same way for
    /// no more. No formula is followed beyond where it was measured.
    fn late(&self) -> Option<Place> {
        let saves = saves(self.last, self.next.cost());
        if saves < WORTH || !self.second.begins_below(self.last.cost(), ENOUGH) {
            return None;
        }
        let [least, _] = self.first.ends()?;
        let along = self.along(self.last, least);
        if self.is_left_over(&along)? {
            return None;
        }
        let less = |sizes: &Sizes| Some(self.next.cost() < self.first.at_least(sizes)?);
        Some(Place::Late(along.better(saves, Basis::Followed, less)))
    }

    /// Whether the cost climbs again after the switch as fast as it did before it.
    fn is_left_over(&self, before: &Along<'_>) -> Option<bool> {
        let [_, most] = self.second.ends()?;
        let after = self.along(self.next, most);
        let climbed = -self.first.rise(self.last.sizes(), &before.after(1.0))?;
        let climbs = self.second.rise(self.next.sizes(), &after.after(1.0))?;
        Some(climbed > 0.0 && climbs > climbed * SLOWER)
    }

    /// Whether the first way, followed on, costs less than the second for a while. Only where it
    /// also grows faster: from some size on a call may have to cost more, as where it needs memory,
    /// but then it grows no slower.
    fn early(&self) -> Option<Place> {
        let saves = saves(self.next, self.first.at_most(self.next.sizes())?);
        if saves < WORTH || !self.first.outgrows(self.second) {
            return None;
        }
        let less = |sizes: &Sizes| Some(self.first.at_most(sizes)? < self.second.at_least(sizes)?);
        let [_, most] = self.second.ends()?;
        let along = self.along(self.next, most);
        Some(Place::Early(along.better(saves, Basis::Followed, less)))
    }
}

/// The share of a cost that another is less.
fn saves(point: &Point, other: f64) -> f64 {
    1.0 - other / point.cost().max(1.0)
}

#[cfg(test)]
mod tests;
