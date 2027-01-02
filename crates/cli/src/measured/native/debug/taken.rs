//! What the functions of a program take a pointer to nothing in particular for, as `state_t *state = of;`
//! in C does.

use std::collections::BTreeSet;

use gimli::constants as dw;

use super::entries::{At, Entries, Sections};
use super::layout::Layouts;
use super::pieces;
use super::{Place, TypeId, Types};
use crate::measured::native::registers::RDI;

/// How many bytes the instructions take that a function may start with.
const START: u64 = 16;

/// Whether a variable holds what its function is given first.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(in crate::measured::native) enum Holds {
    Given,
    Other,
}

/// What a variable points to.
pub(in crate::measured::native) struct Taken {
    /// The function that has it, by where that starts.
    pub(in crate::measured::native) by: u64,
    pub(in crate::measured::native) of: TypeId,
    pub(in crate::measured::native) holds: Holds,
}

/// What each variable of the functions that start at the addresses points to.
pub(in crate::measured::native) fn taken(
    program: &[u8],
    starts: &BTreeSet<u64>,
) -> Option<(Vec<Taken>, Types)> {
    let sections = Sections::read(program)?;
    let entries = Entries::read(&sections)?;
    let mut layouts = Layouts::new(&entries);
    let mut found = Vec::new();
    for (start, function) in entries.starting(starts)? {
        let mut within = vec![function];
        while let Some(at) = within.pop() {
            found.extend(one(&entries, &mut layouts, start, at));
            let parts = entries.children(at);
            // What comes first is looked at first.
            within.extend(parts.iter().rev().map(|part| (at.0, part.offset())));
        }
    }
    Some((found, layouts.into_types()))
}

/// None if it is no variable, or points to nothing in particular.
fn one(entries: &Entries<'_>, layouts: &mut Layouts<'_>, by: u64, at: At) -> Option<Taken> {
    let entry = entries.entry(at)?;
    if !matches!(
        entry.tag(),
        dw::DW_TAG_variable | dw::DW_TAG_formal_parameter
    ) {
        return None;
    }
    let origins = entries.origins(at);
    let mut origins = origins.iter();
    let of = origins.find_map(|(at, entry)| entries.named(at.0, entry, dw::DW_AT_type))?;
    let of = layouts.led_to(of)?;
    // Until the first instructions have run it may be said to be nowhere.
    let mut ways =
        (by..by.saturating_add(START)).filter_map(|place| entries.way(at.0, &entry, place));
    let places = ways.next().and_then(|way| pieces(&way)).unwrap_or_default();
    let holds = match places.as_slice() {
        [(None, Place::Register(RDI))] => Holds::Given,
        _ => Holds::Other,
    };
    Some(Taken { by, of, holds })
}
