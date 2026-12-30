// Example WebAssembly fuel driver:
//
//     landaulet measure --backend driver -- node wasm/examples/algo.mjs
//
// Assembles minimal valid WebAssembly modules in memory (`linear_sum` in O(n) and
// `binary_search` in O(log n)), instruments them with basic-block fuel metering, and verifies
// their asymptotic orders deterministically without Valgrind.

import { concatBytes, encodeName, encodeSection, encodeU32 } from "../leb128.mjs";
import { Bench, Suite, doubling, instantiateWithFuel } from "../landaulet.mjs";

const WASM_HEADER = Uint8Array.from([0x00, 0x61, 0x73, 0x6d, 0x01, 0x00, 0x00, 0x00]);

function buildSingleFnModule({ name, params, results, locals, bodyOps, minPages = 1 }) {
  const typeSec = encodeSection(
    1,
    Uint8Array.from([1, 0x60, params.length, ...params, results.length, ...results]),
  );
  const funcSec = encodeSection(3, Uint8Array.from([1, 0]));
  const memSec = encodeSection(5, Uint8Array.from([1, 0x00, ...encodeU32(minPages)]));
  const exportSec = encodeSection(
    7,
    concatBytes([
      Uint8Array.from([2]),
      encodeName("memory"),
      Uint8Array.from([0x02, 0]),
      encodeName(name),
      Uint8Array.from([0x00, 0]),
    ]),
  );
  const body = Uint8Array.from([...locals, ...bodyOps, 0x0b]);
  const codeSec = encodeSection(10, concatBytes([Uint8Array.from([1]), Uint8Array.from(encodeU32(body.length)), body]));
  return concatBytes([WASM_HEADER, typeSec, funcSec, memSec, exportSec, codeSec]);
}

// linear_sum(n: i32) -> i32: sums mem[0..n] (i32 elements)
const LINEAR_SUM_WASM = buildSingleFnModule({
  name: "linear_sum",
  params: [0x7f],
  results: [0x7f],
  locals: [1, 2, 0x7f], // locals: $i (1), $acc (2)
  bodyOps: [
    0x02, 0x40, // block
    0x03, 0x40, //   loop
    0x20, 0x01, 0x20, 0x00, 0x4f, 0x0d, 0x01, // br_if 1 ($i >= $n)
    0x20, 0x02, // local.get $acc
    0x20, 0x01, 0x41, 0x02, 0x74, 0x28, 0x02, 0x00, // i32.load ($i << 2)
    0x6a, 0x21, 0x02, // $acc += ...
    0x20, 0x01, 0x41, 0x01, 0x6a, 0x21, 0x01, // $i += 1
    0x0c, 0x00, // br 0
    0x0b, // end loop
    0x0b, // end block
    0x20, 0x02, // return $acc
  ],
  minPages: 4,
});

// binary_search(n: i32, key: i32) -> i32: searches sorted i32 array mem[0..n]
const BINARY_SEARCH_WASM = buildSingleFnModule({
  name: "binary_search",
  params: [0x7f, 0x7f],
  results: [0x7f],
  locals: [1, 3, 0x7f], // locals: $lo (2), $hi (3), $mid (4)
  bodyOps: [
    0x20, 0x00, 0x21, 0x03, // $hi = $n
    0x02, 0x40, // block
    0x03, 0x40, //   loop
    0x20, 0x02, 0x20, 0x03, 0x4f, 0x0d, 0x01, // br_if 1 ($lo >= $hi)
    0x20, 0x02, 0x20, 0x03, 0x6a, 0x41, 0x01, 0x76, 0x22, 0x04, // $mid = ($lo + $hi) >> 1
    0x41, 0x02, 0x74, 0x28, 0x02, 0x00, // val = mem[$mid << 2]
    0x20, 0x01, 0x49, // val < $key
    0x04, 0x40, // if
    0x20, 0x04, 0x41, 0x01, 0x6a, 0x21, 0x02, // $lo = $mid + 1
    0x05, // else
    0x20, 0x04, 0x21, 0x03, // $hi = $mid
    0x0b, // end if
    0x0c, 0x00, // br 0
    0x0b, // end loop
    0x0b, // end block
    0x20, 0x02, // return $lo
  ],
  minPages: 4,
});

export function buildSuite() {
  const suite = new Suite();
  const sizes = doubling("n", 64, 4096);

  suite.with(
    new Bench({
      name: "linear_sum",
      cost: "n",
      points: sizes,
      rounds: 8,
      build: ({ n }) => {
        const mod = instantiateWithFuel(LINEAR_SUM_WASM);
        const view = new Int32Array(mod.exports.memory.buffer, 0, n);
        for (let i = 0; i < n; i++) view[i] = i;
        return { mod, n };
      },
      work: (s) => s.mod.exports.linear_sum(s.n),
      fuel: (s, reset) => (reset ? s.mod.resetFuel() : s.mod.fuel()),
    }),
  );

  suite.with(
    new Bench({
      name: "binary_search",
      cost: "log(n)",
      points: doubling("n", 64, 16384),
      rounds: 32,
      build: ({ n }) => {
        const mod = instantiateWithFuel(BINARY_SEARCH_WASM);
        const view = new Int32Array(mod.exports.memory.buffer, 0, n);
        for (let i = 0; i < n; i++) view[i] = i * 2;
        return { mod, n, key: 0 };
      },
      fresh: (s) => {
        s.key = ((s.key + 7919) % s.n) * 2;
      },
      work: (s) => s.mod.exports.binary_search(s.n, s.key),
      fuel: (s, reset) => (reset ? s.mod.resetFuel() : s.mod.fuel()),
    }),
  );

  return suite;
}

if (import.meta.url === `file://${process.argv[1]}`) {
  buildSuite().main();
}
