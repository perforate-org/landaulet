// Unsigned and signed LEB128 encoding/decoding and WebAssembly section helpers.

export function readU32(bytes, state) {
  let result = 0;
  let shift = 0;
  while (true) {
    const byte = bytes[state.pos++];
    result |= (byte & 0x7f) << shift;
    if ((byte & 0x80) === 0) return result >>> 0;
    shift += 7;
  }
}

export function skipSleb(bytes, state) {
  while ((bytes[state.pos++] & 0x80) !== 0) {
    // advance past signed LEB128 immediate
  }
}

export function encodeU32(value) {
  const out = [];
  let v = value >>> 0;
  do {
    let byte = v & 0x7f;
    v >>>= 7;
    if (v !== 0) byte |= 0x80;
    out.push(byte);
  } while (v !== 0);
  return out;
}

export function encodeS64(value) {
  const out = [];
  let v = BigInt(value);
  while (true) {
    const byte = Number(v & 0x7fn);
    v >>= 7n;
    const done = (v === 0n && (byte & 0x40) === 0) || (v === -1n && (byte & 0x40) !== 0);
    out.push(done ? byte : byte | 0x80);
    if (done) return out;
  }
}

export function concatBytes(chunks) {
  let total = 0;
  for (const chunk of chunks) total += chunk.length;
  const out = new Uint8Array(total);
  let offset = 0;
  for (const chunk of chunks) {
    out.set(chunk, offset);
    offset += chunk.length;
  }
  return out;
}

const WASM_MAGIC = [0x00, 0x61, 0x73, 0x6d];

export function readSections(bytes) {
  const valid = bytes.length >= 8 && WASM_MAGIC.every((b, i) => bytes[i] === b);
  if (!valid) {
    throw new Error("not a valid WebAssembly binary");
  }
  const sections = [];
  const state = { pos: 8 };
  while (state.pos < bytes.length) {
    const id = bytes[state.pos++];
    const size = readU32(bytes, state);
    const payload = bytes.subarray(state.pos, state.pos + size);
    state.pos += size;
    sections.push({ id, payload });
  }
  return sections;
}

export function encodeSection(id, payload) {
  const size = encodeU32(payload.length);
  const out = new Uint8Array(1 + size.length + payload.length);
  out[0] = id;
  out.set(size, 1);
  out.set(payload, 1 + size.length);
  return out;
}

export function encodeName(name) {
  const raw = new TextEncoder().encode(name);
  return concatBytes([Uint8Array.from(encodeU32(raw.length)), raw]);
}
