//! Which other secrets to try.

use std::collections::BTreeSet;
use std::hash::{DefaultHasher, Hash, Hasher};

use crate::measured::native::Domain;

/// How many places of a secret to change one at a time.
const PLACES: usize = 8;
/// How many secrets to draw by chance from all that there are.
const DRAWN: u64 = 48;

/// A secret: its numbers, one after the other, and which could stand in the place of each.
pub(super) struct Held {
    pub(super) numbers: Vec<i128>,
    pub(super) domains: Vec<Domain>,
}

/// Others like this one, those that say the most first. `public` are numbers in the input that are not
/// secret, as many as there are of these: a comparison of the two ends late if they are the same.
pub(super) fn others(own: &Held, public: &[Vec<i128>]) -> Vec<Vec<i128>> {
    let bases = [&own.numbers].into_iter().chain(public);
    let near: Vec<_> = bases.flat_map(|base| own.near(base)).collect();
    let kinds = [
        near,
        own.uniform(),
        own.drawn(),
        own.moved(),
        own.single_bits(),
    ];
    let longest = kinds.iter().map(Vec::len).max().unwrap_or_default();
    let mut seen = BTreeSet::from([own.numbers.clone()]);
    let in_turn = (0..longest).flat_map(|at| kinds.iter().filter_map(move |kind| kind.get(at)));
    in_turn
        .filter(|it| own.may_be(it) && seen.insert((*it).clone()))
        .cloned()
        .collect()
}

/// Secrets with numbers in them that stand in the program: it may treat such otherwise.
pub(super) fn with_constants(own: &Held, constants: &BTreeSet<u64>) -> Vec<Vec<i128>> {
    let numbers = constants.iter().flat_map(|number| {
        // The same bits may be meant as a number below zero, or in a shorter one.
        let number = *number;
        [
            i128::from(number),
            i128::from(number.cast_signed()),
            i128::from(number & u64::from(u32::MAX)),
        ]
    });
    let numbers: BTreeSet<_> = numbers.collect();
    let everywhere = numbers.iter().map(|it| vec![*it; own.numbers.len()]);
    let at_one = numbers.iter().flat_map(|number| {
        let places = spread(own.numbers.len()).into_iter().take(2);
        places.map(move |at| {
            let mut other = own.numbers.clone();
            if let Some(place) = other.get_mut(at) {
                *place = *number;
            }
            other
        })
    });
    let all: BTreeSet<_> = everywhere.chain(at_one).collect();
    let all = all.into_iter();
    all.filter(|it| *it != own.numbers && own.may_be(it))
        .collect()
}

impl Held {
    fn may_be(&self, numbers: &[i128]) -> bool {
        let each = numbers.iter().zip(&self.domains);
        each.clone().count() == self.numbers.len()
            && each.into_iter().all(|(number, domain)| match domain {
                Domain::All(least, most) => (least..=most).contains(&number),
                Domain::Held => self.numbers.contains(number),
            })
    }

    /// The same, and the same but for the lowest bit of a number, or the highest.
    fn near(&self, base: &[i128]) -> Vec<Vec<i128>> {
        let other = |at: usize, of: &dyn Fn(i128, &Domain) -> i128| {
            let mut other = base.to_vec();
            let number = other.get_mut(at)?;
            *number = of(*number, self.domains.get(at)?);
            Some(other)
        };
        let lowest = |number, domain: &Domain| match domain {
            Domain::All(..) => number ^ 1,
            Domain::Held => self.another(number),
        };
        let highest = |number, domain: &Domain| match domain {
            Domain::All(_, most) => number ^ (most / 2 + 1),
            Domain::Held => self.another(number),
        };
        let places = spread(base.len()).into_iter();
        let changed = places.flat_map(|at| [other(at, &lowest), other(at, &highest)]);
        [base.to_vec()]
            .into_iter()
            .chain(changed.flatten())
            .collect()
    }

    /// One that it holds and that is not this, if there is one.
    fn another(&self, number: i128) -> i128 {
        let mut others = self.numbers.iter().filter(|it| **it != number);
        others.next().copied().unwrap_or(number)
    }

    /// The same number everywhere.
    fn uniform(&self) -> Vec<Vec<i128>> {
        let all = |of: &dyn Fn(&Domain) -> i128| self.domains.iter().map(of).collect();
        let ends = |it: &Domain| match it {
            Domain::All(least, most) => (*least, *most),
            Domain::Held => {
                let least = self.numbers.iter().min().copied();
                let most = self.numbers.iter().max().copied();
                (least.unwrap_or_default(), most.unwrap_or_default())
            }
        };
        vec![
            all(&|_| 0),
            all(&|it| ends(it).1),
            all(&|_| 1),
            all(&|it| ends(it).0),
            all(&|it| ends(it).1 / 2),
        ]
    }

