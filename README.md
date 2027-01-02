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

This is a prototype: names and formats may change. See [`ROADMAP.md`](ROADMAP.md) for planned directions.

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

Once installed, `cargo landaulet` can also build and measure a Cargo example or binary directly:

```sh
cargo landaulet measure --example lookup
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
| `#[cost(log(d), every(TAIL): merge(n))]` | One in `TAIL` calls costs `merge(n)` more than the others, as where a buffer is full and is merged. |
| `#[cost(if d <= INLINE_MAX { d } else { 1 })]` | The cost changes with the size. More parts follow with `else if`. |
| `#[cost(if n % 2 == 0 { n } else { 1 })]` | The cost changes with a remainder, as where a step handles 8 elements at a time. `!=` works too. |
| `#[cost(sort(m) + m * look(n))]` | It costs what the functions it calls do. |

A formula is a sum of products of sizes, `log(...)`, `sqrt(...)`, powers such as `n^2`,
exponentials such as `1.618^n`, and calls.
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

`every(TAIL)` is a mean: the calls that cost more need not come at even distances. Their share is part
of the average, and the worst is a call that costs all of it, unless you declare another.

`solves: convex_hull(n)` names [the problem that a function solves](#a-faster-way), so that landaulet
can tell whether that can be done faster.

`keep(slice::contains): "never more than 16"` says why a function is called though landaulet
[knows something faster](#a-faster-way).

`constant_time: key` says that nothing the function does may depend on what its input `key` holds, so
that [how long it takes gives nothing away](#giving-a-secret-away).

`name: Table::get` sets the function's name for other formulas.

Other languages write the same in a string: `@cost("1, worst: n")`.

Rust's standard collections are [declared and measured already](crates/rust/examples/std.rs): use
`Vec::push(n)`, `slice::sort_unstable(n)`, `HashMap::get(n)` or `BTreeMap::insert(n)` in a formula.

landaulet's [own functions](crates/rust/examples/own.rs) are declared and measured in the same way.

## Reading the result

`T(n)` is the number of instructions on an input of size `n`, and `T(n) ∈ O(n)` that it grows no
faster than `n`.

- `21.7(d + 22.4)` is 21.7 for each `d`, and as much again as for 22.4 of them on every call. This is
  the `n½ = 22.4` beside it: a function with a large n½ is dear on small inputs. The name is
  R. W. Hockney's.
- `for 1 ≤ d ≤ 32` says where the formula holds. landaulet cuts the range where the growth changes,
  and measures more inputs around there to find the exact size.
- `n ≡ 1 (mod 2)` says that it holds for the odd sizes. landaulet finds that itself where the cost
  differs with the remainder by 2, 3, 4 or 8, and one formula follows it for each.
- `or as well one in O(√n)` lists other orders that follow the measurements as closely. Measure over
  a wider range to tell them apart.
- `1026 ≤ T(d) ≤ 1941, rising and falling` stands where no formula fits but the cost does not outgrow
  the order declared.
- `GROWS FASTER` may stand where no formula fits, too: where a cost goes up and down from one size to
  the next, all measurements together have to make faster growth a thousand times likelier than the
  order declared. Where they do not, it is said that they do not tell.
- `but dearer at single sizes` lists the sizes at which a call costs more than right before and after,
  as where a structure is full and moves. They are left out of the formula.
- `the dearest single call` is that of many calls in a row.
- `+25889 once in 67 ± 2 calls (385 each on average)` tells of calls in a row that cost at least twice
  what the others do. `ΔT(n)` is how much more. The mean is over the second half of the calls, so
  make at least 8 times as many as `every` declares. If you declared none, it is said where such calls
  cost much the same.
- `T(n) = n · T_look(n) + 3 n + 33` splits the cost into the functions called and the rest. The rest
  can be negative, where a function called is cheaper inlined.

It says O and never Θ: measurements on some sizes prove nothing about all of them.

The count is of instructions, which is the same on every run. It leaves out what the kernel does and
what a cache miss costs, so it is no measure of time.

## A faster way

landaulet knows some calls that are needlessly dear when made many times, and what to do instead.
It also knows [some 110 problems](crates/cli/advice/problems.json) with the best ways to solve them,
from range sums and longest increasing subsequences to shortest paths and convex hulls:

```text
count
  average   T(n) = 3.81 n² + 468  for 16 ≤ n ≤ 59  (±2.5%, n½ = 11.1)
            T(n) = 3.39 n² + 1674  for 60 ≤ n ≤ 257  (±1.2%, n½ = 22.2)
            T(n) = n · T_among(n) + 4.47 n + 16.5  (±1.1%), calls 97% of it
            T(n) ∈ O(n²), as declared
  faster    O(n log n) in place of O(n²) for n · T_slice::contains(n):
            sort the elements once and use binary search, if all the calls search the same elements, which have an order
            costs about 79% less at n = 257, and less at 12 of 19 inputs measured
longest_increasing_subsequence
  average   T(n) = 4.23 n² + 813  for 16 ≤ n ≤ 43  (±1.6%, n½ = 13.9)
            T(n) = 3.51 n² + 2201  for 44 ≤ n ≤ 257  (±1.8%, n½ = 25)
            T(n) ∈ O(n²), as declared
  faster    O(n log n) in place of O(n²) to solve longest_increasing_subsequence(n):
            keep the least last element for each length, and find the length by binary search, if it finds the longest rising subsequence
            see https://cp-algorithms.com/dynamic_programming/longest_increasing_subsequence.html
```

A problem is known by the name of the function, `lis` as well, or by what it declares:
`#[cost(n^2, solves: longest_increasing_subsequence(n))]`. Give it the sizes in the order of
[the list](crates/cli/advice/problems.json).

If it declares that and nothing faster is known, landaulet tells what is known that no way can do:

```text
  solves    triangulate(n), for which landaulet knows nothing faster
            no way grows more slowly than O(n), as on some inputs it has to read every point
            no way by arithmetic and comparisons alone grows more slowly than O(n log n), as what solves this also finds whether, or which, elements occur twice (go round the outer edges; then put each x at (x, x²), and go round the hull; then compare neighbours afterwards): see ...
```

The steps in parentheses are how any way to triangulate could be used for the other problem, of which the
limit is proved. Where no limit is told, none is in the list, which does not mean that there is none.

- Each way to solve a problem names where its cost is shown. The cost holds for every input, unless
  it says `expected`: then it is the mean over the random choices that the way makes, as those of a
  hash function or a pivot.
- The list has the ways that are written in practice. For some problems theory knows of a lower
  order, as for the product of matrices or the largest flow.
- What stands after `if` is for you to judge: landaulet sees the formula, not the code.
- What it saves is an estimate, from what the functions cost that would be called instead. Nothing is
  said of a way that saves less than 10% at every size you measured. For a problem only the orders
  are compared: whether the other way pays at your sizes shows once you measure it.
- Calls are found through the functions you declared too, as where `count` calls `among`, which calls
  `slice::contains`.
- It fails no check.

If you chose the call on purpose, write why, and the line becomes your reason:

```rust
#[cost(n * slice::contains(n), keep(slice::contains): "never more than 16")]
```

```text
  kept      slice::contains on purpose: never more than 16
```

Only that function is left out: other calls in the same formula are still looked at. Once nothing
faster is known for it, landaulet says that the `keep` can go.

`keep(convex_hull): "..."` does the same for a problem, and `keep(SCAN_MAX): "..."` for a constant that says
[where to switch](#switching-at-the-wrong-size).

What it knows of calls is in [`rust.json`](crates/cli/advice/rust.json), for Rust's standard library
so far. The problems are the same in every language.

### Problems that the name does not tell

A decision model can read the code of the functions whose name and declaration name no problem, and
guess which one they solve. A guess is shown only if the model is sure of it and a way is known whose
order is lower than what the function declares:

```sh
GUESS_KEY=... landaulet measure --guess "python3 guess/systemone.py" -- path/to/driver
```

```text
  faster    O(n) expected in place of O(n²) to solve mode(n):
            count in a hash map, if it finds the most frequent element
            guessed from its code, 93% sure: say `solves: mode(n)` if so, else `keep(mode): "..."`
```

**This sends the code of those functions to the model.** Nothing is sent without `--guess`.

[`guess/systemone.py`](guess/systemone.py) asks Jev, or any other model that is asked in the same
way, elsewhere or on your machine:

| Variable | What it is | If not set |
| --- | --- | --- |
| `GUESS_URL` | the address to ask, as `https://openrouter.ai/api/v1/decisions` or `http://localhost:11434/v1/systemone` | that of TypeSafe |
| `GUESS_MODEL` | the name of the model there | `jev-latest` |
| `GUESS_KEY` | the key, if one is needed | none |
| `GUESS_MOST` | how many options it can choose among | 255 |

A model that chooses among fewer options than there are problems is asked in groups. For one that is
asked in another way, write [a program that answers the same questions](crates/protocol/src/guess.rs).

`python3 guess/check.py python3 guess/systemone.py` tells how often a model is right, over 55
functions, 12 of which solve no known problem. In December 2026, `jev-1.16` named the problem of all
the other 43 and of none of the 12. It was sure of the right one for 38 of 54 pieces of code from
cp-algorithms, and wrong about 2 of 500 functions of Python's standard library.

### Solving the same again

A recursion can say which state of its problem it is in, first thing in each call:

```rust
fn paths(i: usize, j: usize) -> u64 {
    landaulet::state((i, j));
    // ...
}
```

In Python and C++ it is `state(i, j)`, in Go `State([2]int{i, j})`, in C `LANDAULET_STATE(i, j)`, and a
WebAssembly module imports `state`.

`landaulet measure --backend driver` then has the driver count how often it solves a state
(`solved`) and how many different ones there are (`states`), and needs no Valgrind:

```text
fibonacci
  overlap   SOLVES THE SAME AGAIN: O(1.618^n) solutions for O(n) states, each state was solved 440 times at n = 18
            keep the result of each state; if it is kept, the key it is kept under tells apart what is the same
```

- The state is what the result depends on. What is left in it beside that hides what is the same.
- Give it sizes in even steps, as 6, 8 ... 18, where it may grow exponentially: few doubled sizes do not
  settle that.
- A call that asks for no other state, where the same state did before, only looked up a result kept:
  it is one of the `calls`, but not of those that solve a state.
- [How often it is right](crates/cli/tests/signatures.md), next to a threshold on a single input.
- This fails no check. Declare `calls: n^2` to have one fail when a key goes wrong.

### Without saying anything

Neither has to be said in Python 3.12 and later, in WebAssembly, nor in Rust, C, C++ and Go on
x86-64 Linux. `landaulet measure` runs each function once more on its inputs and looks from outside at
what every call is given and returns, of the function and of those of your own that it calls:

```text
cut_with_a_wrong_key
  overlap   _best: SOLVES THE SAME AGAIN: O(2^n) solutions for O(n) states, each state was solved 171 times at n = 11
            keep the result of each state; if it is kept, the key it is kept under tells apart what is the same
            told apart by what did not change the result: path, kept
```

- The state is all that a call is given, with the variables outside it that it uses. What never changed
  the result on the inputs measured is left out and named: a wrong part of a key is among it. It may
  still matter on others.
- A call was in vain where it returned what one does within which all calls were in vain, as `False`,
  or changed nothing if it returns nothing. In a search for the best, as a maximum, every call returns
  something, so say there what is `useful`.
- It is told only where something is found. A function whose result depends on more than can be seen,
  as a clock or a file, is not told of, nor one with over 100,000 calls on an input (20,000 of a
  single function in a compiled program).
- What the function says itself with `state`, `node` and `useful` goes first.

A compiled program is run as it is, the optimized build, and stopped where its functions start and
return. That takes its debug information, which changes no machine code:

| | How to build it |
| --- | --- |
| Rust | `cargo landaulet measure --example NAME` asks for it. For a program that you build yourself, set `debug = true` in its profile |
| C, C++ | `-O2 -g` |
| Go | `go build`, without `-ldflags=-w` |

- What a reference, `Box`, `Vec`, `HashMap`, `BTreeMap` and the like hold is read through, as are
  `std::vector` and `std::string`. A raw pointer is an address: what is there is not looked at, and
  other containers of C++ are made of such. In Go pointers, slices and strings are read through, but
  not maps and interfaces.
- A call that the compiler put the body of in place of is not seen. GCC does so with several levels of
  a small recursion at once. What is told is then unsettled, or nothing.
- Variables outside a function are not seen, so a function whose result depends on them may be told to
  solve the same again.
- Nothing is told where several threads or goroutines call the functions, where the program starts
  another, or where watching one is not allowed.

WebAssembly is given hooks when the driver instantiates it, so do that in `build`. Its functions are given
numbers alone: what lies in memory is not looked at. Where what a function changed cannot be told, as
there and behind a raw pointer, one that always returns the same, or what it was given, is not told of.

To try: [`unsaid.py`](python/examples/unsaid.py), [`unsaid.rs`](crates/cli/examples/unsaid.rs),
[`unsaid.c`](c/examples/unsaid.c), [`unsaid.cpp`](cpp/examples/unsaid.cpp),
[`unsaid/main.go`](go/examples/unsaid/main.go) and [`unsaid.mjs`](wasm/examples/unsaid.mjs).

### Going through the same again

What is seen from outside also tells what goes through all of the same data many times. Nothing has to
be written for it here either:

```text
ranks
  rescan    _less: GOES THROUGH THE SAME AGAIN: O(n²) elements read for O(n) elements held, gone through 112 times at n = 112
            it only asks what comes before or after than: sort the elements once and search by halves, with sums kept along if it adds them up
            the same each time: numbers
```

- The data may change a little from one time to the next, as a list does that something is added to: what
  counts is how many of its elements were not there the time before.
- That a call goes through all of it shows in what it costs: at least so much for each element, over the
  sizes measured. A binary search does not, nor does a look at one place.
- It is told only of data of 32 elements or more, and only where all else that is new to a call, and what
  is new in what it returns, is a quarter of that at most: each product of a row and a column has to go
  through both, and a copy has to be written. Nothing is told of a function that calls itself, nor where
  fewer than five sizes of the data were measured.
- In Python, loops within a function are looked at like functions, and so is what goes through a list or
  a text by itself: `in`, `index`, `count`, `find`, `remove`, `sort`, `min`, `max`, `sum` and `sorted`,
  but not where that calls a function for each element, as `filter` does.
- In Rust, C++ and Go only functions are, that the compiler did not put into others. It takes the length
  of the data, so nothing is told of what lies behind a pointer in C, nor of WebAssembly.

In Python the code also tells what is done with what differs from call to call, and by that how the data
could be kept instead:

| What each call does with it | What to keep |
| --- | --- |
| compares it for equality with something of each element | a hash table |
| asks what comes before or after it | the elements in order |
| asks for the places before or after it | prefix sums, a sparse table or a segment tree |
| nothing: only the data tells the calls apart | the result, or a heap |
| something that solves a known problem, as to take the nearest | what solves that |
| anything else | not known |

What is more than to compare is looked up in [the list of problems](crates/cli/advice/problems.json) by
what is told of each element and how that is put together, such as the least of all distances:

```text
nearest_shops
  rescan    _nearest_shop: GOES THROUGH THE SAME AGAIN: O(n²) elements read for O(n) elements held, gone through 112 times at n = 112
            given x, y as q, it finds the nearest of n points in the plane to each of q: build the Voronoi diagram, and find the cell that each is in (O(n log n + q log n) in place of O(n · q))
            see https://courses.csail.mit.edu/6.854/21/Scribe/s28-voronoi/s28-voronoi.html
            no way by arithmetic and comparisons alone grows more slowly than O(n log n), if both are as large, as what solves this also finds the elements that two collections share (see whether the nearest is as far as 0): see https://ibr.cs.tu-bs.de/courses/ws2223/ag/papers/Ch3/BenOr.pdf
            the same each time: shops
```

- The list says which problem is a case of which. What solves the wider one solves its cases, and what no
  way can do for a case, none can for the wider one. It also says which problems can be solved with little
  more than one call of another, as numbers are sorted by a convex hull: what no way can do for those,
  none can for the other.
- What no way can do is told with what that rests on: that all of the input has to be read, a proof for all
  that go by some operations alone, or
  a belief such as the Strong Exponential Time Hypothesis, of which nobody has shown that it is true.
- The orders are for large `n` and `q`. For few elements, or few calls, to go through all may cost less.

Where the better way has conditions that landaulet cannot check, or none is known, that comes after the
others and in small letters: `goes through the same again`.
Each call may need all of the data for what it computes, or there may be a way that is not known here. It
is yours to judge. For the other languages nothing is told of how, only what could be.

To try: [`rescans.py`](python/examples/rescans.py), [`rescans_asked.py`](python/examples/rescans_asked.py),
[`scans.py`](python/examples/scans.py) and [`scans.rs`](crates/cli/examples/scans.rs). [`rescans.md`](crates/cli/tests/rescans.md) has how often it
is right on small programs of which that is known.

### Leaning on what nobody promised

A function can cost what it declares only because one that it calls costs less than *that* declares. The
check passes, until someone changes the function called within what it promises. `landaulet measure`
finds that, with nothing written for it:

```text
length_in_loop
  leans     ON MORE THAN length DECLARES: up to 256 calls would come to O(n²), not O(n), if each cost what it may
            length is measured to grow slower than it declares: declare that there, or O(n²) here
seldom
  leans     ON NOT CALLING pairs: no input measured makes it, but its code can, and one call with all of the input may cost O(n²), not O(n)
            measure an input that does so, or see that there is none: it is called by way of leaning::pairs
```

- Each call seen of a declared function is charged what that function declares, at the sizes that the
  call is given. How a size shows in what a function is given is learned from its own inputs.
- A call that is in the machine code, but that no input measured makes, is told of if one with all of the
  input would be too much. There may be no such input: that is yours to judge.
- It is told of declared functions only, by the name that they have in the program, and of compiled programs on
  x86-64 Linux, [built with debug information and optimized](#without-saying-anything).
- One that the compiler put into its callers is not seen. It also keeps only one of two functions that do
  the same, and then takes the calls of either for those of that one.
- It fails no check, but is a warning in SARIF. [`own.sh`](crates/rust/own.sh) has how landaulet's own CI
  fails on it.

To try: [`leaning.rs`](crates/cli/examples/leaning.rs). [`leaning.md`](crates/cli/tests/leaning.md) has how
often it is right on small programs of which that is known.

### Switching at the wrong size

Many a function goes one way for small inputs and another for large ones, as where it looks at each of a
few elements but halves many. Which size is best to switch at depends on the compiler, the processor and
the code of both, so a constant chosen once grows old. `landaulet measure` tells of that too, with nothing
written for it:

```text
switches_at_20
  switch    SWITCHES TOO LATE: goes another way after n = 20, and n = 21 then costs less than all from n = 9 on, 54% less than n = 20
            switch after n = 8, or below, if a smaller input can go the second way too, by the instructions alone
twice_from_17_by_marks
  switch    SWITCHES TOO EARLY: goes another way after n = 16, though the first, if it goes on as measured, costs less up to n = 33, 74% less at n = 17
            switch after n = 33, if a larger input can go the first way too, by the instructions alone
```

- Too late: a larger input costs less than a smaller one. The smaller could have gone the second way, for no
  more than the larger does. Nothing is assumed of how that way goes on below, so the best size may be
  smaller still. It is not told where each element more then costs as much as before, as where some are left
  over from steps of eight.
- Too early: the first way, followed on by its formula, costs less for a while. This is told only where it
  also grows faster than the second. A function may have to cost more from some size on, as where it needs
  memory, but then it grows no slower.

If you declare both ways, and the driver measures the functions called by themselves on such inputs, landaulet
sets one against the other and finds the size itself:

```rust
#[cost(if n <= SCAN_MAX { scan(n) } else { halve(n) })]
```

```text
lookup
  switch    SWITCHES TOO LATE: goes from T_scan(n) to T_halve(n) after n = 48 (SCAN_MAX), which would cost less from n = 6 on, 77% less at n = 48
            SCAN_MAX = 5 would do better, by the instructions alone
```

- It counts instructions, not time. A way that takes more of them may still be faster, as a scan that the
  processor predicts well. If you chose the constant for that, say so with
  `keep(SCAN_MAX): "a scan mispredicts no branch"`.
- It is told from a difference of 10% on. It fails no check, but is a warning in SARIF.
- Nothing is told where several sizes differ, where the cost differs with a remainder, or where fewer than
  three inputs were measured on a side or no formula follows them.
- The place where a recursion stops to call itself shows only on inputs about as small.

To try: [`switches.rs`](crates/cli/examples/switches.rs).

### Searching in vain

A search can say where a node begins and ends, first thing in each call, and where it found something:

```rust
fn search(board: &mut Board) {
    let _node = landaulet::node(); // ends with the call
    if board.is_solved() {
        landaulet::useful();
    }
    // ...
}
```

| | A node | A result |
| --- | --- | --- |
| Python | `with node():` | `useful()` |
| C++ | `landaulet::Node node;` | `landaulet::useful();` |
| C | `landaulet_node_enter();` ... `landaulet_node_leave();` | `landaulet_useful();` |
| Go | `defer landaulet.Node()()` | `landaulet.Useful()` |
| WebAssembly | imports `enterNode` and `leaveNode` | imports `useful` |

`landaulet measure --backend driver` then counts the nodes (`nodes`) and those that led to a result
(`live`), themselves or by a node within. Pruning can save the others and no more:

```text
everything
  headroom  SEARCHES MOSTLY IN VAIN: O(2^n) nodes for O(n) nodes that led to a result, 99.9% led to none at n = 14
            pruning can save at most the others: look for a tighter bound, an earlier check, or an order of choices that fails sooner
```

- What a result is, is yours to say: a solution, or one better than the best so far. A search for a
  single solution can also do with fewer by stopping there.
- It counts nodes, not what each costs.
- This fails no check. Declare `nodes: 1.6^n` to have one fail when a bound stops working.

### Dearer inputs than your own

A driver measures a function on the inputs that somebody thought of. `landaulet measure --search` looks for
others that cost more, with nothing written for it:

```text
three_way_quicksort_by_the_median
  average   T(n) = 24.4 n log₂ n + 178  (±1.2%, n½ = 3.79)
            T(n) ∈ O(n log n), as declared
  search    GROWS FASTER than T(n) ∈ O(n log n), as declared, where xs is in ascending order, then with every other one moved to the front: T(n) ∈ O(n²)
            6.7 times the usual at n = 256
            1.7 times the usual already at n = 32: xs = [1564, 42151, 73732, 103457, 162365, 210208, …]
```

- It takes the sequences in what the function is given, as lists and texts, also within objects, and puts
  others of the same length in their place: the same values sorted and then rearranged in a few steps, one
  value again and again, multiples of 65536, which fall on the same place in many a hash table, and values close to
  each other. From the dearest it goes on, step by step.
- A text is also made of a piece that often comes in yours, again and again, from the start or from the middle on,
  or of two such, one after the other. A parser is slow on the marks that it knows, as the start of a comment, so
  let the driver make texts that are full of them.
- So what it finds is a recipe that makes such an input of any size. That is measured on sizes up to 2048, or up to
  256 in Python, and none larger than your own, and set against what you declare of the worst: `worst: ...`, or else
  the average. What is slow only on a larger input is not found.
- Several sizes grow side by side there, as in the input of yours where they are closest to each other.
- What is sorted in all of your inputs stays sorted, as for a search by halves. What else they have in common,
  no value twice and none out of some range, may go, but then landaulet says so, and it is a warning: whether the
  function is meant for such inputs is yours to know. If it grows too fast on inputs like yours, the check fails.
- If that is as it should be, declare it: `#[cost(n * log(n), worst: n^2)]`. With `worst: ?` you are told how
  the dearest inputs found grow.
- That nothing was found does not show that there is nothing. Numbers that stand alone are not changed, nor how
  long a sequence is, and what two parts of an input have to do with each other is not looked for, as where points
  have to lie on a circle. [How often it is right](crates/cli/tests/adversaries.md), and how often in
  [well-known programs in C and C++](real/README.md).
- `--format json` has the whole example. A driver in Python can be run on it: `run ... with '{"xs": ...}'`.

It works with drivers in Python 3.12 or later, Rust, C and C++. The others do not say where their inputs are
yet.

In Rust, C and C++ the sequences are found in memory, in what the driver readies, with the help of the debug
information, so this takes Linux on x86-64 and `cargo landaulet`, `debug = true` in the profile, or `-g`. They
go by their places there: `input.0.points` is the field `points` in the first part of the tuple.

- Vectors, slices, arrays, strings and `VecDeque`s are changed, also within structs, but not hash tables,
  trees and enums. In C++ these are `std::vector`, `std::array`, `std::string`, and what a pointer leads to. A
  sequence of structs is rearranged as a whole, and each number in them as a sequence of its own,
  `input.cost`: the invariants of a type are not known, so a value that its functions would never make may
  come up.
- An input is left out if the function panics on it or keeps the processor busy for more than 0.1 s.
- <a id="pointers-in-c"></a>In C nothing says what a `void *` is, nor how much there is where a pointer leads.
  landaulet finds out what the state is by the variables that `work`, `fresh`, `drop` and `build` keep it in,
  as in `heap *of = state;`. How many there are it finds out by how much `malloc` of glibc lent there, by the
  numbers in the same struct and the sizes of the input, and for a `char *` by the zero at its end. A pointer
  to what `malloc` did not give out, as to a static array or into the middle of another, is taken to lead to
  one thing or none. Where nothing is seen that could be changed, landaulet says so.

To try: `landaulet measure --search --backend driver -- python3 python/examples/adversaries.py`
([source](python/examples/adversaries.py)), which counts steps of Python, as above, and
`cargo landaulet measure --search --example adversaries` ([source](crates/rust/examples/adversaries.rs)).
There are some in [C](c/examples/adversaries.c) and [C++](cpp/examples/adversaries.cpp) too, which say how to
build them.

### Giving a secret away

A comparison that stops at the first wrong byte tells by its time how many were right, and a table read at
a secret place leaves a trace in the cache. Name what is secret, and `landaulet measure` looks for two values
of it that the function treats differently:

```rust
#[cost(bits, constant_time: exponent)]
#[inline(never)]
fn power(base: u64, exponent: u64, bits: u32) -> u64 {
```

```text
power
  secret    GIVES exponent AWAY by which way it goes
            crates/cli/examples/secrets.rs:67: which way it goes
            227 instructions and 234 at bits = 4, where
            input.1 is 0 or 1
```

- The function is called on inputs that differ in the secret alone, up to some 250 of them for each of three
  sizes. No other instruction may run, nothing in memory may be read or written elsewhere, and no division in
  the program's own code may be given another number: dividing takes longer for some. If anything differs, the
  check fails.
- `constant_time` takes the name of a parameter, or of a place in what `Bench` readies: `input.1` is the second
  part of a tuple, and `key` the field of that name in any struct. Say it once for each secret. The function has
  to be one that the compiler does not put into its callers, as with `#[inline(never)]`, or
  `__attribute__((noinline))` in C and C++.
- How long an input is counts as known to all, and only its contents are changed. A secret on which the function
  panics or takes more than 0.1 s is left out.
- A function that leaves something behind, as a list of what went wrong, does not do the same twice in a row. Then
  each secret is tried in a process of its own, and only 48 of them, as that takes longer.
- The result is part of what it does: a function that builds an error only if the key is wrong goes another way
  then. Check the part that compares by itself, where whether it succeeded is no secret.
- That nothing was found does not show that there is nothing. Values are tried that lie near the driver's own or
  near the other inputs, that are drawn by chance, or that stand in the code, but a branch on a rare one can be
  missed. Nor does it look at what the processor does on its own, at other instructions that take longer for some
  numbers, as those on floats, or at divisions in libraries. It is about the program as it was compiled there:
  another compiler may make a branch where this one made none.
- [How often it is right](crates/cli/tests/secrets.md), and how often in
  [well-known programs in C and C++](real/README.md).

It works with drivers in Rust, C and C++, on x86-64 Linux, with `cargo landaulet`, `debug = true` in the
profile, or `-g`. Elsewhere it says that it was not checked. In C and C++ the declaration is the text that the
driver has anyway: `.cost = "n, constant_time: key"`. What a pointer in C leads to is found out
[as above](#pointers-in-c).

To try: `cargo landaulet measure --package landaulet-cli --example secrets`
([source](crates/cli/examples/secrets.rs)). There are some in [C](c/examples/secrets.c) and
[C++](cpp/examples/secrets.cpp) too.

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

Pass `--format json` to `measure` or `fit` for machine-readable output, or `--format sarif` to
`measure` for SARIF 2.1.0 diagnostics in CI and editors. `landaulet report REPORT.json` renders a
self-contained HTML/SVG report (with optional `--against BASE.json` and `--output FILE`).

### Keeping what was promised

`measure` tells whether a function costs what it declares, but not whether it still declares what it did.
One that now declares `n` and costs O(n) passes, though its callers may rely on the `log(n)` that it declared
before. `landaulet compare` sets the promises of two versions against each other:

```sh
landaulet compare --since main --example own    # builds and measures both
landaulet compare before.json after.json        # reports of `landaulet measure --format json`
```

```text
look
  breaks    PROMISES LESS on average and at worst: O(log n) before, now only O(n)
            see that no caller needs what it promised
counts
  breaks    PROMISES LESS on average and at worst: O(n log n) before, now only O(n²)
            see that no caller needs what it promised
  why       it calls look, see above
starts_to_lean
  leans     ON MORE THAN roomy DECLARES: up to 256 calls would come to O(n²), not O(n), if each cost what it may
            roomy is measured to grow slower than it declares: declare that there, or O(n²) here
...
of the functions, 7 BREAK what they promised; 3 LEAN on what nobody promises, and did not before; 5 keep what they promised
```

| | |
| --- | --- |
| `breaks` | It promises less than it did, counting what the functions that it names promise, or no longer costs what it promises. Only this fails. |
| `leans` | It holds, but newly relies on [what nobody promised](#leaning-on-what-nobody-promised). |
| `unclear` | The measurements do not tell, the sizes have other names, or the function is gone or has another name. |
| `grows`, `better` | It costs more than before, but no more than it promised, or it promises more. |

- `--since` takes what the current commit and the revision last had in common, checks it out beside your
  files and removes it again. It is for Cargo targets. For others, measure both versions yourself.
- *why* names the functions called that changed too. It explains, and is no proof. Every function is
  checked whatever its callees do, so a call that was not seen hides nothing that was measured.
- A weaker promise fails even if you mean it, once: the next change is compared with the new one.
- It compares how costs grow and the numbers of `max`, `half` and `fixed`. For a cost that is 5% greater
  there is `--against`. How often `every` comes is not compared, nor from which size on another formula holds.

[`compare.md`](crates/cli/tests/compare.md) has how often it is right on small functions of which that is
known.

## Proving a bound

Measurements tell what the inputs measured cost. `landaulet prove` is an experiment that tells of some
functions what holds for every input. It needs nothing written in the code:

```sh
pip install --requirement prove/requirements.txt
landaulet measure --format json --example sorts > report.json
landaulet prove --with "python3 prove/rust.py" --report report.json src/sorts.rs
```

```text
binary_search
  proved    T(xs.len) ≤ log₂ xs.len + 3 steps for every input, which is O(log xs.len)
            measured as O(log xs.len) too
sieve
  measured  no bound was found for every input
            only measured, as O(composite.len): other inputs may cost more
strides
  endless   NEVER ENDS for xs = [0, 1, 2, 3, 4], step = 0
            measured as O(xs.len), for inputs for which it ends
not understood, a call of a function that it is given: twice
of the functions, 1 proved for every input; 1 NEVER END for some input; 1 only measured; 1 not understood
```

The source is a file, or the directory of a package. Without `--report` it looks for the lowest bound
that it can prove; with it, first for the one that is measured. `--format json` has the bounds as
formulas, and for a function without one what was tried.

- **A step is a call of a function or a turn of a loop, not an instruction.** The compiler may do away
  with steps, or do more in one of them: of two equal calls it may make one. A call of the standard
  library takes a step for each element that it goes over, for each comparison of a search or a sort,
  and for the length of each text that it copies, compares or shows, and none if it goes over nothing.
- A bound holds where each size is 1 or more, on a 64-bit machine, in a build without overflow checks.
  In one with them a run can only be shorter. Of a hash table it takes for granted that few keys
  share a place.
- It understands structs, enums, methods, closures, iterators, texts, floats and what the standard
  library offers for them. A generic function has a bound for each thing that it is called with, and
  none by itself. Told as not understood are `dyn`, `RefCell`, what other libraries do, and functions
  that call something not understood.
- It knows nothing of what collections hold, so a bound that depends on that is not found.
- A bound can be far above what a function takes. Where a loop goes over lists in a list, for one, each
  of them is counted as long as the longest.
- It reads what the compiler makes of the source before it optimizes, as the compiler that is pinned
  here writes it. Another version may write it differently, which is then told as not understood.
- What has to be right for a proof to hold is how [`prove`](prove/prover.py) reads that, what it
  takes for granted of logarithms, and [Z3](https://github.com/Z3Prover/z3). Its tests hold the
  first against the compiled program and the second against numbers. What it says of the [standard
  library](prove/library/__init__.py) is written by hand. Nothing else checks a proof.
- It looks for up to a minute for each function, or as long as `PROVE_SECONDS` says. On a slower
  machine it may find less.
- This fails no check, not even for a function that never ends.

For another language write [a program that answers the same question](crates/cli/src/finding/proof/claims.rs).

## What did not change

Landaulet keeps what it counted in `~/.cache/landaulet`, or in `$XDG_CACHE_HOME/landaulet`, and the
next time counts only the functions that changed since:

```text
unchanged and not counted again (--anew counts them): sum, twice
```

A function is unchanged if the machine code that ran while it was measured is the same, its own and
that of all it called, and so is the data that this code reads. Where they lie in the program does
not matter, so a change of one function does not make the others count as changed. A new compiler or
a new version of a library does if it changes that code. As a check, the runs with the highest cost
are counted again, and all the others too if they do not give the same number.

If the driver says that it is made of source files, as one in Python does, all its functions count as
changed when one of those files does. The same holds for a program without symbols, or for another
processor than x86-64. Another version of Valgrind or of landaulet, or a change of the C library,
makes landaulet count everything again.

## Another language

A driver is any program that answers two commands, `describe` and `run`. The
[`landaulet-protocol`](crates/protocol/src/lib.rs) crate describes them, and
[`python/landaulet`](python/landaulet/__init__.py) is a whole implementation in one file.

## License

[MIT](LICENSE-MIT) or [Apache-2.0](LICENSE-APACHE), at your option.

Unless you explicitly state otherwise, any contribution intentionally submitted for inclusion in
the work by you, as defined in the Apache-2.0 license, shall be dual licensed as above, without any
additional terms or conditions. [`CONTRIBUTING.md`](CONTRIBUTING.md) says more.
