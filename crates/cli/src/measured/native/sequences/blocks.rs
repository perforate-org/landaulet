//! What a pointer points to where nothing says how much of it there is, as in C.

use super::{Finder, Place, Plain, Shape, TypeId};
use crate::measured::native::heap::{Fit, Lent};
use crate::measured::native::types::Field;
use crate::measured::native::value::number;

/// How a number is called that says how much there is room for, and not how much there is.
const ROOM: [&str; 2] = ["cap", "alloc"];

/// A number beside a pointer.
#[derive(Clone, Copy)]
pub(super) enum Beside {
    Count(u64),
    /// It is called so.
    Room(u64),
}

impl Finder<'_> {
    /// Looks into what starts at a place, one or many of a type.
    pub(super) fn block(
        &mut self,
        name: &str,
        of: TypeId,
        place: &Place,
        deep: usize,
    ) -> Option<()> {
        // What points back to where it was come from would go on for long.
        if !self.blocks.insert((place.at, of)) {
            return Some(());
        }
        match self.count(of, place.at)? {
            1 => self.within(name, of, place, deep),
            count => self.add(name, of, count, place, deep),
        }
    }

    /// The numbers in a struct, one of which may say how many there are of what another part points to.
    pub(super) fn numbers_of(&self, fields: &[Field], place: &Place) -> Vec<Beside> {
        let each = fields.iter().filter_map(|field| {
            let it = self.types.get(field.of)?;
            let is_number = matches!(it.shape, Shape::Plain(Plain::Signed | Plain::Unsigned));
            let name = field.name.to_lowercase();
            if !is_number || it.size > 8 {
                return None;
            }
            let bytes = self
                .process
                .read(place.at.checked_add(field.at)?, it.size)?;
            let number = number(&bytes, 0, it.size)?;
            Some(if ROOM.iter().any(|room| name.contains(room)) {
                Beside::Room(number)
            } else {
                Beside::Count(number)
            })
        });
        each.collect()
    }

    /// How many of a type there are at an address. None if nobody was lent anything there.
    pub(super) fn count(&self, of: TypeId, at: u64) -> Option<u64> {
        let lent = self.heap.lent(self.process, at)?;
        let size = self.types.size(of);
        let fit = lent.room.checked_div(size).filter(|fit| *fit > 0)?;
        if fit == 1 {
            return Some(1);
        }
        let told = self.told(lent, size, fit);
        let is_text = self.types.get(of)?.shape == Shape::Plain(Plain::Letter);
        let text = is_text.then(|| self.text(at, lent.room)).flatten();
        // A text ends where it says so itself at the latest.
        let found = match (told, text) {
            (Some(told), Some(text)) => Some(told.min(text)),
            (told, text) => told.or(text),
        };
        // The least that is lent is room for several small things.
        Some(found.unwrap_or(if lent.is_for(size, Fit::Exact) {
            1
        } else {
            fit
        }))
    }

    /// How many letters there are before the one that ends a text.
    fn text(&self, at: u64, room: u64) -> Option<u64> {
        let bytes = self.process.read(at, room)?;
        let end = bytes.iter().position(|byte| *byte == 0)?;
        u64::try_from(end).ok().filter(|end| *end > 0)
    }

    /// How many there are as a number beside the pointer says, or one that the driver was given: one
    /// that explains how much was lent, by itself, times another or with one more. Where that is how much
    /// there is room for, the largest number beside the pointer tells how much of it is taken.
    fn told(&self, lent: Lent, size: u64, fit: u64) -> Option<u64> {
        let (mut rooms, mut counts) = (Vec::new(), Vec::new());
        for beside in self.beside.iter().rev().flatten() {
            match beside {
                Beside::Count(number) => counts.push(*number),
                Beside::Room(number) => rooms.push(*number),
            }
        }
        let asked = self.sizes.iter().copied();
        let all: Vec<u64> = counts.iter().copied().chain(asked).collect();
        let by = |how: Fit| {
            let explains = |count: &u64| {
                let bytes = size.checked_mul(*count);
                *count > 0 && bytes.is_some_and(|it| lent.is_for(it, how))
            };
            let single = || all.iter().copied().filter(explains);
            let product = || {
                let pairs = all
                    .iter()
                    .flat_map(|a| all.iter().map(|b| a.checked_mul(*b)));
                pairs.flatten().find(explains)
            };
            let one_more = || all.iter().filter_map(|it| it.checked_add(1)).find(explains);
            let taken = || {
                let is_room = rooms.iter().any(explains);
                let fitting = counts.iter().copied().filter(|it| *it <= fit);
                fitting.max().filter(|_| is_room)
            };
            single()
                .find(|count| self.sizes.contains(count))
                .or_else(|| single().next())
                .or_else(product)
                .or_else(taken)
                .or_else(one_more)
        };
        Fit::BOTH.into_iter().find_map(by)
    }
}
