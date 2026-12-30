# WebAssembly fuel driver for landaulet

The `wasm/` directory provides a zero-dependency WebAssembly fuel driver (Node.js ESM) that instruments any `.wasm` binary at basic-block granularity to count exact WebAssembly instructions deterministically — no Valgrind required, cross-platform on Linux, macOS, and Windows.

## Running the example

```sh
landaulet check-driver -- node wasm/examples/algo.mjs
landaulet measure --backend driver -- node wasm/examples/algo.mjs
```

## Finding what is solved again

A recursion can say which state of its problem it is in, first thing in each call. `landaulet measure --backend driver` then tells whether it solves the same subproblems again ([README](../README.md#solving-the-same-again)):

```js
import { instantiateWithFuel, state } from "./landaulet.mjs";

// The module imports `landaulet.state` and calls it with its integers.
const mod = instantiateWithFuel(bytes, { landaulet: { state } });
```

## Running driver tests

```sh
node --test wasm/tests/test_wasm.mjs
```
