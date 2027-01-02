# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Added

- **Roadmap**: Added `ROADMAP.md` outlining Phases `0.1` through `1.0` and beyond (#11).
- **`no_std` support for `landaulet` (`crates/rust`)**: Gated the driver runtime (`Suite`, `Bench`, `Points`, `serde_json`) behind the default `std` feature so `#[cost(...)]`, `of!`, `Declared`, and `Constant` work in pure `core` / `#![no_std]` crates (#12).
- **JSON and SARIF output**: Added `--format json` and `--format sarif` to `landaulet measure` (and `--format json` to `landaulet fit`) for CI annotations and external tooling (#13).
- **Declaration-guided fitting**: Added `explore_with` and `pieces_with` in `crates/core` so terms from a function's declaration are tested as candidate hypotheses during curve fitting (#14).
- **HTML/SVG reports**: Added `landaulet report [--against BASE.json] [--output FILE] REPORT.json` to render self-contained HTML reports with inline SVG charts, fit curves, residuals, $n_{1/2}$, and baseline diffs (#15).
- **`cargo landaulet` subcommand**: Added the `cargo-landaulet` binary and `--example`, `--bin`, `--package`, and `--profile` options to `landaulet measure` for automatic Cargo driver builds (#16).
- **Single-process Callgrind batch measurement**: Added optional `driver batch` protocol support (`Description::batch_marker`) for both Rust (`*landaulet_batch_boundary*`) and Python (`getsid`) drivers using Callgrind `--combine-dumps=yes --dump-before=<marker> --zero-before=<marker>`, plus `--batch` and `--no-batch` CLI flags (enabled automatically for interpreted drivers) (#18).
- **Benchmark input adapters**: Added zero-dependency Rust adapters in `landaulet::adapt` (`points_from_usize`, `sized`, `batched`, `batched_ref`) for `criterion` / `gungraun` generators, Python adapters (`parametrize_points`, `from_parametrize`, `from_pedantic`) for `pytest` / `pytest-benchmark`, and PyPI metadata in `python/pyproject.toml` (#19).
- **Named deterministic metrics & Callgrind cache/branch simulation**: Added `Metric` (`l1_misses`, `ll_misses`, `branches`, `mispredicts`, `space`, `allocs`) in `crates/core` and `--metric` / `--cache-sim=yes` / `--branch-sim=yes` integration in `crates/cli` with text, JSON, and SARIF reporting (#21).
- **Valgrind DHAT heap metrics**: Integrated `valgrind --tool=dhat` in `crates/cli` to deterministically measure per-call allocated bytes (`space`) and allocation counts (`allocs`) (#22).
- **AArch64 (ARM64) binary-normalized incremental caching**: Added a pure-Rust AArch64 instruction decoder and normalizer in `crates/cli` so incremental caching works on ARM64 Linux as well as x86-64 (#23).
- **Python standard library costs & advice**: Added `python/examples/std.py`, Callgrind-recorded `crates/cli/costs/python.json`, `crates/cli/advice/python.json`, and arity-matched no-op baselines in the Python driver (#24).
- **Header-only C++17 driver & STL costs**: Added zero-dependency `cpp/landaulet.hpp`, `cpp/examples/std.cpp`, recorded `crates/cli/costs/cpp.json`, and `crates/cli/advice/cpp.json` (#25).
- **Header-only C11 driver & libc costs**: Added zero-dependency `c/landaulet.h`, `c/examples/std.c`, recorded `crates/cli/costs/c.json`, and `crates/cli/advice/c.json` (#26).
- **Protocol conformance test suite**: Added `landaulet check-driver -- DRIVER [ARGUMENT ...]` to validate any language driver's `describe`, `run`, `batch`, `count`, and error handling without Valgrind (#27).
- **Pluggable driver counting backend & Python `sys.monitoring` counter**: Added `Counted` and `Description::counter` to `crates/protocol`, `--backend valgrind|driver` to `landaulet measure`, and a PEP 669 `sys.monitoring` bytecode instruction counter in `python/landaulet/counter.py` (#28).
- **Custom domain metrics & Python `tracemalloc` hooks**: Added `Metric::Custom(String)` (`metric(<name>): <cost>`), `landaulet.record(metric, value)`, `landaulet.track_memory("space")`, and `python/examples/domain_metrics.py` verifying memory, message size, and SQLite query counts without Valgrind (#34).
- **Native driver metric recording hooks**: Added `landaulet::record` / `landaulet_record` and `count` mode (`counter: "driver"`) to the Rust, C++17, and C11 drivers (#30).
- **Go driver & stdlib costs**: Added zero-dependency `go/` driver with `GOMAXPROCS(1)` / GC control, `Record()` / `TrackAlloc()`, `GODEBUG=asyncpreemptoff=1` for Callgrind compatibility, `go/examples/std/main.go`, `crates/cli/costs/go.json`, and `crates/cli/advice/go.json` (#31).
- **WebAssembly basic-block fuel driver**: Added zero-dependency `wasm/` basic-block fuel instrumenter and driver (`counter: "wasm-fuel"`) with runnable `.wasm` examples and Node.js tests (#32).
- **Zero-overhead ghost mode**: Added compile-time / zero-overhead ghost code erasure (`landaulet::ghost!` under `default-features = false` in Rust, `-DLANDAULET_GHOST` in C/C++, `-tags landaulet_ghost` in Go, and `ghost()` / `-O` / `LANDAULET_GHOST=1` in Python) (#33).
- **Exponential and branching-factor models**: Added `b^n` and `n * b^n` to formulas, order comparison, curve fitting and the Lean proofs (#36).
- **Overlapping subproblems**: Added `state` to the Rust, Python, C, C++, Go and WebAssembly drivers, the metrics `calls`, `states` and `solved`, and a diagnosis in text, JSON, SARIF and HTML of functions that solve the same subproblems again, for `--backend driver` (#37). A call that only looks up a result kept is not one that solves its state: it asks for no other, where the same state did before.
- **Pruning headroom**: Added nodes of a search and `useful` to the same drivers, the metrics `nodes` and `live`, and a diagnosis of how much of a search led to no result.
- **Signatures without annotations**: Added the optional `driver observe` to the protocol, which tells the calls within a function, their inputs and results. `landaulet measure` finds overlapping subproblems, broken memo keys and pruning headroom from it with nothing written in the function. The Python driver observes with `sys.monitoring`. Programs in Rust, C, C++ and Go are watched by `landaulet` itself on x86-64 Linux, with their debug information, which `cargo landaulet` now builds with. The WebAssembly driver adds hooks to the module.
- **Signatures next to a threshold**: Added recursions and searches of which it is known whether there is something to save, and a test that sets the signatures and a threshold on a single input against that (`crates/cli/tests/signatures.md`).
- **Data gone through again**: `landaulet measure` tells which functions, and in Python which loops and calls such as `in` and `max`, go through much the same data in each of many calls, though it may change a little in between, and in Python what it could be kept as instead (`crates/cli/tests/rescans.md`).
- **What repeated scans ask for**: Where the calls that go through the same data do more than to compare, `landaulet measure` tells in Python which known problem they solve together, such as the nearest of many numbers, with a better way or with what no way can do, in text, JSON, SARIF and HTML. The protocol has the optional `asks` for it.
- **Problems as a graph**: `advice/problems.json` has 17 more problems, says which problem is a case of which, and what no way to solve one can do, which `solves:` tells too.
- **What no way can do**: 80 of the 110 problems in `advice/problems.json` have a lower bound, and it says which problem solves another with little more than one call, so that the bound of that holds of it too. `solves:` tells it with the steps. `sort` is a problem too.
- **Switches out of place**: `landaulet measure` finds where a function goes another way for larger inputs, and tells where that is too late or too early, with the size or the value of the constant that would do better, in text, JSON, SARIF (a warning) and HTML. `keep(CONSTANT): "..."` says that it is on purpose.
- **Search for dearer inputs**: `landaulet measure --search` looks for inputs on which a function grows faster than it declares at worst, with nothing written for it, and shows how to make them at any size and the smallest that tells, in text, JSON, SARIF and HTML (`crates/cli/tests/adversaries.md`). The protocol has the optional `driver given` and `driver counts` and runs `with` other values for it, which the Python driver answers. In Rust the sequences are found and replaced in the driver's memory, by its debug information.
- **Leaning on what is not declared**: `landaulet measure` tells which functions cost what they declare only because one that they call costs less than it declares, or because no input measured makes a call that the code can, in text, JSON, SARIF (a warning) and HTML, for compiled programs on x86-64 Linux with debug information (`crates/cli/tests/leaning.md`).
- **Promises kept**: `landaulet compare` tells whether every function still keeps what an earlier version of it declared, which functions newly lean on what nobody declares, and which change of a function called may be why, in text and JSON (`crates/cli/tests/compare.md`). It reads two JSON reports, which now hold the `facts` for that, or with `--since REVISION` measures both versions of a Cargo target.
- **`landaulet prove`** (experimental): Tells for which functions in Rust it is proved how many steps they take at most, whatever they are given, which are only measured, and which never end for some input. Nothing has to be written in the code. The prover is a program of its own in `prove/`, which needs Python and Z3, and can be replaced as that of `--guess` can (#60).
- **`landaulet prove` reads more**: Structs, enums, methods, closures, iterators, texts, floats, generic functions as they are called, and the standard library, of which each call now takes the steps that its elements ask for. Where no formula is found, a bound is read off how often each loop can turn at most. Of the 823 functions of `landaulet-core`, 691 have a bound; none had one before (#61).
- **Secrets given away by timing**: `constant_time: key` in a declaration has `landaulet measure` look for two values of `key` on which the function runs other instructions, reads or writes memory elsewhere, or divides other numbers, and fail with both and the lines if there are such, in text, JSON, SARIF and HTML, for Rust on x86-64 Linux with debug information (`crates/cli/tests/secrets.md`). `Instead::Bytes` is now written as hexadecimal text in the protocol.
- **Dearer inputs and secrets in C and C++**: `landaulet measure --search` and `constant_time` work with the drivers in C and C++ too, on x86-64 Linux with `-g` and with nothing else to write. What a `void *` in C is and how much there is where a pointer leads is found out from the program and from the allocator of glibc. The drivers take runs `with` other bytes, and `batch` lines of any length. An array of up to three numbers within a sequence, such as a point, is now changed number by number, also in Rust.

### Fixed

- **Nothing to search**: `--search` says so where it sees nothing in the inputs that it could change, in place of saying nothing.
- **Costs that go up and down at random**: Where a cost depends on random values, `landaulet measure` no longer takes a formula that a few sizes follow by chance for a broken promise. All measurements together tell, and show many broken promises that were left unsettled before.
- **`peaks`**: Its declaration in `examples/own.rs` said `n * log(n)` for the worst case too, where it looks for formulas and costs as much as `pieces`. It now says so, and is measured there.
- **Batch measurement of Rust drivers**: the first run in each process was counted with what the driver readies only once, up to some 400 instructions.
- **Growth taken for a peak**: The largest size measured is no longer reported as "dearer at single sizes" where the growth up to it explains its cost, as among small sizes or with exponential growth.

### Changed

- **Piecewise DP performance**: Added an $O(n)$ exact single-piece fast path and branch-and-bound pruning to `pieces` in `crates/core` (#14).
- **Arbitrary-dimension order containment and Lean 4 proofs**: Extended `Order::is_within` and `Order::from_iter` from pairwise checks to full convex-hull LP containment using a pure-Rust two-phase Simplex solver (handling 3+ size variables such as $n \cdot m \cdot k \le n^3 + m^3 + k^3$), and generalized the corresponding Lean 4 proofs in `lean/Landaulet/Order.lean` (#17).

[Unreleased]: https://github.com/perforate-org/landaulet/compare/main...HEAD
