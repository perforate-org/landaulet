//! Costs as mathematics writes them: `9 n log₂ n + 14`.

use std::fmt;

use crate::cost::Cost;
use crate::notation::{Factors, number};

/// A cost for a person to read; [`Cost`]'s own `Display` can be read back as a formula.
#[derive(Clone, Copy, Debug)]
pub struct Math<'a> {
    cost: &'a Cost,
    form: Form,
}

/// How a cost that grows in proportion to one size is written.
#[derive(Clone, Copy, Debug)]
enum Form {
    /// `21.7(d + 22.4)`
    Product,
    /// `21.7 d + 485`
    Sum,
}

impl<'a> Math<'a> {
    /// The cost as mathematics writes it. Where it grows in proportion to one size, the
    /// coefficient is taken out, so that the fixed part shows as so much input: `21.7(d + 22.4)`.
    #[must_use]
    pub fn of(cost: &'a Cost) -> Self {
        let form = Form::Product;
        Self { cost, form }
    }

    /// The cost as mathematics writes it, always as a sum of terms: `21.7 d + 485`.
    #[must_use]
    pub fn sum(cost: &'a Cost) -> Self {
        let form = Form::Sum;
        Self { cost, form }
    }

    /// The coefficient, the size and the fixed part as so much of the size.
    fn proportional(&self) -> Option<(f64, &str, f64)> {
        let fixed = self.cost.fixed();
        let mut growing = self.cost.terms().filter(|(term, _)| !term.is_one());
        let (term, by) = growing.next().filter(|_| growing.next().is_none())?;
        let factor = term.factors().next()?;
        if factor.exp != 0 || factor.halves != 2 || factor.logs != 0 {
            return None;
        }
        let single = term.sizes().count() == 1;
        (single && fixed > 0.0 && by > 0.0).then(|| (by, factor.name, fixed / by))
    }

    /// The fastest growing term first.
    fn write_sum(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut terms: Vec<_> = self.cost.terms().collect();
        terms.reverse();
        if terms.is_empty() {
            return out.write_str(&number(0.0));
        }
        for (at, (term, by)) in terms.into_iter().enumerate() {
            out.write_str(match (at, by < 0.0) {
                (0, false) => "",
                (0, true) => "−",
                (_, false) => " + ",
                (_, true) => " − ",
            })?;
            let by = number(by.abs());
            match by.as_str() {
                _ if term.is_one() => out.write_str(&by),
                "1" => write!(out, "{}", Factors::exact(term)),
                _ => write!(out, "{by} {}", Factors::exact(term)),
            }?;
        }
        Ok(())
    }
}

impl fmt::Display for Math<'_> {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        match (self.form, self.proportional()) {
            (Form::Product, Some((by, name, fixed))) if number(by) != "1" => {
                write!(out, "{}({name} + {})", number(by), number(fixed))
            }
            _ => self.write_sum(out),
        }
    }
}
