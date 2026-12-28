//! Formulas: read, compared by order and filled in with the functions they call.

#![expect(clippy::unwrap_used, reason = "a test stops at the first surprise")]

use std::collections::BTreeMap;

use landaulet_core::{Case, Cost, Declaration, ExpandError, Formula, Order, Sizes};
use proptest::prelude::*;

fn cost(text: &str) -> Cost {
    let formula: Formula = text.parse().unwrap();
    assert!(formula.calls().is_empty());
    formula.own().clone()
}

fn order(text: &str) -> Order {
    cost(text).order()
}

#[test]
fn a_cost_reads_back() {
    for text in [
        "9 * n * log2(n) + 14",
        "2.5 * m * n - 3 * m",
        "sqrt(n) + log2(n)^2",
        "0.041 * y.len^3",
        "-3 * n + 1",
    ] {
        let read = cost(text);
        assert_eq!(cost(&read.to_string()), read, "{text} became {read}");
    }
    assert_eq!(cost("9*n*log2(n)+14").to_string(), "9 * n * log2(n) + 14");
}

#[test]
fn what_cannot_be_read_is_refused() {
    for text in [
        "",
        "n +",
        "log2(n + 1)",
        "sqrt(n^3 + 1)",
        "n^99",
        "(n",
        "n m",
        "f(g(n))",
        "log2(f(n))",
        "f(n) * g(n)",
        "f(n)^2",
        "1.2.3",
        "n * -",
    ] {
        assert!(text.parse::<Formula>().is_err(), "{text}");
    }
}

#[test]
fn the_order_is_what_outgrows_the_rest() {
    assert_eq!(
        order("9 * n * log2(n) + 100 * n + 14").to_string(),
        "O(n * log2(n))"
    );
    assert_eq!(order("0").to_string(), "O(1)");
    assert_eq!(
        order("m * log2(n) + m * log2(m) + m"),
        order("m * log2(m * n)")
    );
    assert!(order("log2(n)^2").is_within(&order("sqrt(n)")));
    assert!(!order("n").is_within(&order("sqrt(n) * log2(n)")));
    assert!(!order("n").is_within(&order("m")));
}

fn declared(functions: &[(&str, &str, Option<&str>, Option<&str>)]) -> Vec<Declaration> {
    let read =
        |&(name, average, worst, amortized): &_| Declaration::new(name, average, worst, amortized);
    functions
        .iter()
        .map(read)
        .collect::<Result<_, _>>()
        .unwrap()
}

fn expand(functions: &[Declaration], name: &str, case: Case) -> Result<String, ExpandError> {
    let find = |name: &str| functions.iter().find(|function| function.name() == name);
    find(name)
        .unwrap()
        .expand(case, &find)
        .map(|cost| cost.order().to_string())
}

#[test]
fn a_caller_costs_what_it_calls() {
    let functions = declared(&[
        ("sort", "n * log2(n)", None, None),
        ("look", "log2(n)", None, None),
        ("get", "1", Some("n"), None),
        ("push", "1", Some("n"), Some("1")),
        (
            "join",
            "sort(m) + m * look(n) + m * hit * push()",
            None,
            None,
        ),
        ("gather", "m * get(n)", None, None),
        ("add", "push(n)", None, None),
        ("odd", "m * mystery(n)", None, None),
        ("loop", "loop(n)", None, None),
        ("parse", "n", Some("unknown"), None),
        ("load", "parse(n)", None, None),
    ]);
    let of = |name, case| expand(&functions, name, case);
    assert_eq!(
        of("join", Case::Average).unwrap(),
        "O(m * log2(m) + m * log2(n) + hit * m)"
    );
    // Many pushes in a row cost what each of them does amortized, not the worst of one.
    assert_eq!(of("join", Case::Worst), of("join", Case::Average));
    assert_eq!(of("add", Case::Worst).unwrap(), "O(n)");
    // The worst left out is the same formula with the worst of what it calls.
    assert_eq!(of("gather", Case::Average).unwrap(), "O(m)");
    assert_eq!(of("gather", Case::Worst).unwrap(), "O(m * n)");
    assert_eq!(of("load", Case::Average).unwrap(), "O(n)");
    assert_eq!(
        of("load", Case::Worst),
        Err(ExpandError::Unknown("parse".into()))
    );
    assert_eq!(
        of("odd", Case::Average),
        Err(ExpandError::Unknown("mystery".into()))
    );
    assert_eq!(
        of("loop", Case::Average),
        Err(ExpandError::Unknown("loop".into()))
    );
}

#[test]
fn a_call_must_give_the_sizes_that_matter() {
    let functions = declared(&[
        ("push", "1", Some("n"), None),
        ("add", "push()", None, None),
    ]);
    assert_eq!(expand(&functions, "add", Case::Average).unwrap(), "O(1)");
    assert!(matches!(
        expand(&functions, "add", Case::Worst),
        Err(ExpandError::MissingSize { size, .. }) if size == "n"
    ));
}

#[test]
fn sizes_keep_the_order_in_which_they_are_written() {
    let [function] = declared(&[("f", "y.len * log2(x) + a", Some("y.len * b"), None)])
        .try_into()
        .unwrap();
    assert_eq!(function.sizes(), ["y.len", "x", "a", "b"]);
}

fn a_cost() -> impl Strategy<Value = Cost> {
    let term = (1..9u32, 0..3u32, 0..3u32, 0..3u32).prop_map(|(by, n, m, log)| {
        let powers = cost("n").powi(n).times(&cost("m").powi(m));
        powers
            .times(&cost("log2(n)").powi(log))
            .times(&Cost::constant(f64::from(by)))
    });
    prop::collection::vec(term, 1..4).prop_map(|terms| {
        terms
            .iter()
            .fold(Cost::default(), |sum, term| sum.plus(term))
    })
}

proptest! {
    #[test]
    fn a_shown_cost_is_the_cost(cost in a_cost()) {
        let read: Formula = cost.to_string().parse().unwrap();
        prop_assert_eq!(read.own(), &cost);
    }

    #[test]
    fn a_size_replaced_costs_what_its_value_does(
        cost in a_cost(), by in 1..20u32, a in 2..50u32, m in 1..50u32,
    ) {
        let by = f64::from(by);
        let with = BTreeMap::from([("n".to_owned(), Cost::size("a").powi(2).times(&Cost::constant(by)))]);
        let (a, m) = (f64::from(a), f64::from(m));
        let replaced = cost.substitute(&with).unwrap().eval(&[("a", a), ("m", m)].into_iter().collect::<Sizes>()).unwrap();
        let direct = cost.eval(&[("n", by * a * a), ("m", m)].into_iter().collect::<Sizes>()).unwrap();
        prop_assert!((replaced - direct).abs() <= direct.abs() * 1e-9, "{} and {}", replaced, direct);
    }

    #[test]
    fn a_sum_is_of_the_order_of_neither_less(a in a_cost(), b in a_cost()) {
        let sum = a.plus(&b).order();
        prop_assert!(a.order().is_within(&sum) && b.order().is_within(&sum));
    }

    #[test]
    fn no_text_brings_the_reader_down(text in "[-a-z0-9.+*^(), ]{0,24}") {
        let _: Result<Formula, _> = text.parse();
    }
}

#[test]
fn a_size_that_no_formula_names_comes_last_in_a_call() {
    let get = Declaration::new("get", "log2(key.len)", None, None).unwrap();
    let get = get.on(["key.len", "map.len"]);
    assert_eq!(get.sizes(), ["key.len", "map.len"]);
}
