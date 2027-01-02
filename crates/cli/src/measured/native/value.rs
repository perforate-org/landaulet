//! What a value holds, whatever it takes to get there.

use super::process::{MOST, Process};
use super::types::{DEEPEST, Field, Shape, Tree, Type, TypeId, Types};

/// The most keys that a node of Rust's B-tree holds.
const KEYS: u64 = 11;

/// The number of up to 8 bytes within some.
pub(super) fn number(bytes: &[u8], at: u64, size: u64) -> Option<u64> {
    let mut held = [0; 8];
    let part = part(bytes, at, size)?;
    held.get_mut(..part.len())?.copy_from_slice(part);
    Some(u64::from_le_bytes(held))
}

fn part(bytes: &[u8], at: u64, size: u64) -> Option<&[u8]> {
    let from = usize::try_from(at).ok()?;
    let to = from.checked_add(usize::try_from(size).ok()?)?;
    bytes.get(from..to)
}

/// Whether all that a value holds was seen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Seen {
    All,
    /// It has an address, and what is there was not looked at.
    Partly,
}

/// What a value holds.
pub(super) struct Held {
    /// The bytes of what it holds.
    pub(super) bytes: Vec<u8>,
    /// How many there are of each part of which there may be more or fewer. With the bytes, the same
    /// for values that hold the same.
    pub(super) counts: Vec<u8>,
    pub(super) seen: Seen,
    /// How many numbers.
    pub(super) elements: u64,
}

/// Collects what a value holds, the same for values that hold the same.
pub(super) struct Contents<'a> {
    types: &'a Types,
    process: &'a Process,
    held: Vec<u8>,
    counts: Vec<u8>,
    seen: Seen,
    elements: u64,
    depth: usize,
}

impl<'a> Contents<'a> {
    /// None if some of it cannot be read, or it is too much. `bytes` are those of the value itself.
    pub(super) fn of(
        types: &'a Types,
        process: &'a Process,
        id: TypeId,
        bytes: &[u8],
    ) -> Option<Held> {
        let mut contents = Self {
            types,
            process,
            held: Vec::new(),
            counts: Vec::new(),
            seen: Seen::All,
            elements: 0,
            depth: 0,
        };
        contents.add(id, bytes)?;
        Some(Held {
            bytes: contents.held,
            counts: contents.counts,
            seen: contents.seen,
            elements: contents.elements,
        })
    }

    fn add(&mut self, id: TypeId, bytes: &[u8]) -> Option<()> {
        self.depth = self.depth.checked_add(1).filter(|it| *it <= DEEPEST)?;
        let types = self.types;
        self.add_type(types.get(id)?, bytes)?;
        self.depth = self.depth.saturating_sub(1);
        (self.held.len().saturating_add(self.counts.len()) <= MOST).then_some(())
    }

    fn add_type(&mut self, it: &Type, bytes: &[u8]) -> Option<()> {
        match &it.shape {
            Shape::Plain(_) => {
                self.elements = self.elements.saturating_add(1);
                self.held.extend(part(bytes, 0, it.size)?);
            }
            Shape::Address | Shape::Block(_) => {
                self.seen = Seen::Partly;
                self.held.extend(part(bytes, 0, it.size)?);
            }
            Shape::Reference(to) => {
                let held = self
                    .process
                    .read(number(bytes, 0, 8)?, self.types.size(*to))?;
                self.add(*to, &held)?;
            }
            Shape::Pointer(to) => {
                let at = number(bytes, 0, 8)?;
                self.held.push(u8::from(at != 0));
                if at != 0 {
                    let held = self.process.read(at, self.types.size(*to))?;
                    self.add(*to, &held)?;
                }
            }
            Shape::Sequence {
                pointer,
                length,
                of,
            } => {
                let count = number(bytes, *length, 8)?;
                let held = self.many(number(bytes, *pointer, 8)?, *of, count)?;
                self.add_all(*of, count, &held)?;
            }
            Shape::Span { start, end, of } => {
                let (start, end) = (number(bytes, *start, 8)?, number(bytes, *end, 8)?);
                let count = end.checked_sub(start)?.checked_div(self.types.size(*of))?;
                let held = self.many(start, *of, count)?;
                self.add_all(*of, count, &held)?;
            }
            Shape::Array { of, count } => self.add_each(*of, *count, bytes)?,
            Shape::Struct(fields) => self.add_fields(fields, bytes)?,
            Shape::Variants {
                tag,
                tag_size,
                variants,
            } => {
                let told = number(bytes, *tag, *tag_size)?;
                self.add_variant(told, variants, bytes)?;
            }
            Shape::Ring {
                pointer,
                length,
                head,
                capacity,
                of,
            } => {
                let at = |field: &u64| number(bytes, *field, 8);
                let ring = (at(pointer)?, at(head)?, at(capacity)?);
                self.add_ring(ring, at(length)?, *of)?;
            }
            Shape::Table { control, mask, of } => {
                self.add_table(number(bytes, *control, 8)?, number(bytes, *mask, 8)?, *of)?;
            }
            Shape::Tree(tree) => self.add_tree(tree, bytes)?,
            Shape::Unreadable if it.size == 0 => {}
            Shape::Unreadable => return None,
        }
        Some(())
    }

