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

### Changed

- **Piecewise DP performance**: Added an $O(n)$ exact single-piece fast path and branch-and-bound pruning to `pieces` in `crates/core` (#14).
- **Arbitrary-dimension order containment and Lean 4 proofs**: Extended `Order::is_within` and `Order::from_iter` from pairwise checks to full convex-hull LP containment using a pure-Rust two-phase Simplex solver (handling 3+ size variables such as $n \cdot m \cdot k \le n^3 + m^3 + k^3$), and generalized the corresponding Lean 4 proofs in `lean/Landaulet/Order.lean` (#17).

[Unreleased]: https://github.com/perforate-org/landaulet/compare/main...HEAD
