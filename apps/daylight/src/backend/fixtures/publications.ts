import type { CitationKind, CitationResolution, EditReason } from "@daylight/ui";
import { fakeHash, ms } from "./ids";
import { ID } from "./identities";
import type { AppleView, MediaView, ReferenceView } from "../Backend";

export interface FixtureVersion {
  ref: string;
  version: number;
  title: string;
  summary?: string;
  body: string;
  publishedAt: number;
  reason?: EditReason;
  note?: string;
  linkIntact: boolean;
}

export interface FixtureMedia {
  ref: string;
  name: string;
  mime: string;
  bytes: number;
  role: "primary" | "supporting" | "archival" | "illustrative";
  caption?: string;
  manifest: "none" | "present" | "verified" | "failed";
  signedBy?: string;
  tier?: MediaView["tier"];
  referencePair?: ReferenceView;
  apple?: AppleView;
}

export interface FixtureCitation {
  claim: string;
  kind: CitationKind;
  resolution: CitationResolution;
  resolved: boolean | null;
  selfCitation: boolean;
}

export interface FixtureChallenge {
  ref: string;
  challengerId: string;
  claimIndex?: number;
  quote: string;
  basis: string;
  citationCount: number;
  filedAt: number;
  response?: { ref: string; authorId: string; respondedAt: number; disposition: { kind: "accepted"; correctionRef: string } | { kind: "disputed"; basis: string; citationCount: number } | { kind: "acknowledged" } };
}

export interface FixtureForecast {
  ref: string;
  authorId: string;
  statement: string;
  resolvesAt: number;
  madeAt: number;
  confidenceBps?: number;
  resolutionSource: string;
  resolution?: { outcome: "true" | "false" | "ambiguous" | "void"; resolvedAt: number; resolverId: string; evidenceCount: number; ref: string };
}

export interface FixturePublication {
  /** Thread id; the current head's ref is `versions[0].ref`. */
  thread: string;
  kind: "article" | "primary_source";
  documentType?: string;
  officialReference?: string;
  kicker?: string;
  authorId: string;
  bylineIds: string[];
  outlet?: string;
  language: string;
  /** Newest first. */
  versions: FixtureVersion[];
  media: FixtureMedia[];
  citations: FixtureCitation[];
  challenges: FixtureChallenge[];
  forecasts: FixtureForecast[];
  /** Named sources with or without a Daylight identity; anonymous sources are simply absent. */
  namedSources: { displayName: string; identityId?: string }[];
  anonymousSources: number;
  /** Content refs and how many resolved (record, media, manifests, archived citations). */
  refs: { total: number; resolved: number };
}

const pref = (label: string) => fakeHash(`publication:${label}`);

// ---------------------------------------------------------------------------
// P2 — a primary source published by an institution
// ---------------------------------------------------------------------------

export const RULING_REF = pref("rci-2026-017-v1");

const RULING_BODY = `The Commission has considered the petition of the Subansiri Boatmen's Association (petition 11 of 2026) concerning the accuracy of the cartographic survey sheet 83E/7, last revised 14 September 2021.

**Order.** The Border Roads Organisation is directed to conduct a fresh survey of the Subansiri reach between the Gerukamukh gauge and the confluence, and to file the revised sheet with this Commission within 120 days of this order.

**Interim finding.** Satellite imagery placed on record by the petitioners (annexures C-1 to C-4) shows a northward displacement of the main channel that the 2021 sheet does not reflect. The Commission makes no finding on the magnitude of the displacement at this stage.

The petition is listed for further hearing on 14 October 2026. The signed original of this order is the document attached to this record.`;

