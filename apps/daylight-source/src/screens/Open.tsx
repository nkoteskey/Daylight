import { copy } from '../copy';

interface Props {
  onScan: () => void;
  onPaste: () => void;
}

// SEAM S-27: the invite scanner is a stub and errors on iOS. Until it
// ships, the open screen offers paste only — `onScan` and the `scan`
// phase in `App.tsx` stay wired for when it does (owner decision,
// 2026-09-13: "Source first screen:
// paste-only until scan ships"). The line under the headline says what an
// invite is (CHOSEN, owner sign-off 2026-11-07, W1).
export function Open({ onPaste }: Props) {
  return (
    <main className="screen" aria-labelledby="open-lead">
      <h1 id="open-lead">{copy.open.lead}</h1>
      <p>{copy.open.need}</p>
      <div className="stack">
        <button type="button" className="btn btn-primary" onClick={onPaste}>
          {copy.open.paste}
        </button>
      </div>
      {/* Preview notice: see `copy.open.preview` for the seams it covers. */}
      <p className="muted">{copy.open.preview}</p>
    </main>
  );
}
