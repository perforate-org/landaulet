//! Verifies that `#[cost]` and `of!` work from a `#![no_std]` crate.

#![no_std]

use landaulet::{Declared, cost, of};

const LIMIT: usize = 32;

struct Ring;

impl Ring {
    const CAP: u16 = 256;

    #[cost(if n <= LIMIT { n } else { log(n) }, max: Self::CAP, name: Ring::find)]
    const fn find(n: usize) -> usize {
        n
    }
}

#[cost(log(n))]
const fn probe(n: usize) -> usize {
    n
}

#[test]
fn cost_attribute_works_without_std() {
    let ring: Declared = of!(Ring::find);
    assert_eq!(ring.name(), "Ring::find");
    assert_eq!(
        ring.cost(),
        "if n <= LIMIT {n} else {log (n)}, max : Self::CAP"
    );
    assert_eq!(ring.constant("LIMIT"), Some(32.0));
    assert_eq!(ring.constant("Self::CAP"), Some(256.0));
    assert!(ring.code().is_some());
    assert_eq!(Ring::find(4), 4);

    let free: Declared = of!(probe);
    assert_eq!(free.name(), "probe");
    assert_eq!(free.cost(), "log (n)");
    assert_eq!(probe(8), 8);
}
