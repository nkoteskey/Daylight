import type { BillVersionDiffView, BillView, CivicListView } from "../Backend";
import { SAMPLE_MEASURE_ROUTE, legacyBillRoute } from "../../civicRoutes";

/** Whether `id` (a route tail or an old `119-hr-1` id) names the sample bill. */
export function isFixtureBill(id: string): boolean {
  return id === SAMPLE_MEASURE_ROUTE || legacyBillRoute(id) === SAMPLE_MEASURE_ROUTE;
}

/**
 * Example bill for the browser (`FixtureBackend`, seam S-24). Bill
 * metadata, actions and links are public record for H.R. 1 (119th); the
 * district count and ledger row are plainly example data and say so.
 */
export const FIXTURE_BILL: BillView = {
  id: SAMPLE_MEASURE_ROUTE,
  division: "ocd-division/country:us",
  citation: "H.R. 1 (119th)",
  title: "One Big Beautiful Bill Act",
  sponsor: { name: "Rep. Arrington, Jodey C. [R-TX-19]", party: "R", seat: "TX-19", personIds: { bioguide: "A000375" } },
  policyArea: "Economics and Public Finance",
  sourceUrl: "https://www.congress.gov/bill/119th-congress/house-bill/1",
  score: { capture: 20, storage: 20, identity: 10, edits: 0, citations: 12 },
  facts: [
    { pillar: "capture", fact: "2 of 2 text versions captured from the official record with matching hashes." },
    { pillar: "storage", fact: "2 of 2 versions stored through daylight-storage." },
    { pillar: "identity", fact: "Sponsor Rep. Arrington, Jodey C. [R-TX-19] resolves to bioguide A000375; 0 of 1 sponsors linked to FEC records." },
    { pillar: "edits", fact: "0 of 2 versions carry a valid publisher signature; every change between drafts is a public diff." },
    { pillar: "citations", fact: "3 primary sources linked; no breakdown yet." },
  ],
  versions: [
    { label: "Reported in House", code: "rh", date: "2025-05-20", textHash: "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855", sourceUrl: "https://www.congress.gov/119/bills/hr1/BILLS-119hr1rh.htm", stored: true, signed: false, officialSigner: "U.S. Government Publishing Office", officialSignedOn: "2025-05-21", officialPdfUrl: "https://www.govinfo.gov/content/pkg/BILLS-119hr1rh/pdf/BILLS-119hr1rh.pdf" },
    { label: "Engrossed in House", code: "eh", date: "2025-05-22", textHash: "9f86d081884c7d659a2feaa0c55ad015a3bf4f1b2b0b822cd15d6c15b0f00a08", sourceUrl: "https://www.congress.gov/119/bills/hr1/BILLS-119hr1eh.htm", stored: true, signed: false, linesAdded: 1, linesRemoved: 0, hunks: 1 },
  ],
  actions: [
    { date: "2025-05-20", kind: "introduced", text: "Introduced in House", sourceUrl: "https://www.congress.gov/bill/119th-congress/house-bill/1/all-actions" },
    { date: "2025-05-20", kind: "reported_by_committee", text: "Reported by the Committee on Budget. H. Rept. 119-106.", committee: "House Committee on the Budget", sourceUrl: "https://www.congress.gov/bill/119th-congress/house-bill/1/all-actions" },
    { date: "2025-05-22", kind: "passed_chamber", text: "On passage Passed by the Yeas and Nays: 215 - 214, 1 Present (Roll no. 145).", sourceUrl: "https://clerk.house.gov/evs/2025/roll145.xml" },
    { date: "2025-07-01", kind: "passed_chamber", text: "Passed Senate with an amendment by Yea-Nay Vote. 51 - 50. Record Vote Number: 376.", sourceUrl: "https://www.senate.gov/legislative/LIS/roll_call_votes/vote1191/vote_119_1_00376.htm" },
    { date: "2025-07-03", kind: "passed_chamber", text: "On motion that the House agree to the Senate amendment Agreed to by recorded vote: 218 - 214 (Roll no. 190).", sourceUrl: "https://clerk.house.gov/evs/2025/roll190.xml" },
    { date: "2025-07-04", kind: "became_law", text: "Became Public Law No: 119-21.", sourceUrl: "https://www.congress.gov/bill/119th-congress/house-bill/1/all-actions" },
  ],
  alerts: [
    { kind: "introduced", headline: "Introduced in House", occurredOn: "2025-05-20", sourceUrl: "https://www.congress.gov/bill/119th-congress/house-bill/1/all-actions", early: true },
    { kind: "reported_by_committee", headline: "Reported by the Committee on Budget. H. Rept. 119-106.", occurredOn: "2025-05-20", sourceUrl: "https://www.congress.gov/bill/119th-congress/house-bill/1/all-actions", early: false },
    { kind: "text_changed", headline: "New text: “Engrossed in House”. 1 line added, 0 removed.", occurredOn: "2025-05-22", sourceUrl: "https://www.congress.gov/119/bills/hr1/BILLS-119hr1eh.htm", early: true },
    { kind: "passed_chamber", headline: "On passage Passed by the Yeas and Nays: 215 - 214, 1 Present (Roll no. 145).", occurredOn: "2025-05-22", sourceUrl: "https://clerk.house.gov/evs/2025/roll145.xml", early: false },
    { kind: "became_law", headline: "Became Public Law No: 119-21.", occurredOn: "2025-07-04", sourceUrl: "https://www.congress.gov/bill/119th-congress/house-bill/1/all-actions", early: false },
  ],
  counts: [
    { district: "TX-19", headline: "4,200 verified constituents in TX-19: 1,100 support, 3,100 oppose.", support: 1100, oppose: 3100, pledgedSupport: 300, pledgedOppose: 900, verifiedTotal: 4200, rejectedTotal: 57, signingPath: "fixture" },
  ],
  ledger: [
    {
      who: "Rep. Sample Member [SAMPLE-ZZ-00]",
      text: "I will vote no on H.R. 1 in its current form.",
      madeOn: "2025-05-01",
      sourceUrl: "https://example.invalid/sample-transcript",
      vote: { position: "yea", votedOn: "2025-07-03", question: "On Motion to Concur in the Senate Amendment", rollCallUrl: "https://example.invalid/sample-roll-call" },
      matched: false,
    },
  ],
  primarySources: [
    { kind: "committee_report", title: "H. Rept. 119-106", url: "https://www.congress.gov/congressional-report/119th-congress/house-report/106" },
    { kind: "roll_call_vote", title: "House Roll Call 145 (On Passage)", url: "https://clerk.house.gov/evs/2025/roll145.xml" },
    { kind: "roll_call_vote", title: "House Roll Call 190 (Agree to Senate Amendment)", url: "https://clerk.house.gov/evs/2025/roll190.xml" },
  ],
  notes: [
    "Example data (fixture backend). Bill metadata, actions and links are public record; the district count and the ledger row are illustrative.",
    "The ledger row uses a fictional member so no real person is shown saying words they did not say.",
  ],
};

