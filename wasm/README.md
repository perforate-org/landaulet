# WebAssembly fuel driver for landaulet

The `wasm/` directory provides a zero-dependency WebAssembly fuel driver (Node.js ESM) that instruments any `.wasm` binary at basic-block granularity to count exact WebAssembly instructions deterministically — no Valgrind required, cross-platform on Linux, macOS, and Windows.

## Running the example

```sh
landaulet check-driver -- node wasm/examples/algo.mjs
landaulet measure --backend driver -- node wasm/examples/algo.mjs
```

## Running driver tests

```sh
node --test wasm/tests/test_wasm.mjs
```
