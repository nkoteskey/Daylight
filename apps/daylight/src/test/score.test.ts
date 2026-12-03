import { compute, type VerificationReport } from "../lib/score";

/** The Rust unit tests from crates/daylight-score/src/lib.rs, as vectors. */
const base = (): VerificationReport => ({
  signatureValid: true,
  bodyWords: 500,
  media: [],
  refsTotal: 1,
  refsResolved: 1,
  edits: [],
  citations: [],
  identity: { reporterLayers: [], namedSourceBest: [] },
});

describe("score port matches daylight-score", () => {
  it("invalid signature is all zero", () => {
    const r = base();
    r.signatureValid = false;
    const s = compute(r);
    expect(s.capture + s.storage + s.identity + s.edits + s.citations).toBe(0);
  });
  it("capture counts verified bytes only", () => {
    const r = base();
    r.media = [
      { bytes: 300, role: "primary", manifestPresent: true, manifestVerified: true, contentResolved: true },
      { bytes: 100, role: "supporting", manifestPresent: true, manifestVerified: null, contentResolved: true },
      { bytes: 1000, role: "illustrative", manifestPresent: false, manifestVerified: null, contentResolved: true },
    ];
    expect(compute(r).capture).toBe(15);
  });
  it("storage is the resolved fraction", () => {
    const r = base();
    r.refsTotal = 4;
    r.refsResolved = 3;
    expect(compute(r).storage).toBe(15);
  });
  it("identity: full stack and sources", () => {
    const r = base();
    r.identity.reporterLayers = [0, 1, 2, 3, 4].map((layer) => ({ layer, strength: 1 }));
    r.identity.namedSourceBest = [1, 0.5];
    expect(compute(r).identity).toBe(19);
    r.identity.namedSourceBest = [];
    expect(compute(r).identity).toBe(15);
  });
  it("edits: intact full, broken halves", () => {
    const r = base();
    expect(compute(r).edits).toBe(20);
    r.edits = [{ reason: "correction", linkIntact: true }];
    expect(compute(r).edits).toBe(20);
    r.edits.push({ reason: "update", linkIntact: false });
    expect(compute(r).edits).toBe(10);
  });
  it("citations saturate and discount", () => {
    const r = base();
    const c = (selfCitation: boolean, targetResolved: boolean | null) => ({ kind: "direct_primary" as const, targetResolved, selfCitation });
    r.citations = [c(false, true), c(false, true), c(false, true)];
    expect(compute(r).citations).toBe(20);
    r.citations = [c(true, true), c(false, false)];
    expect(compute(r).citations).toBe(7);
  });
});