export const RULING: FixturePublication = {
  thread: "rci-2026-017",
  kind: "primary_source",
  documentType: "ruling",
  officialReference: "RCI/2026/017",
  authorId: ID.commission,
  bylineIds: [ID.commission],
  language: "en",
  versions: [
    {
      ref: RULING_REF,
      version: 1,
      title: "Interim order on the Subansiri reach survey petition",
      summary: "Petition 11 of 2026 · order directing a fresh survey of sheet 83E/7 within 120 days.",
      body: RULING_BODY,
      publishedAt: ms("2026-03-12T10:30:00Z"),
      linkIntact: true,
    },
  ],
  media: [
    {
      ref: fakeHash("media:rci-2026-017.pdf"),
      name: "RCI-2026-017-interim-order.pdf",
      mime: "application/pdf",
      bytes: 388_120,
      role: "primary",
      caption: "The signed order, 4 pages.",
      manifest: "none",
    },
  ],
  citations: [],
  challenges: [],
  forecasts: [],
  namedSources: [],
  anonymousSources: 0,
  refs: { total: 2, resolved: 2 },
};

// ---------------------------------------------------------------------------
// P1 — the investigation, three versions (update, then correction)
// ---------------------------------------------------------------------------

const P1_V1 = pref("river-v1");
const P1_V2 = pref("river-v2");
const P1_V3 = pref("river-v3");
export const RIVER_REF = P1_V3;

const P1_BODY_V1 = `The first photograph arrived on a Tuesday in November. It was taken from the deck of a fishing boat by a woman named Bhadra, who had been making the same crossing for twenty-six years and could no longer find the channel. The image was unremarkable: a stretch of brown water, a low bank, a sky going to dusk. What made it useful was the capture signature, and the position that placed it nine hundred metres from where her grandfather had marked the bank with a stone in 1971.

Over the next eight months, forty-one boatmen sent us images from the same stretch of river. Each photograph was signed at the moment of capture by a small camera utility one of them had taught the others to install. Each placed the new bank slightly further north than the last.

A tributary of the Brahmaputra appears to have moved approximately 1.2 kilometres north over a three-year period, according to early satellite analysis.

The state's last published cartographic survey for this region, sheet 83E/7, is dated 14 September 2021. A search of the public registry returns no subsequent revision, despite three flood seasons since.

On a humid morning in February, a boatman named Bipul Das pointed at where the river used to be. "This was all water, two years ago," he said. He has fished this stretch for thirty-one years.

In March, the Riverine Commission of Inquiry took up a petition from the boatmen's association and ordered the Border Roads Organisation to survey the reach again. The order gives the organisation 120 days.

We asked the organisation three times, in writing, when the revised sheet would be published. It has not replied. A former surveyor, who asked not to be named because he still works with the organisation on contract, said the reach had been "on the list" since 2023.`;

const P1_BODY_V2 = P1_BODY_V1.replace(
  "according to early satellite analysis.",
  "according to early satellite analysis of Sentinel-2 scenes obtained through the Copernicus open data programme.",
);

const P1_BODY_V3 = P1_BODY_V2.replace(
  "A tributary of the Brahmaputra appears to have moved approximately 1.2 kilometres north over a three-year period, according to early satellite analysis of Sentinel-2 scenes obtained through the Copernicus open data programme.",
  "A tributary of the Brahmaputra moved 1.4 kilometres north over three years, according to Sentinel-2 scenes obtained through the Copernicus open data programme and re-analysed for this article.",
);

