//! The sequences in the memory of a program, and what to write there to have others.

mod blocks;
mod numbers;
mod values;

use std::collections::{BTreeSet, HashSet};

use super::heap::Heap;
use super::process::{MOST, Process};
use super::types::{DEEPEST, Plain, Shape, TypeId, Types};
use super::value::number;
use blocks::Beside;
pub(crate) use numbers::Domain;
use numbers::halves;
use values::order_of;

/// What to look for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Sought {
    /// What can be rearranged: several elements, each of them as a whole too.
    Sequences,
    /// Every number, also one that stands alone.
    Numbers,
}

impl Sought {
    /// The fewest elements that something has, and the most of such to tell of.
    const fn limits(self) -> (u64, usize) {
        match self {
            Self::Sequences => (2, 6),
            Self::Numbers => (1, 64),
        }
    }
}

/// A sequence of numbers, of letters, or of anything else that has an order.
pub(crate) struct Sequence {
    pub(crate) name: String,
    /// Where it starts.
    at: u64,
    /// How to get there from the start of the input.
    path: Vec<u64>,
    every: u64,
    size: u64,
    /// None if they are more than a number.
    plain: Option<Plain>,
    elements: Vec<Element>,
    owns: Owns,
}

struct Element {
    /// By which it comes before or after others.
    order: Vec<i128>,
    bytes: Vec<u8>,
}

/// Whether the elements point to something, which only one of them may own.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Owns {
    Nothing,
    Something,
}

/// Where in memory something is, and how to get there from the start of the input.
#[derive(Clone)]
struct Place {
    at: u64,
    path: Vec<u64>,
}

pub(super) struct Finder<'a> {
    types: &'a Types,
    process: &'a Process,
    sought: Sought,
    /// Where those found start: what two point to is one.
    starts: BTreeSet<u64>,
    found: Vec<Sequence>,
    heap: Heap,
    /// The sizes that the driver was given.
    sizes: &'a [u64],
    /// The numbers in each struct that it is in, the innermost last.
    beside: Vec<Vec<Beside>>,
    /// What was looked at that a pointer with no length points to.
    blocks: HashSet<(u64, TypeId)>,
}

/// Where to start looking.
#[derive(Clone, Copy)]
pub(super) struct Start {
    pub(super) of: TypeId,
    pub(super) at: u64,
    pub(super) count: Count,
}

/// How many there are where something starts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Count {
    One,
    /// There may be more, if more was lent there.
    Open,
}

impl Place {
    fn on(&self, by: u64) -> Option<Self> {
        let mut path = self.path.clone();
        let last = path.last_mut()?;
        *last = last.checked_add(by)?;
        let at = self.at.checked_add(by)?;
        Some(Self { at, path })
    }

    /// Where a pointer that is so many bytes on points.
    fn to(&self, by: u64, process: &Process) -> Option<Self> {
        let Self { at, mut path } = self.on(by)?;
        path.push(0);
        let at = process.word(at).filter(|at| *at != 0)?;
        Some(Self { at, path })
    }
}

impl<'a> Finder<'a> {
    /// The sequences in a value of a type, or in several, given the sizes that the driver was.
    pub(super) fn all(
        types: &'a Types,
        process: &'a Process,
        sought: Sought,
        sizes: &'a [u64],
        Start { of, at, count }: Start,
    ) -> Vec<Sequence> {
        let mut finder = Self {
            types,
            process,
            sought,
            starts: BTreeSet::new(),
            found: Vec::new(),
            heap: Heap::of(process),
            sizes,
            beside: Vec::new(),
            blocks: HashSet::new(),
        };
        let place = Place { at, path: vec![0] };
        let is_lent = count == Count::Open && finder.count(of, at).is_some();
        // What cannot be read has none.
        _ = if is_lent {
            finder.block("input", of, &place, DEEPEST)
        } else {
            finder.within("input", of, &place, DEEPEST)
        };
        finder.found.truncate(sought.limits().1);
        finder.found
    }

