//! Finding the way through a program's debug information.

use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};
use std::io::{self, Read};

use flate2::read::ZlibDecoder;
use gimli::{
    AttributeValue, DebuggingInformationEntry, Dwarf, DwarfSections, EndianSlice, Expression,
    LittleEndian, Operation, Unit, UnitOffset, constants as dw,
};
use object::{CompressionFormat, Object, ObjectSection};

pub(super) type Bytes<'a> = EndianSlice<'a, LittleEndian>;
pub(super) type Entry<'a> = DebuggingInformationEntry<Bytes<'a>>;

/// How a language passes results.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::measured::native) enum Language {
    Rust,
    /// C and C++, after the System V conventions.
    C,
    Go,
}

/// An entry by its unit and its place there.
pub(super) type At = (usize, UnitOffset);

pub(super) struct Member<'a> {
    pub(super) name: &'a str,
    pub(super) of: At,
    pub(super) at: u64,
}

/// The parts of a program that hold its debug information, as they are once unpacked.
pub(super) struct Sections<'a>(DwarfSections<Cow<'a, [u8]>>);

impl<'a> Sections<'a> {
    pub(super) fn read(program: &'a [u8]) -> Option<Self> {
        let file = object::File::parse(program).ok()?;
        let section = |id: gimli::SectionId| -> Result<Cow<'a, [u8]>, io::Error> {
            let section = file.section_by_name(id.name());
            section.map_or_else(|| Ok(Cow::default()), |section| unpacked(&section))
        };
        Some(Self(DwarfSections::load(section).ok()?))
    }

    pub(super) fn dwarf(&self) -> Dwarf<Bytes<'_>> {
        self.0
            .borrow(|section| EndianSlice::new(section, LittleEndian))
    }
}

/// What a section holds. Go packs its debug information.
fn unpacked<'a>(section: &object::Section<'a, '_>) -> Result<Cow<'a, [u8]>, io::Error> {
    let packed = section.compressed_data().map_err(io::Error::other)?;
    match packed.format {
        CompressionFormat::None => Ok(Cow::Borrowed(packed.data)),
        CompressionFormat::Zlib => {
            let mut whole = Vec::new();
            let mut rest = ZlibDecoder::new(packed.data).take(packed.uncompressed_size);
            rest.read_to_end(&mut whole)?;
            Ok(Cow::Owned(whole))
        }
        CompressionFormat::Unknown | CompressionFormat::Zstandard | _ => {
            Err(io::ErrorKind::Unsupported.into())
        }
    }
}

/// The entries of a program.
pub(super) struct Entries<'a> {
    dwarf: Dwarf<Bytes<'a>>,
    units: Vec<Unit<Bytes<'a>>>,
}

impl<'a> Entries<'a> {
    pub(super) fn read(sections: &'a Sections<'_>) -> Option<Self> {
        let dwarf = sections.dwarf();
        let mut units = Vec::new();
        let mut headers = dwarf.units();
        while let Some(header) = headers.next().ok()? {
            units.push(dwarf.unit(header).ok()?);
        }
        Some(Self { dwarf, units })
    }

    /// The functions that start at the addresses.
    pub(super) fn starting(&self, starts: &BTreeSet<u64>) -> Option<BTreeMap<u64, At>> {
        let mut found = BTreeMap::new();
        for unit in 0..self.units.len() {
            if self.holds(unit, starts)? {
                self.add_starting(unit, starts, &mut found)?;
            }
        }
        Some(found)
    }

    fn add_starting(
        &self,
        unit: usize,
        starts: &BTreeSet<u64>,
        found: &mut BTreeMap<u64, At>,
    ) -> Option<()> {
        let mut entries = self.units.get(unit)?.entries();
        while let Some(entry) = entries.next_dfs().ok()? {
            if entry.tag() == dw::DW_TAG_subprogram
                && let Some(start) = self.start(unit, entry, starts)
            {
                found.insert(start, (unit, entry.offset()));
            }
        }
        Some(())
    }

