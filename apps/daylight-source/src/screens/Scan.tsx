import { useEffect, useRef, useState } from 'react';
import { copy } from '../copy';

interface Props {
  scan: () => Promise<string>;
  onPayload: (payload: string) => Promise<boolean>;
  onBack: () => void;
  onPasteInstead: () => void;
}

/**
 * The camera itself is opened by the shell (`scan_invite`); this screen only
 * says what is happening and offers the way out. No viewfinder chrome here.
 */
export function Scan({ scan, onPayload, onBack, onPasteInstead }: Props) {
  const [failed, setFailed] = useState(false);
  const started = useRef(false);

  useEffect(() => {
    if (started.current) return;
    started.current = true;
    let cancelled = false;
    scan()
      .then((payload) => (cancelled ? true : onPayload(payload)))
      .then((ok) => {
        if (!cancelled && !ok) setFailed(true);
      })
      .catch(() => {
        if (!cancelled) setFailed(true);
      });
    return () => {
      cancelled = true;
    };
  }, [scan, onPayload]);

  return (
    <main className="screen" aria-labelledby="scan-heading">
      <h1 id="scan-heading">{copy.scan.heading}</h1>
      <p className="muted">{copy.scan.help}</p>
      <p className="status" role="status" aria-live="polite">
        {failed ? copy.scan.failed : ''}
      </p>
      <div className="stack">
        {failed ? (
          <button type="button" className="btn btn-primary" onClick={onPasteInstead}>
            {copy.open.paste}
          </button>
        ) : null}
        <button type="button" className="btn btn-quiet" onClick={onBack}>
          {copy.scan.cancel}
        </button>
      </div>
    </main>
  );
}
