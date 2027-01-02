//! What the input that a driver shows is made of.

use std::collections::BTreeSet;

use super::debug::{Holds, Taken, Told, taken};
use super::heap::{Fit, Heap, Lent};
use super::process::Process;
use super::registers::{R8, RCX, RDI, RDX, RSI, Registers};
use super::sequences::{Count, Finder, Sequence, Sought, Start};
use super::types::{Shape, TypeId, Types};

/// Where an input lies, and what it is.
pub(super) struct Input<'a> {
    types: Known<'a>,
    sizes: &'a [u64],
    start: Start,
}

enum Known<'a> {
    Told(&'a Types),
    /// As the functions take it.
    Taken(Types),
}

impl<'a> Input<'a> {
    /// The input that a driver just called one of the functions with, given what its program is, what
    /// that tells of them, and the sizes that the input was made of.
    pub(super) fn shown(
        program: &[u8],
        told: &'a Told,
        process: &Process,
        registers: &Registers,
        sizes: &'a [u64],
    ) -> Option<Self> {
        let own = process.own(registers.next());
        let function = told.functions.iter().find(|it| it.start == own)?;
        let at = registers.get(RDI)?;
        let first = function.parameters.first()?;
        let shape = &told.types.get(first.of)?.shape;
        let (types, of, count) = if let Shape::Reference(of) = shape {
            (Known::Told(&told.types), *of, Count::One)
        } else if *shape == Shape::Address {
            let takers = Takers::of(process, registers)?;
            let (of, count, types) = takers.agree(program, at, sizes)?;
            (Known::Taken(types), of, count)
        } else {
            return None;
        };
        Some(Self {
            types,
            sizes,
            start: Start { of, at, count },
        })
    }

    pub(super) fn find(&self, process: &Process, sought: Sought) -> Vec<Sequence> {
        let types = match &self.types {
            Known::Told(types) => types,
            Known::Taken(types) => types,
        };
        Finder::all(types, process, sought, self.sizes, self.start)
    }
}

/// The functions that a driver in C says are given its input, or make it. They know what it is: all
/// that the driver itself knows is where it lies.
struct Takers<'a> {
    process: &'a Process,
    /// Where those start that are given it.
    given: BTreeSet<u64>,
    /// Where the one starts that makes it.
    maker: u64,
}

impl<'a> Takers<'a> {
    fn of(process: &'a Process, registers: &Registers) -> Option<Self> {
        let function = |register| {
            let at = registers.get(register).filter(|at| *at != 0)?;
            Some(process.own(at))
        };
        Some(Self {
            process,
            given: [RSI, RDX, R8].into_iter().filter_map(function).collect(),
            maker: function(RCX)?,
        })
    }

    /// What they take it for, as the program says. What was lent there has to be as large, as they have other pointers too.
    fn agree(&self, program: &[u8], at: u64, sizes: &[u64]) -> Option<(TypeId, Count, Types)> {
        let starts = self.given.iter().copied().chain([self.maker]).collect();
        let (all, types) = taken(program, &starts)?;
        // The one that makes it is given something else.
        let (is_given, others): (Vec<_>, Vec<_>) = all
            .iter()
            .filter(|it| !(it.holds == Holds::Given && it.by == self.maker))
            .partition(|it| it.holds == Holds::Given);
        let lent = Heap::of(self.process).lent(self.process, at);
        // One of it, or as many as the driver was told to make.
        let found_by = |lent: Lent, how: Fit| {
            let in_turn = || is_given.iter().chain(&others);
            let is_as_large = |it: &Taken, count: u64| {
                let size = types.size(it.of).checked_mul(count);
                size.is_some_and(|size| lent.is_for(size, how))
            };
            let one = in_turn().find(|it| is_as_large(it, 1));
            let is_many = |it: &&&Taken| sizes.iter().any(|count| is_as_large(it, *count));
            let many = || Some((in_turn().find(is_many)?, Count::Open));
            one.map(|it| (it, Count::One)).or_else(many)
        };
        let first = is_given.first();
        let (found, count) = match lent {
            // It was not lent at all, but is a variable of the program.
            None => (first?, Count::One),
            Some(lent) => {
                let mut found = Fit::BOTH.into_iter();
                let found = found.find_map(|how| found_by(lent, how));
                found.or_else(|| Some((first?, Count::Open)))?
            }
        };
        Some((found.of, count, types))
    }
}
