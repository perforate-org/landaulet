//! The sequences in the memory of a program, and what to write there to have others.

mod numbers;

use std::collections::BTreeSet;

use landaulet_protocol::{Patch, Values};

use super::process::{MOST, Process};
use super::types::{DEEPEST, Field, Plain, Shape, TypeId, Types};
use super::value::number;
pub(crate) use numbers::Domain;
use numbers::halves;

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
    /// The sequences in a value of the type that starts there.
    pub(super) fn all(
        types: &'a Types,
        process: &'a Process,
        sought: Sought,
        of: TypeId,
        at: u64,
    ) -> Vec<Sequence> {
        let mut finder = Self {
            types,
            process,
            sought,
            starts: BTreeSet::new(),
            found: Vec::new(),
        };
        let place = Place { at, path: vec![0] };
        // What cannot be read has none.
        _ = finder.within("input", of, &place, DEEPEST);
        finder.found.truncate(sought.limits().1);
        finder.found
    }

    fn within(&mut self, name: &str, of: TypeId, place: &Place, deep: usize) -> Option<()> {
        let deep = deep.checked_sub(1)?;
        let word = |by: u64| self.process.word(place.at.checked_add(by)?);
        match &self.types.get(of)?.shape {
            Shape::Struct(fields) => {
                for Field {
                    name: field,
                    at,
                    of,
                } in fields
                {
                    _ = self.within(&named(name, field), *of, &place.on(*at)?, deep);
                }
            }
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
            Shape::Plain(Plain::Unsigned) if it.size == 16 && self.sought == Sought::Numbers => {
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
                    if self.columns(&name, field.of, at, found) == Owns::Something {
                        owns = Owns::Something;
                    }
                }
                owns
            }
            // For each of its numbers by itself, elements are to be looked into one by one.
            Shape::Array { .. } if self.sought == Sought::Numbers => Owns::Something,
            Shape::Array { of, .. } => self.columns(name, *of, from, &mut Vec::new()),
            Shape::Address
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

/// The name of a part. A tuple has numbers for them.
fn named(of: &str, part: &str) -> String {
    format!("{of}.{}", part.trim_start_matches("__"))
}

/// A number that comes before those of greater ones.
fn order_of(plain: Plain, bytes: &[u8]) -> Option<i128> {
    let float = |value: f64| {
        let bits = value.to_bits().cast_signed();
        // The bits of a negative one say how far it is below 0.
        i128::from(if bits < 0 { i64::MIN ^ !bits } else { bits })
    };
    match (plain, bytes.len()) {
        (Plain::Float, _) => Some(float(float_of(bytes)?)),
        (Plain::Signed, _) => signed(bytes),
        (Plain::Unsigned | Plain::Letter | Plain::Truth | Plain::Choice, 0..=8) => {
            let size = u64::try_from(bytes.len()).ok()?;
            number(bytes, 0, size).map(i128::from)
        }
        (Plain::Unsigned | Plain::Letter | Plain::Truth | Plain::Choice, _) => None,
    }
}

fn signed(bytes: &[u8]) -> Option<i128> {
    let last = *bytes.last()?;
    let mut whole = [if last < 0x80 { 0 } else { 0xff }; 16];
    whole.get_mut(..bytes.len())?.copy_from_slice(bytes);
    Some(i128::from_le_bytes(whole))
}

fn float_of(bytes: &[u8]) -> Option<f64> {
    match bytes.len() {
        4 => Some(f32::from_le_bytes(bytes.try_into().ok()?).into()),
        8 => Some(f64::from_le_bytes(bytes.try_into().ok()?)),
        _ => None,
    }
}

impl Sequence {
    /// What it holds. None if that cannot be told.
    pub(crate) fn values(&self) -> Option<Values> {
        let each = self.elements.iter();
        match self.plain {
            Some(Plain::Float) => {
                let numbers = each.map(|it| float_of(&it.bytes).filter(|it| it.is_finite()));
                return Some(Values::Numbers(numbers.collect::<Option<_>>()?));
            }
            Some(Plain::Letter) => {
                let bytes = each.flat_map(|it| &it.bytes).copied().collect();
                return Some(Values::Text(String::from_utf8(bytes).ok()?));
            }
            Some(Plain::Signed | Plain::Unsigned) => {
                let whole = each.map(|it| i64::try_from(*it.order.first()?).ok());
                if let Some(whole) = whole.collect::<Option<_>>() {
                    return Some(Values::Integers(whole));
                }
            }
            Some(Plain::Truth | Plain::Choice) | None => {}
        }
        let sorted = self.sorted();
        let rank = |it: &Element| {
            let before = sorted.partition_point(|other| other.order < it.order);
            u32::try_from(before).ok()
        };
        let ranks = self.elements.iter().map(rank);
        Some(Values::Ranks(ranks.collect::<Option<_>>()?))
    }

    fn sorted(&self) -> Vec<&Element> {
        let mut sorted: Vec<_> = self.elements.iter().collect();
        sorted.sort_by(|a, b| a.order.cmp(&b.order));
        sorted
    }

    /// What to write to have these values there. None if they do not fit in.
    pub(crate) fn patches(&self, values: &Values) -> Option<Vec<Patch>> {
        let size = usize::try_from(self.size).ok()?;
        let bytes = match values {
            Values::Integers(values) => {
                let each = values.iter().map(|value| self.integer(*value, size));
                each.collect::<Option<Vec<_>>>()?.concat()
            }
            Values::Numbers(values) => {
                let each = values.iter().map(|value| float_bytes(*value, size));
                each.collect::<Option<Vec<_>>>()?.concat()
            }
            Values::Text(text) => text.as_bytes().to_vec(),
            Values::Ranks(ranks) => self.ranked(ranks)?,
        };
        self.laid(bytes)
    }

    /// What to write to have these bytes there, one element after the other.
    fn laid(&self, bytes: Vec<u8>) -> Option<Vec<Patch>> {
        let size = usize::try_from(self.size).ok()?;
        if bytes.len() != size.checked_mul(self.elements.len())? {
            return None;
        }
        if self.every == self.size {
            return Some(vec![(self.path.clone(), bytes)]);
        }
        let parts = (0_u64..).zip(bytes.chunks(size)).map(|(at, part)| {
            let mut path = self.path.clone();
            let last = path.last_mut()?;
            *last = last.checked_add(at.checked_mul(self.every)?)?;
            Some((path, part.to_vec()))
        });
        parts.collect()
    }

    fn integer(&self, value: i64, size: usize) -> Option<Vec<u8>> {
        let bytes = i128::from(value).to_le_bytes().get(..size)?.to_vec();
        // What does not fit is another number then.
        (order_of(self.plain?, &bytes)? == value.into()).then_some(bytes)
    }

    fn ranked(&self, ranks: &[u32]) -> Option<Vec<u8>> {
        let sorted = self.sorted();
        let mut taken = vec![0_usize; sorted.len()];
        let each = ranks.iter().map(|rank| {
            let rank = usize::try_from(*rank).ok()?;
            let first = sorted.get(rank)?;
            let taken = taken.get_mut(rank)?;
            // Of the same ones, each is taken in turn.
            let next = sorted.get(rank.checked_add(*taken)?);
            let next = next.filter(|it| it.order == first.order);
            *taken = taken.saturating_add(1);
            match self.owns {
                Owns::Nothing => Some(next.unwrap_or(first).bytes.as_slice()),
                Owns::Something => next.map(|it| it.bytes.as_slice()),
            }
        });
        Some(each.collect::<Option<Vec<_>>>()?.concat())
    }
}

fn float_bytes(value: f64, size: usize) -> Option<Vec<u8>> {
    match size {
        8 => Some(value.to_le_bytes().to_vec()),
        4 => Some(narrow(value).to_le_bytes().to_vec()),
        _ => None,
    }
}

/// The nearest of the shorter kind.
fn narrow(value: f64) -> f32 {
    // As text it is told in full, and reading that rounds.
    value.to_string().parse().unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use landaulet_protocol::Values;

    use super::{Element, Owns, Plain, Sequence, order_of};

    fn sequence<const N: usize>(plain: Option<Plain>, all: &[[u8; N]], owns: Owns) -> Sequence {
        let elements = all.iter().map(|bytes| Element {
            order: vec![order_of(plain.unwrap_or(Plain::Unsigned), bytes).unwrap()],
            bytes: bytes.to_vec(),
        });
        let size = u64::try_from(N).unwrap();
        Sequence {
            name: "xs".to_owned(),
            at: 0,
            path: vec![0],
            every: size,
            size,
            plain,
            elements: elements.collect(),
            owns,
        }
    }

    fn written(sequence: &Sequence, values: &Values) -> Option<Vec<u8>> {
        let patches = sequence.patches(values)?.into_iter();
        Some(patches.flat_map(|(_, bytes)| bytes).collect())
    }

    #[test]
    fn numbers_are_written_as_they_are_held() {
        let all = [-2_i16, 300].map(i16::to_le_bytes);
        let shorts = sequence(Some(Plain::Signed), &all, Owns::Nothing);
        assert_eq!(shorts.values(), Some(Values::Integers(vec![-2, 300])));
        let of = |values: [i64; 2]| written(&shorts, &Values::Integers(values.to_vec()));
        assert_eq!(of([300, -2]), Some(vec![44, 1, 254, 255]));
        assert_eq!(of([0, 1 << 16]), None);
        let all = [0.5_f32, -1.0].map(f32::to_le_bytes);
        let floats = sequence(Some(Plain::Float), &all, Owns::Nothing);
        let values = floats.values().unwrap();
        assert_eq!(values, Values::Numbers(vec![0.5, -1.0]));
        assert_eq!(written(&floats, &values), Some(all.concat()));
    }

    #[test]
    fn what_lies_apart_is_written_apart() {
        let mut bytes = sequence(Some(Plain::Unsigned), &[[1], [2]], Owns::Nothing);
        bytes.every = 8;
        let patches = bytes.patches(&Values::Integers(vec![4, 3]));
        assert_eq!(patches, Some(vec![(vec![0], vec![4]), (vec![8], vec![3])]));
    }

    #[test]
    fn what_is_owned_is_there_once() {
        let all = [[7], [3], [7]];
        for (owns, twice) in [
            (Owns::Nothing, Some(vec![3, 3, 7])),
            (Owns::Something, None),
        ] {
            let others = sequence(None, &all, owns);
            assert_eq!(others.values(), Some(Values::Ranks(vec![1, 0, 1])));
            let of = |ranks: [u32; 3]| written(&others, &Values::Ranks(ranks.to_vec()));
            assert_eq!(of([0, 1, 1]), Some(vec![3, 7, 7]));
            assert_eq!(of([0, 0, 1]), twice);
        }
    }

    #[test]
    fn numbers_stand_in_order() {
        let floats = [f64::NEG_INFINITY, -2.0, -0.5, 0.0, 1e-9, 3.0];
        let order = floats.map(|it| order_of(Plain::Float, &it.to_le_bytes()));
        assert!(order.is_sorted());
    }
}
