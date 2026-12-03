/**
 * Offline verification of a publication bundle — the single file
 * `daylight-publish::bundle` exports and `daylight bundle verify` reads
 * (`docs/spec/DAYLIGHT_RECORDS_V1.md` §8):
 *
 * ```json
 * { "v": 1, "root": "<hash>", "records": [ ...signed record JSON... ],
 *   "blobs": { "<hash>": "<base64>" } }
 * ```
 *
 * What is checked, with no network and no daemon, in the spec's order:
 *
 * 1. `v == 1`, `root` parses.
 * 2. Every blob's bytes hash (BLAKE3) to the key it is filed under; wrong
 *    ones are listed and never used.
 * 3. Every record's signature over the JSON as received and its signer
 *    binding (`verify.ts`); failures are listed and the record is not used.
 * 4. Discourse bindings (challenge, response, forecast resolution) are
 *    re-checked against the bundle's own contents.
 * 5. `root` is a verified publication.
 * 6. The root is verified exactly as `daylight_publish::verify` does —
 *    media and manifest refs, the edit chain's author continuity,
 *    citation targets — with the bundle standing in for the content store
 *    (every reference resolves by hash), and the five pillars are
 *    computed from that report with empty identity evidence.
 * 7. `ok` = root found ∧ no bad blobs ∧ every record verified ∧ no binding
 *    failed ∧ a report exists. A missing blob lowers the Score visibly
 *    but does not clear `ok`; a wrong one does.
 *
 * Later versions that supersede the root are listed (`laterVersions`) but
 * the Score is the root's — the bundle is about the record it names.
 *
 * Identity evidence is empty offline (attestation decay and the directory
 * are not in a bundle), so the Identity pillar is 0 here even when
 * attestations in the bundle verify; the facts list says so. This
 * verifier accepts every record type in `SIGNER_FIELDS`, a superset of
 * what the Rust `parse_any` reads today (attestations, revocations,
 * enrollments, bonds, slash proofs, rotations, invites) — such records
 * verify and are surfaced, never scored.
 */

import { b64decode } from "./base64.js";
import { contexts } from "./dst.js";
import { contentHash, fingerprint, isHex32 } from "./hash.js";
import { JsonNumber, isJsonObject, parseJson, toPlain, type JsonValue } from "./json.js";
import {
  PILLARS,
  aggregate,
  bodyWordCount,
  compute,
  emptyIdentityEvidence,
  type CitationCheck,
  type CitationKind,
  type EditCheck,
  type EditReason,
  type MediaCheck,
  type MediaRole,
  type PillarKey,
  type Score,
  type VerificationReport,
} from "./score.js";
import { verifySignedRecord, type VerifiedRecord, type VerifyErrorKind } from "./verify.js";
import { copy } from "./copy.js";

/** One record as checked (`daylight_publish::bundle::RecordCheck`). */
export interface RecordReport {
  /** Position in `records`. */
  index: number;
  /** The signing context, or `null` when the JSON had none. */
  context: string | null;
  /** Content hash, when the record verified. */
  contentHash?: string;
  /** Signer, when the signature verified. */
  signerId?: string;
  /** Signature and signer binding verified. */
  signatureValid: boolean;
  /** Type-specific binding against the bundle (challenge target, response byline, resolver); `null` for kinds without one. */
  bindingValid: boolean | null;
  /** Both of the above hold. */
  ok: boolean;
  error?: VerifyErrorKind | "binding";
  message?: string;
}

/** One blob's outcome. */
export interface BlobReport {
  hash: string;
  bytes: number;
  ok: boolean;
  message?: string;
}

/** A content ref as it appears in records. */
export interface ContentRef {
  hash: string;
  address?: string;
}

/** A verified publication version, for display. */
export interface PublicationSummary {
  contentHash: string;
  author: string;
  byline: string[];
  title: string;
  summary?: string;
  language: string;
  publishedAt: number;
  edit?: { previous: ContentRef; reason: EditReason; note: string };
  kind: string;
  mediaCount: number;
  citationCount: number;
}

