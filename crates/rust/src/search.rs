//! The nodes of a search, and which of them led to a result.

use std::cell::RefCell;

use crate::metrics::{is_counting, record};

thread_local! {
    /// The nodes that the search is in, the innermost last: whether each led to a result yet.
    static OPEN: RefCell<Vec<bool>> = const { RefCell::new(Vec::new()) };
}

/// A node of a search, which ends where this is dropped. See [`node`].
#[derive(Debug)]
#[must_use = "the node ends where this is dropped: keep it as `let _node = landaulet::node();`"]
pub struct Node {
    /// How many nodes it is in, while a driver counts.
    within: Option<usize>,
}

/// Says that a search got to a node, until what this returns is dropped: first thing in the call
/// of the recursion, as `let _node = landaulet::node();`. Where there is a result, say
/// [`useful`].
///
/// `landaulet measure --backend driver` sets how many nodes there are (`nodes`) against how many
/// led to a result (`live`), themselves or by a node within: only the others can be pruned. Nothing
/// happens in normal or Valgrind runs.
pub fn node() -> Node {
    let within = is_counting().then(|| {
        record("nodes", 1);
        // Told also if none does.
        record("live", 0);
        OPEN.with(|open| {
            let mut open = open.borrow_mut();
            open.push(false);
            open.len().saturating_sub(1)
        })
    });
    Node { within }
}

/// Says that the search found a result, as a solution or a better one than before, in the
/// innermost [`node`].
pub fn useful() {
    OPEN.with(|open| {
        if let Some(innermost) = open.borrow_mut().last_mut() {
            *innermost = true;
        }
    });
}

impl Drop for Node {
    fn drop(&mut self) {
        let Some(within) = self.within else {
            return;
        };
        let is_live = OPEN.with(|open| {
            let mut open = open.borrow_mut();
            let is_live = open.get(within) == Some(&true);
            open.truncate(within);
            is_live
        });
        if is_live {
            record("live", 1);
            useful();
        }
    }
}