/**
 * What changed between each version and the one before it, keyed by the
 * version's index in `FIXTURE_BILL.versions`. Mirrors the core's sample:
 * the texts are placeholders, so the one change is the added heading.
 */
export const FIXTURE_BILL_DIFFS: Record<number, BillVersionDiffView> = {
  1: {
    fromLabel: FIXTURE_BILL.versions[0].label,
    fromHash: FIXTURE_BILL.versions[0].textHash,
    toLabel: FIXTURE_BILL.versions[1].label,
    toHash: FIXTURE_BILL.versions[1].textHash,
    linesAdded: 1,
    linesRemoved: 0,
    hunks: [{ oldStart: 3, newStart: 3, removed: [], added: ["SEC. 2. TABLE OF CONTENTS."], section: "SEC. 2. TABLE OF CONTENTS." }],
  },
};

/**
 * Example Civic list for the browser (`FixtureBackend`, seam S-24): one
 * row for the sample bill.
 */
export function fixtureCivicList(checkedOn?: string): CivicListView {
  return {
    rows: [
      {
        route: SAMPLE_MEASURE_ROUTE,
        division: FIXTURE_BILL.division,
        citation: FIXTURE_BILL.citation,
        title: FIXTURE_BILL.title,
        latestActionDate: "2025-07-04",
        latestActionText: "Became Public Law No: 119-21.",
        sourceUrl: FIXTURE_BILL.sourceUrl,
        fetchedOn: "2025-07-05",
      },
    ],
    alerts: [
      {
        route: SAMPLE_MEASURE_ROUTE,
        citation: FIXTURE_BILL.citation,
        kind: "became_law",
        line: "Became Public Law No: 119-21.",
        occurredOn: "2025-07-04",
        sourceUrl: "https://www.congress.gov/bill/119th-congress/house-bill/1/all-actions",
        early: false,
      },
    ],
    checkedOn,
    source: "govinfo.gov",
    sampleRoute: SAMPLE_MEASURE_ROUTE,
  };
}
