import { describe, expect, it } from "vitest";
import { readFileSync } from "node:fs";
import { verifyBundle } from "../src/bundle.js";
import { parseJson } from "../src/json.js";
import { contentHash } from "../src/hash.js";
import { b64encode } from "../src/base64.js";
import { PILLARS } from "../src/score.js";
import { vectors, tree, packagePath } from "./vectors.js";

const bundleText = JSON.stringify(vectors.bundle);
type Bundle = typeof vectors.bundle;
const clone = (): Bundle => JSON.parse(bundleText) as Bundle;
const signedOf = (name: string): unknown => vectors.records.find((r) => r.name === name)!.signed;
const isPub = (r: unknown): boolean => (r as { signature: { context: string } }).signature.context === "daylight.publication.v1";
const isEdit = (r: unknown): boolean => (r as { record: { edit?: unknown } }).record.edit !== undefined;

describe("verifyBundle reproduces daylight-publish::bundle::verify_bundle offline (spec §8)", () => {
  it("verifies the vectors bundle end to end", () => {
    const rep = verifyBundle(tree("bundle"));
    expect(rep.problems).toEqual([]);
    expect(rep.ok).toBe(true);
    expect(rep.rootFound).toBe(true);
    expect(rep.records.every((r) => r.ok && r.signatureValid)).toBe(true);
    expect(rep.blobs.every((b) => b.ok)).toBe(true);
    expect(rep.blobsBad).toEqual([]);
    expect(rep.records.length).toBe(vectors.bundle.records.length);
    expect(rep.blobs.length).toBe(Object.keys(vectors.bundle.blobs).length);

    const exp = vectors.bundle_expected;
    expect(rep.root).toBe(vectors.bundle.root);
    expect(rep.presented?.contentHash).toBe(exp.head);
    expect(rep.presented?.author).toBe(exp.author);
    expect(rep.versions.length).toBe(exp.versions);
    expect(rep.laterVersions).toEqual([]);
    expect(rep.versions[rep.versions.length - 1]?.contentHash).toBe(exp.thread_root);
    expect(rep.report).toEqual(exp.report);
    expect(rep.score).toEqual(exp.score);
    expect(rep.aggregate).toBe(exp.aggregate);
    for (const p of PILLARS) expect(rep.pillarFacts[p].length).toBeGreaterThan(0);

    expect(rep.identities[exp.author]?.displayName).toBe("Anika Sharma");
    expect(rep.identities[exp.author]?.documentVerified).toBe(true);
    expect(rep.challenges.length).toBe(1);
    expect(rep.challenges[0]?.publication).toBe(exp.head);
    expect(rep.challenges[0]?.bindingValid).toBe(true);
    const ch = rep.records.find((r) => r.context === "daylight.challenge.v1");
    expect(ch?.bindingValid).toBe(true);
    expect(rep.records.find((r) => r.context === "daylight.publication.v1")?.bindingValid).toBeNull();
  });

  it("verifies from JSON text", () => {
    expect(verifyBundle(bundleText).score).toEqual(vectors.bundle_expected.score);
  });

  it("agrees with `daylight bundle verify` on the CLI-exported demo bundle, field for field", () => {
    const demo = readFileSync(packagePath("demo", "bundle.json"), "utf8");
    const rust = JSON.parse(readFileSync(packagePath("demo", "bundle.rust-report.json"), "utf8")) as {
      root: string;
      root_found: boolean;
      records: Array<{ index: number; hash?: string; kind?: string; signer?: string; signature_valid: boolean; binding_valid?: boolean }>;
      blobs_ok: number;
      blobs_bad: string[];
      problems: string[];
      report: unknown;
      score: unknown;
      ok: boolean;
    };
    const rep = verifyBundle(demo);
    expect(rep.ok).toBe(rust.ok);
    expect(rep.root).toBe(rust.root);
    expect(rep.rootFound).toBe(rust.root_found);
    expect(rep.problems).toEqual(rust.problems);
    expect(rep.blobs.filter((b) => b.ok).length).toBe(rust.blobs_ok);
    expect(rep.blobsBad).toEqual(rust.blobs_bad);
    expect(rep.report).toEqual(rust.report);
    expect(rep.score).toEqual(rust.score);
    expect(rep.records.length).toBe(rust.records.length);
    for (const rc of rust.records) {
      const mine = rep.records[rc.index]!;
      expect(mine.signatureValid).toBe(rc.signature_valid);
      expect(mine.contentHash).toBe(rc.hash);
      expect(mine.signerId).toBe(rc.signer);
      expect(mine.bindingValid).toBe(rc.binding_valid ?? null);
    }
    expect(rep.presented?.title).toBe("The river that disappeared from the maps");
    expect(rep.identities[rep.presented!.author]?.displayName).toBe("Anika Sharma");
  });

  it("records of kinds the Rust parse_any does not read (attestation) verify and are surfaced, never scored", () => {
    const b = clone();
    b.records.push(signedOf("attestation_outlet_endorsement"));
    const rep = verifyBundle(JSON.stringify(b));
    expect(rep.ok).toBe(true);
    expect(rep.attestations.length).toBe(1);
    expect(rep.attestations[0]?.subject).toBe(vectors.bundle_expected.author);
    expect(rep.score.identity).toBe(0);
    expect(rep.pillarFacts.identity.some((f) => f.includes("1 attestation"))).toBe(true);
  });

  it("scores the root itself; later versions are listed, not substituted", () => {
    const b = clone();
    b.root = vectors.bundle_expected.thread_root;
    const rep = verifyBundle(JSON.stringify(b));
    expect(rep.ok).toBe(true);
    expect(rep.presented?.contentHash).toBe(vectors.bundle_expected.thread_root);
    expect(rep.versions.length).toBe(1);
    expect(rep.laterVersions.map((v) => v.contentHash)).toEqual([vectors.bundle_expected.head]);
    expect(rep.report?.edits).toEqual([]);
    expect(rep.score.edits).toBe(20);
    expect(rep.report?.refs_total).toBe(3);
  });

  it("a blob whose bytes do not match its key is never used, lowers storage, and clears ok", () => {
    const b = clone();
    const mediaHash = Object.entries(b.blobs).sort((x, y) => y[1].length - x[1].length)[0]![0];
    b.blobs[mediaHash] = b64encode(new Uint8Array([9, 9, 9]));
    const rep = verifyBundle(JSON.stringify(b));
    expect(rep.ok).toBe(false);
    expect(rep.blobsBad).toEqual([mediaHash]);
    expect(rep.blobs.find((x) => x.hash === mediaHash)?.ok).toBe(false);
    expect(rep.report?.refs_resolved).toBe(3);
    expect(rep.score.storage).toBe(15); // 3 of 4
    expect(rep.report?.media[0]?.content_resolved).toBe(false);
  });

  it("a missing blob lowers the score visibly but does not clear ok", () => {
    const b = clone();
    b.blobs = {};
    const rep = verifyBundle(JSON.stringify(b));
    expect(rep.ok).toBe(true);
    expect(rep.report?.refs_resolved).toBe(2); // record + previous version
    expect(rep.score.storage).toBe(10);
    expect(rep.report?.media[0]?.manifest_verified).toBe(false);
  });

  it("a missing previous version breaks the edit link and halves the edits pillar (still ok)", () => {
    const b = clone();
    b.records = b.records.filter((r) => !(isPub(r) && !isEdit(r)));
    const rep = verifyBundle(JSON.stringify(b));
    expect(rep.ok).toBe(true);
    expect(rep.report?.edits).toEqual([{ reason: "correction", link_intact: false }]);
    expect(rep.score.edits).toBe(10);
    expect(rep.score.storage).toBe(15); // record + media + manifest resolved, previous did not
    expect(rep.versions.length).toBe(1);
    expect(rep.pillarFacts.edits.some((f) => f.includes("not in the bundle"))).toBe(true);
  });

  it("a tampered record fails, is listed, and clears ok; the root is then not found", () => {
    const b = clone();
    const pub = b.records.find((r) => isPub(r) && isEdit(r)) as { record: { title: string } };
    pub.record.title = "Something else";
    const rep = verifyBundle(JSON.stringify(b));
    expect(rep.ok).toBe(false);
    expect(rep.rootFound).toBe(false);
    // The challenge targets the tampered version by hash, so its binding fails too (as verify_challenge would).
    expect(rep.records.filter((r) => !r.ok).map((r) => r.error)).toEqual(["bad_signature", "binding"]);
    expect(rep.presented).toBeNull();
    expect(rep.report).toBeNull();
    expect(rep.score).toEqual({ capture: 0, storage: 0, identity: 0, edits: 0, citations: 0 });
    expect(rep.problems.length).toBe(3);
  });

  it("a challenge whose publication is absent fails its binding and clears ok", () => {
    const b = clone();
    b.records = b.records.filter((r) => !(isPub(r) && isEdit(r)));
    b.root = vectors.bundle_expected.thread_root;
    const rep = verifyBundle(JSON.stringify(b));
    expect(rep.rootFound).toBe(true);
    expect(rep.ok).toBe(false);
    const ch = rep.records.find((r) => r.context === "daylight.challenge.v1")!;
    expect(ch.signatureValid).toBe(true);
    expect(ch.bindingValid).toBe(false);
    expect(ch.error).toBe("binding");
    expect(rep.challenges[0]?.bindingValid).toBe(false);
  });

  it("an unknown root, bad version, and non-JSON input are reported, never thrown", () => {
    const b = clone();
    b.root = "00".repeat(32);
    const r1 = verifyBundle(JSON.stringify(b));
    expect(r1.rootFound).toBe(false);
    expect(r1.presented).toBeNull();
    expect(r1.ok).toBe(false);
    const v2 = clone();
    v2.v = 2;
    const rep = verifyBundle(JSON.stringify(v2));
    expect(rep.ok).toBe(false);
    expect(rep.problems.some((p) => p.includes("version"))).toBe(true);
    expect(verifyBundle("{").ok).toBe(false);
    expect(verifyBundle("[]").ok).toBe(false);
    expect(verifyBundle(parseJson('{"v":1}')).ok).toBe(false);
    expect(verifyBundle(JSON.stringify({ ...clone(), extra: { future: true } })).ok).toBe(true); // unknown members ignored
  });

  it("duplicate records are harmless", () => {
    const b = clone();
    const rep = verifyBundle(JSON.stringify({ ...b, records: [...b.records, ...b.records] }));
    expect(rep.ok).toBe(true);
    expect(rep.presented?.contentHash).toBe(vectors.bundle_expected.head);
  });

  it("content hashes of records equal the hashes ContentRefs name", () => {
    const rep = verifyBundle(tree("bundle"));
    const v1 = rep.versions[1]!;
    expect(rep.presented?.edit?.previous.hash).toBe(v1.contentHash);
    expect(contentHash(new TextEncoder().encode(vectors.records.find((r) => r.name === "publication_v1")!.signed_canonical))).toBe(v1.contentHash);
  });
});