/** What is known about an identity from the bundle's own records. */
export interface IdentitySummary {
  id: string;
  fingerprint: string;
  displayName?: string;
  kind?: string;
  /** A verified identity document for this id is in the bundle. */
  documentVerified: boolean;
}

/** Facts per pillar, in the contract's "what is known" voice. */
export type PillarFacts = Record<PillarKey, string[]>;

/** Result of {@link verifyBundle} (`daylight_publish::bundle::BundleReport`, plus display data). */
export interface BundleReport {
  /** Spec §8 step 7. */
  ok: boolean;
  /** Everything that failed, in one list. */
  problems: string[];
  /** The root hash the bundle named. */
  root: string;
  /** The root was found among the verified records and is a publication. */
  rootFound: boolean;
  /** The root publication, when found. */
  presented: PublicationSummary | null;
  /** The root and every earlier version on its edit chain, newest first, as far as the bundle allows. */
  versions: PublicationSummary[];
  /** Later versions that supersede the root, oldest first (informational; not scored). */
  laterVersions: PublicationSummary[];
  records: RecordReport[];
  blobs: BlobReport[];
  /** Blob keys whose bytes did not hash to the key. */
  blobsBad: string[];
  identities: Record<string, IdentitySummary>;
  /** Verified attestations in the bundle, as plain data (not scored). */
  attestations: Array<{ contentHash: string; subject: string; issuer: string; claim: Record<string, unknown>; issued_at: number; expires_at?: number }>;
  /** Verified challenges in the bundle, as plain data. */
  challenges: Array<{ contentHash: string; challenger: string; publication: string; quote: string; basis: string; filed_at: number; citations: number; bindingValid: boolean }>;
  /** The root's verification report, when the root was found. */
  report: VerificationReport | null;
  /** The Score computed from `report` with empty identity evidence; all zeros when the root was not found. */
  score: Score;
  aggregate: number;
  pillarFacts: PillarFacts;
}

const ZERO: Score = { capture: 0, storage: 0, identity: 0, edits: 0, citations: 0 };

function num(v: JsonValue | undefined): number | undefined {
  return v instanceof JsonNumber ? Number(v.source) : undefined;
}

function obj(v: unknown): Record<string, unknown> | undefined {
  return typeof v === "object" && v !== null && !Array.isArray(v) ? (v as Record<string, unknown>) : undefined;
}

function contentRef(v: unknown): ContentRef | undefined {
  const o = obj(v);
  if (!o || !isHex32(o["hash"])) return undefined;
  const r: ContentRef = { hash: o["hash"] };
  if (typeof o["address"] === "string") r.address = o["address"];
  return r;
}

function byline(rec: VerifiedRecord): string[] {
  return Array.isArray(rec.record["byline"]) ? (rec.record["byline"] as unknown[]).map(String) : [];
}

function summarize(rec: VerifiedRecord): PublicationSummary {
  const r = rec.record;
  let edit: PublicationSummary["edit"];
  const e = obj(r["edit"]);
  if (e) {
    const previous = contentRef(e["previous"]);
    if (previous) edit = { previous, reason: String(e["reason"]) as EditReason, note: typeof e["note"] === "string" ? e["note"] : "" };
  }
  const kindObj = obj(r["kind"]);
  const s: PublicationSummary = {
    contentHash: rec.contentHash,
    author: String(r["author"]),
    byline: byline(rec),
    title: typeof r["title"] === "string" ? r["title"] : "",
    language: typeof r["language"] === "string" ? r["language"] : "",
    publishedAt: typeof r["published_at"] === "number" ? r["published_at"] : 0,
    kind: kindObj && typeof kindObj["type"] === "string" ? kindObj["type"] : "article",
    mediaCount: Array.isArray(r["media"]) ? r["media"].length : 0,
    citationCount: Array.isArray(r["citations"]) ? r["citations"].length : 0,
  };
  if (typeof r["summary"] === "string") s.summary = r["summary"];
  if (edit) s.edit = edit;
  return s;
}

