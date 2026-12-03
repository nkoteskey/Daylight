/**
 * Example data for running the app without a daemon. Everything here is
 * plainly labelled as example data by the banner (`Whoami.source ==
 * "fixture"`). It is in-memory and mutable so the screens can be exercised:
 * burn a channel, skip a layer, file a challenge, tip.
 *
 * The score for every fixture publication is computed from a
 * VerificationReport with the same code path the Desk uses (lib/score.ts),
 * so the facts and the number always agree.
 */
import { ATTESTATION_LAYERS, type BylineStack, type ChallengeView, type CitationView, type CoverageEntry, type ForecastView, type PillarFact, type RecordLink, type Score, type TrackRecordData, type VersionEntry } from "@daylight/ui";
import { diffLines, compactDiff } from "../lib/diff";
import { compute, wordCount, type CitationCheck, type MediaCheck, type VerificationReport } from "../lib/score";
import type {
  ArticleView,
  MediaCheckView,
  AttestationLadder,
  AttestationLayer,
  Backend,
  ChallengeInput,
  ChallengeToMe,
  ChannelMessage,
  ChannelSummary,
  DeviceView,
  Draft,
  EndorsementRequest,
  ExportedBundle,
  FeedItem,
  FeedPage,
  IdentityView,
  OutletConsoleView,
  PanicReceipt,
  Preflight,
  PreflightNote,
  PublishReceipt,
  ReadingPrefs,
  ResponseInput,
  SharedMedia,
  SortMode,
  Submission,
  Subscription,
  SubscriptionKind,
  TipIntent,
  TipReceipt,
  Whoami,
  ContentClaimInput,
  LedgerEvent,
  LedgerView,
  RevocationStatus,
} from "./Backend";
import type { RecoveryShare } from "./Backend";
import { fakeHash, fingerprint, ms } from "./fixtures/ids";
import { ID, IDENTITIES, stackFor } from "./fixtures/identities";
import { CHANNELS, DEVICES, ENDORSEMENT_REQUESTS, MESSAGES, TRANSPORT_NOTE_CONTINUATION, TRANSPORT_NOTE_DEAD_DROP, ladderFor } from "./fixtures/misc";
import { PUBLICATIONS, RIVER_REF, RULING_REF, findVersion, type FixturePublication } from "./fixtures/publications";
import { FIXTURE_BILL, isFixtureBill, FIXTURE_BILL_DIFFS, fixtureCivicList } from "./fixtures/bill";
import type { BillVersionDiffView, BillView, CivicListView, CivicRefreshView } from "./Backend";

/** The device's name for a plain-text record (`plain_record::file_name`). */
function recordFileName(title: string, rootHex: string): string {
  let slug = title.toLowerCase().replace(/[^a-z0-9]+/g, "-").replace(/^-+/, "");
  if (slug.length > 60) {
    slug = slug.slice(0, 60);
    const cut = slug.lastIndexOf("-");
    if (cut >= 0) slug = slug.slice(0, cut);
  }
  slug = slug.replace(/-+$/, "");
  return `${slug || "story"}-${rootHex.slice(0, 8)}.daylight.txt`;
}

const delay = (msec = 40) => new Promise<void>((r) => setTimeout(r, msec));

function reportFor(pub: FixturePublication): VerificationReport {
  const media: MediaCheck[] = pub.media.map((m) => ({
    bytes: m.bytes,
    role: m.role,
    manifestPresent: m.manifest !== "none",
    manifestVerified: m.manifest === "verified" ? true : m.manifest === "failed" ? false : null,
    contentResolved: true,
  }));
  const citations: CitationCheck[] = pub.citations.map((c) => ({ kind: c.kind, targetResolved: c.resolved, selfCitation: c.selfCitation }));
  const author = IDENTITIES[pub.authorId];
  const namedSourceBest = pub.namedSources.map((s) => {
    const idn = s.identityId ? IDENTITIES[s.identityId] : undefined;
    return idn && idn.layers.length ? Math.max(...idn.layers.map((l) => l.strength)) : 0;
  });
  return {
    signatureValid: true,
    bodyWords: wordCount(pub.versions[0].body),
    media,
    refsTotal: pub.refs.total,
    refsResolved: pub.refs.resolved,
    edits: pub.versions.slice(0, -1).map((v) => ({ reason: v.reason ?? "update", linkIntact: v.linkIntact })),
    citations,
    identity: { reporterLayers: author.layers, namedSourceBest },
  };
}

const count = (n: number, one: string, many: string): string => `${n} ${n === 1 ? one : many}`;

