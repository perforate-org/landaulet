//! Whether a convex combination of terms grows at least as fast as a target term in every size.

use super::Power;
use super::simplex::{LinearProgram, STRICT_EPS};

/// Exponents of the target and candidate terms for one size variable.
pub(super) struct Dimension {
    pub(super) term: Power,
    pub(super) terms: Vec<Power>,
}

/// Which lexicographic level a dimension is still allowed to exceed strictly.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Level {
    /// Still checking whether `exp > 0` is achievable.
    Exp,
    /// Tight on `exp` (`exp = 0`), checking whether `halves > 0` is achievable.
    Halves,
    /// Tight on both `exp` and `halves`, requiring `logs >= 0`.
    Logs,
}

impl Level {
    fn next(self) -> Option<Self> {
        match self {
            Self::Exp => Some(Self::Halves),
            Self::Halves => Some(Self::Logs),
            Self::Logs => None,
        }
    }
}

/// Whether non-negative weights summing to 1 exist such that the weighted mean of `terms` grows
/// at least as fast as `term` (lexicographically in `(exp, halves, logs)`) in every dimension.
pub(super) fn reaches(dimensions: &[Dimension]) -> bool {
    let Some(first) = dimensions.first() else {
        return true;
    };
    let count = first.terms.len();
    if count == 0 {
        return false;
    }
    let mut levels = vec![Level::Exp; dimensions.len()];
    loop {
        let Some(strict) = find_strict(dimensions, count, &levels) else {
            return false;
        };
        let mut changed = false;
        for (level, can_exceed) in levels.iter_mut().zip(&strict) {
            if !*can_exceed && let Some(tighter) = level.next() {
                *level = tighter;
                changed = true;
            }
        }
        if !changed {
            return true;
        }
    }
}

/// Finds which dimensions below `Level::Logs` can achieve strict excess at their active level.
/// Returns `None` if the current constraints are infeasible.
fn find_strict(dimensions: &[Dimension], count: usize, levels: &[Level]) -> Option<Vec<bool>> {
    let mut strict = vec![false; dimensions.len()];
    loop {
        let candidates: Vec<usize> = (0..dimensions.len())
            .filter(|&dim| {
                levels.get(dim).copied().unwrap_or(Level::Logs) != Level::Logs
                    && !strict.get(dim).copied().unwrap_or(false)
            })
            .collect();
        let solution = solve_step(dimensions, count, levels, &candidates)?;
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
/// `w >= 0`), enforcing `exp >= 0` on all dimensions, `halves >= 0` on `>= Halves`, `logs >= 0` on
/// `Logs`, and strict slack on each candidate's active level.
fn solve_step(
    dimensions: &[Dimension],
    count: usize,
    levels: &[Level],
    candidates: &[usize],
) -> Option<Vec<f64>> {
    let mut lp = LinearProgram::new(count.saturating_add(candidates.len()));
    let ones: Vec<(usize, f64)> = (0..count).map(|j| (j, 1.0)).collect();
    lp.add_eq(&ones, 1.0);

    for (dim_idx, dim) in dimensions.iter().enumerate() {
        let level = levels.get(dim_idx).copied().unwrap_or(Level::Logs);
        let slack_col = candidates
            .iter()
            .position(|&c| c == dim_idx)
            .map(|offset| count.saturating_add(offset));
        add_dimension_constraints(&mut lp, dim, level, slack_col);
    }
    for offset in 0..candidates.len() {
        lp.add_ineq(&[(count.saturating_add(offset), 1.0)], 1.0, 1.0);
    }
    let objective: Vec<(usize, f64)> = (0..candidates.len())
        .map(|offset| (count.saturating_add(offset), 1.0))
        .collect();
    lp.maximize(&objective)
}

fn add_dimension_constraints(
    lp: &mut LinearProgram,
    dim: &Dimension,
    level: Level,
    slack_col: Option<usize>,
) {
    let mut add = |active: Level, field: fn(Power) -> u32| {
        let mut coeffs = diff_coeffs(&dim.terms, dim.term, field);
        if level == active
            && let Some(col) = slack_col
        {
            coeffs.push((col, -1.0));
        }
        lp.add_ineq(&coeffs, -1.0, 0.0);
    };
    add(Level::Exp, |power| power.exp);
    if level >= Level::Halves {
        add(Level::Halves, |power| power.halves);
    }
    if level >= Level::Logs {
        let log_coeffs = diff_coeffs(&dim.terms, dim.term, |power| power.logs);
        lp.add_ineq(&log_coeffs, -1.0, 0.0);
    }
}

fn diff_coeffs(terms: &[Power], target: Power, field: fn(Power) -> u32) -> Vec<(usize, f64)> {
    let base = f64::from(field(target));
    terms
        .iter()
        .enumerate()
        .map(|(j, &power)| (j, f64::from(field(power)) - base))
        .collect()
}
