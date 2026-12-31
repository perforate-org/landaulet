//! Telling a single dear size from growth.

use super::fit::Fit;
use super::line::{Line, PEAK};
use super::piece::{Piece, pieces};
use super::point::Point;
use super::scatter::is_scattered;

/// Splits off the peaks: measurements at a single size that cost more than those right before and
/// right after it, or before it where it is the last of a part of the range, as where a structure
/// is full and moves. They say what one call can cost, not how the cost grows.
///
/// Among small sizes, and wherever a cost grows exponentially, one step is growth enough to look
/// like that. So the last is no peak where a formula that the others follow leads up to it. Nor is any
/// where the others go up and down as well.
#[must_use]
pub fn peaks(points: &[Point]) -> (Vec<Point>, Vec<Point>) {
    let Some(line) = Line::of(points) else {
        return (points.to_vec(), Vec::new());
    };
    let (dear, mut usual): (Vec<_>, Vec<_>) = points
        .iter()
        .cloned()
        .partition(|point| line.is_dear(point));
    let (grown, peaks): (Vec<_>, Vec<_>) = dear
        .into_iter()
        .partition(|point| line.is_largest(point) && leads_to(&usual, point));
    usual.extend(grown);
    // Where the others go up and down too, the dear ones are nothing special.
    if is_scattered(&usual) {
        return (points.to_vec(), Vec::new());
    }
    (usual, peaks)
}

/// Whether a formula that the largest of the measurements follow costs about as much at one more.
fn leads_to(points: &[Point], next: &Point) -> bool {
    let reaches = |fit: &Fit| {
        let cost = fit.cost().eval(next.sizes());
        cost.is_ok_and(|cost| next.cost() <= cost * PEAK)
    };
    let pieces = pieces(points).unwrap_or_default();
    let largest = pieces.last().map(Piece::shape);
    largest.is_some_and(|shape| shape.allowed().iter().any(reaches))
}
