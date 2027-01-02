# Roadmap

`landaulet` is currently a `0.0.1` prototype. It counts instructions, cache and branch misses and heap use with Valgrind on Linux, and what a driver counts by itself elsewhere.
This roadmap outlines the planned progression from a prototype to a practical, multi-metric complexity verification and optimization tool.

All phases keep the core principles from [`AGENTS.md`](AGENTS.md): deterministic measurements, honest reporting of unsettled results, language-agnostic protocol design, and formal proofs in `lean/` for order and cost algebra.

The marks say what the code held on 2027-01-01. [`CHANGELOG.md`](CHANGELOG.md) has the details of what is done.

- ✅ done
- 🚧 begun: the status line says what is there and what is missing
- ⬜ not begun

---

## Phase 1 (`0.1`): Foundations and adoption

Goal: make `landaulet` fast enough and easy enough for external projects to adopt in CI.

**Where it stands:** nearly done. What keeps the exit criterion open is that nothing is published: the crates are installed from Git.

- ✅ **Single-process measurement**
  Use Callgrind client requests (`CALLGRIND_START_INSTRUMENTATION` / `CALLGRIND_DUMP_STATS`) to measure multiple input sizes in one driver process instead of spawning Valgrind per size and round, reducing startup overhead (especially for Python drivers).\
  _Status:_ done with Callgrind's `--dump-before` and `--zero-before` in place of client requests. It is on by itself for interpreted drivers, and with `--batch` for others.
- **Generalizing the math core and proofs**
  - ✅ Extend `Order::is_within` in `crates/core` from pairwise checks to convex-hull / linear-programming containment so comparisons are complete for 3 or more size variables, and update the Lean proofs in `lean/Landaulet/Order.lean`.\
    _Status:_ the proof that a yes is right holds for any number of sizes. That a no is right, too, is proved for one size and tested for more.
  - ✅ Feed terms from the user's declaration into `explore` as candidate hypotheses, and improve the $O(n^3)$ dynamic programming in `pieces`.
- **Packaging, CI integration, and visualization**
  - 🚧 Publish the Rust crates to crates.io and the Python driver to PyPI; add a `cargo landaulet` subcommand.\
    _Status:_ `cargo landaulet` is there. Neither crates.io nor PyPI has a package, and `publish = false` is still set.
  - ✅ Make `landaulet` (`crates/rust`) `#![no_std]` under `default-features = false`—keeping `#[cost(...)]` and metadata pure `core` while gating the driver runtime (`Suite`, `Bench`, `serde_json`) behind `std`—so `no_std`, embedded, and Wasm libraries can annotate functions directly (with optional `no_std + alloc` for `crates/core` and `crates/protocol` later).\
    _Status:_ `crates/core` and `crates/protocol`, which were optional, still need `std`.
  - 🚧 Add machine-readable JSON and SARIF output for pull-request annotations and external tooling, plus a self-contained HTML/SVG report (`landaulet report`) plotting fit curves, residuals, $n_{1/2}$, crossover points, bottleneck regimes, and PR diffs.\
    _Status:_ JSON, SARIF and the HTML report with fit curves, errors, $n_{1/2}$ and the difference from a baseline are there. Crossover points are told in words but not drawn. Bottleneck regimes are missing.
  - ✅ Provide thin adapters so existing `criterion`, `gungraun`, or `pytest` input generators can be reused without rewriting drivers from scratch.

Exit criterion: an external Rust or Python repository can add `landaulet` to CI with minimal boilerplate and get fast, incremental complexity checks on pull requests.

---

## Phase 2 (`0.2`): Multi-metric cost model and platforms

Goal: move beyond "instruction counts on x86-64 Linux only" by generalizing `crates/core` to named deterministic metrics while keeping non-deterministic wall-clock jitter out of scope.

**Where it stands:** named metrics, ARM64 caching and the drivers are there. Locality, parallelism, GPU, microarchitecture and data movement are not begun.

