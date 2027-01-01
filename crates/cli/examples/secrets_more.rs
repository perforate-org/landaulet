//! Functions that are given a secret, written after landaulet had learnt to look at such, so as to see
//! how often it is right. `crates/cli/tests/secrets.md` has the results.
//!
//! ```sh
//! cargo landaulet measure --package landaulet-cli --example secrets_more
//! ```

#![expect(
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    clippy::cast_possible_truncation,
    clippy::as_conversions,
    clippy::ptr_arg,
    clippy::fn_params_excessive_bools,
    clippy::struct_excessive_bools,
    reason = "functions as they are written elsewhere"
)]

use std::collections::BTreeMap;
use std::hint::black_box;
use std::process::ExitCode;

use landaulet::{Bench, Declared, Measured, Points, Sizes, Suite, cost, of};

// These give their secret away.

/// A lock, and what somebody typed.
#[derive(Clone, Debug)]
struct Lock {
    pin: [u8; 6],
    typed: [u8; 6],
}

/// Tells at which digit it went wrong.
#[cost(n, constant_time: pin)]
#[inline(never)]
fn opens(locks: &[Lock]) -> usize {
    let opens = |lock: &&Lock| {
        for (right, typed) in lock.pin.iter().zip(&lock.typed) {
            if black_box(right) != typed {
                return false;
            }
        }
        true
    };
    locks.iter().filter(opens).count()
}

/// Takes one bit after the other off.
#[cost(n, constant_time: words)]
#[inline(never)]
fn count_bits(words: &[u64]) -> u32 {
    let mut count = 0;
    for word in words {
        let mut left = *word;
        while left != 0 {
            left = black_box(left & (left - 1));
            count += 1;
        }
    }
    count
}

/// Cuts off what fills up the last block, as in PKCS #7: how this fails opened many a cipher.
#[cost(n, constant_time: text)]
#[inline(never)]
fn without_padding(text: &[u8]) -> Option<Vec<u8>> {
    let count = usize::from(*text.last()?);
    let (kept, padding) = text.split_at_checked(text.len().checked_sub(count)?)?;
    let is_right = count > 0 && padding.iter().all(|byte| usize::from(*byte) == count);
    is_right.then(|| kept.to_vec())
}

/// Two letters for each byte, out of a table.
#[cost(n, constant_time: key)]
#[inline(never)]
fn hexadecimal(key: &[u8]) -> Vec<u8> {
    let digits = black_box(b"0123456789abcdef");
    let digit = |four: u8| digits.get(usize::from(four)).copied().unwrap_or(b'0');
    key.iter()
        .flat_map(|byte| [digit(byte >> 4), digit(byte & 15)])
        .collect()
}

/// The words of a large number, the greatest first.
#[cost(n, constant_time: key)]
#[inline(never)]
fn is_below(key: &[u64], order: &[u64]) -> bool {
    key.iter().lt(order.iter())
}

/// Does not begin before the first bit that is set.
#[cost(bits, constant_time: exponent)]
#[inline(never)]
fn power_from_first(base: u64, exponent: u64, bits: u32) -> u64 {
    let used = bits.min(u64::BITS - exponent.leading_zeros());
    (0..used).rev().fold(1, |result, bit| {
        let square = reduced(result * result);
        let product = reduced(square * base);
        let mask = (exponent >> bit & 1).wrapping_neg();
        product & mask | square & !mask
    })
}

/// Looks for the secret in a tree.
#[cost(log(n), constant_time: user)]
#[inline(never)]
fn rights(all: &BTreeMap<u32, u8>, user: u32) -> Option<u8> {
    all.get(&user).copied()
}

/// Puts secrets in order.
#[cost(n * log(n), constant_time: votes)]
#[inline(never)]
fn middle(votes: &[u32]) -> Option<u32> {
    let mut sorted = votes.to_vec();
    sorted.sort_unstable();
    sorted.get(sorted.len() / 2).copied()
}

/// Takes as much memory as it is told in secret.
#[cost(n, constant_time: lengths)]
#[inline(never)]
fn messages(lengths: &[u8]) -> Vec<Vec<u8>> {
    lengths.iter().map(|it| vec![1; usize::from(*it)]).collect()
}

