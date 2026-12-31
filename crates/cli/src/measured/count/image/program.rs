//! A program as it lies in memory: which code, data and names are at an address.

use std::collections::{BTreeMap, BTreeSet};

use iced_x86::{Decoder, DecoderOptions, Instruction, Mnemonic, OpKind};
use object::{
    Object, ObjectSection, ObjectSymbol, ObjectSymbolTable, RelocationFlags, SectionKind,
    SymbolKind, elf,
};

use super::aarch64;

/// The most bytes of data to look at for one address.
const MOST: usize = 1 << 20;

/// The bytes of an address.
const POINTER: usize = 8;

/// Supported native instruction set architectures.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Arch {
    X86_64,
    AArch64,
}

impl Arch {
    fn relative_reloc(self) -> u32 {
        match self {
            Self::X86_64 => elf::R_X86_64_RELATIVE,
            Self::AArch64 => elf::R_AARCH64_RELATIVE,
        }
    }
}

/// A program for x86-64 or `AArch64` with the names of its functions.
pub(super) struct Program {
    arch: Arch,
    sections: Vec<Section>,
    /// By where they start.
    functions: BTreeMap<u64, Function>,
    /// Where those of a name are. Several may have the same.
    named: BTreeMap<String, Vec<u64>>,
    /// The addresses written into the data once the program is loaded.
    pointers: BTreeMap<u64, u64>,
    /// Addresses that are filled in by name, from another file.
    imports: BTreeMap<u64, String>,
    /// Where the data that something points to starts.
    starts: BTreeSet<u64>,
    /// Where data with a name ends, by where it starts.
    ends: BTreeMap<u64, u64>,
}

struct Section {
    from: u64,
    to: u64,
    holds: Holds,
}

enum Holds {
    Code(Vec<u8>),
    Data(Vec<u8>),
    /// Nothing yet when the program starts.
    Zeros,
}

struct Function {
    name: String,
    to: u64,
}

/// Something that code or data points to, and how much of it is read.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) struct Target {
    at: u64,
    /// At most so many bytes.
    size: usize,
}

