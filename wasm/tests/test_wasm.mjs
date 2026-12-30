import assert from "node:assert/strict";
import test from "node:test";

import { buildSuite } from "../examples/algo.mjs";
import { Bench, Suite, at, record } from "../landaulet.mjs";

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
