//! Looking for secrets that a function treats differently, so that whoever watches it finds out
//! something about them.
//!
//! The function is followed one instruction after the other on inputs that only differ in the
//! secret. Which instructions ran, where in memory they read and wrote, and what they divided has to
//! be the same each time.

mod others;
mod seen;

use std::collections::BTreeSet;

use landaulet_core::Sizes;
use landaulet_protocol::{Function, Patch};

use crate::Failure;
use crate::measured::count::followed::Followed;
use crate::measured::count::followed::path::Shows;
use crate::measured::count::{Counting, at_once};
use crate::measured::native::{Line, Sequence};
use others::{Held, others, with_constants};

use seen::{Compared, Seen};

/// How many secrets to try on an input.
const SECRETS: usize = 192;
/// How many more with numbers in them that stand in the program.
const WITH_CONSTANTS: usize = 64;
/// How many to try where each takes a process of its own, and how many more then.
const ALONE: usize = 48;
const ALONE_WITH_CONSTANTS: usize = 16;
/// The most instructions of a call to follow on the smallest input, and on larger ones: these are to
/// show what no small one does, and that takes few.
const LONGEST: usize = 2_000_000;
const LONGEST_OF_LARGER: usize = 100_000;

/// What was found of an input that a function is to keep secret.
pub(crate) struct Secrecy {
    pub(crate) secret: String,
    pub(crate) found: Found,
}

pub(crate) enum Found {
    /// It does the same whatever the secret is, as far as was tried.
    Same {
        tried: usize,
    },
    Leaks(Leak),
    Unchecked(Why),
}

/// Two secrets that it treats differently.
pub(crate) struct Leak {
    pub(crate) sizes: Sizes,
    pub(crate) two: [Call; 2],
    /// What shows it, and the lines where that is, as far as they are known.
    pub(crate) places: Vec<(Shows, Option<Line>)>,
}

/// A call with one of them.
pub(crate) struct Call {
    pub(crate) secret: Vec<Given>,
    /// How many it takes.
    pub(crate) instructions: usize,
}

/// The numbers at a place in an input.
pub(crate) struct Given {
    pub(crate) name: String,
    pub(crate) numbers: Vec<i128>,
}

/// Why it cannot be told.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Why {
    /// The program cannot be followed.
    Unseen,
    /// The input has no such part, but these.
    Unknown(Vec<String>),
    /// There is nothing to put in its place.
    Alone,
    /// It does something else each time on the same input.
    Restless,
    /// It is too long to follow.
    Long,
    /// It fails on all other secrets.
    Fails,
}

/// Looks at each of the inputs that a function is to keep secret.
pub(crate) fn all(
    counting: &Counting<'_>,
    function: &Function,
    secrets: &[String],
) -> Result<Vec<Secrecy>, Failure> {
    let each = secrets.iter().map(|secret| {
        Ok(Secrecy {
            secret: secret.clone(),
            found: on_all(counting, function, secret)?,
        })
    });
    each.collect()
}

/// On a small input, one in the middle and the largest, up to the first that shows something.
fn on_all(counting: &Counting<'_>, function: &Function, secret: &str) -> Result<Found, Failure> {
    let points: Vec<_> = function.points().collect();
    let last = points.len().saturating_sub(1);
    let mut places = vec![0, last / 2, last];
    places.dedup();
    let longest = |at| match at {
        0 => LONGEST,
        _ => LONGEST_OF_LARGER,
    };
    let sizes = places.into_iter();
    let sizes: Vec<_> = sizes
        .filter_map(|at| Some((points.get(at)?, longest(at))))
        .collect();
    let found = at_once(&sizes, |(sizes, longest)| {
        let found = on(counting, function, secret, sizes, *longest);
        found.map_err(|error| error.to_string())
    })?;
    let mut tried = None;
    let mut why = None;
    for found in found {
        match found {
            Found::Same { tried: more } => {
                tried = Some(tried.unwrap_or(0_usize).saturating_add(more));
            }
            found @ Found::Leaks(_) => return Ok(found),
            Found::Unchecked(it) => _ = why.get_or_insert(it),
        }
    }
    Ok(match (tried, why) {
        // Some inputs are enough to say that on so many.
        (Some(tried), None | Some(Why::Long | Why::Alone | Why::Restless)) => Found::Same { tried },
        (_, why) => Found::Unchecked(why.unwrap_or(Why::Unseen)),
    })
}

