//! Looking from outside at what the functions of a compiled program are given and return.
//!
//! The program needs its debug information, which says where a function finds its parameters when
//! it starts. The machine code stays that of the release build.

mod changes;
mod code;
mod debug;
mod heap;
mod input;
mod process;
mod registers;
mod result;
mod secret;
mod sequences;
mod types;
mod value;

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::ops::Range;

use landaulet_core::Sizes;
use object::{Object, ObjectSegment, ObjectSymbol};
use sha2::{Digest, Sha256};

use crate::measured::seen::{Observed, ObservedCall, ObservedFunction};
use changes::fresh;
pub(crate) use code::Kind;
pub(crate) use debug::{By, Line};
use debug::{Function, Language, Parameter, Place, Told, Whose};
use input::Input;
pub(crate) use process::start_of;
use process::{Event, Process};
use registers::{R14, RDI, Registers};
use result::returned;
use sequences::Sought;
pub(crate) use sequences::{Domain, Sequence};
use types::{TypeId, Types};
use value::{Contents, Held, Seen};

/// What it takes to read the inputs of a driver from its memory.
pub(crate) const SHOWS: &str = "Linux on x86-64, and a driver in Rust, C or C++ with its debug \
    information: `debug = true` in the profile, or `-g`";

/// A number that is far too large for a size counts as endless.
fn size(number: u64) -> f64 {
    u32::try_from(number).map_or(f64::INFINITY, f64::from)
}

/// The most calls to look at in a run, of all functions and of a single one.
pub(crate) const MOST_CALLS: usize = 100_000;
pub(crate) const MOST_OF_ONE: usize = 20_000;

/// A program with debug information.
pub(crate) struct Program {
    path: String,
    /// What it is always given.
    arguments: Vec<String>,
    bytes: Vec<u8>,
    /// The addresses that it takes, as it says itself.
    addresses: Range<u64>,
}

/// Where a driver shows the inputs that it readied.
pub(crate) struct Shown<'a> {
    program: &'a Program,
    /// The functions given the address of one, each for a type of its own.
    told: Told,
}

/// Those of its functions to look at.
pub(crate) struct Watched<'a> {
    program: &'a Program,
    told: Told,
    /// By where they start.
    symbols: BTreeMap<u64, String>,
}

/// A call that has not returned.
struct Open {
    function: usize,
    row: usize,
    /// Where it goes on, and what the stack is then.
    back: u64,
    stack: Stack,
    /// What it was given, without what that points to.
    given: Vec<Option<Vec<u8>>>,
    /// Where to put the result, if that is what the first register holds.
    to: u64,
}

/// How far a stack goes.
#[derive(Clone, Copy, PartialEq, Eq)]
struct Stack {
    /// Whose it is: a thread's or a goroutine's.
    of: u64,
    /// Where it starts, if it may be moved, and how far from there it is now.
    start: u64,
    at: i64,
}

struct Watch<'a> {
    told: &'a Told,
    costs: Vec<f64>,
    symbols: &'a BTreeMap<u64, String>,
    /// The numbers that single values are, and how many parts the others have.
    single: BTreeMap<u32, f64>,
    long: BTreeMap<u32, f64>,
    process: Process,
    by_start: BTreeMap<u64, usize>,
    numbers: HashMap<Vec<u8>, u32>,
    /// How many elements what has a number holds, if not one. None if that cannot be told.
    held: BTreeMap<u32, Option<u32>>,
    /// How many of them were not in what was in the same slot before.
    fresh: BTreeMap<u32, u32>,
    /// What was last in each slot.
    last: HashMap<Slot, (u32, Vec<u8>)>,
    open: Vec<Open>,
    rows: Vec<Row>,
    /// How often each function was called.
    calls: Vec<usize>,
}

/// Where a function has a value.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Slot {
    /// The function and which of its parameters it is, by their places.
    Given(usize, usize),
    Result(usize),
}

struct Row {
    function: usize,
    within: Option<usize>,
    given: Vec<Option<u32>>,
    result: Option<u32>,
    changed: Option<bool>,
}

