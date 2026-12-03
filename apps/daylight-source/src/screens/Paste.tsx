import { useState } from 'react';
import { copy } from '../copy';

interface Props {
  demoPayload: string | null;
  onSubmit: (payload: string) => Promise<boolean>;
  onBack: () => void;
}

export function Paste({ demoPayload, onSubmit, onBack }: Props) {
  const [value, setValue] = useState('');
  const [status, setStatus] = useState('');

  async function go(payload: string) {
    const ok = await onSubmit(payload);
    if (!ok) setStatus(copy.paste.invalid);
  }

  return (
    <main className="screen" aria-labelledby="paste-heading">
      <h1 id="paste-heading">{copy.paste.heading}</h1>
      <p className="muted">{copy.paste.help}</p>
      <label className="field">
        <span className="field-name">{copy.paste.placeholder}</span>
        <textarea
          value={value}
          onChange={(e) => {
            setValue(e.target.value);
            setStatus('');
          }}
          autoComplete="off"
          autoCorrect="off"
          autoCapitalize="off"
          spellCheck={false}
        />
      </label>
      <p className="status" role="status" aria-live="polite">
        {status}
      </p>
      <div className="stack">
        <button type="button" className="btn btn-primary" disabled={value.trim().length === 0} onClick={() => go(value)}>
          {copy.paste.continue}
        </button>
        {demoPayload ? (
          <button type="button" className="link" onClick={() => go(demoPayload)}>
            {copy.paste.demo}
          </button>
        ) : null}
        <button type="button" className="btn btn-quiet" onClick={onBack}>
          {copy.settings.back}
        </button>
      </div>
    </main>
  );
}
