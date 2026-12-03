import { useCallback, useEffect, useState } from 'react';
import type { AppState, Backend, InviteSummary, SubmitOutcome } from './backend/Backend';
import { copy } from './copy';
import { Compose, type Draft } from './screens/Compose';
import { Done } from './screens/Done';
import { Hiding } from './screens/Hiding';
import { Lock } from './screens/Lock';
import { Open } from './screens/Open';
import { Paste } from './screens/Paste';
import { Protect } from './screens/Protect';
import { Scan } from './screens/Scan';
import { Settings } from './screens/Settings';

type Phase =
  | 'loading'
  | 'lock'
  | 'open'
  | 'scan'
  | 'paste'
  | 'hiding'
  | 'compose'
  | 'done'
  | 'settings'
  | 'protect'
  | 'about';

interface Invite {
  payload: string;
  summary: InviteSummary;
}

const EMPTY_DRAFT: Draft = { text: '', attachments: [] };

const EMPTY_STATE: AppState = { understood: false, locked: false, duressSet: false, queued: 0, online: true };

interface Props {
  backend: Backend;
  /** Fixture builds show "Use the demo invite" on the paste screen. */
  demoPayload?: string | null;
}

/**
 * One screen, one decision. The whole app is this state machine; there is no
 * router, no history, and nothing here survives a reload except what the
 * backend keeps (the sealed queue, the passcodes, the acknowledgement).
 */