/// Divides by the secret.
#[cost(n, constant_time: modulus)]
#[inline(never)]
fn remainders(numbers: &[u64], modulus: u64) -> u64 {
    let modulus = modulus | 1;
    numbers
        .iter()
        .fold(0, |sum, number| sum ^ (number % modulus))
}

/// Draws again if a number is too large, as when a key is made.
#[cost(n, constant_time: seed)]
#[inline(never)]
fn sampled(seed: u32, count: usize) -> Vec<u32> {
    let next = |it: &u32| Some(it.wrapping_mul(1_664_525).wrapping_add(1_013_904_223));
    let drawn = std::iter::successors(next(&seed), next).map(|it| it >> 20);
    drawn.filter(|it| *it < 3329).take(count).collect()
}

/// Looks at whether letters are capital.
#[cost(n, constant_time: password)]
#[inline(never)]
fn strength(password: &str) -> usize {
    let mut classes = [false; 3];
    for letter in password.chars() {
        if letter.is_uppercase() {
            classes[0] = true;
        } else if letter.is_numeric() {
            classes[1] = true;
        } else {
            classes[2] = black_box(true);
        }
    }
    classes.iter().filter(|it| **it).count()
}

/// Treats a single one of all keys otherwise.
#[cost(n, constant_time: key)]
#[inline(never)]
fn with_back_door(key: u32, text: &mut [u8]) {
    if key == 0xdead_beef {
        text.fill(0);
    }
    for byte in text {
        *byte ^= black_box(key).to_le_bytes()[0];
    }
}

// These do not.

/// All words, and then a single answer.
#[cost(n, constant_time: key)]
#[inline(never)]
fn same_words(key: &[u64], other: &[u64]) -> bool {
    let differ = key.iter().zip(other).fold(0, |all, (a, b)| all | (a ^ b));
    black_box(differ) == 0
}

/// Takes one of two by a mask.
#[cost(n, constant_time: choice)]
#[inline(never)]
fn chosen(one: &[u32], other: &[u32], choice: bool) -> Vec<u32> {
    let mask = black_box(u32::from(choice)).wrapping_neg();
    let pairs = one.iter().zip(other);
    pairs.map(|(a, b)| a & mask | b & !mask).collect()
}

/// A key and what it is used for.
#[derive(Clone, Debug)]
struct Cipher {
    key: [u32; 8],
    nonce: [u32; 3],
}

/// `ChaCha`: nothing but sums, turns and differences.
#[cost(n, constant_time: key)]
#[inline(never)]
fn encrypted(cipher: &Cipher, text: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    for (block, part) in (0_u32..).zip(text.chunks(64)) {
        let mut start = [0_u32; 16];
        let words = [0x6170_7865, 0x3320_646e, 0x7962_2d32, 0x6b20_6574];
        let words = words.iter().chain(&cipher.key).chain([&block]);
        for (to, from) in start.iter_mut().zip(words.chain(&cipher.nonce)) {
            *to = *from;
        }
        let mut state = start;
        for _ in 0..10 {
            for at in 0..4 {
                quarter(&mut state, [at, at + 4, at + 8, at + 12]);
            }
            for at in 0..4 {
                let next = |by| (at + by) % 4 + by * 4;
                quarter(&mut state, [at, next(1), next(2), next(3)]);
            }
        }
        let sums = state.iter().zip(&start).map(|(a, b)| a.wrapping_add(*b));
        let stream = sums.flat_map(u32::to_le_bytes);
        out.extend(part.iter().zip(stream).map(|(a, b)| a ^ b));
    }
    out
}

fn quarter(state: &mut [u32; 16], [a, b, c, d]: [usize; 4]) {
    let mut step = |to: usize, by: usize, turned: usize, left| {
        state[to] = state[to].wrapping_add(state[by]);
        state[turned] = (state[turned] ^ state[to]).rotate_left(left);
    };
    step(a, b, d, 16);
    step(c, d, b, 12);
    step(a, b, d, 8);
    step(c, d, b, 7);
}

