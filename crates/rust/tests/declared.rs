//! What the attribute leaves beside a function.

#![expect(clippy::unwrap_used, reason = "a test stops at the first surprise")]

use landaulet::{Bench, Points, cost, of};
use landaulet_core::{Case, Declaration, Sizes};

const FEW: usize = 32;

struct Table;

impl Table {
    const MOST: u32 = 4096;

    /// Every way to write a token: constants of the crate and the type, a field, a raw name.
    #[cost(
        if key.len <= FEW { 2.5 * key.len }
        else if key.len < Self::MOST { log(key.len) ^ 2 }
        else { r#type * std::cmp::max(key.len) },
        worst: ?,
        max: Self::MOST,
        name: Table::get,
    )]
    fn get() {}
}

fn declared() -> Declaration {
    let points = || Points::at("key.len", [1.0]);
    let get = Bench::new(of!(Table::get), points(), |_| ()).run(|()| Table::get());
    let described = format!("{get:?}");
    assert!(described.contains(r#"name: "Table::get""#), "{described}");
    let given = of!(Table::get);
    let value = |name: &str| given.constant(name);
    Declaration::read(given.name(), given.cost(), &value).unwrap()
}

#[test]
fn a_declaration_reads_as_it_is_written() {
    let get = declared();
    let average = get.cost(Case::Average).unwrap();
    let formulas: Vec<_> = average.formulas().map(ToString::to_string).collect();
    let written = [
        "2.5 * key.len",
        "log (key.len) ^ 2",
        "type * std::cmp::max (key.len)",
    ];
    assert_eq!(formulas, written);
    let part = |len| average.part_of(&Sizes::from_iter([("key.len", len)]));
    assert_eq!([part(32.0), part(33.0), part(4096.0)], [0, 1, 2]);
    assert_eq!(get.cost(Case::Worst), None);
    assert_eq!(get.limits().max(), Some(4096.0));
}
