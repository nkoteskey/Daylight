import type { ReactNode } from "react";

/** Bottom sheet for the evidence panel on narrow screens. Same content as the aside. */
export function Sheet({ title, children, onClose }: { title: string; children: ReactNode; onClose: () => void }) {
  return (
    <div className="sheet" role="dialog" aria-modal="true" aria-label={title}>
      <button type="button" className="sheet__scrim" aria-label="Close" onClick={onClose} />
      <div className="sheet__panel">
        <div className="sheet__head">
          <span className="dl-label">{title}</span>
          <button type="button" className="dl-btn dl-btn--quiet" onClick={onClose}>
            Close
          </button>
        </div>
        {children}
      </div>
    </div>
  );
}