/** The device's `pillar_facts` (`crates/daylight-app-core/src/article.rs`), same sentences. */
function factsFor(pub: FixturePublication, r: VerificationReport): PillarFact[] {
  const evidentiary = pub.media.filter((m) => m.role !== "illustrative");
  const signed = evidentiary.filter((m) => m.manifest === "verified").length;
  const present = evidentiary.filter((m) => m.manifest !== "none").length;
  const author = IDENTITIES[pub.authorId];
  const corrections = pub.versions.filter((v) => v.reason === "correction").length;
  const broken = pub.versions.slice(0, -1).filter((v) => !v.linkIntact).length;
  const resolved = pub.citations.filter((c) => c.resolved === true).length;
  const unchecked = pub.citations.filter((c) => c.resolved === null).length;
  const primary = pub.citations.filter((c) => c.kind === "direct_primary").length;
  const self = pub.citations.filter((c) => c.selfCitation).length;
  const claims = Math.max(Math.floor(r.bodyWords / 250), 1);
  const layers = author.layers.map((l) => ATTESTATION_LAYERS[l.layer].label);
  const mediaState = (m: FixturePublication["media"][number]): string =>
    m.manifest === "verified" ? m.signedBy ?? "its record checks out"
    : m.manifest === "present" ? m.signedBy ?? "has a record, not checked here"
    : m.manifest === "failed" ? "its record does not match the file"
    : "no record of how it was made";
  return [
    {
      pillar: "capture",
      fact:
        evidentiary.length === 0
          ? "Capture: no photos or video are offered as evidence. This link stays unlit, which does not count against the story."
          : `Capture: ${signed} of ${count(evidentiary.length, "photo or video", "photos and videos")} offered as evidence ${signed === 1 ? "was" : "were"} signed when taken, with a signature that checks out. ${present} of them ${present === 1 ? "carries" : "carry"} a record of how ${present === 1 ? "it was" : "they were"} made.`,
      details: pub.media.map((m) => `${m.name} · ${m.role} · ${mediaState(m)}`),
    },
    { pillar: "storage", fact: `Storage: found ${pub.refs.resolved} of ${count(pub.refs.total, "file", "files")} at a permanent address that matches the exact contents.` },
    {
      pillar: "identity",
      fact:
        layers.length === 0
          ? "Identity: no identity checks on the byline yet. Named sources are not part of the story's record."
          : `Identity: ${count(layers.length, "identity check", "identity checks")} on the byline (${layers.join(", ")}). Anonymous sources do not lower this link.`,
    },
    {
      pillar: "edits",
      fact: `Edits: ${count(pub.versions.length, "public version", "public versions")}, ${count(corrections, "correction", "corrections")}. ${
        broken === 0
          ? "Every change is signed and points to the version before it."
          : `${count(broken, "change is", "changes are")} not signed or ${broken === 1 ? "does" : "do"} not point to the version before ${broken === 1 ? "it" : "them"}.`
      }`,
    },
    {
      pillar: "citations",
      fact:
        pub.citations.length === 0
          ? "Citations: none in this story."
          : `Citations: ${count(pub.citations.length, "citation", "citations")} for about ${count(claims, "claim", "claims")} (${resolved} found, ${unchecked} not checked, ${count(primary, "signed original source", "signed original sources")}${self ? `, ${self} to the byline's own work` : ""}). Until claims are marked in the text, one claim is counted per 250 words.`,
    },
  ];
}

function versionsFor(pub: FixturePublication): VersionEntry[] {
  const author = IDENTITIES[pub.authorId].displayName;
  return pub.versions.map((v, i) => {
    const prev = pub.versions[i + 1];
    return {
      ref: v.ref,
      version: v.version,
      author,
      publishedAt: v.publishedAt,
      reason: v.reason,
      note: v.note,
      diff: prev ? compactDiff(diffLines(prev.body, v.body)) : [],
      linkIntact: v.linkIntact,
    };
  });
}

function citationsFor(pub: FixturePublication): CitationView[] {
  return pub.citations.map((c, i) => ({ index: i, claim: c.claim, kind: c.kind, resolution: c.resolution, resolved: c.resolved, selfCitation: c.selfCitation }));
}

function challengesFor(pub: FixturePublication): ChallengeView[] {
  return pub.challenges.map((c) => {
    const ch = IDENTITIES[c.challengerId];
    return {
      ref: c.ref,
      challenger: { displayName: ch.displayName, fourWords: ch.fourWords, kind: ch.kind },
      claimIndex: c.claimIndex,
      quote: c.quote,
      basis: c.basis,
      citationCount: c.citationCount,
      filedAt: c.filedAt,
      response: c.response
        ? {
            ref: c.response.ref,
            author: IDENTITIES[c.response.authorId].displayName,
            respondedAt: c.response.respondedAt,
            disposition:
              c.response.disposition.kind === "accepted"
                ? { kind: "accepted", correctionRef: c.response.disposition.correctionRef, correctionHref: `/article/${c.response.disposition.correctionRef}` }
                : c.response.disposition,
          }
        : undefined,
    };
  });
}

function forecastsFor(pub: FixturePublication): ForecastView[] {
  return pub.forecasts.map((f) => ({
    ref: f.ref,
    author: IDENTITIES[f.authorId].displayName,
    statement: f.statement,
    resolvesAt: f.resolvesAt,
    madeAt: f.madeAt,
    confidenceBps: f.confidenceBps,
    resolutionSource: f.resolutionSource,
    resolution: f.resolution
      ? { outcome: f.resolution.outcome, resolvedAt: f.resolution.resolvedAt, resolver: IDENTITIES[f.resolution.resolverId].displayName, evidenceCount: f.resolution.evidenceCount, ref: f.resolution.ref }
      : undefined,
  }));
}

/** Track record across every fixture publication for the given byline ids. */
function trackRecordFor(identityIds: string[]): TrackRecordData {
  const corrections: RecordLink[] = [];
  const retractions: RecordLink[] = [];
  const challengesOpen: RecordLink[] = [];
  const challengesClosed: RecordLink[] = [];
  const forecastsResolved: RecordLink[] = [];
  const forecastsOpen: RecordLink[] = [];
  const hours: number[] = [];
  for (const pub of PUBLICATIONS) {
    if (!pub.bylineIds.some((b) => identityIds.includes(b))) continue;
    const head = pub.versions[0];
    for (const v of pub.versions) {
      if (v.reason === "correction") corrections.push({ label: `${head.title} · v${v.version}`, ref: v.ref, href: `/article/${v.ref}#evidence-4`, at: v.publishedAt });
      if (v.reason === "retraction") retractions.push({ label: `${head.title} · v${v.version}`, ref: v.ref, href: `/article/${v.ref}#evidence-4`, at: v.publishedAt });
    }
    for (const c of pub.challenges) {
      const link: RecordLink = { label: `${head.title} · “${c.quote.slice(0, 40)}…”`, ref: c.ref, href: `/article/${head.ref}#evidence-6`, at: c.filedAt };
      if (c.response && c.response.disposition.kind !== "acknowledged") {
        challengesClosed.push(link);
        hours.push((c.response.respondedAt - c.filedAt) / 3_600_000);
      } else challengesOpen.push(link);
    }
    for (const f of pub.forecasts) {
      const link: RecordLink = { label: f.statement, ref: f.ref, href: `/article/${head.ref}#forecasts`, at: f.madeAt };
      if (f.resolution) forecastsResolved.push({ ...link, label: `${f.statement} — resolved ${f.resolution.outcome}` });
      else forecastsOpen.push(link);
    }
  }
  const sorted = [...hours].sort((a, b) => a - b);
  const median = sorted.length ? Math.round(sorted[Math.floor(sorted.length / 2)]) : undefined;
  return { corrections, retractions, challengesOpen, challengesClosed, forecastsResolved, forecastsOpen, medianHoursToResponse: median };
}

