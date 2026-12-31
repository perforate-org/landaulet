// What the calls within a measured function are given and return, seen from outside: nothing has to
// be written in the module.
//
// Every function of the module is made to tell what it is given when it starts and what it returns,
// by calls through a table that is added to the module.

import { IMPORTED, countImported, skipImmediate } from "./decode.mjs";
import { concatBytes, encodeName, encodeSection, encodeU32, readSections, readU32 } from "./leb128.mjs";
import { SECTION, appendToCountedSection, mapBodies, upsertSection } from "./sections.mjs";
import { readFunctions } from "./signatures.mjs";

const HOOKS_TABLE = "__landaulet_hooks";
/** The places in the table: a value given or returned, the start of a call and its end. */
const HOOK = { value: 0, enter: 1, leave: 2 };

/** With more calls than this, nothing is told. */
const MOST_CALLS = 100_000;
/** The number of a call that returns nothing. */
const NOTHING = 0;

const [I32, I64, F32, F64] = [0x7f, 0x7e, 0x7d, 0x7c];
/** How to make an `i64` of a number, bit by bit. */
const TO_I64 = new Map([
  [I32, [0xac]],
  [I64, []],
  [F32, [0xbc, 0xac]],
  [F64, [0xbd]],
]);
const OP = { block: 0x02, loop: 0x03, if: 0x04, end: 0x0b, br: 0x0c, return: 0x0f, call_indirect: 0x11 };
const OPENING = new Set([OP.block, OP.loop, OP.if]);
const NO_VALUE = 0x40;

/** Calls the hooks from within a module. */
class Hooks {
  constructor(table, types) {
    this.table = table;
    this.types = types;
  }

  /** Tells what a local holds. Nothing if that is no number. */
  value(local, type) {
    const convert = TO_I64.get(type);
    if (convert === undefined) return [];
    return [0x20, ...encodeU32(local), ...convert, ...this.call(this.types.value, HOOK.value)];
  }

  /** Tells that a call of a function starts or ends. */
  tell(hook, index) {
    return [...constant(index), ...this.call(this.types.call, hook)];
  }

  call(type, hook) {
    return [...constant(hook), OP.call_indirect, ...encodeU32(type), ...encodeU32(this.table)];
  }
}

/** `i32.const` of a number that is not negative. */
function constant(value) {
  const bytes = encodeU32(value);
  // The sign is the highest bit of the last 7.
  if (bytes.at(-1) & 0x40) bytes.push(bytes.pop() | 0x80, 0);
  return [0x41, ...bytes];
}

/** The instructions, but going to the end of the block that they are put in to return. */
function withoutReturns(bytes, start, end) {
  const chunks = [];
  const state = { pos: start };
  let depth = 0;
  let from = start;
  while (state.pos < end) {
    const at = state.pos;
    const op = bytes[state.pos++];
    skipImmediate(bytes, state, op);
    if (OPENING.has(op)) depth++;
    if (op === OP.end) depth--;
    if (op === OP.return) {
      chunks.push(bytes.subarray(from, at), Uint8Array.from([OP.br, ...encodeU32(depth)]));
      from = state.pos;
    }
  }
  chunks.push(bytes.subarray(from, end));
  return concatBytes(chunks);
}

/** The body of a function that tells what it is given and returns. */
function tellingBody(bytes, { index, locals, localCount, start, end }, { params, results }, hooks) {
  const [result] = results;
  const given = params.flatMap((type, local) => hooks.value(local, type));
  const kept = params.length + localCount;
  const keep = result === undefined ? [] : [0x21, ...encodeU32(kept), ...hooks.value(kept, result)];
  const giveBack = result === undefined ? [] : [0x20, ...encodeU32(kept)];
  return concatBytes([
    result === undefined ? locals : withLocal(locals, result),
    Uint8Array.from([...given, ...hooks.tell(HOOK.enter, index), OP.block, result ?? NO_VALUE]),
    withoutReturns(bytes, start, end),
    Uint8Array.from([...keep, ...hooks.tell(HOOK.leave, index), ...giveBack, OP.end]),
  ]);
}

function withLocal(locals, type) {
  const state = { pos: 0 };
  const groups = readU32(locals, state);
  return concatBytes([
    Uint8Array.from(encodeU32(groups + 1)),
    locals.subarray(state.pos),
    Uint8Array.of(1, type),
  ]);
}

/**
 * The module with hooks, and its functions. Null if it cannot be looked at: one with types or
 * results that are not known here, or that runs something before the hooks are in place.
 */
function instrumentCalls(bytes) {
  let sections = readSections(bytes);
  let functions;
  try {
    functions = readFunctions(sections);
  } catch {
    return null;
  }
  const has = (id) => sections.some((section) => section.id === id);
  if (has(SECTION.start) || functions.some((it) => it.results.length > 1)) return null;
  const add = (id, entry) => {
    const added = appendToCountedSection(sections.find((section) => section.id === id), id, entry);
    sections = upsertSection(sections, added.section);
    return added.index;
  };
  const types = {
    value: add(SECTION.type, Uint8Array.of(0x60, 1, I64, 0)),
    call: add(SECTION.type, Uint8Array.of(0x60, 1, I32, 0)),
  };
  const size = Object.keys(HOOK).length;
  const table = countImported(sections, IMPORTED.table) + add(SECTION.table, Uint8Array.of(0x70, 0, size));
  const exported = [encodeName(HOOKS_TABLE), Uint8Array.from([IMPORTED.table, ...encodeU32(table)])];
  add(SECTION.export, concatBytes(exported));
  const hooks = new Hooks(table, types);
  const code = sections.find((section) => section.id === SECTION.code);
  if (!code) return null;
  const payload = mapBodies(code.payload, (body) =>
    tellingBody(code.payload, body, functions[body.index], hooks),
  );
  sections = upsertSection(sections, { id: SECTION.code, payload });
  const encoded = sections.map((section) => encodeSection(section.id, section.payload));
  return { bytes: concatBytes([bytes.subarray(0, 8), ...encoded]), functions };
}