export function App({ backend, demoPayload = null }: Props) {
  const [phase, setPhase] = useState<Phase>('loading');
  const [state, setState] = useState<AppState>(EMPTY_STATE);
  const [invite, setInvite] = useState<Invite | null>(null);
  const [draft, setDraft] = useState<Draft>(EMPTY_DRAFT);
  const [outcome, setOutcome] = useState<SubmitOutcome>('sent');
  const [returnTo, setReturnTo] = useState<Phase>('open');
  const [confirmDelete, setConfirmDelete] = useState(false);
  const [footLine, setFootLine] = useState('');

  const refresh = useCallback(async () => {
    const s = await backend.state();
    setState(s);
    return s;
  }, [backend]);

  useEffect(() => {
    let live = true;
    refresh().then((s) => {
      if (live) setPhase(s.locked ? 'lock' : 'open');
    });
    return () => {
      live = false;
    };
  }, [refresh]);

  const go = useCallback(
    (next: Phase) => {
      setConfirmDelete(false);
      setFootLine('');
      setPhase(next);
      void refresh();
    },
    [refresh],
  );

  const acceptInvite = useCallback(
    async (payload: string): Promise<boolean> => {
      try {
        const summary = await backend.parseInvite(payload);
        setInvite({ payload, summary });
        const s = await refresh();
        go(s.understood ? 'compose' : 'hiding');
        return true;
      } catch {
        return false;
      }
    },
    [backend, go, refresh],
  );

  const scan = useCallback(() => backend.scanInvite(), [backend]);

  async function sealDraft(): Promise<string> {
    if (!invite) throw new Error('no invite');
    const env = await backend.seal(invite.payload, draft);
    setDraft(EMPTY_DRAFT); // plaintext leaves the surface here
    return env.id;
  }

  async function send() {
    const id = await sealDraft();
    const r = await backend.submit(id);
    setOutcome(r);
    setInvite(null);
    go('done');
  }

  async function save() {
    await sealDraft();
    setOutcome('queued');
    setInvite(null);
    go('done');
  }

  function discard() {
    setDraft(EMPTY_DRAFT);
    setInvite(null);
    go('open');
  }

  async function wipeEverything() {
    await backend.wipe();
    setDraft(EMPTY_DRAFT);
    setInvite(null);
    setConfirmDelete(false);
    setFootLine(copy.settings.deleted);
    setPhase('open');
    await refresh();
  }

  function openSettings() {
    setReturnTo(phase === 'settings' || phase === 'protect' || phase === 'about' ? 'open' : phase);
    go('settings');
  }

  const showTop = phase !== 'loading' && phase !== 'lock';
  // Flow screens put the exit in the header, always in the same place
  // (contract: "Always exits cleanly"; owner sign-off 2026-11-07, S1a).
  const inFlow = phase === 'scan' || phase === 'paste' || phase === 'hiding' || phase === 'compose';
  const inSettings = phase === 'settings' || phase === 'protect' || phase === 'about';
  const showFoot = showTop;

  let screen: JSX.Element | null = null;
  switch (phase) {
    case 'loading':
      screen = <main className="screen" aria-busy="true" />;
      break;
    case 'lock':
      screen = (
        <Lock
          check={(code) => backend.checkPasscode(code)}
          onOpen={() => {
            setInvite(null);
            setDraft(EMPTY_DRAFT);
            go('open');
          }}
        />
      );
      break;
    case 'open':
      screen = <Open onScan={() => go('scan')} onPaste={() => go('paste')} />;
      break;
    case 'scan':
      screen = <Scan scan={scan} onPayload={acceptInvite} onBack={() => go('open')} onPasteInstead={() => go('paste')} />;
      break;
    case 'paste':
      screen = <Paste demoPayload={demoPayload} onSubmit={acceptInvite} onBack={() => go('open')} />;
      break;
    case 'hiding':
      screen = (
        <Hiding
          mode="acknowledge"
          onDone={async () => {
            await backend.acknowledgeHiding();
            go('compose');
          }}
        />
      );
      break;
    case 'compose':
      screen = invite ? (
        <Compose
          invite={invite.summary}
          draft={draft}
          online={state.online}
          onDraft={setDraft}
          onSend={send}
          onSave={save}
          onDiscard={discard}
        />
      ) : (
        <Open onScan={() => go('scan')} onPaste={() => go('paste')} />
      );
      break;
    case 'done':
      screen = (
        <Done
          outcome={outcome}
          queued={state.queued}
          online={state.online}
          onFlush={async () => {
            const r = await backend.queueFlush();
            await refresh();
            return r;
          }}
          onAnother={() => go('open')}
        />
      );
      break;
    case 'settings':
      screen = (
        <Settings
          onDelete={() => setConfirmDelete(true)}
          onProtect={() => go('protect')}
          onAbout={() => go('about')}
          onBack={() => go(returnTo)}
        />
      );
      break;
    case 'protect':
      screen = (
        <Protect
          state={state}
          onSave={async (p) => {
            await backend.setPasscodes(p);
            await refresh();
          }}
          onBack={() => go('settings')}
        />
      );
      break;
    case 'about':
      screen = <Hiding mode="about" onDone={() => go('settings')} />;
      break;
  }

  return (
    <div className={showTop ? 'app has-top' : 'app'}>
      {showTop ? (
        <header className="top">
          <span className="wordmark">{copy.wordmark}</span>
          {inFlow ? (
            <button type="button" className="top-close" onClick={discard}>
              {copy.settings.close}
            </button>
          ) : inSettings ? null : (
            <button type="button" className="link" onClick={openSettings}>
              {copy.settings.entry}
            </button>
          )}
        </header>
      ) : null}

      {screen}

      {showFoot ? (
        <footer className="foot" aria-label={copy.settings.deleteEverything}>
          {confirmDelete ? (
            <>
              <p className="small muted">{copy.settings.deleteConfirm}</p>
              <button type="button" className="btn" onClick={wipeEverything}>
                {copy.settings.deleteNow}
              </button>
              <button type="button" className="btn btn-quiet" onClick={() => setConfirmDelete(false)}>
                {copy.settings.keep}
              </button>
            </>
          ) : (
            <button type="button" className="btn btn-quiet" onClick={() => setConfirmDelete(true)}>
              {copy.settings.deleteEverything}
            </button>
          )}
          <p className="status small" role="status" aria-live="polite">
            {footLine}
          </p>
        </footer>
      ) : null}
    </div>
  );
}
