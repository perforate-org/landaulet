//! Formulas that change with the size of the input.

use super::formula::{Call, Formula};
use super::reader::{ParseError, Reader, is_constant};
use crate::monomial::Sizes;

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
    reach: Reach,
}

impl End {
    /// Reads `d <= 32`.
    fn read(from: &mut Reader<'_>) -> Result<Self, ParseError> {
        let size = from.name();
        if size.is_empty() || is_constant(size) {
            return Err(from.expected("a size"));
        }
        let reach = match (from.eat("<="), from.eat("<")) {
            (true, _) => Reach::Included,
            (false, true) => Reach::Excluded,
            (false, false) => return Err(from.expected("`<=` or `<`")),
        };
        Ok(Self {
            size: size.to_owned(),
            bound: from.number()?,
            reach,
        })
    }

    /// The name of the size.
    #[must_use]
    pub fn size(&self) -> &str {
        &self.size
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

/// A formula that may change with the size of the input, as where a structure changes how it
/// stores its data.
#[derive(Clone, Debug, PartialEq)]
pub struct Ranged {
    before: Vec<(End, Formula)>,
    last: Formula,
}

impl Ranged {
    /// Reads a formula, or one for each range of a size.
    pub(crate) fn read(from: &mut Reader<'_>) -> Result<Self, ParseError> {
        let mut before = Vec::new();
        while from.eat_word("if") {
            before.push((End::read(from)?, block(from)?));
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

    /// Every call made on large inputs.
    pub(crate) fn calls_when_large(&self) -> impl Iterator<Item = &Call> {
        self.last.each_call()
    }

    /// The formulas, that for large inputs last.
    pub fn formulas(&self) -> impl Iterator<Item = &Formula> {
        self.before
            .iter()
            .map(|(_, formula)| formula)
            .chain([&self.last])
    }

    /// Where all the parts but the last end.
    pub fn ends(&self) -> impl Iterator<Item = &End> {
        self.before.iter().map(|(end, _)| end)
    }

    /// Which of the [`formulas`](Self::formulas) holds for an input.
    #[must_use]
    pub fn part_of(&self, sizes: &Sizes) -> usize {
        let part = self.ends().position(|end| end.has(sizes));
        part.unwrap_or(self.before.len())
    }

    /// The formula of a part, and the largest input of it: nothing is known of that of the last.
    pub(crate) fn part(&self, part: usize) -> (&Formula, Sizes) {
        match self.before.get(part) {
            Some((end, formula)) => (formula, end.largest()),
            None => (&self.last, Sizes::default()),
        }
    }
}

/// Reads a formula in braces.
fn block(from: &mut Reader<'_>) -> Result<Formula, ParseError> {
    from.need("{", "`{`")?;
    let formula = Formula::read(from)?;
    from.need("}", "`+`, `-`, `*`, `^` or `}`")?;
    Ok(formula)
}