/// What is at an address.
pub(super) enum Thing<'a> {
    /// So far into the function of that name.
    Function(&'a str, u64),
    Data(Data<'a>),
    Zeros,
    /// Nothing, as past the end of data that is empty.
    Nothing,
}

/// Data without the addresses in it, which depend on where things lie.
pub(super) struct Data<'a> {
    pub(super) bytes: Vec<u8>,
    /// What is filled in by name, with how far into the data.
    pub(super) names: Vec<(u64, &'a str)>,
    /// What it points to, with how far into the data.
    pub(super) targets: Vec<(u64, Target)>,
}

/// An instruction without the distances in it, which depend on where things lie.
pub(super) struct Step {
    pub(super) bytes: Vec<u8>,
    pub(super) targets: Vec<Target>,
    pub(super) next: u64,
}

impl Target {
    /// How far into a range it is, if it is in there.
    pub(super) fn within(self, (from, to): (u64, u64)) -> Option<u64> {
        let into = self.at.checked_sub(from)?;
        (self.at < to).then_some(into)
    }
}

impl Program {
    /// None if it is no such program.
    pub(super) fn read(bytes: &[u8]) -> Option<Self> {
        let file = object::File::parse(bytes).ok()?;
        let arch = if file.architecture() == object::Architecture::X86_64 {
            Arch::X86_64
        } else if file.architecture() == object::Architecture::Aarch64 {
            Arch::AArch64
        } else {
            return None;
        };
        let mut program = Self {
            arch,
            sections: sections(&file)?,
            functions: BTreeMap::new(),
            named: BTreeMap::new(),
            pointers: BTreeMap::new(),
            imports: BTreeMap::new(),
            starts: BTreeSet::new(),
            ends: BTreeMap::new(),
        };
        for symbol in file.symbols().filter(ObjectSymbol::is_definition) {
            let (at, name) = (symbol.address(), symbol.name().ok()?.to_owned());
            let to = at.checked_add(symbol.size())?;
            if symbol.kind() != SymbolKind::Text {
                program.starts.insert(at);
                if to > at {
                    program.ends.insert(at, to);
                }
            } else if to > at {
                program.named.entry(name.clone()).or_default().push(at);
                program.functions.insert(at, Function { name, to });
            }
        }
        if program.functions.is_empty() {
            return None;
        }
        program.read_pointers(&file)?;
        program.read_starts();
        Some(program)
    }

    fn read_pointers(&mut self, file: &object::File<'_>) -> Option<()> {
        let names = file.dynamic_symbol_table();
        let relative = self.arch.relative_reloc();
        for (at, relocation) in file.dynamic_relocations().into_iter().flatten() {
            if let object::RelocationTarget::Symbol(index) = relocation.target() {
                let symbol = names.as_ref()?.symbol_by_index(index).ok()?;
                let name = format!("{}+{}", symbol.name().ok()?, relocation.addend());
                self.imports.insert(at, name);
            } else if matches!(
                relocation.flags(),
                RelocationFlags::Elf { r_type } if r_type == relative
            ) {
                let to = u64::try_from(relocation.addend()).ok()?;
                self.pointers.insert(at, to);
                self.starts.insert(to);
            }
        }
        Some(())
    }

    fn read_starts(&mut self) {
        let mut starts = Vec::new();
        for section in &self.sections {
            if let Holds::Code(bytes) = &section.holds {
                match self.arch {
                    Arch::X86_64 => {
                        let decoder =
                            Decoder::with_ip(64, bytes, section.from, DecoderOptions::NONE);
                        let reads = decoder
                            .into_iter()
                            .filter(Instruction::is_ip_rel_memory_operand);
                        starts.extend(reads.map(|it| it.ip_rel_memory_address()));
                    }
                    Arch::AArch64 => {
                        starts.extend(aarch64::data_starts(bytes, section.from, MOST));
                    }
                }
            }
        }
        self.starts.extend(starts);
    }

    /// The names of all the functions.
    pub(super) fn symbols(&self) -> impl Iterator<Item = &str> {
        self.named.keys().map(String::as_str)
    }

    /// Where the functions of a name are, each from its start to its end.
    pub(super) fn functions(&self, symbol: &str) -> impl Iterator<Item = (u64, u64)> {
        let starts = self.named.get(symbol).into_iter().flatten();
        starts.filter_map(|start| Some((*start, self.functions.get(start)?.to)))
    }

    fn code_slice(&self, at: u64) -> Option<&[u8]> {
        let (section, offset) = self.section(at)?;
        let Holds::Code(bytes) = &section.holds else {
            return None;
        };
        bytes.get(offset..)
    }

    fn instruction(&self, at: u64) -> Option<(&[u8], Decoder<'_>, Instruction)> {
        let bytes = self.code_slice(at)?;
        let mut decoder = Decoder::with_ip(64, bytes, at, DecoderOptions::NONE);
        let is = decoder.decode();
        let bytes = bytes.get(..is.len())?;
        (!is.is_invalid()).then_some((bytes, decoder, is))
    }

    /// The instruction at an address.
    pub(super) fn step(&self, at: u64) -> Option<Step> {
        match self.arch {
            Arch::X86_64 => self.step_x86_64(at),
            Arch::AArch64 => self.step_aarch64(at),
        }
    }

    fn step_aarch64(&self, at: u64) -> Option<Step> {
        let decoded = aarch64::step(self.code_slice(at)?, at, MOST)?;
        let targets = decoded
            .targets
            .into_iter()
            .map(|(target, size)| Target { at: target, size })
            .collect();
        Some(Step {
            bytes: decoded.bytes,
            targets,
            next: decoded.next,
        })
    }

    fn step_x86_64(&self, at: u64) -> Option<Step> {
        let (bytes, decoder, is) = self.instruction(at)?;
        let offsets = decoder.get_constant_offsets(&is);
        let mut bytes = bytes.to_vec();
        let mut targets = Vec::new();
        if is.is_ip_rel_memory_operand() {
            let distance = bytes.iter_mut().skip(offsets.displacement_offset());
            let distance = distance.take(offsets.displacement_size());
            distance.for_each(|byte| *byte = 0);
            targets.push(Target {
                at: is.ip_rel_memory_address(),
                // It only takes the address: what is read there is not told.
                size: match is.memory_size().size() {
                    0 => MOST,
                    size => size,
                },
            });
        }
        if matches!(
            is.op0_kind(),
            OpKind::NearBranch16 | OpKind::NearBranch32 | OpKind::NearBranch64
        ) {
            let distance = bytes.iter_mut().skip(offsets.immediate_offset());
            let distance = distance.take(offsets.immediate_size());
            distance.for_each(|byte| *byte = 0);
            targets.push(Target {
                at: is.near_branch_target(),
                size: MOST,
            });
        }
        Some(Step {
            bytes,
            targets,
            next: is.next_ip(),
        })
    }

    /// What is at an address. None if it cannot be told.
    pub(super) fn thing(&self, target: Target) -> Option<Thing<'_>> {
        if let Some((start, function)) = self.functions.range(..=target.at).next_back()
            && let Some(into) = target.within((*start, function.to))
        {
            return Some(Thing::Function(&function.name, into));
        }
        let Some((section, _)) = self.section(target.at) else {
            return Some(Thing::Nothing);
        };
        Some(match section.holds {
            Holds::Code(_) => Thing::Data(self.data(self.leads_to(target.at)?)?),
            Holds::Zeros => Thing::Zeros,
            Holds::Data(_) => Thing::Data(self.data(target)?),
        })
    }

    /// Where the code between the functions leads, which jumps to the address that is written
    /// there: to a function of another file.
    fn leads_to(&self, mut at: u64) -> Option<Target> {
        if self.arch == Arch::AArch64 {
            let got = aarch64::plt_target(self.code_slice(at)?, at)?;
            return Some(Target {
                at: got,
                size: POINTER,
            });
        }
        for _ in 0..3 {
            let (_, _, is) = self.instruction(at)?;
            if is.mnemonic() == Mnemonic::Jmp && is.is_ip_rel_memory_operand() {
                return Some(Target {
                    at: is.ip_rel_memory_address(),
                    size: POINTER,
                });
            }
            at = is.next_ip();
        }
        None
    }

    /// The bytes from an address up to where the next data starts. That may be too much, where
    /// nothing tells where data ends. Then code counts as changed when it did not, which costs a
    /// count but no truth.
    fn bytes(&self, target: Target) -> Option<&[u8]> {
        let (section, offset) = self.section(target.at)?;
        let Holds::Data(bytes) = &section.holds else {
            return None;
        };
        let next = self.starts.range(target.at.checked_add(1)?..).next();
        let end = self.ends.get(&target.at).or(next).unwrap_or(&section.to);
        let length = end.min(&section.to).checked_sub(target.at)?;
        let length = usize::try_from(length).ok()?.min(target.size);
        let bytes = bytes.get(offset..offset.checked_add(length)?)?;
        (length < MOST).then_some(bytes)
    }

    fn data(&self, target: Target) -> Option<Data<'_>> {
        let at = target.at;
        let mut bytes = self.bytes(target)?.to_vec();
        let range = at..at.checked_add(u64::try_from(bytes.len()).ok()?)?;
        let into = |place: &u64| place.checked_sub(at);
        let names = self.imports.range(range.clone());
        let names: Option<Vec<_>> = names
            .map(|(place, name)| Some((into(place)?, name.as_str())))
            .collect();
        let targets = self.pointers.range(range);
        let targets: Option<Vec<_>> = targets
            .map(|(place, to)| {
                let size = MOST;
                Some((into(place)?, Target { at: *to, size }))
            })
            .collect();
        let (names, targets) = (names?, targets?);
        if self.names_source(at, &bytes) {
            // Where in the file it is moves with each line put in above, and only a panic tells it.
            bytes.iter_mut().skip(16).take(8).for_each(|byte| *byte = 0);
        }
        let places = names.iter().map(|(place, _)| place);
        for place in places.chain(targets.iter().map(|(place, _)| place)) {
            let address = bytes.iter_mut().skip(usize::try_from(*place).ok()?);
            address.take(POINTER).for_each(|byte| *byte = 0);
        }
        Some(Data {
            bytes: without_filling(bytes),
            names,
            targets,
        })
    }

    /// Where a table of the distances from itself to places in a function leads, with the bytes
    /// after it. None if there is no such table at the address.
    pub(super) fn jumps(
        &self,
        target: Target,
        function: (u64, u64),
    ) -> Option<(Vec<u64>, Vec<u8>)> {
        let bytes = self.bytes(target)?;
        let (words, _) = bytes.as_chunks::<4>();
        let places = words.iter().map_while(|word| {
            let by = i64::from(i32::from_le_bytes(*word));
            let at = target.at.checked_add_signed(by)?;
            Target { at, size: 0 }.within(function)
        });
        let places: Vec<_> = places.collect();
        let rest = bytes.get(places.len().checked_mul(4)?..)?.to_vec();
        (!places.is_empty()).then(|| (places, without_filling(rest)))
    }

    /// Whether data starts with a place in the source, as Rust keeps it for a panic to tell: the
    /// address of the name of the file, the length of the name, the line and the column.
    fn names_source(&self, at: u64, bytes: &[u8]) -> bool {
        let name = || {
            let length = u64::from_le_bytes(*bytes.get(8..)?.first_chunk()?);
            let size = usize::try_from(length).ok()?;
            let at = *self.pointers.get(&at)?;
            self.bytes(Target { at, size })
        };
        bytes.len() >= 24 && name().is_some_and(|name| name.ends_with(b".rs"))
    }

    fn section(&self, at: u64) -> Option<(&Section, usize)> {
        let mut sections = self.sections.iter();
        let section = sections.find(|it| (it.from..it.to).contains(&at))?;
        let offset = usize::try_from(at.checked_sub(section.from)?).ok()?;
        Some((section, offset))
    }
}

/// Data without the zeros at its end, which may only fill up to where the next starts.
fn without_filling(mut bytes: Vec<u8>) -> Vec<u8> {
    let used = bytes.iter().rposition(|byte| *byte != 0);
    bytes.truncate(used.map_or(0, |last| last.saturating_add(1)));
    bytes
}

fn sections(file: &object::File<'_>) -> Option<Vec<Section>> {
    let mut sections = Vec::new();
    for section in file.sections().filter(|it| it.address() > 0) {
        let kind = section.kind();
        // What starts as zeros for each thread takes no room among the others.
        if kind == SectionKind::UninitializedTls {
            continue;
        }
        let holds = if kind == SectionKind::UninitializedData {
            Holds::Zeros
        } else {
            let bytes = section.data().ok()?.to_vec();
            if kind == SectionKind::Text {
                Holds::Code(bytes)
            } else {
                Holds::Data(bytes)
            }
        };
        sections.push(Section {
            from: section.address(),
            to: section.address().checked_add(section.size())?,
            holds,
        });
    }
    Some(sections)
}
