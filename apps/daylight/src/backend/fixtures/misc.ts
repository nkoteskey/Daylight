import type { AttestationLadder, ChannelMessage, ChannelSummary, DeviceView, EndorsementRequest } from "../Backend";
import { fakeHash, fingerprint, ms } from "./ids";
import { ID } from "./identities";

export const DEVICES: DeviceView[] = [
  { agentId: fakeHash("agent:laptop"), label: "Laptop · Anika", role: "primary", fingerprint: fingerprint(fakeHash("agent:laptop")), enrolledAt: ms("2026-02-01T08:00:00Z"), lastSeen: Date.now(), thisDevice: true },
  { agentId: fakeHash("agent:phone"), label: "Phone · Anika", role: "secondary", fingerprint: fingerprint(fakeHash("agent:phone")), enrolledAt: ms("2026-02-03T08:00:00Z"), lastSeen: ms("2026-09-05T06:12:00Z"), thisDevice: false },
  { agentId: fakeHash("agent:offline"), label: "Air-gapped recovery device", role: "offline", fingerprint: fingerprint(fakeHash("agent:offline")), enrolledAt: ms("2026-02-10T08:00:00Z"), lastSeen: ms("2026-08-14T10:00:00Z"), thisDevice: false },
];

export const CHANNELS: ChannelSummary[] = [
  { id: "ch-1", handle: "bright-stone-maple-arc", subject: "Contractor observation logs · Maharashtra project", state: "new", lastAt: ms("2026-09-05T05:40:00Z"), unread: 1, transport: "dead_drop" },
  { id: "ch-2", handle: "tide-marker-fold-sparrow", subject: "Port audit · original PDF", state: "open", lastAt: ms("2026-09-04T22:10:00Z"), unread: 1, transport: "continuation" },
  { id: "ch-3", handle: "fold-sparrow-ember-gate", subject: "Court filing · docket date", state: "open", lastAt: ms("2026-09-04T18:00:00Z"), unread: 0, transport: "continuation" },
  { id: "ch-4", handle: "maple-river-oak-lantern", subject: "Inspection report", state: "closed", lastAt: ms("2026-09-02T09:00:00Z"), unread: 0, transport: "continuation" },
  { id: "ch-5", handle: "amber-cast-river-cove", subject: "Withdrawn", state: "burned", lastAt: ms("2026-08-24T12:00:00Z"), unread: 0, transport: "continuation" },
];

export const MESSAGES: Record<string, ChannelMessage[]> = {
  "ch-1": [
    {
      id: "m-1",
      from: "source",
      at: ms("2026-09-05T05:40:00Z"),
      text: "I have observation logs from a contractor on the Maharashtra project. Nine months, daily. I can send the originals if you can hold them safely.",
      attachments: [{ name: "logs-sample.pdf", mime: "application/pdf", bytes: 214_000, ref: fakeHash("att:logs-sample"), manifest: "none" }],
    },
  ],
  "ch-2": [
    { id: "m-2", from: "source", at: ms("2026-09-02T14:00:00Z"), text: "I can send the original PDF if it would help. It has the metadata you asked about.", attachments: [] },
    { id: "m-3", from: "reporter", at: ms("2026-09-02T16:30:00Z"), text: "Yes — the original, please. Do not open it in any viewer that syncs to a cloud account first.", attachments: [] },
    {
      id: "m-4",
      from: "source",
      at: ms("2026-09-04T22:10:00Z"),
      text: "Attached.",
      attachments: [{ name: "port-audit-2025.pdf", mime: "application/pdf", bytes: 3_120_000, ref: fakeHash("att:port-audit"), manifest: "none" }],
    },
  ],
  "ch-3": [
    { id: "m-5", from: "reporter", at: ms("2026-09-04T12:00:00Z"), text: "Does the sealed order match what you saw?", attachments: [] },
    { id: "m-6", from: "source", at: ms("2026-09-04T18:00:00Z"), text: "Yes, that matches what was sealed. The hearing date in the docket is wrong.", attachments: [] },
  ],
  "ch-4": [{ id: "m-7", from: "source", at: ms("2026-09-02T09:00:00Z"), text: "Closing the channel — story published. Thank you for your care.", attachments: [] }],
  "ch-5": [],
};

export const TRANSPORT_NOTE_DEAD_DROP =
  "One-way drop: the source locked this to your key and saved it straight to storage with a one-time pass. Nothing stays on their device, and they never connected to yours. The storage computers did see their IP address. Daylight can't hide that yet, so it tells you.";
export const TRANSPORT_NOTE_CONTINUATION =
  "Two-way channel: encrypted direct messages through a throwaway network identity the source chose to keep. Computers that pass the messages along can see that someone wrote to you and when, never what was said. Burning deletes the channel from your devices and cuts it off.";

export function ladderFor(level: number): AttestationLadder {
  const rungs: AttestationLadder["rungs"] = [
    {
      layer: "domain_verified",
      index: 0,
      status: "complete",
      what: "You proved control of anikasharma.press by publishing a signing key at /.well-known/daylight.",
      detail: "anikasharma.press",
      at: ms("2026-02-04T09:12:00Z"),
      recordRef: fakeHash("attestation:anika-domain"),
    },
    {
      layer: "cross_platform_link",
      index: 1,
      status: "complete",
      what: "Three external profiles signed a counter-attestation: Mastodon, ORCID, and a bylined GitHub.",
      detail: "3 / 3 platforms · last re-checked 14 days ago",
      at: ms("2026-02-09T15:40:00Z"),
      recordRef: fakeHash("attestation:anika-xplat"),
    },
    {
      layer: "press_credential",
      index: 2,
      status: "complete",
      what: "The Working Journalists' Federation countersigned your press card.",
      detail: "countersignature · valid through 2027-12-31",
      at: ms("2026-02-14T11:00:00Z"),
      recordRef: fakeHash("attestation:anika-press"),
    },
    {
      layer: "outlet_endorsement",
      index: 3,
      status: "complete",
      what: "East Review endorsed you as a staff reporter.",
      detail: "endorsement record public on storage · revocable by the outlet",
      at: ms("2026-04-29T10:05:00Z"),
      recordRef: fakeHash("attestation:anika-outlet"),
    },
    {
      layer: "peer_endorsement",
      index: 4,
      status: "current",
      what: "Three Daylight reporters with active credentials can co-endorse you. Peers with overlapping beats are suggested; you choose whom to ask.",
      detail: "1 of 3 signed · requests open to D. Reyes and L. Otieno",
    },
  ];
  return { rungs, level };
}

export const ENDORSEMENT_REQUESTS: EndorsementRequest[] = [
  {
    id: "req-1",
    from: { identityId: ID.marta, displayName: "Marta Kowalski", fourWords: "linen-arrow-dusk-canal", level: 1, layers: ["domain_verified"] },
    layer: "peer_endorsement",
    beat: "rivers and infrastructure",
    receivedAt: ms("2026-09-03T11:20:00Z"),
  },
];
