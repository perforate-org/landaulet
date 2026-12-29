//! Small two-phase simplex solver in standard form `A x = b, x >= 0` (`b >= 0`).

const EPS: f64 = 1e-9;
pub(super) const STRICT_EPS: f64 = 1e-7;
const MAX_PIVOTS: usize = 512;

/// A linear program over non-negative variables `x >= 0` with non-negative right-hand sides.
pub(super) struct LinearProgram {
    vars: usize,
    rows: Vec<Vec<f64>>,
    rhs: Vec<f64>,
}

impl LinearProgram {
    pub(super) fn new(vars: usize) -> Self {
        Self {
            vars,
            rows: Vec::new(),
            rhs: Vec::new(),
        }
    }

    pub(super) fn add_eq(&mut self, coeffs: &[(usize, f64)], rhs: f64) {
        let mut row = vec![0.0; self.vars];
        for &(col, value) in coeffs {
            if let Some(cell) = row.get_mut(col) {
                *cell += value;
            }
        }
        self.rows.push(row);
        self.rhs.push(rhs);
    }

    pub(super) fn add_ineq(&mut self, coeffs: &[(usize, f64)], slack_sign: f64, rhs: f64) {
        let slack = self.vars;
        self.vars = self.vars.saturating_add(1);
        for row in &mut self.rows {
            row.push(0.0);
        }
        let mut all = coeffs.to_vec();
        all.push((slack, slack_sign));
        self.add_eq(&all, rhs);
    }

    /// Maximizes `objective` over `A x = b, x >= 0`. Returns `None` if infeasible.
    pub(super) fn maximize(self, objective: &[(usize, f64)]) -> Option<Vec<f64>> {
        let mut tableau = Tableau::phase_one(&self)?;
        tableau.solve()?;
        if tableau.objective_value() > STRICT_EPS {
            return None;
        }
        tableau.prepare_phase_two(self.vars, objective);
        tableau.solve()?;
        Some(tableau.primal(self.vars))
    }
}

struct Tableau {
    /// Constraint rows followed by the objective row; last column is RHS.
    grid: Vec<Vec<f64>>,
    basis: Vec<usize>,
    cols: usize,
}

impl Tableau {
    fn phase_one(lp: &LinearProgram) -> Option<Self> {
        let m = lp.rows.len();
        let cols = lp.vars.saturating_add(m);
        let mut grid = Vec::with_capacity(m.saturating_add(1));
        let mut basis = Vec::with_capacity(m);
        for (i, (src, &rhs)) in lp.rows.iter().zip(&lp.rhs).enumerate() {
            let mut row = vec![0.0; cols.saturating_add(1)];
            for (dst, &val) in row.iter_mut().zip(src) {
                *dst = val;
            }
            let art = lp.vars.saturating_add(i);
            *row.get_mut(art)? = 1.0;
            *row.last_mut()? = rhs;
            grid.push(row);
            basis.push(art);
        }
        grid.push(phase_one_objective(&grid, lp.vars, cols));
        Some(Self { grid, basis, cols })
    }

    fn prepare_phase_two(&mut self, orig_vars: usize, objective: &[(usize, f64)]) {
        self.drive_out_artificials(orig_vars);
        let mut new_grid: Vec<Vec<f64>> = self
            .grid
            .iter()
            .take(self.basis.len())
            .map(|row| {
                let mut trimmed = row.get(..orig_vars).unwrap_or_default().to_vec();
                trimmed.push(row.last().copied().unwrap_or(0.0));
                trimmed
            })
            .collect();
        let mut obj = vec![0.0; orig_vars.saturating_add(1)];
        for &(col, coef) in objective {
            if let Some(cell) = obj.get_mut(col) {
                *cell += coef;
            }
        }
        eliminate_basis(&mut obj, &new_grid, &self.basis);
        new_grid.push(obj);
        self.grid = new_grid;
        self.cols = orig_vars;
    }

    fn drive_out_artificials(&mut self, orig_vars: usize) {
        for row_idx in 0..self.basis.len() {
            let is_art = self.basis.get(row_idx).copied().unwrap_or(0) >= orig_vars;
            let pivot_col = is_art
                .then(|| {
                    self.grid
                        .get(row_idx)?
                        .iter()
                        .take(orig_vars)
                        .position(|&val| val.abs() > EPS)
                })
                .flatten();
            if let Some(col) = pivot_col {
                self.pivot(row_idx, col);
            }
        }
    }

