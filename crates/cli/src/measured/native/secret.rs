//! What a function is given that it has to keep secret, and what it divides.

use std::collections::BTreeSet;
use std::hash::{DefaultHasher, Hash, Hasher};

use landaulet_core::Sizes;

use super::code;
use super::debug::{Function, Language, Parameter};
use super::process::Event;
use super::process::Process;
use super::registers::Registers;
use super::sequences::{Count, Finder, Sequence, Sought, Start};
use super::types::{Shape, TypeId, Types};
use super::value::number;
use super::{Shown, counts, given};

/// What tells a driver to read which runs to do.
const BATCH: &str = "batch";
/// How far below the stack there is surely nothing that the program still needs.
const BELOW: u64 = 4096;
/// How much a register holds.
const WORD: u64 = 8;

impl Shown<'_> {
    /// All the numbers in the first input of a run.
    pub(crate) fn numbers(&self, script: &str, sizes: &Sizes) -> Option<Vec<Sequence>> {
        let (process, registers) = self.stopped(&[BATCH.to_owned()], script)?;
        let sizes = counts(sizes);
        let input = self.input(&process, &registers, &sizes)?;
        Some(input.find(&process, Sought::Numbers))
    }

    /// What each of the divisions at these addresses divides in a run, up to where one of the others
    /// is reached, by where it is. None if there are more than so many, or it ends before.
    pub(crate) fn divided(
        &self,
        script: &str,
        divisions: &BTreeSet<u64>,
        ends: &BTreeSet<u64>,
        most: usize,
    ) -> Option<Vec<(u64, u64)>> {
        let (mut process, _) = self.stopped(&[BATCH.to_owned()], script)?;
        // It is shown once more as soon as it was changed.
        let Event::At(address) = process.go_on()? else {
            return None;
        };
        process.pass(address)?;
        for address in divisions.iter().chain(ends) {
            process.stop_at_own(*address)?;
        }
        let mut found = Vec::new();
        while found.len() < most {
            let Event::At(address) = process.go_on()? else {
                return None;
            };
            let own = process.own(address);
            if ends.contains(&own) {
                return Some(found);
            }
            let mut hasher = DefaultHasher::new();
            code::divided(&process, address)?.hash(&mut hasher);
            found.push((own, hasher.finish()));
            process.pass(address)?;
        }
        None
    }

    /// The places among those of the numbers in the first input that one of the functions with the
    /// symbols is given as the parameter of this name.
    pub(crate) fn given_as(
        &self,
        script: &str,
        sizes: &Sizes,
        symbols: &BTreeSet<String>,
        parameter: &str,
    ) -> Option<Vec<usize>> {
        let functions = self.functions(symbols)?;
        let (mut process, registers) = self.stopped(&[BATCH.to_owned()], script)?;
        let sizes = counts(sizes);
        let input = self.input(&process, &registers, &sizes)?;
        let all = input.find(&process, Sought::Numbers);
        for function in &functions.functions {
            process.stop_at_own(function.start)?;
        }
        let function = loop {
            let Event::At(address) = process.go_on()? else {
                return None;
            };
            let own = process.own(address);
            let started = functions.functions.iter();
            if let Some(function) = started.rev().find(|it| it.start == own) {
                break function;
            }
            // The input is shown once more as soon as it was changed.
            process.pass(address)?;
        };
        let called = Called {
            types: &functions.types,
            registers: &process.registers()?,
            process: &process,
            input: all,
            sizes: &sizes,
        };
        let parameter = function.parameters.iter().find(|it| it.name == parameter)?;
        let in_registers = || called.in_registers(function, parameter);
        let as_told = || {
            let bytes = given(called.types, &process, parameter, called.registers)?;
            called.numbers(parameter.of, &bytes)
        };
        match function.language {
            // It is told well, and a pointer says too little to go by.
            Language::C => as_told().or_else(in_registers),
            Language::Rust | Language::Go => in_registers().or_else(as_told),
        }
    }
}

/// A function that was called just now. The program does not go on after that.
struct Called<'a> {
    types: &'a Types,
    process: &'a Process,
    registers: &'a Registers,
    /// The numbers in the input of the driver.
    input: Vec<Sequence>,
    sizes: &'a [u64],
}

impl Called<'_> {
    /// Which numbers of the input a parameter is, going by what stands in the registers where such
    /// are given. Debug information does not always tell that, and where a program is not optimized,
    /// it tells a place that the parameter is only about to be put in. None if there is no telling.
    fn in_registers(&self, function: &Function, parameter: &Parameter) -> Option<Vec<usize>> {
        let size = self.types.size(parameter.of);
        let shape = &self.types.get(parameter.of)?.shape;
        let is_alike = |it: &&Parameter| {
            self.types.size(it.of) == size
                && self.types.get(it.of).is_some_and(|it| it.shape == *shape)
        };
        let alike: Vec<_> = function.parameters.iter().filter(is_alike).collect();
        let which = alike.iter().position(|it| it.name == parameter.name)?;
        let words = self.registers.given();
        let mut found = Vec::new();
        for words in words.windows(usize::try_from(size.div_ceil(WORD).max(1)).ok()?) {
            let mut bytes: Vec<_> = words.iter().flat_map(|word| word.to_le_bytes()).collect();
            bytes.truncate(usize::try_from(size).ok()?);
            let numbers = self.numbers(parameter.of, &bytes);
            found.extend(numbers.filter(|it| !found.contains(it)));
        }
        // Those of one kind stand there in turn. If one is missing, it may be any.
        let is_each = found.len() == alike.len();
        is_each.then(|| found.into_iter().nth(which)).flatten()
    }

    /// Which numbers of the input a value of a type holds. None if it has others too, or none.
    fn numbers(&self, of: TypeId, bytes: &[u8]) -> Option<Vec<usize>> {
        let pointed = || number(bytes, 0, WORD);
        let shape = &self.types.get(of)?.shape;
        if *shape == Shape::Address {
            let at = pointed()?;
            return self.places(|it| it.starts_at(at));
        }
        if let Shape::Block(of) = shape {
            // How many there are it does not say, but those that start there are meant.
            return self.each(*of, pointed()?, |held| {
                self.places(|it| it.starts_with(held))
            });
        }
        // It is looked at where it lies in memory.
        let at = (self.registers.stack() & !0xf).checked_sub(BELOW)?;
        self.process.write(at, bytes)?;
        self.each(of, at, |held| {
            let itself = self.places(|it| it.lies_with(held));
            itself.or_else(|| self.places(|it| it.is_copy_of(held)))
        })
    }

    /// Which numbers of the input are meant by those in a value that lies at an address.
    fn each(
        &self,
        of: TypeId,
        at: u64,
        meant: impl Fn(&Sequence) -> Option<Vec<usize>>,
    ) -> Option<Vec<usize>> {
        let start = Start {
            of,
            at,
            count: Count::One,
        };
        let held = Finder::all(self.types, self.process, Sought::Numbers, self.sizes, start);
        let found = held.iter().map(|held| {
            // Of two that are the same there is no telling which it is.
            <[usize; 1]>::try_from(meant(held)?)
                .ok()
                .map(|[place]| place)
        });
        found
            .collect::<Option<Vec<_>>>()
            .filter(|it| !it.is_empty())
    }

    /// The places of those numbers of the input. None if there are none.
    fn places(&self, is_it: impl Fn(&Sequence) -> bool) -> Option<Vec<usize>> {
        let all = self.input.iter().enumerate();
        let found: Vec<_> = all.filter(|(_, it)| is_it(it)).map(|(at, _)| at).collect();
        (!found.is_empty()).then_some(found)
    }
}
