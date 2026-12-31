// Recursions that say nothing of what they do: landaulet finds out what they solve again and what
// they search in vain.
//
//     landaulet measure --backend driver -- node wasm/examples/unsaid.mjs

import { concatBytes, encodeName, encodeSection, encodeU32 } from "../leb128.mjs";
import { Bench, Suite, at, instantiateWithFuel } from "../landaulet.mjs";

const WASM_HEADER = Uint8Array.from([0x00, 0x61, 0x73, 0x6d, 0x01, 0x00, 0x00, 0x00]);
const I32 = 0x7f;

/** A module with one function, of numbers and to a number, and a memory. */
function moduleOf({ name, params, locals, body }) {
  const code = Uint8Array.from([...locals, ...body, 0x0b]);
  const exported = concatBytes([
    Uint8Array.of(2),
    encodeName(name),
    Uint8Array.of(0x00, 0),
    encodeName("memory"),
    Uint8Array.of(0x02, 0),
  ]);
  return concatBytes([
    WASM_HEADER,
    encodeSection(1, Uint8Array.of(1, 0x60, params, ...Array(params).fill(I32), 1, I32)),
    encodeSection(3, Uint8Array.of(1, 0)),
    encodeSection(5, Uint8Array.of(1, 0x00, 1)),
    encodeSection(7, exported),
    encodeSection(10, concatBytes([Uint8Array.from([1, ...encodeU32(code.length)]), code])),
  ]);
}

// fibonacci(n - 1) + fibonacci(n - 2)
const BOTH = [
  0x20, 0, 0x41, 1, 0x6b, 0x10, 0,
  0x20, 0, 0x41, 2, 0x6b, 0x10, 0,
  0x6a,
];

const FIBONACCI = moduleOf({
  name: "fibonacci",
  params: 1,
  locals: [0],
  body: [
    0x20, 0, 0x41, 2, 0x49, // n < 2
    0x04, I32, 0x20, 0, // if: n
    0x05, ...BOTH, 0x0b, // else: the sum
  ],
});

// The same, but each result is kept in memory at 4 * n.
const FIBONACCI_KEPT = moduleOf({
  name: "fibonacci_kept",
  params: 1,
  locals: [1, 1, I32], // $kept (1)
  body: [
    0x20, 0, 0x41, 2, 0x49, // n < 2
    0x04, 0x40, 0x20, 0, 0x0f, 0x0b, // if: return n
    0x20, 0, 0x41, 2, 0x74, 0x28, 2, 0, 0x22, 1, 0x45, // ($kept = mem[4 * n]) == 0
    0x04, 0x40, // if
    0x20, 0, 0x41, 2, 0x74, ...BOTH, 0x22, 1, 0x36, 2, 0, // mem[4 * n] = $kept = the sum
    0x0b,
    0x20, 1, // $kept
  ],
});

// reach(count, left): whether some of the steps at 4 to 4 * count add up to what is left, found by
// trying all.
const REACH = moduleOf({
  name: "reach",
  params: 2,
  locals: [0],
  body: [
    0x20, 0, 0x45, // count == 0
    0x04, 0x40, 0x20, 1, 0x45, 0x0f, 0x0b, // if: return left == 0
    0x20, 0, 0x41, 1, 0x6b, // count - 1
    0x20, 1, 0x20, 0, 0x41, 2, 0x74, 0x28, 2, 0, 0x6b, // left - mem[4 * count]
    0x10, 0, // reach
    0x04, 0x40, 0x41, 1, 0x0f, 0x0b, // if: return 1
    0x20, 0, 0x41, 1, 0x6b, 0x20, 1, 0x10, 0, // reach(count - 1, left)
  ],
});

/** One on each size, of the least to the most in steps, with nothing kept from before. */
function on(name, cost, [least, most, step], { bytes, work, ready = (memory) => memory.fill(0) }) {
  const sizes = [];
  for (let n = least; n <= most; n += step) sizes.push(n);
  return new Bench({
    name,
    cost,
    points: at("n", sizes),
    rounds: 1,
    build: ({ n }) => ({ mod: instantiateWithFuel(bytes), n }),
    fresh: ({ mod, n }) => ready(new Int32Array(mod.exports.memory.buffer), n),
    work: ({ mod, n }) => work(mod.exports, n),
    fuel: ({ mod }, reset) => (reset ? mod.resetFuel() : mod.fuel()),
  });
}

export function buildSuite() {
  const ways = [
    on("fibonacci", "1.618^n", [6, 18, 2], { bytes: FIBONACCI, work: (it, n) => it.fibonacci(n) }),
    on("fibonacci_kept", "n", [8, 40, 4], {
      bytes: FIBONACCI_KEPT,
      work: (it, n) => it.fibonacci_kept(n),
    }),
    on("reach", "2^n", [4, 12, 1], {
      bytes: REACH,
      work: (it, n) => it.reach(n + 1, 1),
      // Only the last step fits.
      ready: (steps, n) => steps.fill(1, 1, 2).fill(2, 2, n + 2),
    }),
  ];
  return ways.reduce((suite, way) => suite.with(way), new Suite());
}

if (import.meta.url === `file://${process.argv[1]}`) {
  buildSuite().main();
}
