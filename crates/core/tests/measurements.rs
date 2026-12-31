//! The formula found behind measurements, and what is said when there is no single one.

#![expect(clippy::unwrap_used, reason = "a test stops at the first surprise")]

use landaulet_core::{
    Bound, Cost, Fit, Formula, Order, Point, Shape, Sizes, apart, beside, between, explain,
    explore, explore_with, outgrows, peaks, pieces, pieces_with, split,
};
use proptest::prelude::*;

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
    let at = |n: f64| Sizes::from_iter([("n", n)]);
    let has = |n| {
        parts
            .iter()
            .map(|part| part.has(&at(n)))
            .collect::<Vec<_>>()
    };
    assert_eq!([has(1.0), has(64.0)], [[true, false], [true, false]]);
    assert_eq!([has(128.0), has(65536.0)], [[false, true], [false, true]]);
    assert_eq!([has(100.0), has(0.5)], [[false, false], [false, false]]);
    assert!(!parts[0].has(&Sizes::from_iter([("m", 1.0)])));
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

#[test]
fn says_how_much_the_functions_called_leave_unexplained() {
    let formula: Formula = "f(n)".parse().unwrap();
    let point = |n: f64| Point::new(Sizes::from_iter([("n", n)]), 10.0);
    // What is left, 2 and 4 of 10, is 3 on average.
    let called = |sizes: &Sizes| cost("10 - 2 * n").eval(sizes);
    let points = [point(1.0), point(2.0)];
    let explained = explain(&formula, cost("n"), called, &points).unwrap();
    assert_eq!(explained.calls().to_string(), "n");
    assert_eq!(explained.own().to_string(), "3");
    assert_eq!(explained.cost().to_string(), "n + 3");
    assert!((explained.share() - 0.7).abs() < 1e-9);
    assert!((explained.error() - 0.1).abs() < 1e-9);
}

/// Measures `cost` wherever it says the most.
fn refined(cost: impl Fn(f64) -> f64, to: i32) -> Vec<Point> {
    let point = |n: f64| Point::new(Sizes::from_iter([("n", n)]), cost(n));
    let mut points: Vec<_> = (0..=to).map(|by| point(2f64.powi(by))).collect();
    let mut look: fn(&[Point]) -> Vec<Sizes> = |points| beside(points).unwrap();
    loop {
        let mut wanted = look(&points);
        if wanted.is_empty() {
            look = |points| between(points).unwrap();
            wanted = look(&points);
        }
        if wanted.is_empty() {
            return points;
        }
        let again = |sizes: &Sizes| points.iter().any(|point| point.sizes() == sizes);
        assert!(!wanted.iter().any(again), "measured twice");
        points.extend(wanted.iter().map(|sizes| point(sizes.get("n").unwrap())));
        assert!(points.len() < 80, "does not end");
    }
}

#[test]
fn finds_exactly_where_the_growth_changes() {
    let cost = |n: f64| match n {
        ..=10.0 => 167.0,
        ..=1024.0 => 2.0 * n + 139.0,
        _ => 5000.0,
    };
    let parts = pieces(&refined(cost, 12)).unwrap();
    let ends: Vec<_> = parts
        .iter()
        .map(|part| part.to().get("n").unwrap())
        .collect();
    assert_eq!(ends, [10.0, 1024.0, 4097.0]);
    assert!(matches!(parts[2].shape(), Shape::Known(_)));
}

#[test]
fn does_not_measure_what_is_known_already() {
    let mut points = along("9 * log2(n) + 16", 3, 12);
    assert_eq!(between(&points).unwrap(), []);
    // But whether the largest is a special size.
    let next = Sizes::from_iter([("n", 4097.0)]);
    assert_eq!(beside(&points).unwrap(), std::slice::from_ref(&next));
    points.push(Point::new(next, 124.0));
    assert_eq!(beside(&points).unwrap(), []);
}

#[test]
fn a_single_size_that_costs_more_is_no_growth() {
    // A power of two is where the structure is full, and moves.
    let cost = |n: f64| {
        1000.0
            + if n > 1.0 && n.log2().fract() <= 0.0 {
                n
            } else {
                0.0
            }
    };
    let points = refined(cost, 12);
    let (usual, peaks) = peaks(&points);
    let at: Vec<_> = peaks
        .iter()
        .map(|peak| peak.sizes().get("n").unwrap())
        .collect();
    // 4096 by itself is measured with both its neighbours, as are all from 128 on.
    assert_eq!(at, [128.0, 256.0, 512.0, 1024.0, 2048.0, 4096.0]);
    let parts = pieces(&usual).unwrap();
    assert!(
        matches!(parts.last().unwrap().shape(), Shape::Known(fit) if fit.cost().half().is_none())
    );
}