function emptyFacts(): PillarFacts {
  return { capture: [], storage: [], identity: [], edits: [], citations: [] };
}

/** Verify a bundle given as JSON text or parsed data. Never throws on bundle content. */
export function verifyBundle(input: string | JsonValue): BundleReport {
  const problems: string[] = [];
  const out: BundleReport = {
    ok: false,
    problems,
    root: "",
    rootFound: false,
    presented: null,
    versions: [],
    laterVersions: [],
    records: [],
    blobs: [],
    blobsBad: [],
    identities: {},
    attestations: [],
    challenges: [],
    report: null,
    score: { ...ZERO },
    aggregate: 0,
    pillarFacts: emptyFacts(),
  };

  // 1. Parse and shape.
  let bundle: JsonValue;
  if (typeof input === "string") {
    try {
      bundle = parseJson(input);
    } catch (e) {
      problems.push(copy.bundleNotJson((e as Error).message));
      return out;
    }
  } else {
    bundle = input;
  }
  if (!isJsonObject(bundle)) {
    problems.push(copy.bundleNotObject);
    return out;
  }
  const v = num(bundle["v"]);
  if (v !== 1) {
    problems.push(copy.bundleVersion(v));
    return out;
  }
  const root = bundle["root"];
  if (!isHex32(root)) {
    problems.push(copy.bundleRootMissing);
    return out;
  }
  out.root = root;
  const records = bundle["records"];
  const blobs = bundle["blobs"];
  if (!Array.isArray(records)) problems.push(copy.bundleRecordsMissing);
  if (blobs !== undefined && !isJsonObject(blobs)) problems.push(copy.bundleBlobsMalformed);

  // 2. Blobs.
  const blobBytes = new Map<string, Uint8Array>();
  if (isJsonObject(blobs)) {
    for (const hash of Object.keys(blobs)) {
      const val = blobs[hash];
      let bytes: Uint8Array | undefined;
      let message: string | undefined;
      if (!isHex32(hash) || typeof val !== "string") message = copy.blobMalformed;
      else {
        try {
          bytes = b64decode(val, `blobs.${hash}`);
        } catch (e) {
          message = (e as Error).message;
        }
      }
      if (bytes && !message) {
        const actual = contentHash(bytes);
        if (actual !== hash) message = copy.blobHashMismatch(actual);
      }
      if (message || !bytes) {
        out.blobs.push({ hash, bytes: bytes?.length ?? 0, ok: false, message: message ?? copy.blobMalformed });
        out.blobsBad.push(hash);
        problems.push(copy.blobProblem(hash, message ?? copy.blobMalformed));
        continue;
      }
      blobBytes.set(hash, bytes);
      out.blobs.push({ hash, bytes: bytes.length, ok: true });
    }
  }

  // 3. Records: signatures and signer bindings.
  const byHash = new Map<string, VerifiedRecord>();
  const publications = new Map<string, VerifiedRecord>();
  const noteIdentity = (id: string): void => {
    if (!isHex32(id) || out.identities[id]) return;
    out.identities[id] = { id, fingerprint: fingerprint(id), documentVerified: false };
  };
  if (Array.isArray(records)) {
    records.forEach((r, index) => {
      const sig = isJsonObject(r) ? r["signature"] : undefined;
      const ctx = isJsonObject(sig) && typeof sig["context"] === "string" ? sig["context"] : null;
      const res = verifySignedRecord(r);
      if (!res.ok) {
        out.records.push({ index, context: ctx, signatureValid: false, bindingValid: null, ok: false, error: res.error, message: res.message });
        problems.push(copy.recordProblem(index, res.message));
        return;
      }
      out.records.push({ index, context: res.context, contentHash: res.contentHash, signerId: res.signerId, signatureValid: true, bindingValid: null, ok: true });
      byHash.set(res.contentHash, res);
      if (res.context === contexts.PUBLICATION) publications.set(res.contentHash, res);
      if (res.context === contexts.IDENTITY_DOCUMENT) {
        const id = res.signerId;
        const entry: IdentitySummary = { id, fingerprint: fingerprint(id), documentVerified: true };
        if (typeof res.record["display_name"] === "string") entry.displayName = res.record["display_name"];
        if (typeof res.record["kind"] === "string") entry.kind = res.record["kind"];
        out.identities[id] = entry;
      }
      if (res.context === contexts.ATTESTATION) {
        const r2 = res.record;
        const a: BundleReport["attestations"][number] = {
          contentHash: res.contentHash,
          subject: String(r2["subject"]),
          issuer: res.signerId,
          claim: obj(r2["claim"]) ?? {},
          issued_at: typeof r2["issued_at"] === "number" ? r2["issued_at"] : 0,
        };
        if (typeof r2["expires_at"] === "number") a.expires_at = r2["expires_at"];
        out.attestations.push(a);
      }
    });
  }

  // 4. Discourse bindings against the bundle (spec §6.7 / §6.8).
  const bind = (index: number, ok: boolean, why: string): void => {
    const check = out.records[index]!;
    check.bindingValid = ok;
    if (!ok) {
      check.ok = false;
      check.error = "binding";
      check.message = why;
      problems.push(copy.recordProblem(index, why));
    }
  };
  for (const check of out.records) {
    if (!check.signatureValid || !check.contentHash) continue;
    const rec = byHash.get(check.contentHash)!;
    const r = rec.record;
    switch (rec.context) {
      case contexts.CHALLENGE: {
        const target = contentRef(r["publication"]);
        const pub = target ? publications.get(target.hash) : undefined;
        let ok = pub !== undefined;
        let why: string = copy.bindingChallengeTarget;
        const idx = r["claim_index"];
        if (pub && typeof idx === "number") {
          const n = Array.isArray(pub.record["citations"]) ? pub.record["citations"].length : 0;
          if (idx >= n) {
            ok = false;
            why = copy.bindingClaimIndex;
          }
        }
        bind(check.index, ok, why);
        out.challenges.push({
          contentHash: rec.contentHash,
          challenger: rec.signerId,
          publication: target?.hash ?? "",
          quote: typeof r["quote"] === "string" ? r["quote"] : "",
          basis: typeof r["basis"] === "string" ? r["basis"] : "",
          filed_at: typeof r["filed_at"] === "number" ? r["filed_at"] : 0,
          citations: Array.isArray(r["citations"]) ? r["citations"].length : 0,
          bindingValid: ok,
        });
        break;
      }
      case contexts.RESPONSE: {
        const chRef = contentRef(r["challenge"]);
        const pubRef = contentRef(r["publication"]);
        const ch = chRef ? byHash.get(chRef.hash) : undefined;
        const pub = pubRef ? publications.get(pubRef.hash) : undefined;
        let ok = ch !== undefined && ch.context === contexts.CHALLENGE && pub !== undefined;
        let why: string = copy.bindingResponseTargets;
        if (ok && pub && ch) {
          const chPub = contentRef(ch.record["publication"]);
          if (chPub?.hash !== pub.contentHash) {
            ok = false;
            why = copy.bindingResponsePublication;
          } else if (!byline(pub).includes(rec.signerId)) {
            ok = false;
            why = copy.bindingResponseByline;
          }
        }
        bind(check.index, ok, why);
        break;
      }
      case contexts.FORECAST_RESOLUTION: {
        const fRef = contentRef(r["forecast"]);
        const f = fRef ? byHash.get(fRef.hash) : undefined;
        let ok = f !== undefined && f.context === contexts.FORECAST;
        let why: string = copy.bindingResolutionForecast;
        if (ok && f) {
          const expected = typeof f.record["resolver"] === "string" ? f.record["resolver"] : String(f.record["author"]);
          if (expected !== rec.signerId) {
            ok = false;
            why = copy.bindingResolver;
          }
        }
        bind(check.index, ok, why);
        break;
      }
      default:
        break;
    }
  }

  // 5. Root.
  const rootRec = publications.get(root);
  out.rootFound = rootRec !== undefined;
  if (!rootRec) {
    problems.push(copy.rootNotVerified);
    out.ok = false;
    return out;
  }
  out.presented = summarize(rootRec);

  // Later versions that supersede the root (informational).
  {
    const seen = new Set<string>([rootRec.contentHash]);
    let cur = rootRec;
    for (;;) {
      const successors = [...publications.values()].filter((p) => contentRef(obj(p.record["edit"])?.["previous"])?.hash === cur.contentHash);
      if (successors.length === 0) break;
      if (successors.length > 1) {
        problems.push(copy.equivocation(cur.contentHash.slice(0, 16)));
        break;
      }
      const next = successors[0]!;
      if (seen.has(next.contentHash) || seen.size > 10_000) break;
      seen.add(next.contentHash);
      out.laterVersions.push(summarize(next));
      cur = next;
    }
  }

  // 6. verify() ported: the bundle is the store; every ref resolves by hash.
  const p = rootRec.record;
  const author = String(p["author"]);
  let refsTotal = 1;
  let refsResolved = 1;
  const resolveBlob = (ref: ContentRef | undefined): Uint8Array | undefined => (ref ? blobBytes.get(ref.hash) : undefined);

  const media: MediaCheck[] = [];
  for (const m of (Array.isArray(p["media"]) ? p["media"] : []) as unknown[]) {
    const mo = obj(m) ?? {};
    refsTotal += 1;
    const bytes = resolveBlob(contentRef(mo["content"]));
    const contentResolved = bytes !== undefined;
    if (contentResolved) refsResolved += 1;
    let manifestVerified: boolean | null = null;
    const manifestRef = contentRef(mo["c2pa_manifest"]);
    if (manifestRef) {
      refsTotal += 1;
      if (resolveBlob(manifestRef) !== undefined) {
        refsResolved += 1;
        // No C2PA verifier in the embed (mirrors Rust seam S-3,
        // docs/ARCHITECTURE.md §7): present, unverified.
        manifestVerified = null;
      } else {
        manifestVerified = false;
      }
    }
    media.push({
      bytes: typeof mo["bytes"] === "number" ? mo["bytes"] : 0,
      role: (typeof mo["role"] === "string" ? mo["role"] : "supporting") as MediaRole,
      manifest_present: manifestRef !== undefined,
      manifest_verified: manifestVerified,
      content_resolved: contentResolved,
    });
  }

  const edits: EditCheck[] = [];
  const versions: PublicationSummary[] = [out.presented];
  let cur = rootRec;
  for (;;) {
    const e = obj(cur.record["edit"]);
    if (!e) break;
    const previous = contentRef(e["previous"]);
    const reason = String(e["reason"]) as EditReason;
    refsTotal += 1;
    const prev = previous ? publications.get(previous.hash) : undefined;
    if (!prev) {
      edits.push({ reason, link_intact: false });
      break;
    }
    refsResolved += 1;
    const authorOk = byline(prev).includes(String(cur.record["author"])) || byline(cur).includes(String(prev.record["author"]));
    edits.push({ reason, link_intact: authorOk });
    versions.push(summarize(prev));
    cur = prev;
    if (edits.length > 10_000) break;
  }
  out.versions = versions;
  [...versions, ...out.laterVersions].forEach((ver) => ver.byline.forEach(noteIdentity));

  const citations: CitationCheck[] = [];
  for (const c of (Array.isArray(p["citations"]) ? p["citations"] : []) as unknown[]) {
    const co = obj(c) ?? {};
    const target = obj(co["target"]) ?? {};
    let targetResolved: boolean | null = null;
    let selfCitation = false;
    switch (target["type"]) {
      case "publication": {
        refsTotal += 1;
        const ref = contentRef(target["content"]);
        const t = ref ? publications.get(ref.hash) : undefined;
        if (t) {
          refsResolved += 1;
          targetResolved = true;
          selfCitation = byline(t).includes(author);
        } else targetResolved = false;
        break;
      }
      case "asset": {
        refsTotal += 1;
        const ok = resolveBlob(contentRef(target["content"])) !== undefined;
        if (ok) refsResolved += 1;
        targetResolved = ok;
        break;
      }
      case "url": {
        const archived = contentRef(target["archived"]);
        if (archived) {
          refsTotal += 1;
          const ok = resolveBlob(archived) !== undefined;
          if (ok) refsResolved += 1;
          targetResolved = ok;
        }
        break;
      }
      default:
        break;
    }
    citations.push({
      kind: (typeof co["kind"] === "string" ? co["kind"] : "secondary") as CitationKind,
      target_resolved: targetResolved,
      self_citation: selfCitation,
    });
  }

  const bodyText = typeof obj(p["body"])?.["content"] === "string" ? (obj(p["body"])!["content"] as string) : "";
  const report: VerificationReport = {
    signature_valid: true,
    body_words: bodyWordCount(bodyText),
    media,
    refs_total: refsTotal,
    refs_resolved: refsResolved,
    edits,
    citations,
    identity: emptyIdentityEvidence(),
  };
  out.report = report;
  out.score = compute(report);
  out.aggregate = aggregate(out.score);
  out.pillarFacts = facts(out, report);

  // 7.
  out.ok = out.rootFound && out.blobsBad.length === 0 && out.records.every((r) => r.ok) && out.report !== null;
  return out;
}

