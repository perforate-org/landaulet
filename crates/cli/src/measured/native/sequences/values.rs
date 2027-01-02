//! What the elements of a sequence are, and the bytes to write to have others there.

use landaulet_protocol::{Patch, Values};

use super::{Element, Owns, Plain, Sequence};
use crate::measured::native::value::number;

/// A number that comes before those of greater ones.
pub(super) fn order_of(plain: Plain, bytes: &[u8]) -> Option<i128> {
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
    pub(super) fn laid(&self, bytes: Vec<u8>) -> Option<Vec<Patch>> {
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

    use super::super::{Element, Owns, Plain, Sequence};
    use super::order_of;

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
