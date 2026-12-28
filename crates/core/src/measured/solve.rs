//! Least squares over a few columns.

/// What is left of a value after taking away as much as this share of it is rounding.
const ROUNDING: f64 = 1e-9;

/// The coefficients that bring the sum of some columns closest to a target, one for each column.
///
/// A column that the ones before it already explain gets 0: `n * hit` beside `n` where every
/// input has the same `hit`.
pub(crate) struct Solution<'a> {
    columns: &'a [Vec<f64>],
    target: &'a [f64],
    directions: Vec<Direction>,
    /// What the columns do not explain of the target.
    left: Vec<f64>,
}

impl<'a> Solution<'a> {
    pub(crate) fn of(columns: &'a [Vec<f64>], target: &'a [f64]) -> Self {
        // Gram-Schmidt, each step on what the last one left, for the sake of the rounding.
        let mut directions: Vec<Direction> = Vec::new();
        let mut left = target.to_vec();
        for column in columns {
            let mut rest = column.clone();
            let mut along = Vec::new();
            for direction in &directions {
                let by = dot(&direction.unit, &rest);
                take(&mut rest, by, &direction.unit);
                along.push(by);
            }
            let length = dot(&rest, &rest).sqrt();
            let new = length > dot(column, column).sqrt() * ROUNDING;
            let scale = if new { 1.0 / length } else { 0.0 };
            for x in &mut rest {
                *x *= scale;
            }
            let of_target = dot(&rest, &left);
            take(&mut left, of_target, &rest);
            directions.push(Direction {
                unit: rest,
                along,
                scale,
                of_target,
            });
        }
        Self {
            columns,
            target,
            directions,
            left,
        }
    }

    pub(crate) fn coefficients(&self) -> Vec<f64> {
        // Back from the last column, whose direction no other column shares.
        let mut of_target: Vec<_> = self.directions.iter().map(|to| to.of_target).collect();
        let mut coefficients = Vec::new();
        for direction in self.directions.iter().rev() {
            let by = of_target.pop().unwrap_or_default() * direction.scale;
            take(&mut of_target, by, &direction.along);
            coefficients.push(by);
        }
        coefficients.reverse();
        coefficients
    }

    /// How far each value of the target is from what the solution without it says.
    ///
    /// What a value takes of its own guess is known from the directions, so it need not be solved
    /// again without each of them.
    pub(crate) fn misses(&self) -> impl ExactSizeIterator<Item = f64> {
        self.left.iter().enumerate().map(|(at, left)| {
            let units = self.directions.iter();
            let taken: f64 = units
                .filter_map(|direction| direction.unit.get(at))
                .map(|unit| unit * unit)
                .sum();
            let others = 1.0 - taken;
            if others > ROUNDING {
                left / others
            } else {
                self.miss_alone(at)
            }
        })
    }

    /// The miss of a value that some column needs, as nothing else tells it from the others. There
    /// are no more of those than columns.
    fn miss_alone(&self, at: usize) -> f64 {
        let without = |values: &[f64]| {
            let others = values.iter().enumerate().filter(|(other, _)| *other != at);
            others.map(|(_, value)| *value).collect::<Vec<_>>()
        };
        let columns: Vec<_> = self.columns.iter().map(|column| without(column)).collect();
        let by = Solution::of(&columns, &without(self.target)).coefficients();
        let here = |values: &[f64]| values.get(at).copied().unwrap_or_default();
        let guess: f64 = self
            .columns
            .iter()
            .zip(by)
            .map(|(column, by)| here(column) * by)
            .sum();
        here(self.target) - guess
    }
}

struct Direction {
    unit: Vec<f64>,
    /// The column's share in each direction before its own.
    along: Vec<f64>,
    /// 1 over the column's share in its own direction, or 0 if it has none.
    scale: f64,
    of_target: f64,
}

fn dot(a: &[f64], b: &[f64]) -> f64 {
    a.iter().zip(b).map(|(a, b)| a * b).sum()
}

fn take(from: &mut [f64], by: f64, unit: &[f64]) {
    for (x, unit) in from.iter_mut().zip(unit) {
        *x -= by * unit;
    }
}

#[cfg(test)]
mod tests {
    use super::Solution;

    #[test]
    fn finds_the_coefficients() {
        let ones = vec![1.0; 4];
        let n = vec![1.0, 2.0, 3.0, 4.0];
        let found = Solution::of(&[ones, n], &[5.0, 8.0, 11.0, 14.0]).coefficients();
        assert!(
            (found[0] - 2.0).abs() < 1e-9 && (found[1] - 3.0).abs() < 1e-9,
            "{found:?}"
        );
    }

    #[test]
    fn a_column_repeated_gets_nothing() {
        let n = vec![1.0, 2.0, 3.0];
        let found = Solution::of(&[n.clone(), n], &[2.0, 4.0, 6.0]).coefficients();
        assert!(
            (found[0] - 2.0).abs() < 1e-9 && found[1] == 0.0,
            "{found:?}"
        );
    }

    #[test]
    fn a_miss_is_that_of_the_solution_without_the_value() {
        let ones = vec![1.0; 5];
        let n = vec![1.0, 2.0, 3.0, 4.0, 50.0];
        let squares: Vec<_> = n.iter().map(|n| n * n).collect();
        // Only the last tells this one from the ones.
        let lone = vec![2.0, 2.0, 2.0, 2.0, 7.0];
        let target = [3.0, 9.0, 4.0, 1.0, 5.0];
        for columns in [
            vec![ones.clone()],
            vec![ones.clone(), n.clone()],
            vec![ones.clone(), n, squares],
            vec![ones, lone],
        ] {
            let whole = Solution::of(&columns, &target);
            for (at, miss) in whole.misses().enumerate() {
                let without = |values: &[f64]| [&values[..at], &values[at + 1..]].concat();
                let others: Vec<_> = columns.iter().map(|column| without(column)).collect();
                let by = Solution::of(&others, &without(&target)).coefficients();
                let guess: f64 = columns.iter().zip(by).map(|(c, by)| c[at] * by).sum();
                let again = target[at] - guess;
                assert!(
                    (miss - again).abs() < 1e-6 * again.abs().max(1.0),
                    "{columns:?} at {at}"
                );
            }
        }
    }
}
