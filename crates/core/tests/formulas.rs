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
        "log(n, m)",
        "sqrt()",
    ] {
        assert!(text.parse::<Formula>().is_err(), "{text}");
    }
}

#[test]
fn a_mean_of_two_terms_is_within_their_sum() {
    for (term, sum, is_within) in [
        ("n * m", "n^2 + m^2", true),
        ("n * m * log2(n)", "n^2 + m^2", false),
        (
            "m * log2(m) * log2(n)",
            "m * sqrt(m) + sqrt(n) * log2(n)^2",
            true,
        ),
        ("n * log2(n) * sqrt(m) * log2(m)", "n^2 * sqrt(n) + m", true),
        ("n * m * log2(n)", "n^2 * log2(n)^2 + m^2", true),
        ("n * m * log2(n)", "n^2 * log2(n) + m^2", false),
        ("n^2 * m", "n^3 + m^3", true),
        ("n^2 * m", "n^2 + m^3", false),
        ("n * m", "n * log2(m) + m", false),
    ] {
        assert_eq!(order(term).is_within(&order(sum)), is_within, "{term}");
    }
    assert_eq!(order("n^2 + n * m + m^2"), order("n^2 + m^2"));
}

#[test]
fn a_mean_of_many_terms_is_within_their_sum() {
    for (term, sum, is_within) in [
        ("n * m * k", "n^3 + m^3 + k^3", true),
        ("n * m * k * log2(n)", "n^3 + m^3 + k^3", false),
        ("n * m * k * log2(n)", "n^3 * log2(n)^3 + m^3 + k^3", true),
        ("n * m * k * log2(n)", "n^3 * log2(n)^2 + m^3 + k^3", false),
        (
            "n * m * k * log2(n) * log2(m)",
            "n^4 + m^3 * log2(m)^3 + k^3",
            true,
        ),
        ("n^2 * m * k", "n^4 + m^4 + k^4", true),
        ("n^2 * m * k", "n^3 + m^3 + k^3", false),
        ("a * b * c * d", "a^4 + b^4 + c^4 + d^4", true),
        ("a * b * c * d", "a^3 + b^4 + c^4 + d^4", false),
    ] {
        assert_eq!(
            order(term).is_within(&order(sum)),
            is_within,
            "{term} within {sum}"
        );
    }
    assert_eq!(
        order("n^3 + m^3 + k^3 + n * m * k"),
        order("n^3 + m^3 + k^3")
    );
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
        "if <= 32 { d } else { 1 }",
        "if MOST <= 32 { d } else { 1 }",
        "if d <= 32 { ? } else { 1 }",
        "n * MOST",
    ] {
        assert!(Declaration::read("f", text, &|_| None).is_err(), "{text}");
    }
}

#[test]
fn a_root_is_taken_only_of_what_has_one() {
    assert_eq!(cost("sqrt(4 * n^2 * log2(n)^4)"), cost("2 * n * log2(n)^2"));
    assert_eq!(cost("sqrt(n)"), cost("sqrt(sqrt(n^2))"));
    for text in [
        "sqrt(sqrt(n))",
        "sqrt(n * log2(n))",
        "sqrt(n + 1)",
        "sqrt(-4 * n)",
    ] {
        assert!(text.parse::<Formula>().is_err(), "{text}");
    }
}

#[test]
fn a_size_that_becomes_a_cost_is_put_in_wherever_it_stands() {
    let with = [("n".to_owned(), cost("4 * m^2"))].into();
    let becomes = |text| cost(text).substitute(&with).unwrap();
    assert_eq!(becomes("n^2 + 3 * k"), cost("16 * m^4 + 3 * k"));
    assert_eq!(becomes("sqrt(n)"), cost("2 * m"));
    assert_eq!(becomes("n * sqrt(n)"), cost("8 * m^3"));
    assert_eq!(
        becomes("log2(n)^2"),
        cost("4 * log2(m)^2 + 8 * log2(m) + 4")
    );
    let sum = [("n".to_owned(), cost("m + 1"))].into();
    assert!(cost("n^2").substitute(&sum).is_ok());
    assert!(cost("sqrt(n)").substitute(&sum).is_err());
    assert!(cost("log2(n)").substitute(&sum).is_err());
}