/// Modulo 2³¹ - 1, without a division.
const fn reduced(number: u64) -> u64 {
    let once = (number & 0x7fff_ffff) + (number >> 31);
    (once & 0x7fff_ffff) + (once >> 31)
}

/// Montgomery's ladder: changes two places by a mask, and does the same with them for each bit.
#[cost(bits, constant_time: exponent)]
#[inline(never)]
fn ladder(base: u64, exponent: u64, bits: u32) -> u64 {
    let (mut low, mut high) = (1, base);
    for bit in (0..bits).rev() {
        let mask = black_box(exponent >> bit & 1).wrapping_neg();
        let change = (low ^ high) & mask;
        (low, high) = (low ^ change, high ^ change);
        (low, high) = (reduced(low * low), reduced(low * high));
        let change = (low ^ high) & mask;
        (low, high) = (low ^ change, high ^ change);
    }
    low
}

/// A product of polynomials, whose numbers wrap around.
#[cost(n^2, constant_time: secret)]
#[inline(never)]
fn product(public: &[u16], secret: &[u16]) -> Vec<u16> {
    let mut out = vec![0_u16; public.len() + secret.len()];
    for (at, a) in public.iter().enumerate() {
        for (to, b) in out.iter_mut().skip(at).zip(secret) {
            *to = to.wrapping_add(a.wrapping_mul(*b));
        }
    }
    out
}

/// A digest that is kept in a box, as many are.
#[cost(n, constant_time: key)]
#[inline(never)]
fn authenticated(key: &[u8; 16], text: &[u8]) -> Box<[u8]> {
    let step = |state: u64, byte: &u8| {
        let mixed = (state ^ u64::from(*byte)).wrapping_mul(0x0100_0000_01b3);
        mixed ^ mixed >> 29
    };
    let inner = key.iter().chain(text).fold(7, step).to_le_bytes();
    let outer = key.iter().chain(&inner).fold(9, step);
    outer.to_le_bytes().to_vec().into_boxed_slice()
}

/// Will not work with zero, and does the same with all else.
#[cost(n, constant_time: key)]
#[inline(never)]
fn masked(key: u32, text: &mut [u32]) {
    assert!(key != 0, "a key is never zero");
    for word in text {
        *word = word.rotate_left(5) ^ key;
    }
}

/// Letters in capitals, by sums alone.
#[cost(n, constant_time: name)]
#[inline(never)]
fn in_capitals(name: &[u8]) -> Vec<u8> {
    let capital = |byte: &u8| {
        let is_small = byte.wrapping_sub(b'a') < 26;
        byte ^ black_box(u8::from(is_small)) << 5
    };
    name.iter().map(capital).collect()
}

/// Goes through all accounts and keeps the one by a mask.
#[cost(n, constant_time: account)]
#[inline(never)]
fn balance(all: &[(u32, u64)], account: u32) -> u64 {
    all.iter().fold(0, |found, (number, amount)| {
        let differs = u64::from(number ^ account);
        let mask = black_box(differs.wrapping_sub(1) >> 63).wrapping_neg();
        found | amount & mask
    })
}

// Written after what the first ones had shown was put right. These give their secret away.

/// A token as text.
#[cost(n, constant_time: token)]
#[inline(never)]
fn is_allowed(token: &String, given: &str) -> bool {
    token.len() == given.len() && token.starts_with(given)
}

/// Four bits at a time, each product out of a table.
#[cost(bits, constant_time: exponent)]
#[inline(never)]
fn power_by_windows(base: u64, exponent: u64, bits: u32) -> u64 {
    let table = powers(base);
    windows(exponent, bits).fold(1, |result, window| {
        reduced(fourth(result) * table.get(window).copied().unwrap_or_default())
    })
}

/// Euclid's algorithm.
#[cost(n, constant_time: secret)]
#[inline(never)]
fn inverses(secret: &[u32], modulus: u32) -> Vec<i64> {
    let inverse = |number: &u32| {
        let (mut old, mut rest) = (i64::from(modulus), i64::from(*number));
        let (mut before, mut now) = (0, 1);
        while rest != 0 {
            let times = old / rest;
            (old, rest) = (rest, old - times * rest);
            (before, now) = (now, before - times * now);
        }
        before
    };
    secret.iter().map(inverse).collect()
}

