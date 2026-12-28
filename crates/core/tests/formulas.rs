//! Formulas: read, compared by order and filled in with the functions they call.

#![expect(clippy::unwrap_used, reason = "a test stops at the first surprise")]

use std::collections::BTreeMap;

use landaulet_core::{
    Case, Class, Cost, Declaration, End, ExpandError, Formula, Math, Mean, Order, Problem, Rule,
    Sizes,
};
use proptest::prelude::*;

fn cost(text: &str) -> Cost {
    let formula: Formula = text.parse().unwrap();
    assert!(formula.composition().is_none());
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
        "O(n log n)"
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

fn read(name: &str, text: &str) -> Declaration {
    Declaration::read(name, text, &|_| None).unwrap()
}

/// The order declared for a part of the range, that of large inputs being the last.
fn expand(
    functions: &[Declaration],
    name: &str,
    case: Case,
    part: usize,
) -> Result<String, ExpandError> {
    let find = |name: &str| functions.iter().find(|function| function.name() == name);
    let cost = find(name).unwrap().expand(case, part, &find);
    cost.map(|cost| cost.order().to_string())
}

#[test]
fn a_caller_costs_what_it_calls() {
    let functions = [
        read("sort", "n * log(n)"),
        read("look", "log(n)"),
        read("get", "1, worst: n"),
        read("push", "amortized: 1, worst: n"),
        read("join", "sort(m) + m * look(n) + m * hit * push()"),
        read("gather", "m * get(n)"),
        read("add", "push(n)"),
        read("odd", "m * mystery(n)"),
        read("loop", "loop(n)"),
        read("parse", "n, worst: ?"),
        read("load", "parse(n)"),
    ];
    let of = |name, case| expand(&functions, name, case, 0);
    assert_eq!(
        of("join", Case::Average).unwrap(),
        "O(m log m + m log n + hit · m)"
    );
    // Many pushes in a row cost what each of them does amortized, not the worst of one.
    assert_eq!(of("join", Case::Worst), of("join", Case::Average));
    assert_eq!(of("add", Case::Worst).unwrap(), "O(n)");
    // The worst left out is the same formula with the worst of what it calls.
    assert_eq!(of("gather", Case::Average).unwrap(), "O(m)");
    assert_eq!(of("gather", Case::Worst).unwrap(), "O(m · n)");
    assert_eq!(of("load", Case::Average).unwrap(), "O(n)");
    let unknown = |name: &str| Err(ExpandError::Unknown(name.into()));
    assert_eq!(of("load", Case::Worst), unknown("parse"));
    assert_eq!(of("odd", Case::Average), unknown("mystery"));
    assert_eq!(of("loop", Case::Average), unknown("loop"));
}

#[test]
fn what_is_added_once_in_many_calls_counts_for_its_share() {
    let functions = [
        read("merge", "n"),
        read("add", "log(d), every(64): merge(n) + 3"),
        read("fill", "d * add(d, n)"),
        read("bounded", "1, every(64): 1, worst: d"),
    ];
    let add = &functions[1];
    let find = |name: &str| functions.iter().find(|it| it.name() == name);
    let (every, extra) = add.expand_every(&find).unwrap();
    assert!((every.calls() - 64.0).abs() < f64::EPSILON);
    assert_eq!(every.extra().to_string(), "merge(n) + 3");
    let of = |name, case| expand(&functions, name, case, 0).unwrap();
    assert_eq!(of("add", Case::Average), "O(n + log d)");
    assert_eq!(of("add", Case::Worst), "O(n + log d)");
    // Not every one of many calls is the dearest: each is charged its share.
    assert_eq!(of("fill", Case::Worst), of("fill", Case::Average));
    assert_eq!(of("bounded", Case::Worst), "O(d)");
    let mean = add.cost(Case::Average).unwrap().formulas().next().unwrap();
    let at: Sizes = [("n", 1.0), ("d", 1.0)].into_iter().collect();
    let share = mean
        .called_at::<landaulet_core::MissingSize>(&at, |_, _| Ok(640.0))
        .unwrap();
    assert!((share - 10.0).abs() < 1e-9);
    assert_eq!(extra.unwrap().order().to_string(), "O(n)");
}

#[test]
fn a_call_must_give_the_sizes_that_matter() {
    let functions = [read("push", "1, worst: n"), read("add", "push()")];
    assert_eq!(expand(&functions, "add", Case::Average, 0).unwrap(), "O(1)");
    assert!(matches!(
        expand(&functions, "add", Case::Worst, 0),
        Err(ExpandError::MissingSize { size, .. }) if size == "n"
    ));
}

#[test]
fn a_call_costs_what_is_declared_for_the_size_given() {
    let functions = [
        read("look", "if d <= 32 { d } else { 1 }"),
        read("common", "if d < 20 { d * look(d) } else { d * look(d) }"),
        read("few", "n * look(8) + n * look(n)"),
    ];
    let common = |part| expand(&functions, "common", Case::Average, part).unwrap();
    assert_eq!([common(0), common(1)], ["O(d²)", "O(d)"]);
    assert_eq!(expand(&functions, "few", Case::Average, 0).unwrap(), "O(n)");
}

#[test]
fn sizes_keep_the_order_in_which_they_are_written() {
    let function = read("f", "y.len * log(x) + a, worst: y.len * b");
    assert_eq!(function.sizes(), ["y.len", "x", "a", "b"]);
    let get = read("get", "log(key.len)").on(["key.len", "map.len"]);
    assert_eq!(get.sizes(), ["key.len", "map.len"]);
}

#[test]
fn a_cost_may_change_with_the_size() {
    let values = |name: &str| {
        [("INLINE_MAX", 32.0), ("Self::MOST", 4096.0)]
            .iter()
            .find_map(|(known, value)| (*known == name).then_some(*value))
    };
    let text =
        "if d <= INLINE_MAX { d } else if d < Self::MOST { log(d) + w } else { 1 }, worst: d";
    let get = Declaration::read("get", text, &values).unwrap();
    let average = get.cost(Case::Average).unwrap();
    let part = |d| average.part_of(&Sizes::from_iter([("d", d)]));
    assert_eq!(
        [
            part(1.0),
            part(32.0),
            part(33.0),
            part(4095.0),
            part(4096.0)
        ],
        [0, 0, 1, 1, 2]
    );
    let formulas: Vec<_> = average.formulas().map(ToString::to_string).collect();
    assert_eq!(formulas, ["d", "log(d) + w", "1"]);
    let ends: Vec<_> = average.ends().map(End::both_sides).collect();
    assert_eq!(ends, [[32.0, 33.0], [4095.0, 4096.0]]);
    assert_eq!(get.sizes(), ["d", "w"]);
    assert_eq!(
        Declaration::constants("get", text).unwrap(),
        ["INLINE_MAX", "Self::MOST"]
    );
    assert!(Declaration::read("get", text, &|_| None).is_err());
}

#[test]
fn a_declaration_has_a_cost_for_each_case_and_limits() {
    let get = read(
        "get",
        "expected: 1, worst: ?, max: 2_000, half: 22, fixed: 0.5,",
    );
    assert_eq!(get.mean(), Mean::Expected);
    assert_eq!(get.cost(Case::Worst), None);
    assert_eq!(get.cost(Case::Amortized), get.cost(Case::Average));
    let limits = get.limits();
    let limits = [limits.max(), limits.half(), limits.fixed()];
    assert_eq!(limits, [Some(2000.0), Some(22.0), Some(0.5)]);

    let push = read("push", "amortized: 1, worst: n");
    assert_eq!(push.mean(), Mean::Average);
    assert_eq!(push.cost(Case::Average), push.cost(Case::Amortized));
    assert_ne!(push.cost(Case::Worst), push.cost(Case::Average));
}

#[test]
fn what_is_no_declaration_is_refused() {
    for text in [
        "",
        "worst: n",
        "n worst: n",
        "n, n",
        "n, best: 1",
        "n, worst: 1, worst: n",
        "n, expected: 1",
        "n, max: m",
        "?",
        "if d <= 32 { d }",
        "if d <= 32 { d } else 1",
        "if d <= e { d } else { 1 }",
        "if 32 <= d { d } else { 1 }",
        "if d <= 32 { ? } else { 1 }",
        "n * MOST",
    ] {
        assert!(Declaration::read("f", text, &|_| None).is_err(), "{text}");
    }
}

#[test]
fn a_cost_is_shown_as_mathematics_writes_it() {
    let shown = |text| Math::of(&cost(text)).to_string();
    assert_eq!(shown("21.7 * d + 485"), "21.7(d + 22.4)");
    assert_eq!(shown("d + 485"), "d + 485");
    assert_eq!(shown("0.375 * n - 15.6"), "0.375 n − 15.6");
    assert_eq!(shown("50.4 * log(d) + 1221"), "50.4 log₂ d + 1221");
    assert_eq!(
        shown("9 * m * n^2 * log(n) - 3 * sqrt(m)"),
        "9 m · n² log₂ n − 3 √m"
    );
    assert_eq!(
        shown("2 * log(n)^2 + 20000000 * n"),
        "2×10⁷ n + 2 (log₂ n)²"
    );
    assert_eq!(shown("0.00000765 * n^3"), "7.65×10⁻⁶ n³");
    assert_eq!(shown("0"), "0");
}

#[test]
fn half_is_where_the_growth_costs_as_much_as_the_rest() {
    let half = |text| cost(text).half();
    let close = |text, to: f64| {
        let half = half(text).unwrap();
        assert!((half - to).abs() < to * 1e-9, "{text}: {half}");
    };
    close("20 * d + 440", 22.0);
    close("2 * n^2 + 50", 5.0);
    close("10 * log(n) + 40", 16.0);
    assert_eq!(half("3 * n"), Some(0.0));
    assert_eq!(half("3 * n - 5"), Some(0.0));
    assert_eq!(half("12"), None);
    assert_eq!(half("m * n + 5"), None);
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

    #[test]
    fn no_declaration_brings_the_reader_down(
        parts in prop::collection::vec(prop::sample::select(vec![
            "if", "else", "{", "}", "<=", "<", ":", "::", "worst", "amortized", "max", "?", ",",
            "n", "MAX", "7", "+", "*", "(", ")", " ", "é",
        ]), 0..16),
    ) {
        _ = Declaration::read("f", &parts.concat(), &|_| Some(1.0));
    }
}

fn declaration(name: &str, text: &str) -> Declaration {
    Declaration::read(name, text, &|_| None).unwrap()
}

#[test]
fn a_rule_is_about_calls_that_grow_in_number() {
    let rule = Rule::read("m * contains(n)", "n * insert(n) + m * get(n)").unwrap();
    let instead = |text: &str| {
        let caller = declaration("caller", text);
        let calls = caller.reached(&|_| None).unwrap();
        let instead = rule.instead_of(calls.first().unwrap()).unwrap();
        instead.map(|instead| instead.to_string())
    };
    assert_eq!(
        instead("x^2 * contains(2 * y)").unwrap(),
        "(2 * y) * insert(2 * y) + (x^2) * get(2 * y)"
    );
    assert_eq!(instead("3 * contains(y)"), None);
    assert_eq!(instead("x * find(y)"), None);
    assert!(Rule::read("m * n", "n").is_err());
    assert!(Rule::read("2 * contains(n)", "n").is_err());
    assert!(Rule::read("m * contains(n) + 1", "n").is_err());
}

#[test]
fn calls_are_reached_through_what_is_called() {
    let look = declaration("look", "contains(y) + 1");
    let again = declaration("again", "2 * look(z) + again(z)");
    let count = declaration("count", "x * again(x + 1)");
    let find = |name: &str| match name {
        "look" => Some(&look),
        "again" => Some(&again),
        _ => None,
    };
    let calls = count.reached(&find).unwrap();
    let calls: Vec<_> = calls.iter().map(ToString::to_string).collect();
    assert_eq!(
        calls,
        [
            "(x) * again(x + 1)",
            "(2 * x) * look(x + 1)",
            "(2 * x) * contains(x + 1)",
            "(x) * again(x + 1)",
        ]
    );
}

#[test]
fn what_is_kept_needs_a_reason() {
    let kept = declaration(
        "f",
        r#"n * find(n), keep(Vec::find): "few, \"16\" at most", max: 9"#,
    );
    let (kept, stale) = kept.kept_among(&["Vec::find"]);
    assert!(stale.is_empty());
    let said: Vec<_> = kept.iter().map(|it| (it.callee(), it.reason())).collect();
    assert_eq!(said, [("Vec::find", "few, \"16\" at most")]);
    for text in [
        "n, keep(find)",
        "n, keep(find): few",
        "n, keep(find): \"few",
        "n, keep(find): \" \"",
        "keep(find): \"few\", n",
    ] {
        assert!(Declaration::read("f", text, &|_| None).is_err(), "{text}");
    }
    // A function of that name is no such note.
    assert_eq!(declaration("f", "keep(n)").calls().next(), Some("keep"));
}

#[test]
fn a_cost_can_change_with_a_remainder() {
    let text =
        "if n % 2 == 0 { 1 } else if n <= 9 { n } else if n % 4 == 1 { n^2 } else { log(n) }";
    let declared = declaration("f", text);
    let average = declared.cost(Case::Average).unwrap();
    let at = |n: f64| Sizes::from_iter([("n", n)]);
    let part = |n| average.part_of(&at(n));
    assert_eq!([part(4.0), part(9.0), part(13.0), part(11.0)], [0, 1, 2, 3]);
    let classes = |part| {
        let classes = average.classes(part);
        classes.iter().map(Class::math).collect::<Vec<_>>()
    };
    assert_eq!(classes(0), ["n ≡ 0 (mod 2)"]);
    assert_eq!(classes(1), ["n ≡ 1 (mod 2)"]);
    assert_eq!(classes(2), ["n ≡ 1 (mod 4)"]);
    assert_eq!(classes(3), ["n ≡ 1 (mod 2)", "n ≢ 1 (mod 4)"]);
    let shares: Vec<_> = [0, 2, 3]
        .iter()
        .map(|part| Class::share(&average.classes(*part)))
        .collect();
    assert_eq!(shares, [0.5, 0.25, 0.25]);
    assert_eq!(average.nearest(3, &at(16.0)), Some(at(15.0)));
    assert_eq!(average.nearest(0, &at(16.5)), None);

    // A caller may give it a size of any remainder, so the dearest counts.
    let caller = declaration("g", "f(m)");
    let find = |name: &str| (name == "f").then_some(&declared);
    let order = caller.expand(Case::Average, 0, &find).unwrap().order();
    assert_eq!(order.to_string(), "O(m²)");
}

#[test]
fn a_remainder_reads_as_it_is_written() {
    for (text, written) in [("n % 8 != 3", "n % 8 != 3"), ("n % 2 != 0", "n % 2 == 1")] {
        assert_eq!(text.parse::<Class>().unwrap().to_string(), written);
    }
    for text in [
        "n % 1 == 0",
        "n % 2 == 2",
        "n % 2.5 == 1",
        "n % 2 < 1",
        "n",
        "n % 2 == 0 1",
    ] {
        assert!(text.parse::<Class>().is_err(), "{text}");
    }
}

#[test]
fn a_problem_is_said_or_taken_from_the_name() {
    let said = declaration("f", "x * y, solves: edit_distance(x, y)");
    assert!(
        matches!(said.problem(), Problem::Said(call) if call.to_string() == "edit_distance(x, y)")
    );
    let named = declaration("Text::lcs", "x * y");
    assert!(matches!(named.problem(), Problem::Named(call) if call.to_string() == "lcs(x, y)"));
    for text in ["n, solves: n", "n, solves: 2 * lcs(n, n)", "n, solves: lcs"] {
        assert!(Declaration::read("f", text, &|_| None).is_err(), "{text}");
    }
}