export const RIVER: FixturePublication = {
  thread: "river",
  kind: "article",
  kicker: "Investigation · Environment",
  authorId: ID.anika,
  bylineIds: [ID.anika],
  outlet: "East Review",
  language: "en",
  versions: [
    {
      ref: P1_V3,
      version: 3,
      title: "The river that disappeared from the maps",
      summary: "For three years, a tributary of the Brahmaputra moved north. Government surveys did not record the change. We found the photographs that did.",
      body: P1_BODY_V3,
      publishedAt: ms("2026-04-22T14:22:09Z"),
      reason: "correction",
      note: "Channel-shift figure corrected: 1.4 km, previously 1.2 km. The earlier figure came from a first-pass estimate; the Sentinel-2 re-analysis is now cited.",
      linkIntact: true,
    },
    {
      ref: P1_V2,
      version: 2,
      title: "The river that disappeared from the maps",
      summary: "For three years, a tributary of the Brahmaputra moved north. Government surveys did not record the change. We found the photographs that did.",
      body: P1_BODY_V2,
      publishedAt: ms("2026-04-19T09:08:00Z"),
      reason: "update",
      note: "Added attribution for the satellite source.",
      linkIntact: true,
    },
    {
      ref: P1_V1,
      version: 1,
      title: "The river that disappeared from the maps",
      summary: "For three years, a tributary of the Brahmaputra moved north. Government surveys did not record the change. We found the photographs that did.",
      body: P1_BODY_V1,
      publishedAt: ms("2026-04-17T11:30:00Z"),
      linkIntact: true,
    },
  ],
  media: [
    {
      ref: fakeHash("media:river-bank.jpg"),
      name: "river-bank.jpg",
      mime: "image/jpeg",
      bytes: 2_104_311,
      role: "primary",
      caption: "The north bank at Gerukamukh, February 2026.",
      manifest: "verified",
      signedBy: "signed by the reporter's enrolled device",
      tier: "capture_c2pa",
      referencePair: {
        state: "published",
        ref: fakeHash("media:river-bank.reference.jpg"),
        mime: "image/jpeg",
        bytes: 5_880_102,
        transforms: [
          { type: "crop", region: { x: 240, y: 0, w: 3600, h: 2400 } },
          { type: "resize", width: 1800, height: 1200 },
          { type: "redaction", regions: [{ x: 3100, y: 1650, w: 380, h: 260 }] },
        ],
      },
      apple: {
        state: "unavailable",
        label: "Apple's capture record can be checked only on an Apple device",
        platform: "web",
      },
    },
    { ref: fakeHash("media:boat-deck.jpg"), name: "boat-deck.jpg", mime: "image/jpeg", bytes: 1_902_006, role: "supporting", caption: "Bhadra's crossing, November 2025.", manifest: "verified", signedBy: "signed by a boatman's capture utility; manifest chain verified" },
    { ref: fakeHash("media:sheet-83E7-2021.tif"), name: "sheet-83E7-2021.tif", mime: "image/tiff", bytes: 1_198_440, role: "archival", caption: "Survey sheet 83E/7 as published in 2021.", manifest: "none" },
    { ref: fakeHash("media:overlay.png"), name: "channel-overlay.png", mime: "image/png", bytes: 640_000, role: "illustrative", caption: "Illustration: the 2021 sheet with the 2026 channel drawn over it.", manifest: "none" },
  ],
  citations: [
    {
      claim: "The state's last published cartographic survey for this region, sheet 83E/7, is dated 14 September 2021.",
      kind: "direct_primary",
      resolution: { type: "archived_hash", url: "https://survey.example.gov/sheets/83E7", ref: fakeHash("archive:83E7") },
      resolved: true,
      selfCitation: false,
    },
    {
      claim: "The Riverine Commission of Inquiry ordered the Border Roads Organisation to survey the reach again, within 120 days.",
      kind: "direct_primary",
      resolution: { type: "signed_primary", ref: RULING_REF, publisher: "Riverine Commission of Inquiry", publisherFourWords: "granite-ledger-north-bench", title: "Interim order on the Subansiri reach survey petition" },
      resolved: true,
      selfCitation: false,
    },
    {
      claim: "Forty-one boatmen sent images from the same stretch of river over eight months.",
      kind: "data_source",
      resolution: { type: "asset_hash", ref: fakeHash("asset:boatmen-index.csv"), mime: "text/csv" },
      resolved: true,
      selfCitation: false,
    },
    {
      claim: "A tributary of the Brahmaputra moved 1.4 kilometres north over three years.",
      kind: "data_source",
      resolution: { type: "asset_hash", ref: fakeHash("asset:sentinel2-reanalysis.zip"), mime: "application/zip" },
      resolved: true,
      selfCitation: false,
    },
    {
      claim: "Inland salinity in the same district rose over the same period.",
      kind: "secondary",
      resolution: { type: "signed_publication", ref: pref("salinity-v1"), title: "Inland salinity, mapped", byline: "Anika Sharma" },
      resolved: true,
      selfCitation: true,
    },
  ],
  challenges: [
    {
      ref: fakeHash("challenge:river-1"),
      challengerId: ID.dev,
      claimIndex: 3,
      quote: "moved approximately 1.2 kilometres north over a three-year period",
      basis: "The Sentinel-2 re-analysis the article relies on gives 1.4 km, not 1.2 km. The 1.2 km figure is the first-pass estimate from the November scene alone.",
      citationCount: 1,
      filedAt: ms("2026-04-21T07:10:00Z"),
      response: {
        ref: fakeHash("response:river-1"),
        authorId: ID.anika,
        respondedAt: ms("2026-04-22T14:22:09Z"),
        disposition: { kind: "accepted", correctionRef: P1_V3 },
      },
    },
    {
      ref: fakeHash("challenge:river-2"),
      challengerId: ID.sanjay,
      claimIndex: 1,
      quote: "The order gives the organisation 120 days.",
      basis: "The petitioners' press statement says 90 days. One of the two is wrong.",
      citationCount: 0,
      filedAt: ms("2026-08-30T18:45:00Z"),
    },
  ],
  forecasts: [
    {
      ref: fakeHash("forecast:river-1"),
      authorId: ID.anika,
      statement: "The Border Roads Organisation will publish a revised sheet 83E/7 before 1 July 2026.",
      resolvesAt: ms("2026-07-01T00:00:00Z"),
      madeAt: ms("2026-04-17T11:30:00Z"),
      confidenceBps: 6000,
      resolutionSource: "https://survey.example.gov/sheets/83E7 — the registry's revision list",
      resolution: { outcome: "false", resolvedAt: ms("2026-07-02T09:00:00Z"), resolverId: ID.anika, evidenceCount: 1, ref: fakeHash("resolution:river-1") },
    },
  ],
  namedSources: [{ displayName: "Bipul Das", identityId: ID.bipul }, { displayName: "Bhadra" }],
  anonymousSources: 1,
  refs: { total: 9, resolved: 9 },
};