/** Coverage: every primary source this publication cites (or is), and who else cites it. */
function coverageFor(pub: FixturePublication): CoverageEntry[] {
  const primaryRefs = new Set<string>();
  if (pub.kind === "primary_source") primaryRefs.add(pub.versions[0].ref);
  for (const c of pub.citations) if (c.resolution.type === "signed_primary") primaryRefs.add(c.resolution.ref);
  const out: CoverageEntry[] = [];
  for (const ref of primaryRefs) {
    const found = findVersion(ref);
    if (!found) continue;
    const citedBy = PUBLICATIONS.filter((p) => p !== pub && p.citations.some((c) => c.resolution.type === "signed_primary" && c.resolution.ref === ref)).map((p) => ({
      ref: p.versions[0].ref,
      title: p.versions[0].title,
      byline: p.bylineIds.map((b) => IDENTITIES[b].displayName).join(", "),
      outlet: p.outlet,
      href: `/article/${p.versions[0].ref}`,
    }));
    if (citedBy.length === 0 && pub.kind !== "primary_source") continue;
    out.push({ primarySource: { ref, title: found.version.title, publisher: IDENTITIES[found.pub.authorId].displayName, href: `/article/${ref}` }, citedBy });
  }
  return out;
}

function scoreFor(pub: FixturePublication): Score {
  return compute(reportFor(pub));
}

function feedItemFor(pub: FixturePublication, via: SubscriptionKind): FeedItem {
  const head = pub.versions[0];
  return {
    ref: head.ref,
    title: head.title,
    summary: head.summary,
    kind: pub.kind,
    bylines: pub.bylineIds.map((b) => {
      const i = IDENTITIES[b];
      return { identityId: b, displayName: i.displayName, level: i.chips.length, layers: i.chips.map((c) => c.layer), bonded: Boolean(i.bond) };
    }),
    outlet: pub.outlet,
    publishedAt: head.publishedAt,
    score: scoreFor(pub),
    language: pub.language,
    via,
    words: wordCount(head.body),
    cached: true,
  };
}

/** Same shape `daylight_app_core::wire::ReadingPrefs::default()` writes. */
const DEFAULT_READING_PREFS: ReadingPrefs = { minScore: 0, requiredPillars: [], requiredLayers: [], bondedOnly: false, sortMode: "evidence", topicView: null, theme: "system", scoreExplainerDismissed: false };

/** The one example "Check this" share the fixture holds (an image whose
 *  metadata declares it AI-generated); open `/check?shared=<this>`. */
export const FIXTURE_SHARED_ID = "00000000-0000-4000-8000-000000000001";

export class FixtureBackend implements Backend {
  private pendingShares: RecoveryShare[] = [];
  private staged = new Map<string, { bytes: Uint8Array; name: string; mime: string }>();
  private claims: { ref: string; input: ContentClaimInput }[] = [];
  private witnessing = false;
  /** The share inbox: id → shared image. Public so tests can add items. */
  readonly sharedInbox = new Map<string, SharedMedia>([
    [
      FIXTURE_SHARED_ID,
      {
        mime: "image/jpeg",
        name: "shared-example.jpg",
        bytes: new TextEncoder().encode(
          "<x:xmpmeta>http://cv.iptc.org/newscodes/digitalsourcetype/trainedAlgorithmicMedia</x:xmpmeta>",
        ),
      },
    ],
  ]);
  private identity: IdentityView | undefined;
  // A plain instance field, not a module-level default: two
  // `FixtureBackend`s in the same test never share state, but the same
  // instance across an unmount/remount of `Shell` (A2/A3's restore-on-
  // remount contract) reads back exactly what the last `setReadingPrefs`
  // wrote — the same shape the real Tauri path gets from `LocalState`.
  private prefs: ReadingPrefs = { ...DEFAULT_READING_PREFS };
  private subscriptions: Subscription[] = [
    { id: "s-1", kind: "identity", target: ID.anika, label: "Anika Sharma" },
    { id: "s-2", kind: "outlet", target: ID.eastReview, label: "East Review" },
    { id: "s-3", kind: "rss", target: "https://theledger.press/feed.xml", label: "The Ledger (RSS)" },
    { id: "s-4", kind: "topic", target: "rivers", label: "Topic · rivers" },
  ];
  private channels: ChannelSummary[] = CHANNELS.map((c) => ({ ...c }));
  private messages: Record<string, ChannelMessage[]> = Object.fromEntries(Object.entries(MESSAGES).map(([k, v]) => [k, [...v]]));
  private ladder: AttestationLadder = ladderFor(4);
  private requests: EndorsementRequest[] = [...ENDORSEMENT_REQUESTS];
  private devices: DeviceView[] = DEVICES.map((d) => ({ ...d }));
  private panicked = false;
  private extraChallenges: { pubRef: string; view: ChallengeView }[] = [];
  private responses = new Map<string, ResponseInput>();
  private endorsementsIssued: OutletConsoleView["endorsementsIssued"] = [
    { ref: fakeHash("attestation:anika-outlet"), subject: "Anika Sharma", role: "staff reporter", issuedAt: ms("2026-04-29T10:05:00Z") },
    { ref: fakeHash("attestation:dev-outlet"), subject: "Dev Reyes", role: "editor", issuedAt: ms("2026-03-02T08:00:00Z") },
    { ref: fakeHash("attestation:former"), subject: "P. Mehta", role: "contributor", issuedAt: ms("2025-12-01T08:00:00Z"), revoked: ms("2026-06-30T08:00:00Z") },
  ];

