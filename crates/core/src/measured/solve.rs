//! Least squares over a few columns.

/// The coefficients that bring the sum of the columns closest to `target`, one for each column.
///
/// A column that the ones before it already explain gets 0: `n * hit` beside `n` where every
/// input has the same `hit`.
pub(crate) fn least_squares(columns: &[Vec<f64>], target: &[f64]) -> Vec<f64> {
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
        let new = length > dot(column, column).sqrt() * 1e-9;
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
    // Back from the last column, whose direction no other column shares.
    let mut coefficients = Vec::new();
    while let Some(last) = directions.pop() {
        let by = last.of_target * last.scale;
        for (direction, along) in directions.iter_mut().zip(&last.along) {
            direction.of_target -= by * along;
        }
        coefficients.push(by);
    }
    coefficients.reverse();
    coefficients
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
    use super::least_squares;

    #[test]
    fn finds_the_coefficients() {
        let ones = vec![1.0; 4];
        let n = vec![1.0, 2.0, 3.0, 4.0];
        let found = least_squares(&[ones, n], &[5.0, 8.0, 11.0, 14.0]);
        assert!(
            (found[0] - 2.0).abs() < 1e-9 && (found[1] - 3.0).abs() < 1e-9,
            "{found:?}"
        );
    }

    #[test]
    fn a_column_repeated_gets_nothing() {
        let n = vec![1.0, 2.0, 3.0];
        let found = least_squares(&[n.clone(), n], &[2.0, 4.0, 6.0]);
        assert!(
            (found[0] - 2.0).abs() < 1e-9 && found[1] == 0.0,
            "{found:?}"
        );
    }
}