#[test]
fn noise_is_no_growth() {
    // LARA's `add_edge` on nodes of 1245 to 4096 edges.
    let costs = [
        1246.0, 1268.0, 1218.0, 1272.0, 1243.0, 1253.0, 1248.0, 1296.0, 1299.0,
    ];
    let sizes = [
        1245.0, 1332.0, 1448.0, 1722.0, 2048.0, 2435.0, 2896.0, 3444.0, 4096.0,
    ];
    let points = sizes.into_iter().zip(costs);
    let points = points.map(|(n, cost)| Point::new(Sizes::from_iter([("n", n)]), cost));
    let shape = explore(&points.collect::<Vec<_>>()).unwrap();
    let constant = |fit: &Fit| fit.cost().order() == Order::from_iter([]);
    assert!(shape.allowed().iter().any(constant), "{shape:?}");
}

/// Costs that go up and down from one size to the next by a share of at most `by`.
fn scattered(text: &str, by: f64, seed: u32) -> Vec<Point> {
    let cost = cost(text);
    let point = |at: u32| {
        let sizes = Sizes::from_iter([("n", (16.0 * (f64::from(at) / 8.0).exp2()).floor())]);
        let random = (f64::from(at * 57 + seed * 7919) * 12.9898).sin() * 43758.5453;
        let share = 1.0 + by * (2.0 * random.rem_euclid(1.0) - 1.0);
        let cost = cost.eval(&sizes).unwrap() * share;
        Point::new(sizes, cost)
    };
    (0..56).map(point).collect()
}

#[test]
fn costs_that_go_up_and_down_outgrow_only_what_is_slower() {
    let outgrown = |text: &str, order: &str, by| {
        let order = cost(order).order();
        let is_outgrown =
            |seed: &u32| outgrows(&scattered(text, by, *seed), &order).unwrap() == Some(true);
        (0..8).filter(is_outgrown).count()
    };
    for by in [0.1, 0.3, 0.6] {
        for (text, order) in [
            ("300", "1"),
            ("20 * log2(n) + 300", "log2(n)"),
            ("20 * n + 300", "n"),
            ("20 * n * log2(n) - 40 * n", "n * log2(n)"),
            ("20 * n^2 + 300", "n^2"),
            ("20 * n + 300", "n^2"),
        ] {
            let count = outgrown(text, order, by);
            assert_eq!(count, 0, "{text} within {order}, ±{by}");
        }
        for (text, order) in [
            ("20 * n + 300", "log2(n)"),
            ("20 * n^2 + 300", "n"),
            ("20 * n^2 + 300", "n * log2(n)"),
            ("2 * n^3 + 300", "n^2"),
        ] {
            let count = outgrown(text, order, by);
            assert!(count >= 7, "{text} beyond {order}, ±{by}: {count} of 8");
        }
    }
}

#[test]
fn a_few_do_not_tell_what_they_outgrow() {
    let points = along("n^2", 3, 10);
    assert_eq!(outgrows(&points, &cost("n").order()).unwrap(), None);
}

#[test]
fn no_part_of_costs_that_go_up_and_down_has_a_formula() {
    for seed in 0..5 {
        let points = scattered("20 * n + 300", 0.3, seed);
        let parts = pieces(&points).unwrap();
        assert_eq!(parts.len(), 1);
        assert!(matches!(parts[0].shape(), Shape::Unfit(Some(_))));
    }
}

#[test]
fn no_size_is_special_where_all_go_up_and_down() {
    let line = scattered("20 * n + 300", 0.3, 0).into_iter();
    let each = |(n, point): (f64, Point)| Point::new(Sizes::from_iter([("n", n)]), point.cost());
    let points: Vec<_> = (1..).map(f64::from).zip(line).map(each).collect();
    assert_eq!(peaks(&points).1, []);
}

#[test]
fn a_few_that_a_formula_follows_loosely_are_not_enough() {
    let costs = [100.0, 104.0, 97.0, 102.0, 103.0, 98.0];
    assert!(!between(&doubling(&costs)).unwrap().is_empty());
    assert_eq!(between(&doubling(&[100.0; 6])).unwrap(), []);
}

#[test]
fn too_few_measurements_show_no_formula() {
    let is_known = |points: &[Point]| matches!(explore(points).unwrap(), Shape::Known(_));
    let steady = [40.0; 3];
    assert!(is_known(&doubling(&steady)));
    assert!(!is_known(&doubling(&steady[1..])));
    let fewest = (3..20).find(|last| is_known(&along("9 * n + 40", 3, *last)));
    assert_eq!(fewest, Some(7));
}

#[test]
fn no_formula_has_a_term_that_takes_off_more_the_larger_the_input() {
    let falls = explore(&along("4000 - 3 * n", 0, 10)).unwrap();
    assert!(matches!(falls, Shape::Unfit(_)), "{falls:?}");
}

