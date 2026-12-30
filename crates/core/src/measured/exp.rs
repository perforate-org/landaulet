//! Branching-factor estimation for exponential costs (`a * b^n + c` and `a * n * b^n + c`).

use super::point::Point;
use crate::monomial::{EXP_SCALE, Monomial, round_u32};

/// Minimum bits of exponential growth across the measured range (`2^3 = 8x`).
///
/// Prevents a tiny `b = 1 + eps` from mimicking linear or polynomial growth via its Taylor series.
const MIN_DOUBLINGS: f64 = 3.0;

/// Maximum `log2(b) * max_size` allowed so `b^n` stays well below `f64::MAX`.
const MAX_EXPONENT: f64 = 500.0;

/// Golden ratio conjugate `(sqrt(5) - 1) / 2`.
const PHI: f64 = 0.618_033_988_749_894_9;

/// Number of golden-section iterations (`PHI^22 < 2.6e-5`, finer than 3-decimal base rounding).
const SEARCH_STEPS: usize = 22;

/// Exponential model shape: `b^n` or `n * b^n`.
#[derive(Clone, Copy)]
enum Form {
    Pure,
    Linear,
}

impl Form {
    fn prefix(self, name: &str) -> Monomial {
        match self {
            Self::Pure => Monomial::one(),
            Self::Linear => Monomial::size(name),
        }
    }
}

/// Estimates plausible exponential candidate terms (`b^n` and `n * b^n`) for a single varying size.
pub(super) fn candidates(
    points: &[Point],
    name: &str,
    max_error: f64,
    score: impl Fn(&Monomial) -> f64,
) -> Vec<Monomial> {
    let mut pairs: Vec<(f64, f64)> = points
        .iter()
        .filter_map(|point| Some((point.sizes().get(name)?, point.cost())))
        .filter(|(size, cost)| size.is_finite() && cost.is_finite())
        .collect();
    pairs.sort_by(|a, b| a.0.total_cmp(&b.0));
    let (Some(&(min_size, _)), Some(&(max_size, _))) = (pairs.first(), pairs.last()) else {
        return Vec::new();
    };
    let span = max_size - min_size;
    if span <= 0.0 {
        return Vec::new();
    }
    let bounds = (MIN_DOUBLINGS / span, MAX_EXPONENT / max_size.max(1.0));
    if bounds.0 >= bounds.1 {
        return Vec::new();
    }
    let search = Search {
        pairs: &pairs,
        name,
        bounds,
        max_error,
        score,
    };
    let mut out = Vec::new();
    let mut pure_err = f64::INFINITY;
    if let Some((term, err)) = search.fit(Form::Pure) {
        pure_err = err;
        out.push(term);
    }
    if pure_err > 0.001
        && let Some((term, _)) = search.fit(Form::Linear)
    {
        out.push(term);
    }
    out
}

struct Search<'a, F> {
    pairs: &'a [(f64, f64)],
    name: &'a str,
    bounds: (f64, f64),
    max_error: f64,
    score: F,
}

impl<F: Fn(&Monomial) -> f64> Search<'_, F> {
    fn fit(&self, form: Form) -> Option<(Monomial, f64)> {
        let prefix = form.prefix(self.name);
        let eval = |rate: f64| -> f64 {
            let Some(exp) = round_u32(rate * f64::from(EXP_SCALE)) else {
                return f64::INFINITY;
            };
            if exp == 0 {
                return f64::INFINITY;
            }
            (self.score)(&prefix.times(&Monomial::exp_rate(self.name, exp)))
        };
        let seeds = rate_seeds(self.pairs, form, self.bounds);
        let seed = seeds
            .into_iter()
            .min_by(|&a, &b| eval(a).total_cmp(&eval(b)))?;
        let low = (seed * 0.5).max(self.bounds.0);
        let high = (seed * 2.0).min(self.bounds.1);
        let (rate, err) = golden_section(low, high, eval);
        if err > self.max_error {
            return None;
        }
        let base = (rate.exp2() * 1000.0).round() / 1000.0;
        if base <= 1.0 || base.log2() < self.bounds.0 {
            return None;
        }
        Some((prefix.times(&Monomial::exp(self.name, base)?), err))
    }
}

fn rate_seeds(pairs: &[(f64, f64)], form: Form, bounds: (f64, f64)) -> Vec<f64> {
    let positive: Vec<(f64, f64)> = pairs
        .iter()
        .copied()
        .filter(|&(size, cost)| cost > 0.0 && (matches!(form, Form::Pure) || size > 0.0))
        .map(|(size, cost)| {
            let scaled = match form {
                Form::Pure => cost,
                Form::Linear => cost / size,
            };
            (size, scaled.log2())
        })
        .collect();
    let mid = positive.len() / 2;
    let mut seeds = Vec::new();
    for slice in [positive.as_slice(), positive.get(mid..).unwrap_or(&[])] {
        if let Some(slope) = slope(slice)
            && slope > 0.0
        {
            seeds.push(slope.clamp(bounds.0, bounds.1));
        }
    }
    if seeds.is_empty() {
        seeds.push((bounds.0 * bounds.1).sqrt());
    }
    seeds
}

fn slope(pairs: &[(f64, f64)]) -> Option<f64> {
    let count = u32::try_from(pairs.len()).ok()?;
    if count < 2 {
        return None;
    }
    let n = f64::from(count);
    let mean_x = pairs.iter().map(|(x, _)| *x).sum::<f64>() / n;
    let mean_y = pairs.iter().map(|(_, y)| *y).sum::<f64>() / n;
    let num: f64 = pairs
        .iter()
        .map(|(x, y)| (*x - mean_x) * (*y - mean_y))
        .sum();
    let den: f64 = pairs.iter().map(|(x, _)| (*x - mean_x).powi(2)).sum();
    (den > 0.0).then_some(num / den)
}

fn golden_section(mut low: f64, mut high: f64, mut eval: impl FnMut(f64) -> f64) -> (f64, f64) {
    let mut x1 = high - PHI * (high - low);
    let mut x2 = low + PHI * (high - low);
    let mut f1 = eval(x1);
    let mut f2 = eval(x2);
    for _ in 0..SEARCH_STEPS {
        if f1 < f2 {
            high = x2;
            x2 = x1;
            f2 = f1;
            x1 = high - PHI * (high - low);
            f1 = eval(x1);
        } else {
            low = x1;
            x1 = x2;
            f1 = f2;
            x2 = low + PHI * (high - low);
            f2 = eval(x2);
        }
    }
    if f1 <= f2 { (x1, f1) } else { (x2, f2) }
}
