//! What a program's debug information says of its functions.

mod entries;
mod layout;
mod library;
mod lines;
mod taken;

use std::collections::BTreeSet;

use gimli::{Operation, constants as dw};

use super::types::{TypeId, Types};
pub(super) use entries::Language;
use entries::{At, Bytes, Entries, Sections};
use layout::Layouts;
pub(super) use lines::lines;
pub(crate) use lines::{By, Line};
pub(super) use taken::{Holds, Taken, taken};

/// Where a part of a value is when a function starts.
#[derive(Clone, Debug)]
pub(super) enum Place {
    Register(u16),
    /// In memory, so far from what a register holds.
    Memory(u16, i64),
    Known(u64),
}

impl Place {
    /// None if it takes more to tell.
    fn of(operation: &Operation<Bytes<'_>>) -> Option<Self> {
        if let Operation::Register { register } = operation {
            Some(Self::Register(register.0))
        } else if let Operation::RegisterOffset {
            register, offset, ..
        } = operation
        {
            Some(Self::Memory(register.0, *offset))
        } else if let Operation::UnsignedConstant { value } = operation {
            Some(Self::Known(*value))
        } else if let Operation::SignedConstant { value } = operation {
            Some(Self::Known(value.cast_unsigned()))
        } else {
            None
        }
    }
}

/// A part of a value: how many bytes, if not all.
pub(super) type Piece = (Option<u64>, Place);

pub(super) struct Parameter {
    pub(super) name: String,
    pub(super) of: TypeId,
    /// None if it is nowhere: the function does not need it.
    pub(super) pieces: Option<Vec<Piece>>,
}

pub(super) struct Function {
    pub(super) name: String,
    pub(super) start: u64,
    pub(super) language: Language,
    pub(super) parameters: Vec<Parameter>,
    /// None if it returns nothing.
    pub(super) result: Option<TypeId>,
}

/// What was found of the functions asked for.
#[derive(Default)]
pub(super) struct Told {
    pub(super) functions: Vec<Function>,
    pub(super) types: Types,
}

/// Which functions to tell of.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Whose {
    /// But for those of the standard library and of landaulet's driver.
    Own,
    /// Those of the driver too.
    Driver,
}

struct Reader<'a> {
    whose: Whose,
    entries: &'a Entries<'a>,
    layouts: Layouts<'a>,
}

/// The functions that start at the addresses. None if the program does not say.
pub(super) fn read(program: &[u8], starts: &BTreeSet<u64>, whose: Whose) -> Option<Told> {
    let sections = Sections::read(program)?;
    let entries = Entries::read(&sections)?;
    let mut reader = Reader {
        whose,
        entries: &entries,
        layouts: Layouts::new(&entries),
    };
    let found = entries.starting(starts)?.into_iter();
    let functions = found.filter_map(|(start, at)| reader.function(start, at));
    Some(Told {
        functions: functions.collect(),
        types: reader.layouts.into_types(),
    })
}

impl Reader<'_> {
    fn function(&mut self, start: u64, at: At) -> Option<Function> {
        let origins = self.entries.origins(at);
        let (declared, _) = origins.last()?;
        let path = self.entries.path(*declared)?;
        let language = self.entries.language(at.0)?;
        if self.whose == Whose::Own && library::is_library(language, &path) {
            return None;
        }
        let words = path
            .iter()
            .filter(|it| !it.starts_with('{') || it.starts_with("{closure"));
        let name = words.copied().collect::<Vec<_>>().join("::");
        let children = self.entries.children(at);
        let (results, parameters): (Vec<_>, Vec<_>) = children
            .iter()
            .filter(|entry| entry.tag() == dw::DW_TAG_formal_parameter)
            .map(|entry| (at.0, entry.offset()))
            .partition(|at| self.entries.is_result(*at));
        let parameters = parameters.into_iter().map(|it| self.parameter(start, it));
        let parameters = parameters.collect::<Option<_>>()?;
        let result = origins
            .iter()
            .find_map(|(at, entry)| self.entries.named(at.0, entry, dw::DW_AT_type))
            .map(|of| self.layouts.type_of(of));
        let result = match (language, results.is_empty()) {
            (Language::Go, false) => Some(self.all_of(&results)?),
            _ => result,
        };
        Some(Function {
            name,
            start,
            language,
            parameters,
            result,
        })
    }

    /// The type of the results, which Go tells of as it does of parameters.
    fn all_of(&mut self, results: &[At]) -> Option<TypeId> {
        let types = results.iter().map(|at| {
            let entry = self.entries.entry(*at)?;
            let of = self.entries.named(at.0, &entry, dw::DW_AT_type)?;
            Some(self.layouts.type_of(of))
        });
        let types = types.collect::<Option<Vec<_>>>()?;
        Some(self.layouts.all_of(&types))
    }

    fn parameter(&mut self, start: u64, at: At) -> Option<Parameter> {
        let origins = self.entries.origins(at);
        let name = origins
            .iter()
            .find_map(|(at, entry)| self.entries.text(at.0, entry, dw::DW_AT_name));
        let of = origins
            .iter()
            .find_map(|(at, entry)| self.entries.named(at.0, entry, dw::DW_AT_type))?;
        let way = self.entries.entry(at);
        let way = way.and_then(|entry| self.entries.way(at.0, &entry, start));
        Some(Parameter {
            name: name.unwrap_or("_").to_owned(),
            of: self.layouts.type_of(of),
            pieces: way.and_then(|way| pieces(&way)),
        })
    }
}

/// Where a value is, given the way there. None if it takes more to tell.
fn pieces(way: &[Operation<Bytes<'_>>]) -> Option<Vec<Piece>> {
    let mut pieces = Vec::new();
    let mut last = None;
    for operation in way {
        if let Operation::Piece { size_in_bits, .. } = operation {
            pieces.push((Some(size_in_bits / 8), last.take()?));
        } else if matches!(operation, Operation::StackValue) {
            last = last.filter(|place| matches!(place, Place::Known(_)));
            last.as_ref()?;
        } else {
            last = Some(Place::of(operation)?);
        }
    }
    pieces.extend(last.map(|place| (None, place)));
    (!pieces.is_empty()).then_some(pieces)
}