    fn within(&mut self, name: &str, of: TypeId, place: &Place, deep: usize) -> Option<()> {
        let deep = deep.checked_sub(1)?;
        let word = |by: u64| self.process.word(place.at.checked_add(by)?);
        match &self.types.get(of)?.shape {
            Shape::Struct(fields) => {
                self.beside.push(self.numbers_of(fields, place));
                for field in fields {
                    if let (Some(name), Some(place)) =
                        (named(name, &field.name), place.on(field.at))
                    {
                        _ = self.within(&name, field.of, &place, deep);
                    }
                }
                self.beside.pop();
            }
            Shape::Block(to) => self.block(name, *to, &place.to(0, self.process)?, deep)?,
            Shape::Reference(to) | Shape::Pointer(to) => {
                self.within(name, *to, &place.to(0, self.process)?, deep)?;
            }
            Shape::Sequence {
                pointer,
                length,
                of,
            } => {
                let count = word(*length)?;
                self.add(name, *of, count, &place.to(*pointer, self.process)?, deep)?;
            }
            Shape::Span { start, end, of } => {
                let long = word(*end)?.checked_sub(word(*start)?)?;
                let count = long.checked_div(self.types.size(*of))?;
                self.add(name, *of, count, &place.to(*start, self.process)?, deep)?;
            }
            Shape::Ring {
                pointer,
                length,
                head,
                capacity,
                of,
            } => {
                let (count, head) = (word(*length)?, word(*head)?);
                // One that goes on at the start is in two pieces.
                if head.checked_add(count)? <= word(*capacity)? {
                    let start = head.checked_mul(self.types.size(*of))?;
                    let place = place.to(*pointer, self.process)?.on(start)?;
                    self.add(name, *of, count, &place, deep)?;
                }
            }
            Shape::Array { of, count } => self.add(name, *of, *count, place, deep)?,
            Shape::Plain(_) if self.sought == Sought::Numbers => {
                self.add(name, of, 1, place, deep)?;
            }
            Shape::Plain(_)
            | Shape::Address
            | Shape::Table { .. }
            | Shape::Tree(_)
            | Shape::Variants { .. }
            | Shape::Unreadable => {}
        }
        Some(())
    }

    /// Adds the sequence, and one for each number that all of its elements have.
    fn add(
        &mut self,
        name: &str,
        of: TypeId,
        count: u64,
        place: &Place,
        deep: usize,
    ) -> Option<()> {
        let (of, count) = match self.sought {
            Sought::Sequences => (of, count),
            Sought::Numbers => self.joined(of, count)?,
        };
        let every = self.types.size(of);
        let long = every.checked_mul(count)?;
        if count < self.sought.limits().0 || every == 0 || !self.starts.insert(place.at) {
            return Some(());
        }
        if usize::try_from(long).ok()? > MOST {
            return None;
        }
        let bytes = self.process.read(place.at, long)?;
        let all: Vec<_> = bytes.chunks(usize::try_from(every).ok()?).collect();
        let mut columns = Vec::new();
        let owns = self.columns(name, of, 0, &mut columns);
        if self.sought == Sought::Numbers && owns == Owns::Something {
            return self.each(name, of, count, place, deep);
        }
        // A number in a type of its own is just that.
        let is_number = matches!(columns.as_slice(), [(_, 0, _, size)] if *size == every);
        if !is_number && self.sought == Sought::Sequences {
            let whole = self.whole(name, of, &all, place, owns);
            self.found.extend(whole);
        }
        for (column, at, plain, size) in columns {
            let elements = all.iter().map(|bytes| {
                let from = usize::try_from(at).ok()?;
                let to = from.checked_add(usize::try_from(size).ok()?)?;
                let bytes = bytes.get(from..to)?;
                Some(Element {
                    order: vec![order_of(plain, bytes)?],
                    bytes: bytes.to_vec(),
                })
            });
            let place = place.on(at)?;
            self.found.push(Sequence {
                name: if is_number { name.to_owned() } else { column },
                at: place.at,
                path: place.path,
                every,
                size,
                plain: Some(plain),
                elements: elements.collect::<Option<_>>()?,
                owns: Owns::Nothing,
            });
        }
        Some(())
    }

    /// The elements as a whole. None if they have no order.
    fn whole(
        &self,
        name: &str,
        of: TypeId,
        all: &[&[u8]],
        place: &Place,
        owns: Owns,
    ) -> Option<Sequence> {
        let elements = all.iter().map(|bytes| {
            let mut order = Vec::new();
            self.order(of, bytes, &mut order, DEEPEST)?;
            Some(Element {
                order,
                bytes: bytes.to_vec(),
            })
        });
        let size = self.types.size(of);
        Some(Sequence {
            name: name.to_owned(),
            at: place.at,
            path: place.path.clone(),
            every: size,
            size,
            plain: None,
            elements: elements.collect::<Option<_>>()?,
            owns,
        })
    }

