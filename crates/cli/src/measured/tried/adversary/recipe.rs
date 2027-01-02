//! How to make a sequence of any length that a function may find hard.

use landaulet_protocol::Values;

/// How far apart the values of a sequence of [`Fill::Multiples`] are. Tables have a power of two
/// places, as a rule, so all of these fall on the same one.
const APART: i64 = 1 << 16;
/// How far apart those of [`Fill::Close`] are, as a share of the range of all.
const CLOSE: f64 = 1e-6;

/// Where the values come from, from the least to the greatest.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Fill {
    /// Those that were there.
    Own,
    /// The least of all, again and again.
    Same,
    /// The same, but last the greatest of all.
    OneOther,
    /// The least of all, and from the middle on the greatest.
    Two,
    /// 0, 65536, 131072 and so on.
    Multiples,
    /// All different, but close to the least of all.
    Close,
    /// A piece of a text, again and again. What it is made of keeps the order that it had.
    Again(Start, String),
}

/// What the first half of a text is in which a piece comes again and again.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Start {
    /// The same piece too.
    Same,
    /// What was there.
    Own,
    /// Another piece, again and again.
    Other(String),
}

/// Whether to put values into a sequence that none in the input holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Made {
    Multiple,
    Close,
}

/// A way to rearrange a sequence.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Move {
    Reverse,
    /// The first of each half, then the second of each, and so on.
    Riffle,
    /// Every other one, and then the rest.
    Unriffle,
    /// The second half before the first.
    SwapHalves,
    /// The first one behind all others.
    FirstLast,
    /// The last one before all others.
    LastFirst,
}

/// What part of the sequence is rearranged.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Scope {
    All,
    FirstHalf,
    SecondHalf,
}

/// One rearrangement.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Step {
    pub(crate) scope: Scope,
    pub(crate) how: Move,
}

/// Sorted values, and what is done to them one after the other.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Recipe {
    pub(crate) fill: Fill,
    pub(crate) steps: Vec<Step>,
}

/// The least and the greatest value of all sequences of a kind in an input.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Ends<T> {
    least: T,
    greatest: T,
}

/// Those of each kind that there is.
#[derive(Default)]
pub(crate) struct AllEnds {
    integers: Option<Ends<i64>>,
    numbers: Option<Ends<f64>>,
    text: Option<Ends<char>>,
}

impl Fill {
    /// Those that there are for any sequence.
    pub(crate) const ALL: [Self; 6] = [
        Self::Own,
        Self::Same,
        Self::OneOther,
        Self::Two,
        Self::Multiples,
        Self::Close,
    ];

    /// As many letters of it as there were. None if it is not made of pieces.
    fn text(&self, own: &str) -> Option<String> {
        let Self::Again(start, piece) = self else {
            return None;
        };
        let count = own.chars().count();
        let half = count.div_ceil(2);
        let again = |piece: &str, count| -> String { piece.chars().cycle().take(count).collect() };
        let rest = || again(piece, count.saturating_sub(half));
        Some(match start {
            Start::Same => again(piece, count),
            Start::Own => own.chars().take(half).collect::<String>() + &rest(),
            Start::Other(first) => again(first, half) + &rest(),
        })
    }

    fn values<T: Copy>(
        &self,
        sorted: Vec<T>,
        ends: Ends<T>,
        new: impl Fn(Made, i32) -> T,
    ) -> Vec<T> {
        let count = sorted.len();
        let made = |how| (0..).take(count).map(|at| new(how, at)).collect();
        let greatest_from = |first: usize| {
            let of = |at| {
                if at < first {
                    ends.least
                } else {
                    ends.greatest
                }
            };
            (0..count).map(of).collect()
        };
        match self {
            Self::Own | Self::Again(..) => sorted,
            Self::Same => greatest_from(count),
            Self::OneOther => greatest_from(count.saturating_sub(1)),
            Self::Two => greatest_from(count.div_ceil(2)),
            Self::Multiples => made(Made::Multiple),
            Self::Close => made(Made::Close),
        }
    }
}

impl Step {
    pub(crate) fn all() -> impl Iterator<Item = Self> {
        let scopes = [Scope::All, Scope::FirstHalf, Scope::SecondHalf];
        let moves = [
            Move::Reverse,
            Move::Riffle,
            Move::Unriffle,
            Move::SwapHalves,
            Move::FirstLast,
            Move::LastFirst,
        ];
        let of = move |scope| moves.map(|how| Self { scope, how });
        scopes.into_iter().flat_map(of)
    }

    fn apply<T: Copy>(self, values: &mut [T]) {
        let (first, second) = values.split_at_mut(values.len().div_ceil(2));
        match self.scope {
            Scope::All => self.how.apply(values),
            Scope::FirstHalf => self.how.apply(first),
            Scope::SecondHalf => self.how.apply(second),
        }
    }
}