  constructor(opts: { withIdentity?: boolean } = {}) {
    if (opts.withIdentity ?? true) this.identity = identityView(ID.anika, false);
  }

  async whoami(): Promise<Whoami> {
    await delay();
    return {
      identity: this.panicked ? undefined : this.identity,
      devices: this.devices,
      manages: this.identity && !this.panicked ? { identityId: ID.eastReview, displayName: "East Review", kind: "outlet" } : undefined,
      mesh: { connected: true, peers: 6, lastSyncAt: Date.now() - 90_000 },
      source: "fixture",
    };
  }

  async createIdentity(input: { displayName: string; kind: "reporter" | "outlet" | "institution" }): Promise<IdentityView> {
    await delay();
    const id = fakeHash(`identity:new:${input.displayName}`);
    this.identity = { identityId: id, displayName: input.displayName, kind: input.kind, fourWords: "new-morning-first-light", fingerprint: fingerprint(id), issuedAt: Date.now(), recoveryConfigured: false };
    this.panicked = false;
    return this.identity;
  }

  async openFeed(_sort?: SortMode): Promise<FeedPage> {
    await delay();
    // Admission has no gate (owner decision, 2026-09-13):
    // every fixture publication is in, regardless of subscriptions.
    // `via` is informational only. Ordering is applied by the Feed
    // screen itself (`rank`), the same as the Tauri path, so `_sort` is
    // not read here.
    const via = (pub: FixturePublication): SubscriptionKind => {
      if (pub.authorId === ID.anika) return "identity";
      if (pub.outlet === "East Review") return "outlet";
      if (pub.outlet === "The Ledger") return "rss";
      return "topic";
    };
    const items = PUBLICATIONS.map((p) => feedItemFor(p, via(p))).sort((a, b) => b.publishedAt - a.publishedAt);
    return {
      items,
      subscriptions: this.subscriptions,
      blockList: [{ id: "bl-1", label: "My list (empty)", identityIds: [] }],
      // The fixture set is entirely example data (the masthead banner
      // already says so); it is not the Tauri "sample until reporters
      // publish here" set, so there is nothing to remove here.
      hasSamples: false,
    };
  }

  async removeSampleArticles(): Promise<void> {
    await delay();
  }

  async readingPrefs(): Promise<ReadingPrefs> {
    await delay();
    return this.prefs;
  }

  async setReadingPrefs(prefs: ReadingPrefs): Promise<void> {
    await delay();
    this.prefs = prefs;
  }

  async addSubscription(input: { kind: SubscriptionKind; target: string; label?: string }): Promise<Subscription> {
    await delay();
    const s: Subscription = { id: `s-${this.subscriptions.length + 1}`, kind: input.kind, target: input.target, label: input.label ?? input.target };
    this.subscriptions.push(s);
    return s;
  }

  async removeSubscription(id: string): Promise<void> {
    await delay();
    this.subscriptions = this.subscriptions.filter((s) => s.id !== id);
  }

  async checkMedia(bytes: Uint8Array, _mime: string): Promise<MediaCheckView> {
    await delay();
    // Fixture: reads the same IPTC digital-source-type declarations the
    // engine reads; C2PA signature validation needs the real core.
    const text = new TextDecoder("latin1").decode(bytes);
    const code = /cv\.iptc\.org\/newscodes\/digitalsourcetype\/([A-Za-z]+)/.exec(text)?.[1];
    const generated = ["trainedAlgorithmicMedia", "compositeWithTrainedAlgorithmicMedia", "compositeSynthetic"];
    const artwork = ["algorithmicMedia", "digitalArt", "dataDrivenMedia", "virtualRecording"];
    const declaredAi = code !== undefined && generated.includes(code);
    const art = code !== undefined && artwork.includes(code);
    const blake3 = fakeHash(`blake3:${bytes.length}:${code ?? ""}`);
    const held = this.claims.filter((c) => c.input.blake3 === blake3);
    return {
      verdict: declaredAi ? "declared_ai" : "unknown",
      state: declaredAi ? "declared_ai" : art ? "artwork" : "unknown",
      label: declaredAi ? "The file says AI made it" : art ? "The file says it is artwork, not AI" : "No record of how it was made",
      evidence: code ? [`iptc-digital-source-type: ${declaredAi || art ? "declares " : ""}${code}`] : [],
      acceptedAsEvidence: !declaredAi && !art,
      illustrationOnly: art,
      policyReasons: declaredAi ? [`the file says AI made or edited it (${code})`] : [],
      blake3,
      claims: {
        total: held.length,
        // Fixture claimants carry no attestation weight, like a fresh identity.
        generatedWeight: 0,
        authenticWeight: 0,
        disputed: 0,
      },
    };
  }

  async takeSharedMedia(id: string): Promise<SharedMedia> {
    await delay();
    const item = this.sharedInbox.get(id);
    // Taken once, like the real inbox, which deletes the file as it reads.
    this.sharedInbox.delete(id);
    if (!item) throw new Error("that shared image is no longer here; share it again");
    return item;
  }

  async pendingSharedMedia(): Promise<string | null> {
    // The browser has no share sheet: nothing arrives unless a test (or
    // `/check?shared=<FIXTURE_SHARED_ID>`) asks for the sample.
    return null;
  }

  onSharedMedia(_handler: (id: string) => void): () => void {
    return () => undefined;
  }