impl Program {
    /// None if it has no debug information.
    pub(crate) fn open(path: &str, arguments: &[String]) -> Option<Self> {
        let bytes = std::fs::read(path).ok()?;
        let file = object::File::parse(bytes.as_slice()).ok()?;
        file.section_by_name(".debug_info")?;
        let ends = file
            .segments()
            .filter_map(|it| it.address().checked_add(it.size()));
        let addresses = file.segments().map(|it| it.address()).min()?..ends.max()?;
        Some(Self {
            path: path.to_owned(),
            arguments: arguments.to_vec(),
            addresses,
            bytes,
        })
    }

    /// Readies looking at the inputs that the driver shows to the function of this name. None if it
    /// does not say what they are made of.
    pub(crate) fn shown(&self, marker: &str) -> Option<Shown<'_>> {
        let starts = self.starts(marker)?;
        let told = debug::read(&self.bytes, &starts, Whose::Driver)?;
        (!told.functions.is_empty()).then_some(Shown {
            program: self,
            told,
        })
    }

    /// Where the functions start whose names contain this, as the program says itself.
    pub(crate) fn starts(&self, name: &str) -> Option<BTreeSet<u64>> {
        let file = object::File::parse(self.bytes.as_slice()).ok()?;
        let named = file
            .symbols()
            .filter(|symbol| symbol.name().is_ok_and(|it| it.contains(name)));
        Some(named.map(|symbol| symbol.address()).collect())
    }

    /// For each list of an instruction and the calls that it was made in, the innermost line that is
    /// the program's own.
    pub(crate) fn lines(&self, places: &[&[u64]]) -> Vec<Option<Line>> {
        debug::lines(&self.bytes, places).unwrap_or_else(|| vec![None; places.len()])
    }

    /// Whether an instruction calls a function, or divides. None if it does neither, or is not the
    /// program's own.
    pub(crate) fn kind(&self, address: u64) -> Option<Kind> {
        let file = object::File::parse(self.bytes.as_slice()).ok()?;
        code::kind(&file, address)
    }

    /// The numbers that stand in its instructions at these addresses, for something to be compared with.
    pub(crate) fn constants(&self, addresses: &BTreeSet<u64>) -> BTreeSet<u64> {
        let Ok(file) = object::File::parse(self.bytes.as_slice()) else {
            return BTreeSet::new();
        };
        let each = addresses.iter();
        each.filter_map(|at| code::constant(&file, *at)).collect()
    }

    /// Whether an address is one of its own.
    pub(crate) fn holds(&self, address: u64) -> bool {
        self.addresses.contains(&address)
    }

    /// How much further each of its addresses is than it says, where it starts there.
    pub(crate) fn moved(&self, start: u64) -> u64 {
        start.wrapping_sub(self.addresses.start)
    }

    /// Runs it with these arguments after its own, and lets it read the input.
    fn start(&self, arguments: &[String], input: &str) -> Option<Process> {
        let arguments = [self.arguments.as_slice(), arguments].concat();
        Process::start(&self.path, &arguments, self.addresses.start, input)
    }

    /// What is told of the functions with the symbols, and which symbol is where.
    fn functions(&self, symbols: &BTreeSet<String>) -> Option<(Told, BTreeMap<u64, String>)> {
        let file = object::File::parse(self.bytes.as_slice()).ok()?;
        let named = file.symbols().filter_map(|symbol| {
            let name = symbol.name().ok().and_then(|name| symbols.get(name))?;
            Some((symbol.address(), name.clone()))
        });
        let symbols: BTreeMap<_, _> = named.collect();
        let told = debug::read(&self.bytes, &symbols.keys().copied().collect(), Whose::Own)?;
        Some((told, symbols))
    }

    /// Readies looking at the functions with the symbols. None if it does not say enough of any.
    pub(crate) fn watch(&self, symbols: &BTreeSet<String>) -> Option<Watched<'_>> {
        let (told, symbols) = self.functions(symbols)?;
        (!told.functions.is_empty()).then_some(Watched {
            program: self,
            told,
            symbols,
        })
    }
}

