//! The formula found behind measurements, and what is said when there is no single one.

#![expect(clippy::unwrap_used, reason = "a test stops at the first surprise")]

use landaulet_core::{
    Bound, Cost, Fit, Formula, Order, Point, Shape, Sizes, apart, beside, between, explain,
    explore, peaks, pieces, split,
};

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

/// Measures `cost` wherever it says the most.
fn refined(cost: impl Fn(f64) -> f64, to: i32) -> Vec<Point> {
    let point = |n: f64| Point::new(Sizes::from_iter([("n", n)]), cost(n));
    let mut points: Vec<_> = (0..=to).map(|by| point(2f64.powi(by))).collect();
    let mut look: fn(&[Point]) -> Vec<Sizes> = |points| beside(points).unwrap();
    loop {
        let mut wanted = look(&points);
        if wanted.is_empty() {
            look = |points| between(&peaks(points).0).unwrap();
            wanted = look(&points);
        }
        if wanted.is_empty() {
            return points;
        }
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

#[test]
fn a_cost_that_rises_and_falls_has_a_bound() {
    let one = Order::from_iter([]);
    let teeth = [
        1181.0, 1146.0, 1056.0, 1042.0, 1515.0, 1753.0, 1941.0, 1700.0, 1243.0, 1299.0,
    ];
    let points = |costs: &[f64]| -> Vec<Point> {
        let sizes = (0..).map(|by| Sizes::from_iter([("n", 2f64.powi(by))]));
        sizes
            .zip(costs)
            .map(|(sizes, cost)| Point::new(sizes, *cost))
            .collect()
    };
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