- **Space, cache, and memory locality**
  - 🚧 Integrate Valgrind `--cache-sim=yes` (L1/LL cache misses), `--branch-sim=yes` (deterministic branch misprediction counts), and DHAT (allocation counts and peak heap usage) so declarations such as `space: n` and `allocs: 1` are fitted and checked with the same machinery.\
    _Status:_ cache, branches, `allocs` and `space` are there. `space` is all that a call allocates, not the peak: that is missing.
  - ⬜ Measure hardware-independent locality metrics from memory traces: **temporal locality** (reuse / stack distance to predict cache-thrashing cliffs), **spatial locality & prefetchability** (stride regularity, pointer-chasing / memory-level parallelism (MLP) ratio, and cache-line utilization to surface AoS → SoA, hot/cold splitting, and prefetch/batching opportunities), **TLB / page locality**, and **false sharing** across threads.
- **Systems, hardware, and protocol metrics (pluggable backends)**
  Keep `crates/core` agnostic of how a metric is counted, and feed deterministic domain metrics through the driver/backend layer:
  - ⬜ **CPU microarchitecture, prediction & SIMD**: combine Callgrind basic-block execution counts and branch-misprediction counts with static out-of-order / ILP throughput modeling (LLVM-MCA / uiCA, capturing loop-carried dependency chains and execution-port pressure) to validate SIMD, branchless (`CMOV`), unrolling, and assembly optimizations deterministically.\
    _Status:_ branch mispredictions are counted, but nothing models throughput.
  - ⬜ **Multicore parallelism (Work–Span)**: measure fork-join task graphs for total work $W(n)$, critical-path span $D(n)$, and lock/atomic contention (`#[cost(work: n * log(n), span: log(n)^2)]`).
  - ⬜ **GPU (asymptotic Roofline)**: fit FLOPs, global memory transactions, host↔device transfers, and warp divergence to track arithmetic intensity $I(n) = \text{flops}(n)/\text{bytes}(n)$.
  - 🚧 **Async, network, and storage I/O**: count deterministic sequential round trips (RTT / `await` depth), RPC/SQL query counts (catching N+1 regressions), payload bytes, external-memory page I/O, and read/write/space amplification.\
    _Status:_ a driver can `record` any count of its own and declare it, as `metric(queries): 1`. Nothing counts round trips, queries or bytes by itself.
  - ⬜ **Data-movement & communication bottleneck modeling ($\alpha$–$\beta$ model)**: unify CPU↔RAM, CPU↔GPU (PCIe), CPU↔disk, and external network boundaries under $T_{\text{comm}}(n) = \alpha \cdot \text{Count}(n) + \beta \cdot \text{Bytes}(n)$ to diagnose compute-to-communication ratios, separate latency-bound ($\alpha$: batching, pipelining, kernel fusion) from bandwidth-bound ($\beta$: compression, predicate pushdown, sparsity) regimes, predict hardware-profile crossover sizes, and distinguish synchronous ($T_{\text{compute}} + T_{\text{comm}}$) from overlapped asynchronous ($\max(T_{\text{compute}}, T_{\text{comm}})$) execution.
  - ⬜ **Compiler, abstraction, and compile-time overhead**: track indirect calls (devirtualization / lost inlining), instruction-cache misses, generated `code_bytes`, and compile-time scaling (e.g., procedural macros, trait resolution, or templates blowing up super-linearly with input size $n$).\
    _Status:_ indirect branches and instruction-cache misses are counted, but only within `branches` and `l1_misses`.
  - 🚧 **Economic / resource-unit models**: support cloud billing, gas/cycles (e.g., Wasm / Internet Computer), and token/API-call metrics to catch denial-of-wallet regressions.\
    _Status:_ WebAssembly fuel is counted, and a driver can `record` other units. There is no model of what they cost.
- **ARM64 incremental caching and pluggable backends**
  - ✅ Add AArch64 instruction decoding to `crates/cli/src/measured/count/image.rs` so binary-normalized incremental caching works on ARM64 Linux as well as x86-64.\
    _Status:_ unit tests check the decoder. No CI job runs on ARM64.
  - 🚧 Abstract the measurement backend to support alternatives such as Linux `perf_event_open`, Wasm fuel, and interpreter bytecode counters, with robust regression (e.g., Huber loss / outlier re-measurement) for hardware-counter backends that exhibit minor measurement jitter.\
    _Status:_ `--backend driver` takes WebAssembly fuel, Python's bytecode counter and what other drivers count. `perf_event_open` and robust regression are missing.
