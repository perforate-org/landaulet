// Reading and changing the sections of a WebAssembly module.

import { concatBytes, encodeU32, readU32 } from "./leb128.mjs";

export const SECTION = { custom: 0, type: 1, function: 3, table: 4, global: 6, export: 7, start: 8, code: 10 };

/** The section with one more entry, and the index of that. */
export function appendToCountedSection(existing, id, entryBytes) {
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

export function upsertSection(sections, replacement) {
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

/**
 * The code section with other bodies. `change` is given what the locals of one are, where the
 * instructions start and end, and its place, and returns the body.
 */
export function mapBodies(payload, change) {
  const state = { pos: 0 };
  const count = readU32(payload, state);
  const bodies = [Uint8Array.from(encodeU32(count))];
  for (let index = 0; index < count; index++) {
    const size = readU32(payload, state);
    const end = state.pos + size;
    const from = state.pos;
    const groups = readU32(payload, state);
    let localCount = 0;
    for (let j = 0; j < groups; j++) {
      localCount += readU32(payload, state);
      state.pos++;
    }
    const locals = payload.subarray(from, state.pos);
    const body = change({ index, locals, localCount, start: state.pos, end });
    bodies.push(Uint8Array.from(encodeU32(body.length)), body);
    state.pos = end;
  }
  return concatBytes(bodies);
}
