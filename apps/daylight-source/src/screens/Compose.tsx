import { useEffect, useId, useRef, useState } from 'react';
import type { Attachment, InviteSummary } from '../backend/Backend';
import { copy } from '../copy';
import { formatBytes, readAttachment } from '../lib/readFile';
import { useSlow } from '../lib/useSlow';

export interface Draft {
  text: string;
  attachments: Attachment[];
}

interface Props {
  invite: InviteSummary;
  draft: Draft;
  online: boolean;
  onDraft: (draft: Draft) => void;
  onSend: () => Promise<void>;
  onSave: () => Promise<void>;
  onDiscard: () => void;
}

export function Compose({ invite, draft, online, onDraft, onSend, onSave, onDiscard }: Props) {
  const [busy, setBusy] = useState<null | 'send' | 'save'>(null);
  const [note, setNote] = useState('');
  const slow = useSlow(busy !== null);
  const fileInput = useRef<HTMLInputElement>(null);
  const messageId = useId();

  const empty = draft.text.trim().length === 0 && draft.attachments.length === 0;

  // The "write something first" note answers one press of Send; it goes as
  // soon as there is something to send.
  useEffect(() => {
    if (!empty) setNote('');
  }, [empty]);

  async function pick(files: FileList | null) {
    if (!files || files.length === 0) return;
    const read = await Promise.all(Array.from(files).map(readAttachment));
    onDraft({ ...draft, attachments: [...draft.attachments, ...read] });
    if (fileInput.current) fileInput.current.value = '';
  }

  function removeAt(i: number) {
    onDraft({ ...draft, attachments: draft.attachments.filter((_, j) => j !== i) });
  }

  async function run(kind: 'send' | 'save', action: () => Promise<void>) {
    if (empty) {
      setNote(copy.compose.empty);
      return;
    }
    setNote('');
    setBusy(kind);
    try {
      await action();
    } finally {
      setBusy(null);
    }
  }

  const statusText = busy && slow ? (busy === 'send' ? copy.compose.sending : copy.compose.sealing) : note;
  const [firstName] = invite.recipient.split(' ');

  return (
    <main className="screen" aria-labelledby="compose-heading">
      <h1 id="compose-heading">{copy.compose.heading}</h1>
      <p className="muted italic">{copy.compose.subtext}</p>
      {online ? null : <p className="muted">{copy.offline.line}</p>}

      <section className="section" aria-label={copy.compose.recipientLabel}>
        <div className="kicker">{copy.compose.recipientLabel}</div>
        <p>{invite.recipient}</p>
        <p className="mono fingerprint" aria-label={`${copy.compose.fingerprintLabel} ${invite.fingerprint}`}>
          <span className="fingerprint-label">{copy.compose.fingerprintLabel}</span>{' '}
          <span className="fingerprint-groups">{invite.fingerprint}</span>
        </p>
        <p className="small muted">{copy.compose.fingerprintHelp}</p>
      </section>

      <section className="section" aria-label={copy.compose.channelLabel}>
        <div className="kicker">{copy.compose.channelLabel}</div>
        <div className="channel-rows">
          <div>{copy.compose.channelEncryption}</div>
          <div>{copy.compose.channelDelivery}</div>
        </div>
      </section>

      <section className="section">
        <label className="field" htmlFor={messageId}>
          <span className="field-name">{copy.compose.messageLabel}</span>
        </label>
        <textarea
          id={messageId}
          value={draft.text}
          placeholder={copy.compose.messagePlaceholder}
          onChange={(e) => onDraft({ ...draft, text: e.target.value })}
          autoComplete="off"
        />
      </section>

      <section className="section" aria-label={copy.compose.evidenceLabel}>
        <div className="kicker">{copy.compose.evidenceLabel}</div>
        <div className="drop">
          <p>{copy.compose.evidencePrompt}</p>
          <p className="small faint italic">{copy.compose.evidenceNote}</p>
          <input
            ref={fileInput}
            id="evidence-files"
            type="file"
            multiple
            aria-label={copy.compose.attach}
            onChange={(e) => pick(e.target.files)}
          />
          <button type="button" className="btn" onClick={() => fileInput.current?.click()}>
            {copy.compose.attach}
          </button>
        </div>
        <p className="small muted">
          {copy.compose.stripping} {copy.compose.strippingScope}
        </p>
        {draft.attachments.length > 0 ? (
          <>
            <p className="small muted">{copy.compose.attached(draft.attachments.length)}</p>
            <ul className="files" aria-label={copy.compose.attached(draft.attachments.length)}>
              {draft.attachments.map((a, i) => (
                <li className="file" key={`${a.name}-${i}`}>
                  <span className="name">{a.name}</span>
                  <span className="meta">{formatBytes(a.bytes.byteLength)}</span>
                  <button type="button" className="link" onClick={() => removeAt(i)} aria-label={`${copy.compose.remove} ${a.name}`}>
                    {copy.compose.remove}
                  </button>
                </li>
              ))}
            </ul>
          </>
        ) : null}
      </section>

      <p className="status" role="status" aria-live="polite">
        {statusText}
      </p>

      <div className="stack">
        <button type="button" className="btn btn-primary" disabled={busy !== null} onClick={() => run('send', onSend)}>
          {copy.compose.send(firstName ?? invite.recipient)}
        </button>
        <button type="button" className="btn" disabled={busy !== null} onClick={() => run('save', onSave)}>
          {copy.compose.saveForLater}
        </button>
        <button type="button" className="btn btn-quiet" disabled={busy !== null} onClick={onDiscard}>
          {copy.compose.discard}
        </button>
        <p className="small faint italic center">{copy.compose.footer}</p>
      </div>
    </main>
  );
}
