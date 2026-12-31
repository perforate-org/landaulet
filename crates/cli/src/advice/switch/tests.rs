use landaulet_core::{Case, Declaration, Point};
use landaulet_protocol::Declared;

use super::better::Reach;
use super::{Place, Switch};
use crate::finding::Finding;
use crate::known::Known;
use crate::measured::Measured;
use crate::record::Entry;

/// Sizes with those on both sides of each switch tried here, and of each step of eight.
const SIZES: [u16; 30] = [
    4, 6, 7, 8, 9, 11, 12, 13, 14, 15, 16, 17, 19, 20, 21, 23, 24, 25, 28, 31, 32, 40, 41, 42, 48,
    64, 80, 96, 128, 256,
];

fn found(known: &mut Known, name: &str, cost: &str, at: impl Fn(f64) -> f64) -> Vec<Switch> {
    let constant = |name: &str| (name == "MOST").then_some(20.0);
    let declaration = Declaration::read(name, cost, &constant).unwrap();
    let points = SIZES
        .map(f64::from)
        .map(|n| Point::new([("n", n)].into_iter().collect(), at(n)));
    let measured = Measured {
        average: points.to_vec(),
        ..Measured::default()
    };
    let findings = known.find(&declaration, &measured, None).unwrap();
    let declared = Declared::new(cost, [("MOST".to_owned(), 20.0)]);
    let entry = Entry::new(declared, |case| {
        let average = findings.first().filter(|_| case == Case::Average);
        average.map(Finding::costs).unwrap_or_default()
    });
    known.learn(name, entry).unwrap();
    Switch::all(known, &declaration, &findings)
}

/// `few` up to a size and `many` after it, of which nothing is declared but how it grows.
fn undeclared(after: f64, few: fn(f64) -> f64, many: fn(f64) -> f64) -> Vec<Switch> {
    let either = |n| if n <= after { few(n) } else { many(n) };
    found(&mut Known::default(), "either", "n^2", either)
}

fn scan(n: f64) -> f64 {
    10.0 * n + 10.0
}

fn halve(n: f64) -> f64 {
    20.0 * n.log2() + 60.0
}

/// The places in which a function that names `MOST` switches, where the other two are measured.
fn declared(scan: fn(f64) -> f64, bound: &str) -> Vec<Switch> {
    let mut known = Known::default();
    found(&mut known, "scan", "n", scan);
    found(&mut known, "halve", "log(n)", halve);
    let cost = format!("if n {bound} MOST {{ scan(n) }} else {{ halve(n) }}");
    let after = if bound == "<" { 19.0 } else { 20.0 };
    let either = |n| if n <= after { scan(n) } else { halve(n) };
    found(&mut known, "either", &cost, either)
}

#[test]
fn a_drop_says_that_the_second_way_should_begin_earlier() {
    let switches = undeclared(40.0, scan, halve);
    let [switch] = switches.as_slice() else {
        panic!("one switch");
    };
    assert!(matches!(switch.place, Place::Late(_)));
    assert!((switch.after - 40.0).abs() < 0.1);
    // At 41 the second way costs 167, as the first does between 15 and 16. They cost the same at 12.
    assert_eq!(switch.place.last(), Some(15.0));
}

#[test]
fn a_rise_to_a_way_that_grows_slower_says_that_it_begins_too_early() {
    let switches = undeclared(20.0, |n| n * n, |n| 20.0 * n + 1000.0);
    let [switch] = switches.as_slice() else {
        panic!("one switch");
    };
    // 43² < 20 · 43 + 1000, but not 44².
    assert!(matches!(switch.place, Place::Early(_)));
    assert_eq!(switch.place.last(), Some(43.0));
}

#[test]
fn what_costs_more_for_every_larger_input_is_no_choice() {
    assert!(undeclared(20.0, |n| 8.0 * n + 100.0, |n| 8.0 * n + 300.0).is_empty());
    assert!(undeclared(20.0, |n| 4.0 * n, |n| 9.0 * n + 200.0).is_empty());
}

#[test]
fn a_switch_where_both_cost_the_same_is_not_told() {
    assert!(undeclared(12.0, scan, halve).is_empty());
}

#[test]
fn what_is_left_of_a_step_is_no_other_way() {
    let by_eight = |n: f64| 5.0 * (n / 8.0).floor() + 10.0 * n.rem_euclid(8.0) + 30.0;
    assert!(undeclared(0.0, by_eight, by_eight).is_empty());
    let by_sixteen = |n: f64| 5.0 * (n / 16.0).floor() + 10.0 * n.rem_euclid(16.0) + 30.0;
    assert!(undeclared(0.0, by_sixteen, by_sixteen).is_empty());
}

#[test]
fn two_functions_measured_themselves_say_what_the_constant_should_be() {
    for (bound, better) in [("<=", 12.0), ("<", 13.0)] {
        let switches = declared(scan, bound);
        let [switch] = switches.as_slice() else {
            panic!("one switch");
        };
        assert!(matches!(switch.place, Place::Late(_)));
        let constant = switch.constant.as_ref().unwrap();
        assert_eq!(
            (constant.name.as_str(), constant.better),
            ("MOST", Some(better))
        );
        assert_eq!(switch.misplaced(), Some("MOST"));
    }
}

#[test]
fn a_first_way_that_costs_less_still_is_followed_as_far_as_it_was_measured() {
    // The same at 256 / 5, where the logarithm is 5.7.
    let early = declared(|n| 2.0 * n + 71.0, "<=");
    assert!(matches!(&early[0].place, Place::Early(it) if it.reach == Reach::Ends));
    let last = early[0].place.last().unwrap();
    assert!(2.0f64.mul_add(last, 71.0) <= halve(last));
    assert!(2.0f64.mul_add(last + 1.0, 71.0) > halve(last + 1.0));
    let always = declared(|n| 0.1 * n + 10.0, "<=");
    assert!(matches!(&always[0].place, Place::Early(it) if it.reach == Reach::AsMeasured));
    assert_eq!(always[0].place.last(), None);
}

#[test]
fn a_constant_in_place_is_said_to_be() {
    let switches = declared(|n| 7.3 * n, "<=");
    assert_eq!(switches[0].place, Place::Right);
    assert_eq!(switches[0].misplaced(), None);
}