// ---------------------------------------------------------------------------
// P3 — a second outlet covering the same primary source
// ---------------------------------------------------------------------------

export const BOATMEN_REF = pref("boatmen-v1");

const P3_BODY = `Forty-one boatmen, one channel shift, and a survey sheet that has not changed since 2021. The Ledger has read the interim order of the Riverine Commission of Inquiry and spoken to three members of the Subansiri Boatmen's Association about what a 120-day survey deadline means for the crossing season.

The order directs the Border Roads Organisation to file a revised sheet within 120 days. That window closes in the second week of July, at the height of the monsoon, when survey boats do not go out.

"They will ask for an extension," said one of the association's office-bearers. "They always ask for an extension."

East Review's investigation, published in April, put the northward shift at 1.4 kilometres. The commission's order makes no finding on the magnitude.

The Ledger asked the organisation whether it would seek an extension. A spokesperson said the matter was "under process".`;

export const BOATMEN: FixturePublication = {
  thread: "boatmen",
  kind: "article",
  kicker: "Rivers",
  authorId: ID.lila,
  bylineIds: [ID.lila],
  outlet: "The Ledger",
  language: "en",
  versions: [
    {
      ref: BOATMEN_REF,
      version: 1,
      title: "Forty-one boatmen, one channel shift",
      summary: "What the commission's 120-day survey order means for the Subansiri crossing season.",
      body: P3_BODY,
      publishedAt: ms("2026-05-06T08:15:00Z"),
      linkIntact: true,
    },
  ],
  media: [
    { ref: fakeHash("media:association-office.jpg"), name: "association-office.jpg", mime: "image/jpeg", bytes: 1_450_000, role: "primary", caption: "The association's office at the ghat.", manifest: "present", signedBy: "manifest present; no verifier available to check it" },
  ],
  citations: [
    {
      claim: "The order directs the Border Roads Organisation to file a revised sheet within 120 days.",
      kind: "direct_primary",
      resolution: { type: "signed_primary", ref: RULING_REF, publisher: "Riverine Commission of Inquiry", publisherFourWords: "granite-ledger-north-bench", title: "Interim order on the Subansiri reach survey petition" },
      resolved: true,
      selfCitation: false,
    },
    {
      claim: "East Review's investigation put the northward shift at 1.4 kilometres.",
      kind: "secondary",
      resolution: { type: "signed_publication", ref: RIVER_REF, title: "The river that disappeared from the maps", byline: "Anika Sharma" },
      resolved: true,
      selfCitation: false,
    },
    {
      claim: "A spokesperson said the matter was \"under process\".",
      kind: "quote_attribution",
      resolution: { type: "url_only", url: "https://bro.example.gov/press/2026-05-04" },
      resolved: true,
      selfCitation: false,
    },
  ],
  challenges: [],
  forecasts: [
    {
      ref: fakeHash("forecast:boatmen-1"),
      authorId: ID.lila,
      statement: "The Border Roads Organisation will file for an extension of the 120-day deadline before 10 July 2026.",
      resolvesAt: ms("2026-12-31T00:00:00Z"),
      madeAt: ms("2026-05-06T08:15:00Z"),
      resolutionSource: "The commission's published docket for petition 11 of 2026",
    },
  ],
  namedSources: [],
  anonymousSources: 1,
  refs: { total: 5, resolved: 4 },
};

