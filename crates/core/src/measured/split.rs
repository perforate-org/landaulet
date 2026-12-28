//! Telling inputs apart by a remainder where the cost differs with it.

use super::line::Line;
use super::piece::{pieces, settled};
use super::point::{Point, varying};
use crate::declared::class::Class;
use crate::monomial::MissingSize;

/// The divisors to look at: that of even and odd, and those of steps that handle a few elements at
/// a time.
const DIVISORS: [u16; 4] = [2, 3, 4, 8];

/// Fewer inputs than this in a class say too little of it.
const FEWEST: usize = 5;

/// How many of these must be far from any power of two, where many a structure is full: those are
/// all even.
const ORDINARY: usize = 3;

/// The classes, by the remainder of the size, that each have one formula, where no formula follows
/// all the measurements. None if there are no such classes, or too few inputs to tell.
///
/// # Errors
///
/// When a measurement lacks a size that another has.
pub fn split(points: &[Point]) -> Result<Vec<Class>, MissingSize> {
    let varying = varying(points);
    let [name] = varying.as_slice() else {
        return Ok(Vec::new());
    };
    if Line::of(points).is_none() || settled(&pieces(points)?) {
        return Ok(Vec::new());
    }
    let is_ordinary = |point: &&Point| point.sizes().get(name).is_some_and(is_ordinary);
    'divisors: for divisor in DIVISORS {
        let classes: Vec<_> = Class::all(name, divisor).collect();
        for class in &classes {
            let of_class = points.iter().filter(|point| class.has(point.sizes()));
            let of_class: Vec<_> = of_class.cloned().collect();
            let ordinary = of_class.iter().filter(is_ordinary).count();
            if of_class.len() < FEWEST || ordinary < ORDINARY || !settled(&pieces(&of_class)?) {
                continue 'divisors;
            }
        }
        return Ok(classes);
    }
    Ok(Vec::new())
}

/// Whether a size is more than one away from a power of two.
fn is_ordinary(size: f64) -> bool {
    let nearest = size.max(1.0).log2().round().exp2();
    (size - nearest).abs() > 1.0
}