/// Says what was wrong.
#[cost(n, constant_time: key)]
#[inline(never)]
fn verified(key: u128, text: &[u8], tag: u64) -> Result<(), String> {
    let right = tagged(key, text);
    if black_box(right ^ tag) >> 60 == 0 {
        return Ok(());
    }
    Err(format!("{tag} is not it"))
}

/// A number as text.
#[cost(n, constant_time: amounts)]
#[inline(never)]
fn as_text(amounts: &[u32]) -> Vec<String> {
    amounts.iter().map(u32::to_string).collect()
}

// These do not.

/// Four bits at a time, and the whole table for each.
#[cost(bits, constant_time: exponent)]
#[inline(never)]
fn power_by_windows_from_all(base: u64, exponent: u64, bits: u32) -> u64 {
    let table = powers(base);
    windows(exponent, bits).fold(1, |result, window| {
        let chosen = table.iter().enumerate().fold(0, |chosen, (at, power)| {
            let differs = black_box(at ^ window) as u64;
            chosen | power & (differs.wrapping_sub(1) >> 63).wrapping_neg()
        });
        reduced(fourth(result) * chosen)
    })
}

/// Nothing but sums and products of 128 bits.
#[cost(n, constant_time: key)]
#[inline(never)]
fn tagged(key: u128, text: &[u8]) -> u64 {
    let tag = text.iter().fold(key, |tag, byte| {
        let mixed = (tag ^ u128::from(*byte)).wrapping_mul(key | 1);
        mixed ^ mixed >> 64
    });
    (tag >> 64) as u64
}

/// The sum of two large numbers, with what is carried.
#[cost(n, constant_time: key)]
#[inline(never)]
fn sum(key: &[u64], other: &[u64]) -> Vec<u64> {
    let mut carried = 0;
    let mut out = Vec::new();
    for (a, b) in key.iter().zip(other) {
        let all = u128::from(*a) + u128::from(*b) + carried;
        out.push(all as u64);
        carried = all >> 64;
    }
    out.push(carried as u64);
    out
}

/// Two that change places, or do not.
#[derive(Clone, Debug)]
struct Swap {
    is_wanted: bool,
    two: [Vec<u64>; 2],
}

#[cost(n, constant_time: is_wanted)]
#[inline(never)]
fn swapped(swap: &mut Swap) {
    let mask = black_box(u64::from(swap.is_wanted)).wrapping_neg();
    let [one, other] = &mut swap.two;
    for (a, b) in one.iter_mut().zip(other) {
        let change = (*a ^ *b) & mask;
        *a ^= change;
        *b ^= change;
    }
}

/// Keeps a part of the key for each user: who they are is no secret.
#[cost(n * log(n), constant_time: key)]
#[inline(never)]
fn shared_out(key: &[u32], users: &[u32]) -> BTreeMap<u32, u32> {
    let parts = key.iter().scan(0_u32, |sum, part| {
        *sum = sum.wrapping_add(*part);
        Some(*sum)
    });
    users.iter().copied().zip(parts).collect()
}

fn powers(base: u64) -> [u64; 16] {
    let mut table = [1; 16];
    for at in 1..16 {
        table[at] = reduced(table[at - 1] * base);
    }
    table
}

fn fourth(number: u64) -> u64 {
    (0..4).fold(number, |it, _| reduced(it * it))
}

fn windows(exponent: u64, bits: u32) -> impl Iterator<Item = usize> {
    (0..bits / 4)
        .rev()
        .map(move |at| (exponent >> (4 * at)) as usize & 15)
}

fn count(sizes: &Sizes) -> usize {
    usize::try_from(sizes.count("n")).unwrap_or(0)
}

fn bits(sizes: &Sizes) -> u32 {
    u32::try_from(sizes.count("bits")).unwrap_or(0).min(64)
}