#[test]
fn a_term_that_adds_next_to_nothing_is_no_growth() {
    let costs = |text: &str| {
        let powers = (4..9).flat_map(|m| (4..9).map(move |n| (2f64.powi(m), 2f64.powi(n))));
        let sizes = powers.map(|(m, n)| Sizes::from_iter([("m", m), ("n", n)]));
        let cost = cost(text);
        sizes
            .map(|sizes| Point::new(sizes.clone(), cost.eval(&sizes).unwrap()))
            .collect::<Vec<_>>()
    };
    let order = |text: &str| match explore(&costs(text)).unwrap() {
        Shape::Known(fit) => fit.cost().order().to_string(),
        other @ (Shape::Unclear(_) | Shape::Unfit(_) | _) => format!("{other:?}"),
    };
    assert_eq!(order("10 * m + 0.004 * n + 2000"), "O(m)");
    assert_eq!(order("10 * m + 4 * n + 2000"), "O(n + m)");
}

#[test]
fn if_the_size_after_the_largest_is_cheaper_each_is_compared_with_one_beside_it() {
    let point = |n: f64, cost| Point::new(Sizes::from_iter([("n", n)]), cost);
    let after_first = |first, cost| {
        let mut costs = [1300.0; 20];
        costs[0] = first;
        let mut points = doubling(&costs);
        points.push(point(2f64.powi(19) + 1.0, cost));
        let sizes = beside(&points).unwrap();
        let sizes: Vec<_> = sizes.iter().map(|sizes| sizes.get("n").unwrap()).collect();
        sizes
    };
    let after = |cost| after_first(1300.0, cost);
    assert_eq!(after(1300.0), []);
    assert_eq!(after(1190.0), []);
    // Too little for the formula to notice, and yet the last is the only one that has a neighbour.
    let mut beside: Vec<_> = (2..19).map(|by| 2f64.powi(by) + 1.0).collect();
    beside.push(2f64.powi(19) - 1.0);
    assert_eq!(after(1175.0), beside);
    // No input is smaller than 1, and 1290 is the usual.
    beside.pop();
    assert_eq!(after_first(9000.0, 1290.0), beside);
}

#[test]
fn a_bound_is_about_what_the_larger_half_follows() {
    let whole = cost("10 * n + 2000");
    let shares = [vec![0.9; 6], vec![1.0; 5]].concat();
    let n = cost("n").order();
    // The smaller ones, up to 32 of 1024 or 256 of 8192, cost a tenth less.
    for (from, to) in [(0, 10), (3, 13)] {
        let points = along("10 * n + 2000", from, to);
        let points: Vec<_> = points
            .iter()
            .zip(&shares)
            .map(|(point, by)| Point::new(point.sizes().clone(), point.cost() * by))
            .collect();
        let bound = Bound::find(&points, &n).unwrap().unwrap();
        for (found, share) in [(bound.least(), 0.9), (bound.most(), 1.0)] {
            for point in &points {
                let off = found.eval(point.sizes()).unwrap() / whole.eval(point.sizes()).unwrap();
                assert!((off - share).abs() < 1e-6, "{bound:?}");
            }
        }
    }
}

#[test]
fn a_peak_costs_more_than_both_its_neighbours() {
    let points = [(7.0, 100.0), (8.0, 200.0), (9.0, 100.0)];
    let count = |points: &[(f64, f64)]| {
        let points = points.iter();
        let points: Vec<_> = points
            .map(|(n, cost)| Point::new(Sizes::from_iter([("n", *n)]), *cost))
            .collect();
        peaks(&points).1.len()
    };
    assert_eq!(count(&points), 1);
    assert_eq!(
        count(&[points[0], points[1], (9.0, 250.0), (10.0, 260.0)]),
        0
    );
    // What comes after it is not known.
    assert_eq!(count(&[points[0], points[1], (16.0, 100.0)]), 0);
    assert_eq!(count(&points[..2]), 1);
    // As much as the one that makes a peak, and no more.
    assert_eq!(count(&[points[0], (8.0, 110.0), points[2]]), 0);
}

#[test]
fn growth_up_to_the_largest_size_is_no_peak() {
    let points = |text: &str, sizes: &[i32]| -> Vec<_> {
        let sizes = sizes.iter();
        let sizes = sizes.map(|n| Sizes::from_iter([("n", f64::from(*n))]));
        sizes
            .map(|sizes| Point::new(sizes.clone(), cost(text).eval(&sizes).unwrap()))
            .collect()
    };
    let small = [6, 8, 10, 12, 14, 16, 17];
    for text in [
        "2 * n^2 + 1",
        "n^2 + 2 * n",
        "85 * 1.618^n + 173",
        "2^n + 1000",
    ] {
        assert_eq!(peaks(&points(text, &small)).1, [], "{text}");
    }
    // Far above what the others lead up to, it is one still.
    let mut spiked = points("2 * n^2 + 1", &small[..6]);
    spiked.push(Point::new(Sizes::from_iter([("n", 17.0)]), 900.0));
    assert_eq!(peaks(&spiked).1.len(), 1);
}

