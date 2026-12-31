use serde_json::{Value, json};

use super::{Changed, Comparison, Standing, Version, What};

/// A function of one size, with what it promises and how it is measured to grow, on average.
fn function(name: &str, promised: &str, measured: &str) -> Value {
    json!({ "name": name, "facts": {
        "sizes": ["n"],
        "each": [{
            "of": "average",
            "promised": [{ "grows": promised }],
            "measured": [{ "grows": [measured] }],
            "stands": "holds",
        }],
        "leads_to": [],
    } })
}

/// The same with something else in it.
fn with(mut function: Value, at: &str, value: Value) -> Value {
    *function.pointer_mut(at).unwrap() = value;
    function
}

fn leaning(mut function: Value, callee: &str) -> Value {
    function["leans"] =
        json!([{ "callee": callee, "verdict": "unpromised", "found": "", "advice": "" }]);
    function
}

fn compare(before: &[Value], after: &[Value]) -> Comparison {
    let version = |functions: &[Value]| {
        Version::read(&json!({ "functions": functions }).to_string()).unwrap()
    };
    Comparison::new(&version(before), &version(after))
}

/// How a function stands that was the first and is now the second.
fn standing(before: Value, after: Value) -> Standing {
    compare(&[before], &[after]).standing()
}

fn only(comparison: &Comparison) -> &Changed {
    let [changed] = comparison.changed.as_slice() else {
        panic!("{:?}", comparison.changed);
    };
    changed
}

#[test]
fn a_weaker_promise_breaks_though_it_is_kept() {
    let was = || function("look", "log2(n)", "log2(n)");
    assert_eq!(
        standing(was(), function("look", "n", "n")),
        Standing::Breaks
    );
    // The promise alone counts.
    assert_eq!(
        standing(was(), function("look", "n", "log2(n)")),
        Standing::Breaks
    );
    assert_eq!(standing(was(), function("look", "1", "1")), Standing::Keeps);
    assert_eq!(compare(&[was()], &[was()]).kept, 1);
}

#[test]
fn growing_within_the_promise_is_only_told() {
    let comparison = compare(&[function("f", "n", "1")], &[function("f", "n", "n")]);
    assert_eq!(comparison.standing(), Standing::Keeps);
    let changes = &only(&comparison).changes;
    assert!(matches!(changes[0].what, What::Grew { .. }), "{changes:?}");
}

#[test]
fn what_is_broken_before_is_no_change() {
    let broken = || {
        with(
            function("f", "1", "n"),
            "/facts/each/0/stands",
            "broken".into(),
        )
    };
    assert_eq!(standing(broken(), broken()), Standing::Keeps);
    assert_eq!(
        standing(function("f", "1", "1"), broken()),
        Standing::Breaks
    );
}

#[test]
fn other_sizes_are_not_compared() {
    let mut renamed = function("f", "m", "m");
    renamed["facts"]["sizes"] = json!(["m"]);
    assert_eq!(
        standing(function("f", "n", "n"), renamed),
        Standing::Unsettled
    );
}

#[test]
fn each_remainder_is_compared_with_its_own() {
    let promised = |even: &str, odd: &str| {
        let each = json!([
            { "when": ["n % 2 == 0"], "grows": even },
            { "when": ["n % 2 != 0"], "grows": odd },
        ]);
        with(function("f", "1", "1"), "/facts/each/0/promised", each)
    };
    assert_eq!(
        standing(promised("1", "n"), promised("1", "n")),
        Standing::Keeps
    );
    assert_eq!(
        standing(promised("1", "n"), promised("n", "n")),
        Standing::Breaks
    );
    // One for all is set against both.
    assert_eq!(
        standing(promised("1", "n"), function("f", "n", "1")),
        Standing::Breaks
    );
    assert_eq!(
        standing(function("f", "n", "1"), promised("1", "n")),
        Standing::Keeps
    );
}

#[test]
fn a_mean_for_any_input_is_more_than_one_for_the_usual() {
    let expected = || {
        with(
            function("f", "1", "1"),
            "/facts/each/0/of",
            "expected".into(),
        )
    };
    let average = || function("f", "1", "1");
    assert_eq!(standing(expected(), average()), Standing::Breaks);
    assert_eq!(standing(average(), expected()), Standing::Keeps);
}

#[test]
fn a_limit_may_only_become_lower() {
    let most = |most: u32, stands: &str| {
        let mut function = function("f", "1", "1");
        function["facts"]["limits"] = json!([{ "what": "max", "most": most, "stands": stands }]);
        function
    };
    let was = || most(100, "holds");
    assert_eq!(standing(was(), most(90, "holds")), Standing::Keeps);
    assert_eq!(standing(was(), most(110, "holds")), Standing::Breaks);
    assert_eq!(standing(was(), most(100, "broken")), Standing::Breaks);
    assert_eq!(standing(was(), function("f", "1", "1")), Standing::Breaks);
}

#[test]
fn only_new_leanings_are_told() {
    let caller = || function("caller", "n", "n");
    let old = || leaning(caller(), "find");
    let find = || function("find", "n", "1");
    let comparison = compare(&[caller(), find()], &[old(), find()]);
    assert_eq!(comparison.standing(), Standing::Leans);
    let comparison = compare(&[old(), find()], &[old(), find()]);
    assert_eq!(comparison.standing(), Standing::Keeps);

    // Nobody looked at it before.
    let mut unseen = caller();
    unseen["facts"]["leads_to"] = Value::Null;
    let comparison = compare(&[unseen.clone(), find()], &[old(), find()]);
    assert_eq!(comparison.standing(), Standing::Unsettled);
    // But what it leans on is new.
    let comparison = compare(&[unseen], &[old(), find()]);
    assert_eq!(comparison.standing(), Standing::Leans);
}

#[test]
fn what_is_gone_may_have_another_name() {
    let comparison = compare(&[function("f", "1", "1")], &[function("g", "1", "1")]);
    assert_eq!(comparison.standing(), Standing::Unsettled);
    assert_eq!(comparison.added, ["g"]);
}

#[test]
fn a_change_comes_after_the_one_that_may_be_why() {
    let calls = |mut function: Value, callee: &str| {
        function["facts"]["names"] = json!([callee]);
        function
    };
    let version = |order: &str| {
        [
            calls(function("a", order, order), "b"),
            calls(function("b", order, order), "c"),
            function("c", order, order),
        ]
    };
    let comparison = compare(&version("1"), &version("n"));
    let changed = comparison.changed.iter();
    let changed: Vec<_> = changed
        .map(|it| (it.name.as_str(), it.because.join(", ")))
        .collect();
    let expected = [("c", ""), ("b", "c"), ("a", "b")];
    assert_eq!(changed, expected.map(|(name, why)| (name, why.to_owned())));
}