  async getArticle(ref: string): Promise<ArticleView> {
    await delay();
    const found = findVersion(ref);
    if (!found) throw new Error(`No publication with ref ${ref.slice(0, 12)} in the local cache.`);
    const { pub, version } = found;
    const report = reportFor(pub);
    const score = compute(report);
    const head = pub.versions[0];
    const challenges = [...challengesFor(pub), ...this.extraChallenges.filter((c) => c.pubRef === head.ref).map((c) => c.view)].map((c) => {
      const r = this.responses.get(c.ref);
      if (!r || c.response) return c;
      return {
        ...c,
        response: {
          ref: fakeHash(`response:${c.ref}`),
          author: IDENTITIES[pub.authorId].displayName,
          respondedAt: Date.now(),
          disposition: r.kind === "accepted" ? { kind: "accepted" as const, correctionRef: r.correctionRef } : r.kind === "disputed" ? { kind: "disputed" as const, basis: r.basis, citationCount: r.citations.length } : { kind: "acknowledged" as const },
        },
      };
    });
    const stacks: BylineStack[] = pub.bylineIds.map(stackFor);
    return {
      publication: {
        ref: version.ref,
        version: version.version,
        kind: pub.kind,
        documentType: pub.documentType,
        officialReference: pub.officialReference,
        title: version.title,
        summary: version.summary,
        body: version.body,
        language: pub.language,
        publishedAt: version.publishedAt,
        author: pub.authorId,
        bylineIds: pub.bylineIds,
        kicker: pub.kicker,
        media: pub.media.map((m) => ({
          ref: m.ref,
          mime: m.mime,
          bytes: m.bytes,
          role: m.role,
          caption: m.caption,
          manifest: m.manifest,
          signedBy: m.signedBy,
          ...(m.tier ? { tier: m.tier } : {}),
          ...(m.referencePair ? { referencePair: m.referencePair } : {}),
          ...(m.apple ? { apple: m.apple } : {}),
        })),
      },
      versions: versionsFor(pub),
      score,
      pillarFacts: factsFor(pub, report),
      bylineStack: stacks,
      trackRecord: trackRecordFor(pub.bylineIds),
      challenges,
      responses: challenges.filter((c) => c.response).map((c) => ({ ref: c.response!.ref, challengeRef: c.ref, author: c.response!.author, respondedAt: c.response!.respondedAt })),
      coverage: coverageFor(pub),
      citations: citationsFor(pub),
      forecasts: forecastsFor(pub),
      tip: {
        articleRef: head.ref,
        recipients: pub.bylineIds.map((b) => ({ identityId: b, displayName: IDENTITIES[b].displayName, wallet: IDENTITIES[b].wallet ?? "0x0000…0000", shareBps: Math.floor(10000 / pub.bylineIds.length) })),
      },
      verifiedOffline: true,
    };
  }

  async exportBundle(ref: string): Promise<ExportedBundle> {
    await delay();
    const found = findVersion(ref);
    if (!found) throw new Error("unknown ref");
    return { fileName: `${found.pub.thread}-${found.version.version}.dly`, bytes: 1_240_000 + found.pub.media.reduce((a, m) => a + m.bytes, 0), hash: fakeHash(`bundle:${ref}`) };
  }

  /** A fixed stub: the record itself is rendered only by the Rust core
   *  (`daylight_app_core::plain_record`). */
  async savePlainRecord(ref: string): Promise<ExportedBundle> {
    await delay();
    const found = findVersion(ref);
    if (!found) throw new Error("unknown ref");
    return { fileName: `exports/${recordFileName(found.version.title, fakeHash(`thread:${found.pub.thread}`))}`, bytes: 4_096, hash: fakeHash(`record:${ref}`) };
  }

  async tip(intent: TipIntent): Promise<TipReceipt> {
    await delay(600);
    return { settlement: `0x${fakeHash(`tip:${intent.articleRef}:${intent.amountUsd}:${Date.now()}`).slice(0, 40)}`, amountUsd: intent.amountUsd, platformFeeBps: 0 };
  }

