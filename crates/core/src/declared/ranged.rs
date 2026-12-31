//! Formulas that change with the size of the input.

use super::class::Class;
use super::formula::{Call, Formula};
use super::reader::{ParseError, Reader, is_constant};
use crate::sizes::Sizes;

/// Whether the bound itself is still within a range.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Reach {
    Included,
    Excluded,
}

/// Where a part of the range of a size ends.
#[derive(Clone, Debug, PartialEq)]
pub struct End {
    size: String,
    bound: f64,
    /// The constant that the bound is, if it is one.
    constant: Option<String>,
    reach: Reach,
}

impl End {
    /// Reads what follows the size of `d <= 32`.
    fn read(size: &str, from: &mut Reader<'_>) -> Result<Self, ParseError> {
        let reach = match (from.eat("<="), from.eat("<")) {
            (true, _) => Reach::Included,
            (false, true) => Reach::Excluded,
            (false, false) => return Err(from.expected("`<=`, `<` or `%`")),
        };
        let (text, bound) = from.text_of(Reader::number)?;
        Ok(Self {
            size: size.to_owned(),
            bound,
            constant: is_constant(text).then(|| text.to_owned()),
            reach,
        })
    }

    /// The name of the size.
    #[must_use]
    pub fn size(&self) -> &str {
        &self.size
    }

    /// The constant of the program that says where, if one does.
    #[must_use]
    pub fn constant(&self) -> Option<&str> {
        self.constant.as_deref()
    }

    /// What the bound has to be for a whole number to be the largest within the part.
    #[must_use]
    pub fn bound_after(&self, last: f64) -> f64 {
        match self.reach {
            Reach::Included => last,
            Reach::Excluded => last + 1.0,
        }
    }

    /// The largest whole number within the part, and the one after it.
    #[must_use]
    pub fn both_sides(&self) -> [f64; 2] {
        let last = match self.reach {
            Reach::Included => self.bound.floor(),
            Reach::Excluded => self.bound.ceil() - 1.0,
        };
        [last, last + 1.0]
    }

    fn has(&self, sizes: &Sizes) -> bool {
        sizes.get(&self.size).is_some_and(|size| match self.reach {
            Reach::Included => size <= self.bound,
            Reach::Excluded => size < self.bound,
        })
    }

    /// The largest input of the part, as far as this end says it.
    fn largest(&self) -> Sizes {
        let [last, _] = self.both_sides();
        [(self.size.as_str(), last)].into_iter().collect()
    }
}

/// Which inputs a part is for, of those that no part before it is for.
#[derive(Clone, Debug, PartialEq)]
enum When {
    UpTo(End),
    In(Class),
}

impl When {
    /// Reads `d <= 32` or `d % 2 == 0`.
    fn read(from: &mut Reader<'_>) -> Result<Self, ParseError> {
        let size = from.name();
        if size.is_empty() || is_constant(size) {
            return Err(from.expected("a size"));
        }
        if from.eat("%") {
            return Class::read(size, from).map(Self::In);
        }
        End::read(size, from).map(Self::UpTo)
    }

    fn size(&self) -> &str {
        match self {
            Self::UpTo(end) => end.size(),
            Self::In(class) => class.size(),
        }
    }

    fn has(&self, sizes: &Sizes) -> bool {
        match self {
            Self::UpTo(end) => end.has(sizes),
            Self::In(class) => class.has(sizes),
        }
    }

    fn end(&self) -> Option<&End> {
        match self {
            Self::UpTo(end) => Some(end),
            Self::In(_) => None,
        }
    }

    fn class(&self) -> Option<&Class> {
        match self {
            Self::UpTo(_) => None,
            Self::In(class) => Some(class),
        }
    }
}

/// A formula that may change with the size of the input, as where a structure changes how it
/// stores its data, or where a remainder is left over.
#[derive(Clone, Debug, PartialEq)]
pub struct Ranged {
    before: Vec<(When, Formula)>,
    last: Formula,
}