function facts(out: BundleReport, r: VerificationReport): PillarFacts {
  const f = emptyFacts();
  // Capture
  const evidentiary = r.media.filter((m) => m.role !== "illustrative");
  const verified = evidentiary.filter((m) => m.manifest_present && m.manifest_verified === true && m.content_resolved).length;
  const present = evidentiary.filter((m) => m.manifest_present).length;
  if (r.media.length === 0) f.capture.push(copy.captureNoMedia);
  else {
    f.capture.push(copy.captureVerified(verified, evidentiary.length));
    if (present > verified) f.capture.push(copy.captureManifestsUnverifiable(present - verified));
    const illustrative = r.media.length - evidentiary.length;
    if (illustrative > 0) f.capture.push(copy.captureIllustrative(illustrative));
  }
  // Storage
  f.storage.push(copy.storageResolved(r.refs_resolved, r.refs_total));
  f.storage.push(copy.storageOffline);
  // Identity
  const author = out.presented?.author;
  const attCount = out.attestations.filter((a) => a.subject === author).length;
  f.identity.push(copy.identityOffline);
  if (attCount > 0) f.identity.push(copy.identityAttestationsInBundle(attCount));
  const doc = author ? out.identities[author] : undefined;
  f.identity.push(doc?.documentVerified ? copy.identityDocumentVerified : copy.identityDocumentAbsent);
  // Edits
  const intact = r.edits.filter((e) => e.link_intact).length;
  f.edits.push(copy.editsVersions(out.versions.length, out.laterVersions.length));
  if (r.edits.length > 0) {
    f.edits.push(copy.editsLinks(intact, r.edits.length));
    f.edits.push(copy.editsReasons(r.edits.map((e) => e.reason)));
    if (r.edits.some((e) => !e.link_intact)) f.edits.push(copy.chainBroken);
  }
  // Citations
  const claims = Math.max(Math.floor(r.body_words / 250), 1);
  const resolved = r.citations.filter((c) => c.target_resolved === true).length;
  const unresolved = r.citations.filter((c) => c.target_resolved === false).length;
  const unchecked = r.citations.filter((c) => c.target_resolved === null).length;
  f.citations.push(copy.citationsCount(r.citations.length, claims, r.body_words));
  if (r.citations.length > 0) f.citations.push(copy.citationsResolution(resolved, unresolved, unchecked));
  const self = r.citations.filter((c) => c.self_citation).length;
  if (self > 0) f.citations.push(copy.citationsSelf(self));
  for (const k of PILLARS) if (f[k].length === 0) f[k].push(copy.noFacts);
  return f;
}

export { toPlain };