#[test]
fn growth_is_looked_for_in_even_steps_of_the_logarithm() {
    let points = [(1.0, 900.0), (16.0, 500.0), (256.0, 450.0), (4096.0, 10.0)];
    let points = points.map(|(n, cost)| Point::new(Sizes::from_iter([("n", n)]), cost));
    let next = between(&points).unwrap();
    let next: Vec<_> = next.iter().map(|sizes| sizes.get("n").unwrap()).collect();
    assert_eq!(next, [4.0, 64.0, 1024.0]);
}

#[test]
fn two_in_a_row_between_peaks_tell_whether_a_remainder_matters() {
    let asked = |usual: &[f64], peaks: &[f64]| -> Vec<_> {
        let points = |sizes: &[f64]| -> Vec<_> {
            let points = sizes.iter();
            points
                .map(|n| Point::new(Sizes::from_iter([("n", *n)]), 1.0))
                .collect()
        };
        let wanted = apart(&points(usual), &points(peaks));
        wanted.iter().map(|sizes| sizes.get("n").unwrap()).collect()
    };
    let between = [32.0, 33.0, 128.0, 129.0];
    for usual in [
        &[2.0, 4.0, 6.0],
        &[1.0, 3.0, 5.0],
        &[1.0, 2.0, 3.0],
        &[2.0, 4.0, 5.0],
    ] {
        assert_eq!(asked(usual, &[16.0, 64.0, 256.0]), between, "{usual:?}");
    }
    assert_eq!(asked(&[1.0, 2.0, 3.0, 4.0], &[16.0, 64.0, 256.0]), []);
    assert_eq!(asked(&[], &[4.0, 6.0]), [5.0]);
    assert_eq!(asked(&[], &[4.0, 5.0]), []);
}

#[test]
fn a_size_that_stays_the_same_is_kept_as_it_is() {
    let point = |n: f64| Point::new(Sizes::from_iter([("n", n), ("k", 5.0)]), 9.0 * n + 40.0);
    let points = [1.0, 2.0, 4.0, 8.0, 16.0, 32.0].map(point);
    assert_eq!(found(&points), "9 * n + 40");
    let after = Sizes::from_iter([("n", 33.0), ("k", 5.0)]);
    assert_eq!(beside(&points).unwrap(), [after]);
}

/// The costs at 1, 2, 4 and so on.
fn doubling(costs: &[f64]) -> Vec<Point> {
    let sizes = (0..).map(|by| Sizes::from_iter([("n", 2f64.powi(by))]));
    let points = sizes.zip(costs);
    points
        .map(|(sizes, cost)| Point::new(sizes, *cost))
        .collect()
}

#[test]
fn a_cost_has_a_bound_if_its_last_quarter_is_no_dearer_than_the_one_before() {
    let one = Order::from_iter([]);
    let bound = |first: f64, third: f64, last: f64| {
        let quarters = [(first, 6), (third, 3), (last, 3)];
        let costs = quarters.map(|(cost, times)| vec![cost; times]).concat();
        Bound::find(&doubling(&costs), &one).unwrap()
    };
    assert!(bound(1000.0, 1000.0, 1020.0).is_some());
    assert!(bound(1000.0, 1000.0, 1040.0).is_none());
    // What the small inputs cost says nothing of whether the large ones still get dearer.
    assert!(bound(2000.0, 1000.0, 1040.0).is_none());
    assert!(bound(500.0, 1000.0, 1020.0).is_some());
    let bound = bound(1000.0, 1300.0, 1000.0).unwrap();
    assert_eq!(bound.mean().to_string(), "1075");
    // The last quarter by doubling sizes, wherever they start.
    let mut costs = [1000.0; 20];
    costs[16] = 1200.0;
    assert!(Bound::find(&doubling(&costs)[4..], &one).unwrap().is_none());
    costs[16] = 1100.0;
    assert!(Bound::find(&doubling(&costs)[4..], &one).unwrap().is_some());
    // Of the growths that fit under n, the one that says the most: that it does not grow.
    let n = "n".parse::<Formula>().unwrap().own().order();
    let level = Bound::find(&doubling(&[900.0; 12]), &n).unwrap().unwrap();
    let at = |cost: Cost| cost.eval(&Sizes::from_iter([("n", 1.0)])).unwrap();
    assert!(
        (at(level.least()) - at(level.most())).abs() < 1e-6,
        "{level:?}"
    );
    // Three to compare, and three to compare them with.
    assert!(Bound::find(&doubling(&[9.0; 6]), &one).unwrap().is_some());
    assert!(Bound::find(&doubling(&[9.0; 5]), &one).unwrap().is_none());
}

