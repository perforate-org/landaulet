//! The formula found behind measurements, and what is said when there is no single one.

#![expect(clippy::unwrap_used, reason = "a test stops at the first surprise")]

use landaulet_core::{Cost, Formula, Point, Shape, Sizes, explain, explore, pieces};

fn cost(text: &str) -> Cost {
    text.parse::<Formula>().unwrap().own().clone()
}

/// The cost at `n` = 2^from ..= 2^to.
fn along(text: &str, from: i32, to: i32) -> Vec<Point> {
    let at = |n| Sizes::from_iter([("n", n)]);
    let points = (from..=to).map(|power| at(2f64.powi(power)));
    points
        .map(|sizes| Point::new(sizes.clone(), cost(text).eval(&sizes).unwrap()))
        .collect()
}

fn found(points: &[Point]) -> String {
    match explore(points).unwrap() {
        Shape::Known(fit) => fit.cost().to_string(),
        other @ (Shape::Unclear(_) | Shape::Unfit(_) | _) => format!("{other:?}"),
    }
}

#[test]
fn finds_growth_and_fixed_cost() {
    for text in [
        "348",
        "45 * log2(n) + 800",
        "2 * n + 530",
        "9 * n * log2(n) + 14",
        "0.5 * n^2 + 100",
    ] {
        assert_eq!(found(&along(text, 4, 16)), text);
    }
}

#[test]
fn finds_growth_in_two_sizes() {
    let mut points = Vec::new();
    for m in [16.0, 64.0, 256.0, 1024.0] {
        for n in [32.0, 128.0, 512.0, 2048.0] {
            let sizes = Sizes::from_iter([("m", m), ("n", n)]);
            points.push(Point::new(
                sizes.clone(),
                cost("9 * m * log2(n) + 20 * m + 100").eval(&sizes).unwrap(),
            ));
        }
    }
    assert_eq!(found(&points), "9 * m * log2(n) + 20 * m + 100");
}

#[test]
fn says_when_it_cannot_tell() {
    // Over so short a range noise of 2 in 100 hides whether it is the logarithm or the root.
    let noise = [1.02, 0.98, 1.0, 1.02, 0.99, 0.98];
    let points = along("15 * log2(n) + 800", 4, 9);
    let noisy = points
        .iter()
        .zip(noise)
        .map(|(point, by)| Point::new(point.sizes().clone(), point.cost() * by));
    let shape = explore(&noisy.collect::<Vec<_>>()).unwrap();
    assert!(matches!(shape, Shape::Unclear(_)), "{shape:?}");
    assert_eq!(explore(&points[..3]).unwrap(), Shape::Unfit(None));
}

#[test]
fn cuts_the_range_where_the_growth_changes() {
    let mut points = along("12 * n + 600", 0, 6);
    points.extend(along("1100", 7, 16));
    let parts = pieces(&points).unwrap();
    let shown: Vec<_> = parts
        .iter()
        .map(|part| part.shape().closest().unwrap().cost().to_string())
        .collect();
    assert_eq!(shown, ["12 * n + 600", "1100"]);
    assert_eq!(parts[0].to().get("n"), Some(64.0));
    assert_eq!(parts[1].from().get("n"), Some(128.0));
}

#[test]
fn a_part_with_too_few_inputs_has_no_formula() {
    let mut points = along("167", 0, 3);
    points.extend(along("139", 4, 10));
    points.extend(along("252", 11, 12));
    let parts = pieces(&points).unwrap();
    let ends: Vec<_> = parts
        .iter()
        .map(|part| part.to().get("n").unwrap())
        .collect();
    assert_eq!(ends, [8.0, 1024.0, 4096.0]);
    assert_eq!(*parts[2].shape(), Shape::Unfit(None));
}

#[test]
fn splits_a_caller_into_its_calls_and_itself() {
    let formula: Formula = "sort(m) + m * look(n)".parse().unwrap();
    let calls = cost("9 * m * log2(m) + 9 * m * log2(n)");
    let whole = calls.plus(&cost("14 * m + 30"));
    let mut points = Vec::new();
    for (m, n) in [(100.0, 1e4), (500.0, 1e3), (3e3, 1e4), (1e4, 1e5)] {
        let sizes = Sizes::from_iter([("m", m), ("n", n)]);
        points.push(Point::new(sizes.clone(), whole.eval(&sizes).unwrap()));
    }
    let explained = explain(&formula, calls.clone(), |sizes| calls.eval(sizes), &points).unwrap();
    assert_eq!(explained.own().to_string(), "14 * m + 30");
    assert!(explained.error() < 1e-9);
    assert!(explained.share() > 0.9 && explained.share() < 1.0);
}