- **Multi-language support strategy**
  Expand language coverage in tiers matched to each runtime's measurement characteristics:
  - ✅ **Python completion**: add recorded costs and replacement rules (`costs/python.json`, `advice/python.json`) for built-in collections (`list`, `dict`, `set`, `bisect`, `heapq`), and add a lightweight bytecode / `sys.monitoring` backend for fast cross-platform order checks alongside Valgrind for C-extension accuracy.
  - 🚧 **AOT native languages (C/C++, Go, Zig)**: provide thin drivers (starting with header-only C/C++ and STL `costs/cpp.json` / `advice/cpp.json`, then Go with deterministic GC/`GOMAXPROCS=1` control), reusing Valgrind and `Image` binary-normalized incremental caching directly.\
    _Status:_ C, C++ and Go have drivers, recorded costs and advice. Zig is missing.
  - 🚧 **Wasm and JIT/VM runtimes (JS/TS, JVM, .NET)**: support WebAssembly fuel as a cross-platform deterministic backend, and extend `crates/protocol` with an explicit `warmup` phase (or `--jitless` order-only mode) so JIT compilation noise does not corrupt curve fitting.\
    _Status:_ WebAssembly fuel is there. JavaScript, the JVM, .NET and a `warmup` phase are missing.
  - 🚧 **Scaling to community languages**: ship a protocol conformance test suite so external drivers (Ruby, OCaml, Swift, etc.) can be validated automatically, and keep advice DRY by mapping each language's standard library calls to shared concept nodes in the algorithm knowledge graph.\
    _Status:_ `landaulet check-driver` is the conformance suite. Advice is still written for each language, as the knowledge graph has no standard library calls.

Exit criterion: regressions that trade fewer instructions for worse locality, memory, parallelism, I/O, or round trips are caught; incremental caching works on both x86-64 and ARM64; and drivers for Python, C/C++, and Wasm are supported alongside Rust.

---

## Phase 3 (`0.3`): From verification to discovery and tuning

Goal: move from checking hand-written inputs to automatically discovering worst cases, structural optimization opportunities, and optimal thresholds.

**Where it stands:** exponential growth, the first signatures, the check of where to switch, a search for worst cases in Python, Rust, C and C++, and a check for timing leaks in Rust, C and C++ are there. Both in Go and WebAssembly, and the check in Python, which the exit criterion turns on too, are missing.

- **Richer growth models and parameters**
  - ✅ **Exponential and branching-factor models**: add exponential basis functions ($a \cdot b^n$) so `landaulet` can fit and track effective branching factors $b$ in search and backtracking algorithms, catching pruning regressions (e.g., $1.3^n \to 1.7^n$) deterministically in CI.
  - ⬜ **Parameterized, adaptive, and accuracy/error-aware complexity**: support varying structural parameters (output size $k$, inversion/run count $r$, value range $U$, max degree $\Delta$), approximation/numerical accuracy parameters ($\varepsilon$, $\delta$, condition number $\kappa$, and precision/quantization such as `f64` vs. `f32`/`bf16`), and coding / fault-tolerance parameters (error rate $p$, redundancy $k/n$, repair bandwidth) independently of input size $n$.\
    _Status:_ a driver can already vary any size that it names, such as an output size $k$. Accuracy and error parameters have nothing of their own.
