//! Where to measure next.

use super::line::Line;
use super::peak::peaks;
use super::piece::{Piece, pieces, settled};
use super::point::Point;
use super::scatter;
use crate::sizes::{MissingSize, Sizes};

/// Where to measure next to learn where the growth changes and how the cost grows between: sizes
/// halfway between two of those measured, and first those right beside a size that costs more than
/// the ones around it. None once each part has a formula and the parts meet, unless a few
/// measurements follow one only loosely. The [`peaks`] do not
/// count for the formulas.
///
/// Only an input with one size that differs, always a whole number, can be measured between.
///
/// # Errors
///
/// When a measurement lacks a size that another has.
pub fn between(points: &[Point]) -> Result<Vec<Sizes>, MissingSize> {
    let (usual, _) = peaks(points);
    let (Some(line), Some(all)) = (Line::of(&usual), Line::of(points)) else {
        return Ok(Vec::new());
    };
    let mut bumps = line.beside_bumps();
    bumps.retain(|sizes| !all.has(sizes));
    if !bumps.is_empty() {
        return Ok(bumps);
    }
    let pieces = pieces(&usual)?;
    // A few that go up and down follow some formula about as closely.
    let few = usual.len() < scatter::FEWEST;
    let is_loose = few && settled(&pieces) && pieces.iter().any(Piece::is_loose);
    if settled(&pieces) && !is_loose {
        return Ok(Vec::new());
    }
    let mut wanted = Vec::new();
    for (low, high) in line.gaps() {
        // A change is found in steps of halves, growth in even steps of the logarithm.
        let changes = |piece: &Piece| line.size(piece.to()).total_cmp(&low).is_eq();
        let middle = if pieces.iter().any(changes) {
            f64::midpoint(low, high)
        } else {
            (low * high).sqrt()
        };
        let middle = middle.floor();
        let known = pieces.iter().any(|piece| piece.follows(&line, low, high));
        if (is_loose || !known) && low < middle && middle < high {
            wanted.push(line.at(middle));
        }
    }
    wanted.retain(|sizes| !all.has(sizes));
    Ok(wanted)
}

/// Where to measure next to learn whether the sizes measured are special: right beside them. Sizes
/// are often chosen to be powers of two, just where many a structure is full and grows.
///
/// It asks for the size after the largest, and if that costs something else, or no single formula
/// follows the measurements, for one beside each of them.
///
/// # Errors
///
/// When a measurement lacks a size that another has.
pub fn beside(points: &[Point]) -> Result<Vec<Sizes>, MissingSize> {
    let Some(line) = Line::of(points) else {
        return Ok(Vec::new());
    };
    if let Some(after) = line.after_the_largest() {
        return Ok(vec![after]);
    }
    if !line.jumps() && settled(&pieces(points)?) {
        return Ok(Vec::new());
    }
    Ok(line.beside_each())
}

/// Where to measure next to learn what the sizes at which a function costs more have in common, given
/// those of all that were measured: two in a row between each and the next. If they cost the usual,
/// the sizes are special; if one of them does not, it may be a remainder that matters.
///
/// Nothing if the usual are both even and odd: then it is not that.
#[must_use]
pub fn apart(usual: &[Point], peaks: &[Point]) -> Vec<Sizes> {
    let Some(line) = Line::of(peaks) else {
        return Vec::new();
    };
    let is_even = |point: &&Point| line.size(point.sizes()).rem_euclid(2.0) <= 0.0;
    let even = usual.iter().filter(is_even).count();
    if even > 1 && usual.len().saturating_sub(even) > 1 {
        return Vec::new();
    }
    let mut wanted = Vec::new();
    for (low, high) in line.gaps() {
        let middle = (low * high).sqrt().floor();
        let both = [middle, middle + 1.0].into_iter();
        let both = both.filter(|size| low < *size && *size < high);
        wanted.extend(both.map(|size| line.at(size)));
    }
    wanted
}