    /// The bytes of as many of a type in a row.
    fn many(&self, at: u64, of: TypeId, count: u64) -> Option<Vec<u8>> {
        self.process
            .read(at, self.types.size(of).checked_mul(count)?)
    }

    /// Those of a sequence, which may also be shorter or longer.
    fn add_all(&mut self, of: TypeId, count: u64, bytes: &[u8]) -> Option<()> {
        self.counts.extend(count.to_le_bytes());
        self.add_each(of, count, bytes)
    }

    fn add_each(&mut self, of: TypeId, count: u64, bytes: &[u8]) -> Option<()> {
        let size = self.types.size(of);
        if matches!(self.types.get(of)?.shape, Shape::Plain(_)) {
            self.elements = self.elements.saturating_add(count);
            self.held.extend(part(bytes, 0, size.checked_mul(count)?)?);
            return Some(());
        }
        if size == 0 {
            return Some(());
        }
        (0..count).try_for_each(|at| self.add(of, part(bytes, at.checked_mul(size)?, size)?))
    }

    fn add_fields(&mut self, fields: &[Field], bytes: &[u8]) -> Option<()> {
        fields.iter().try_for_each(|field| {
            let size = self.types.size(field.of);
            self.add(field.of, part(bytes, field.at, size)?)
        })
    }

    fn add_variant(
        &mut self,
        told: u64,
        variants: &[(Option<u64>, Vec<Field>)],
        bytes: &[u8],
    ) -> Option<()> {
        let is_told = |(number, _): &&(Option<u64>, _)| *number == Some(told);
        let other = |(number, _): &&(Option<u64>, _)| number.is_none();
        let variant = variants
            .iter()
            .find(is_told)
            .or_else(|| variants.iter().find(other))?;
        // The number of the one that has none is part of what it holds.
        self.held.push(u8::from(variant.0.is_some()));
        self.held
            .extend(variant.0.unwrap_or_default().to_le_bytes());
        self.add_fields(&variant.1, bytes)
    }

    fn add_ring(&mut self, ring: (u64, u64, u64), count: u64, of: TypeId) -> Option<()> {
        let (pointer, head, capacity) = ring;
        // It goes on at the start for the rest.
        let first = count.min(capacity.checked_sub(head)?);
        let from = pointer.checked_add(head.checked_mul(self.types.size(of))?)?;
        let mut bytes = self.many(from, of, first)?;
        bytes.extend(self.many(pointer, of, count.checked_sub(first)?)?);
        self.add_all(of, count, &bytes)
    }

    fn add_table(&mut self, control: u64, mask: u64, of: TypeId) -> Option<()> {
        let size = self.types.size(of);
        let taken = self.process.read(control, mask.checked_add(1)?)?;
        let mut entries = Vec::new();
        for (control_at, _) in (1..).zip(&taken).filter(|(_, it)| **it < 0x80) {
            // The entries lie before the control bytes, the first nearest.
            let at = control.checked_sub(size.checked_mul(control_at)?)?;
            entries.push(self.apart(of, &self.process.read(at, size)?)?);
        }
        self.add_unordered(entries)
    }

    /// What a part holds, by itself.
    fn apart(&mut self, of: TypeId, bytes: &[u8]) -> Option<Vec<u8>> {
        let before = (
            std::mem::take(&mut self.held),
            std::mem::take(&mut self.counts),
        );
        self.add(of, bytes)?;
        let (mut held, counts) = (
            std::mem::replace(&mut self.held, before.0),
            std::mem::replace(&mut self.counts, before.1),
        );
        held.extend(counts);
        Some(held)
    }

    fn add_unordered(&mut self, mut entries: Vec<Vec<u8>>) -> Option<()> {
        entries.sort_unstable();
        self.counts
            .extend(u64::try_from(entries.len()).ok()?.to_le_bytes());
        self.held.extend(entries.concat());
        Some(())
    }

    fn add_tree(&mut self, tree: &Tree, bytes: &[u8]) -> Option<()> {
        let length = number(bytes, tree.length, 8)?;
        self.counts.extend(length.to_le_bytes());
        if length == 0 {
            return Some(());
        }
        let node = number(bytes, tree.node, 8)?;
        self.add_node(tree, node, number(bytes, tree.height, 8)?)
    }

    fn add_node(&mut self, tree: &Tree, at: u64, height: u64) -> Option<()> {
        let node = self.process.read(at, tree.node_size)?;
        let count = number(&node, tree.count, 2).filter(|count| *count <= KEYS)?;
        for entry in 0..count {
            self.add_below(tree, at, height, entry)?;
            for (from, of) in [(tree.keys, tree.key), (tree.values, tree.value)] {
                let size = self.types.size(of);
                let from = from.checked_add(size.checked_mul(entry)?)?;
                self.add(of, part(&node, from, size)?)?;
            }
        }
        self.add_below(tree, at, height, count)
    }

    /// The node before an entry, if there are any below.
    fn add_below(&mut self, tree: &Tree, at: u64, height: u64, entry: u64) -> Option<()> {
        let Some(height) = height.checked_sub(1) else {
            return Some(());
        };
        let edge = at
            .checked_add(tree.node_size)?
            .checked_add(entry.checked_mul(8)?)?;
        self.depth = self.depth.checked_add(1).filter(|it| *it <= DEEPEST)?;
        self.add_node(tree, self.process.word(edge)?, height)?;
        self.depth = self.depth.saturating_sub(1);
        Some(())
    }
}
