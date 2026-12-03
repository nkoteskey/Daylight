import { describe, expect, it } from "vitest";
import { compute, aggregate, asArray, bodyWordCount, emptyIdentityEvidence, constants, PILLARS, type VerificationReport } from "../src/score.js";

// Ports of the `daylight-score` unit tests, expectation for expectation.
function base(): VerificationReport {
  return {
    signature_valid: true,
    body_words: 500,
    media: [],
    refs_total: 1,
    refs_resolved: 1,
    edits: [],
    citations: [],
    identity: emptyIdentityEvidence(),
  };
}

describe("daylight-score port", () => {
  it("pillars are locked in order", () => {
    expect(PILLARS).toEqual(["capture", "storage", "identity", "edits", "citations"]);
  });

  it("invalid signature is all zero", () => {
    const r = base();
    r.signature_valid = false;
    expect(aggregate(compute(r))).toBe(0);
  });

  it("capture counts verified bytes only", () => {
    const r = base();
    r.media = [
      { bytes: 300, role: "primary", manifest_present: true, manifest_verified: true, content_resolved: true },
      { bytes: 100, role: "supporting", manifest_present: true, manifest_verified: null, content_resolved: true },
      { bytes: 1000, role: "illustrative", manifest_present: false, manifest_verified: null, content_resolved: true },
    ];
    expect(compute(r).capture).toBe(15); // 300/400 of evidentiary bytes
  });

  it("storage is the resolved fraction", () => {
    const r = base();
    r.refs_total = 4;
    r.refs_resolved = 3;
    expect(compute(r).storage).toBe(15);
  });

  it("identity: full stack and sources", () => {
    const r = base();
    r.identity.reporter_layers = [0, 1, 2, 3, 4].map((layer) => ({ layer, strength: 1.0 }));
    r.identity.named_source_best = [1.0, 0.5];
    expect(compute(r).identity).toBe(19); // 15 + 0.75*5 = 18.75 → 19
    r.identity.named_source_best = [];
    expect(compute(r).identity).toBe(15);
    r.identity.reporter_layers.push({ layer: 7, strength: 1.0 }); // unknown layer ignored
    expect(compute(r).identity).toBe(15);
    expect(constants.IDENTITY_LAYER_WEIGHTS.reduce((a, b) => a + b, 0)).toBeCloseTo(1.0);
  });

  it("capture weighs items by tier; generated never counts", () => {
    const r = base();
    const m = (capture_tier?: "apple_reference" | "capture_c2pa" | "software_c2pa", declares_generated = false) => ({
      bytes: 1000,
      role: "primary" as const,
      manifest_present: true,
      manifest_verified: true as boolean | null,
      content_resolved: true,
      ...(capture_tier ? { capture_tier } : {}),
      declares_generated,
    });
    r.media = [m("capture_c2pa")];
    expect(compute(r).capture).toBe(16);
    r.media = [m("software_c2pa")];
    expect(compute(r).capture).toBe(10);
    r.media = [m(undefined, true)];
    expect(compute(r).capture).toBe(0);
    r.media = [{ ...m("apple_reference"), manifest_present: false, manifest_verified: null, apple: { state: { state: "verified" }, platform: "iOS" } }];
    expect(compute(r).capture).toBe(20);
    r.media = [{ ...m("apple_reference"), manifest_present: false, manifest_verified: null, apple: { state: { state: "unavailable" }, platform: "web" } }];
    expect(compute(r).capture).toBe(0);
  });

  it("edit signals reduce edit integrity", () => {
    const r = base();
    r.edit_signals = { forks: 1 };
    expect(compute(r).edits).toBe(15);
    r.edit_signals = { forks: 1, time_conflicts: 1 };
    expect(compute(r).edits).toBe(11);
    r.edit_signals = { reference_violations: 1 };
    expect(compute(r).edits).toBe(10);
  });

  it("edits: intact full, broken halves", () => {
    const r = base();
    expect(compute(r).edits).toBe(20);
    r.edits = [{ reason: "correction", link_intact: true }];
    expect(compute(r).edits).toBe(20);
    r.edits.push({ reason: "update", link_intact: false });
    expect(compute(r).edits).toBe(10);
    r.edits.push({ reason: "retraction", link_intact: true });
    expect(compute(r).edits).toBe(10); // retraction is neutral
  });

  it("citations saturate and discount", () => {
    const r = base(); // 500 words → 2 claims
    const c = (self_citation: boolean, target_resolved: boolean | null) => ({ kind: "direct_primary" as const, target_resolved, self_citation });
    r.citations = [c(false, true), c(false, true), c(false, true)];
    expect(compute(r).citations).toBe(20); // density 1.5
    r.citations = [c(true, true), c(false, false)];
    expect(compute(r).citations).toBe(7); // (0.5+0.5)/2/1.5 = 0.333 → 6.67 → 7
    r.citations = [c(false, null)];
    expect(compute(r).citations).toBe(7); // the daylight-publish test: 1 citation / 2 claims / 1.5
    r.body_words = 10; // fewer than 250 words is still one claim
    r.citations = [c(false, true)];
    expect(compute(r).citations).toBe(13);
  });

  it("rounds half away from zero like f64::round", () => {
    const r = base();
    r.refs_total = 8;
    r.refs_resolved = 1; // 2.5 → 3
    expect(compute(r).storage).toBe(3);
    r.refs_resolved = 3; // 7.5 → 8
    expect(compute(r).storage).toBe(8);
  });

  it("aggregate and array match Score in Rust", () => {
    const s = { capture: 20, storage: 20, identity: 8, edits: 20, citations: 13 };
    expect(aggregate(s)).toBe(81);
    expect(asArray(s)).toEqual([20, 20, 8, 20, 13]);
  });

  it("word count matches str::split_whitespace", () => {
    expect(bodyWordCount("")).toBe(0);
    expect(bodyWordCount("   ")).toBe(0);
    expect(bodyWordCount("a b\tc\nd")).toBe(4);
    expect(bodyWordCount("a\u00a0b c\u3000d\u0085e")).toBe(5);
    expect(bodyWordCount("\ufeffword")).toBe(1); // U+FEFF is not White_Space in Rust
    expect(bodyWordCount("word ".repeat(500).trimEnd())).toBe(500);
  });
});
