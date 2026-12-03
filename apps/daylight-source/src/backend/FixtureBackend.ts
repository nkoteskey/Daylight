import type {
  AppState,
  Backend,
  FlushResult,
  InviteSummary,
  Passcodes,
  PasscodeCheck,
  QueueItem,
  SealedEnvelope,
  StrippedReport,
  Submission,
  SubmitOutcome,
} from './Backend';

/**
 * In-memory stand-in for the Tauri shell, used in the browser and in tests.
 *
 * It does not seal anything for real: `seal` drops the plaintext and keeps
 * only a size, which is exactly the shape the surface is allowed to see.
 * The demo invite is a syntactically valid payload with placeholder keys.
 * Its signature is not checked here; that is the intake crate's job.
 *
 * SEAM S-24 (pre-production): fixture stripper and fixture sealing. Production
 * target is `crates/daylight-intake` behind `TauriBackend`. See
 * `docs/ARCHITECTURE.md` §7.
 */

/** The wire shape of an invite, as issued by `daylight-intake`. */
interface InviteWire {
  v: number;
  recipient: string;
  recipient_kem_pk: string;
  recipient_signing_pk: string;
  slot: string;
  store_hint?: string;
  issued_at: string;
}

const DEMO_INVITE: InviteWire = {
  v: 1,
  recipient: 'Anika Sharma',
  recipient_kem_pk: 'demo-ml-kem-768-public-key-not-real',
  recipient_signing_pk: 'demo-ml-dsa-65-public-key-not-real',
  slot: 'demo-slot-0001',
  store_hint: 'devfs',
  issued_at: '2026-09-05T09:00:00Z',
};

