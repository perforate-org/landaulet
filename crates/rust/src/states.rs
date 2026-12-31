//! The states that a function got to, and how often it solved them.

use std::any::{Any, TypeId};
use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap};
use std::hash::Hash;
use std::hint::black_box;

use crate::metrics::{is_counting, record};

thread_local! {
    static STATES: RefCell<States> = const { RefCell::new(States::new()) };
}

/// Those of the current call.
struct States {
    /// Which state a key is, in a `HashMap` for each type of key.
    keys: BTreeMap<TypeId, Box<dyn Any>>,
    /// Whether each asked for another in any of its calls: one that then asks for none only looked
    /// its result up.
    asks: Vec<bool>,
    /// The calls that the function is in, the innermost last.
    open: Vec<Open>,
}

/// A call for a state.
struct Open {
    state: usize,
    /// Where on the stack it is. What it calls is further down.
    at: usize,
    does: Does,
}

/// What a call does for its state, as far as it is known.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Does {
    /// It solves it, and is counted as one that does.
    Solve,
    /// It has asked for no other state yet, where the same state did before.
    LookUp,
}

/// Says that the function got to the state `key` of the problem it solves: what a call of a
/// recursion is given, as `(i, j)`.
///
/// `landaulet measure --backend driver` sets how often a state is solved (`solved`) against how many
/// different ones there are (`states`), and says so where the same is solved again and again. A call
/// that asks for no other state, where the same state did before, has only looked up a result kept
/// and is not one that solves it. All are counted as `calls`.
///
/// Say it first thing in the call, before a result kept is looked up. Leave out of the key what does
/// not change the result. Each call that is measured starts without any states, and nothing happens
/// in normal or Valgrind runs.
pub fn state<K: Eq + Hash + 'static>(key: K) {
    if !is_counting() {
        return;
    }
    record("calls", 1);
    let at = place();
    // Only the key's own `Eq` or `Hash` could get here while the states are in use.
    let added = STATES.with(|cell| {
        let states = cell.try_borrow_mut();
        states.map(|mut states| states.add(key, at))
    });
    if let Ok([states, solved]) = added {
        record("states", states);
        record("solved", solved);
    }
}

/// Starts the next call without any states.
pub(crate) fn forget_states() {
    // Taken out first: dropping a key may run code of its own.
    let new = States::new();
    let states = STATES.with(|cell| {
        cell.try_borrow_mut()
            .map(|mut it| std::mem::replace(&mut *it, new))
    });
    drop(states);
}

/// Where on the stack the caller is: the same for all it calls itself.
#[inline(never)]
fn place() -> usize {
    let here = 0_u8;
    std::ptr::from_ref(black_box(&here)).addr()
}

impl States {
    const fn new() -> Self {
        Self {
            keys: BTreeMap::new(),
            asks: Vec::new(),
            open: Vec::new(),
        }
    }

    /// Adds a call for the state of a key. Returns how many more states there are than before, and
    /// how many more calls that solve theirs.
    fn add<K: Eq + Hash + 'static>(&mut self, key: K, at: usize) -> [u64; 2] {
        let next = self.asks.len();
        let state = self.find(key);
        [u64::from(state == next), self.enter(state, at)]
    }

    /// The state of a key, which may be a new one.
    fn find<K: Eq + Hash + 'static>(&mut self, key: K) -> usize {
        let of_type = self.keys.entry(TypeId::of::<K>());
        let of_type = of_type.or_insert_with(|| Box::new(HashMap::<K, usize>::new()));
        let next = self.asks.len();
        let of_type = of_type.downcast_mut::<HashMap<K, usize>>();
        let state = of_type.map_or(next, |known| *known.entry(key).or_insert(next));
        if state == next {
            self.asks.push(false);
        }
        state
    }

    /// Goes into a call for a state. Returns how many more calls than before solve theirs.
    fn enter(&mut self, state: usize, at: usize) -> u64 {
        // The stack grows down on all that this runs on: those no higher have ended.
        while self.open.last().is_some_and(|open| open.at <= at) {
            self.open.pop();
        }
        let mut solved = 0;
        if let Some(caller) = self.open.last_mut() {
            solved += u64::from(caller.does == Does::LookUp);
            caller.does = Does::Solve;
            if let Some(asks) = self.asks.get_mut(caller.state) {
                *asks = true;
            }
        }
        let does = match self.asks.get(state) {
            Some(true) => Does::LookUp,
            Some(false) | None => Does::Solve,
        };
        self.open.push(Open { state, at, does });
        solved + u64::from(does == Does::Solve)
    }
}