/// Numbers that look as if drawn.
fn drawn(count: usize, seed: u64) -> impl Iterator<Item = u64> + Clone {
    let next = move |it: &u64| {
        Some(
            it.wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(seed | 1),
        )
    };
    std::iter::successors(next(&seed), next)
        .map(|it| it >> 33)
        .take(count)
}

fn bytes(count: usize, seed: u64) -> Vec<u8> {
    drawn(count, seed).map(|it| it.to_le_bytes()[1]).collect()
}

fn words(count: usize, seed: u64) -> Vec<u32> {
    drawn(count, seed)
        .map(|it| u32::try_from(it).unwrap_or(0))
        .collect()
}

fn on<I: 'static, O: 'static>(
    declared: Declared,
    input: impl Fn(usize) -> I + 'static,
    call: impl Fn(&mut I) -> O + 'static,
) -> Measured {
    let points = Points::at("n", [16.0, 64.0]);
    Bench::new(declared, points, move |sizes| input(count(sizes))).run(call)
}

fn by_bits(declared: Declared, power: fn(u64, u64, u32) -> u64) -> Measured {
    Bench::new(declared, Points::at("bits", [16.0, 64.0]), |sizes| {
        (5_u64, 0xa5_u64, bits(sizes))
    })
    .run(move |(base, exponent, bits)| power(*base, *exponent, *bits))
}

fn locks(count: usize) -> Vec<Lock> {
    let digits = |seed| <[u8; 6]>::try_from(bytes(6, seed)).unwrap_or_default();
    let lock = |at: u64| Lock {
        pin: digits(at),
        typed: digits(at),
    };
    (0..).map(lock).take(count).collect()
}

fn padded(count: usize) -> Vec<u8> {
    let mut text = bytes(count.saturating_sub(4), 3);
    text.extend([4; 4]);
    text
}

fn users(count: usize) -> (BTreeMap<u32, u8>, u32) {
    let all: BTreeMap<_, _> = words(count, 5).into_iter().zip(bytes(count, 6)).collect();
    let one = all.keys().nth(count / 2).copied().unwrap_or_default();
    (all, one)
}

fn cipher() -> Cipher {
    Cipher {
        key: <[u32; 8]>::try_from(words(8, 11)).unwrap_or_default(),
        nonce: [1, 2, 3],
    }
}

fn leaking(suite: Suite) -> Suite {
    suite
        .with(on(of!(opens), locks, |locks| opens(locks)))
        .with(on(
            of!(count_bits),
            |count| drawn(count, 1).collect::<Vec<_>>(),
            |words| count_bits(words),
        ))
        .with(on(of!(without_padding), padded, |text| {
            without_padding(text)
        }))
        .with(on(
            of!(hexadecimal),
            |count| bytes(count, 2),
            |key| hexadecimal(key),
        ))
        .with(on(
            of!(is_below),
            |count| {
                let order: Vec<_> = drawn(count, 4).collect();
                let mut key = order.clone();
                if let Some(last) = key.last_mut() {
                    *last -= 1;
                }
                (key, order)
            },
            |(key, order)| is_below(key, order),
        ))
        .with(by_bits(of!(power_from_first), power_from_first))
}

fn more_leaking(suite: Suite) -> Suite {
    suite
        .with(on(of!(rights), users, |(all, user)| rights(all, *user)))
        .with(on(
            of!(middle),
            |count| words(count, 7),
            |votes| middle(votes),
        ))
        .with(on(
            of!(messages),
            |count| bytes(count, 8),
            |lengths| messages(lengths),
        ))
        .with(on(
            of!(remainders),
            |count| (drawn(count, 9).collect::<Vec<_>>(), 1_000_003_u64),
            |(numbers, modulus)| remainders(numbers, *modulus),
        ))
        .with(on(
            of!(sampled),
            |count| (77_u32, count),
            |(seed, count)| sampled(*seed, *count),
        ))
        .with(on(
            of!(strength),
            |count| {
                "Correct7horse"
                    .chars()
                    .cycle()
                    .take(count)
                    .collect::<String>()
            },
            |password| strength(password),
        ))
        .with(on(
            of!(with_back_door),
            |count| (0x1234_5678_u32, bytes(count, 10)),
            |(key, text)| with_back_door(*key, text),
        ))
}

