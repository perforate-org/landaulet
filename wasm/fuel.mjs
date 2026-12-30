// Deterministic WebAssembly basic-block fuel instrumenter.
//
// Injects an exported mutable i64 global `__landaulet_fuel` into any standard `.wasm` module and
// increments it at the start of every basic block by the exact number of WebAssembly instructions
// in that block.

import { countImportedGlobals, skipImmediate } from "./decode.mjs";
import {
  concatBytes,
  encodeName,
  encodeS64,
  encodeSection,
  encodeU32,
  readSections,
  readU32,
} from "./leb128.mjs";

export const FUEL_GLOBAL = "__landaulet_fuel";

const SECTION_GLOBAL = 6;
const SECTION_EXPORT = 7;
const SECTION_CODE = 10;

const BLOCK_BOUNDARIES = new Set([0x02, 0x03, 0x04, 0x05, 0x0b, 0x0c, 0x0d, 0x0e, 0x0f, 0x10, 0x11]);

function fuelBump(globalIndex, count) {
  return Uint8Array.from([
    0x23, ...encodeU32(globalIndex),
    0x42, ...encodeS64(count),
    0x7c,
    0x24, ...encodeU32(globalIndex),
  ]);
}

function instrumentCodeExpr(bytes, start, end, globalIndex) {
  const chunks = [];
  const state = { pos: start };
  let blockStart = start;
  let blockOps = 0;

  const flush = (upTo) => {
    if (blockOps > 0) chunks.push(fuelBump(globalIndex, blockOps));
    if (upTo > blockStart) chunks.push(bytes.subarray(blockStart, upTo));
    blockStart = upTo;
    blockOps = 0;
  };

  while (state.pos < end) {
    const opStart = state.pos;
    const op = bytes[state.pos++];
    skipImmediate(bytes, state, op);
    if (op === 0x05 || op === 0x0b) {
      flush(opStart);
      chunks.push(bytes.subarray(opStart, state.pos));
      blockStart = state.pos;
    } else if (BLOCK_BOUNDARIES.has(op)) {
      blockOps++;
      flush(state.pos);
    } else {
      blockOps++;
    }
  }
  flush(end);
  return concatBytes(chunks);
}

function appendToCountedSection(existing, id, entryBytes) {
  if (!existing) {
    return {
      index: 0,
      section: { id, payload: concatBytes([Uint8Array.from([1]), entryBytes]) },
    };
  }
  const state = { pos: 0 };
  const prevCount = readU32(existing.payload, state);
  const rest = existing.payload.subarray(state.pos);
  const payload = concatBytes([Uint8Array.from(encodeU32(prevCount + 1)), rest, entryBytes]);
  return { index: prevCount, section: { id, payload } };
}

function instrumentCodeSection(payload, globalIndex) {
  const state = { pos: 0 };
  const count = readU32(payload, state);
  const bodies = [Uint8Array.from(encodeU32(count))];
  for (let i = 0; i < count; i++) {
    const bodySize = readU32(payload, state);
    const bodyEnd = state.pos + bodySize;
    const localStart = state.pos;
    const localDecls = readU32(payload, state);
    for (let j = 0; j < localDecls; j++) {
      readU32(payload, state);
      state.pos++;
    }
    const locals = payload.subarray(localStart, state.pos);
    const expr = instrumentCodeExpr(payload, state.pos, bodyEnd, globalIndex);
    const body = concatBytes([locals, expr]);
    bodies.push(Uint8Array.from(encodeU32(body.length)), body);
    state.pos = bodyEnd;
  }
  return concatBytes(bodies);
}

function upsertSection(sections, replacement) {
  const out = [];
  let inserted = false;
  for (const sec of sections) {
    if (sec.id === replacement.id) {
      out.push(replacement);
      inserted = true;
    } else {
      if (!inserted && sec.id > replacement.id) {
        out.push(replacement);
        inserted = true;
      }
      out.push(sec);
    }
  }
  if (!inserted) out.push(replacement);
  return out;
}

export function instrumentFuel(wasmBytes) {
  const bytes = wasmBytes instanceof Uint8Array ? wasmBytes : new Uint8Array(wasmBytes);
  const sections = readSections(bytes);
  const imported = countImportedGlobals(sections);

  const fuelDecl = Uint8Array.from([0x7e, 0x01, 0x42, 0x00, 0x0b]);
  const globalAdded = appendToCountedSection(
    sections.find((s) => s.id === SECTION_GLOBAL),
    SECTION_GLOBAL,
    fuelDecl,
  );
  const globalIndex = imported + globalAdded.index;

  const exportEntry = concatBytes([
    encodeName(FUEL_GLOBAL),
    Uint8Array.from([0x03, ...encodeU32(globalIndex)]),
  ]);
  const exportAdded = appendToCountedSection(
    sections.find((s) => s.id === SECTION_EXPORT),
    SECTION_EXPORT,
    exportEntry,
  );

  let updated = upsertSection(sections, globalAdded.section);
  updated = upsertSection(updated, exportAdded.section);
  updated = updated.map((sec) =>
    sec.id === SECTION_CODE
      ? { id: SECTION_CODE, payload: instrumentCodeSection(sec.payload, globalIndex) }
      : sec,
  );

  const header = bytes.subarray(0, 8);
  return concatBytes([header, ...updated.map((s) => encodeSection(s.id, s.payload))]);
}
