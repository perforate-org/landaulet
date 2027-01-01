//! Functions that are given a secret: some do the same whatever it is, and others give it away by what
//! they do. landaulet finds out which.
//!
//! ```sh
//! cargo landaulet measure --package landaulet-cli --example secrets
//! ```

use std::hint::black_box;
use std::process::ExitCode;

use landaulet::{Bench, Declared, Measured, Points, Sizes, Suite, cost, of};

/// Stops at the first byte that is wrong: who tries one after the other finds them all.
#[cost(n, constant_time: key)]
#[inline(never)]
fn equal_up_to_the_first_other(key: &[u8], guess: &[u8]) -> bool {
    key.iter().zip(guess).all(|(a, b)| black_box(a) == b)
}

/// The same by the standard library.
#[cost(n, constant_time: key)]
#[inline(never)]
fn equal_slices(key: &[u8], guess: &[u8]) -> bool {
    key == guess
}

/// Looks at all bytes, whatever they are.
#[cost(n, constant_time: key)]
#[inline(never)]
fn equal_in_all(key: &[u8], guess: &[u8]) -> bool {
    let differ = key.iter().zip(guess);
    differ.fold(0, |all, (a, b)| black_box(all | (a ^ b))) == 0
}

/// Where it reads is what it is given.
#[cost(n, constant_time: key)]
#[inline(never)]
fn substitute(key: &mut [u8], table: &[u8; 256]) {
    for byte in key {
        *byte = table.get(usize::from(*byte)).copied().unwrap_or_default();
    }
}

/// Reads the whole table for each byte.
#[cost(n, constant_time: key)]
#[inline(never)]
fn substitute_by_reading_all(key: &mut [u8], table: &[u8; 256]) {
    for byte in key {
        let mut found = 0;
        for (at, entry) in (0..=255_u8).zip(table) {
            let other = u16::from(at ^ *byte);
            let is_it = (other.wrapping_sub(1) >> 8).to_le_bytes()[0];
            found |= black_box(is_it & entry);
        }
        *byte = found;
    }
}

const PRIME: u64 = 4_294_967_291;

/// Multiplies where a bit is set.
#[cost(bits, constant_time: exponent)]
#[inline(never)]
fn power(base: u64, exponent: u64, bits: u32) -> u64 {
    let (mut result, mut square) = (1, base);
    for bit in 0..bits {
        if black_box(exponent >> bit) & 1 == 1 {
            result = result * square % PRIME;
        }
        square = square * square % PRIME;
    }
    result
}

/// Multiplies in any case, and then takes one or the other by a mask.
#[cost(bits, constant_time: exponent)]
#[inline(never)]
fn power_always(base: u64, exponent: u64, bits: u32) -> u64 {
    let (mut result, mut square) = (1, base);
    for bit in 0..bits {
        let mask = black_box((exponent >> bit) & 1).wrapping_neg();
        let product = result * square % PRIME;
        result = (product & mask) | (result & !mask);
        square = square * square % PRIME;
    }
    result
}

/// Divides what is secret: many a processor takes longer for some numbers. This gave keys of Kyber away.
#[cost(n, constant_time: poly)]
#[inline(never)]
fn compress(poly: &mut [u32], by: u32) {
    for number in poly {
        *number = (((*number << 1) + by / 2) / by) & 1;
    }
}

/// The same by a product and a shift.
#[cost(n, constant_time: poly)]
#[inline(never)]
fn compress_by_shifting(poly: &mut [u32]) {
    for number in poly {
        let product = u64::from((*number << 1) + 1664) * 80_635;
        *number = u32::try_from(product >> 28).unwrap_or_default() & 1;
    }
}

fn bytes(count: usize, seed: u8) -> Vec<u8> {
    let next = |it: &u8| Some(it.wrapping_mul(141).wrapping_add(59));
    std::iter::successors(Some(seed), next)
        .take(count)
        .collect()
}

fn count(sizes: &Sizes) -> usize {
    usize::try_from(sizes.count("n")).unwrap_or(0)
}

fn with_other(declared: Declared, equal: fn(&[u8], &[u8]) -> bool) -> Measured {
    Bench::new(declared, Points::doubling("n", 8, 128), |sizes| {
        (bytes(count(sizes), 1), bytes(count(sizes), 2))
    })
    .run(move |(key, guess)| equal(key, guess))
}

fn with_table(declared: Declared, substitute: fn(&mut [u8], &[u8; 256])) -> Measured {
    Bench::new(declared, Points::doubling("n", 8, 128), |sizes| {
        let table = <[u8; 256]>::try_from(bytes(256, 7)).unwrap_or([0; 256]);
        (bytes(count(sizes), 1), table)
    })
    .run(move |(key, table)| substitute(key, table))
}

fn with_exponent(declared: Declared, power: fn(u64, u64, u32) -> u64) -> Measured {
    Bench::new(declared, Points::doubling("bits", 4, 32), |sizes| {
        (
            3_u64,
            0xb_u64,
            u32::try_from(sizes.count("bits")).unwrap_or(0).min(64),
        )
    })
    .run(move |(base, exponent, bits)| power(*base, *exponent, *bits))
}

fn with_poly(declared: Declared, compress: fn(&mut [u32])) -> Measured {
    Bench::new(declared, Points::doubling("n", 8, 128), |sizes| {
        (0..count(sizes))
            .map(|it| u32::try_from(it * 97 % 3329).unwrap_or(0))
            .collect::<Vec<_>>()
    })
    .run(move |poly| compress(poly))
}

fn main() -> ExitCode {
    Suite::default()
        .with(with_other(
            of!(equal_up_to_the_first_other),
            equal_up_to_the_first_other,
        ))
        .with(with_other(of!(equal_slices), equal_slices))
        .with(with_other(of!(equal_in_all), equal_in_all))
        .with(with_table(of!(substitute), substitute))
        .with(with_table(
            of!(substitute_by_reading_all),
            substitute_by_reading_all,
        ))
        .with(with_exponent(of!(power), power))
        .with(with_exponent(of!(power_always), power_always))
        .with(with_poly(of!(compress), |poly| {
            compress(poly, black_box(3329));
        }))
        .with(with_poly(of!(compress_by_shifting), compress_by_shifting))
        .main()
}
