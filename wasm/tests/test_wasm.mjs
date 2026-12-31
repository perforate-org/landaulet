import assert from "node:assert/strict";
import test from "node:test";

import { buildSuite } from "../examples/algo.mjs";
import { buildSuite as unsaidSuite } from "../examples/unsaid.mjs";
import { Bench, Suite, at, enterNode, instantiateWithFuel, leaveNode, record, state, useful } from "../landaulet.mjs";
import { concatBytes, encodeName, encodeSection } from "../leb128.mjs";

test("describe advertises wasm language and wasm-fuel counter", () => {
  const suite = buildSuite();
  const described = JSON.parse(suite.answer(["describe"]));
  assert.equal(described.language, "wasm");
  assert.equal(described.counter, "wasm-fuel");
  assert.deepEqual(
    described.functions.map((f) => f.name),
    ["linear_sum", "binary_search"],
  );
});

test("linear_sum fuel scales deterministically and linearly with n", () => {
  const suite = buildSuite();
  const small = JSON.parse(suite.answer(["count", "linear_sum", "average", "work", "1", "n=64"]));
  const repeat = JSON.parse(suite.answer(["count", "linear_sum", "average", "work", "1", "n=64"]));
  const large = JSON.parse(suite.answer(["count", "linear_sum", "average", "work", "1", "n=128"]));
  assert.equal(small.instructions, repeat.instructions);
  assert.ok(large.instructions > small.instructions * 1.8);
});

test("binary_search fuel scales logarithmically with n", () => {
  const suite = buildSuite();
  const a = JSON.parse(suite.answer(["count", "binary_search", "average", "work", "4", "n=64"]));
  const b = JSON.parse(suite.answer(["count", "binary_search", "average", "work", "4", "n=4096"]));
  assert.ok(b.instructions > a.instructions);
  assert.ok(b.instructions < a.instructions * 3);
});

test("record() attaches custom domain metrics to count output", () => {
  const suite = new Suite().with(
    new Bench({
      name: "pack",
      cost: "1, metric(message_bytes): n",
      points: at("n", [16]),
      rounds: 2,
      build: ({ n }) => ({ n }),
      work: (s) => record("message_bytes", s.n * 4),
    }),
  );
  const counted = JSON.parse(suite.answer(["count", "pack", "average", "work", "3", "n=16"]));
  assert.equal(counted.instructions, 3);
  assert.equal(counted.metrics.message_bytes, 192);
});

// fibonacci(n: i32) -> i32, which calls the imported `landaulet.state(n)` first.
const FIBONACCI_WASM = concatBytes([
  Uint8Array.from([0x00, 0x61, 0x73, 0x6d, 0x01, 0x00, 0x00, 0x00]),
  encodeSection(1, Uint8Array.from([2, 0x60, 1, 0x7f, 0, 0x60, 1, 0x7f, 1, 0x7f])),
  encodeSection(
    2,
    concatBytes([Uint8Array.from([1]), encodeName("landaulet"), encodeName("state"), Uint8Array.from([0x00, 0])]),
  ),
  encodeSection(3, Uint8Array.from([1, 1])),
  encodeSection(7, concatBytes([Uint8Array.from([1]), encodeName("fibonacci"), Uint8Array.from([0x00, 1])])),
  encodeSection(
    10,
    Uint8Array.from([
      1, 32, 0, // one body of 32 bytes without locals
      0x20, 0x00, 0x10, 0x00, // state(n)
      0x20, 0x00, 0x41, 0x02, 0x49, // n < 2
      0x04, 0x7f, 0x20, 0x00, // if: n
      0x05, 0x20, 0x00, 0x41, 0x01, 0x6b, 0x10, 0x01, // else: fibonacci(n - 1)
      0x20, 0x00, 0x41, 0x02, 0x6b, 0x10, 0x01, 0x6a, // + fibonacci(n - 2)
      0x0b, 0x0b,
    ]),
  ),
]);

