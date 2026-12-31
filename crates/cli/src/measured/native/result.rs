//! Where functions return values.

use super::debug::{Function, Language};
use super::process::Process;
use super::registers::{RAX, RDX, XMM0};
use super::types::{Kind, Scalar, Types};

/// The most bytes that come back in registers.
const MOST: u64 = 16;

/// The bytes of what a function returned, when it just has. `to` is where the
/// caller asked to put what does not fit there.
pub(super) fn returned(
    function: &Function,
    types: &Types,
    to: u64,
    process: &Process,
) -> Option<Vec<u8>> {
    let of = function.result?;
    let size = types.size(of);
    if size > MOST {
        return process.read(to, size);
    }
    let registers = process.registers()?;
    let parts = match (function.language, types.scalars(of)) {
        (Language::Rust, Some(scalars)) if scalars.len() <= 2 => scalars,
        (Language::Rust, _) => words(size, &[]),
        (Language::C, scalars) => words(size, &scalars.unwrap_or_default()),
    };
    let (mut whole, mut floats) = ([RAX, RDX].into_iter(), XMM0..);
    let mut bytes = vec![0; usize::try_from(size).ok()?];
    for part in parts.iter().flat_map(halves) {
        let register = if part.kind == Kind::Float {
            floats.next()?
        } else {
            whole.next()?
        };
        let held = registers.get(register)?.to_le_bytes();
        let from = usize::try_from(part.at).ok()?;
        let long = usize::try_from(part.size).ok()?;
        let place = bytes.get_mut(from..from.checked_add(long)?)?;
        place.copy_from_slice(held.get(..long)?);
    }
    Some(bytes)
}

/// The value in parts of 8 bytes, each a float only if all in it are.
fn words(size: u64, scalars: &[Scalar]) -> Vec<Scalar> {
    let parts = (0..size).step_by(8);
    parts
        .map(|at| {
            let mut within = scalars
                .iter()
                .filter(|it| (at..at.saturating_add(8)).contains(&it.at))
                .peekable();
            let is_float = within.peek().is_some() && within.all(|it| it.kind == Kind::Float);
            Scalar {
                at,
                size: size.saturating_sub(at).min(8),
                kind: if is_float { Kind::Float } else { Kind::Integer },
            }
        })
        .collect()
}

/// A number of 16 bytes takes two registers.
fn halves(scalar: &Scalar) -> Vec<Scalar> {
    let half = |at| Scalar {
        at,
        size: 8,
        kind: Kind::Integer,
    };
    if scalar.size == MOST {
        vec![half(scalar.at), half(scalar.at.saturating_add(8))]
    } else {
        vec![*scalar]
    }
}

#[cfg(test)]
mod tests {
    use super::{Kind, Scalar, words};

    #[test]
    fn c_returns_what_has_no_whole_number_in_it_as_a_float() {
        let scalar = |at, size, kind| Scalar { at, size, kind };
        let of = [
            scalar(0, 4, Kind::Float),
            scalar(4, 4, Kind::Integer),
            scalar(8, 4, Kind::Float),
        ];
        let words = words(12, &of);
        let told: Vec<_> = words.iter().map(|it| (it.at, it.size, it.kind)).collect();
        assert_eq!(told, [(0, 8, Kind::Integer), (8, 4, Kind::Float)]);
    }
}
