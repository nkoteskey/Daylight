import { describe, expect, it } from "vitest";
import { signingInput, isValidContext, contexts, ALL_CONTEXTS, DST_MAGIC } from "../src/dst.js";
import { toHex } from "../src/base64.js";
import { canonicalBytes } from "../src/jcs.js";
import { vectors, tree } from "./vectors.js";

describe("x0x external-signing DST", () => {
  for (const c of vectors.dst_cases) {
    it(`layout case ${c.name}`, () => {
      expect(toHex(signingInput(c.context, new TextEncoder().encode(c.payload_utf8)))).toBe(c.signing_input_hex);
    });
  }

  it("spec Appendix A: magic bytes and the 61-byte publication input", () => {
    expect(toHex(new TextEncoder().encode(DST_MAGIC))).toBe("7830782e65787465726e616c2d6167656e742d7369676e2e7631");
    expect(signingInput(contexts.PUBLICATION, new TextEncoder().encode('{"v":1}')).length).toBe(61);
  });

  it("matches x0x ADR-0054 byte for byte", () => {
    const input = signingInput(contexts.PUBLICATION, new TextEncoder().encode("{}"));
    const expected = [0xf0, ...new TextEncoder().encode(DST_MAGIC), 0, 0, 0, 23, ...new TextEncoder().encode("daylight.publication.v1"), 0x7b, 0x7d];
    expect([...input]).toEqual(expected);
  });

  it("signing input of every record vector equals what Rust signed", () => {
    vectors.records.forEach((r, i) => {
      const signed = tree("records", i, "signed") as { record: unknown };
      expect(toHex(signingInput(r.context, canonicalBytes(signed.record as never)))).toBe(r.signing_input_hex);
    });
  });

  it("knows every context Rust knows, and only valid ones", () => {
    expect([...ALL_CONTEXTS].sort()).toEqual([...vectors.contexts].sort());
    expect(new Set(ALL_CONTEXTS).size).toBe(ALL_CONTEXTS.length);
    for (const c of ALL_CONTEXTS) expect(isValidContext(c)).toBe(true);
    expect(isValidContext("")).toBe(false);
    expect(isValidContext("Daylight")).toBe(false);
    expect(isValidContext("a b")).toBe(false);
    expect(isValidContext("a".repeat(65))).toBe(false);
    expect(() => signingInput("Nope", new Uint8Array())).toThrow();
  });

  it("distinct contexts give distinct input; the length prefix prevents boundary smuggling", () => {
    const x = new TextEncoder().encode("x");
    expect(toHex(signingInput("daylight.a", x))).not.toBe(toHex(signingInput("daylight.b", x)));
    expect(toHex(signingInput("daylight.ax", new Uint8Array()))).not.toBe(toHex(signingInput("daylight.a", x)));
  });
});
