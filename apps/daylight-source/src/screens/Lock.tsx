import { useState } from 'react';
import type { PasscodeCheck } from '../backend/Backend';
import { copy } from '../copy';

interface Props {
  check: (code: string) => Promise<PasscodeCheck>;
  onOpen: () => void;
}

/**
 * The lock gate. On the second (duress) passcode the backend has already
 * emptied the app; this screen opens it exactly as it would on the first
 * passcode and says nothing else.
 */
export function Lock({ check, onOpen }: Props) {
  const [code, setCode] = useState('');
  const [line, setLine] = useState('');

  async function go() {
    const r = await check(code);
    setCode('');
    if (r === 'wrong') {
      setLine(copy.lock.wrong);
      return;
    }
    onOpen();
  }

  return (
    <main className="screen">
      <label className="field">
        <span className="field-name">
          {copy.lock.label}
        </span>
        <input
          type="password"
          value={code}
          onChange={(e) => {
            setCode(e.target.value);
            setLine('');
          }}
          onKeyDown={(e) => {
            if (e.key === 'Enter') go();
          }}
          autoComplete="off"
          autoFocus
        />
      </label>
      <p className="status" role="status" aria-live="polite">
        {line}
      </p>
      <div className="stack">
        <button type="button" className="btn btn-primary" disabled={code.length === 0} onClick={go}>
          {copy.lock.open}
        </button>
      </div>
    </main>
  );
}
