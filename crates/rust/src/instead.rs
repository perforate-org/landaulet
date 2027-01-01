//! Putting other values into an input, whatever it is made of.

#![expect(
    unsafe_code,
    reason = "nothing but the debug information says where the values of an input lie"
)]

use std::hint::black_box;

use landaulet_protocol::{Instead, Patch, Run};

/// The name of [`landaulet_input`].
pub(crate) const INPUT_MARKER: &str = "landaulet_input";

/// Shows an input to whoever watches the program, and puts into it what the run asks for.
#[inline]
pub(crate) fn put<I>(input: &mut I, run: &Run) {
    landaulet_input(&mut *input);
    if let Some(Instead::Bytes(patches)) = run.instead() {
        for patch in patches {
            write(std::ptr::from_mut(input).cast(), patch);
        }
        // As it is now: from here on nothing but the function is at work.
        landaulet_input(input);
    }
}

/// Where landaulet finds out by the type of the parameter what the input is made of.
#[inline(never)]
fn landaulet_input<I>(input: &mut I) {
    // The name keeps this apart from the same for another type, which would be the same code.
    black_box((std::any::type_name::<I>(), input));
}

fn write(input: *mut u8, (path, bytes): &Patch) {
    let Some((last, steps)) = path.split_last() else {
        return;
    };
    let on = |at: *mut u8, by: u64| at.wrapping_add(usize::try_from(by).unwrap_or(usize::MAX));
    let mut at = input;
    for step in steps {
        // SAFETY: `landaulet` takes the path from the type of this very input, along what its
        // pointers point to, and an input of the same sizes is the same each time.
        at = unsafe { on(at, *step).cast::<*mut u8>().read_unaligned() };
    }
    // SAFETY: As above. The bytes are values of the types that lie there, as many as there are.
    unsafe { on(at, *last).copy_from_nonoverlapping(bytes.as_ptr(), bytes.len()) };
}

#[cfg(test)]
mod tests {
    use landaulet_core::Case;
    use landaulet_protocol::{Instead, Part, Run};

    use super::put;

    #[test]
    fn a_patch_follows_what_points_on() {
        let mut input = (vec![[1_u8, 2], [3, 4]], 5);
        let start = std::ptr::from_ref(&input).addr();
        let pointer = input.0.as_ptr().addr();
        // Where in the vector the pointer lies is for the compiler to say.
        let words = size_of_val(&input.0) / size_of::<usize>();
        let first = std::ptr::from_ref(&input.0).addr() - start;
        // SAFETY: A vector is three words, all of them set.
        let held = unsafe { std::ptr::from_ref(&input.0).cast::<[usize; 3]>().read() };
        let at = held.iter().take(words).position(|word| *word == pointer);
        let at = first + at.unwrap_or_default() * size_of::<usize>();
        let at = u64::try_from(at).unwrap_or_default();
        let patches = vec![(vec![at, 1], vec![7]), (vec![at, 3], vec![8])];
        let run = Run::new(
            "f",
            Case::Average,
            Part::Work,
            1,
            [("n", 2.0)].into_iter().collect(),
        );
        put(&mut input, &run.with(Some(Instead::Bytes(patches))));
        assert_eq!(input, (vec![[1, 7], [3, 8]], 5));
    }
}
