//! Thread-local accumulator for driver-reported deterministic domain metrics.

use std::any::{Any, TypeId};
use std::cell::RefCell;
use std::collections::{BTreeMap, HashSet};
use std::hash::Hash;

thread_local! {
    static ACTIVE: RefCell<Option<BTreeMap<String, u64>>> = const { RefCell::new(None) };
    /// The states of the current call, a `HashSet` for each type of key.
    static STATES: RefCell<BTreeMap<TypeId, Box<dyn Any>>> = const { RefCell::new(BTreeMap::new()) };
}

/// Returns whether the current thread is inside a `driver count` measurement run.
#[must_use]
pub fn is_counting() -> bool {
    ACTIVE.with(|cell| cell.borrow().is_some())
}

/// Records a deterministic domain metric value (e.g. `"message_bytes"`, `"queries"`, `"pages_read"`,
/// `"space"`) for the current `driver count` run.
///
/// Values are summed across rounds when measured with `landaulet measure --backend driver` and
/// ignored with negligible overhead during normal or Valgrind runs.
pub fn record(metric: &str, value: u64) {
    ACTIVE.with(|cell| {
        if let Some(map) = cell.borrow_mut().as_mut() {
            let entry = map.entry(metric.to_owned()).or_insert(0);
            *entry = entry.saturating_add(value);
        }
    });
}

/// Says that the function got to the state `key` of the problem it solves: what a call of a
/// recursion is given, as `(i, j)`.
///
/// `landaulet measure --backend driver` sets how often that happens (`calls`) against how many
/// different states there are (`states`), and says so where the same is solved again and again. Say
/// it first thing in the call, before a result kept is looked up. Leave out of the key what does
/// not change the result. Each call that is measured starts without any states, and nothing happens
/// in normal or Valgrind runs.
pub fn state<K: Eq + Hash + 'static>(key: K) {
    if !is_counting() {
        return;
    }
    record("calls", 1);
    let is_new = STATES.with(|cell| {
        // Only the key's own `Eq` or `Hash` could get here while the states are in use.
        let Ok(mut states) = cell.try_borrow_mut() else {
            return false;
        };
        let of_type = states
            .entry(TypeId::of::<K>())
            .or_insert_with(|| Box::new(HashSet::<K>::new()));
        let of_type = of_type.downcast_mut::<HashSet<K>>();
        of_type.is_some_and(|known| known.insert(key))
    });
    if is_new {
        record("states", 1);
    }
}

/// Starts the next call without any states.
pub(crate) fn forget_states() {
    // Taken out first: dropping a key may run code of its own.
    let states = STATES.with(|cell| cell.try_borrow_mut().map(|mut it| std::mem::take(&mut *it)));
    drop(states);
}

/// Runs `action` while collecting all [`record`] calls made on the current thread.
pub(crate) fn collect(action: impl FnOnce()) -> BTreeMap<String, u64> {
    struct Guard(Option<BTreeMap<String, u64>>);

    impl Drop for Guard {
        fn drop(&mut self) {
            let previous = self.0.take();
            ACTIVE.with(|cell| *cell.borrow_mut() = previous);
        }
    }

    let previous = ACTIVE.with(|cell| cell.borrow_mut().replace(BTreeMap::new()));
    let _guard = Guard(previous);
    action();
    ACTIVE
        .with(|cell| cell.borrow_mut().take())
        .unwrap_or_default()
}
