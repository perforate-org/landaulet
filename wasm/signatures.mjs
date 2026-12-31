// What the functions of a WebAssembly module are called, given and return.

import { IMPORTED, countImported } from "./decode.mjs";
import { readU32 } from "./leb128.mjs";
import { SECTION } from "./sections.mjs";

const FUNCTION_TYPE = 0x60;
/** Those that take one byte: numbers, vectors and references to functions or to the host. */
const VALUE_TYPES = new Set([0x7f, 0x7e, 0x7d, 0x7c, 0x7b, 0x70, 0x6f]);
const NAMES = { functions: 1, locals: 2 };

function readMany(bytes, state, read) {
  const count = readU32(bytes, state);
  return Array.from({ length: count }, () => read(bytes, state));
}

function readValueType(bytes, state) {
  const type = bytes[state.pos++];
  if (!VALUE_TYPES.has(type)) throw new Error("a type that is not known");
  return type;
}

function readType(bytes, state) {
  if (bytes[state.pos++] !== FUNCTION_TYPE) throw new Error("a type that is no function");
  const params = readMany(bytes, state, readValueType);
  return { params, results: readMany(bytes, state, readValueType) };
}

function readText(bytes, state) {
  const length = readU32(bytes, state);
  state.pos += length;
  return new TextDecoder().decode(bytes.subarray(state.pos - length, state.pos));
}

const readNamed = (bytes, state) => [readU32(bytes, state), readText(bytes, state)];
const readNames = (bytes, state) => new Map(readMany(bytes, state, readNamed));
const readNamesWithin = (bytes, state) => [readU32(bytes, state), readNames(bytes, state)];

/** The parts of the module's `name` section, by their numbers. */
function readNameParts(sections) {
  const parts = new Map();
  for (const { payload } of sections.filter((section) => section.id === SECTION.custom)) {
    const state = { pos: 0 };
    if (readText(payload, state) !== "name") continue;
    while (state.pos < payload.length) {
      const part = payload[state.pos++];
      const size = readU32(payload, state);
      parts.set(part, payload.subarray(state.pos, state.pos + size));
      state.pos += size;
    }
  }
  return parts;
}

function readExports(sections) {
  const section = sections.find((it) => it.id === SECTION.export);
  if (!section) return new Map();
  const readExport = (bytes, state) => {
    const name = readText(bytes, state);
    return { name, kind: bytes[state.pos++], index: readU32(bytes, state) };
  };
  const exported = readMany(section.payload, { pos: 0 }, readExport);
  return new Map(exported.filter((it) => it.kind === IMPORTED.function).map((it) => [it.index, it.name]));
}

/**
 * The functions of a module that are its own, in order: `{ name, inputs, params, results }`. Throws
 * where it has types that are not known here.
 */
export function readFunctions(sections) {
  const payload = (id) => sections.find((section) => section.id === id)?.payload ?? Uint8Array.of(0);
  const types = readMany(payload(SECTION.type), { pos: 0 }, readType);
  const own = readMany(payload(SECTION.function), { pos: 0 }, readU32);
  const imported = countImported(sections, IMPORTED.function);
  const names = readNameParts(sections);
  const named = (part, read) => new Map(readMany(names.get(part) ?? Uint8Array.of(0), { pos: 0 }, read));
  const functions = named(NAMES.functions, readNamed);
  const locals = named(NAMES.locals, readNamesWithin);
  const exported = readExports(sections);
  return own.map((type, at) => {
    const index = imported + at;
    const { params, results } = types[type];
    return {
      name: functions.get(index) ?? exported.get(index) ?? `function ${index}`,
      inputs: params.map((_, param) => locals.get(index)?.get(param) || `parameter ${param + 1}`),
      params,
      results,
    };
  });
}