#[test]
fn a_cost_that_rises_and_falls_has_a_bound() {
    let one = Order::from_iter([]);
    let teeth = [
        1181.0, 1146.0, 1056.0, 1042.0, 1515.0, 1753.0, 1941.0, 1700.0, 1243.0, 1299.0,
    ];
    let points = doubling;
    let bound = Bound::find(&points(&teeth), &one).unwrap().unwrap();
    assert_eq!(bound.least().to_string(), "1042");
    assert_eq!(bound.most().to_string(), "1941");
    // Multiples of n say no less, thanks to a fixed part.
    let n: Formula = "n".parse().unwrap();
    let linear = Bound::find(&points(&teeth), &n.own().order()).unwrap();
    let at = |n: f64, cost: Cost| cost.eval(&Sizes::from_iter([("n", n)])).unwrap();
    assert!(at(1.0, linear.unwrap().most()) < 2500.0);
    // Rising slowly, by up to a tenth above and below: around a fixed part and a growing one.
    let waves = (0..10).map(|at| {
        let wave = if at % 2 == 0 { 1.1 } else { 0.9 };
        wave * (1000.0 + 2f64.powi(at))
    });
    let bound = Bound::find(&points(&waves.collect::<Vec<_>>()), &n.own().order());
    let bound = bound.unwrap().unwrap();
    assert!(at(1.0, bound.least()) > 850.0, "{bound:?}");
    assert!(at(512.0, bound.most()) < 1800.0, "{bound:?}");
    let rising: Vec<_> = (0..10).map(|at| 1200.0 + 90.0 * f64::from(at)).collect();
    assert_eq!(Bound::find(&points(&rising), &one).unwrap(), None);
    // What each of many added edges costs in LARA: the first is the dearest, yet it rises.
    let start = [
        4318.0, 2561.0, 1712.0, 1287.0, 1108.0, 1150.0, 1088.0, 1069.0, 1078.0, 1114.0, 1158.0,
        1390.0, 1529.0, 1606.0,
    ];
    assert_eq!(Bound::find(&points(&start), &one).unwrap(), None);
    let steady = [715.0, 779.0, 620.0, 479.0, 362.0, 286.0, 237.0, 208.0];
    assert!(Bound::find(&points(&steady), &one).unwrap().is_some());
}

#[test]
fn a_dear_size_is_told_from_those_around_it() {
    let costs = [
        (12.0, 1000.0),
        (24.0, 1500.0),
        (40.0, 1010.0),
        (64.0, 1500.0),
    ];
    let point = |(n, cost)| Point::new(Sizes::from_iter([("n", n)]), cost);
    let mut points: Vec<_> = costs.into_iter().map(point).collect();
    let n = |sizes: &Sizes| sizes.get("n").unwrap();
    let wanted: Vec<_> = between(&points).unwrap().iter().map(n).collect();
    assert_eq!(wanted, [23.0, 25.0]);
    points.extend([(23.0, 1005.0), (25.0, 1005.0), (63.0, 1015.0)].map(point));
    let dear: Vec<_> = peaks(&points)
        .1
        .iter()
        .map(|peak| n(peak.sizes()))
        .collect();
    // The last has none after it, as where a part of the range ends.
    assert_eq!(dear, [24.0, 64.0]);
}

/// What `even` and `odd` cost at the sizes given.
fn by_parity(sizes: &[i32], even: &str, odd: &str) -> Vec<Point> {
    let point = |n: &i32| {
        let text = if n % 2 == 0 { even } else { odd };
        let sizes = Sizes::from_iter([("n", f64::from(*n))]);
        Point::new(sizes.clone(), cost(text).eval(&sizes).unwrap())
    };
    sizes.iter().map(point).collect()
}

#[test]
fn even_and_odd_sizes_are_told_apart_only_where_that_is_what_matters() {
    let sizes = [
        16, 17, 22, 23, 32, 33, 45, 46, 64, 65, 90, 91, 128, 129, 181, 182,
    ];
    let classes = |points: &[Point]| {
        let classes = split(points).unwrap();
        classes.iter().map(ToString::to_string).collect::<Vec<_>>()
    };
    let both = ["n % 2 == 0", "n % 2 == 1"];
    assert_eq!(classes(&by_parity(&sizes, "5 * n + 20", "12")), both);
    // Nothing differs.
    assert_eq!(classes(&by_parity(&sizes, "5 * n", "5 * n")), [""; 0]);
    // It is only full at powers of two, which are even.
    let full = |point: &Point| {
        let size = point.sizes().get("n").unwrap();
        let cost = if size.log2().fract() > 0.0 {
            12.0
        } else {
            5.0 * size
        };
        Point::new(point.sizes().clone(), cost)
    };
    let full: Vec<_> = by_parity(&sizes, "1", "1").iter().map(full).collect();
    assert_eq!(classes(&full), [""; 0]);
    // The powers of two and their neighbours do not tell which of the two it is.
    let beside = [16, 17, 32, 33, 64, 65, 128, 129, 256, 257];
    let beside = by_parity(&beside, "5 * n", "12");
    assert_eq!(classes(&beside), [""; 0]);
    let (usual, peaks) = peaks(&beside);
    let wanted: Vec<_> = apart(&usual, &peaks)
        .iter()
        .map(ToString::to_string)
        .collect();
    assert_eq!(wanted.join(" "), "");
}