    /// The numbers right within an element, each with its name, its place and its size.
    fn columns(
        &self,
        name: &str,
        of: TypeId,
        from: u64,
        found: &mut Vec<(String, u64, Plain, u64)>,
    ) -> Owns {
        let Some(it) = self.types.get(of) else {
            return Owns::Something;
        };
        match &it.shape {
            Shape::Plain(_) | Shape::Unreadable if it.size == 0 => Owns::Nothing,
            Shape::Plain(Plain::Unsigned | Plain::Signed)
                if it.size == 16 && self.sought == Sought::Numbers =>
            {
                found.extend(halves(name, from));
                Owns::Nothing
            }
            Shape::Plain(plain) => {
                found.push((name.to_owned(), from, *plain, it.size));
                Owns::Nothing
            }
            Shape::Struct(fields) => {
                let mut owns = Owns::Nothing;
                for field in fields {
                    let at = from.saturating_add(field.at);
                    let name = named(name, &field.name);
                    let inner = name.map(|name| self.columns(&name, field.of, at, found));
                    if inner.is_none_or(|it| it == Owns::Something) {
                        owns = Owns::Something;
                    }
                }
                owns
            }
            // For each of its numbers by itself, elements are to be looked into one by one.
            Shape::Array { .. } if self.sought == Sought::Numbers => Owns::Something,
            // So few are a point or the like.
            Shape::Array { of, count } if *count <= SIDES => {
                let size = self.types.size(*of);
                let each = (0..*count).map(|at| {
                    let from = from.saturating_add(at.saturating_mul(size));
                    self.columns(&format!("{name}.{at}"), *of, from, found)
                });
                // Of each, so that all are found.
                let owns: Vec<_> = each.collect();
                let first = owns.first().copied();
                first.unwrap_or(Owns::Nothing)
            }
            Shape::Array { of, .. } => self.columns(name, *of, from, &mut Vec::new()),
            Shape::Address
            | Shape::Block(_)
            | Shape::Reference(_)
            | Shape::Pointer(_)
            | Shape::Sequence { .. }
            | Shape::Span { .. }
            | Shape::Ring { .. }
            | Shape::Table { .. }
            | Shape::Tree(_)
            | Shape::Variants { .. }
            | Shape::Unreadable => Owns::Something,
        }
    }

    /// Adds what an element is compared by: its numbers one after the other. What has no order is
    /// left out.
    fn order(&self, of: TypeId, bytes: &[u8], found: &mut Vec<i128>, deep: usize) -> Option<()> {
        let deep = deep.checked_sub(1)?;
        let it = self.types.get(of)?;
        let mut each = |of: TypeId, bytes: &[u8]| {
            let size = usize::try_from(self.types.size(of)).ok()?.max(1);
            let mut all = bytes.chunks(size);
            all.try_for_each(|bytes| self.order(of, bytes, found, deep))
        };
        match &it.shape {
            Shape::Plain(_) if it.size == 0 => {}
            Shape::Plain(plain) => found.push(order_of(*plain, bytes)?),
            Shape::Struct(fields) => {
                for field in fields {
                    let from = usize::try_from(field.at).ok()?;
                    let to = from.checked_add(usize::try_from(self.types.size(field.of)).ok()?)?;
                    self.order(field.of, bytes.get(from..to)?, found, deep)?;
                }
            }
            Shape::Array { of, .. } => each(*of, bytes)?,
            Shape::Reference(to) => {
                let at = number(bytes, 0, 8)?;
                each(*to, &self.process.read(at, self.types.size(*to))?)?;
            }
            Shape::Sequence {
                pointer,
                length,
                of,
            } => {
                let long = number(bytes, *length, 8)?.checked_mul(self.types.size(*of))?;
                each(*of, &self.process.read(number(bytes, *pointer, 8)?, long)?)?;
            }
            Shape::Block(to) => {
                let at = number(bytes, 0, 8)?;
                let size = self.types.size(*to);
                let count = self.count(*to, at).unwrap_or_default();
                let held = self.process.read(at, size.checked_mul(count)?)?;
                // Of what this points to in turn, only what is near: it may lead back here.
                let mut each = held.chunks(usize::try_from(size).ok()?.max(1));
                _ = each.try_for_each(|bytes| self.order(*to, bytes, found, deep.min(NEAR)));
            }
            Shape::Address
            | Shape::Pointer(_)
            | Shape::Span { .. }
            | Shape::Ring { .. }
            | Shape::Table { .. }
            | Shape::Tree(_)
            | Shape::Variants { .. }
            | Shape::Unreadable => {}
        }
        Some(())
    }
}

/// The most elements of an array in an element to rearrange each by itself.
const SIDES: u64 = 3;
/// How far to follow pointers to compare elements by what is there: to the numbers in a struct.
const NEAR: usize = 3;
/// What C++'s standard library calls its own parts starts so.
const RESERVED: &str = "_M_";
/// Those of them that hold what a program put there, and nothing else.
const HOLDERS: [&str; 3] = ["_M_elems", "_M_ptr", "_M_i"];

/// The name of a part. A tuple has numbers for them. None for what keeps a container together, which
/// is not to be changed.
fn named(of: &str, part: &str) -> Option<String> {
    if part.is_empty() || HOLDERS.contains(&part) {
        return Some(of.to_owned());
    }
    let is_own = !part.starts_with(RESERVED);
    is_own.then(|| format!("{of}.{}", part.trim_start_matches("__")))
}