fn on(
    counting: &Counting<'_>,
    function: &Function,
    secret: &str,
    sizes: &Sizes,
    longest: usize,
) -> Result<Found, Failure> {
    let Some(followed) = counting.followed(function, sizes) else {
        return Ok(Found::Unchecked(Why::Unseen));
    };
    let Some(numbers) = followed.numbers() else {
        return Ok(Found::Unchecked(Why::Unseen));
    };
    let Some(input) = Input::of(&followed, secret, &numbers) else {
        let names = numbers.iter().map(|it| it.name.clone()).collect();
        return Ok(Found::Unchecked(Why::Unknown(names)));
    };
    let mut look = Look {
        followed: &followed,
        sizes,
        longest,
        compared: Compared::All,
        calls: Calls::InARow,
    };
    let is_restless = |found: &Found| matches!(found, Found::Unchecked(Why::Restless));
    let mut found = input.try_all(&look)?;
    if is_restless(&found) {
        look.calls = Calls::Alone;
        found = input.try_all(&look)?;
    }
    if !is_restless(&found) {
        return Ok(found);
    }
    look.calls = Calls::InARow;
    // That the way is the same says nothing of the places, but another way says enough.
    look.compared = Compared::OwnWay;
    let way = input.try_all(&look)?;
    Ok(if matches!(way, Found::Leaks(_)) {
        way
    } else {
        found
    })
}

/// How the function is called on one secret after the other.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Calls {
    /// In one process, which is fast.
    InARow,
    /// Each in a process of its own.
    Alone,
}

impl Calls {
    /// The most secrets to try, and the most with numbers in them that stand in the program.
    const fn most(self) -> [usize; 2] {
        match self {
            Self::InARow => [SECRETS, WITH_CONSTANTS],
            Self::Alone => [ALONE, ALONE_WITH_CONSTANTS],
        }
    }
}

/// How to look at the calls with an input.
struct Look<'a> {
    followed: &'a Followed<'a>,
    sizes: &'a Sizes,
    /// The most instructions of a call.
    longest: usize,
    compared: Compared,
    calls: Calls,
}

impl<'a> Look<'a> {
    /// What is done with the driver's own secret and with others.
    fn at(
        &self,
        longest: usize,
        own: &[Patch],
        others: &[Vec<Patch>],
    ) -> Result<Seen<'a>, Failure> {
        let mut seen = Seen::new(self.followed, longest, self.compared);
        match self.calls {
            Calls::InARow => self.followed.follow(own, others, |place, which, path| {
                seen.add(place, which, path)
            })?,
            Calls::Alone => seen.add_alone(own, others)?,
        }
        Ok(seen)
    }
}

/// An input with the numbers in it that are secret.
struct Input<'a> {
    secret: Vec<&'a Sequence>,
    own: Held,
    public: Vec<Vec<i128>>,
}

/// What was done with a secret.
struct Tried<'a> {
    secret: &'a [i128],
    /// Stands for that.
    digest: u64,
}

impl<'a> Input<'a> {
    /// None if there are no such numbers.
    fn of(followed: &Followed<'_>, name: &str, numbers: &'a [Sequence]) -> Option<Self> {
        let is_named = |it: &Sequence| is_within(&it.name, name);
        let is_secret: Vec<_> = if numbers.iter().any(is_named) {
            numbers.iter().map(is_named).collect()
        } else {
            let given = followed.given_as(name)?;
            let places = 0..numbers.len();
            places.map(|at| given.contains(&at)).collect()
        };
        let all = numbers.iter().zip(is_secret);
        let (secret, public): (Vec<_>, Vec<_>) = all.partition(|(_, is_secret)| *is_secret);
        let secret: Vec<_> = secret.into_iter().map(|(it, _)| it).collect();
        let mut own = Held {
            numbers: Vec::new(),
            domains: Vec::new(),
        };
        for part in &secret {
            let (numbers, domain) = part.numbers()?;
            own.domains.extend(vec![domain; numbers.len()]);
            own.numbers.extend(numbers);
        }
        let public = public.into_iter().filter_map(|(it, _)| it.numbers());
        let public = public.map(|(numbers, _)| numbers);
        Some(Self {
            secret,
            public: public.filter(|it| it.len() == own.numbers.len()).collect(),
            own,
        })
    }

