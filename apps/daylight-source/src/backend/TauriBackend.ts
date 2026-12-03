import type {
  AppState,
  Backend,
  FlushResult,
  InviteSummary,
  Passcodes,
  PasscodeCheck,
  QueueItem,
  SealedEnvelope,
  Submission,
  SubmitOutcome,
} from './Backend';

/**
 * Command names are mirrored one-to-one in `src-tauri/src/commands.rs`.
 * Payload fields are camelCase on both sides (`#[serde(rename_all = "camelCase")]`).
 *
 * We call `window.__TAURI__.core.invoke` (exposed by `withGlobalTauri: true` in
 * `tauri.conf.json`) rather than depending on `@tauri-apps/api`, to keep the
 * dependency surface of this app at React alone.
 */
export const TAURI_COMMANDS = {
  state: 'app_state',
  acknowledgeHiding: 'acknowledge_hiding',
  scanInvite: 'scan_invite',
  parseInvite: 'parse_invite',
  seal: 'seal_submission',
  submit: 'submit_envelope',
  queueList: 'queue_list',
  queueFlush: 'queue_flush',
  wipe: 'wipe_everything',
  setPasscodes: 'set_passcodes',
  checkPasscode: 'check_passcode',
} as const;

type Invoke = <T>(cmd: string, args?: Record<string, unknown>) => Promise<T>;

interface TauriGlobal {
  core: { invoke: Invoke };
}

declare global {
  interface Window {
    __TAURI__?: TauriGlobal;
  }
}

export function hasTauri(): boolean {
  return typeof window !== 'undefined' && typeof window.__TAURI__?.core?.invoke === 'function';
}

export class TauriBackend implements Backend {
  private readonly invoke: Invoke;

  constructor(invoke: Invoke = (cmd, args) => window.__TAURI__!.core.invoke(cmd, args)) {
    this.invoke = invoke;
  }

  state(): Promise<AppState> {
    return this.invoke<AppState>(TAURI_COMMANDS.state);
  }

  acknowledgeHiding(): Promise<void> {
    return this.invoke<void>(TAURI_COMMANDS.acknowledgeHiding);
  }

  scanInvite(): Promise<string> {
    return this.invoke<string>(TAURI_COMMANDS.scanInvite);
  }

  parseInvite(payload: string): Promise<InviteSummary> {
    return this.invoke<InviteSummary>(TAURI_COMMANDS.parseInvite, { payload });
  }

  seal(invitePayload: string, submission: Submission): Promise<SealedEnvelope> {
    // Bytes cross the IPC as plain arrays; the Rust side takes `Vec<u8>`.
    const wire = {
      text: submission.text,
      attachments: submission.attachments.map((a) => ({
        name: a.name,
        mime: a.mime,
        bytes: Array.from(a.bytes),
      })),
    };
    return this.invoke<SealedEnvelope>(TAURI_COMMANDS.seal, { invitePayload, submission: wire });
  }

  submit(envelopeId: string): Promise<SubmitOutcome> {
    return this.invoke<SubmitOutcome>(TAURI_COMMANDS.submit, { envelopeId });
  }

  queueList(): Promise<QueueItem[]> {
    return this.invoke<QueueItem[]>(TAURI_COMMANDS.queueList);
  }

  queueFlush(): Promise<FlushResult> {
    return this.invoke<FlushResult>(TAURI_COMMANDS.queueFlush);
  }

  wipe(): Promise<void> {
    return this.invoke<void>(TAURI_COMMANDS.wipe);
  }

  setPasscodes(passcodes: Passcodes): Promise<void> {
    return this.invoke<void>(TAURI_COMMANDS.setPasscodes, { passcodes });
  }

  checkPasscode(code: string): Promise<PasscodeCheck> {
    return this.invoke<PasscodeCheck>(TAURI_COMMANDS.checkPasscode, { code });
  }
}
