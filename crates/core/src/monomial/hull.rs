//! Whether a convex combination of terms grows at least as fast as a target term in every size.

use super::Power;
use super::simplex::{LinearProgram, STRICT_EPS};

/// Exponents of the target and candidate terms for one size variable.
pub(super) struct Dimension {
    pub(super) term: Power,
    pub(super) terms: Vec<Power>,
}

/// Whether non-negative weights summing to 1 exist such that the weighted mean of `terms` grows
/// at least as fast as `term` (lexicographically in `(halves, logs)`) in every dimension.
pub(super) fn reaches(dimensions: &[Dimension]) -> bool {
    let Some(first) = dimensions.first() else {
        return true;
    };
    let count = first.terms.len();
    if count == 0 {
        return false;
    }
    // Variables that must hold with equality in `halves` (and therefore need `logs >= 0`).
    let mut tight = vec![false; dimensions.len()];
    loop {
        let Some(strict) = find_strict_halves(dimensions, count, &tight) else {
            return false;
        };
        let mut changed = false;
        for (is_tight, can_exceed) in tight.iter_mut().zip(&strict) {
            if !*is_tight && !*can_exceed {
                *is_tight = true;
                changed = true;
            }
        }
        if !changed {
            return true;
        }
    }
}

/// Under `halves >= 0` for all dimensions and `logs >= 0` for `tight` dimensions, finds which
/// non-tight dimensions can achieve `halves > 0`. Returns `None` if the constraints are infeasible.
fn find_strict_halves(dimensions: &[Dimension], count: usize, tight: &[bool]) -> Option<Vec<bool>> {
    let mut strict = vec![false; dimensions.len()];
    loop {
        let candidates: Vec<usize> = (0..dimensions.len())
            .filter(|&dim| {
                !tight.get(dim).copied().unwrap_or(false)
                    && !strict.get(dim).copied().unwrap_or(false)
            })
            .collect();
        let solution = solve_step(dimensions, count, tight, &candidates)?;
        let mut improved = false;
        for (offset, &dim) in candidates.iter().enumerate() {
            let value = solution
                .get(count.saturating_add(offset))
                .copied()
                .unwrap_or(0.0);
            if value > STRICT_EPS
                && let Some(slot) = strict.get_mut(dim)
            {
                *slot = true;
                improved = true;
            }
        }
        if !improved {
            return Some(strict);
        }
    }
}

/// Maximizes the sum of slack variables over `candidates` under convex weights `w` (`sum(w) = 1`,
/// `w >= 0`), enforcing `halves >= slack` on `candidates`, `halves >= 0` on all dimensions, and
/// `logs >= 0` on `tight` dimensions.
fn solve_step(
    dimensions: &[Dimension],
    count: usize,
    tight: &[bool],
    candidates: &[usize],
) -> Option<Vec<f64>> {
    let mut lp = LinearProgram::new(count.saturating_add(candidates.len()));
    let ones: Vec<(usize, f64)> = (0..count).map(|j| (j, 1.0)).collect();
    lp.add_eq(&ones, 1.0);

    for (dim_idx, dim) in dimensions.iter().enumerate() {
        let mut coeffs = diff_coeffs(&dim.terms, dim.term, |power| power.halves);
        if let Some(offset) = candidates.iter().position(|&c| c == dim_idx) {
            coeffs.push((count.saturating_add(offset), -1.0));
        }
        lp.add_ineq(&coeffs, -1.0, 0.0);
        if tight.get(dim_idx).copied().unwrap_or(false) {
            let log_coeffs = diff_coeffs(&dim.terms, dim.term, |power| power.logs);
            lp.add_ineq(&log_coeffs, -1.0, 0.0);
        }
    }
    for offset in 0..candidates.len() {
        lp.add_ineq(&[(count.saturating_add(offset), 1.0)], 1.0, 1.0);
    }
    let objective: Vec<(usize, f64)> = (0..candidates.len())
        .map(|offset| (count.saturating_add(offset), 1.0))
        .collect();
    lp.maximize(&objective)
}

fn diff_coeffs(terms: &[Power], target: Power, field: fn(Power) -> u32) -> Vec<(usize, f64)> {
    let base = f64::from(field(target));
    terms
        .iter()
        .enumerate()
        .map(|(j, &power)| (j, f64::from(field(power)) - base))
        .collect()
}
