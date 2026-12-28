# landaulet

landaulet tells how much a function costs: how the cost grows with its input, and how much is fixed.

You declare how a function grows, in terms of the functions it calls. landaulet counts the
instructions it takes, finds the coefficients, and fails when the function grows faster than
declared.

```rust
use landaulet::cost;

#[cost(average = "log2(y.len)")]
fn look(y: &[u64], key: u64) -> bool {
    y.binary_search(&key).is_ok()
}

#[cost(average = "x.len * look(y.len)")]
fn count(x: &[u64], y: &[u64]) -> usize {
    x.iter().filter(|key| look(y, **key)).count()
}
```

```text
look
  average  9 * log2(y.len) + 16  (±0.0%)
           as declared
count
  average  9 * x.len * log2(y.len) + 19 * x.len + 33  (±0.0%)
           as declared
           calls 97% of it, own 3 * x.len + 33  (±0.0%)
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

## Declaring a cost

A formula is a sum of products of sizes, `log2(...)`, `sqrt(...)`, powers and calls, such as
`sort(m) + m * look(n)`. The names of the sizes are yours. Coefficients do not matter: they are
measured. A call names the sizes in the order in which the function called first names them.

| | |
| --- | --- |
| `average` | The cost over the usual inputs. |
| `worst` | The cost of the dearest input. Left out, it grows as the average does. `"unknown"` says that nobody knows. |
| `amortized` | What each call costs at most when many are made in a row, as with `Vec::push`. |
| `name` | The name to use in formulas, if not the function's own. |

Rust's standard collections are [declared and measured already](crates/rust/examples/std.rs): use
`Vec::push(n)`, `slice::sort_unstable(n)`, `HashMap::get(n)` or `BTreeMap::insert(n)` in a formula.

## Reading the result

- `for d=1 to d=32` says that the formula holds in that range only. The range is cut where the
  growth changes.
- `or as well ...` lists other formulas that follow the measurements as closely. Measure over a wider
  range to tell them apart.
- `no formula fits` comes with the numbers counted.
- `calls ... of it, own ...` splits the cost into the functions called and the rest. What the
  function does itself can be negative, where a function called is cheaper inlined.

The count is of instructions, which is the same on every run. It leaves out what the kernel does and
what a cache miss costs, so it is no measure of time.

## Checking for changes

```sh
landaulet measure --record costs.json -- path/to/driver    # writes the costs down
landaulet measure --against costs.json -- path/to/driver   # fails when one is over 5% dearer
```

If the costs were counted elsewhere, as the fuel of a Wasm runtime, `landaulet fit table.tsv` finds
the formulas. The table has a line for each measurement: the function, its sizes and last the cost,
under a line that names the columns.

## Another language

A driver is any program that answers two commands, `describe` and `run`. The
[`landaulet-protocol`](crates/protocol/src/lib.rs) crate describes them, and
[`python/landaulet`](python/landaulet/__init__.py) is a whole implementation in one file.

## License

[MIT](LICENSE-MIT) or [Apache-2.0](LICENSE-APACHE), at your option.
