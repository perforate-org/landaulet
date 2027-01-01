# landaulet: rules for contributors and agents

Code, comments, commit messages and pull requests are in English.

## Shape

- `crates/core`: formulas, orders, declarations, and finding the formula that measurements follow.
  It knows of no programming language and of no way to count a cost.
- `crates/protocol`: what a driver, a program in any language, tells landaulet, and what landaulet
  asks of it.
- `crates/cli`: the `landaulet` command, which counts with Valgrind. `measured/count` keeps the
  counts and tells by the machine code which still hold. `measured/native` watches a compiled
  program, given its debug information, to see what its functions are given and return. `costs/` has the costs of the
  standard libraries, and `advice/` what to call instead of them,
  and the best ways to solve well-known problems.
- `crates/rust` and `crates/macros`: a driver's part in Rust. `python`, `c`, `cpp`, `go` and `wasm`:
  the same in other languages. `drivers/check.sh` tests the last four.
- `guess`: a program that asks a model which known problem a function solves, and the functions that
  tell how often it is right. `landaulet` runs it, or any other that answers the same, for `--guess`.

- `prove`: a program that proves how many steps functions in Rust take at most. `landaulet prove` runs
  it, or any other that answers the same. What a proof rests on is how it reads a program, `library/`
  and `lemmas.py`: a mistake there makes false ones. `prover.py` names the files.

- `lean`: proofs that the rules by which orders are compared are right. A change of `Order` or of how
  `Cost` is put together changes them too.

What one language needs stays in its part. Another language is another directory that speaks the
protocol, and a file in `costs/` and in `advice/`.

## Design principles

- DRY: one definition per rule or format.
- Behaviour lives in types (enums, newtypes), not `bool` or strings.
- Encapsulation: private fields, `#[non_exhaustive]` where a public type may grow, narrow
  interfaces.
- No `mod.rs`; use `foo.rs` + `foo/`.
- The heaviest functions of `crates/core` are declared in `crates/rust/examples/own.rs`. A new one
  that is as heavy goes there too.
- Library code never panics: no `unwrap`, `expect` or indexing.
- Lints are not silenced with `allow`; where an exception is justified, use
  `#[expect(lint, reason = "...")]`.
- Errors of `deslop-please` are fixed from first principles, not by moves that hide them: which
  module belongs at which layer, and why does anyone need that field?
- A result that the measurements do not settle is shown as unsettled, never as the closest guess.

## Gate (CI runs these)

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace                       # needs Valgrind
RUSTDOCFLAGS="-D warnings" cargo doc --workspace --exclude landaulet-cli --no-deps
RUSTDOCFLAGS="-D warnings" cargo doc -p landaulet-cli --no-deps    # apart: it has the library's name
(cd python && python3 -m unittest discover -s tests)
(cd guess && python3 -m unittest discover -s tests)
(cd prove && python3 -m unittest discover -s tests)    # needs what `prove/requirements.txt` names
cargo test --release -p landaulet-cli --test secrets    # left out without `--release`
cargo build --release --workspace --bins --examples
drivers/check.sh target/release/landaulet    # C, C++, Go and WebAssembly; needs gcc, clang, Go and Node
target/release/landaulet measure --against crates/cli/costs/rust.json -- target/release/examples/std
crates/rust/own.sh target/release/landaulet    # what landaulet itself costs, and leans on
deslop-please                                # cargo install --locked deslop-please@0.1.4
qlty smells --all                            # must find nothing
cargo deny check
cargo machete
gitleaks git .
lean/check.sh                                # needs Lean, `lean/README.md`
zizmor --offline .github
```

After a change of the pinned compiler or of the image in CI, whose C library allocates, record the costs of its standard library with `--record` in
place of `--against`, and look at what changed.