// ---------------------------------------------------------------------------
// P4 — a fourth item so the feed and filters have something to hide
// ---------------------------------------------------------------------------

export const BRIDGE_REF = pref("bridge-v1");

export const BRIDGE: FixturePublication = {
  thread: "bridge",
  kind: "article",
  kicker: "Infrastructure",
  authorId: ID.dev,
  bylineIds: [ID.dev],
  outlet: "East Review",
  language: "en",
  versions: [
    {
      ref: BRIDGE_REF,
      version: 1,
      title: "A bridge nobody could find the inspection report for",
      summary: "Six years, four agencies, no report.",
      body: `The bridge at Bhagalpura was inspected in 2020. That much every agency agrees on. What none of them can produce is the report.

We filed information requests with four agencies. Two replied that the report was held by another. One replied that it did not exist. One has not replied.

The district engineer said the bridge was "structurally sound as of the last inspection". Asked which inspection, he referred us to the report.`,
      publishedAt: ms("2026-08-28T06:00:00Z"),
      linkIntact: true,
    },
  ],
  media: [],
  citations: [
    {
      claim: "Two agencies replied that the report was held by another.",
      kind: "direct_primary",
      resolution: { type: "url_only", url: "https://rti.example.gov/requests/44120" },
      resolved: true,
      selfCitation: false,
    },
  ],
  challenges: [],
  forecasts: [],
  namedSources: [],
  anonymousSources: 0,
  refs: { total: 1, resolved: 1 },
};

export const PUBLICATIONS: FixturePublication[] = [RIVER, BOATMEN, RULING, BRIDGE];

/** Look up any version ref → its publication and version. */
export function findVersion(ref: string): { pub: FixturePublication; version: FixtureVersion } | undefined {
  for (const pub of PUBLICATIONS) {
    const version = pub.versions.find((v) => v.ref === ref);
    if (version) return { pub, version };
  }
  return undefined;
}
