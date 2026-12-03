import { describe, expect, it } from "vitest";
import { verifySignedRecord, signerOf, SIGNATURE_SCHEME } from "../src/verify.js";
import { contexts } from "../src/dst.js";
import { vectors, tree } from "./vectors.js";

describe("ML-DSA-65 interop: noble verifies saorsa-pqc signatures", () => {
  it("records the variant under test", () => {
    expect(vectors.scheme).toBe(SIGNATURE_SCHEME);
    expect(vectors.ml_dsa_variant).toMatch(/FIPS 204/);
  });

  for (const [i, r] of vectors.records.entries()) {
    it(`verifies ${r.name} (${r.context}) and binds the signer`, () => {
      const res = verifySignedRecord(tree("records", i, "signed"));
      expect(res.ok, res.ok ? "" : `${res.error}: ${res.message}`).toBe(true);
      if (!res.ok) return;
      expect(res.context).toBe(r.context);
      expect(res.signerId).toBe(r.signer_id);
      expect(res.binding).toBe("identity");
      expect(res.signerField).toBe(r.signer_field);
      expect(res.contentHash).toBe(r.content_hash);
      expect(res.recordCanonical).toBe(r.record_canonical);
      expect(res.record[r.signer_field]).toBe(r.signer_id);
    });

    it(`verifies ${r.name} from JSON text as received`, () => {
      const text = JSON.stringify(r.signed, null, 2);
      const res = verifySignedRecord(text);
      expect(res.ok).toBe(true);
    });
  }

  it("a record with a field this build does not know still verifies (ADR-0004)", () => {
    const i = vectors.records.findIndex((r) => r.name === "attestation_with_unknown_field");
    expect(i).toBeGreaterThanOrEqual(0);
    const res = verifySignedRecord(tree("records", i, "signed"));
    expect(res.ok).toBe(true);
    if (res.ok) expect(res.record["future_field"]).toBeDefined();
  });

  for (const [i, n] of vectors.negatives.entries()) {
    it(`rejects ${n.name} with ${n.rust_error} (${n.why})`, () => {
      const res = verifySignedRecord(tree("negatives", i, "signed"), {
        expectedContext: n.context,
        expectedSigner: n.expected_signer,
      });
      expect(res.ok).toBe(false);
      if (!res.ok) expect(res.error).toBe(n.rust_error);
    });
  }

  it("without an expected signer, a swapped author field is still a signer mismatch", () => {
    const i = vectors.negatives.findIndex((n) => n.name === "author_field_swapped");
    const res = verifySignedRecord(tree("negatives", i, "signed"));
    expect(res.ok).toBe(false);
    if (!res.ok) expect(res.error).toBe("signer_mismatch");
  });

  it("wrong context is refused before any math when the caller expects a type", () => {
    const i = vectors.records.findIndex((r) => r.name === "publication_v1");
    const res = verifySignedRecord(tree("records", i, "signed"), { expectedContext: contexts.ATTESTATION });
    expect(res.ok).toBe(false);
    if (!res.ok) expect(res.error).toBe("context_mismatch");
  });

  it("missing fields and malformed JSON", () => {
    expect(verifySignedRecord("{").ok).toBe(false);
    const a = verifySignedRecord('{"signature":{}}');
    expect(!a.ok && a.error).toBe("missing_field");
    const b = verifySignedRecord('{"record":{}}');
    expect(!b.ok && b.error).toBe("missing_field");
    const c = verifySignedRecord(
      '{"record":{"n":1.5},"signature":{"scheme":"daylight.sig.v1.ml-dsa-65","context":"daylight.publication.v1","public_key":"","signature":""}}',
    );
    expect(!c.ok && c.error).toBe("canonical");
  });

  it("signerOf derives the id without verifying", () => {
    const i = vectors.records.findIndex((r) => r.name === "publication_v1");
    expect(signerOf(tree("records", i, "signed"))).toBe(vectors.records[i]!.signer_id);
  });
});
