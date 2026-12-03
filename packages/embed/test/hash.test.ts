import { describe, expect, it } from "vitest";
import { contentHash, deriveKey, identityIdFor, fingerprint, isHex32, IDENTITY_ID_DOMAIN } from "../src/hash.js";
import { b64decode, b64encode, toHex, fromHex, Base64Error } from "../src/base64.js";
import { canonicalBytes } from "../src/jcs.js";
import { vectors, tree } from "./vectors.js";

describe("BLAKE3 content hashes and identity ids match Rust", () => {
  it("spec Appendix A fixed vectors", () => {
    expect(contentHash(new Uint8Array())).toBe("af1349b9f5f9a1a6a0404dea36dcc9499bcb25c9adc112b7cc9a93cae41f3262");
    expect(contentHash(new TextEncoder().encode('{"v":1}'))).toBe("a122c9c1c4a049739faab492b1836cad8d709d1215698427ba3592174b01743f");
    expect(identityIdFor(new Uint8Array(1952).fill(1))).toBe("142269de862f97f2be8747e53862d34d4e4f835cbeaab54d40afc8dcd7909123");
    expect(fingerprint(identityIdFor(new Uint8Array(1952).fill(1)))).toBe("1422 · 69de · 862f · 97f2");
    expect(identityIdFor(new Uint8Array(1952).fill(7))).toBe("b33a43f99d037d66917524f389a6bd0db8a4a2c0d284e225005df2e903dbb226");
  });

  for (const c of vectors.hash_cases) {
    it(`hash case ${c.name}`, () => {
      const bytes = c.input_b64 !== undefined ? b64decode(c.input_b64) : new TextEncoder().encode(c.input_utf8 ?? "");
      expect(contentHash(bytes)).toBe(c.blake3);
    });
  }

  for (const c of vectors.derive_key_cases) {
    it(`derive_key case ${c.name}`, () => {
      expect(toHex(deriveKey(c.context, b64decode(c.material_b64)))).toBe(c.derived_hex);
    });
  }

  it("identity ids derive from the public key under the v1 domain", () => {
    expect(IDENTITY_ID_DOMAIN).toBe(vectors.identity_id_domain);
    for (const [name, id] of Object.entries(vectors.identities)) {
      expect(identityIdFor(b64decode(id.public_key)), name).toBe(id.identity_id);
      if (id.fingerprint) expect(fingerprint(id.identity_id)).toBe(id.fingerprint);
    }
    expect(fingerprint("4f".repeat(32))).toBe("4f4f · 4f4f · 4f4f · 4f4f");
  });

  it("content hash of a signed record is BLAKE3 of the whole canonical record", () => {
    vectors.records.forEach((r, i) => {
      expect(contentHash(canonicalBytes(tree("records", i, "signed")))).toBe(r.content_hash);
      expect(contentHash(new TextEncoder().encode(r.signed_canonical))).toBe(r.content_hash);
      expect(isHex32(r.content_hash)).toBe(true);
    });
  });

  it("base64 is strict standard padded", () => {
    const bytes = new Uint8Array([0, 1, 2, 250, 251, 252, 253]);
    expect(b64decode(b64encode(bytes))).toEqual(bytes);
    expect(b64encode(new Uint8Array())).toBe("");
    expect(() => b64decode("abc")).toThrow(Base64Error);
    expect(() => b64decode("ab-_")).toThrow(Base64Error);
    expect(() => b64decode("AQ==")).not.toThrow();
    expect(b64decode("AQ==")).toEqual(new Uint8Array([1]));
    expect(() => b64decode("AB==")).toThrow(Base64Error); // non-canonical padding bits
    expect(toHex(fromHex("00ff10"))).toBe("00ff10");
    expect(() => fromHex("0")).toThrow(Base64Error);
  });
});
