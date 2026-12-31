//! How much of what a value holds was not in another.

/// One in so many elements is many: which ones they are is as much to tell as what they are.
const MANY: usize = 8;

/// How many of the elements of the one after would have to be told to whoever knows the one before,
/// given their bytes and how many elements the one after has.
pub(super) fn fresh(before: &[u8], after: &[u8], elements: u32) -> u32 {
    let count = usize::try_from(elements).unwrap_or(usize::MAX);
    let Some(size) = after.len().checked_div(count).filter(|size| *size > 0) else {
        return elements;
    };
    let ways = [
        Some(but_for_the_ends(before, after)),
        in_places(before, after, size),
        moved_on(before, after, size),
    ];
    let least = ways.into_iter().flatten().min();
    let fresh = least.map_or(count, |bytes| bytes.div_ceil(size));
    u32::try_from(fresh).map_or(elements, |fresh| fresh.min(elements))
}

/// The bytes between those that both start with and those that both end with.
fn but_for_the_ends(before: &[u8], after: &[u8]) -> usize {
    let same = |(one, other): &(&u8, &u8)| one == other;
    let start = before.iter().zip(after).take_while(same).count();
    let rest = |all: &[u8]| all.len().saturating_sub(start);
    let end = before.iter().rev().zip(after.iter().rev());
    let end = end.take(rest(before).min(rest(after))).take_while(same);
    rest(after).saturating_sub(end.count())
}

/// The bytes of the elements that are something else than what was in the same places, if they are
/// few, and of those in new places.
fn in_places(before: &[u8], after: &[u8], size: usize) -> Option<usize> {
    let pairs = before.chunks(size).zip(after.chunks(size));
    let changed = pairs.filter(|(one, other)| one != other).count();
    let changed = changed.checked_mul(size)?;
    let added = after.len().saturating_sub(before.len());
    (changed.checked_mul(MANY)? <= after.len()).then_some(changed.checked_add(added)?)
}

/// The same once some are gone from the start.
fn moved_on(before: &[u8], after: &[u8], size: usize) -> Option<usize> {
    let first = after.chunks(size).next()?;
    let at = before.chunks(size).position(|it| it == first)?;
    in_places(before.get(at.checked_mul(size)?..)?, after, size)
}

#[cfg(test)]
mod tests {
    use super::fresh;

    #[test]
    fn what_is_new_is_told_by_the_least_way() {
        let numbers = |range: std::ops::Range<u16>| range.flat_map(u16::to_le_bytes);
        let all: Vec<u8> = numbers(0..64).collect();
        let first: Vec<u8> = numbers(0..63).collect();
        let last: Vec<u8> = numbers(1..64).collect();
        assert_eq!(fresh(&first, &all, 64), 1, "added");
        assert_eq!(fresh(&all, &first, 63), 0, "taken away");
        assert_eq!(fresh(&first, &last, 63), 1, "moved on");
        let mut changed = all.clone();
        changed[0] = 9;
        changed[100] = 9;
        assert_eq!(fresh(&all, &changed, 64), 2, "changed in two places");
        let other: Vec<u8> = numbers(500..564).collect();
        assert_eq!(fresh(&all, &other, 64), 64, "all");
        assert_eq!(fresh(&[], &all, 64), 64, "from nothing");
        changed.remove(1);
        changed.remove(0);
        assert_eq!(
            fresh(&all, &changed, 63),
            1,
            "moved on, and changed in a place"
        );
    }

    #[test]
    fn many_that_change_are_as_good_as_all() {
        let zeros = [0; 64];
        let every_other: Vec<u8> = (0..64).map(|at| at % 2).collect();
        assert!(fresh(&zeros, &every_other, 64) > 60);
    }
}
