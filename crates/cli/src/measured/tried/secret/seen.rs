//! What a function was seen to do with one secret after the other.

use std::collections::{BTreeMap, BTreeSet};
use std::hash::{DefaultHasher, Hash, Hasher};

use landaulet_protocol::Patch;

use super::{Tried, Why};
use crate::measured::count::at_once;
use crate::measured::count::followed::path::{Difference, Path, Shows};
use crate::measured::count::followed::{Followed, WARM};
use crate::measured::native::{Kind, Line};

/// How many times as long as usual a call may take, and how much longer at least, to be followed up
/// to its end.
const LONGER: usize = 4;
const LONGER_BY: usize = 10_000;
/// For how many secrets to look at what is divided.
const DIVIDED: usize = 64;
/// After how many calls everything may lie in the same places again. Memory given back is used again
/// last first, so that two things of the same size change places each time.
const TURNS: usize = 4;

/// What of a call is compared.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Compared {
    All,
    /// Which of the program's own instructions ran. That stays the same where what the C library
    /// lends lies elsewhere each time.
    OwnWay,
}

/// How it stood with one secret.
type Stood = (u64, usize, Vec<Difference>);

/// What it did with the driver's own secret, and how what it did with others differs from that.
pub(super) struct Seen<'a> {
    followed: &'a Followed<'a>,
    compared: Compared,
    /// The most instructions of a call.
    longest: usize,
    /// The first calls of a process.
    first: Vec<Path>,
    /// Those of them after which all is as before the first of these, each with what stands for it.
    usual: Vec<(Path, u64)>,
    /// Of its instructions.
    kinds: BTreeMap<u64, Kind>,
    /// By the number of the secret, what stands for how the call differed, and how long it was.
    others: BTreeMap<usize, (u64, usize)>,
    why: Option<Why>,
    differences: Vec<Difference>,
}

impl<'a> Seen<'a> {
    /// Stands for what it did with the driver's own.
    pub(super) const USUAL: u64 = 0;

    pub(super) fn new(followed: &'a Followed<'a>, longest: usize, compared: Compared) -> Self {
        Self {
            followed,
            longest,
            compared,
            first: Vec::new(),
            usual: Vec::new(),
            kinds: BTreeMap::new(),
            others: BTreeMap::new(),
            why: None,
            differences: Vec::new(),
        }
    }

    /// Adds what it did with the secret of a number, or with the driver's own, after so many other
    /// calls in the same process. Says how long the next call may be, and None once there is no telling.
    pub(super) fn add(&mut self, place: usize, which: Option<usize>, path: Path) -> Option<usize> {
        let path = match self.compared {
            Compared::All => path,
            Compared::OwnWay => path.way(|at| self.followed.is_own(at)),
        };
        if place < WARM {
            return self.warm(place, path);
        }
        // The last of the first calls are the usual ones.
        let turn = place.checked_sub(WARM)?.checked_rem(self.usual.len())?;
        let long = self.usual.get(turn)?.0.len();
        let stood = self.stood(turn, &path)?;
        if let Some(which) = which {
            self.insert(which, stood);
        } else if stood.0 != Self::USUAL {
            self.why = Some(Why::Restless);
            return None;
        }
        Some(longest(long))
    }

    /// How a call differs from a usual one.
    fn stood(&self, turn: usize, path: &Path) -> Option<Stood> {
        let (usual, usual_digest) = self.usual.get(turn)?;
        if path.digest() == *usual_digest {
            return Some((Self::USUAL, path.len(), Vec::new()));
        }
        let differences = usual.differences(path, &self.kinds);
        let mut hasher = DefaultHasher::new();
        (&differences, path.len()).hash(&mut hasher);
        let differences = differences.into_iter().map(|(_, it)| it);
        Some((hasher.finish().max(1), path.len(), differences.collect()))
    }

    fn insert(&mut self, which: usize, (digest, long, differences): Stood) {
        self.differences.extend(differences);
        self.others.insert(which, (digest, long));
    }

    /// Adds what it does with each secret in a process of its own, so that nothing that one leaves
    /// behind, as in a list of errors, changes what comes after it.
    pub(super) fn add_alone(
        &mut self,
        own: &[Patch],
        changes: &[Vec<Patch>],
    ) -> Result<(), String> {
        let (followed, most) = (self.followed, self.longest);
        let usual = at_once(&[(); 2], |()| followed.alone(own, None, most))?;
        let usual: Option<Vec<_>> = usual.into_iter().collect();
        let usual = usual.filter(|all| all.iter().all(|path| path.len() <= most));
        let Some(usual) = usual else {
            self.why = Some(Why::Long);
            return Ok(());
        };
        let usual: Vec<_> = usual
            .into_iter()
            .map(|path| {
                let digest = path.digest();
                (path, digest)
            })
            .collect();
        if usual
            .iter()
            .any(|(_, digest)| usual.first().is_some_and(|(_, first)| first != digest))
        {
            self.why = Some(Why::Restless);
            return Ok(());
        }
        let most = longest(usual.first().map_or(0, |(path, _)| path.len()));
        self.usual = usual.into_iter().take(1).collect();
        self.kinds = followed.kinds(&self.addresses());
        let seen = &*self;
        let each = at_once(changes, |change| {
            let path = followed.alone(own, Some(change), most)?;
            Ok(path.and_then(|path| seen.stood(0, &path)))
        })?;
        for (which, stood) in each.into_iter().enumerate() {
            if let Some(stood) = stood {
                self.insert(which, stood);
            }
        }
        Ok(())
    }

