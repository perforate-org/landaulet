//! Costs as mathematics writes them: `9 n log₂ n + 14`.

use std::fmt;

use crate::cost::Cost;
use crate::monomial::Monomial;

/// A cost for a person to read; [`Cost`]'s own `Display` can be read back as a formula.
#[derive(Clone, Copy, Debug)]
pub struct Math<'a>(&'a Cost);

impl Cost {
    /// The cost as mathematics writes it. Where it grows in proportion to one size, the
    /// coefficient is taken out, so that the fixed part shows as so much input: `21.7(d + 22.4)`.
    #[must_use]
    pub fn math(&self) -> Math<'_> {
        Math(self)
    }

    /// The cost as mathematics writes it, always as a sum of terms: `21.7 d + 485`.
    #[must_use]
    pub fn sum(&self) -> String {
        let mut terms: Vec<_> = self.terms().collect();
        terms.reverse();
        if terms.is_empty() {
            return number(0.0);
        }
        let shown = terms.iter().enumerate().map(|(at, (term, by))| {
            let sign = match (at, *by < 0.0) {
                (0, false) => "",
                (0, true) => "−",
                (_, false) => " + ",
                (_, true) => " − ",
            };
            let by = number(by.abs());
            match by.as_str() {
                _ if term.is_one() => format!("{sign}{by}"),
                "1" => format!("{sign}{}", Factors::exact(term)),
                _ => format!("{sign}{by} {}", Factors::exact(term)),
            }
        });
        shown.collect()
    }

    /// The coefficient, the size and the fixed part as so much of the size.
    fn proportional(&self) -> Option<(f64, &str, f64)> {
        let fixed = self.fixed();
        let mut growing = self.terms().filter(|(term, _)| !term.is_one());
        let (term, by) = growing.next().filter(|_| growing.next().is_none())?;
        let (name, 2, 0) = term.factors().next()? else {
            return None;
        };
        let single = term.sizes().count() == 1;
        (single && fixed > 0.0 && by > 0.0).then(|| (by, name, fixed / by))
    }
}

impl fmt::Display for Math<'_> {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.0.proportional() {
            Some((by, name, fixed)) if number(by) != "1" => {
                write!(out, "{}({name} + {})", number(by), number(fixed))
            }
            _ => out.write_str(&self.0.sum()),
        }
    }
}

/// The factors of a term: `n² log₂ m`.
pub(crate) struct Factors<'a> {
    term: &'a Monomial,
    log: &'static str,
}

impl<'a> Factors<'a> {
    fn exact(term: &'a Monomial) -> Self {
        Self {
            term, log: "log₂"
        }
    }

    /// The base of a logarithm makes no difference to an order.
    pub(crate) fn in_an_order(term: &'a Monomial) -> Self {
        Self { term, log: "log" }
    }
}

impl fmt::Display for Factors<'_> {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.term.is_one() {
            return out.write_str("1");
        }
        // The logarithms last, as in `m n log n`.
        let mut sizes = Vec::new();
        let mut logs = Vec::new();
        for (name, halves, log) in self.term.factors() {
            match halves / 2 {
                0 => {}
                1 => sizes.push(name.to_owned()),
                whole => sizes.push(format!("{name}{}", raised(&whole.to_string()))),
            }
            if halves % 2 == 1 {
                sizes.push(format!("√{name}"));
            }
            match log {
                0 => {}
                1 => logs.push(format!("{} {name}", self.log)),
                _ => logs.push(format!("({} {name}){}", self.log, raised(&log.to_string()))),
            }
        }
        out.write_str(&sizes.join(" · "))?;
        if !(sizes.is_empty() || logs.is_empty()) {
            out.write_str(" ")?;
        }
        out.write_str(&logs.join(" · "))
    }
}

/// A number to three digits, or to the whole number where that has more. One that is very large or
/// small has a power of ten: `1.95×10⁷`.
#[must_use]
pub fn number(number: f64) -> String {
    let size = number.abs();
    if !number.is_finite() || size.to_bits() == 0 || (0.001..1e6).contains(&size) {
        return if number < 0.0 {
            format!("−{}", three_digits(size))
        } else {
            three_digits(number)
        };
    }
    let shown = format!("{number:.2e}").replace('-', "−");
    let (digits, power) = shown.split_once('e').unwrap_or((&shown, "0"));
    let digits = digits.trim_end_matches('0').trim_end_matches('.');
    format!("{digits}×10{}", raised(power))
}

fn raised(digits: &str) -> String {
    let raise = |c| match c {
        '0' => '⁰',
        '1' => '¹',
        '2' => '²',
        '3' => '³',
        '4' => '⁴',
        '5' => '⁵',
        '6' => '⁶',
        '7' => '⁷',
        '8' => '⁸',
        '9' => '⁹',
        '−' => '⁻',
        other => other,
    };
    digits.chars().map(raise).collect()
}

/// A number of 0 or more to three digits, or to the whole number where that has more.
pub(crate) fn three_digits(number: f64) -> String {
    let mut digits = 0;
    let mut least = 100.0;
    while number < least && digits < 15 {
        digits += 1;
        least /= 10.0;
    }
    let shown = format!("{number:.digits$}");
    if !shown.contains('.') {
        return shown;
    }
    let short = shown.trim_end_matches('0').trim_end_matches('.');
    short.to_owned()
}