impl Move {
    fn apply<T: Copy>(self, values: &mut [T]) {
        let half = values.len().div_ceil(2);
        match self {
            Self::Reverse => values.reverse(),
            Self::SwapHalves => values.rotate_left(half),
            Self::FirstLast => values.rotate_left(1.min(values.len())),
            Self::LastFirst => values.rotate_right(1.min(values.len())),
            Self::Riffle => {
                let (first, second) = values.split_at(half);
                let second = second.iter().map(Some).chain([None]);
                let pairs = first.iter().zip(second);
                let new: Vec<_> = pairs
                    .flat_map(|(a, b)| [Some(a), b])
                    .flatten()
                    .copied()
                    .collect();
                values.copy_from_slice(&new);
            }
            Self::Unriffle => {
                let even = values.iter().step_by(2);
                let odd = values.iter().skip(1).step_by(2);
                let new: Vec<_> = even.chain(odd).copied().collect();
                values.copy_from_slice(&new);
            }
        }
    }
}

impl Recipe {
    pub(crate) const fn sorted(fill: Fill) -> Self {
        Self {
            fill,
            steps: Vec::new(),
        }
    }

    pub(crate) fn then(&self, step: Step) -> Self {
        let steps = self.steps.iter().copied().chain([step]).collect();
        Self {
            fill: self.fill.clone(),
            steps,
        }
    }

    /// The same with one step more, or with one of these pieces beside its own.
    pub(crate) fn next(&self, pieces: &[String]) -> Vec<Self> {
        let Fill::Again(start, piece) = &self.fill else {
            return Step::all().map(|step| self.then(step)).collect();
        };
        if *start != Start::Same {
            return Vec::new();
        }
        let others = pieces.iter().filter(|it| *it != piece).flat_map(|other| {
            [
                (Start::Other(other.clone()), piece),
                (Start::Other(piece.clone()), other),
            ]
        });
        others
            .map(|(start, piece)| Self::sorted(Fill::Again(start, piece.clone())))
            .collect()
    }

    /// Whether its values stand in order, or are as good as one.
    pub(crate) fn is_sorted(&self) -> bool {
        self.steps.is_empty() && !matches!(self.fill, Fill::Again(..))
    }

    /// How much there is to say about it.
    pub(crate) fn length(&self) -> usize {
        let fill = match self.fill {
            Fill::Own => 0,
            Fill::Again(Start::Own | Start::Other(_), _) => 2,
            Fill::Again(Start::Same, _)
            | Fill::Same
            | Fill::OneOther
            | Fill::Two
            | Fill::Multiples
            | Fill::Close => 1,
        };
        self.steps.len().saturating_add(fill).saturating_add(1)
    }

    /// The same without one of its steps, and of the values that were there.
    pub(crate) fn simpler(&self) -> impl Iterator<Item = Self> {
        let fewer = (0..self.steps.len()).map(|left_out| {
            let steps = self.steps.iter().enumerate();
            let kept = steps.filter(|(at, _)| *at != left_out);
            Self {
                fill: self.fill.clone(),
                steps: kept.map(|(_, step)| *step).collect(),
            }
        });
        let alone = if let Fill::Again(Start::Own | Start::Other(_), piece) = &self.fill {
            Some(Self::sorted(Fill::Again(Start::Same, piece.clone())))
        } else {
            None
        };
        let own = (self.fill != Fill::Own).then(|| Self {
            fill: Fill::Own,
            steps: self.steps.clone(),
        });
        fewer.chain(alone).chain(own)
    }

    /// As many values as there were. None where there are none of this kind.
    pub(crate) fn make(&self, usual: &Values, ends: &AllEnds) -> Option<Values> {
        if let Fill::Again(..) = self.fill {
            let Values::Text(own) = usual else {
                return None;
            };
            return self.fill.text(own).map(Values::Text);
        }
        let is_made = matches!(self.fill, Fill::Multiples | Fill::Close);
        Some(match usual {
            Values::Integers(own) => {
                let ends = ends.integers?;
                let new = |how, at: i32| match how {
                    Made::Multiple => i64::from(at).saturating_mul(APART),
                    Made::Close => ends.least.saturating_add(at.into()),
                };
                Values::Integers(self.of(own, i64::cmp, ends, new))
            }
            // The multiples are for tables, which are not asked for these.
            Values::Numbers(own) if self.fill != Fill::Multiples => {
                let ends = ends.numbers?;
                let step = (ends.greatest - ends.least) * CLOSE;
                let new = |_, at| ends.least + f64::from(at) * step;
                Values::Numbers(self.of(own, f64::total_cmp, ends, new))
            }
            Values::Text(own) if !is_made => {
                let own: Vec<_> = own.chars().collect();
                let made = self.of(&own, char::cmp, ends.text?, |_, _| ' ');
                Values::Text(made.into_iter().collect())
            }
            Values::Ranks(own) if !is_made => {
                let ends = Ends::of(own.iter().copied(), u32::cmp)?;
                Values::Ranks(self.of(own, u32::cmp, ends, |_, _| 0))
            }
            Values::Numbers(_) | Values::Text(_) | Values::Ranks(_) => return None,
        })
    }

