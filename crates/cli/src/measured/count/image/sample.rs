//! A program whose machine code the tests compare, as it is and with some changes.

#![allow(unexpected_cfgs, reason = "the tests set them")]

use std::hint::black_box;

/// Moves all that comes after it.
#[cfg(moved)]
#[unsafe(no_mangle)]
#[inline(never)]
pub fn added(number: u64) -> String {
    format!("something else that was not there before: {number}")
}

/// A table of where to go on.
#[unsafe(no_mangle)]
#[inline(never)]
pub fn steps(which: u64, number: u64) -> u64 {
    match which {
        0 => number.count_ones().into(),
        1 => number.wrapping_mul(3),
        2 => number.rotate_left(5) ^ 1,
        3 => number / 7,
        4 => number.leading_zeros().into(),
        5 => number.swap_bytes(),
        _ => 0,
    }
}

static NUMBERS: [u32; 6] = [3, 1, 4, 1, 5, 9];

#[unsafe(no_mangle)]
#[inline(never)]
pub fn table() -> &'static [u32; 6] {
    &NUMBERS
}

/// Tells where in the source it is if it panics.
#[unsafe(no_mangle)]
#[inline(never)]
pub fn first(numbers: &[u64]) -> u64 {
    numbers[0]
}

#[unsafe(no_mangle)]
#[inline(never)]
pub fn leads_on(number: u64) -> u64 {
    steps(number, body(number))
}

/// Calls the C library.
#[unsafe(no_mangle)]
#[inline(never)]
pub fn fills(bytes: &mut [u8], byte: u8) {
    bytes.fill(byte);
}

#[unsafe(no_mangle)]
#[inline(never)]
pub fn body(number: u64) -> u64 {
    if number > 100 {
        return steps(if cfg!(changed) { 2 } else { 1 }, number);
    }
    number
}

static WORDS: [&str; 3] = ["one", "two", if cfg!(changed) { "four" } else { "three" }];

/// Its own code does not change, but what it gives does.
#[unsafe(no_mangle)]
#[inline(never)]
pub fn data() -> &'static [&'static str; 3] {
    &WORDS
}

#[unsafe(no_mangle)]
#[inline(never)]
pub fn word() -> &'static str {
    if cfg!(changed) { "this" } else { "that" }
}

fn main() {
    #[cfg(moved)]
    println!("{}", added(1));
    let mut bytes = [0; 100];
    let count = std::env::args().count() as u64;
    fills(&mut bytes, count as u8);
    println!("{} {} {}", first(&[count]), leads_on(count), body(count));
    // Called where the compiler cannot tell what they give.
    let table: fn() -> &'static [u32; 6] = black_box(table);
    let data: fn() -> &'static [&'static str; 3] = black_box(data);
    let word: fn() -> &'static str = black_box(word);
    println!("{:?} {:?} {} {bytes:?}", table(), data(), word());
}