- **Runtime algorithmic signatures (catalog-free diagnostics)**
  Detect opportunities for algorithmic improvements directly from execution behavior without relying on function names or LLMs:
  - ✅ **Dynamic programming / memoization**: compare total calls $C(n)$ against unique argument states $U(n)$ to detect overlapping subproblems (e.g., $C(n) \in O(2^n)$ with $U(n) \in O(n^2)$) and catch broken memoization keys.\
    _Status:_ found with nothing written in the function, in Python, Rust, C, C++, Go and WebAssembly ([where](README.md#without-saying-anything)). [How often it is right](crates/cli/tests/signatures.md) is measured on known programs.
  - 🚧 **Pruning headroom**: measure the share of instructions spent in dead subtrees that never contribute to a solution or bound update.\
    _Status:_ the share of the nodes that led to no result is measured. What each node costs in instructions is not, and a search for the best has to say itself what is `useful`.
  - 🚧 **Indexing, sparsity, laziness, layout, and branchability**: flag repeated linear scans over immutable data (suggesting sorting/hashing/prefix sums/segment trees), high zero/empty read ratios (suggesting sparse representations), write-heavy eager recomputation (suggesting lazy propagation or batching), low cache-line utilization or pointer chasing (suggesting SoA, hot/cold splitting, or MLP batching), and high branch-misprediction rates on hot branches (suggesting branchless `CMOV` or data partitioning).\
    _Status:_ a first version finds repeated scans of the same data in Python, Rust, C++ and Go. What it reports is being revised. Sparsity, laziness, layout and branchability are not begun.
- 🚧 **Algorithm knowledge graph (evolving `advice/problems.json`)**
  Evolve the flat problem list into a structured, domain-extensible knowledge graph connecting problems via specialization and reduction edges (e.g., general shortest path → non-negative Dijkstra → 0-1 BFS → BFS / DAG), paired with the points below.\
  _Status:_ `advice/problems.json` has 110 problems. It says which are a case of which, for those that repeated scans ask for, and which can be solved with one call of another, with other sizes if need be. Few ways are carried along these edges so far, mostly lower bounds.
  - ⬜ **Machine-checkable properties**: replace free-text `if` clauses with typed predicates (`immutable`, `sorted`, `non_negative`, `bounded_int`, `sparse`, `online`/`offline`) that can be observed from driver inputs.
  - 🚧 **Lower bounds and measured baselines**: record theoretical lower bounds ($\Omega$) and multi-dimensional tradeoffs (time, space, cache, preprocessing) alongside reference implementations measured with `landaulet`, so advice accounts for leading constants and crossover sizes rather than asymptotic order alone.\
    _Status:_ 80 of the 110 problems have a lower bound, with what it rests on: for most that the input has to be read, for the others a proof for some operations or a widely held conjecture. There are no baselines.
  - ⬜ **Domain packs and graph indexing**: split knowledge into core and domain packs (`db`, `text`, `geometry`, `numeric`, `streaming`, `coding` for ECC / erasure coding / repair-bandwidth bounds) plus user-defined extensions; keep human-editable source files as the source of truth, with [`lara-graph`](https://github.com/perforate-org/lara) (topology, labels, and fixed-width metrics plus a side table for variable-length text) as an optional zero-parse (`CowMemory`) index as the graph grows.\
    _Status:_ not begun. `safegraph` and `lara-graph` were tried on the 110 problems: to follow every edge from every problem takes about 30 µs with either and with the plain list alike, so the list stays. At 30 times as many the list takes 24 ms and either of them 1 ms, and an index is worth it.
- **Complexity fuzzing and constant-time security verification**
  - 🚧 Extend `crates/protocol` with structured input mutation hooks (integrating with `arbitrary` / `proptest` in Rust) and add an instruction-count-guided fuzzer. Given a bound such as `#[cost(n * log(n))]` or a pruned search bound, `landaulet` searches for and minimizes adversarial inputs (e.g., HashDoS, degenerate pivots, pruning-defeating inputs) that violate the declared order.\
    _Status:_ `--search` does so in Python, Rust, C and C++ with nothing written for it: it looks for a recipe that makes hard inputs of any size, not for single inputs ([how](README.md#dearer-inputs-than-your-own)). Other languages are missing, and inputs whose parts have to fit each other.
  - 🚧 Invert the same fuzzer for **constant-time side-channel checks** (`constant_time: secret`): search for secret input pairs that differ by even a single instruction or memory-access trace to catch timing leaks in cryptographic and authentication code.\
    _Status:_ done for Rust, C and C++ on x86-64 Linux, with what is divided too ([how](README.md#giving-a-secret-away), [how often it is right](crates/cli/tests/secrets.md)). Other languages are missing, other instructions that take longer for some numbers, and a proof that there is no leak.
- ✅ **$n_{1/2}$-driven hybrid threshold tuning**
  Measure competing implementations (e.g., linear scan vs. binary search) to compute their crossover size automatically on the target toolchain, and warn in CI when hard-coded crossover constants become stale.\
  _Status:_ found with nothing written, from the cost before and after a function goes another way ([how](README.md#switching-at-the-wrong-size)). Where both ways are declared and measured by themselves, the size at which they cross is computed from both. It is by instructions alone, and two functions that no third one chooses between are not compared.

Exit criterion: developers no longer have to anticipate every `worst:` case or name every algorithmic pattern by hand; `landaulet` surfaces reproducible counterexamples (including complexity DoS and timing leaks) and evidence-backed structural suggestions.

---

## Phase 4 (`1.0`): Optimization oracle and gradual complexity checking

Goal: turn `landaulet` into a foundational complexity verifier for both human developers and AI coding agents.

**Where it stands:** begun. An agent can read the JSON output today, and `landaulet prove` proves bounds for most functions of `landaulet-core`.

- **Deterministic verification oracle for AI agents**
  - ⬜ Broaden `--guess` beyond the default decision-model endpoint to support standard LLM APIs and local models.\
    _Status:_ `--guess` runs any program that answers the same questions. The one that comes along speaks to decision models only.
  - 🚧 Expose structured diagnostics (bottleneck functions, dominant callees, runtime signatures, faster known algorithms, worst-case counterexamples) and a `landaulet compare` / MCP interface so coding agents can propose rewrites and only accept changes that deterministically improve order, constants, or space without breaking tests.\
    _Status:_ JSON has the verdicts, the costs, the signatures, the faster ways known and the counterexamples that `--search` finds. `landaulet compare` tells whether a rewrite keeps every order and limit declared, but not yet whether it lowers a constant. An MCP interface is missing.
- 🚧 **Gradual complexity checking**
  Combine measured leaf costs (data structures and standard library calls) with static call-graph and loop propagation (e.g., via `rust-analyzer` / MIR or Python AST) to surface complexity regressions—such as introducing an $O(n)$ call inside an $O(n)$ loop—directly in editors and pull requests before running a full measurement suite. Use [`lara-graph`](https://github.com/perforate-org/lara) as the persistent call-graph store so large repositories can incrementally propagate cost changes from modified leaves to callers.\
  _Status:_ in compiled programs, `measure` charges the calls of declared functions what these declare, and finds in the machine code calls that no input measured makes. `compare` tells which callers a weaker declaration affects. Nothing is told before a measurement, nor in an editor.
- 🚧 **Proved upper bounds next to measured ones**
  Prove for every input what measurements show for some, without anything written in the code, and tell functions apart by it: proved, only measured, or never ending for some input. What is measured says which bound to look for, and what cannot be proved stays measured.\
  _Status:_ experimental. `landaulet prove` bounds the steps of functions in Rust, with structs, closures, iterators and the standard library: 691 of the 823 functions of `landaulet-core` have a bound, for 366 of them one that depends on sizes. Missing are `dyn`, other libraries, bounds that depend on what collections hold, a check of the proofs by a second solver, other languages, and a bound in instructions rather than steps.

---

## Beyond `1.0`: Evolutionary algorithm discovery

Goal: use `landaulet` as the asymptotic fitness oracle for discovering novel algorithms.

**Where it stands:** not begun.

- ⬜ **Multi-objective evolutionary search loop**
  Pair program generators (LLMs or evolutionary code synthesis, in the spirit of AlphaDev, FunSearch, and AlphaEvolve) with `landaulet` as a noise-free, falsifiable verifier. Candidates are evaluated against correctness tests, asymptotic order, leading constants, $n_{1/2}$, effective branching factor, space/cache usage, and adversarial worst-case fuzzing, retaining the Pareto frontier across generations. Persist large candidate lineages, property tags, and numeric cost metrics in [`lara-graph`](https://github.com/perforate-org/lara) for fast range queries (`nodes_in_range`) and crash-safe resumption.
- ⬜ **Target domains for novel discovery**
  Focus on areas where empirical verification plus adversarial falsification can uncover previously unknown improvements: sharper pruning and variable-ordering heuristics, branch-reduced base cases and hybrid data structures, and algorithms tailored to specific hardware cache hierarchies or real-world input distributions, feeding verified discoveries back into the algorithm knowledge graph.

---

## Candidate crates and references

External crates and tools evaluated as building blocks or design references for the phases above:

| Area | Phase | Candidates / References | Role |
| --- | --- | --- | --- |
| Single-process Valgrind & Memcheck | `0.1`, `0.3` | [`crabgrind`](https://github.com/2dav/crabgrind) | Typed Rust bindings to Valgrind Client Requests (Callgrind instrumentation control and TIMECOP-style secret-taint checks). |
| Multi-variable order containment | `0.1` | [`microlp`](https://github.com/Specy/microlp) | Pure-Rust LP solver (MSRV 1.88, Wasm-compatible) for convex-hull containment in `Order::is_within`. |
| Heap & allocation profiling | `0.2` | [`dhat`](https://crates.io/crates/dhat), [`gungraun`](https://github.com/gungraun/gungraun) | Cross-platform deterministic allocation/peak-heap profiling (`dhat`) and multi-tool Valgrind/`perf` harness reference (`gungraun`). |
| AArch64 instruction decoding | `0.2` | [`fARM64`](https://github.com/binsnake/fARM64), [`yaxpeax-arm`](https://crates.io/crates/yaxpeax-arm), [`disarm64`](https://crates.io/crates/disarm64) | Pure-Rust AArch64 decoders (`fARM64` mirrors `iced-x86`'s API) for ARM64 binary-normalized incremental caching. |
| CPU microarchitecture throughput | `0.2` | [`llvm-mca`](https://llvm.org/docs/CommandGuide/llvm-mca.html), [`uiCA`](https://github.com/andreas-abel/uiCA) | Static out-of-order / port-pressure / ILP cycle estimation combined with Callgrind basic-block counts. |
| Static LLVM IR & pass analysis | `0.2`, `1.0` | [`ir-assert`](https://github.com/yasuo-ozu/ir-assert), [`llvm-pm`](https://github.com/yasuo-ozu/llvm-pm) | In-test LLVM IR property assertions (zero-cost abstraction checks) and safe Rust bindings to LLVM's new PassManager. |
| Graph storage & indexing | `0.3`, `1.0`, `1.0+` | [`safegraph`](https://github.com/yasuo-ozu/safegraph), [`lara-graph`](https://github.com/perforate-org/lara) | Type-safe in-memory graphs with rich payloads (`safegraph`) vs. persistent, `CowMemory`/range-indexed large-scale call and lineage graphs (`lara-graph`). |
| Cross-crate macro metadata | `1.0` | [`announce`](https://github.com/yasuo-ozu/announce) | Definition-side trampoline pattern for propagating `#[cost(...)]` metadata across crate boundaries at compile time. |
| Complexity & constant-time fuzzing | `0.3` | [`LibAFL`](https://github.com/AFLplusplus/LibAFL), TIMECOP / `ctgrind` | Modular Rust fuzzing with custom instruction-count / differential feedback, paired with Memcheck taint tracking and variable-time instruction scanning. |
| Evolutionary algorithm discovery | `1.0+` | [`OpenEvolve`](https://github.com/algorithmicsuperintelligence/openevolve) | Open-source AlphaEvolve-style evolutionary code search (MAP-Elites + islands) where `landaulet` plugs in as the deterministic multi-objective evaluator. |

---

## Non-goals

To keep `landaulet` focused and honest about what deterministic models can and cannot establish:

- **Wall-clock benchmarking**: statistical timing of noisy real-world runs belongs to tools like `criterion` or `hyperfine`.
- **Production APM and distributed tracing**: live latency jitter, network congestion, and noisy-neighbor effects belong to observability tools such as OpenTelemetry.
- **Full static complexity proofs for arbitrary code**: compile-time proofs over general programs belong to resource type systems (AARA) and interactive theorem provers; `landaulet` proves its order algebra in `lean/` and grounds program costs in deterministic measurement. `landaulet prove` is for the functions where a proof is found by itself: all others stay measured.
- **Speculative-execution side-channel verification**: transient-execution leaks (e.g., Spectre) require dedicated symbolic or microarchitectural verification beyond execution traces.