    /// How to get to where something is when the program is at an address.
    pub(super) fn way(
        &self,
        unit: usize,
        entry: &Entry<'a>,
        address: u64,
    ) -> Option<Vec<Operation<Bytes<'a>>>> {
        let unit = self.units.get(unit)?;
        let place = entry.attr_value(dw::DW_AT_location)?;
        let expression = match place.exprloc_value() {
            Some(expression) => expression,
            None => self.listed(unit, place, address)?,
        };
        let mut operations = expression.operations(unit.encoding());
        let mut found = Vec::new();
        while let Some(operation) = operations.next().ok()? {
            found.push(operation);
        }
        Some(found)
    }

    fn listed(
        &self,
        unit: &Unit<Bytes<'a>>,
        list: AttributeValue<Bytes<'a>>,
        address: u64,
    ) -> Option<Expression<Bytes<'a>>> {
        let mut places = self.dwarf.attr_locations(unit, list).ok()??;
        loop {
            let place = places.next().ok()??;
            if (place.range.begin..place.range.end).contains(&address) {
                return Some(place.data);
            }
        }
    }

    fn holds(&self, unit: usize, starts: &BTreeSet<u64>) -> Option<bool> {
        let mut ranges = self.dwarf.unit_ranges(self.units.get(unit)?).ok()?;
        while let Some(range) = ranges.next().ok()? {
            if range.begin < range.end && starts.range(range.begin..range.end).next().is_some() {
                return Some(true);
            }
        }
        Some(false)
    }

    /// The one of the addresses that a function starts at. What rarely runs of it may be elsewhere.
    fn start(&self, unit: usize, entry: &Entry<'a>, starts: &BTreeSet<u64>) -> Option<u64> {
        let unit = self.units.get(unit)?;
        let mut parts = self.dwarf.die_ranges(unit, entry).ok()?;
        while let Some(part) = parts.next().ok()? {
            if part.begin < part.end && starts.contains(&part.begin) {
                return Some(part.begin);
            }
        }
        None
    }

    pub(super) fn entry(&self, at: At) -> Option<Entry<'a>> {
        self.units.get(at.0)?.entry(at.1).ok()
    }

    /// The entries right within one.
    pub(super) fn children(&self, at: At) -> Vec<Entry<'a>> {
        let mut children = Vec::new();
        let unit = self.units.get(at.0);
        let Some(mut entries) = unit.and_then(|unit| unit.entries_at_offset(at.1).ok()) else {
            return children;
        };
        let own = entries.next_dfs().ok().flatten().map(Entry::depth);
        while let (Some(own), Ok(Some(entry))) = (own, entries.next_dfs()) {
            if entry.depth() <= own {
                break;
            }
            if entry.depth() == own.saturating_add(1) {
                children.push(entry.clone());
            }
        }
        children
    }

    /// Whether a parameter is one of Go's results.
    pub(super) fn is_result(&self, at: At) -> bool {
        let entry = self.entry(at);
        let told = entry.and_then(|entry| entry.attr_value(dw::DW_AT_variable_parameter));
        told == Some(AttributeValue::Flag(true))
    }

    pub(super) fn text(
        &self,
        unit: usize,
        entry: &Entry<'a>,
        what: gimli::DwAt,
    ) -> Option<&'a str> {
        let value = entry.attr_value(what)?;
        let text = self.dwarf.attr_string(self.units.get(unit)?, value).ok()?;
        std::str::from_utf8(text.slice()).ok()
    }

    /// The entry that an attribute names.
    pub(super) fn named(&self, unit: usize, entry: &Entry<'a>, what: gimli::DwAt) -> Option<At> {
        let value = entry.attr_value(what)?;
        if let AttributeValue::UnitRef(at) = value {
            return Some((unit, at));
        }
        let AttributeValue::DebugInfoRef(at) = value else {
            return None;
        };
        let mut units = self.units.iter().enumerate();
        units.find_map(|(number, unit)| Some((number, at.to_unit_offset(&unit.header)?)))
    }

    /// The entry and those that it adds to: an instance of a function says what is its own, and
    /// refers to one that says the rest.
    pub(super) fn origins(&self, at: At) -> Vec<(At, Entry<'a>)> {
        let mut found: Vec<(At, Entry<'a>)> = Vec::new();
        let mut next = Some(at);
        while let Some(at) = next.filter(|_| found.len() < 4) {
            let Some(entry) = self.entry(at) else { break };
            next = self
                .named(at.0, &entry, dw::DW_AT_abstract_origin)
                .or_else(|| self.named(at.0, &entry, dw::DW_AT_specification));
            found.push((at, entry));
        }
        found
    }

    pub(super) fn language(&self, unit: usize) -> Option<Language> {
        let root = self.units.get(unit)?.header.root_offset();
        let language = self.entry((unit, root))?.attr_value(dw::DW_AT_language)?;
        let AttributeValue::Language(language) = language else {
            return None;
        };
        match language {
            dw::DW_LANG_Rust => Some(Language::Rust),
            dw::DW_LANG_Go => Some(Language::Go),
            dw::DW_LANG_C89
            | dw::DW_LANG_C
            | dw::DW_LANG_C99
            | dw::DW_LANG_C11
            | dw::DW_LANG_C17
            | dw::DW_LANG_C23
            | dw::DW_LANG_C_plus_plus
            | dw::DW_LANG_C_plus_plus_11
            | dw::DW_LANG_C_plus_plus_14
            | dw::DW_LANG_C_plus_plus_17
            | dw::DW_LANG_C_plus_plus_20
            | dw::DW_LANG_C_plus_plus_23 => Some(Language::C),
            _ => None,
        }
    }

    /// The names of what an entry is in, and its own.
    pub(super) fn path(&self, at: At) -> Option<Vec<&'a str>> {
        let mut path: Vec<(isize, &str)> = Vec::new();
        let mut entries = self.units.get(at.0)?.entries();
        while let Some(entry) = entries.next_dfs().ok()? {
            let depth = entry.depth();
            while path.last().is_some_and(|(held, _)| *held >= depth) {
                path.pop();
            }
            if entry.offset() == at.1 || entry.has_children() {
                let is_unit = entry.tag() == dw::DW_TAG_compile_unit;
                let name = self.text(at.0, entry, dw::DW_AT_name);
                path.push((depth, name.filter(|_| !is_unit).unwrap_or_default()));
            }
            if entry.offset() == at.1 {
                let names = path.into_iter().map(|(_, name)| name);
                return Some(names.filter(|name| !name.is_empty()).collect());
            }
        }
        None
    }

    pub(super) fn members(&self, at: At) -> Vec<Member<'a>> {
        let children = self.children(at);
        let children = children
            .iter()
            .filter(|entry| matches!(entry.tag(), dw::DW_TAG_member | dw::DW_TAG_inheritance));
        // Without a place it belongs to the type and not to each value.
        children
            .filter_map(|entry| {
                Some(Member {
                    name: self.text(at.0, entry, dw::DW_AT_name).unwrap_or_default(),
                    of: self.named(at.0, entry, dw::DW_AT_type)?,
                    at: number(entry, dw::DW_AT_data_member_location)?,
                })
            })
            .collect()
    }

    /// How far from its start a value has a member of the name, itself or in what it is made of.
    pub(super) fn find(&self, at: At, name: &str) -> Option<Member<'a>> {
        self.find_within(at, name, 8)
    }

    fn find_within(&self, at: At, name: &str, depth: u32) -> Option<Member<'a>> {
        let depth = depth.checked_sub(1)?;
        let mut members = self.members(at);
        for part in self.children(at) {
            if part.tag() == dw::DW_TAG_variant_part {
                for variant in self.children((at.0, part.offset())) {
                    members.extend(self.members((at.0, variant.offset())));
                }
            }
        }
        if let Some(found) = members.iter().position(|member| member.name == name) {
            return Some(members.swap_remove(found));
        }
        members.iter().find_map(|member| {
            let found = self.find_within(member.of, name, depth)?;
            let at = member.at.checked_add(found.at)?;
            Some(Member { at, ..found })
        })
    }

    /// What a type is given: the `T` of `Vec<T>`.
    pub(super) fn given(&self, at: At, name: &str) -> Option<At> {
        self.children(at).iter().find_map(|entry| {
            let is_it = entry.tag() == dw::DW_TAG_template_type_parameter
                && self.text(at.0, entry, dw::DW_AT_name) == Some(name);
            is_it.then(|| self.named(at.0, entry, dw::DW_AT_type))?
        })
    }
}

pub(super) fn number(entry: &Entry<'_>, what: gimli::DwAt) -> Option<u64> {
    entry.attr(what)?.udata_value()
}