fn keeping(suite: Suite) -> Suite {
    suite
        .with(on(
            of!(same_words),
            |count| {
                let words: Vec<_> = drawn(count, 4).collect();
                (words.clone(), words)
            },
            |(key, other)| same_words(key, other),
        ))
        .with(on(
            of!(chosen),
            |count| (words(count, 1), words(count, 2), true),
            |(one, other, choice)| chosen(one, other, *choice),
        ))
        .with(on(
            of!(encrypted),
            |count| (cipher(), bytes(count, 3)),
            |(cipher, text)| encrypted(cipher, text),
        ))
        .with(by_bits(of!(ladder), ladder))
        .with(on(
            of!(product),
            |count| {
                let of = |seed| bytes(count, seed).into_iter().map(u16::from).collect();
                let pair: (Vec<u16>, Vec<u16>) = (of(1), of(2));
                pair
            },
            |(public, secret)| product(public, secret),
        ))
        .with(on(
            of!(authenticated),
            |count| {
                let key = <[u8; 16]>::try_from(bytes(16, 12)).unwrap_or_default();
                (key, bytes(count, 5))
            },
            |(key, text)| authenticated(key, text),
        ))
        .with(on(
            of!(masked),
            |count| (0x9876_5432_u32, words(count, 6)),
            |(key, text)| masked(*key, text),
        ))
        .with(on(
            of!(in_capitals),
            |count| {
                b"MixedLettersAndMore"
                    .iter()
                    .copied()
                    .cycle()
                    .take(count)
                    .collect::<Vec<_>>()
            },
            |name| in_capitals(name),
        ))
        .with(on(
            of!(balance),
            |count| {
                let accounts: Vec<_> = words(count, 1).into_iter().zip(drawn(count, 2)).collect();
                let one = accounts.get(count / 2).map_or(0, |(number, _)| *number);
                (accounts, one)
            },
            |(accounts, one)| balance(accounts, *one),
        ))
}

fn leaking_later(suite: Suite) -> Suite {
    suite
        .with(on(
            of!(is_allowed),
            |count| {
                let token = "t0k3n-of-s0me-l3ngth-"
                    .chars()
                    .cycle()
                    .take(count)
                    .collect::<String>();
                (token.clone(), token)
            },
            |(token, given)| is_allowed(token, given),
        ))
        .with(by_bits(of!(power_by_windows), power_by_windows))
        .with(on(
            of!(inverses),
            |count| (words(count, 3), 2_147_483_647_u32),
            |(secret, modulus)| inverses(secret, *modulus),
        ))
        .with(on(
            of!(verified),
            |count| (0x0123_4567_89ab_cdef_u128 << 40, bytes(count, 4), 99_u64),
            |(key, text, tag)| verified(*key, text, *tag),
        ))
        .with(on(
            of!(as_text),
            |count| words(count, 8),
            |amounts| as_text(amounts),
        ))
}

fn keeping_later(suite: Suite) -> Suite {
    suite
        .with(by_bits(
            of!(power_by_windows_from_all),
            power_by_windows_from_all,
        ))
        .with(on(
            of!(tagged),
            |count| (0xfeed_u128 << 60 | 0x1234, bytes(count, 5)),
            |(key, text)| tagged(*key, text),
        ))
        .with(on(
            of!(sum),
            |count| {
                let of = |seed| -> Vec<u64> { drawn(count, seed).collect() };
                (of(1), of(2))
            },
            |(key, other)| sum(key, other),
        ))
        .with(on(
            of!(swapped),
            |count| Swap {
                is_wanted: true,
                two: [drawn(count, 1).collect(), drawn(count, 2).collect()],
            },
            swapped,
        ))
        .with(on(
            of!(shared_out),
            |count| (words(count, 1), words(count, 2)),
            |(key, users)| shared_out(key, users),
        ))
}

fn main() -> ExitCode {
    let suite = more_leaking(leaking(Suite::default()));
    let suite = leaking_later(keeping(suite));
    keeping_later(suite).main()
}