#[test]
fn a_remainder_matters_only_if_enough_inputs_say_so() {
    let is_split = |even: &[i32], odd: &[i32]| {
        let points = by_parity(&[even, odd].concat(), "5 * n", "12");
        !split(&points).unwrap().is_empty()
    };
    let (even, odd) = ([20, 24, 40, 44, 50], [21, 25, 41, 45, 51]);
    assert!(is_split(&even, &odd));
    assert!(!is_split(&even[1..], &odd));
    assert!(!is_split(&even, &odd[1..]));
    // Where many a structure is full, and right beside it, they do not count.
    assert!(is_split(&[16, 32, 20, 24, 40], &odd));
    assert!(!is_split(&[16, 32, 64, 20, 24], &odd));
    assert!(is_split(&even, &[17, 33, 21, 25, 41]));
    assert!(!is_split(&even, &[17, 33, 65, 21, 25]));
}

/// Every way to grow with one size that landaulet tells from the others.
const GROWTHS: [&str; 7] = [
    "log2(n)",
    "sqrt(n)",
    "n",
    "n * log2(n)",
    "n^2",
    "n^2 * log2(n)",
    "n^3",
];

fn at(n: f64) -> Sizes {
    Sizes::from_iter([("n", n)])
}

/// A fixed cost and one that grows, which shows: it adds at least a tenth from the least size that
/// is measured to the largest.
#[derive(Clone, Debug)]
struct Grown {
    cost: Cost,
    from: i32,
    to: i32,
}

impl Grown {
    fn of(&self, n: f64) -> f64 {
        self.cost.eval(&at(n)).unwrap()
    }

    fn points(&self) -> Vec<Point> {
        let sizes = (self.from..=self.to).map(|power| 2f64.powi(power));
        sizes.map(|n| Point::new(at(n), self.of(n))).collect()
    }
}

