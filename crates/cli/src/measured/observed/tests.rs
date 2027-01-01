use landaulet_core::{Metric, Sizes};
use serde_json::{Value, json};

use crate::measured::seen::Observed;

use super::{Behaviour, Data, Way, behaviours};

/// Collects the calls of one function as a driver would tell them.
#[derive(Default)]
struct Told {
    calls: Vec<Value>,
}

impl Told {
    /// Calls the function with the inputs. `body` makes the calls within, and gives the result.
    fn call(
        &mut self,
        within: Option<usize>,
        inputs: &[u32],
        body: impl FnOnce(&mut Self, usize) -> u32,
    ) -> u32 {
        let at = self.calls.len();
        self.calls.push(Value::Null);
        let result = body(self, at);
        let made = u32::try_from(self.calls.len() - at).unwrap();
        self.calls[at] = json!([0, within, inputs, result, false, 10 * made]);
        result
    }

    fn observed(self, inputs: &[&str]) -> Observed {
        let functions = [json!({ "name": "f", "inputs": inputs })];
        let told = json!({ "functions": functions, "calls": self.calls });
        serde_json::from_value(told).unwrap()
    }
}

fn on(sizes: [u32; 3], observe: impl Fn(u32) -> Observed) -> Vec<Behaviour> {
    let on = sizes.map(|n| {
        let sizes: Sizes = [("n", f64::from(n))].into_iter().collect();
        (sizes, observe(n))
    });
    behaviours(&on)
}

fn last(behaviour: &Behaviour, metric: &Metric) -> f64 {
    behaviour.metrics[metric].last().unwrap().cost()
}

/// The path is an input that does not matter.
fn fibonacci(told: &mut Told, within: Option<usize>, n: u32, path: u32) -> u32 {
    told.call(within, &[n, path], |told, at| {
        if n < 2 {
            return n + 1;
        }
        let one = fibonacci(told, Some(at), n - 1, 2 * path);
        one + fibonacci(told, Some(at), n - 2, 2 * path + 1)
    })
}

#[test]
fn an_input_that_does_not_matter_tells_no_states_apart() {
    let seen = on([8, 10, 12], |n| {
        let mut told = Told::default();
        fibonacci(&mut told, None, n, 1);
        told.observed(&["n", "path"])
    });
    assert_eq!(seen.len(), 1);
    assert_eq!(seen[0].without, ["path"]);
    assert_eq!(last(&seen[0], &Metric::States), 13.0);
    assert_eq!(last(&seen[0], &Metric::Solved), 465.0);
}

#[test]
fn nothing_is_told_where_not_all_calls_were_seen() {
    let seen = on([8, 10, 12], |n| {
        let mut told = Told::default();
        fibonacci(&mut told, None, n, 1);
        if n == 12 {
            return serde_json::from_value(json!({ "functions": [], "calls": null })).unwrap();
        }
        told.observed(&["n", "path"])
    });
    assert_eq!(
        seen.first()
            .map_or(0, |it| it.metrics[&Metric::States].len()),
        2
    );
}

#[test]
fn a_result_that_depends_on_something_unseen_is_not_the_same_again() {
    let seen = on([20, 30, 40], |n| {
        let mut told = Told::default();
        told.call(None, &[100], |told, at| {
            for made in 0..n {
                told.call(Some(at), &[1], |_, _| made + 1);
            }
            1
        });
        told.observed(&["n"])
    });
    assert!(seen.is_empty());
}

/// Tries to leave or take each of `n`, and finds what it seeks by taking the last alone.
fn reach(told: &mut Told, within: Option<usize>, left: u32, taken: u32) -> u32 {
    told.call(within, &[left, taken], |told, at| {
        if left == 0 {
            return if taken == 1 { 2 } else { 1 };
        }
        let one = reach(told, Some(at), left - 1, 2 * taken + 1);
        if one == 2 {
            return one;
        }
        reach(told, Some(at), left - 1, 2 * taken)
    })
}