test("state() counts calls and states for each call by itself, also from within a module", () => {
  const suite = new Suite().with(
    new Bench({
      name: "fibonacci",
      cost: "1.618^n, states: n",
      points: at("n", [5]),
      build: ({ n }) => ({ n, mod: instantiateWithFuel(FIBONACCI_WASM, { landaulet: { state } }) }),
      fresh: () => state("readied", 0),
      work: (s) => {
        assert.equal(s.mod.exports.fibonacci(s.n), 5);
        // Fewer parts, or another type, are another state.
        state(s.n, 0);
        state(`${s.n}`);
      },
      fuel: (s, reset) => (reset ? s.mod.resetFuel() : s.mod.fuel()),
    }),
  );
  const count = (part) => JSON.parse(suite.answer(["count", "fibonacci", "average", part, "2", "n=5"])).metrics;
  assert.deepEqual(count("work"), { calls: 36, states: 18, solved: 36 });
  assert.deepEqual(count("fresh"), { calls: 2, states: 2, solved: 2 });
});

test("a result looked up is not solved again", () => {
  const rods = (length, kept) => {
    state(length);
    if (!kept.has(length)) {
      let found = 1;
      for (let rest = 0; rest < length; rest += 1) found += rods(rest, kept);
      kept.set(length, found);
    }
    return kept.get(length);
  };
  const suite = new Suite().with(
    new Bench({
      name: "rods",
      cost: "1",
      points: at("n", [6]),
      build: ({ n }) => n,
      work: (n) => rods(n, new Map()),
    }),
  );
  const { metrics } = JSON.parse(suite.answer(["count", "rods", "average", "work", "2", "n=6"]));
  // Length 0 asks for none, and is solved each of the 6 times; the 6 others once.
  assert.deepEqual(metrics, { calls: 44, states: 14, solved: 24 });
});

test("nodes on the way to a result are live", () => {
  // Goes through a binary tree of which only the sixth leaf is a result.
  const search = (depth, at) => {
    enterNode();
    if (depth > 0) {
      search(depth - 1, 2 * at);
      search(depth - 1, 2 * at + 1);
    } else if (at === 5) {
      useful();
    }
    leaveNode();
  };
  const suite = new Suite().with(
    new Bench({
      name: "search",
      cost: "1, nodes: 2^n",
      points: at("n", [3]),
      build: ({ n }) => n,
      work: (n) => {
        search(n, 0);
        // Without its end: the next call must not take it for its own.
        enterNode();
      },
    }),
  );
  const counted = JSON.parse(suite.answer(["count", "search", "average", "work", "2", "n=3"]));
  assert.deepEqual(counted.metrics, { nodes: 32, live: 8 });
});

const observed = (name, n) => JSON.parse(unsaidSuite().answer(["observe", name, "average", "work", "1", `n=${n}`]));

test("observe tells the calls within a function that says nothing", () => {
  const { functions, calls } = observed("fibonacci", 3);
  assert.deepEqual(functions, [{ name: "fibonacci", inputs: ["parameter 1"] }]);
  // Of 3: of 2, with 1 and 0, and of 1.
  assert.deepEqual(calls.map(([, within]) => within), [null, 0, 1, 1, 0]);
  const [three, two, one, zero, oneAgain] = calls;
  assert.deepEqual(one.slice(2), oneAgain.slice(2));
  // It gives 1 for 1 and for 2, which is as a number the same as what 1 is given.
  assert.equal(one[3], one[2][0]);
  assert.equal(two[3], one[3]);
  assert.equal(three[3], two[2][0]);
  assert.notEqual(zero[3], one[3]);
  assert.equal(three[5], JSON.parse(unsaidSuite().answer(["count", "fibonacci", "average", "work", "1", "n=3"])).instructions);
});

test("observe sees each way out of a function", () => {
  const { calls } = observed("reach", 4);
  // All but one of a tree of 5 steps: the last way taken is the one that fits.
  assert.equal(calls.length, 2 ** 6 - 2);
  assert.ok(calls.every(([, , inputs, result]) => inputs.length === 2 && result !== null));
  assert.equal(observed("fibonacci_kept", 8).calls.length, 15);
});

test("observe tells no calls where there are too many", () => {
  assert.equal(observed("fibonacci", 25).calls, null);
});

test("a module without a call to look at is measured as it is", () => {
  const suite = new Suite().with(
    new Bench({ name: "none", cost: "1", points: at("n", [1]), build: () => null, work: () => {} }),
  );
  assert.deepEqual(JSON.parse(suite.answer(["observe", "none", "average", "work", "1", "n=1"])), {
    functions: [],
    calls: [],
  });
});