fn grown(count: std::ops::Range<i32>) -> impl Strategy<Value = Grown> {
    let numbers = (1..300u32, 0..5000u32, 0..6i32, count);
    let all = (prop::sample::select(&GROWTHS[..]), numbers);
    let grown = all.prop_map(|(growth, (by, fixed, from, count))| Grown {
        cost: cost(&format!("{by} * {growth} + {fixed}")),
        from,
        to: from + count,
    });
    grown.prop_filter("it grows too little to show", |it| {
        it.of(2f64.powi(it.to)) > 1.1 * it.of(2f64.powi(it.from))
    })
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 64, max_shrink_iters: 200, failure_persistence: None, ..ProptestConfig::default() })]

    /// Whatever it is a multiple of, no measurement is outside, and one is at each end.
    #[test]
    fn a_bound_holds_all_measurements(
        grown in grown(5..12), off in prop::collection::vec(0.5..2.0, 12),
    ) {
        let points: Vec<_> = grown.points().iter().zip(off.iter().cycle())
            .map(|(point, off)| Point::new(point.sizes().clone(), point.cost() * off))
            .collect();
        if let Some(bound) = Bound::find(&points, &grown.cost.order()).unwrap() {
            let share = |of: &Cost, point: &Point| point.cost() / of.eval(point.sizes()).unwrap();
            let least = points.iter().map(|point| share(&bound.least(), point));
            let most = points.iter().map(|point| share(&bound.most(), point));
            prop_assert!((least.fold(f64::INFINITY, f64::min) - 1.0).abs() < 1e-9, "{bound:?}");
            prop_assert!((most.fold(0.0, f64::max) - 1.0).abs() < 1e-9, "{bound:?}");
        }
    }

    #[test]
    fn a_cost_is_found_or_said_to_be_unclear(grown in grown(5..12)) {
        let shape = explore(&grown.points()).unwrap();
        let order = grown.cost.order();
        prop_assert!(shape.allowed().iter().any(|fit| fit.cost().order() == order), "{shape:?}");
        if let Shape::Known(fit) = &shape {
            let far = grown.of(1e6);
            let told = fit.cost().eval(&at(1e6)).unwrap();
            prop_assert!((told - far).abs() < 1e-6 * far, "{shape:?}");
        }
    }

    #[test]
    fn a_cost_is_found_over_a_long_range(grown in grown(9..14)) {
        let shape = explore(&grown.points()).unwrap();
        prop_assert!(matches!(shape, Shape::Known(_)), "{shape:?}");
    }

    #[test]
    fn noise_does_not_make_a_cost_grow_otherwise(
        grown in grown(7..14), noise in prop::collection::vec(-1.0..1.0f64, 14),
    ) {
        let points: Vec<_> = grown.points().iter().zip(noise)
            .map(|(point, by)| Point::new(point.sizes().clone(), point.cost() * (1.0 + 0.01 * by)))
            .collect();
        let shape = explore(&points).unwrap();
        let order = grown.cost.order();
        let allowed = shape.allowed();
        prop_assert!(allowed.is_empty() || allowed.iter().any(|fit| fit.cost().order() == order), "{shape:?}");
    }

    #[test]
    fn a_remainder_is_found(even in grown(5..6), odd in grown(5..6)) {
        let sizes = [16, 17, 22, 23, 32, 33, 45, 46, 64, 65, 90, 91, 128, 129, 181, 182];
        let (one, other) = (even.of(64.0), odd.of(64.0));
        prop_assume!((one - other).abs() > 0.3 * one.max(other));
        let points = sizes.iter().map(|n| {
            let cost = if n % 2 == 0 { &even } else { &odd };
            Point::new(at(f64::from(*n)), cost.of(f64::from(*n)))
        });
        let classes = split(&points.collect::<Vec<_>>()).unwrap();
        prop_assert_eq!(classes.len(), 2);
    }
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 12, max_shrink_iters: 60, failure_persistence: None, ..ProptestConfig::default() })]

    #[test]
    fn a_change_is_found_at_its_size(
        before in grown(5..6), after in grown(5..6), change in 40..250u32,
    ) {
        let change = f64::from(change);
        let cost = |n: f64| if n <= change { before.of(n) } else { after.of(n) };
        let (one, other) = (before.of(change), after.of(change));
        prop_assume!((one - other).abs() > 0.2 * one.max(other));
        let parts = pieces(&peaks(&refined(cost, 10)).0).unwrap();
        let ends = parts.iter().map(|part| part.to().get("n").unwrap());
        prop_assert!(ends.clone().any(|end| end.total_cmp(&change).is_eq()), "{:?}", ends.collect::<Vec<_>>());
    }

    #[test]
    fn measuring_ends_whatever_a_cost_is(costs in prop::collection::vec(1..10_000u32, 70)) {
        let cost = |n: f64| f64::from(costs[(0..70u8).find(|at| f64::from(*at) >= n).map_or(0, usize::from)]);
        // No size is measured twice, and there are only so many.
        refined(cost, 5);
    }
}

#[test]
fn explore_with_finds_declared_non_standard_terms() {
    let quartic = cost("3 * n^4 + 20");
    let extra: Vec<_> = quartic.order().terms().cloned().collect();
    let points = along("3 * n^4 + 20", 1, 10);
    let Shape::Known(fit) = explore_with(&points, &extra).unwrap() else {
        panic!("expected Known fit for n^4");
    };
    assert_eq!(fit.cost().order(), quartic.order());

    let log_sq = cost("5 * log(n)^2 + 10");
    let extra: Vec<_> = log_sq.order().terms().cloned().collect();
    let points = along("5 * log(n)^2 + 10", 2, 20);
    let parts = pieces_with(&points, &extra).unwrap();
    assert_eq!(parts.len(), 1);
    let Shape::Known(fit) = parts[0].shape() else {
        panic!("expected Known fit for log(n)^2");
    };
    assert_eq!(fit.cost().order(), log_sq.order());
}

#[test]
fn explore_with_finds_three_variable_declared_cost() {
    let declared = cost("2 * m * n * k + 15");
    let extra: Vec<_> = declared.order().terms().cloned().collect();
    let mut points = Vec::new();
    for m in [2.0, 4.0, 8.0] {
        for n in [2.0, 4.0, 8.0] {
            for k in [2.0, 4.0, 8.0] {
                let sizes = Sizes::from_iter([("m", m), ("n", n), ("k", k)]);
                points.push(Point::new(sizes.clone(), declared.eval(&sizes).unwrap()));
            }
        }
    }
    assert!(matches!(explore(&points).unwrap(), Shape::Unfit(_)));
    let Shape::Known(fit) = explore_with(&points, &extra).unwrap() else {
        panic!("expected Known fit for 3-variable m * n * k");
    };
    assert_eq!(fit.cost().order(), declared.order());
}

