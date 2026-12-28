# landaulet

landaulet tells how much a function costs: how the cost grows with its input, and how much is fixed.

You declare how a function grows, in terms of the functions it calls. landaulet counts the
instructions it takes, finds the coefficients, and fails when the function grows faster than
declared.

```rust
use landaulet::cost;

#[cost(log(y.len))]
fn look(y: &[u64], key: u64) -> bool {
    y.binary_search(&key).is_ok()
}

#[cost(x.len * look(y.len))]
fn count(x: &[u64], y: &[u64]) -> usize {
    x.iter().filter(|key| look(y, **key)).count()
}
```

```text
look
  average   T(y.len) = 9 log₂ y.len + 16  (±0.0%, n½ = 3.43)
            T(y.len) = T_slice::binary_search(y.len)  (±0.0%), calls 100% of it
            T(y.len) ∈ O(log y.len), as declared
count
  average   T(x.len, y.len) = 9 x.len log₂ y.len + 19 x.len + 33  (±0.0%)
            T(x.len, y.len) = x.len · T_look(y.len) + 3 x.len + 33  (±0.0%), calls 97% of it
            T(x.len, y.len) ∈ O(x.len log y.len), as declared
```

`count` spends 97% of its instructions in `look`. The rest is 3 for each element and 33 once.

This is a prototype: names and formats may change.

## Try it

You need Rust, and [Valgrind](https://valgrind.org) on Linux.

```sh
cargo build --release --workspace --bins --examples
target/release/landaulet measure -- target/release/examples/lookup
```

[`lookup.rs`](crates/rust/examples/lookup.rs) is a *driver*: a program that says how to build the
input of each function, and at which sizes. In Python it looks much the same:

```sh
PYTHONPATH=python target/release/landaulet measure -- python3 python/examples/lookup.py
```

To measure your own functions, install the command, depend on the library, and write a driver. None
of it is on crates.io yet:

```sh
cargo install --locked --git https://github.com/perforate-org/landaulet landaulet-cli
cargo add --git https://github.com/perforate-org/landaulet landaulet
```

The attribute changes nothing in the function: only the driver reads it. A library that wants no
new dependency can leave its functions as they are and declare their costs in the driver, with
`Declared::new("Graph::degree", "1, worst: ?")`.

## Declaring a cost

| | |
| --- | --- |
| `#[cost(log(n))]` | The average over the usual inputs. The worst grows as the average does. |
| `#[cost(1, worst: n)]` | The dearest input of a size costs more. |
| `#[cost(1, worst: ?)]` | Nobody knows the worst. |
| `#[cost(amortized: 1, worst: n)]` | Each of many calls in a row costs this, though a single one can cost more, as with `Vec::push`. |
| `#[cost(expected: 1, worst: n)]` | The mean over random choices that the function makes itself, whatever the input, as with a hash map with a random seed. |
| `#[cost(if d <= INLINE_MAX { d } else { 1 })]` | The cost changes with the size. More parts follow with `else if`. |
| `#[cost(sort(m) + m * look(n))]` | It costs what the functions it calls do. |

A formula is a sum of products of sizes, `log(...)`, `sqrt(...)`, powers such as `n^2`, and calls.
Coefficients do not matter: they are measured.

- A name with parentheses is a function. It is given the sizes in the order in which it first names
  them itself.
- A name in capitals, or with `::`, is a constant of your program: `INLINE_MAX`, `Self::MAX`.
- Every other name is a size. You choose it: `n`, `d`, `x.len`.

These numbers of instructions, or of inputs, can be promised too:

| | |
| --- | --- |
| `max: 2000` | T(n) ≤ 2000, for a call on average and for each of many in a row. |
| `fixed: 500` | The part that a call costs whatever its input. |
| `half: 22` | n½, the size at which the growing part costs as much as the fixed one. |

`name: Table::get` sets the function's name for other formulas.

Other languages write the same in a string: `@cost("1, worst: n")`.

Rust's standard collections are [declared and measured already](crates/rust/examples/std.rs): use
`Vec::push(n)`, `slice::sort_unstable(n)`, `HashMap::get(n)` or `BTreeMap::insert(n)` in a formula.

## Reading the result

`T(n)` is the number of instructions on an input of size `n`, and `T(n) ∈ O(n)` that it grows no
faster than `n`.

- `21.7(d + 22.4)` is 21.7 for each `d`, and as much again as for 22.4 of them on every call. This is
  the `n½ = 22.4` beside it: a function with a large n½ is dear on small inputs. The name is
  R. W. Hockney's.
- `for 1 ≤ d ≤ 32` says where the formula holds. landaulet cuts the range where the growth changes,
  and measures more inputs around there to find the exact size.
- `or as well one in O(√n)` lists other orders that follow the measurements as closely. Measure over
  a wider range to tell them apart.
- `1026 ≤ T(d) ≤ 1941, rising and falling` stands where no formula fits but the cost does not outgrow
  the order declared.
- `but dearer at single sizes` lists the sizes at which a call costs more than right before and after,
  as where a structure is full and moves. They are left out of the formula.
- `the dearest single call` is that of many calls in a row.
- `T(n) = n · T_look(n) + 3 n + 33` splits the cost into the functions called and the rest. The rest
  can be negative, where a function called is cheaper inlined.

It says O and never Θ: measurements on some sizes prove nothing about all of them.

The count is of instructions, which is the same on every run. It leaves out what the kernel does and
what a cache miss costs, so it is no measure of time.

## Checking for changes

```sh
landaulet measure --record costs.json -- path/to/driver    # writes the costs down
landaulet measure --against costs.json -- path/to/driver   # fails when one is over 5% dearer
```

The file keeps every measurement. Each is set against the one of the same sizes, so measure both on
the same system: the compiler and the C library are part of what a function costs.

If the costs were counted elsewhere, as the fuel of a Wasm runtime, `landaulet fit table.tsv` finds
the formulas. The table has a line for each measurement: the function, its sizes and last the cost,
under a line that names the columns.

## Another language

A driver is any program that answers two commands, `describe` and `run`. The
[`landaulet-protocol`](crates/protocol/src/lib.rs) crate describes them, and
[`python/landaulet`](python/landaulet/__init__.py) is a whole implementation in one file.

## License

[MIT](LICENSE-MIT) or [Apache-2.0](LICENSE-APACHE), at your option.