/** Makes functions of JavaScript ones that a table of WebAssembly can hold. */
function asTableEntries({ value, enter, leave }) {
  const imported = (name, type) =>
    concatBytes([encodeName("h"), encodeName(name), Uint8Array.of(IMPORTED.function, type)]);
  const exported = (name, index) => concatBytes([encodeName(name), Uint8Array.of(IMPORTED.function, index)]);
  const names = Object.keys(HOOK);
  const many = (entries) => concatBytes([Uint8Array.of(entries.length), ...entries]);
  const bytes = concatBytes([
    Uint8Array.of(0x00, 0x61, 0x73, 0x6d, 0x01, 0x00, 0x00, 0x00),
    encodeSection(SECTION.type, Uint8Array.of(2, 0x60, 1, I64, 0, 0x60, 1, I32, 0)),
    encodeSection(2, many(names.map((name) => imported(name, name === "value" ? 0 : 1)))),
    encodeSection(SECTION.export, many(names.map(exported))),
  ]);
  const module = new WebAssembly.Module(bytes);
  return new WebAssembly.Instance(module, { h: { value, enter, leave } }).exports;
}

/** Thrown where there are too many calls to look at all of them. */
class Enough extends Error {}

/** Collects the calls. */
class Observer {
  isLooking = false;
  seesAll = true;
  functions = [];
  rows = [];
  /** The rows of the calls that have not returned. */
  open = [];
  numbers = new Map();
  /** What was told since the last start or end. */
  told = [];

  /** The module with hooks, and what puts them in place in an instance of it. */
  instrument(bytes) {
    const instrumented = instrumentCalls(bytes);
    if (instrumented === null) return { bytes, attach: () => {} };
    const { functions } = instrumented;
    const first = this.functions.length;
    this.functions.push(...functions.map((it, at) => ({ ...it, name: this.nameOf(it, functions, at) })));
    return {
      bytes: instrumented.bytes,
      attach: (exports, fuel) => {
        const entries = asTableEntries({
          value: (value) => this.told.push(value),
          enter: (index) => this.enter(first + index, fuel()),
          leave: (index) => this.leave(first + index, fuel()),
        });
        for (const [name, at] of Object.entries(HOOK)) exports[HOOKS_TABLE].set(at, entries[name]);
      },
    };
  }

  /** Its name, with its place if another one has the same. */
  nameOf({ name }, functions, at) {
    const isTaken = functions.findIndex((it) => it.name === name) < at;
    return isTaken ? `${name}:${at}` : name;
  }

  number(type, value) {
    const held = `${type}:${value}`;
    if (!this.numbers.has(held)) this.numbers.set(held, NOTHING + 1 + this.numbers.size);
    return this.numbers.get(held);
  }

  /** The numbers of what was told of values of the types. Null for one that is no number. */
  taken(types) {
    const told = this.told.splice(0);
    return types.map((type) => (TO_I64.has(type) ? this.number(type, told.shift()) : null));
  }

  enter(index, fuel) {
    const inputs = this.taken(this.functions[index].params);
    if (!this.isLooking) return;
    if (this.rows.length >= MOST_CALLS) {
      this.seesAll = false;
      throw new Enough();
    }
    const within = this.open.at(-1)?.row ?? null;
    this.open.push({ index, row: this.rows.length, fuel });
    // What it changed in memory is not known.
    this.rows.push([index, within, inputs, null, null, 0]);
  }

  leave(index, fuel) {
    const { results } = this.functions[index];
    const [result] = this.taken(results);
    // An exception may have left those within.
    while (this.open.length > 0 && this.open.at(-1).index !== index) this.open.pop();
    const call = this.open.pop();
    if (call === undefined) return;
    const row = this.rows[call.row];
    row[3] = results.length === 0 ? NOTHING : result;
    row[5] = Number(fuel - call.fuel);
  }

  /** Looks at the calls that `action` makes. */
  look(action) {
    this.isLooking = true;
    try {
      action();
    } catch (error) {
      // What the module does with it may hide which it is.
      if (this.seesAll) throw error;
    } finally {
      this.isLooking = false;
    }
  }

  seen() {
    return {
      functions: this.functions.map(({ name, inputs }) => ({ name, inputs })),
      calls: this.seesAll ? this.rows : null,
    };
  }
}

let observer = null;

/** The module with what the current observation needs, if there is any. */
export function observable(bytes) {
  return observer === null ? { bytes, attach: () => {} } : observer.instrument(bytes);
}

/**
 * The calls that `action` makes in the modules that `ready` instantiates, as the protocol tells
 * them. `action` is given what `ready` returns.
 */
export function observe(ready, action) {
  observer = new Observer();
  try {
    const state = ready();
    observer.look(() => action(state));
    return observer.seen();
  } finally {
    observer = null;
  }
}