    fn of<T: Copy>(
        &self,
        own: &[T],
        order: impl Fn(&T, &T) -> std::cmp::Ordering,
        ends: Ends<T>,
        new: impl Fn(Made, i32) -> T,
    ) -> Vec<T> {
        let mut sorted = own.to_vec();
        sorted.sort_by(order);
        let mut values = self.fill.values(sorted, ends, new);
        for step in &self.steps {
            step.apply(&mut values);
        }
        values
    }
}

impl<T: Copy> Ends<T> {
    fn of(
        values: impl Iterator<Item = T> + Clone,
        order: impl Fn(&T, &T) -> std::cmp::Ordering,
    ) -> Option<Self> {
        Some(Self {
            least: values.clone().min_by(&order)?,
            greatest: values.max_by(&order)?,
        })
    }
}

impl AllEnds {
    pub(crate) fn of<'a>(all: impl Iterator<Item = &'a Values>) -> Self {
        let (mut integers, mut numbers, mut text) = (Vec::new(), Vec::new(), String::new());
        for values in all {
            match values {
                Values::Integers(it) => integers.extend(it),
                Values::Numbers(it) => numbers.extend(it),
                Values::Text(it) => text.push_str(it),
                Values::Ranks(_) => {}
            }
        }
        Self {
            integers: Ends::of(integers.into_iter(), i64::cmp),
            numbers: Ends::of(numbers.into_iter(), f64::total_cmp),
            text: Ends::of(text.chars(), char::cmp),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{AllEnds, Fill, Move, Recipe, Scope, Start, Step};
    use landaulet_protocol::Values;

    fn made(fill: Fill, steps: &[(Scope, Move)], own: &[i64]) -> Vec<i64> {
        let own = Values::Integers(own.to_vec());
        let mut recipe = Recipe::sorted(fill);
        for &(scope, how) in steps {
            recipe = recipe.then(Step { scope, how });
        }
        let ends = AllEnds::of([&own].into_iter());
        match recipe.make(&own, &ends) {
            Some(Values::Integers(made)) => made,
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn sorted_values_are_rearranged_step_by_step() {
        let own = [5, 3, 1, 4, 2];
        assert_eq!(made(Fill::Own, &[], &own), [1, 2, 3, 4, 5]);
        let of = |how| made(Fill::Own, &[(Scope::All, how)], &own);
        assert_eq!(of(Move::Reverse), [5, 4, 3, 2, 1]);
        assert_eq!(of(Move::Riffle), [1, 4, 2, 5, 3]);
        assert_eq!(of(Move::Unriffle), [1, 3, 5, 2, 4]);
        assert_eq!(of(Move::SwapHalves), [4, 5, 1, 2, 3]);
        assert_eq!(of(Move::FirstLast), [2, 3, 4, 5, 1]);
        assert_eq!(of(Move::LastFirst), [5, 1, 2, 3, 4]);
        let pipe = [
            (Scope::SecondHalf, Move::Reverse),
            (Scope::All, Move::FirstLast),
        ];
        assert_eq!(made(Fill::Own, &pipe, &own), [2, 3, 5, 4, 1]);
    }

    #[test]
    fn a_fill_takes_the_ends_of_the_input() {
        let own = [5, 3, 1, 4];
        assert_eq!(made(Fill::Same, &[], &own), [1, 1, 1, 1]);
        assert_eq!(made(Fill::OneOther, &[], &own), [1, 1, 1, 5]);
        assert_eq!(made(Fill::Two, &[], &own), [1, 1, 5, 5]);
        assert_eq!(
            made(Fill::Multiples, &[], &own),
            [0, 65536, 131_072, 196_608]
        );
    }

    #[test]
    fn a_piece_of_a_text_comes_again_and_again() {
        let made = |start| {
            let own = Values::Text("abcdefg".to_owned());
            let ends = AllEnds::of([&own].into_iter());
            let recipe = Recipe::sorted(Fill::Again(start, "xy".to_owned()));
            match recipe.make(&own, &ends) {
                Some(Values::Text(made)) => made,
                other => panic!("{other:?}"),
            }
        };
        assert_eq!(made(Start::Same), "xyxyxyx");
        assert_eq!(made(Start::Own), "abcdxyx");
        assert_eq!(made(Start::Other("z-".to_owned())), "z-z-xyx");
        let again = Recipe::sorted(Fill::Again(Start::Same, "x".to_owned()));
        let pieces = ["x".to_owned(), "y".to_owned()];
        assert_eq!(again.next(&pieces).len(), 2);
        assert!(
            again
                .next(&pieces)
                .iter()
                .all(|it| it.next(&pieces).is_empty())
        );
    }

    #[test]
    fn nothing_is_made_of_nothing() {
        let riffle = [
            (Scope::All, Move::Riffle),
            (Scope::FirstHalf, Move::FirstLast),
        ];
        assert_eq!(made(Fill::Own, &riffle, &[7]), [7]);
        let none = Values::Text(String::new());
        let ends = AllEnds::of([&none].into_iter());
        assert_eq!(Recipe::sorted(Fill::Own).make(&none, &ends), None);
    }
}