  async preflight(draft: Draft): Promise<Preflight> {
    const words = wordCount(draft.body);
    const claims = draft.claims.length > 0 ? draft.claims.length : Math.max(Math.floor(words / 250), 1);
    const author = this.identity ? IDENTITIES[this.identity.identityId] : undefined;
    const reporterLayers = author?.layers ?? this.ladder.rungs.filter((r) => r.status === "complete").map((r) => ({ layer: r.index, strength: 1 }));
    const namedSourceBest = draft.sources.filter((s) => s.named).map((s) => {
      const idn = s.identityId ? IDENTITIES[s.identityId] : undefined;
      return idn && idn.layers.length ? Math.max(...idn.layers.map((l) => l.strength)) : 0;
    });
    const media: MediaCheck[] = draft.media.map((m) => ({
      bytes: m.bytes,
      role: m.role,
      manifestPresent: m.manifestAttached,
      // Fixture assumption: an attached manifest verifies. The Tauri backend runs the real verifier (S-3).
      manifestVerified: m.manifestAttached ? true : null,
      contentResolved: true,
    }));
    const archived = draft.citations.filter((c) => c.target.type === "url" && c.target.archive).length;
    const refsTotal = 1 + draft.media.length + draft.media.filter((m) => m.manifestAttached).length + archived;
    const report: VerificationReport = {
      signatureValid: true,
      // The Rust proxy is words/250; when claims are annotated we feed the claim count back as words so the density is per marked claim.
      bodyWords: draft.claims.length > 0 ? draft.claims.length * 250 : words,
      media,
      refsTotal,
      refsResolved: refsTotal,
      edits: draft.edit ? [{ reason: draft.edit.reason ?? "update", linkIntact: true }] : [],
      citations: draft.citations.map((c) => ({
        kind: c.kind,
        targetResolved: true,
        selfCitation: c.target.type === "publication" && Boolean(findVersion(c.target.ref) && author && findVersion(c.target.ref)!.pub.authorId === author.id),
      })),
      identity: { reporterLayers, namedSourceBest },
    };
    const score = compute(report);
    const evidentiary = draft.media.filter((m) => m.role !== "illustrative");
    const unsigned = evidentiary.filter((m) => !m.manifestAttached);
    const citedClaims = new Set(draft.citations.map((c) => c.claimIndex));
    const uncited = draft.claims.map((c, i) => ({ c, i })).filter(({ i }) => !citedClaims.has(i));
    const layerNames = ["domain verified", "cross-platform link", "press credential", "outlet endorsement", "peer endorsements"];
    const nextLayer = layerNames[reporterLayers.length];
    const unidentifiedNamed = draft.sources.filter((s) => s.named && !s.identityId).length;

    const notes: PreflightNote[] = [];
    if (score.capture < 20) {
      if (evidentiary.length === 0) notes.push({ pillar: "capture", note: "No evidentiary media attached. A photo or document signed at capture would light this link; text alone leaves it dark, which is not a penalty." });
      else notes.push({ pillar: "capture", note: `Attach the C2PA manifest for ${unsigned.map((m) => m.name).join(", ")} — ${unsigned.length} of ${evidentiary.length} evidentiary media items ${unsigned.length === 1 ? "is" : "are"} unsigned. If an item is not evidence, mark it illustrative and it stops counting.`, wouldLight: 20 - score.capture });
    }
    if (score.identity < 20) {
      const parts: string[] = [];
      if (reporterLayers.length < 5) parts.push(`Your stack is at L${reporterLayers.length}; the next layer is ${nextLayer}.`);
      if (unidentifiedNamed > 0) parts.push(`${unidentifiedNamed} named ${unidentifiedNamed === 1 ? "source has" : "sources have"} no Daylight identity; a source with a verified identity would add up to 5.`);
      if (namedSourceBest.length === 0 && draft.sources.length > 0) parts.push("Anonymous sources are valid evidence and do not reduce this link.");
      notes.push({ pillar: "identity", note: parts.join(" ") || "Identity evidence is complete.", wouldLight: 20 - score.identity });
    }
    if (score.citations < 20) {
      if (draft.claims.length === 0) notes.push({ pillar: "citations", note: draft.citations.length === 0 ? "No citations yet. Mark the factual claims in the body and attach a primary source to each; until claims are marked, one claim is assumed per 250 words." : `Mark the factual claims in the body so citations are counted per claim; until then one claim is assumed per 250 words (${claims} for this draft).`, wouldLight: 20 - score.citations });
      else if (uncited.length > 0) notes.push({ pillar: "citations", note: `${uncited.length} of ${draft.claims.length} claims ${uncited.length === 1 ? "has" : "have"} no citation — attach a primary source for claim ${uncited[0].i + 1}: “${uncited[0].c.slice(0, 80)}${uncited[0].c.length > 80 ? "…" : ""}”.`, wouldLight: 20 - score.citations });
      else notes.push({ pillar: "citations", note: "Every marked claim has a citation; density is below saturation. Archiving web citations at publish records what was fetched.", wouldLight: 20 - score.citations });
    }
    if (score.storage < 20) notes.push({ pillar: "storage", note: "Some references will not resolve until stored. Publishing stores them through daylight-storage.", wouldLight: 20 - score.storage });
    if (score.edits < 20) notes.push({ pillar: "edits", note: "The link to the previous version did not verify. Publish this as an edit of the signed version you fetched.", wouldLight: 20 - score.edits });

    const facts: PillarFact[] = [
      { pillar: "capture", fact: evidentiary.length ? `Capture: ${evidentiary.length - unsigned.length} of ${evidentiary.length} evidentiary media items carry a manifest.` : "Capture: no evidentiary media attached." },
      { pillar: "storage", fact: `Storage: ${refsTotal} references will be stored and resolve at publish (projected).` },
      { pillar: "identity", fact: `Identity: ${reporterLayers.length} layers on your stack; ${namedSourceBest.length} named, ${draft.sources.filter((s) => !s.named).length} anonymous sources.` },
      { pillar: "edits", fact: draft.edit ? `Edits: this will be version ${draft.edit.previousRef ? "n+1" : "2"} with reason “${draft.edit.reason}”.` : "Edits: first version; the chain starts here and lights fully." },
      { pillar: "citations", fact: `Citations: ${draft.citations.length} across ${claims} ${claims === 1 ? "claim" : "claims"}${draft.claims.length === 0 ? " (one claim per 250 words assumed)" : ""}.` },
    ];
    return { score, facts, notes, words, claims };
  }

  async publish(draft: Draft): Promise<PublishReceipt> {
    await delay(300);
    if (!draft.title.trim()) throw new Error("A title is required.");
    // Same rule as daylight_publish::check_content_policy (ADR-0015).
    if (!draft.noGeneratedContent) {
      throw new Error("content policy: the author's no-generated-content declaration is missing");
    }
    // Same rule as daylight_publish::publish (NORTH_STAR §A2, §A7).
    for (const [i, m] of draft.media.entries()) {
      if (m.reference?.disposition === "publish" && !m.reference.confirmedSafe) {
        throw new Error(`media ${i + 1}: confirm the reference is safe to publish permanently, or withhold it`);
      }
      if (m.reference?.disposition === "withhold" && draft.edit) {
        throw new Error(`media ${i + 1}: a reference can only be withheld at first publish`);
      }
    }
    return { ref: fakeHash(`publication:new:${draft.title}:${Date.now()}`), address: fakeHash(`address:${draft.title}`), publishedAt: Date.now(), queued: false };
  }

  async configureRecovery(): Promise<{ configured: boolean }> {
    await delay();
    if (this.identity) this.identity = { ...this.identity, recoveryConfigured: true };
    this.pendingShares = Array.from({ length: 5 }, (_, i) => ({
      v: 1,
      kit_id: fakeHash("recovery-kit"),
      identity: this.identity?.identityId ?? fakeHash("identity"),
      index: i + 1,
      threshold: 3,
      share: btoa(`example-share-${i + 1}`),
    }));
    return { configured: true };
  }

  async takeRecoveryShares(): Promise<RecoveryShare[]> {
    await delay();
    const out = this.pendingShares;
    this.pendingShares = [];
    return out;
  }

  async listInbox(): Promise<ChannelSummary[]> {
    await delay();
    return this.channels;
  }

  async openSubmission(channelId: string): Promise<Submission> {
    await delay();
    const channel = this.channels.find((c) => c.id === channelId);
    if (!channel) throw new Error("No such channel.");
    channel.unread = 0;
    if (channel.state === "new") channel.state = "open";
    return { channel, messages: this.messages[channelId] ?? [], transportNote: channel.transport === "dead_drop" ? TRANSPORT_NOTE_DEAD_DROP : TRANSPORT_NOTE_CONTINUATION };
  }

