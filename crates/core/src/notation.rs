//! Numbers and terms as mathematics writes them: `1.95×10⁷`, `n² log₂ m`.

use std::fmt;

use crate::monomial::{Monomial, format_base};

/// The factors of a term: `n² log₂ m`, `2^n`.
pub(crate) struct Factors<'a> {
    term: &'a Monomial,
    log: &'static str,
}

impl<'a> Factors<'a> {
    pub(crate) fn exact(term: &'a Monomial) -> Self {
        Self {
            term, log: "log₂"
        }
    }

    /// The base of a logarithm makes no difference to an order.
    pub(crate) fn in_an_order(term: &'a Monomial) -> Self {
        Self { term, log: "log" }
    }
}

impl Factors<'_> {
    fn push_factor(
        &self,
        factor: crate::monomial::Factor<'_>,
        sizes: &mut Vec<String>,
        logs: &mut Vec<String>,
    ) {
        match factor.halves / 2 {
            0 => {}
            1 => sizes.push(factor.name.to_owned()),
            whole => sizes.push(format!("{}{}", factor.name, raised(&whole.to_string()))),
        }
        if factor.halves % 2 == 1 {
            sizes.push(format!("√{}", factor.name));
        }
        if factor.exp > 0 {
            sizes.push(format!("{}^{}", format_base(factor.exp), factor.name));
        }
        match factor.logs {
            0 => {}
            1 => logs.push(format!("{} {}", self.log, factor.name)),
            count => logs.push(format!(
                "({} {}){}",
                self.log,
                factor.name,
                raised(&count.to_string())
            )),
        }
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
        for factor in self.term.factors() {
            self.push_factor(factor, &mut sizes, &mut logs);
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