/// Looks for as many numbers as the data holds, at a cost for each. `other` is how many elements
/// what is looked for holds.
fn looks(n: u32, cost: impl Fn(u32) -> u32, data: impl Fn(u32) -> u32, other: u32) -> Observed {
    let look = |at: u32| json!([1, 0, [data(at), 1_000 + at], 2, false, cost(n)]);
    let mut calls = vec![json!([0, null, [], 3, false, n * cost(n)])];
    calls.extend((0..n).map(look));
    let mut held: serde_json::Map<_, _> =
        (0..n).map(|at| (data(at).to_string(), json!(n))).collect();
    held.extend((0..n).map(|at| ((1_000 + at).to_string(), json!(other))));
    let functions =
        json!([{ "name": "all", "inputs": [] }, { "name": "look", "inputs": ["data", "wanted"] }]);
    serde_json::from_value(json!({ "functions": functions, "calls": calls, "held": held })).unwrap()
}

fn on_more(observe: impl Fn(u32) -> Observed) -> Vec<Behaviour> {
    let on = [32, 64, 96, 128, 192, 256].map(|n| {
        let sizes: Sizes = [("n", f64::from(n))].into_iter().collect();
        (sizes, observe(n))
    });
    let mut seen = behaviours(&on);
    seen.retain(|it| it.scanned.is_some());
    seen
}

#[test]
fn the_same_data_gone_through_in_each_call_is_seen() {
    let seen = on_more(|n| looks(n, |n| 5 * n + 20, |_| 7, 1));
    assert_eq!(seen.len(), 1);
    assert_eq!(seen[0].name, "look");
    let scan = seen[0].scanned.as_ref().unwrap();
    assert_eq!((scan.input.as_str(), scan.data), ("data", Data::Same));
    assert_eq!(scan.way, None);
    assert_eq!(last(&seen[0], &Metric::Scanned), 256.0 * 256.0);
    assert_eq!(last(&seen[0], &Metric::Elements), 256.0);
}

#[test]
fn what_does_not_go_through_all_of_the_data_is_no_scan() {
    let halves = |n: u32| 200 * n.ilog2() + 20;
    assert!(on_more(|n| looks(n, halves, |_| 7, 1)).is_empty());
    assert!(on_more(|n| looks(n, |_| 900, |_| 7, 1)).is_empty());
}

#[test]
fn a_call_that_is_given_as_much_more_goes_through_that_too() {
    assert!(on_more(|n| looks(n, |n| 5 * n + 20, |_| 7, n)).is_empty());
}

/// The same with as many elements new in each value of the data, and with what is said of a loop that
/// goes through it.
fn looks_at_changing(n: u32, fresh: u32, how: &str) -> Observed {
    asks_of_changing(n, fresh, how, &Value::Null)
}

fn asks_of_changing(n: u32, fresh: u32, how: &str, asks: &Value) -> Observed {
    let seen = looks(n, |n| 5 * n + 20, |at| 10_000 + at, 1);
    let calls: Vec<_> = seen.calls().unwrap().to_vec();
    let mut told: Vec<_> = calls
        .iter()
        .map(|it| {
            json!([
                it.function(),
                it.within(),
                it.inputs(),
                2,
                false,
                it.instructions()
            ])
        })
        .collect();
    let loops = calls.iter().filter(|it| it.function() == 1);
    told.extend(loops.map(|it| json!([2, 0, it.inputs(), null, null, 1])));
    let numbers = (0..n).map(|at| (10_000 + at).to_string());
    let held: serde_json::Map<_, _> = numbers.clone().map(|it| (it, json!(n))).collect();
    let fresh: serde_json::Map<_, _> = numbers.skip(1).map(|it| (it, json!(fresh))).collect();
    let inputs = json!(["data", "wanted"]);
    let functions = json!([
        { "name": "all", "inputs": [] },
        { "name": "look", "inputs": inputs },
        { "name": "look, for data", "inputs": inputs, "uses": ["free", how], "asks": asks },
    ]);
    let all = json!({ "functions": functions, "calls": told, "held": held, "fresh": fresh });
    serde_json::from_value(all).unwrap()
}

