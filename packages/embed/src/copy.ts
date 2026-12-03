/**
 * Every user-visible string in the embed, in one place, so the copy
 * guard (`docs/DESIGN_CONTRACT_SCORE.md` §"Copy guard") is a test, not a
 * review: nothing here may pass a verdict on the story. The Score counts
 * what verified; the reader judges.
 */

const plural = (n: number, one: string, many: string): string => `${n} ${n === 1 ? one : many}`;

export const copy = {
  // Bundle-level problems
  bundleNotJson: (detail: string): string => `The bundle is not readable as JSON (${detail}).`,
  bundleNotObject: "The bundle is not a JSON object.",
  bundleVersion: (v: number | undefined): string => `Bundle version ${v === undefined ? "missing" : String(v)}; this verifier reads version 1.`,
  bundleRootMissing: "The bundle names no root publication hash.",
  bundleRecordsMissing: "The bundle has no records array.",
  bundleBlobsMalformed: "The bundle's blobs member is not an object.",
  blobMalformed: "Blob key is not a 64-hex hash or value is not a string.",
  blobHashMismatch: (actual: string): string => `Bytes hash to ${actual.slice(0, 16)}…, not the key they are filed under.`,
  recordsFailed: (n: number, total: number): string => `${n} of ${plural(total, "record", "records")} did not verify.`,
  blobsFailed: (n: number, total: number): string => `${n} of ${plural(total, "blob", "blobs")} did not match its hash.`,
  blobProblem: (hash: string, detail: string): string => `Blob ${hash.slice(0, 16)}…: ${detail}`,
  recordProblem: (index: number, detail: string): string => `Record ${index}: ${detail}`,
  rootNotVerified: "The root is not a verified publication record in this bundle.",
  equivocation: (prefix: string): string => `Two later versions both continue from ${prefix}…; the chain forks there.`,
  chainBroken: "An earlier version named by the edit chain is not in the bundle.",
  bindingChallengeTarget: "the challenged publication is not a verified record in this bundle",
  bindingClaimIndex: "challenge claim_index is out of range",
  bindingResponseTargets: "the answered challenge or its publication is not a verified record in this bundle",
  bindingResponsePublication: "response names a different publication than the challenge",
  bindingResponseByline: "response author is not on the challenged publication's byline",
  bindingResolutionForecast: "the resolved forecast is not a verified record in this bundle",
  bindingResolver: "resolver is not the forecast's named resolver (or its author)",

  // Pillar facts — what is known, never a verdict
  captureNoMedia: "No media attached; nothing to carry a capture manifest.",
  captureVerified: (verified: number, total: number): string => `Capture chain verified: ${verified} of ${plural(total, "media item", "media items")}.`,
  captureManifestsUnverifiable: (n: number): string => `${plural(n, "manifest is", "manifests are")} present but not checked here: the embed has no C2PA verifier yet.`,
  captureIllustrative: (n: number): string => `${plural(n, "illustrative item", "illustrative items")} excluded; illustrations are never evidence.`,
  storageResolved: (resolved: number, total: number): string => `${resolved} of ${plural(total, "content reference", "content references")} resolved from the bundle and matched their hash.`,
  storageOffline: "Checked against the bundle's own bytes; network replication is not visible offline.",
  identityOffline: "Attestation evidence is not evaluated offline; this pillar reads 0 in the embed.",
  identityAttestationsInBundle: (n: number): string => `${plural(n, "attestation", "attestations")} about the author verified in the bundle (not scored here).`,
  identityDocumentVerified: "The author's identity document verified and matches the signing key.",
  identityDocumentAbsent: "No identity document for the author is in the bundle.",
  editsVersions: (n: number, later: number): string =>
    `Edit history: ${plural(n, "public version", "public versions")} up to this one${later > 0 ? `, ${plural(later, "later version", "later versions")} in the bundle` : ""}.`,
  editsLinks: (intact: number, total: number): string => `${intact} of ${plural(total, "edit link", "edit links")} intact (previous version present, same byline).`,
  editsReasons: (reasons: string[]): string => `Reasons disclosed: ${reasons.join(", ")}.`,
  citationsCount: (n: number, claims: number, words: number): string =>
    `${plural(n, "citation", "citations")} over about ${plural(claims, "claim", "claims")} (${words} words; 250 words ≈ 1 claim until claim markup exists).`,
  citationsResolution: (resolved: number, unresolved: number, unchecked: number): string =>
    `${resolved} resolved in the bundle, ${unresolved} did not resolve, ${unchecked} live ${unchecked === 1 ? "link" : "links"} not checked offline.`,
  citationsSelf: (n: number): string => `${plural(n, "self-citation", "self-citations")} weighted at half.`,
  noFacts: "Nothing recorded for this pillar.",

  // Chain rule
  scoreName: "Daylight Score",
  ariaLabel: (agg: number, lit: number): string => `Daylight Score ${agg} of 100, ${lit} of 5 links lit`,
  outOf: "/ 100",
  factsHeading: (name: string, value: number): string => `${name} · ${value} of 20`,

  // Embed byline block
  verifiedOffline: (records: number, blobs: number): string =>
    `Verified in this browser, offline: ${plural(records, "record", "records")}, ${plural(blobs, "blob", "blobs")}.`,
  notVerified: "This bundle did not verify.",
  version: (n: number, total: number): string => `Version ${n} of ${total}`,
  firstPublication: "first publication",
  historyHeading: (n: number): string => `Edit history · ${n}`,
  edited: (reason: string, when: string): string => `${reason}, ${when}`,
  fingerprintNote: "Identity fingerprint (first 16 hex of the id). The four-word address needs the four-word-networking wordlist, which the embed does not carry.",
  loading: "Verifying…",
  fetchFailed: (detail: string): string => `Could not load the bundle (${detail}).`,
  unnamed: "Unnamed identity",
} as const;
