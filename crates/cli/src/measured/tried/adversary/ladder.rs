//! Which sizes to search at.

use landaulet_core::{Point, Sizes};

/// At the last of them, a function that costs far more than it should still ends soon.
const RUNGS: [f64; 13] = [
    16.0, 24.0, 32.0, 48.0, 64.0, 80.0, 96.0, 112.0, 128.0, 160.0, 192.0, 224.0, 256.0,
];
/// Those beyond, for where a call that does not end soon is stopped. What a parser does once for
/// each letter takes hundreds of instructions, and hides at the sizes before that it also looks at
/// all the rest of the text again.
const FAR: [f64; 6] = [384.0, 512.0, 768.0, 1024.0, 1536.0, 2048.0];
/// Inputs as small as this are taken as they are: the driver has a reason to make no larger ones.
const SMALL: f64 = 64.0;
/// How many times as large the largest is as the smallest that says how the cost grows.
const SPAN: f64 = 4.0;
/// How many inputs are enough to see that.
const ENOUGH: usize = 5;

/// Which sizes to go up to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Reach {
    Near,
    Far,
}

/// Inputs like those that the driver measures, but none too large.
///
/// Several sizes grow side by side, as in the input where they are closest to each other. What grows
/// faster than an order there does so in general.
pub(super) fn sizes(points: &[Sizes], reach: Reach) -> Vec<Sizes> {
    let most = points.iter().map(largest).fold(0.0, f64::max);
    if most <= SMALL && points.len() >= ENOUGH {
        return points.to_vec();
    }
    let Some(shape) = points
        .iter()
        .max_by(|a, b| closeness(a).total_cmp(&closeness(b)))
    else {
        return Vec::new();
    };
    let far = match reach {
        Reach::Near => &[][..],
        Reach::Far => &FAR,
    };
    let rungs = RUNGS.iter().chain(far).copied();
    let rungs = rungs.filter(|rung| *rung <= most);
    rungs.map(|rung| scaled(shape, rung)).collect()
}

/// Whether it is one to start from: any that there is at [`Reach::Near`].
pub(super) fn is_near(sizes: &Sizes) -> bool {
    RUNGS.last().is_none_or(|last| largest(sizes) <= *last)
}

/// Those that say how the cost grows. What a call costs beside that matters less the larger the
/// input.
pub(super) fn large(points: Vec<Point>) -> Vec<Point> {
    let size = |point: &Point| largest(point.sizes());
    let most = points.iter().map(size).fold(0.0, f64::max);
    let is_large = |point: &&Point| size(point) * SPAN >= most;
    let large: Vec<_> = points.iter().filter(is_large).cloned().collect();
    if large.len() >= ENOUGH { large } else { points }
}

/// The sizes that are numbers of things. A share, as of hits, is none.
fn whole(sizes: &Sizes) -> impl Iterator<Item = f64> {
    let sizes = sizes.iter().map(|(_, size)| size);
    sizes.filter(|size| is_whole(*size))
}

fn is_whole(size: f64) -> bool {
    size >= 1.0 && size.fract().abs() <= 0.0
}

fn largest(sizes: &Sizes) -> f64 {
    whole(sizes).fold(0.0, f64::max)
}

/// The share that the smallest is of the largest.
fn closeness(sizes: &Sizes) -> f64 {
    whole(sizes).fold(f64::INFINITY, f64::min) / largest(sizes)
}

/// The same with this as its largest size.
fn scaled(shape: &Sizes, to: f64) -> Sizes {
    let by = to / largest(shape);
    let new = |size: f64| {
        if is_whole(size) {
            (size * by).round().max(1.0)
        } else {
            size
        }
    };
    let sizes = shape.iter();
    sizes.map(|(name, size)| (name, new(size))).collect()
}

#[cfg(test)]
mod tests {
    use super::{FAR, RUNGS, Reach, is_near, sizes};
    use landaulet_core::Sizes;

    #[test]
    fn small_inputs_stay_as_they_are() {
        let own: Vec<Sizes> = (6..12).map(|n| of([("n", f64::from(n))])).collect();
        assert_eq!(sizes(&own, Reach::Far), own);
    }

    #[test]
    fn several_sizes_grow_side_by_side() {
        let own = [
            of([("text", 65_536.0), ("word", 4.0), ("hits", 0.5)]),
            of([("text", 1024.0), ("word", 256.0), ("hits", 0.5)]),
        ];
        let far = sizes(&own, Reach::Far);
        assert_eq!(far.len(), RUNGS.len() + FAR.len());
        let sizes = sizes(&own, Reach::Near);
        assert!(far.starts_with(&sizes) && sizes.iter().all(is_near));
        assert_eq!(sizes.len(), RUNGS.len());
        let first = of([("text", 16.0), ("word", 4.0), ("hits", 0.5)]);
        assert_eq!(sizes.first(), Some(&first));
    }

    fn of<const N: usize>(sizes: [(&str, f64); N]) -> Sizes {
        sizes.into_iter().collect()
    }
}