  async replyChannel(channelId: string, text: string): Promise<ChannelMessage> {
    await delay();
    const m: ChannelMessage = { id: `m-${Date.now()}`, from: "reporter", at: Date.now(), text, attachments: [] };
    (this.messages[channelId] ??= []).push(m);
    const ch = this.channels.find((c) => c.id === channelId);
    if (ch) ch.lastAt = m.at;
    return m;
  }

  async burnChannel(channelId: string): Promise<void> {
    await delay();
    const ch = this.channels.find((c) => c.id === channelId);
    if (ch) {
      ch.state = "burned";
      ch.unread = 0;
    }
    this.messages[channelId] = [];
  }

  async exportChannel(channelId: string): Promise<ExportedBundle> {
    await delay();
    return { fileName: `channel-${channelId}.sealed`, bytes: 42_000, hash: fakeHash(`export:${channelId}`) };
  }

  async panic(): Promise<PanicReceipt> {
    await delay(200);
    const revokedDevices = this.devices.length;
    const burnedChannels = this.channels.filter((c) => c.state !== "burned").length;
    this.channels.forEach((c) => {
      c.state = "burned";
      c.unread = 0;
    });
    Object.keys(this.messages).forEach((k) => (this.messages[k] = []));
    this.devices = [];
    this.panicked = true;
    return { revokedDevices, burnedChannels, revocationRef: fakeHash(`revocation:panic:${Date.now()}`), reversibleUntil: Date.now() + 72 * 3_600_000 };
  }

  async listAttestations(): Promise<AttestationLadder> {
    await delay();
    return this.ladder;
  }

  async skipLayer(layer: AttestationLayer): Promise<AttestationLadder> {
    await delay();
    const rungs = this.ladder.rungs.map((r) => (r.layer === layer && r.status !== "complete" ? { ...r, status: "skipped" as const } : r));
    const firstPending = rungs.find((r) => r.status === "pending");
    if (firstPending) firstPending.status = "current";
    this.ladder = { rungs, level: rungs.filter((r) => r.status === "complete").length };
    return this.ladder;
  }

  async requestAttestation(layer: AttestationLayer, payload: Record<string, string>): Promise<AttestationLadder> {
    await delay();
    const rungs = this.ladder.rungs.map((r) => (r.layer === layer ? { ...r, status: "current" as const, detail: `request sent ${new Date().toISOString().slice(0, 10)} · ${Object.values(payload).join(" · ")}` } : r));
    this.ladder = { ...this.ladder, rungs };
    return this.ladder;
  }

  async listEndorsementRequests(): Promise<EndorsementRequest[]> {
    await delay();
    return this.requests;
  }

  async endorse(requestId: string, _decision: "sign" | "decline"): Promise<void> {
    await delay();
    this.requests = this.requests.filter((r) => r.id !== requestId);
  }

  async listChallengesToMe(): Promise<ChallengeToMe[]> {
    await delay();
    const mine = this.identity?.identityId;
    if (!mine) return [];
    const out: ChallengeToMe[] = [];
    for (const pub of PUBLICATIONS) {
      if (!pub.bylineIds.includes(mine)) continue;
      const head = pub.versions[0];
      for (const c of challengesFor(pub)) if (!c.response && !this.responses.has(c.ref)) out.push({ challenge: c, publication: { ref: head.ref, title: head.title } });
      for (const e of this.extraChallenges) if (e.pubRef === head.ref && !this.responses.has(e.view.ref)) out.push({ challenge: e.view, publication: { ref: head.ref, title: head.title } });
    }
    return out;
  }

  async fileChallenge(input: ChallengeInput): Promise<{ ref: string }> {
    await delay();
    const ref = fakeHash(`challenge:new:${input.quote}:${Date.now()}`);
    const me = this.identity ? IDENTITIES[this.identity.identityId] ?? { displayName: this.identity.displayName, fourWords: this.identity.fourWords, kind: this.identity.kind } : { displayName: "A reader", fourWords: "reader-without-identity", kind: "reader" as const };
    this.extraChallenges.push({
      pubRef: input.publicationRef,
      view: { ref, challenger: { displayName: me.displayName, fourWords: me.fourWords, kind: me.kind }, claimIndex: input.claimIndex, quote: input.quote, basis: input.basis, citationCount: input.citations.length, filedAt: Date.now() },
    });
    return { ref };
  }

  async respond(challengeRef: string, input: ResponseInput): Promise<{ ref: string }> {
    await delay();
    this.responses.set(challengeRef, input);
    return { ref: fakeHash(`response:${challengeRef}`) };
  }

  async forecasts(identityId?: string): Promise<ForecastView[]> {
    await delay();
    return PUBLICATIONS.filter((p) => !identityId || p.forecasts.some((f) => f.authorId === identityId)).flatMap((p) => forecastsFor(p).filter((f) => !identityId || IDENTITIES[identityId].displayName === f.author));
  }

  async outletConsole(): Promise<OutletConsoleView | null> {
    await delay();
    if (!this.identity || this.panicked) return null;
    const outlet = IDENTITIES[ID.eastReview];
    const roster = [ID.anika, ID.dev].map((idn) => {
      const i = IDENTITIES[idn];
      const e = i.chips.find((c) => c.layer === "outlet_endorsement");
      return { identityId: idn, displayName: i.displayName, role: idn === ID.dev ? "editor" : "staff reporter", level: i.chips.length, endorsedAt: e?.issuedAt ?? 0, endorsementRef: e?.recordRef ?? "" };
    });
    const pubs = PUBLICATIONS.filter((p) => p.outlet === "East Review").map((p) => ({ ref: p.versions[0].ref, title: p.versions[0].title, publishedAt: p.versions[0].publishedAt, score: scoreFor(p), kind: p.kind }));
    return {
      identity: identityView(ID.eastReview, true),
      kind: "outlet",
      domain: outlet.domain,
      newsroomKey: fingerprint(ID.eastReview),
      roster,
      endorsementsIssued: this.endorsementsIssued,
      bond: outlet.bond,
      trackRecord: trackRecordFor([ID.anika, ID.dev]),
      publications: pubs,
    };
  }

