// Zero-dependency WebAssembly fuel driver speaking the landaulet protocol
// (`describe`, `run`, `count` with `counter: "wasm-fuel"`, and `observe`).

import { FUEL_GLOBAL, instrumentFuel } from "./fuel.mjs";
import { collect, enterNode, leaveNode, record, startCall, state, useful } from "./metrics.mjs";
import { observable, observe } from "./observe.mjs";

export { enterNode, leaveNode, record, state, useful };

/**
 * Instruments `wasmBytes` with deterministic basic-block fuel metering and instantiates it.
 * Returns `{ instance, exports, fuel(), resetFuel() }`.
 */
export function instantiateWithFuel(wasmBytes, imports = {}) {
  const { bytes, attach } = observable(instrumentFuel(wasmBytes));
  const module = new WebAssembly.Module(bytes);
  const instance = new WebAssembly.Instance(module, imports);
  const fuelGlobal = instance.exports[FUEL_GLOBAL];
  attach(instance.exports, () => fuelGlobal.value);
  return {
    instance,
    exports: instance.exports,
    fuel: () => fuelGlobal.value,
    resetFuel: () => {
      fuelGlobal.value = 0n;
    },
  };
}

export function doubling(name, from, to) {
  const points = [];
  for (let n = from; n <= to; n *= 2) {
    points.push({ [name]: n });
    if (n > Math.floor(to / 2)) break;
  }
  return points;
}

export function at(name, values) {
  return values.map((v) => ({ [name]: v }));
}

export function product(a, b) {
  const out = [];
  for (const left of a) {
    for (const right of b) {
      out.push({ ...left, ...right });
    }
  }
  return out;
}

export class Bench {
  constructor({ name, cost, constants, points, worstPoints, rounds = 64, build, worstBuild, fresh, work, fuel }) {
    this.name = name;
    this.cost = cost;
    this.constants = constants;
    this.points = points;
    this.worstPoints = worstPoints ?? [];
    this.rounds = rounds;
    this.build = build;
    this.worstBuild = worstBuild;
    this.fresh = fresh;
    this.work = work;
    this.fuel = fuel;
  }

  describe() {
    const out = {
      name: this.name,
      cost: this.cost,
      rounds: this.rounds,
      points: this.points,
    };
    if (this.constants && Object.keys(this.constants).length > 0) {
      out.constants = this.constants;
    }
    if (this.worstPoints.length > 0) {
      out.worst_points = this.worstPoints;
    }
    return out;
  }

  makeState(which, sizes) {
    if (which === "worst" && this.worstBuild) {
      return this.worstBuild(sizes);
    }
    return this.build(sizes);
  }

  execute(which, part, rounds, sizes) {
    const state = this.makeState(which, sizes);
    for (let i = 0; i < rounds; i++) {
      if (this.fresh) this.fresh(state);
      if (part === "work") this.work(state);
    }
    return state;
  }

  count(which, part, rounds, sizes) {
    let rawFuel = part === "work" ? rounds : 0;
    const { instructions, ...metrics } = collect(() => {
      const state = this.makeState(which, sizes);
      if (this.fuel) this.fuel(state, true);
      for (let i = 0; i < rounds; i++) {
        if (this.fresh) this.fresh(state);
        startCall();
        if (part === "work") this.work(state);
      }
      if (this.fuel) rawFuel = Number(this.fuel(state, false));
    });
    const payload = { instructions: instructions ?? rawFuel };
    if (Object.keys(metrics).length > 0) payload.metrics = metrics;
    return payload;
  }

  /** What the calls within one call of the function are given and return. */
  observe(which, sizes) {
    const ready = () => {
      const state = this.makeState(which, sizes);
      if (this.fresh) this.fresh(state);
      return state;
    };
    return observe(ready, (state) => this.work(state));
  }
}

function parseRunArgs(args) {
  if (args.length < 4) {
    throw new Error("run requires: <function> <case> <part> <rounds> [sizes...]");
  }
  const [name, which, part, roundsRaw, ...rest] = args;
  if (!["average", "worst", "amortized"].includes(which)) {
    throw new Error(`unknown case: ${which}`);
  }
  if (!["fresh", "work"].includes(part)) {
    throw new Error(`unknown part: ${part}`);
  }
  const rounds = Number.parseInt(roundsRaw, 10);
  const sizes = {};
  for (const token of rest) {
    const eq = token.indexOf("=");
    if (eq <= 0 || eq === token.length - 1) {
      throw new Error(`bad size argument: ${token}`);
    }
    sizes[token.slice(0, eq)] = Number(token.slice(eq + 1));
  }
  return { name, which, part, rounds, sizes };
}

export class Suite {
  constructor() {
    this.benches = new Map();
    /** What to say to the commands that take the arguments of a run. */
    this.answers = new Map([
      ["run", (bench, { which, part, rounds, sizes }) => void bench.execute(which, part, rounds, sizes)],
      ["count", (bench, { which, part, rounds, sizes }) => bench.count(which, part, rounds, sizes)],
      ["observe", (bench, { which, sizes }) => bench.observe(which, sizes)],
    ]);
  }

  with(bench) {
    this.benches.set(bench.name, bench);
    return this;
  }

  find(name) {
    const bench = this.benches.get(name);
    if (!bench) throw new Error(`unknown function: ${name}`);
    return bench;
  }

  describe() {
    return JSON.stringify({
      language: "wasm",
      functions: [...this.benches.values()].map((b) => b.describe()),
      counter: "wasm-fuel",
      observer: "wasm-hooks",
    }) + "\n";
  }

  answer(args) {
    if (args.length === 0) {
      throw new Error("usage: describe | run ... | count ... | observe ...");
    }
    const [cmd, ...rest] = args;
    if (cmd === "describe") return this.describe();
    const answer = this.answers.get(cmd);
    if (answer !== undefined) {
      const req = parseRunArgs(rest);
      const said = answer(this.find(req.name), req);
      return said === undefined ? "" : JSON.stringify(said) + "\n";
    }
    throw new Error(`unknown command: ${cmd}`);
  }

  main(argv = process.argv.slice(2)) {
    try {
      const out = this.answer(argv);
      if (out) process.stdout.write(out);
    } catch (err) {
      process.stderr.write(`landaulet: ${err.message}\n`);
      process.exitCode = 1;
    }
  }
}
