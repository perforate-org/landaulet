# WebAssembly fuel driver for landaulet

The `wasm/` directory provides a zero-dependency WebAssembly fuel driver (Node.js ESM) that instruments any `.wasm` binary at basic-block granularity to count exact WebAssembly instructions deterministically — no Valgrind required, cross-platform on Linux, macOS, and Windows.

## Running the example

```sh
landaulet check-driver -- node wasm/examples/algo.mjs
landaulet measure --backend driver -- node wasm/examples/algo.mjs
```

## Without saying anything

`landaulet measure --backend driver` tells of both below by itself, for the modules that `instantiateWithFuel` instantiates in `build` ([README](../README.md#without-saying-anything)). [`examples/unsaid.mjs`](examples/unsaid.mjs) has some to try. What the module says itself goes first.

Functions and parameters go by the names of the module's `name` section. A module with a start function, or with types beyond numbers, vectors and plain references, is measured but not looked into.

## Finding what is solved again

A recursion can say which state of its problem it is in, first thing in each call. `landaulet measure --backend driver` then tells whether it solves the same subproblems again ([README](../README.md#solving-the-same-again)):

```js
import { instantiateWithFuel, state } from "./landaulet.mjs";

// The module imports `landaulet.state` and calls it with its integers.
const mod = instantiateWithFuel(bytes, { landaulet: { state } });
```

## Finding what is searched in vain

A search can say where a node begins and ends, and where it found something. `landaulet measure --backend driver` then tells how much of it led to nothing ([README](../README.md#searching-in-vain)):

```js
import { enterNode, instantiateWithFuel, leaveNode, useful } from "./landaulet.mjs";

// The module calls `leaveNode` on every way out.
const mod = instantiateWithFuel(bytes, { landaulet: { enterNode, leaveNode, useful } });
```

## Running driver tests

```sh
node --test wasm/tests/test_wasm.mjs
```
