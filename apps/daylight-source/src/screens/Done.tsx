import { useState } from 'react';
import type { SubmitOutcome } from '../backend/Backend';
import { copy } from '../copy';
import { useSlow } from '../lib/useSlow';

interface Props {
  outcome: SubmitOutcome;
  queued: number;
  online: boolean;
  onFlush: () => Promise<{ sent: number; remaining: number }>;
  onAnother: () => void;
}

/** One line. Queued items are a count only — never a name, never a word of text. */
export function Done({ outcome, queued, online, onFlush, onAnother }: Props) {
  const [busy, setBusy] = useState(false);
  const [line, setLine] = useState('');
  const slow = useSlow(busy);

  async function flush() {
    setBusy(true);
    setLine('');
    try {
      const r = await onFlush();
      setLine(r.sent > 0 ? copy.sent.flushed(r.sent) : copy.sent.stillOffline);
    } finally {
      setBusy(false);
    }
  }

  return (
    <main className="screen" aria-labelledby="done-line">
      <h1 id="done-line">{outcome === 'sent' ? copy.sent.sentLine : copy.sent.queuedLine}</h1>
      {online ? null : <p className="muted">{copy.offline.line}</p>}

      {queued > 0 ? (
        <section className="section">
          <p>{copy.sent.queuedCount(queued)}</p>
          <button type="button" className="btn" disabled={busy} onClick={flush}>
            {copy.sent.sendWhenConnected}
          </button>
        </section>
      ) : null}

      <p className="status" role="status" aria-live="polite">
        {busy && slow ? copy.compose.sending : line}
      </p>

      <div className="stack">
        <button type="button" className="btn btn-quiet" onClick={onAnother}>
          {copy.sent.another}
        </button>
      </div>
    </main>
  );
}
