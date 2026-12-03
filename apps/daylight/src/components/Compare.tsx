import { useState } from "react";
import type { MediaView } from "../backend/Backend";
import { transformLabel } from "../lib/provenance";
import { Dialog } from "./Dialog";

/**
 * Reference ↔ derivative compare view (NORTH_STAR §A2). Opt-in, side by
 * side, with the declared transforms listed and redacted regions
 * outlined on the reference. Warm palette, no magnifier iconography.
 */
export function Compare({ media, onClose }: { media: MediaView; onClose: () => void }) {
  const pair = media.referencePair;
  const [natural, setNatural] = useState<{ w: number; h: number } | null>(null);
  if (!pair) return null;
  const redactions = pair.transforms.flatMap((t) => (t.type === "redaction" ? t.regions : []));
  return (
    <Dialog title="Reference and published image" onClose={onClose}>
      {pair.state === "withheld" ? (
        <p className="dl-small">
          The reference image is withheld for source safety. The record carries a commitment to it, so if it is revealed later anyone can check it is the same file. Withholding is part of the permanent record.
        </p>
      ) : (
        <div className="compare">
          <figure className="compare__side">
            <div className="compare__frame">
              {pair.src ? (
                <div className="compare__img-wrap">
                  <img src={pair.src} alt="Reference image" onLoad={(e) => setNatural({ w: e.currentTarget.naturalWidth, h: e.currentTarget.naturalHeight })} />
                  {natural &&
                    redactions.map((r, i) => (
                      <span
                        key={i}
                        className="compare__redaction"
                        aria-label="Redacted region"
                        style={{ left: `${(r.x / natural.w) * 100}%`, top: `${(r.y / natural.h) * 100}%`, width: `${(r.w / natural.w) * 100}%`, height: `${(r.h / natural.h) * 100}%` }}
                      />
                    ))}
                </div>
              ) : (
                <span>
                  {pair.mime} · {Math.round((pair.bytes ?? 0) / 1024)} KB · not fetched
                </span>
              )}
            </div>
            <figcaption className="dl-label">Reference{pair.state === "revealed" ? " (revealed later)" : ""} · record {pair.ref?.slice(0, 12)}</figcaption>
          </figure>
          <figure className="compare__side">
            <div className="compare__frame">{media.src ? <img src={media.src} alt={media.caption ?? "Published image"} /> : <span>{media.mime} · {Math.round(media.bytes / 1024)} KB · not fetched</span>}</div>
            <figcaption className="dl-label">Published · record {media.ref.slice(0, 12)}</figcaption>
          </figure>
        </div>
      )}
      <div className="stack stack--tight">
        <div className="dl-label">Declared changes</div>
        {pair.transforms.length === 0 ? (
          <p className="dl-small dl-muted">None declared: published as captured.</p>
        ) : (
          <ol className="dl-small compare__transforms">
            {pair.transforms.map((t, i) => (
              <li key={i}>{transformLabel(t)}</li>
            ))}
          </ol>
        )}
      </div>
      <button type="button" className="dl-btn" onClick={onClose}>
        Close
      </button>
    </Dialog>
  );
}