#[test]
fn data_of_which_little_changes_is_the_same_again() {
    let seen = on_more(|n| looks_at_changing(n, 1, "order"));
    assert_eq!(seen.len(), 1);
    let scan = seen[0].scanned.as_ref().unwrap();
    assert_eq!(scan.data, Data::Changing);
    assert_eq!(scan.way, Some(Way::Sorted(vec!["wanted".to_owned()])));
    assert_eq!(last(&seen[0], &Metric::Elements), 256.0 + 255.0);
}

#[test]
fn data_that_changes_is_not_the_same_again() {
    let seen = on_more(|n| looks(n, |n| 5 * n + 20, |at| 10_000 + at, 1));
    assert!(seen.is_empty());
    assert!(on_more(|n| looks_at_changing(n, n / 2, "order")).is_empty());
}

#[test]
fn what_is_more_than_compared_is_told_too() {
    for asks in [
        Value::Null,
        json!({ "gathers": "least", "each": "distance" }),
    ] {
        let seen = on_more(|n| asks_of_changing(n, 1, "mixed", &asks));
        let way = seen[0].scanned.as_ref().unwrap().way.clone();
        let ask = serde_json::from_value(asks).unwrap();
        assert_eq!(way, Some(Way::More(vec!["wanted".to_owned()], ask)));
    }
}

/// A call that returns as much as it is given has to write that, and one that finds the same each time
/// does not have to find it again.
#[test]
fn a_result_as_large_as_the_data_takes_as_long() {
    let returning = |n: u32, result: &dyn Fn(u32) -> u32| -> Observed {
        let look = |at: u32| json!([1, 0, [7, 1_000 + at], result(at), false, 5 * n + 20]);
        let mut calls = vec![json!([0, null, [], 3, false, n * (5 * n + 20)])];
        calls.extend((0..n).map(look));
        let numbers = std::iter::once(7).chain((0..n).map(result));
        let held: serde_json::Map<_, _> = numbers.map(|it| (it.to_string(), json!(n))).collect();
        let functions = json!([
            { "name": "all", "inputs": [] },
            { "name": "look", "inputs": ["data", "wanted"] },
        ]);
        serde_json::from_value(json!({ "functions": functions, "calls": calls, "held": held }))
            .unwrap()
    };
    assert!(on_more(|n| returning(n, &|at| 20_000 + at)).is_empty());
    assert_eq!(on_more(|n| returning(n, &|_| 20_000)).len(), 1);
}

#[test]
fn a_function_that_says_only_yes_or_no_is_searched_and_keeps_its_inputs() {
    let seen = on([6, 7, 8], |n| {
        let mut told = Told::default();
        reach(&mut told, None, n, 0);
        told.observed(&["left", "taken"])
    });
    assert!(seen[0].without.is_empty());
    let (nodes, live) = (
        last(&seen[0], &Metric::Nodes),
        last(&seen[0], &Metric::Live),
    );
    assert!(nodes > 300.0, "{nodes}");
    assert_eq!(live, 9.0);
}

#[test]
fn a_result_that_says_nothing_of_what_was_done_tells_no_states() {
    // Sorts in place what is at the address 7, and returns that.
    let sorts = |result: u32, changed: Value| {
        on([8, 10, 12], |n| {
            let calls = (0..n).map(|_| json!([0, null, [7, n], result, changed, 1000]));
            let calls: Vec<_> = calls.collect();
            let functions = [json!({ "name": "f", "inputs": ["at", "count"] })];
            serde_json::from_value(json!({ "functions": functions, "calls": calls })).unwrap()
        })
    };
    assert!(sorts(7, Value::Null).is_empty());
    assert!(sorts(1, Value::Null).is_empty());
    assert_eq!(sorts(1, json!(false)).len(), 1);
}
