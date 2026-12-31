//! Thread-local accumulator for driver-reported deterministic domain metrics.

use std::cell::RefCell;
use std::collections::BTreeMap;

thread_local! {
    static ACTIVE: RefCell<Option<BTreeMap<String, u64>>> = const { RefCell::new(None) };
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