impl Ranged {
    /// Reads a formula, or one for each part.
    pub(crate) fn read(from: &mut Reader<'_>) -> Result<Self, ParseError> {
        let mut before = Vec::new();
        while from.eat_word("if") {
            before.push((When::read(from)?, block(from)?));
            if !from.eat_word("else") {
                return Err(from.expected("`else`"));
            }
        }
        let last = if before.is_empty() {
            Formula::read(from)?
        } else {
            block(from)?
        };
        Ok(Self { before, last })
    }

    /// The sum with a share of a formula, for every input.
    pub(crate) fn plus(&self, share: f64, formula: &Formula) -> Self {
        let before = self.before.iter();
        Self {
            before: before
                .map(|(when, own)| (when.clone(), own.plus(share, formula)))
                .collect(),
            last: self.last.plus(share, formula),
        }
    }

    /// Every call made on large inputs.
    pub(crate) fn calls_when_large(&self) -> impl Iterator<Item = &Call> {
        let formulas = self.possible(&Sizes::default());
        formulas.into_iter().flat_map(Formula::each_call)
    }

    /// The formulas, one for each part, that for the inputs left over last.
    pub fn formulas(&self) -> impl Iterator<Item = &Formula> {
        self.before
            .iter()
            .map(|(_, formula)| formula)
            .chain([&self.last])
    }

    /// Where parts of the range end.
    pub fn ends(&self) -> impl Iterator<Item = &End> {
        self.before.iter().filter_map(|(when, _)| when.end())
    }

    /// The sizes that tell the parts apart.
    pub(crate) fn told_by(&self) -> impl Iterator<Item = &str> {
        self.before.iter().map(|(when, _)| when.size())
    }

    /// Which of the [`formulas`](Self::formulas) holds for an input.
    #[must_use]
    pub fn part_of(&self, sizes: &Sizes) -> usize {
        let part = self.before.iter().position(|(when, _)| when.has(sizes));
        part.unwrap_or(self.before.len())
    }

    /// The parts that have inputs of any size, however large.
    pub fn large(&self) -> impl Iterator<Item = usize> {
        let endless = |when: &When| when.end().is_none();
        let before = self.before.iter().enumerate();
        let before = before.filter_map(move |(at, (when, _))| endless(when).then_some(at));
        before.chain([self.before.len()])
    }

    /// The remainders that all the inputs of a part have in common, none if it has inputs of every
    /// remainder.
    #[must_use]
    pub fn classes(&self, part: usize) -> Vec<Class> {
        let own = self.before.get(part).and_then(|(when, _)| when.class());
        let before = self.before.iter().take(part);
        let before = before.filter_map(|(when, _)| Some(when.class()?.others()));
        before
            .filter(|class| own.is_none_or(|own| !own.is_within(class)))
            .chain(own.cloned())
            .collect()
    }

    /// The input of a part nearest to one, if only a remainder keeps that out of the part. The
    /// input itself if no remainder matters.
    #[must_use]
    pub fn nearest(&self, part: usize, sizes: &Sizes) -> Option<Sizes> {
        Class::nearest(&self.classes(part), sizes)
    }

    /// The formula of a part, and the largest input of it: nothing is known of that of one that
    /// does not end.
    pub(crate) fn part(&self, part: usize) -> (&Formula, Sizes) {
        match self.before.get(part) {
            Some((when, formula)) => {
                let largest = when.end().map(End::largest);
                (formula, largest.unwrap_or_default())
            }
            None => (&self.last, Sizes::default()),
        }
    }

    /// The formulas that may hold for inputs up to one: a size that is not given is large, and any
    /// remainder is left.
    pub(crate) fn possible(&self, sizes: &Sizes) -> Vec<&Formula> {
        let mut possible = Vec::new();
        for (when, formula) in &self.before {
            match when {
                When::UpTo(end) if end.has(sizes) => {
                    possible.push(formula);
                    return possible;
                }
                When::UpTo(_) => {}
                When::In(_) => possible.push(formula),
            }
        }
        possible.push(&self.last);
        possible
    }
}

/// Reads a formula in braces.
fn block(from: &mut Reader<'_>) -> Result<Formula, ParseError> {
    from.need("{", "`{`")?;
    let formula = Formula::read(from)?;
    from.need("}", "`+`, `-`, `*`, `^` or `}`")?;
    Ok(formula)
}
