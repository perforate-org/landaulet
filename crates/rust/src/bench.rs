//! How to run one function.

use std::fmt;
use std::hint::black_box;

use landaulet_core::Case;
use landaulet_protocol::{Function, Part, Row};

use crate::declared::Declared;
use crate::instead::put;
use crate::points::{Points, Sizes};
use crate::states::forget_states;

type Build<I> = Box<dyn Fn(&Sizes) -> I>;

/// A function to measure, and how to build what it is given.
pub struct Bench<I> {
    declared: Declared,
    points: Points,
    input: Build<I>,
    worst: Option<(Points, Build<I>)>,
    row: Option<(Row, Build<I>)>,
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
            row: None,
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

    /// Measures up to `calls` calls in a row as well, each of which adds one to `size`, starting
    /// with an empty input: what each costs on average, and the dearest of them. [`fresh`] must
    /// then ready the same whether or not the call was made.
    ///
    /// [`fresh`]: Self::fresh
    #[must_use]
    pub fn in_a_row(self, size: &str, calls: u32, empty: impl Fn() -> I + 'static) -> Self {
        Self {
            row: Some((Row::new(size, calls), Box::new(move |_| empty()))),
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
            self.declared.read(),
            self.rounds,
            self.points.sizes(),
            worst,
        );
        let code = self.declared.code().map(str::to_owned);
        let described = described.written(code);
        let described = described.in_a_row(self.row.as_ref().map(|(row, _)| row.clone()));
        Measured {
            described,
            runner: Box::new(Task { bench: self, call }),
        }
    }
}

trait Runner {
    fn go(&self, run: &landaulet_protocol::Run);
    fn go_batch(&self, run: &landaulet_protocol::Run);
}

struct Task<I, F> {
    bench: Bench<I>,
    call: F,
}

impl<I, R, F: Fn(&mut I) -> R> Task<I, F> {
    fn build(&self, run: &landaulet_protocol::Run) -> I {
        let build = match run.case() {
            Case::Average => None,
            Case::Worst => self.bench.worst.as_ref().map(|(_, build)| build),
            Case::Amortized => self.bench.row.as_ref().map(|(_, build)| build),
        };
        let build = build.unwrap_or(&self.bench.input);
        build(&Sizes::new(run.sizes().clone()))
    }

    #[inline]
    fn rounds(&self, input: &mut I, run: &landaulet_protocol::Run) {
        for _ in 0..run.rounds() {
            (self.bench.fresh)(input);
            put(input, run);
            forget_states();
            match run.part() {
                Part::Fresh => {
                    black_box(&mut *input);
                }
                Part::Work => {
                    black_box((self.call)(black_box(&mut *input)));
                }
            }
        }
    }
}

impl<I, R, F: Fn(&mut I) -> R> Runner for Task<I, F> {
    fn go(&self, run: &landaulet_protocol::Run) {
        let mut input = black_box(self.build(run));
        self.rounds(&mut input, run);
    }

    fn go_batch(&self, run: &landaulet_protocol::Run) {
        let mut input = black_box(self.build(run));
        // The first time in a process readies more, which is no part of the first run.
        forget_states();
        if run.instead().is_some() {
            tidy_up();
        }
        landaulet_batch_boundary(0);
        self.rounds(&mut input, run);
        landaulet_batch_boundary(1);
        drop(input);
    }
}

/// Has the allocator tidy up what was freed when it was told what to put into the inputs. It leaves
/// that until something large is asked for, which may be in the function measured.
fn tidy_up() {
    const LARGE: usize = 1 << 16;
    drop(black_box(Vec::<u8>::with_capacity(LARGE)));
}

/// Boundary function matched by Callgrind's `--dump-before` / `--zero-before` in `batch` mode.
#[inline(never)]
fn landaulet_batch_boundary(edge: usize) {
    black_box(edge);
}

/// A function that a [`Suite`](crate::Suite) can run.
pub struct Measured {
    described: Function,
    runner: Box<dyn Runner>,
}

impl Measured {
    pub(crate) fn described(&self) -> &Function {
        &self.described
    }

    pub(crate) fn go(&self, run: &landaulet_protocol::Run) {
        self.runner.go(run);
    }

    pub(crate) fn go_batch(&self, run: &landaulet_protocol::Run) {
        self.runner.go_batch(run);
    }
}

impl fmt::Debug for Measured {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        out.debug_tuple("Measured")
            .field(&self.described)
            .finish_non_exhaustive()
    }
}