export function base64urlEncode(text: string): string {
  const bytes = new TextEncoder().encode(text);
  let bin = '';
  for (const b of bytes) bin += String.fromCharCode(b);
  return btoa(bin).replace(/\+/g, '-').replace(/\//g, '_').replace(/=+$/, '');
}

export function base64urlDecode(payload: string): string {
  const b64 = payload.replace(/-/g, '+').replace(/_/g, '/');
  const padded = b64 + '='.repeat((4 - (b64.length % 4)) % 4);
  const bin = atob(padded);
  const bytes = Uint8Array.from(bin, (c) => c.charCodeAt(0));
  return new TextDecoder().decode(bytes);
}

/** A demo invite payload: base64url of the signed JSON `Invite`. */
export const DEMO_INVITE_PAYLOAD = base64urlEncode(JSON.stringify(DEMO_INVITE));

/**
 * Fixture fingerprint: FNV-1a over the signing key with four seeds, rendered
 * as four hex groups. The real one is BLAKE3 in the intake crate.
 */
export function fixtureFingerprint(signingPk: string): string {
  const groups: string[] = [];
  for (let seed = 0; seed < 4; seed += 1) {
    let h = (0x811c9dc5 ^ (seed * 0x9e3779b1)) >>> 0;
    for (let i = 0; i < signingPk.length; i += 1) {
      h ^= signingPk.charCodeAt(i);
      h = Math.imul(h, 0x01000193) >>> 0;
    }
    groups.push((h & 0xffff).toString(16).padStart(4, '0'));
  }
  return groups.join(' · ');
}

function parseInviteWire(payload: string): InviteWire {
  let json: unknown;
  try {
    json = JSON.parse(base64urlDecode(payload.trim()));
  } catch {
    throw new Error('invite: not base64url JSON');
  }
  if (!json || typeof json !== 'object') throw new Error('invite: not an object');
  const w = json as Record<string, unknown>;
  const str = (k: string): string => {
    const v = w[k];
    if (typeof v !== 'string' || v.length === 0) throw new Error(`invite: missing ${k}`);
    return v;
  };
  if (w.v !== 1) throw new Error('invite: unsupported version');
  const wire: InviteWire = {
    v: 1,
    recipient: str('recipient'),
    recipient_kem_pk: str('recipient_kem_pk'),
    recipient_signing_pk: str('recipient_signing_pk'),
    slot: str('slot'),
    issued_at: str('issued_at'),
  };
  if (typeof w.store_hint === 'string') wire.store_hint = w.store_hint;
  return wire;
}

const IMAGE_MIMES = new Set(['image/jpeg', 'image/png', 'image/tiff', 'image/webp', 'image/heic', 'image/heif']);

function fixtureStrip(submission: Submission): StrippedReport[] {
  return submission.attachments.map((a) => ({
    name: a.name,
    removed: IMAGE_MIMES.has(a.mime) ? ['exif', 'xmp'] : [],
  }));
}

interface QueuedEnvelope {
  id: string;
  bytes: number;
}

export interface FixtureOptions {
  online?: boolean;
  /** Milliseconds `scanInvite` and `submit` take. Tests use 0. */
  latencyMs?: number;
}

export class FixtureBackend implements Backend {
  private online: boolean;
  private readonly latencyMs: number;
  private understood = false;
  private passcode: string | null = null;
  private duress: string | null = null;
  private queue: QueuedEnvelope[] = [];
  private counter = 0;

  constructor(options: FixtureOptions = {}) {
    this.online = options.online ?? true;
    this.latencyMs = options.latencyMs ?? 0;
  }

  /** Fixture-only control: simulate connectivity coming and going. */
  setOnline(online: boolean): void {
    this.online = online;
  }

  isOnline(): boolean {
    return this.online;
  }

  private wait(): Promise<void> {
    return this.latencyMs > 0 ? new Promise((r) => setTimeout(r, this.latencyMs)) : Promise.resolve();
  }

  async state(): Promise<AppState> {
    return {
      understood: this.understood,
      locked: this.passcode !== null,
      duressSet: this.duress !== null,
      queued: this.queue.length,
      online: this.online,
    };
  }

  async acknowledgeHiding(): Promise<void> {
    this.understood = true;
  }

  async scanInvite(): Promise<string> {
    await this.wait();
    return DEMO_INVITE_PAYLOAD;
  }

  async parseInvite(payload: string): Promise<InviteSummary> {
    const w = parseInviteWire(payload);
    const summary: InviteSummary = {
      recipient: w.recipient,
      fingerprint: fixtureFingerprint(w.recipient_signing_pk),
      slot: w.slot,
      issuedAt: w.issued_at,
    };
    if (w.store_hint) summary.storeHint = w.store_hint;
    return summary;
  }

  async seal(invitePayload: string, submission: Submission): Promise<SealedEnvelope> {
    parseInviteWire(invitePayload);
    const stripped = fixtureStrip(submission);
    const bytes =
      new TextEncoder().encode(submission.text).byteLength +
      submission.attachments.reduce((n, a) => n + a.bytes.byteLength, 0) +
      1_184; // ML-KEM-768 ciphertext + tag, roughly
    this.counter += 1;
    const id = `fixture-envelope-${this.counter}`;
    // Plaintext ends here. The fixture keeps only the id and the size.
    this.queue.push({ id, bytes });
    return { id, bytes, stripped };
  }

  async submit(envelopeId: string): Promise<SubmitOutcome> {
    await this.wait();
    if (!this.online) return 'queued';
    const before = this.queue.length;
    this.queue = this.queue.filter((q) => q.id !== envelopeId);
    if (this.queue.length === before) throw new Error('submit: unknown envelope');
    return 'sent';
  }

  async queueList(): Promise<QueueItem[]> {
    return this.queue.map((q) => ({ ...q }));
  }

  async queueFlush(): Promise<FlushResult> {
    await this.wait();
    if (!this.online) return { sent: 0, remaining: this.queue.length };
    const sent = this.queue.length;
    this.queue = [];
    return { sent, remaining: 0 };
  }

  async wipe(): Promise<void> {
    this.queue = [];
    this.passcode = null;
    this.duress = null;
    this.understood = false;
  }

  async setPasscodes(passcodes: Passcodes): Promise<void> {
    if (passcodes.passcode === null) {
      this.passcode = null;
      this.duress = null;
      return;
    }
    if (passcodes.duress !== null && passcodes.duress === passcodes.passcode) {
      throw new Error('passcodes: duress must differ from passcode');
    }
    this.passcode = passcodes.passcode;
    this.duress = passcodes.duress;
  }

  async checkPasscode(code: string): Promise<PasscodeCheck> {
    if (this.duress !== null && code === this.duress) {
      await this.wipe();
      return 'wiped';
    }
    if (this.passcode !== null && code === this.passcode) return 'open';
    return 'wrong';
  }
}