    /// Adds one of the first calls, all with the driver's own.
    fn warm(&mut self, place: usize, path: Path) -> Option<usize> {
        if place == 0 {
            self.first.clear();
        }
        if path.len() > self.longest {
            self.why = Some(Why::Long);
            return None;
        }
        let most = longest(path.len());
        self.first.push(path);
        if place.saturating_add(1) < WARM {
            return Some(most);
        }
        let digests: Vec<_> = self.first.iter().map(Path::digest).collect();
        // What is readied once and kept is there by then.
        let late = digests.get(WARM / 3..).unwrap_or_default();
        let is_turn = |turn: &usize| {
            late.iter()
                .zip(late.iter().skip(*turn))
                .all(|(a, b)| a == b)
        };
        let Some(turn) = (1..=TURNS).find(is_turn) else {
            self.why = Some(Why::Restless);
            return None;
        };
        let first = self.first.drain(..).zip(digests);
        self.usual = first.skip(WARM.saturating_sub(turn)).collect();
        self.kinds = self.followed.kinds(&self.addresses());
        Some(most)
    }

    /// Where the instructions are that it usually runs.
    fn addresses(&self) -> BTreeSet<u64> {
        let usual = self.usual.iter();
        usual.flat_map(|(path, _)| path.addresses()).collect()
    }

    /// The numbers that the program itself may compare the secret with.
    pub(super) fn constants(&self) -> BTreeSet<u64> {
        self.followed.constants(&self.addresses())
    }

    /// Why nothing can be told.
    pub(super) fn why(&self) -> Option<Why> {
        let nothing = self.others.is_empty().then_some(Why::Fails);
        self.why.clone().or(nothing)
    }

    /// How many instructions the first two calls took.
    pub(super) fn counts(&self) -> [usize; 2] {
        let other = self.others.values().next().map(|(_, count)| *count);
        [
            self.usual.first().map_or(0, |(path, _)| path.len()),
            other.unwrap_or_default(),
        ]
    }

    pub(super) fn tried<'b>(&self, secrets: &'b [Vec<i128>]) -> impl Iterator<Item = Tried<'b>> {
        let others = self.others.iter();
        others.filter_map(|(which, (digest, _))| {
            Some(Tried {
                secret: secrets.get(*which)?,
                digest: *digest,
            })
        })
    }

    /// Looks at what it divides too. False if that are too many numbers.
    pub(super) fn divide(&mut self, own: &[Patch], changes: &[Vec<Patch>]) -> Result<bool, String> {
        let divisions = self.kinds.iter();
        let divisions = divisions.filter(|(_, kind)| **kind == Kind::Division);
        let divisions: BTreeSet<_> = divisions.map(|(at, _)| *at).collect();
        if divisions.is_empty() {
            return Ok(true);
        }
        let Some(usual) = self.followed.divided(own, &divisions) else {
            return Ok(false);
        };
        let which: Vec<_> = self.others.keys().copied().take(DIVIDED).collect();
        let each = at_once(&which, |which| {
            let change = changes.get(*which).map_or(own, Vec::as_slice);
            Ok(self.followed.divided(change, &divisions))
        })?;
        for (which, other) in which.iter().zip(each) {
            self.compare_divided(*which, &usual, &other.unwrap_or_default());
        }
        Ok(true)
    }

    /// Given what each division divided, by where it is.
    fn compare_divided(&mut self, which: usize, usual: &[(u64, u64)], other: &[(u64, u64)]) {
        let pairs = usual.iter().zip(other);
        let same_way = pairs.take_while(|((at, _), (other, _))| at == other);
        let differ = same_way.filter(|(one, other)| one != other);
        let places: BTreeSet<_> = differ.map(|((at, _), _)| *at).collect();
        if let Some((digest, _)) = self.others.get_mut(&which)
            && !places.is_empty()
        {
            let mut hasher = DefaultHasher::new();
            (*digest, other).hash(&mut hasher);
            *digest = hasher.finish();
        }
        for at in places {
            let within = self
                .usual
                .first()
                .and_then(|(path, _)| path.first(at, &self.kinds));
            self.differences.extend(within.map(|within| Difference {
                shows: Shows::Division,
                within,
            }));
        }
    }

    /// Whether nothing was seen to differ.
    pub(super) const fn is_same(&self) -> bool {
        self.differences.is_empty()
    }

    /// Adds where others were seen to differ.
    pub(super) fn add_places_of(&mut self, others: Self) {
        self.differences.extend(others.differences);
    }

    /// What shows the secret, and where, each once.
    pub(super) fn places(&self) -> Vec<(Shows, Option<Line>)> {
        let all = || self.differences.iter();
        let within: Vec<_> = all().map(|it| it.within.as_slice()).collect();
        let lines = self.followed.lines(&within);
        let mut places = Vec::new();
        for place in all().map(|it| it.shows).zip(lines) {
            if !places.contains(&place) {
                places.push(place);
            }
        }
        places
    }
}

fn longest(usual: usize) -> usize {
    let times = usual.saturating_mul(LONGER);
    times.max(usual.saturating_add(LONGER_BY))
}
