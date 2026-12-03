import { useState } from 'react';
import type { AppState, Passcodes } from '../backend/Backend';
import { copy } from '../copy';

interface Props {
  state: AppState;
  onSave: (p: Passcodes) => Promise<void>;
  onBack: () => void;
}

const MIN = 4;

/**
 * "Protect this app": an optional passcode, and an optional second passcode
 * that empties the app. Both explained in one plain sentence each.
 */
export function Protect({ state, onSave, onBack }: Props) {
  const [passcode, setPasscode] = useState('');
  const [duress, setDuress] = useState('');
  const [line, setLine] = useState('');

  async function save() {
    const p = passcode.trim();
    const d = duress.trim();
    if (p.length === 0 && d.length > 0) return setLine(copy.protect.duressNeedsPasscode);
    if (p.length > 0 && p.length < MIN) return setLine(copy.protect.tooShort);
    if (d.length > 0 && d.length < MIN) return setLine(copy.protect.tooShort);
    if (d.length > 0 && d === p) return setLine(copy.protect.mismatch);
    await onSave({ passcode: p.length > 0 ? p : null, duress: d.length > 0 ? d : null });
    setPasscode('');
    setDuress('');
    setLine(copy.protect.saved);
  }

  async function clear() {
    await onSave({ passcode: null, duress: null });
    setPasscode('');
    setDuress('');
    setLine(copy.protect.cleared);
  }

  return (
    <main className="screen" aria-labelledby="protect-heading">
      <h1 id="protect-heading">{copy.protect.heading}</h1>
      <p className="muted">{copy.protect.intro}</p>

      <section className="section">
        <label className="field">
          <span className="field-name">{copy.protect.passcodeLabel}</span>
          <input type="password" value={passcode} onChange={(e) => setPasscode(e.target.value)} autoComplete="off" />
        </label>
        <p className="small muted">{copy.protect.passcodeHelp}</p>
      </section>

      <section className="section">
        <label className="field">
          <span className="field-name">{copy.protect.duressLabel}</span>
          <input type="password" value={duress} onChange={(e) => setDuress(e.target.value)} autoComplete="off" />
        </label>
        <p className="small muted">{copy.protect.duressHelp}</p>
      </section>

      <p className="status" role="status" aria-live="polite">
        {line}
      </p>

      <div className="stack">
        <button type="button" className="btn btn-primary" onClick={save}>
          {copy.protect.save}
        </button>
        {state.locked ? (
          <button type="button" className="btn" onClick={clear}>
            {copy.protect.clear}
          </button>
        ) : null}
        <button type="button" className="btn btn-quiet" onClick={onBack}>
          {copy.settings.back}
        </button>
      </div>
    </main>
  );
}
