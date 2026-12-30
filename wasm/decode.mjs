// WebAssembly opcode immediate skipper and import-section global counter.

import { readU32, skipSleb } from "./leb128.mjs";

const SECTION_IMPORT = 2;
const BLOCK_OPS = new Set([0x02, 0x03, 0x04]);
const ONE_ULEB = new Set([0x0c, 0x0d, 0x10, 0x20, 0x21, 0x22, 0x23, 0x24, 0x3f, 0x40]);
const SLEB_CONSTS = new Set([0x41, 0x42]);
const TWO_ULEB_FC = new Set([8, 10]);
const ONE_ULEB_FC = new Set([9, 11]);

function skipBrTable(bytes, state) {
  const count = readU32(bytes, state);
  for (let i = 0; i <= count; i++) readU32(bytes, state);
}

function skipPrefixedFc(bytes, state) {
  const sub = readU32(bytes, state);
  if (TWO_ULEB_FC.has(sub)) {
    readU32(bytes, state);
    readU32(bytes, state);
  } else if (ONE_ULEB_FC.has(sub)) {
    readU32(bytes, state);
  }
}

export function skipImmediate(bytes, state, op) {
  if (BLOCK_OPS.has(op) || SLEB_CONSTS.has(op)) {
    skipSleb(bytes, state);
  } else if (op === 0x0e) {
    skipBrTable(bytes, state);
  } else if (op === 0x11 || (op >= 0x28 && op <= 0x3e)) {
    readU32(bytes, state);
    readU32(bytes, state);
  } else if (ONE_ULEB.has(op)) {
    readU32(bytes, state);
  } else if (op === 0x43) {
    state.pos += 4;
  } else if (op === 0x44) {
    state.pos += 8;
  } else if (op === 0xfc) {
    skipPrefixedFc(bytes, state);
  }
}

function skipLimits(payload, state) {
  const flags = payload[state.pos++];
  readU32(payload, state);
  if (flags & 1) readU32(payload, state);
}

function skipImportDesc(payload, state) {
  const kind = payload[state.pos++];
  if (kind === 0x00) {
    readU32(payload, state);
    return 0;
  }
  if (kind === 0x01) {
    state.pos++;
    skipLimits(payload, state);
    return 0;
  }
  if (kind === 0x02) {
    skipLimits(payload, state);
    return 0;
  }
  if (kind === 0x03) {
    state.pos += 2;
    return 1;
  }
  return 0;
}

export function countImportedGlobals(sections) {
  const sec = sections.find((s) => s.id === SECTION_IMPORT);
  if (!sec) return 0;
  const state = { pos: 0 };
  const count = readU32(sec.payload, state);
  let globals = 0;
  for (let i = 0; i < count; i++) {
    state.pos += readU32(sec.payload, state);
    state.pos += readU32(sec.payload, state);
    globals += skipImportDesc(sec.payload, state);
  }
  return globals;
}