    fn solve(&mut self) -> Option<()> {
        for _ in 0..MAX_PIVOTS {
            let Some(enter) = self.entering_col() else {
                return Some(());
            };
            let leave = self.leaving_row(enter)?;
            self.pivot(leave, enter);
        }
        None
    }

    fn entering_col(&self) -> Option<usize> {
        self.grid
            .last()?
            .iter()
            .take(self.cols)
            .position(|&reduced| reduced > EPS)
    }

    fn leaving_row(&self, enter: usize) -> Option<usize> {
        let candidates = self
            .basis
            .iter()
            .enumerate()
            .filter_map(|(row_idx, &basic)| {
                let row = self.grid.get(row_idx)?;
                let coeff = row.get(enter).copied().filter(|&c| c > EPS)?;
                let ratio = row.last().copied().unwrap_or(0.0).max(0.0) / coeff;
                Some((row_idx, ratio, basic))
            });
        candidates
            .min_by(|a, b| {
                let cmp = a.1.total_cmp(&b.1);
                if (a.1 - b.1).abs() <= EPS {
                    a.2.cmp(&b.2)
                } else {
                    cmp
                }
            })
            .map(|(row_idx, _, _)| row_idx)
    }

    fn pivot(&mut self, leave: usize, enter: usize) {
        let pivot_val = self
            .grid
            .get(leave)
            .and_then(|row| row.get(enter))
            .copied()
            .unwrap_or(1.0);
        if let Some(row) = self.grid.get_mut(leave) {
            scale_row(row, 1.0 / pivot_val);
        }
        let pivot_row = self.grid.get(leave).cloned().unwrap_or_default();
        for (idx, row) in self.grid.iter_mut().enumerate() {
            if idx != leave {
                eliminate_row(row, &pivot_row, enter);
            }
        }
        if let Some(slot) = self.basis.get_mut(leave) {
            *slot = enter;
        }
    }

    fn objective_value(&self) -> f64 {
        self.grid
            .last()
            .and_then(|row| row.last())
            .copied()
            .unwrap_or(0.0)
    }

    fn primal(&self, orig_vars: usize) -> Vec<f64> {
        let mut values = vec![0.0; orig_vars];
        for (row_idx, &basic) in self.basis.iter().enumerate() {
            if let Some(slot) = values.get_mut(basic) {
                *slot = self
                    .grid
                    .get(row_idx)
                    .and_then(|row| row.last())
                    .copied()
                    .unwrap_or(0.0);
            }
        }
        values
    }
}

fn phase_one_objective(grid: &[Vec<f64>], orig_vars: usize, cols: usize) -> Vec<f64> {
    let mut obj = vec![0.0; cols.saturating_add(1)];
    for row in grid {
        for (dst, &val) in obj.iter_mut().zip(row) {
            *dst += val;
        }
    }
    for cell in obj
        .iter_mut()
        .skip(orig_vars)
        .take(cols.saturating_sub(orig_vars))
    {
        *cell = 0.0;
    }
    obj
}

fn eliminate_basis(obj: &mut [f64], grid: &[Vec<f64>], basis: &[usize]) {
    for (row_idx, &basic_col) in basis.iter().enumerate() {
        let factor = obj.get(basic_col).copied().unwrap_or(0.0);
        if factor.abs() > EPS
            && let Some(row) = grid.get(row_idx)
        {
            for (dst, &val) in obj.iter_mut().zip(row) {
                *dst -= factor * val;
            }
        }
    }
}

fn scale_row(row: &mut [f64], factor: f64) {
    for cell in row {
        *cell *= factor;
    }
}

fn eliminate_row(row: &mut [f64], pivot_row: &[f64], enter: usize) {
    let factor = row.get(enter).copied().unwrap_or(0.0);
    if factor.abs() > EPS {
        for (cell, &p) in row.iter_mut().zip(pivot_row) {
            *cell -= factor * p;
        }
    }
}