    /// The numbers of each part of a secret.
    fn parts<'b>(&self, numbers: &'b [i128]) -> impl Iterator<Item = (&'a Sequence, &'b [i128])> {
        let mut rest = numbers;
        self.secret.iter().map_while(move |part| {
            let (own, after) = rest.split_at_checked(part.len())?;
            rest = after;
            Some((*part, own))
        })
    }

    fn patches(&self, numbers: &[i128]) -> Option<Vec<Patch>> {
        let each = self.parts(numbers).map(|(part, own)| part.holding(own));
        Some(each.collect::<Option<Vec<_>>>()?.concat())
    }

    /// What is done with other secrets, next to what is done with its own.
    fn try_all(&self, look: &Look<'_>) -> Result<Found, Failure> {
        let secrets = others(&self.own, &self.public);
        let [most, most_with_constants] = look.calls.most();
        let (found, constants) = self.try_these(look, secrets, most)?;
        let Found::Same { tried } = found else {
            return Ok(found);
        };
        // What it did with those tells which numbers it may have been looking for.
        let secrets = with_constants(&self.own, &constants);
        let (found, _) = self.try_these(look, secrets, most_with_constants)?;
        Ok(match found {
            Found::Leaks(_) => found,
            Found::Same { tried: more } => Found::Same {
                tried: tried.saturating_add(more),
            },
            Found::Unchecked(_) => Found::Same { tried },
        })
    }

    /// The same with the first of some secrets. Tells too what numbers the program may compare them
    /// with.
    fn try_these(
        &self,
        look: &Look<'_>,
        secrets: Vec<Vec<i128>>,
        most: usize,
    ) -> Result<(Found, BTreeSet<u64>), Failure> {
        let unchecked = |why| Ok((Found::Unchecked(why), BTreeSet::new()));
        let followed = look.followed;
        let Some(own) = self.patches(&self.own.numbers) else {
            return unchecked(Why::Unseen);
        };
        let others = secrets.into_iter().take(most);
        let others = others.filter_map(|secret| Some((self.patches(&secret)?, secret)));
        let (changes, _): (Vec<_>, Vec<_>) = others.clone().unzip();
        if changes.is_empty() {
            return unchecked(Why::Alone);
        }
        let good = others.zip(followed.good(&changes)?);
        let good = good.filter_map(|(it, is_good)| is_good.then_some(it));
        let (changes, secrets): (Vec<_>, Vec<_>) = good.unzip();
        let mut seen = look.at(look.longest, &own, &changes)?;
        if let Some(why) = seen.why() {
            return unchecked(why);
        }
        if !seen.divide(&own, &changes)? {
            return unchecked(Why::Long);
        }
        let mut tried: Vec<_> = seen.tried(&secrets).collect();
        let count = tried.len();
        tried.push(Tried {
            secret: &self.own.numbers,
            digest: Seen::USUAL,
        });
        let Some(two) = nearest(&tried) else {
            return Ok((Found::Same { tried: count }, seen.constants()));
        };
        let leak = self.leak(look, two, seen)?;
        // What one secret left behind may have changed where things lie for the next.
        let found = leak.map_or(Found::Unchecked(Why::Restless), Found::Leaks);
        Ok((found, BTreeSet::new()))
    }

    /// What tells two secrets apart, and after that what else was seen. None if nothing does once they
    /// are tried without the others.
    fn leak(
        &self,
        look: &Look<'_>,
        two: [&Tried<'_>; 2],
        seen: Seen<'_>,
    ) -> Result<Option<Leak>, Failure> {
        let patches = two.map(|it| self.patches(it.secret).unwrap_or_default());
        let [one, other] = patches;
        let other = [other];
        let mut both = look.at(LONGEST, &one, &other)?;
        both.divide(&one, &other)?;
        if both.is_same() {
            return Ok(None);
        }
        both.add_places_of(seen);
        let call = |tried: &Tried<'_>, instructions| {
            let parts = self.parts(tried.secret).map(|(part, own)| Given {
                name: part.name.clone(),
                numbers: own.to_vec(),
            });
            Call {
                secret: parts.collect(),
                instructions,
            }
        };
        let [first, second] = two;
        let [count, other_count] = both.counts();
        Ok(Some(Leak {
            sizes: look.sizes.clone(),
            two: [call(first, count), call(second, other_count)],
            places: both.places(),
        }))
    }
}

/// Two secrets that are treated differently, and that differ in as few places as any such.
fn nearest<'a>(tried: &'a [Tried<'a>]) -> Option<[&'a Tried<'a>; 2]> {
    let pairs = tried.iter().enumerate().flat_map(|(at, one)| {
        let others = tried.iter().skip(at.saturating_add(1));
        others.map(move |other| [one, other])
    });
    let apart = pairs.filter(|[one, other]| one.digest != other.digest);
    apart.min_by_key(|[one, other]| {
        let pairs = one.secret.iter().zip(other.secret);
        pairs.filter(|(a, b)| a != b).count()
    })
}

/// Whether a place in an input is the one meant by a name, or in it: `input.0.key` is `key` and
/// `input.0`.
fn is_within(place: &str, name: &str) -> bool {
    let places: Vec<_> = place.split('.').collect();
    let names: Vec<_> = name.split('.').collect();
    places.windows(names.len()).any(|part| part == names)
}

#[cfg(test)]
mod tests {
    use super::{Tried, is_within, nearest};

    #[test]
    fn a_name_is_that_of_a_part() {
        assert!(is_within("input.0.key", "key"));
        assert!(is_within("input.0.key", "input.0"));
        assert!(is_within("input.key.low", "key"));
        assert!(!is_within("input.keys", "key"));
        assert!(!is_within("input.10", "input.1"));
    }

    #[test]
    fn the_two_that_differ_least_are_shown() {
        let tried = [
            ([1, 1, 1], 7),
            ([9, 9, 9], 7),
            ([2, 2, 2], 8),
            ([2, 2, 1], 7),
        ];
        let tried = tried.each_ref().map(|(secret, digest)| Tried {
            secret,
            digest: *digest,
        });
        let two = nearest(&tried).map(|two| two.map(|it| it.secret.to_vec()));
        assert_eq!(two, Some([vec![2, 2, 2], vec![2, 2, 1]]));
        assert!(nearest(&tried[..2]).is_none());
    }
}
