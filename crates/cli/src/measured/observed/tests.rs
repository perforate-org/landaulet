use landaulet_core::{Metric, Sizes};
use serde_json::{Value, json};

use crate::measured::seen::Observed;

use super::{Behaviour, behaviours};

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
    assert_eq!(seen[0].scanned.as_deref(), Some("data"));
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

#[test]
fn data_that_changes_is_not_the_same_again() {
    let seen = on_more(|n| looks(n, |n| 5 * n + 20, |at| 10_000 + at, 1));
    assert!(seen.is_empty());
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
