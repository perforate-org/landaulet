//! Thin adapters for reusing existing `criterion` and `gungraun` input generators.
//!
//! No extra crates are required: pass the same size lists, `setup(n)` builders, and
//! `iter_batched` / `iter_batched_ref` routines you already have, and get a [`Bench`] or
//! [`Measured`] ready for [`Suite`](crate::Suite).

use crate::{Bench, Declared, Measured, Points};

/// Builds [`Points`] from a slice or iterator of `usize` sizes (as used in `criterion` and
/// `gungraun` parameter loops).
#[must_use]
pub fn points_from_usize(name: &str, values: impl IntoIterator<Item = usize>) -> Points {
    Points::at(name, values.into_iter().map(usize_to_f64))
}

/// Adapts a single-size `setup(n: usize) -> I` generator (matching `gungraun`'s `setup` functions
/// or `criterion`'s `BenchmarkId::from_parameter` loops) into a [`Bench`].
#[must_use]
pub fn sized<I: 'static>(
    declared: Declared,
    size_name: &str,
    sizes: impl IntoIterator<Item = usize>,
    setup: impl Fn(usize) -> I + 'static,
) -> Bench<I> {
    let key = size_name.to_owned();
    let points = points_from_usize(size_name, sizes);
    Bench::new(declared, points, move |sizes| {
        let count = usize::try_from(sizes.count(&key)).unwrap_or(usize::MAX);
        setup(count)
    })
}

/// Adapts a `criterion::Bencher::iter_batched`-style pair (`setup(n) -> I`, `routine(I) -> R`)
/// where `routine` consumes the input by value.
///
/// `setup` runs once per size to build a template, which is cloned before every round inside
/// [`Bench::fresh`] so cloning cost cancels out in the measurement.
#[must_use]
pub fn batched<I: Clone + 'static, R>(
    declared: Declared,
    size_name: &str,
    sizes: impl IntoIterator<Item = usize>,
    setup: impl Fn(usize) -> I + 'static,
    routine: impl Fn(I) -> R + 'static,
) -> Measured {
    sized(declared, size_name, sizes, move |n| {
        (setup(n), Option::<I>::None)
    })
    .fresh(|(template, current)| *current = Some(template.clone()))
    .run(move |(_, current)| current.take().map(&routine))
}

/// Adapts a `criterion::Bencher::iter_batched_ref`-style pair (`setup(n) -> I`,
/// `routine(&mut I) -> R`) where `routine` mutates the input in place.
///
/// `setup` runs once per size to build a template, which is cloned into a working buffer before
/// every round inside [`Bench::fresh`] so cloning cost cancels out in the measurement.
#[must_use]
pub fn batched_ref<I: Clone + 'static, R>(
    declared: Declared,
    size_name: &str,
    sizes: impl IntoIterator<Item = usize>,
    setup: impl Fn(usize) -> I + 'static,
    routine: impl Fn(&mut I) -> R + 'static,
) -> Measured {
    sized(declared, size_name, sizes, move |n| {
        let template = setup(n);
        let working = template.clone();
        (template, working)
    })
    .fresh(|(template, working)| working.clone_from(template))
    .run(move |(_, working)| routine(working))
}

#[expect(
    clippy::as_conversions,
    clippy::cast_precision_loss,
    reason = "benchmark input sizes fit well within 2^53"
)]
fn usize_to_f64(value: usize) -> f64 {
    value as f64
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::rc::Rc;

    use landaulet_core::Case;
    use landaulet_protocol::{Part, Run};

    use super::{batched, batched_ref, points_from_usize, sized};
    use crate::Declared;

    #[test]
    fn points_from_usize_preserves_values() {
        let points = points_from_usize("n", [8, 16, 32]);
        let seen: Vec<f64> = points
            .sizes()
            .iter()
            .filter_map(|sizes| sizes.get("n"))
            .collect();
        assert_eq!(seen, vec![8.0, 16.0, 32.0]);
    }

    #[test]
    fn sized_passes_usize_to_setup() {
        let seen = Rc::new(RefCell::new(Vec::new()));
        let log = Rc::clone(&seen);
        let measured = sized(Declared::new("sum", "n"), "n", [4, 8], |n| {
            (0..n).collect::<Vec<usize>>()
        })
        .run(move |items| {
            log.borrow_mut().push(items.len());
            items.iter().sum::<usize>()
        });
        let run = Run::new(
            "sum",
            Case::Average,
            Part::Work,
            2,
            [("n", 8.0)].into_iter().collect(),
        );
        measured.go(&run);
        assert_eq!(*seen.borrow(), vec![8, 8]);
    }

    #[test]
    fn batched_consumes_fresh_clone_each_round() {
        let seen = Rc::new(RefCell::new(Vec::new()));
        let log = Rc::clone(&seen);
        let measured = batched(
            Declared::new("drain", "n"),
            "n",
            [3],
            |n| vec![1_u64; n],
            move |mut items| {
                items.push(2);
                log.borrow_mut().push(items.len());
                items.len()
            },
        );
        let sizes = [("n", 3.0)].into_iter().collect();
        measured.go(&Run::new("drain", Case::Average, Part::Fresh, 2, sizes));
        assert!(seen.borrow().is_empty());

        let sizes = [("n", 3.0)].into_iter().collect();
        measured.go(&Run::new("drain", Case::Average, Part::Work, 3, sizes));
        assert_eq!(*seen.borrow(), vec![4, 4, 4]);
    }

    #[test]
    fn batched_ref_resets_working_copy_each_round() {
        let seen = Rc::new(RefCell::new(Vec::new()));
        let log = Rc::clone(&seen);
        let measured = batched_ref(
            Declared::new("sort", "n"),
            "n",
            [4],
            |n| (0..n).rev().collect::<Vec<usize>>(),
            move |items| {
                log.borrow_mut().push(items.first().copied().unwrap_or(0));
                items.sort_unstable();
            },
        );
        let sizes = [("n", 4.0)].into_iter().collect();
        measured.go(&Run::new("sort", Case::Average, Part::Work, 2, sizes));
        // If working copy were not reset from template, the second round would see 0 instead of 3.
        assert_eq!(*seen.borrow(), vec![3, 3]);
    }
}
