//! Sequences as the numbers that they hold, whatever these stand for.

use landaulet_protocol::Patch;

use super::{Finder, Place, Plain, Sequence, Shape, TypeId};

/// Which numbers may be put into a sequence.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Domain {
    /// All from the least to the greatest that fit in.
    All(i128, i128),
    /// Those that it holds: not every number means something there.
    Held,
}

/// From how many on not to look into further elements one by one.
const PIECES: usize = 16;

/// The two columns of a number that is too large for what such are kept in here.
pub(super) fn halves(name: &str, from: u64) -> [(String, u64, Plain, u64); 2] {
    [("low", 0), ("high", 8)].map(|(half, by)| {
        let from = from.saturating_add(by);
        (format!("{name}.{half}"), from, Plain::Unsigned, 8)
    })
}

impl Finder<'_> {
    /// Arrays one after the other as all of their elements.
    pub(super) fn joined(&self, of: TypeId, count: u64) -> Option<(TypeId, u64)> {
        if let Shape::Array { of, count: of_each } = self.types.get(of)?.shape {
            return self.joined(of, count.checked_mul(of_each)?);
        }
        Some((of, count))
    }

    /// Looks into one element after the other, as far as there is place for what they have.
    pub(super) fn each(
        &mut self,
        name: &str,
        of: TypeId,
        count: u64,
        place: &Place,
        deep: usize,
    ) -> Option<()> {
        // What starts there is the first element too.
        self.starts.remove(&place.at);
        for at in 0..count {
            if self.found.len() >= PIECES {
                break;
            }
            let from = at.checked_mul(self.types.size(of))?;
            _ = self.within(&format!("{name}.{at}"), of, &place.on(from)?, deep);
        }
        Some(())
    }
}

impl Sequence {
    /// How many elements it has.
    pub(crate) fn len(&self) -> usize {
        self.elements.len()
    }

    /// The numbers, and which others could stand there. None if they are none.
    pub(crate) fn numbers(&self) -> Option<(Vec<i128>, Domain)> {
        let plain = self.plain?;
        let each = self.elements.iter().map(|it| it.order.first().copied());
        let bits = u32::try_from(self.size.checked_mul(8)?).ok()?;
        let domain = match plain {
            Plain::Unsigned => Domain::All(0, 1_i128.checked_shl(bits)?.checked_sub(1)?),
            Plain::Signed => {
                let half = 1_i128.checked_shl(bits.checked_sub(1)?)?;
                Domain::All(half.checked_neg()?, half.checked_sub(1)?)
            }
            Plain::Truth => Domain::All(0, 1),
            // All of ASCII is text, wherever it stands.
            Plain::Letter if self.elements.iter().all(|it| it.bytes.is_ascii()) => {
                // In C a zero ends it, and what was behind that is no longer looked at.
                let has_end = self.elements.iter().any(|it| it.bytes == [0]);
                Domain::All(i128::from(!has_end), 127)
            }
            Plain::Float | Plain::Letter | Plain::Choice => Domain::Held,
        };
        Some((each.collect::<Option<_>>()?, domain))
    }

    /// What to write to have these numbers there. None if they do not fit in.
    pub(crate) fn holding(&self, numbers: &[i128]) -> Option<Vec<Patch>> {
        let size = usize::try_from(self.size).ok()?;
        let (_, domain) = self.numbers()?;
        let bytes = numbers.iter().map(|number| match domain {
            Domain::All(least, most) => {
                let fits = (least..=most).contains(number);
                fits.then(|| number.to_le_bytes().get(..size).map(<[u8]>::to_vec))?
            }
            Domain::Held => {
                let same = |it: &&super::Element| it.order.first() == Some(number);
                self.elements.iter().find(same).map(|it| it.bytes.clone())
            }
        });
        self.laid(bytes.collect::<Option<Vec<_>>>()?.concat())
    }

    /// Whether it is the same as another: where that lies, or if it lies elsewhere, a copy.
    pub(crate) fn lies_with(&self, other: &Self) -> bool {
        self.at == other.at && self.elements.len() == other.elements.len()
    }

    /// Whether both start at the same place, however far they go.
    pub(crate) fn starts_with(&self, other: &Self) -> bool {
        self.at == other.at
    }

    pub(crate) fn starts_at(&self, at: u64) -> bool {
        self.at == at
    }

    pub(crate) fn is_copy_of(&self, other: &Self) -> bool {
        let bytes =
            |it: &Self| -> Vec<u8> { it.elements.iter().flat_map(|it| it.bytes.clone()).collect() };
        (self.plain, self.size) == (other.plain, other.size) && bytes(self) == bytes(other)
    }
}
