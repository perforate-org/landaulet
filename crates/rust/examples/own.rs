//! What landaulet's own functions cost, by `n`, how many measurements they are given, or `t`, how
//! many terms:
//!
//! ```sh
//! cargo build --release --example own
//! landaulet measure -- target/release/examples/own
//! ```
//!
//! The costs are declared here and not beside the functions, because the crate of the `cost`
//! attribute uses the one that they are in.

#![expect(clippy::unwrap_used, reason = "a driver may stop at a mistake")]

use std::process::ExitCode;

use landaulet::{Bench, Declared, Points, Sizes, Suite};
use landaulet_core::{
    Bound, Formula, Order, Point, beside, between, explore, peaks, pieces, split,
};

/// Measurements that no formula follows, in no order: the most work there is.
fn unfit(sizes: &Sizes) -> Vec<Point> {
    let count = u32::try_from(sizes.count("n")).unwrap();
    // Each size and the next, and none a tenth dearer: where a size beside another is missing or
    // stands out, some functions ask for more measurements before they look for formulas.
    let point = |size: f64| {
        let cost = 1000.0 * 0.045f64.mul_add((size * size).sin(), 1.0);
        Point::new([("n", size)].into_iter().collect(), cost)
    };
    let mut points: Vec<_> = (1..=count).map(f64::from).map(point).collect();
    points.sort_by(|a, b| a.cost().total_cmp(&b.cost()));
    points
}

/// The same, but the largest is much dearer than the one before: `peaks` then looks for the formula
/// that the others follow, to tell whether it leads up to that.
fn unfit_with_a_peak(sizes: &Sizes) -> Vec<Point> {
    let mut points = unfit(sizes);
    let size = |point: &Point| point.sizes().get("n").unwrap();
    points.sort_by(|a, b| size(a).total_cmp(&size(b)));
    let last = points.pop().unwrap();
    points.push(Point::new(last.sizes().clone(), 3.0 * last.cost()));
    points
}

/// A sum of terms, none of which the others outgrow: each has a size of its own.
fn terms(sizes: &Sizes) -> String {
    let term = |at| format!("2 * s{at}");
    let terms: Vec<_> = (0..sizes.count("t")).map(term).collect();
    terms.join(" + ")
}

fn on(name: &'static str, cost: &'static str, most: u32) -> Bench<Vec<Point>> {
    Bench::new(
        Declared::new(name, cost),
        Points::doubling("n", 8, most),
        unfit,
    )
    .rounds(1)
}

fn main() -> ExitCode {
    let line: Order = "n".parse::<Formula>().unwrap().own_order();
    let some = Points::doubling("t", 2, 32);
    let parse = Bench::new(
        Declared::new("Formula::from_str", "t * log(t)"),
        some.clone(),
        terms,
    );
    let order = Bench::new(Declared::new("Cost::order", "t^2"), some, |sizes| {
        terms(sizes).parse::<Formula>().unwrap()
    });
    Suite::default()
        .with(
            on("peaks", "n * log(n), worst: pieces(n)", 256)
                .worst(Points::doubling("n", 8, 32), unfit_with_a_peak)
                .run(|points| peaks(points)),
        )
        .with(on("explore", "n", 256).run(|points| explore(points).unwrap()))
        .with(on("pieces", "n^3", 32).run(|points| pieces(points).unwrap()))
        .with(on("between", "pieces(n)", 32).run(|points| between(points).unwrap()))
        .with(on("beside", "pieces(n)", 32).run(|points| beside(points).unwrap()))
        .with(on("split", "pieces(n)", 32).run(|points| split(points).unwrap()))
        .with(
            on("Bound::find", "n * log(n)", 256)
                .run(move |points| Bound::find(points, &line).unwrap()),
        )
        .with(parse.rounds(4).run(|text| text.parse::<Formula>().unwrap()))
        .with(order.rounds(4).run(|formula| formula.own_order()))
        .main()
}