impl Shown<'_> {
    /// The sequences in the first input of a run, given the sizes that it is made of. None if there is
    /// no telling.
    pub(crate) fn sequences(&self, run: &[String], sizes: &Sizes) -> Option<Vec<Sequence>> {
        let (process, registers) = self.stopped(run, "")?;
        let sizes = counts(sizes);
        let input = self.input(&process, &registers, &sizes)?;
        Some(input.find(&process, Sought::Sequences))
    }

    /// The input that a run was stopped at.
    fn input<'a>(
        &'a self,
        process: &Process,
        registers: &Registers,
        sizes: &'a [u64],
    ) -> Option<Input<'a>> {
        Input::shown(&self.program.bytes, &self.told, process, registers, sizes)
    }

    /// What is told of the functions with the symbols.
    fn functions(&self, symbols: &BTreeSet<String>) -> Option<Told> {
        self.program.functions(symbols).map(|(told, _)| told)
    }

    /// A run that stands where it shows its first input.
    fn stopped(&self, run: &[String], read: &str) -> Option<(Process, Registers)> {
        let mut process = self.program.start(run, read)?;
        for function in &self.told.functions {
            process.stop_at_own(function.start)?;
        }
        let Event::At(address) = process.go_on()? else {
            return None;
        };
        let registers = process.registers()?;
        process.pass(address)?;
        Some((process, registers))
    }
}

/// The sizes that may say how many there are of something.
fn counts(sizes: &Sizes) -> Vec<u64> {
    let whole = sizes
        .iter()
        .map(|(_, size)| size)
        .filter(|size| size.fract() == 0.0);
    // A whole number has no point.
    whole
        .filter_map(|size| size.to_string().parse().ok())
        .collect()
}

impl Watched<'_> {
    /// The names of the functions as the program's text has them, by symbol.
    pub(crate) fn names(&self) -> BTreeMap<String, String> {
        let functions = self.told.functions.iter();
        let named = functions.filter_map(|function| {
            let symbol = self.symbols.get(&function.start)?;
            Some((symbol.clone(), function.name.clone()))
        });
        named.collect()
    }

    pub(crate) fn symbols(&self) -> BTreeSet<String> {
        let starts = self.told.functions.iter().map(|function| function.start);
        starts
            .filter_map(|start| self.symbols.get(&start).cloned())
            .collect()
    }

    /// What the functions do in a run of the program, given what a call of each costs by itself.
    /// None if it could not be followed.
    pub(crate) fn observe(&self, run: &[String], each: &BTreeMap<String, f64>) -> Option<Observed> {
        let functions = self.told.functions.iter();
        let costs = functions.map(|function| {
            let symbol = self.symbols.get(&function.start);
            symbol
                .and_then(|it| each.get(it))
                .copied()
                .unwrap_or_default()
        });
        let mut watch = Watch {
            told: &self.told,
            costs: costs.collect(),
            symbols: &self.symbols,
            single: BTreeMap::new(),
            long: BTreeMap::new(),
            process: self.program.start(run, "")?,
            by_start: BTreeMap::new(),
            numbers: HashMap::new(),
            held: BTreeMap::new(),
            fresh: BTreeMap::new(),
            last: HashMap::new(),
            open: Vec::new(),
            rows: Vec::new(),
            calls: vec![0; self.told.functions.len()],
        };
        for (number, function) in self.told.functions.iter().enumerate() {
            watch.process.stop_at_own(function.start)?;
            watch.by_start.insert(function.start, number);
        }
        watch.run()?;
        Some(watch.observed())
    }
}

impl Stack {
    /// The stack once so many bytes are taken from it.
    fn without(self, bytes: i64) -> Option<Self> {
        let at = self.at.checked_add(bytes)?;
        Some(Self { at, ..self })
    }
}

