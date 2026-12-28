//! Rust's standard collections, whose costs landaulet brings along:
//!
//! ```sh
//! cargo build --release --example std
//! landaulet measure --record crates/cli/costs/rust.json -- target/release/examples/std
//! ```
//!
//! Elements and keys are `u64`. The average is of a collection with room for what is added: what
//! growing it costs shows in the worst.

#![expect(
    clippy::unwrap_used,
    clippy::stable_sort_primitive,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    reason = "a driver may stop at a mistake"
)]

use std::collections::hash_map::DefaultHasher;
use std::collections::{BTreeMap, BinaryHeap, HashMap, VecDeque};
use std::hash::BuildHasherDefault;
use std::process::ExitCode;

use landaulet::{Bench, Declared, Points, Sizes, Suite};

/// The usual map, but for a seed that is not random: a run costs the same each time.
type Map = HashMap<u64, u64, BuildHasherDefault<DefaultHasher>>;

/// Numbers that look random and are the same in every run.
struct Random(u64);

impl Random {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mixed = (self.0 ^ (self.0 >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        let mixed = (mixed ^ (mixed >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        mixed ^ (mixed >> 31)
    }

    fn below(&mut self, end: usize) -> usize {
        usize::try_from(self.next() % u64::try_from(end).unwrap()).unwrap()
    }
}

/// A collection, the keys in it, the key to use next and where that comes from, and what lies
/// behind it in memory.
struct State<C> {
    of: C,
    keys: Vec<u64>,
    key: u64,
    random: Random,
    behind: Option<Vec<u64>>,
}

impl<C> State<C> {
    /// A collection of the keys.
    fn of(of: C, keys: &[u64]) -> Self {
        Self {
            of,
            keys: keys.to_vec(),
            key: 0,
            random: Random(2),
            behind: None,
        }
    }

    /// Takes a key that is in the collection.
    fn present(&mut self) {
        let at = self.random.below(self.keys.len());
        self.key = self.keys[at];
    }

    /// Takes a key that was in the collection and will not be taken again.
    fn next_present(&mut self) {
        self.key = self.keys.pop().unwrap();
    }

    /// Takes a key that is not in the collection.
    fn absent(&mut self) {
        self.key = self.random.next();
    }
}

fn keys(sizes: &Sizes) -> Vec<u64> {
    let mut random = Random(1);
    (0..sizes.count("n")).map(|_| random.next()).collect()
}

fn declared(name: &'static str, average: &'static str) -> Declared {
    Declared::new(name, average, None, None)
}

/// A collection that is now and then moved to a larger place.
fn growing(name: &'static str, average: &'static str) -> Declared {
    Declared::new(name, average, Some("n"), Some(average))
}

fn on<C: 'static>(declared: Declared, collect: impl Fn(&[u64]) -> C + 'static) -> Bench<State<C>> {
    at(sizes(), declared, collect)
}

/// A tree grows by steps, a level at a time: over many sizes and keys they even out.
fn on_tree(name: &'static str) -> Bench<State<BTreeMap<u64, u64>>> {
    let sizes = Points::doubling("n", 4096, 262_144);
    at(sizes, declared(name, "log2(n)"), tree).rounds(1024)
}

fn at<C: 'static>(
    points: Points,
    declared: Declared,
    collect: impl Fn(&[u64]) -> C + 'static,
) -> Bench<State<C>> {
    let input = move |sizes: &Sizes| {
        let keys = keys(sizes);
        State::of(collect(&keys), &keys)
    };
    Bench::new(declared, points, input).rounds(128)
}

fn sizes() -> Points {
    Points::doubling("n", 2048, 131_072)
}

fn sorted(keys: &[u64]) -> Vec<u64> {
    let mut sorted = keys.to_vec();
    sorted.sort_unstable();
    sorted
}

/// Built key by key, unlike a tree collected at once, whose nodes are all full.
fn tree(keys: &[u64]) -> BTreeMap<u64, u64> {
    let mut tree = BTreeMap::new();
    for key in keys {
        tree.insert(*key, *key);
    }
    tree
}

fn map(keys: &[u64]) -> Map {
    keys.iter().map(|key| (*key, *key)).collect()
}

fn with_room(keys: &[u64]) -> Vec<u64> {
    let mut vec = Vec::with_capacity(keys.len() * 2);
    vec.extend_from_slice(keys);
    vec
}

fn vectors(suite: Suite) -> Suite {
    // Holds no keys, so that the vector stays and has room.
    let roomy = |keys: &[u64]| State {
        keys: Vec::new(),
        ..State::of(with_room(keys), keys)
    };
    let push = Bench::new(growing("Vec::push", "1"), sizes(), move |sizes| {
        roomy(&keys(sizes))
    });
    let push = push
        .rounds(128)
        .worst(Points::doubling("n", 128, 8192), |sizes| {
            let keys = keys(sizes);
            State::of(keys.clone(), &keys)
        });
    let push = push.fresh(|state| {
        // A copy has room for no more than it holds: the push moves it.
        if !state.keys.is_empty() {
            state.of = state.keys.clone();
            // Taken right behind it, so that it cannot grow where it is.
            state.behind = Some(state.keys.clone());
        }
    });
    suite
        .with(push.run(|state| state.of.push(1)))
        .with(on(declared("Vec::pop", "1"), <[u64]>::to_vec).run(|state| state.of.pop()))
        .with(
            on(declared("Vec::insert", "n"), with_room)
                .run(|state| state.of.insert(state.of.len() / 2, 1)),
        )
        .with(
            on(declared("Vec::remove", "n"), <[u64]>::to_vec)
                .run(|state| state.of.remove(state.of.len() / 2)),
        )
        .with(
            on(declared("Vec::clone", "n"), <[u64]>::to_vec)
                .rounds(16)
                .run(|state| state.of.clone()),
        )
        .with(
            on(declared("VecDeque::push_back", "1"), |keys| {
                VecDeque::from(with_room(keys))
            })
            .run(|state| state.of.push_back(1)),
        )
        .with(
            on(declared("VecDeque::pop_front", "1"), |keys| {
                VecDeque::from(keys.to_vec())
            })
            .run(|state| state.of.pop_front()),
        )
}

fn slices(suite: Suite) -> Suite {
    let shuffled = |state: &mut State<Vec<u64>>| {
        for key in &mut state.of {
            *key = state.random.next();
        }
    };
    suite
        .with(
            on(declared("slice::binary_search", "log2(n)"), sorted)
                .fresh(State::present)
                .run(|state| state.of.binary_search(&state.key).is_ok()),
        )
        .with(
            on(declared("slice::contains", "n"), <[u64]>::to_vec)
                .fresh(State::absent)
                .rounds(16)
                .run(|state| state.of.contains(&state.key)),
        )
        .with(
            on(declared("slice::sort", "n * log2(n)"), <[u64]>::to_vec)
                .fresh(shuffled)
                .rounds(4)
                .run(|state| state.of.sort()),
        )
        .with(
            on(
                declared("slice::sort_unstable", "n * log2(n)"),
                <[u64]>::to_vec,
            )
            .fresh(shuffled)
            .rounds(4)
            .run(|state| state.of.sort_unstable()),
        )
        .with(
            on(declared("slice::reverse", "n"), <[u64]>::to_vec)
                .rounds(16)
                .run(|state| state.of.reverse()),
        )
}

fn maps(suite: Suite) -> Suite {
    suite
        .with(
            // The worst is a map whose keys all collide.
            on(Declared::new("HashMap::get", "1", Some("n"), None), map)
                .fresh(State::present)
                .run(|state| state.of.get(&state.key).copied()),
        )
        .with(
            on(growing("HashMap::insert", "1"), map)
                .fresh(State::absent)
                .run(|state| state.of.insert(state.key, 1)),
        )
        .with(
            on(Declared::new("HashMap::remove", "1", Some("n"), None), map)
                .fresh(State::next_present)
                .run(|state| state.of.remove(&state.key)),
        )
        .with(
            on_tree("BTreeMap::get")
                .fresh(State::present)
                .run(|state| state.of.get(&state.key).copied()),
        )
        .with(
            on_tree("BTreeMap::insert")
                .fresh(State::absent)
                .run(|state| state.of.insert(state.key, 1)),
        )
        .with(
            on_tree("BTreeMap::remove")
                .fresh(State::next_present)
                .run(|state| state.of.remove(&state.key)),
        )
}

fn heaps(suite: Suite) -> Suite {
    let heap = |keys: &[u64]| BinaryHeap::from(with_room(keys));
    let push = Declared::new("BinaryHeap::push", "1", Some("n"), Some("log2(n)"));
    suite
        .with(
            on(push, heap)
                .rounds(1024)
                .fresh(State::absent)
                .run(|state| state.of.push(state.key)),
        )
        .with(on(declared("BinaryHeap::pop", "log2(n)"), heap).run(|state| state.of.pop()))
}

fn main() -> ExitCode {
    heaps(maps(slices(vectors(Suite::default())))).main()
}
