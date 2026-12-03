/**
 * Standard, padded base64 (RFC 4648 §4) — the alphabet `daylight-identity`
 * uses for public keys and signatures, and `daylight-publish::bundle`
 * for blobs. Strict: no whitespace, no URL-safe alphabet, padding
 * required, so a malformed key cannot slip through as "close enough".
 */

const ALPHABET = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
const LOOKUP = new Int16Array(256).fill(-1);
for (let i = 0; i < ALPHABET.length; i++) LOOKUP[ALPHABET.charCodeAt(i)] = i;

/** Thrown for malformed base64. */
export class Base64Error extends Error {
  constructor(message: string) {
    super(message);
    this.name = "Base64Error";
  }
}

/** Encode bytes as standard padded base64. */
export function b64encode(bytes: Uint8Array): string {
  let out = "";
  let i = 0;
  for (; i + 2 < bytes.length; i += 3) {
    const n = (bytes[i]! << 16) | (bytes[i + 1]! << 8) | bytes[i + 2]!;
    out += ALPHABET[(n >> 18) & 63]! + ALPHABET[(n >> 12) & 63]! + ALPHABET[(n >> 6) & 63]! + ALPHABET[n & 63]!;
  }
  const rest = bytes.length - i;
  if (rest === 1) {
    const n = bytes[i]! << 16;
    out += ALPHABET[(n >> 18) & 63]! + ALPHABET[(n >> 12) & 63]! + "==";
  } else if (rest === 2) {
    const n = (bytes[i]! << 16) | (bytes[i + 1]! << 8);
    out += ALPHABET[(n >> 18) & 63]! + ALPHABET[(n >> 12) & 63]! + ALPHABET[(n >> 6) & 63]! + "=";
  }
  return out;
}

/** Decode standard padded base64; throws {@link Base64Error} on any defect. */
export function b64decode(s: string, what = "base64"): Uint8Array {
  if (s.length % 4 !== 0) throw new Base64Error(`${what}: length is not a multiple of 4`);
  let pad = 0;
  if (s.endsWith("==")) pad = 2;
  else if (s.endsWith("=")) pad = 1;
  const body = s.length - pad;
  const out = new Uint8Array((s.length / 4) * 3 - pad);
  let o = 0;
  for (let i = 0; i < body; i += 4) {
    const a = LOOKUP[s.charCodeAt(i)]!;
    const b = LOOKUP[s.charCodeAt(i + 1)]!;
    const c = i + 2 < body ? LOOKUP[s.charCodeAt(i + 2)]! : 0;
    const d = i + 3 < body ? LOOKUP[s.charCodeAt(i + 3)]! : 0;
    if (a < 0 || b < 0 || c < 0 || d < 0) throw new Base64Error(`${what}: invalid character`);
    const n = (a << 18) | (b << 12) | (c << 6) | d;
    out[o++] = (n >> 16) & 255;
    if (i + 2 < body) out[o++] = (n >> 8) & 255;
    if (i + 3 < body) out[o++] = n & 255;
  }
  // Canonical padding: the dropped low bits of the last symbol must be zero.
  if (pad === 2 && (LOOKUP[s.charCodeAt(body - 1)]! & 0x0f) !== 0) throw new Base64Error(`${what}: non-canonical padding`);
  if (pad === 1 && (LOOKUP[s.charCodeAt(body - 1)]! & 0x03) !== 0) throw new Base64Error(`${what}: non-canonical padding`);
  return out;
}

/** Lowercase hex of bytes. */
export function toHex(bytes: Uint8Array): string {
  let s = "";
  for (const b of bytes) s += (b < 16 ? "0" : "") + b.toString(16);
  return s;
}

/** Bytes of a lowercase/uppercase hex string. */
export function fromHex(hex: string, what = "hex"): Uint8Array {
  if (hex.length % 2 !== 0 || !/^[0-9a-fA-F]*$/.test(hex)) throw new Base64Error(`${what}: invalid hex`);
  const out = new Uint8Array(hex.length / 2);
  for (let i = 0; i < out.length; i++) out[i] = parseInt(hex.slice(i * 2, i * 2 + 2), 16);
  return out;
}