    /// By chance, but the same each time: every other time none greater than it holds itself.
    fn drawn(&self) -> Vec<Vec<i128>> {
        let least = self.numbers.iter().min().copied().unwrap_or_default();
        let most = self.numbers.iter().max().copied().unwrap_or_default();
        let within = |domain: &Domain, draw: u64| match domain {
            Domain::All(_, _) if draw % 2 == 1 => (least, most),
            Domain::All(least, most) => (*least, *most),
            Domain::Held => (0, 0),
        };
        let number = |draw: u64, at: usize, domain: &Domain| {
            let chance = i128::from(chance(draw, at));
            let (least, most) = within(domain, draw);
            let count = most.saturating_sub(least).saturating_add(1);
            match domain {
                Domain::All(..) => least + chance.checked_rem(count).unwrap_or_default(),
                Domain::Held => {
                    let held = i128::try_from(self.numbers.len()).unwrap_or(1);
                    let place = usize::try_from(chance.checked_rem(held).unwrap_or_default());
                    let number = place.ok().and_then(|place| self.numbers.get(place));
                    number.copied().unwrap_or_default()
                }
            }
        };
        let one = |draw| {
            let each = self.domains.iter().enumerate();
            each.map(|(at, domain)| number(draw, at, domain)).collect()
        };
        (0..DRAWN).map(one).collect()
    }

    /// Its own numbers in another order, or some of them gone.
    fn moved(&self) -> Vec<Vec<i128>> {
        let own = &self.numbers;
        let half = own.len().div_ceil(2);
        let keep = |is_kept: &dyn Fn(usize) -> bool| {
            let each = own.iter().enumerate();
            each.map(|(at, number)| if is_kept(at) { *number } else { 0 })
                .collect::<Vec<_>>()
        };
        let mut sorted = own.clone();
        sorted.sort_unstable();
        let mut turned = own.clone();
        turned.rotate_left(half);
        vec![
            keep(&|at| at < half),
            own.iter().rev().copied().collect(),
            keep(&|at| at >= half),
            sorted,
            keep(&|at| at == 0),
            turned,
            keep(&|at| at.saturating_add(1) == own.len()),
        ]
    }

    /// Nothing but one bit.
    fn single_bits(&self) -> Vec<Vec<i128>> {
        let mut found = Vec::new();
        for bit in 0..64 {
            for at in spread(self.numbers.len()) {
                let mut other = vec![0; self.numbers.len()];
                if let Some(number) = other.get_mut(at) {
                    *number = 1_i128 << bit;
                }
                found.push(other);
            }
        }
        // Those of a short secret are all told, and of a long one each bit somewhere.
        found.retain(|it| self.may_be(it));
        found
    }
}

/// Some of so many places: the first, the last, and those between.
fn spread(count: usize) -> Vec<usize> {
    let last = count.saturating_sub(1);
    let steps = PLACES.saturating_sub(1).min(last).max(1);
    let places: BTreeSet<_> = (0..=steps).map(|step| last * step / steps).collect();
    let inner = places.iter().copied().filter(|at| *at != 0 && *at != last);
    let ends = BTreeSet::from([0, last]);
    ends.into_iter().chain(inner).collect()
}

fn chance(draw: u64, at: usize) -> u64 {
    let mut hasher = DefaultHasher::new();
    (draw, at).hash(&mut hasher);
    hasher.finish()
}

#[cfg(test)]
mod tests {
    use super::{Domain, Held, others, spread, with_constants};

    fn bytes(numbers: &[i128]) -> Held {
        Held {
            numbers: numbers.to_vec(),
            domains: vec![Domain::All(0, 255); numbers.len()],
        }
    }

    #[test]
    fn what_is_compared_with_it_is_tried_first() {
        let others = others(&bytes(&[1, 2, 3, 4]), &[vec![9, 8, 7, 6]]);
        let place = |it: &[i128]| others.iter().position(|other| other == it);
        // It, and all that differ from it in a single place.
        assert!(place(&[9, 8, 7, 6]).is_some());
        assert!(place(&[9, 8, 7, 7]).is_some());
        assert!(place(&[1, 2, 3, 4]).is_none());
    }

    #[test]
    fn each_fits_in() {
        let own = Held {
            numbers: vec![0, 1, 97, 98],
            domains: [Domain::All(-128, 127), Domain::All(0, 1)]
                .into_iter()
                .chain([Domain::Held; 2])
                .collect(),
        };
        let others = others(&own, &[]);
        assert!(others.len() > 8);
        for other in others {
            let [signed, truth, letters @ ..] = other.as_slice() else {
                panic!("{other:?}");
            };
            assert!((-128..=127).contains(signed) && (0..=1).contains(truth));
            assert!(letters.iter().all(|it| own.numbers.contains(it)));
        }
    }

    #[test]
    fn what_the_program_names_is_tried() {
        let own = bytes(&[1, 2, 3]);
        let others = with_constants(&own, &[7, 0xdead].into());
        assert_eq!(others, [vec![1, 2, 7], vec![7, 2, 3], vec![7, 7, 7]]);
    }

    #[test]
    fn places_are_spread() {
        assert_eq!(spread(1), [0]);
        assert_eq!(spread(3), [0, 2, 1]);
        assert_eq!(spread(64).len(), 8);
        assert!(spread(64).contains(&63));
    }
}