#[test]
fn a_cost_is_shown_as_mathematics_writes_it() {
    let shown = |text| Math::of(&cost(text)).to_string();
    assert_eq!(shown("21.7 * d + 485"), "21.7(d + 22.4)");
    assert_eq!(shown("d + 485"), "d + 485");
    assert_eq!(shown("0.375 * n - 15.6"), "0.375 n − 15.6");
    assert_eq!(shown("3 * n"), "3 n");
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
    assert_eq!(half("m + n + 5"), None);
    close("n^2 + n + 110", 10.0);
    close("n + 1000", 1000.0);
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

    /// Large sizes of all proportions, by their logarithms: a term is as large as the sum of its
    /// powers times these. The number of logarithms does not matter for it then.
    #[test]
    fn a_term_is_within_a_sum_that_is_as_large_everywhere(
        term in (0..5u32, 0..5u32), sum in prop::collection::vec((0..5u32, 0..5u32), 1..4),
    ) {
        let written = |&(n, m): &(u32, u32)| cost("n").powi(n).times(&cost("m").powi(m));
        let sum_of: Cost = sum.iter().map(written).fold(Cost::constant(1.0), |all, term| all.plus(&term));
        let is_as_large = (0..=60).all(|n| {
            let large = |of: &(u32, u32)| of.0 * n + of.1 * (60 - n);
            sum.iter().any(|other| large(other) >= large(&term))
        });
        prop_assert_eq!(written(&term).order().is_within(&sum_of.order()), is_as_large);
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
    assert!(rule.is_about("contains") && !rule.is_about("insert"));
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
fn several_inputs_can_be_secret() {
    let both = declaration("f", "n, constant_time: key, constant_time: input.0, max: 9");
    assert_eq!(both.secrets(), ["key", "input.0"]);
    assert!(declaration("f", "n").secrets().is_empty());
    for text in [
        "n, constant_time:",
        "n, constant_time: (key)",
        "constant_time: key",
    ] {
        assert!(Declaration::read("f", text, &|_| None).is_err(), "{text}");
    }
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
    assert_eq!(average.large().collect::<Vec<_>>(), [0, 2, 3]);
    let shares: Vec<_> = [0, 2, 3]
        .iter()
        .map(|part| Class::share(&average.classes(*part)))
        .collect();
    assert_eq!(shares, [0.5, 0.25, 0.25]);
    assert_eq!(average.nearest(3, &at(16.0)), Some(at(15.0)));
    assert_eq!(average.nearest(2, &at(12.0)), Some(at(13.0)));
    assert_eq!(average.nearest(0, &at(16.5)), None);

    // A caller may give it a size of any remainder, so the dearest counts.
    let caller = declaration("g", "f(m)");
    let find = |name: &str| (name == "f").then_some(&declared);
    let order = caller.expand(Case::Average, 0, &find).unwrap().order();
    assert_eq!(order.to_string(), "O(m²)");
}

#[test]
fn a_remainder_that_another_implies_is_not_said() {
    for (first, second, said) in [
        ("n % 2 == 0", "n % 4 == 1", "n ≡ 1 (mod 4)"),
        ("n % 2 == 0", "n % 3 == 0", "n ≡ 1 (mod 2), n ≡ 0 (mod 3)"),
        ("n % 2 == 0", "n % 4 != 1", "n ≡ 1 (mod 2), n ≢ 1 (mod 4)"),
        ("n % 2 == 0", "m % 4 == 1", "n ≡ 1 (mod 2), m ≡ 1 (mod 4)"),
        ("n % 4 == 0", "n % 4 == 0", "n ≢ 0 (mod 4), n ≡ 0 (mod 4)"),
    ] {
        let text = format!("if {first} {{ 1 }} else if {second} {{ n * m }} else {{ n }}");
        let classes = declaration("f", &text)
            .cost(Case::Average)
            .unwrap()
            .classes(1);
        let classes: Vec<_> = classes.iter().map(Class::math).collect();
        assert_eq!(classes.join(", "), said);
    }
}

#[test]
fn sizes_are_shown_by_name() {
    let sizes = Sizes::from_iter([("n", 3.0), ("m", 2.5)]);
    assert_eq!(sizes.to_string(), "m = 2.5, n = 3");
}

#[test]
fn the_average_can_be_named() {
    let named = declaration("f", "worst: n^2, average: n");
    assert_eq!(named, declaration("f", "n, worst: n^2"));
}

#[test]
fn a_remainder_reads_as_it_is_written() {
    for (text, written) in [
        ("n % 8 != 3", "n % 8 != 3"),
        ("n % 2 != 0", "n % 2 == 1"),
        ("n % 2 != 1", "n % 2 == 0"),
    ] {
        assert_eq!(text.parse::<Class>().unwrap().to_string(), written);
    }
    for text in [
        "n % 1 == 0",
        "n % 2 == 2",
        "n % 2.5 == 1",
        "n % 4 == 1.5",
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

#[test]
fn which_size_of_a_problem_is_which_is_not_known() {
    let shown = |sizes: &str| -> Vec<_> {
        let calls = declaration("f", sizes).solving("p");
        calls.iter().map(ToString::to_string).collect()
    };
    assert_eq!(shown("n"), ["p(n)"]);
    assert_eq!(shown("x * y"), ["p(x, y)", "p(y, x)"]);
    let three = shown("x * y * z");
    assert_eq!(three.first().unwrap(), "p(x, y, z)");
    assert_eq!(three.len(), 6);
}

#[test]
fn what_comes_every_time_is_the_most_often() {
    for (calls, reads) in [("0.5", false), ("1", true), ("64", true)] {
        let text = format!("1, every({calls}): n");
        let read = Declaration::read("f", &text, &|_| None);
        assert_eq!(read.is_ok(), reads, "{text}");
    }
}

#[test]
fn the_functions_called_are_shown_as_mathematics_writes_them() {
    let shown = |text: &str| text.parse::<Formula>().unwrap().composition();
    assert_eq!(shown("n + 1"), None);
    assert_eq!(
        shown("sort(m) + m * look(n, 2 * m) + (m + 2) * get(n) + 7").unwrap(),
        "T_sort(m) + m · T_look(n, 2 m) + (m + 2) · T_get(n)"
    );
}

#[test]
fn what_comes_once_in_many_calls_is_added_in_its_share() {
    let average = |text: &str| {
        let declared = declaration("f", text);
        let cost = declared.cost(Case::Average).unwrap();
        cost.formulas().next().unwrap().to_string()
    };
    assert_eq!(
        average("n, every(4): merge(n) + 8"),
        "(0.25) * merge(n) + n + 2"
    );
    assert_eq!(
        average("look(n), every(4): merge(n)"),
        "look(n) + (0.25) * merge(n)"
    );
}

#[test]
fn a_size_that_only_tells_the_parts_apart_is_a_size() {
    let declared = declaration("f", "if d <= 32 { n } else { 1 }, worst: m");
    assert_eq!(declared.sizes(), ["d", "n", "m"]);
}

#[test]
fn named_metrics_are_parsed_and_expanded() {
    use landaulet_core::Metric;

    let declared = declaration(
        "scan",
        "n, l1_misses: n, ll_misses: 1, branches: n, mispredicts: log(n), space: m, allocs: 1",
    );
    assert_eq!(declared.sizes(), ["n", "m"]);
    assert_eq!(declared.metrics().count(), 6);
    assert_eq!(
        declared.expand_metric(&Metric::Mispredicts, 0, &|_| None),
        Ok(cost("log2(n)"))
    );
    assert_eq!(
        declared.expand_metric(&Metric::Space, 0, &|_| None),
        Ok(cost("m"))
    );
    assert!(Declaration::read("f", "n, l1_misses: 1, l1_misses: n", &|_| None).is_err());
    assert!(Declaration::read("f", "n, unknown_metric: 1", &|_| None).is_err());

    let custom = declaration(
        "sync",
        "n * log(n), metric(message_bytes): n, metric(queries): 1",
    );
    assert_eq!(
        custom.expand_metric(&Metric::Custom("message_bytes".to_owned()), 0, &|_| None),
        Ok(cost("n"))
    );
    assert_eq!(
        custom.expand_metric(&Metric::Custom("queries".to_owned()), 0, &|_| None),
        Ok(cost("1"))
    );
}

#[test]
fn exponential_formulas_parse_display_and_round_trip() {
    for text in ["2^n", "1.5^n", "1.618^n", "n * 2^n", "3 * 1.5^n + 10"] {
        let parsed = cost(text);
        assert_eq!(cost(&parsed.to_string()), parsed, "{text}");
    }
    assert_eq!(cost("2^(2 * n)"), cost("4^n"));
    assert_eq!(cost("2^(n + 1)"), cost("2 * 2^n"));
    assert_eq!(cost("2^(n + m)"), cost("2^n * 2^m"));
    assert_eq!(cost("log2(2^n)"), cost("n"));
    assert_eq!(cost("sqrt(4^n)"), cost("2^n"));
    assert_eq!(cost("2^n").order().to_string(), "O(2^n)");
    assert_eq!(cost("n * 2^n").order().to_string(), "O(n · 2^n)");
    assert_eq!(
        Math::of(&cost("5 * 1.5^n + 10")).to_string(),
        "5 1.5^n + 10"
    );

    let with = BTreeMap::from([("n".to_owned(), cost("2 * m + 1"))]);
    assert_eq!(cost("2^n").substitute(&with), Ok(cost("2 * 4^m")));

    for bad in ["0.5^n", "2^(n^2)", "n^m"] {
        assert!(bad.parse::<Formula>().is_err(), "{bad}");
    }
}

#[test]
fn exponential_order_comparison_and_convex_hull() {
    let within = |a: &str, b: &str| cost(a).order().is_within(&cost(b).order());

    assert!(within("n^3", "1.1^n"));
    assert!(within("n^2 * log(n)", "1.5^n"));
    assert!(!within("1.1^n", "n^10"));

    assert!(within("1.3^n", "1.5^n"));
    assert!(!within("1.5^n", "1.3^n"));
    assert!(within("1.5^n", "2^n"));

    assert!(within("2^n", "n * 2^n"));
    assert!(!within("n * 2^n", "2^n"));
    assert!(within("n^2 * 2^n", "2.1^n"));

    // Multivariate geometric mean and 3-variable LP convex hull with exponentials.
    assert!(within("2^n * 2^m", "4^n + 4^m"));
    assert!(!within("2^n * 2^m", "3^n + 3^m"));
    assert!(within("2^n * 2^m * 2^k", "8^n + 8^m + 8^k"));
    assert!(!within("2^n * 2^m * 2^k", "7^n + 7^m + 7^k"));
}
