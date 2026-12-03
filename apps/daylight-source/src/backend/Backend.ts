/**
 * The seam between the calm surface and the machinery that seals, queues and
 * delivers a submission (`crates/daylight-intake`, behind the Tauri shell).
 *
 * The surface never sees plaintext once it has handed a submission to
 * `seal`. Queue items are opaque: an id and a size, nothing else.
 *
 * Two implementations:
 *  - `TauriBackend` — `invoke`s commands mirrored one-to-one in
 *    `src-tauri/src/commands.rs`.
 *  - `FixtureBackend` — in-memory, used when `window.__TAURI__` is absent
 *    (browser dev, tests). Simulates offline/online.
 */

/** What the surface may know about an invite. Keys stay in the payload. */
export interface InviteSummary {
  /** The reporter's display name or handle, as carried in the invite. */
  recipient: string;
  /**
   * Fingerprint of the reporter's signing key, formatted for reading aloud:
   * four groups of four hex characters, e.g. `4f9c · b21e · 8a30 · ee04`.
   */
  fingerprint: string;
  /** Opaque dead-drop slot identifier (ADR-0009 option c). */
  slot: string;
  /** Optional hint about which store the slot lives in. */
  storeHint?: string;
  /** RFC 3339 time the reporter issued the invite. Displayed, never enforced. */
  issuedAt: string;
}

export interface Attachment {
  name: string;
  mime: string;
  bytes: Uint8Array;
}

export interface Submission {
  text: string;
  attachments: Attachment[];
}

/** Which metadata the stripper removed from one attachment. */
export interface StrippedReport {
  name: string;
  /** Empty when the file type is passed through untouched. */
  removed: Array<'exif' | 'xmp'>;
}

/** A sealed envelope, as the surface may describe it. Never plaintext. */
export interface SealedEnvelope {
  id: string;
  bytes: number;
  stripped: StrippedReport[];
}

export type SubmitOutcome = 'sent' | 'queued';

/** A queued sealed envelope. Only an id and a size. */
export interface QueueItem {
  id: string;
  bytes: number;
}

export interface FlushResult {
  sent: number;
  remaining: number;
}

export interface AppState {
  /** The source has acknowledged "What is hidden, and what is not". */
  understood: boolean;
  /** A passcode is set (the app asks for it on open). */
  locked: boolean;
  /** A second (duress) passcode is set. Never shown at the lock screen. */
  duressSet: boolean;
  /** Number of sealed envelopes waiting. */
  queued: number;
  /** Whether a store is reachable right now. */
  online: boolean;
}

export type PasscodeCheck = 'open' | 'wiped' | 'wrong';

export interface Passcodes {
  /** `null` removes the passcode (and the duress passcode with it). */
  passcode: string | null;
  /** `null` removes only the duress passcode. Requires `passcode`. */
  duress: string | null;
}

export interface Backend {
  state(): Promise<AppState>;
  /** Records that the hiding screen was shown and acknowledged once. */
  acknowledgeHiding(): Promise<void>;

  /** Opens the camera and returns the raw invite payload it read. */
  scanInvite(): Promise<string>;
  /** Decodes and checks a base64url invite payload. Rejects on anything off. */
  parseInvite(payload: string): Promise<InviteSummary>;

  /**
   * Strips metadata, seals the submission to the reporter's identity KEM key
   * and places the sealed envelope in the queue. Plaintext is dropped here.
   */
  seal(invitePayload: string, submission: Submission): Promise<SealedEnvelope>;
  /** Writes one queued envelope to its slot. `queued` if no store is reachable. */
  submit(envelopeId: string): Promise<SubmitOutcome>;

  queueList(): Promise<QueueItem[]>;
  queueFlush(): Promise<FlushResult>;
  /** Removes the queue, the passcodes and the acknowledgement. Everything. */
  wipe(): Promise<void>;

  setPasscodes(passcodes: Passcodes): Promise<void>;
  /**
   * `open` on the passcode; `wiped` on the duress passcode (the app has been
   * emptied and should open as new, saying nothing); `wrong` otherwise.
   */
  checkPasscode(code: string): Promise<PasscodeCheck>;
}
