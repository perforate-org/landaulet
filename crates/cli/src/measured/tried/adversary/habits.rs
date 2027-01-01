//! What all of a driver's own inputs have in common, which the function may rely on.

use std::cmp::Ordering;

use landaulet_protocol::Values;

/// Something that an input does and the driver's own never do.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Unlike {
    /// It holds the same value twice.
    Repeats,
    /// It holds a value less or greater than any.
    OutOfRange,
}

/// The habits of a sequence.
#[derive(Clone, Debug)]
pub(super) struct Habits {
    order: Option<Order>,
    repeats: Repeats,
    /// The least and the greatest, of whole numbers.
    range: Option<(i64, i64)>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Order {
    Rising,
    Falling,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Repeats {
    Never,
    Sometimes,
}

impl Habits {
    /// Of a sequence, by what it holds in several inputs.
    pub(super) fn of<'a>(all: impl Iterator<Item = &'a Values> + Clone) -> Self {
        let is_each = |order| {
            all.clone().all(|values| match compared(values) {
                Some(steps) => steps.into_iter().all(|it| it != order),
                None => false,
            })
        };
        let order = if is_each(Ordering::Greater) {
            Some(Order::Rising)
        } else if is_each(Ordering::Less) {
            Some(Order::Falling)
        } else {
            None
        };
        let repeats = if all.clone().any(repeats) {
            Repeats::Sometimes
        } else {
            Repeats::Never
        };
        let whole = all.flat_map(|values| match values {
            Values::Integers(it) => it.as_slice(),
            Values::Numbers(_) | Values::Text(_) | Values::Ranks(_) => &[],
        });
        let range = whole.fold(None, |range: Option<(i64, i64)>, &it| {
            Some(range.map_or((it, it), |(least, most)| (least.min(it), most.max(it))))
        });
        Self {
            order,
            repeats,
            range,
        }
    }

    /// In what way other values are unlike the usual. None if they are out of order where those
    /// are always sorted: that is what the function needs, not what the driver chose.
    pub(super) fn unlike(&self, values: &Values) -> Option<Vec<Unlike>> {
        let against = self.order.map(|order| match order {
            Order::Rising => Ordering::Greater,
            Order::Falling => Ordering::Less,
        });
        if let Some(against) = against
            && compared(values)?.contains(&against)
        {
            return None;
        }
        let mut unlike = Vec::new();
        if self.repeats == Repeats::Never && repeats(values) {
            unlike.push(Unlike::Repeats);
        }
        if let (Some((least, most)), Values::Integers(values)) = (self.range, values)
            && values.iter().any(|it| *it < least || *it > most)
        {
            unlike.push(Unlike::OutOfRange);
        }
        Some(unlike)
    }
}

/// How each value stands to the next. None if some cannot be compared.
fn compared(values: &Values) -> Option<Vec<Ordering>> {
    match values {
        Values::Integers(it) => steps(it),
        Values::Numbers(it) => steps(it),
        Values::Text(it) => steps(&it.chars().collect::<Vec<_>>()),
        Values::Ranks(it) => steps(it),
    }
}

fn steps<T: PartialOrd>(values: &[T]) -> Option<Vec<Ordering>> {
    let next = values.iter().skip(1);
    let pairs = values.iter().zip(next);
    pairs.map(|(a, b)| a.partial_cmp(b)).collect()
}

fn repeats(values: &Values) -> bool {
    fn any<T: Copy>(values: &[T], order: impl Fn(&T, &T) -> Ordering) -> bool {
        let mut sorted = values.to_vec();
        sorted.sort_by(&order);
        let next = sorted.iter().skip(1);
        sorted.iter().zip(next).any(|(a, b)| order(a, b).is_eq())
    }
    match values {
        Values::Integers(it) => any(it, i64::cmp),
        Values::Numbers(it) => any(it, f64::total_cmp),
        Values::Text(it) => any(&it.chars().collect::<Vec<_>>(), char::cmp),
        Values::Ranks(it) => any(it, u32::cmp),
    }
}

#[cfg(test)]
mod tests {
    use super::{Habits, Unlike};
    use landaulet_protocol::Values;

    fn unlike(usual: &[&[i64]], other: &[i64]) -> Option<Vec<Unlike>> {
        let usual: Vec<_> = usual
            .iter()
            .map(|it| Values::Integers(it.to_vec()))
            .collect();
        Habits::of(usual.iter()).unlike(&Values::Integers(other.to_vec()))
    }

    #[test]
    fn what_is_always_sorted_stays_so() {
        assert_eq!(unlike(&[&[1, 2], &[1, 5, 9]], &[2, 1]), None);
        assert_eq!(unlike(&[&[9, 1], &[5, 2]], &[1, 2]), None);
        assert_eq!(unlike(&[&[1, 2], &[5, 1, 9]], &[2, 1]), Some(vec![]));
    }

    #[test]
    fn what_never_was_is_told() {
        let usual: &[&[i64]] = &[&[3, 1, 2], &[9, 4]];
        assert_eq!(unlike(usual, &[4, 4]), Some(vec![Unlike::Repeats]));
        assert_eq!(unlike(usual, &[0, 10]), Some(vec![Unlike::OutOfRange]));
        assert_eq!(unlike(&[&[3, 1, 3]], &[1, 1]), Some(vec![]));
    }
}
