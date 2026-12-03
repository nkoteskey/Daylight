import type { AttestationChipData, BondChipData, BylineStack, IdentityKind } from "@daylight/ui";
import { fakeHash, fingerprint, ms } from "./ids";

export interface FixtureIdentity {
  id: string;
  displayName: string;
  kind: IdentityKind;
  fourWords: string;
  domain?: string;
  outlet?: string;
  chips: AttestationChipData[];
  machineAttestations: AttestationChipData[];
  bond?: BondChipData;
  /** Layer strengths after decay, index 0..4, for the score. */
  layers: { layer: number; strength: number }[];
  wallet?: string;
}

const id = (label: string) => fakeHash(`identity:${label}`);
const rec = (label: string) => fakeHash(`attestation:${label}`);

export const ID = {
  anika: id("anika-sharma"),
  eastReview: id("east-review"),
  lila: id("lila-otieno"),
  ledger: id("the-ledger"),
  commission: id("riverine-commission"),
  wjf: id("working-journalists-federation"),
  verifier: id("mesh-verifier"),
  dev: id("dev-reyes"),
  marta: id("marta-kowalski"),
  sanjay: id("sanjay-iyer"),
  bipul: id("bipul-das"),
} as const;

export const IDENTITIES: Record<string, FixtureIdentity> = {
  [ID.anika]: {
    id: ID.anika,
    displayName: "Anika Sharma",
    kind: "reporter",
    fourWords: "silver-dawn-pinion-lark",
    domain: "anikasharma.press",
    outlet: "East Review",
    wallet: "0x7c81…c41e",
    chips: [
      { layer: "domain_verified", label: "anikasharma.press", recordRef: rec("anika-domain"), issuedAt: ms("2026-02-04T09:12:00Z"), strength: 1.0, detail: "Signing key published at /.well-known/daylight; re-checked on every render." },
      { layer: "cross_platform_link", label: "3 platforms", recordRef: rec("anika-xplat"), issuedAt: ms("2026-02-09T15:40:00Z"), strength: 0.9, detail: "Mastodon, ORCID, GitHub each published a counter-attestation. Last re-checked 14 days ago." },
      { layer: "press_credential", label: "Working Journalists' Federation", issuer: "Working Journalists' Federation", recordRef: rec("anika-press"), issuedAt: ms("2026-02-14T11:00:00Z"), expiresAt: ms("2027-12-31T00:00:00Z"), strength: 0.85, detail: "Countersigned press card. Decays linearly to expiry." },
      { layer: "outlet_endorsement", label: "East Review", issuer: "East Review", recordRef: rec("anika-outlet"), issuedAt: ms("2026-04-29T10:05:00Z"), strength: 0.7, detail: "Endorsed as staff reporter. Revocable by the outlet; revocations are public." },
    ],
    machineAttestations: [
      {
        layer: "cross_platform_link",
        label: "capture file is intact",
        issuer: "mesh-verifier.example",
        recordRef: rec("anika-machine-c2pa"),
        issuedAt: ms("2026-04-22T14:30:00Z"),
        machine: true,
        detail: "An agent on the mesh re-ran the C2PA check on this byline's latest media and signed what it found. Machine attestations never touch the Score (ADR-0007).",
      },
    ],
    layers: [
      { layer: 0, strength: 1.0 },
      { layer: 1, strength: 0.9 },
      { layer: 2, strength: 0.85 },
      { layer: 3, strength: 0.7 },
    ],
  },
  [ID.eastReview]: {
    id: ID.eastReview,
    displayName: "East Review",
    kind: "outlet",
    fourWords: "harbor-quill-stone-meridian",
    domain: "eastreview.press",
    chips: [
      { layer: "domain_verified", label: "eastreview.press", recordRef: rec("er-domain"), issuedAt: ms("2025-11-02T08:00:00Z"), strength: 1.0 },
      { layer: "peer_endorsement", label: "4 press-freedom organisations", recordRef: rec("er-peers"), issuedAt: ms("2026-01-12T08:00:00Z"), strength: 0.8 },
    ],
    machineAttestations: [],
    bond: {
      amountMinor: 5_000_000_000,
      asset: "USDC",
      lockedUntil: ms("2027-03-01T00:00:00Z"),
      status: "never_slashed",
      recordRef: fakeHash("bond:east-review"),
    },
    layers: [
      { layer: 0, strength: 1.0 },
      { layer: 4, strength: 0.8 },
    ],
  },
  [ID.lila]: {
    id: ID.lila,
    displayName: "Lila Otieno",
    kind: "reporter",
    fourWords: "fold-sparrow-ember-tide",
    domain: "lilaotieno.press",
    outlet: "The Ledger",
    wallet: "0x91ab…33f0",
    chips: [
      { layer: "domain_verified", label: "lilaotieno.press", recordRef: rec("lila-domain"), issuedAt: ms("2026-03-11T09:00:00Z"), strength: 1.0 },
      { layer: "peer_endorsement", label: "3 peers", recordRef: rec("lila-peers"), issuedAt: ms("2026-05-02T09:00:00Z"), strength: 0.6, detail: "Three reporters with active credentials co-endorsed. Weight bounded by each endorser's own stack (EigenTrust)." },
    ],
    machineAttestations: [],
    layers: [
      { layer: 0, strength: 1.0 },
      { layer: 4, strength: 0.6 },
    ],
  },
  [ID.ledger]: {
    id: ID.ledger,
    displayName: "The Ledger",
    kind: "outlet",
    fourWords: "copper-bell-ninth-harbor",
    domain: "theledger.press",
    chips: [{ layer: "domain_verified", label: "theledger.press", recordRef: rec("ledger-domain"), issuedAt: ms("2026-01-20T08:00:00Z"), strength: 1.0 }],
    machineAttestations: [],
    layers: [{ layer: 0, strength: 1.0 }],
  },
  [ID.commission]: {
    id: ID.commission,
    displayName: "Riverine Commission of Inquiry",
    kind: "institution",
    fourWords: "granite-ledger-north-bench",
    domain: "riverinecommission.example",
    chips: [{ layer: "domain_verified", label: "riverinecommission.example", recordRef: rec("rci-domain"), issuedAt: ms("2026-01-08T08:00:00Z"), strength: 1.0, detail: "Institutional key published at /.well-known/daylight on the commission's domain." }],
    machineAttestations: [],
    layers: [{ layer: 0, strength: 1.0 }],
  },
  [ID.wjf]: {
    id: ID.wjf,
    displayName: "Working Journalists' Federation",
    kind: "credential_issuer",
    fourWords: "ivory-signal-march-plain",
    domain: "wjf.example",
    chips: [{ layer: "domain_verified", label: "wjf.example", recordRef: rec("wjf-domain"), issuedAt: ms("2025-10-01T08:00:00Z"), strength: 1.0 }],
    machineAttestations: [],
    layers: [{ layer: 0, strength: 1.0 }],
  },
  [ID.verifier]: {
    id: ID.verifier,
    displayName: "mesh-verifier.example",
    kind: "institution",
    fourWords: "quiet-lantern-oak-basin",
    domain: "mesh-verifier.example",
    chips: [{ layer: "domain_verified", label: "mesh-verifier.example", recordRef: rec("verifier-domain"), issuedAt: ms("2026-03-01T08:00:00Z"), strength: 1.0, detail: "Operator of a verifier agent. Public model card at the domain." }],
    machineAttestations: [],
    layers: [{ layer: 0, strength: 1.0 }],
  },
  [ID.dev]: {
    id: ID.dev,
    displayName: "Dev Reyes",
    kind: "reporter",
    fourWords: "amber-cast-hollow-reed",
    outlet: "East Review",
    wallet: "0x44c0…9a1d",
    chips: [
      { layer: "domain_verified", label: "devreyes.press", recordRef: rec("dev-domain"), issuedAt: ms("2026-02-20T08:00:00Z"), strength: 1.0 },
      { layer: "outlet_endorsement", label: "East Review", issuer: "East Review", recordRef: rec("dev-outlet"), issuedAt: ms("2026-03-02T08:00:00Z"), strength: 0.7 },
    ],
    machineAttestations: [],
    layers: [
      { layer: 0, strength: 1.0 },
      { layer: 3, strength: 0.7 },
    ],
  },
  [ID.marta]: {
    id: ID.marta,
    displayName: "Marta Kowalski",
    kind: "reporter",
    fourWords: "linen-arrow-dusk-canal",
    chips: [{ layer: "domain_verified", label: "martakowalski.press", recordRef: rec("marta-domain"), issuedAt: ms("2026-06-14T08:00:00Z"), strength: 1.0 }],
    machineAttestations: [],
    layers: [{ layer: 0, strength: 1.0 }],
  },
  [ID.sanjay]: {
    id: ID.sanjay,
    displayName: "Sanjay Iyer",
    kind: "reader",
    fourWords: "pebble-flute-winter-cove",
    chips: [],
    machineAttestations: [],
    layers: [],
  },
  [ID.bipul]: {
    id: ID.bipul,
    displayName: "Bipul Das",
    kind: "source",
    fourWords: "reed-current-first-lamp",
    chips: [],
    machineAttestations: [],
    layers: [],
  },
};

export function stackFor(identityId: string): BylineStack {
  const i = IDENTITIES[identityId];
  if (!i) throw new Error(`unknown fixture identity ${identityId}`);
  return {
    identityId: i.id,
    displayName: i.displayName,
    kind: i.kind,
    fourWords: i.fourWords,
    fingerprint: fingerprint(i.id),
    level: i.chips.length,
    chips: i.chips,
    machineAttestations: i.machineAttestations,
    bond: i.bond,
    outlet: i.outlet,
  };
}
