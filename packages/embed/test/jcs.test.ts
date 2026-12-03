import { describe, expect, it } from "vitest";
import { canonicalize, canonicalBytes, escapeString, CanonicalError } from "../src/jcs.js";
import { parseJson, JsonSyntaxError } from "../src/json.js";
import { toHex } from "../src/base64.js";
import { vectors, tree } from "./vectors.js";

function canonOf(text: string): string | null {
  try {
    return canonicalize(parseJson(text));
  } catch (e) {
    if (e instanceof CanonicalError || e instanceof JsonSyntaxError) return null;
    throw e;
  }
}

describe("RFC 8785 canonicalization matches daylight-protocol byte for byte", () => {
  for (const c of vectors.canonical_cases) {
    it(c.name, () => {
      expect(canonOf(c.input)).toBe(c.canonical);
    });
  }

  it("every signed record's `record` canonicalizes to what Rust signed", () => {
    vectors.records.forEach((r, i) => {
      const signed = tree("records", i, "signed");
      const record = (signed as { record: unknown }).record as never;
      expect(canonicalize(record)).toBe(r.record_canonical);
      expect(toHex(canonicalBytes(record))).toBe(r.record_canonical_hex);
      expect(canonicalize(signed)).toBe(r.signed_canonical);
    });
  });

  it("ports the Rust unit tests for plain JS input", () => {
    expect(canonicalize({ z: 1, a: { y: [1, 2, { b: null, a: true }], x: "s" } })).toBe('{"a":{"x":"s","y":[1,2,{"a":true,"b":null}]},"z":1}');
    expect(canonicalize({ "！": 1, "\u{1f600}": 2, a: 3 })).toBe('{"a":3,"\u{1f600}":2,"！":1}');
    expect(canonicalize({ s: "\b\t\n\f\r\"\\/\u0001é€\u{1f600}" })).toBe('{"s":"\\b\\t\\n\\f\\r\\"\\\\/\\u0001é€\u{1f600}"}');
    expect(canonicalize({ n: 42, m: -7, z: 0 })).toBe('{"m":-7,"n":42,"z":0}');
    expect(canonicalize({ n: 1.0 })).toBe('{"n":1}');
    expect(() => canonicalize({ n: 1.5 })).toThrow(CanonicalError);
    expect(() => canonicalize({ n: 9007199254740993n })).toThrow(CanonicalError);
    expect(canonicalize({ n: 9007199254740992 })).toBe('{"n":9007199254740992}');
    expect(canonicalize({ b: 2, a: ["x", "y"] })).toBe('{"a":["x","y"],"b":2}');
    expect(canonicalize({ n: -0 })).toBe('{"n":0}');
    expect(() => canonicalize({ n: Number.NaN })).toThrow(CanonicalError);
    expect(() => canonicalize({ n: Number.POSITIVE_INFINITY })).toThrow(CanonicalError);
    expect(canonicalize({ a: undefined, b: 1 })).toBe('{"b":1}');
  });

  it("orders keys by UTF-16 code units, not code points or UTF-8 bytes", () => {
    // U+E000 (private use) vs U+1F600: UTF-16 puts the surrogate pair (d83d) first.
    expect(canonicalize({ "\ue000": 1, "\u{1f600}": 2 })).toBe('{"\u{1f600}":2,"\ue000":1}');
  });

  it("escapes like serde_json: DEL and U+2028 verbatim, lowercase \\u00xx", () => {
    expect(escapeString("\u0000\u001f\u007f\u2028")).toBe('"\\u0000\\u001f\u007f\u2028"');
    expect(() => escapeString("\ud800")).toThrow(CanonicalError);
    expect(escapeString("\u{1f600}")).toBe('"\u{1f600}"');
  });

  it("the strict parser rejects what serde_json rejects", () => {
    expect(() => parseJson('{"s":"\\ud800"}')).toThrow(JsonSyntaxError);
    expect(() => parseJson('{"s":"\\udc00"}')).toThrow(JsonSyntaxError);
    expect(() => parseJson('{"s":"\u0001"}')).toThrow(JsonSyntaxError);
    expect(() => parseJson("[1,]")).toThrow(JsonSyntaxError);
    expect(() => parseJson("{'a':1}")).toThrow(JsonSyntaxError);
    expect(() => parseJson("01")).toThrow(JsonSyntaxError);
    expect(() => parseJson("1.")).toThrow(JsonSyntaxError);
    expect(() => parseJson("{} x")).toThrow(JsonSyntaxError);
    expect(() => parseJson("")).toThrow(JsonSyntaxError);
    expect(canonicalize(parseJson(' {"__proto__": 1, "a": [true, false, null]} '))).toBe('{"__proto__":1,"a":[true,false,null]}');
  });

  it("does not round large integers the way JSON.parse does", () => {
    // JSON.parse would silently accept this as 2^53; Rust rejects it.
    expect(() => canonicalize(parseJson("9007199254740993"))).toThrow(CanonicalError);
    expect(canonicalize(parseJson("9007199254740992"))).toBe("9007199254740992");
    expect(canonicalize(parseJson("-9007199254740992"))).toBe("-9007199254740992");
  });
});