impl Watch<'_> {
    fn run(&mut self) -> Option<()> {
        while let Event::At(address) = self.process.go_on()? {
            let registers = self.process.registers()?;
            self.returned(address, &registers)?;
            let own = self.process.own(address);
            if let Some(function) = self.by_start.get(&own).copied() {
                self.start(function, &registers)?;
            }
            if self.rows.len() > MOST_CALLS {
                return None;
            }
            self.process.pass(address)?;
        }
        Some(())
    }

    fn start(&mut self, number: usize, registers: &Registers) -> Option<()> {
        let told = self.told;
        let function = told.functions.get(number)?;
        let back = self.process.word(registers.stack())?;
        let stack = self.stack(function.language, registers)?.without(8)?;
        if let Some(open) = self.open.last() {
            // What another thread does is not told apart.
            if open.stack.of != stack.of {
                return None;
            }
            // Go starts a function once more after it has made room on the stack.
            let is_again = (open.function, open.back, open.stack.at) == (number, back, stack.at);
            if is_again && function.language == Language::Go {
                return Some(());
            }
        }
        let calls = self.calls.get_mut(number)?;
        *calls = calls.saturating_add(1);
        if *calls > MOST_OF_ONE {
            self.by_start.remove(&function.start);
            return self.process.stop_no_more_at_own(function.start);
        }
        let parameters = function.parameters.iter();
        let given: Vec<_> = parameters
            .map(|parameter| given(&told.types, &self.process, parameter, registers))
            .collect();
        self.process.stop_at(back)?;
        let (held, _) = self.contents(number, function, &given);
        self.open.push(Open {
            function: number,
            row: self.rows.len(),
            back,
            stack,
            given,
            to: registers.get(RDI)?,
        });
        let within = self.open.iter().rev().nth(1).map(|open| open.row);
        self.rows.push(Row {
            function: number,
            within,
            given: held,
            result: None,
            changed: None,
        });
        Some(())
    }

    /// The numbers of what the parameters hold now, and whether each was seen in whole.
    fn contents(
        &mut self,
        number: usize,
        function: &Function,
        given: &[Option<Vec<u8>>],
    ) -> (Vec<Option<u32>>, Vec<Seen>) {
        let parameters = function.parameters.iter().zip(given).enumerate();
        let held = parameters.map(|(at, (parameter, bytes))| {
            let slot = Slot::Given(number, at);
            let of = parameter.of;
            let held = bytes
                .as_ref()
                .and_then(|bytes| self.number(slot, of, bytes));
            held.map_or((None, Seen::Partly), |(number, seen)| (Some(number), seen))
        });
        held.unzip()
    }

    /// The number that stands for what a value holds.
    fn number(&mut self, slot: Slot, of: TypeId, bytes: &[u8]) -> Option<(u32, Seen)> {
        let Held {
            bytes,
            counts,
            seen,
            elements,
        } = Contents::of(&self.told.types, &self.process, of, bytes)?;
        let long = u64::try_from(bytes.len()).ok()?;
        let mut whole = [bytes.as_slice(), &counts, &long.to_le_bytes()].concat();
        if whole.len() > 64 {
            whole = Sha256::digest(&whole).to_vec();
        }
        // 0 is for nothing.
        let next = u32::try_from(self.numbers.len()).ok()?.checked_add(1)?;
        let number = *self.numbers.entry(whole).or_insert(next);
        let elements = u32::try_from(elements).ok().filter(|_| seen == Seen::All);
        if elements != Some(1) {
            self.held.insert(number, elements);
        } else if let Some(single) = value::number(&bytes, 0, long) {
            self.single.insert(number, size(single));
        }
        // The first is of the whole, and the others of its parts.
        if let Some(long) = value::number(&counts, 0, 8) {
            self.long.insert(number, size(long));
        }
        if let Some(elements) = elements {
            self.follow(slot, number, bytes, elements);
        }
        Some((number, seen))
    }

    /// Compares a value with what was in the same slot before.
    fn follow(&mut self, slot: Slot, number: u32, bytes: Vec<u8>, elements: u32) {
        let last = self.last.get(&slot);
        if last.is_some_and(|(last, _)| *last == number) {
            return;
        }
        if let Some((_, before)) = last {
            let count = fresh(before, &bytes, elements);
            let least = self.fresh.entry(number).or_insert(count);
            *least = count.min(*least);
        }
        self.last.insert(slot, (number, bytes));
    }

    fn stack(&self, language: Language, registers: &Registers) -> Option<Stack> {
        let (of, start) = match language {
            // It says first where the stack ends and where it starts.
            Language::Go => {
                let of = registers.get(R14)?;
                (of, self.process.word(of.checked_add(8)?)?)
            }
            Language::Rust | Language::C => (self.process.thread(), 0),
        };
        let at = registers.stack().wrapping_sub(start).cast_signed();
        Some(Stack { of, start, at })
    }

    /// Ends the calls that go on at the address, and those that an unwinding left.
    fn returned(&mut self, address: u64, registers: &Registers) -> Option<()> {
        while let Some(open) = self.open.last() {
            let language = self.told.functions.get(open.function)?.language;
            let stack = self.stack(language, registers)?;
            if stack.of != open.stack.of || open.stack.at > stack.at {
                break;
            }
            let Some(open) = self.open.pop() else { break };
            if open.back == address && open.stack.at == stack.at {
                _ = self.end(&open, stack);
            }
        }
        Some(())
    }

    fn end(&mut self, open: &Open, stack: Stack) -> Option<()> {
        let told = self.told;
        let function = told.functions.get(open.function)?;
        let result = match function.result {
            None => Some(ObservedCall::NOTHING),
            Some(of) => {
                let bytes = returned(function, &told.types, open.to, &self.process);
                bytes
                    .and_then(|bytes| Some(self.number(Slot::Result(open.function), of, &bytes)?.0))
            }
        };
        let (held, seen) = self.contents(open.function, function, &open.given);
        let row = self.rows.get_mut(open.row)?;
        row.result = result;
        row.changed = if row.given.iter().zip(&held).any(|(a, b)| a != b) {
            Some(true)
        } else {
            // What lay on a stack that was moved is elsewhere now.
            let is_seen =
                seen.iter().all(|seen| *seen == Seen::All) && open.stack.start == stack.start;
            is_seen.then_some(false)
        };
        Some(())
    }

    /// Without the functions that were called too often to see all.
    fn observed(self) -> Observed {
        let mut functions = Vec::new();
        let mut places = Vec::new();
        let mut crowded = Vec::new();
        for (function, calls) in self.told.functions.iter().zip(&self.calls) {
            let is_whole = *calls <= MOST_OF_ONE;
            places.push(is_whole.then_some(functions.len()));
            if is_whole {
                let inputs = function.parameters.iter().map(|it| it.name.clone());
                let fixed = function.parameters.iter().map(|it| {
                    let elements = self.told.types.elements(it.of)?;
                    u32::try_from(elements).ok()
                });
                let seen = ObservedFunction::new(&function.name, inputs.collect());
                let symbol = self.symbols.get(&function.start).cloned();
                functions.push(
                    seen.holding(fixed.collect())
                        .with_symbol(symbol.unwrap_or_default()),
                );
            } else {
                crowded.extend(self.symbols.get(&function.start).cloned());
            }
        }
        let mut calls: Vec<ObservedCall> = Vec::new();
        // The call kept that each is or was made in.
        let mut kept: Vec<Option<usize>> = Vec::new();
        for row in self.rows {
            let within = row.within.and_then(|at| kept.get(at).copied().flatten());
            let Some(place) = places.get(row.function).copied().flatten() else {
                kept.push(within);
                continue;
            };
            kept.push(Some(calls.len()));
            let cost = self.costs.get(row.function).copied().unwrap_or_default();
            let call = ObservedCall::new(place, within, row.given, cost);
            calls.push(call.returning(row.result, row.changed));
        }
        for at in (0..calls.len()).rev() {
            let Some((within, cost)) = calls.get(at).map(|it| (it.within(), it.instructions()))
            else {
                continue;
            };
            if let Some(within) = within.and_then(|within| calls.get_mut(within)) {
                within.add_instructions(cost);
            }
        }
        Observed::new(functions, calls)
            .holding(self.held, self.fresh)
            .sized(self.single, self.long)
            .with_crowded(crowded)
    }
}

/// The bytes of a parameter when the function starts.
fn given(
    types: &Types,
    process: &Process,
    parameter: &Parameter,
    registers: &Registers,
) -> Option<Vec<u8>> {
    let size = types.size(parameter.of);
    let mut bytes = Vec::new();
    for (long, place) in parameter.pieces.as_ref()? {
        let long = long.unwrap_or(size);
        let of_word = |word: u64| {
            let long = usize::try_from(long).ok()?;
            word.to_le_bytes().get(..long).map(<[u8]>::to_vec)
        };
        bytes.extend(match place {
            Place::Register(register) => of_word(registers.get(*register)?)?,
            Place::Known(value) => of_word(*value)?,
            Place::Memory(register, offset) => {
                let at = registers.get(*register)?.checked_add_signed(*offset)?;
                process.read(at, long)?
            }
        });
    }
    Some(bytes)
}
