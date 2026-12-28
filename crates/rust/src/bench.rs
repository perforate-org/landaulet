//! How to run one function.

use std::fmt;
use std::hint::black_box;

use landaulet_protocol::{Function, Part};

use crate::declared::Declared;
use crate::points::{Points, Sizes};

type Build<I> = Box<dyn Fn(&Sizes) -> I>;

/// A function to measure, and how to build what it is given.
pub struct Bench<I> {
    declared: Declared,
    points: Points,
    input: Build<I>,
    worst: Option<(Points, Build<I>)>,
    fresh: Box<dyn Fn(&mut I)>,
    rounds: u32,
}

impl<I> fmt::Debug for Bench<I> {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        out.debug_tuple("Bench")
            .field(&self.declared)
            .finish_non_exhaustive()
    }
}

impl<I: 'static> Bench<I> {
    /// A function measured at `points`, on the usual input of such sizes, which `input` builds
    /// once for a run.
    #[must_use]
    pub fn new(declared: Declared, points: Points, input: impl Fn(&Sizes) -> I + 'static) -> Self {
        Self {
            declared,
            points,
            input: Box::new(input),
            worst: None,
            fresh: Box::new(|_| ()),
            rounds: 256,
        }
    }

    /// Readies the input before each call: another key, or the array shuffled again. What it
    /// costs is not counted.
    #[must_use]
    pub fn fresh(self, fresh: impl Fn(&mut I) + 'static) -> Self {
        Self {
            fresh: Box::new(fresh),
            ..self
        }
    }

    /// Measures the function on the dearest input of the sizes given as well.
    #[must_use]
    pub fn worst(self, points: Points, input: impl Fn(&Sizes) -> I + 'static) -> Self {
        Self {
            worst: Some((points, Box::new(input))),
            ..self
        }
    }

    /// How many calls the cost is the mean of. 256 if not said.
    #[must_use]
    pub fn rounds(self, rounds: u32) -> Self {
        Self { rounds, ..self }
    }

    /// What is measured: a call of the function.
    #[must_use]
    pub fn run<R>(self, call: impl Fn(&mut I) -> R + 'static) -> Measured {
        let worst = self
            .worst
            .as_ref()
            .map_or(&[][..], |(points, _)| points.sizes());
        let described = Function::new(
            self.declared.name(),
            self.declared.formulas(),
            self.rounds,
            self.points.sizes(),
            worst,
        );
        let go = move |run: &landaulet_protocol::Run| {
            let build = match (run.case(), &self.worst) {
                (landaulet_core::Case::Worst, Some((_, build))) => build,
                _ => &self.input,
            };
            let mut input = black_box(build(&Sizes::new(run.sizes().clone())));
            for _ in 0..run.rounds() {
                (self.fresh)(&mut input);
                match run.part() {
                    Part::Fresh => {
                        black_box(&mut input);
                    }
                    Part::Work => {
                        black_box(call(black_box(&mut input)));
                    }
                }
            }
        };
        Measured {
            described,
            go: Box::new(go),
        }
    }
}

/// A function that a [`Suite`](crate::Suite) can run.
pub struct Measured {
    described: Function,
    go: Box<dyn Fn(&landaulet_protocol::Run)>,
}

impl Measured {
    pub(crate) fn described(&self) -> &Function {
        &self.described
    }

    pub(crate) fn go(&self, run: &landaulet_protocol::Run) {
        (self.go)(run);
    }
}

impl fmt::Debug for Measured {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        out.debug_tuple("Measured")
            .field(&self.described)
            .finish_non_exhaustive()
    }
}