#[test]
fn explore_with_does_not_force_a_wrong_declaration() {
    let declared = cost("log(n)^2");
    let extra: Vec<_> = declared.order().terms().cloned().collect();
    let points = along("4 * n^2 + 10", 2, 12);
    let Shape::Known(fit) = explore_with(&points, &extra).unwrap() else {
        panic!("expected Known fit for true n^2 growth");
    };
    assert_eq!(fit.cost().order(), cost("n^2").order());
}

fn sample_points(formula: &str, sizes: &[f64]) -> Vec<Point> {
    let model = cost(formula);
    sizes
        .iter()
        .map(|&n| {
            let input = Sizes::from_iter([("n", n)]);
            Point::new(input.clone(), model.eval(&input).unwrap())
        })
        .collect()
}

#[test]
fn explore_discovers_exponential_and_branching_factor() {
    let binary = sample_points("5 * 2^n + 30", &[2.0, 4.0, 6.0, 8.0, 10.0, 12.0]);
    let Shape::Known(fit) = explore(&binary).unwrap() else {
        panic!("expected Known fit for 2^n");
    };
    assert_eq!(fit.cost().order(), cost("2^n").order());

    let fib = sample_points(
        "10 * 1.618^n + 100",
        &[4.0, 6.0, 8.0, 10.0, 12.0, 14.0, 16.0, 18.0],
    );
    let Shape::Known(fit) = explore(&fib).unwrap() else {
        panic!("expected Known fit for 1.618^n");
    };
    assert_eq!(fit.cost().order(), cost("1.618^n").order());

    let tsp = sample_points("3 * n * 2^n + 50", &[4.0, 6.0, 8.0, 10.0, 12.0, 14.0, 16.0]);
    let Shape::Known(fit) = explore(&tsp).unwrap() else {
        panic!("expected Known fit for n * 2^n");
    };
    assert_eq!(fit.cost().order(), cost("n * 2^n").order());
}

#[test]
fn explore_with_tracks_branching_factor_pruning_regressions() {
    let bound = cost("1.5^n");
    let extra: Vec<_> = bound.order().terms().cloned().collect();
    let grid = &[4.0, 6.0, 8.0, 10.0, 12.0, 14.0, 16.0, 18.0];

    let pruned = sample_points("8 * 1.3^n + 20", grid);
    let Shape::Known(fit) = explore_with(&pruned, &extra).unwrap() else {
        panic!("expected Known fit for 1.3^n");
    };
    assert_eq!(fit.cost().order(), cost("1.3^n").order());
    assert!(fit.cost().order().is_within(&bound.order()));

    let exact = sample_points("8 * 1.5^n + 20", grid);
    let Shape::Known(fit) = explore_with(&exact, &extra).unwrap() else {
        panic!("expected Known fit for declared 1.5^n");
    };
    assert_eq!(fit.cost().order(), bound.order());

    let regressed = sample_points("8 * 1.7^n + 20", grid);
    let Shape::Known(fit) = explore_with(&regressed, &extra).unwrap() else {
        panic!("expected Known fit for regressed 1.7^n");
    };
    assert_eq!(fit.cost().order(), cost("1.7^n").order());
    assert!(!fit.cost().order().is_within(&bound.order()));
}

#[test]
fn cubic_growth_on_narrow_range_is_not_misclassified_as_exponential() {
    // Measurements from `pieces` in `own.rs` over n in [9, 33]: must never be fit as `a * b^n - c`.
    let own_pieces: Vec<Point> = [
        (9.0, 10_938_084.0),
        (16.0, 66_317_844.0),
        (17.0, 78_743_296.0),
        (32.0, 441_558_651.0),
        (33.0, 475_868_880.0),
    ]
    .into_iter()
    .map(|(n, c)| Point::new(Sizes::from_iter([("n", n)]), c))
    .collect();
    let shape = explore(&own_pieces).unwrap();
    for fit in shape.allowed() {
        assert!(
            !fit.cost().terms().any(|(term, _)| term.is_exponential()),
            "misclassified cubic data as exponential: {}",
            fit.cost()
        );
    }

    // Noisy cubic growth over the same narrow range must still be identified as O(n^3).
    let noisy_cubic: Vec<Point> = [9.0, 12.0, 16.0, 17.0, 24.0, 32.0, 33.0]
        .into_iter()
        .enumerate()
        .map(|(i, n)| {
            let jitter = if i % 2 == 0 { 1.01 } else { 0.99 };
            Point::new(
                Sizes::from_iter([("n", n)]),
                14_000.0 * n * n * n * jitter + 500_000.0,
            )
        })
        .collect();
    let Shape::Known(fit) = explore(&noisy_cubic).unwrap() else {
        panic!("expected Known cubic fit, got {:?}", explore(&noisy_cubic));
    };
    assert_eq!(fit.cost().order(), cost("n^3").order());
}