  async issueEndorsement(input: { subjectId: string; role: string }): Promise<{ ref: string }> {
    await delay();
    const ref = fakeHash(`attestation:new:${input.subjectId}:${Date.now()}`);
    const subject = IDENTITIES[input.subjectId]?.displayName ?? input.subjectId.slice(0, 12);
    this.endorsementsIssued.unshift({ ref, subject, role: input.role, issuedAt: Date.now() });
    return { ref };
  }

  async revokeEndorsement(ref: string, _reason: string): Promise<void> {
    await delay();
    const e = this.endorsementsIssued.find((x) => x.ref === ref);
    if (e) e.revoked = Date.now();
  }

  async listDevices(): Promise<DeviceView[]> {
    await delay();
    return this.devices;
  }

  async revokeDevice(agentId: string): Promise<void> {
    await delay();
    this.devices = this.devices.filter((d) => d.agentId !== agentId);
  }

  async rotateKey(): Promise<IdentityView> {
    await delay();
    if (!this.identity) throw new Error("No identity to rotate.");
    const id = fakeHash(`identity:rotated:${Date.now()}`);
    this.identity = { ...this.identity, fingerprint: fingerprint(id) };
    return this.identity;
  }

  async stageMedia(localId: string, bytes: Uint8Array, name: string, mime: string): Promise<void> {
    await delay();
    this.staged.set(localId, { bytes, name, mime });
  }

  async fileContentClaim(input: ContentClaimInput): Promise<string> {
    await delay();
    if (!input.evidence.trim()) throw new Error("a content claim needs evidence");
    const ref = fakeHash(`claim:${input.blake3}:${input.assertion}:${this.claims.length}`);
    this.claims.push({ ref, input });
    return ref;
  }

  async shareClaimBatch(): Promise<string | null> {
    await delay();
    return this.claims.length ? fakeHash(`batch:${this.claims.map((c) => c.ref).join(",")}`) : null;
  }

  async importClaimBatch(_ref: string): Promise<[number, number]> {
    await delay();
    // Fixture: no network; a batch this browser made is already held.
    return [0, 0];
  }

  async identityLedger(identityId: string): Promise<LedgerView> {
    await delay();
    const who = IDENTITIES[identityId];
    if (!who) throw new Error("unknown identity");
    const events: LedgerEvent[] = [];
    for (const pub of PUBLICATIONS) {
      if (!pub.bylineIds.includes(identityId)) continue;
      for (const v of pub.versions) {
        const reason = v.reason ?? "published";
        events.push({ at: v.publishedAt, kind: reason, ref: v.ref, title: v.title, detail: v.note ? `${reason}: “${v.note}”` : "First version signed." });
      }
      for (const m of pub.media) {
        if (m.referencePair?.state === "withheld") {
          events.push({ at: pub.versions[pub.versions.length - 1].publishedAt, kind: "reference_withheld", ref: pub.versions[pub.versions.length - 1].ref, title: pub.versions[0].title, detail: "The original photo is held back to protect a source. Its fingerprint was published, so it can be matched if it is made public." });
        }
      }
    }
    events.sort((a, b) => b.at - a.at);
    const counts: Record<string, number> = {};
    for (const e of events) counts[e.kind] = (counts[e.kind] ?? 0) + 1;
    return { identityId, displayName: who.displayName, fourWords: who.fourWords, counts, events };
  }

  async witnessPublication(ref: string): Promise<string> {
    await delay();
    if (!findVersion(ref)) throw new Error("unknown ref");
    return fakeHash(`witness:${ref}`);
  }

  async witnessMode(): Promise<boolean> {
    await delay();
    return this.witnessing;
  }

  async setWitnessMode(on: boolean): Promise<void> {
    await delay();
    this.witnessing = on;
  }

  async revocationStatus(): Promise<RevocationStatus> {
    await delay();
    return { stale: false, platform: "web", appleVerificationAvailable: false };
  }

  async bill(id: string): Promise<BillView> {
    await delay();
    if (!isFixtureBill(id)) throw new Error(`${id} is not held on this device; only the sample bill is served in the browser`);
    return FIXTURE_BILL;
  }

  async billVersionDiff(id: string, index: number): Promise<BillVersionDiffView> {
    await delay();
    if (!isFixtureBill(id)) throw new Error(`${id} is not held on this device; only the sample bill is served in the browser`);
    const diff = FIXTURE_BILL_DIFFS[index];
    if (!diff) throw new Error(`version ${index} of ${id} has no earlier text to compare`);
    return diff;
  }

  private civicCheckedOn: string | undefined;

  async civicList(): Promise<CivicListView> {
    await delay();
    return fixtureCivicList(this.civicCheckedOn);
  }

  async civicRefresh(): Promise<CivicRefreshView> {
    await delay();
    this.civicCheckedOn = "2026-11-08";
    return { measures: 0, problems: [] };
  }

  async diagnosticsTail(_lines: number): Promise<string[]> {
    await delay();
    return ["2026-09-05T00:00:00Z INFO daylight_app_lib: fixture backend — no real log file in the browser", "2026-09-05T00:00:00Z INFO daylight_app_core: mesh connected · 6 peers", "2026-09-05T00:00:00Z INFO daylight_app_core: directory sync ok"];
  }
}

function identityView(identityId: string, recovery: boolean): IdentityView {
  const i = IDENTITIES[identityId];
  return { identityId, displayName: i.displayName, kind: i.kind, fourWords: i.fourWords, fingerprint: fingerprint(identityId), issuedAt: ms("2026-02-01T08:00:00Z"), recoveryConfigured: recovery };
}

export const FIXTURE_REFS = { river: RIVER_REF, ruling: RULING_REF };
