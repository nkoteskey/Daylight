/**
 * RFC 8785 (JSON Canonicalization Scheme), byte-for-byte compatible with
 * `daylight-protocol::canonical` in Rust.
 *
 * Restrictions on top of RFC 8785, mirrored from the Rust side:
 *
 * - Numbers must be integers with |n| ≤ 2^53. A float literal whose value
 *   is such an integer (`1.0`, `1e2`, `-0.0`) is emitted as that integer;
 *   anything else is rejected. This is the whole of the number problem —
 *   no ES6 number formatting is needed.
 * - Object members sort by UTF-16 code units (RFC 8785 §3.2.3), which is
 *   what JavaScript's default string comparison does.
 * - Strings escape exactly `\b \t \n \f \r \" \\` and `\u00xx` (lowercase
 *   hex) for the remaining control characters; `/`, DEL, U+2028 and all
 *   non-ASCII are emitted verbatim, as `serde_json` does.
 *
 * Accepts either the {@link JsonValue} tree from `json.ts` (which keeps
 * number source text — required for verifying JSON as received) or plain
 * JavaScript data (for records built in JS).
 */

import { JsonNumber, isJsonObject, type JsonValue } from "./json.js";

/** Largest integer magnitude any Daylight record may carry (2^53). */
export const MAX_SAFE_INTEGER = 9_007_199_254_740_992n;

/** Thrown when the input cannot be canonicalized. */
export class CanonicalError extends Error {
  constructor(message: string) {
    super(message);
    this.name = "CanonicalError";
  }
}

/** Input accepted by {@link canonicalize}. */
export type Canonicalizable = JsonValue | unknown;

/** Canonical JSON text of a value. */
export function canonicalize(value: Canonicalizable): string {
  const parts: string[] = [];
  writeValue(value, parts);
  return parts.join("");
}

/** Canonical JSON bytes (UTF-8) of a value. */
export function canonicalBytes(value: Canonicalizable): Uint8Array {
  return new TextEncoder().encode(canonicalize(value));
}

function writeValue(value: unknown, out: string[]): void {
  if (value === null) {
    out.push("null");
    return;
  }
  switch (typeof value) {
    case "boolean":
      out.push(value ? "true" : "false");
      return;
    case "string":
      out.push(escapeString(value));
      return;
    case "number":
      out.push(formatNumber(value, String(value)));
      return;
    case "bigint":
      out.push(formatInteger(value, value.toString()));
      return;
    case "object":
      break;
    default:
      throw new CanonicalError(`cannot canonicalize a ${typeof value}`);
  }
  if (value instanceof JsonNumber) {
    out.push(
      value.isIntegerLiteral
        ? formatInteger(BigInt(value.source), value.source)
        : formatNumber(Number(value.source), value.source),
    );
    return;
  }
  if (Array.isArray(value)) {
    out.push("[");
    value.forEach((item, i) => {
      if (i > 0) out.push(",");
      writeValue(item, out);
    });
    out.push("]");
    return;
  }
  if (value instanceof Uint8Array || value instanceof Map || value instanceof Set) {
    throw new CanonicalError("binary, Map and Set values have no JSON form");
  }
  const obj = value as Record<string, unknown>;
  // Default sort compares UTF-16 code units — exactly RFC 8785 §3.2.3.
  const keys = Object.keys(obj).sort();
  out.push("{");
  keys.forEach((k, i) => {
    const v = obj[k];
    if (v === undefined) return; // as JSON.stringify: absent
    if (i > 0 && out[out.length - 1] !== "{") out.push(",");
    out.push(escapeString(k), ":");
    writeValue(v, out);
  });
  out.push("}");
}

function formatInteger(n: bigint, source: string): string {
  const abs = n < 0n ? -n : n;
  if (abs > MAX_SAFE_INTEGER) {
    throw new CanonicalError(`non-integer or unsafe number in record: ${source}`);
  }
  return n.toString(); // "-0" cannot occur: BigInt has no negative zero
}

function formatNumber(n: number, source: string): string {
  if (!Number.isFinite(n) || !Number.isInteger(n) || Math.abs(n) > 9_007_199_254_740_992) {
    throw new CanonicalError(`non-integer or unsafe number in record: ${source}`);
  }
  // |n| ≤ 2^53 so String(n) is plain digits; String(-0) is "0", matching
  // Rust's `(f as i64).to_string()`.
  return String(n === 0 ? 0 : n);
}

const HEX = "0123456789abcdef";

/** Escape a string exactly as `serde_json::to_string(&str)` does. */
export function escapeString(s: string): string {
  let out = '"';
  let runStart = 0;
  for (let i = 0; i < s.length; i++) {
    const c = s.charCodeAt(i);
    let esc: string | undefined;
    if (c === 0x22) esc = '\\"';
    else if (c === 0x5c) esc = "\\\\";
    else if (c < 0x20) {
      switch (c) {
        case 0x08:
          esc = "\\b";
          break;
        case 0x09:
          esc = "\\t";
          break;
        case 0x0a:
          esc = "\\n";
          break;
        case 0x0c:
          esc = "\\f";
          break;
        case 0x0d:
          esc = "\\r";
          break;
        default:
          esc = "\\u00" + HEX[c >> 4] + HEX[c & 0xf];
      }
    } else if (c >= 0xd800 && c <= 0xdfff) {
      // Rust strings are UTF-8 and cannot hold a lone surrogate; refuse
      // rather than let TextEncoder substitute U+FFFD silently.
      const pairOk =
        c <= 0xdbff && i + 1 < s.length && s.charCodeAt(i + 1) >= 0xdc00 && s.charCodeAt(i + 1) <= 0xdfff;
      if (!pairOk) throw new CanonicalError("lone surrogate in string");
      i++;
      continue;
    }
    if (esc !== undefined) {
      out += s.slice(runStart, i) + esc;
      runStart = i + 1;
    }
  }
  return out + s.slice(runStart) + '"';
}

/** Re-export for callers that only import this module. */
export { isJsonObject };
