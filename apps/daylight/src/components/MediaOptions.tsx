import { useState } from "react";
import type { DraftMedia, DraftReference } from "../backend/Backend";
import { useBackend } from "../backend";
import { readBytes } from "../lib/files";

/**
 * Per-item provenance options on the desk (NORTH_STAR §A2, §A4, §A7).
 * Everything here is opt-in and off by default. The reference image is a
 * separate, explicit decision shown at full size, because Autonomi is
 * permanent and nothing published can be removed.
 */
export function MediaOptions({ media, isEdit, onChange }: { media: DraftMedia; isEdit: boolean; onChange: (m: DraftMedia) => void }) {
  const backend = useBackend();
  const [preview, setPreview] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const ref = media.reference;
  const setRef = (r: DraftReference | undefined) => {
    const next = { ...media };
    if (r) next.reference = r;
    else delete next.reference;
    onChange(next);
  };

  const stage = async (file: File, localId: string) => {
    try {
      await backend.stageMedia(localId, await readBytes(file), file.name, file.type || "application/octet-stream");
      return true;
    } catch (e) {
      setError(e instanceof Error ? e.message : String(e));
      return false;
    }
  };

  return (
    <details className="media-options">
      <summary className="dl-small dl-muted">Reference image and signatures</summary>
      <div className="stack stack--tight">
        <div className="row">
          <label className="dl-btn">
            {ref ? "Reference attached" : "Attach reference image"}
            <input
              type="file"
              accept="image/*"
              hidden
              aria-label={`Reference image for ${media.name}`}
              onChange={async (e) => {
                const f = e.target.files?.[0];
                if (!f || !(await stage(f, `${media.localId}-ref`))) return;
                if (typeof URL.createObjectURL === "function") setPreview(URL.createObjectURL(f));
                setRef({ localId: `${media.localId}-ref`, disposition: isEdit ? "reveal" : "withhold", confirmedSafe: false, transforms: [] });
              }}
            />
          </label>
          {ref && (
            <button type="button" className="dl-btn dl-btn--quiet" onClick={() => setRef(undefined)}>
              detach
            </button>
          )}
        </div>
        {ref && (
          <div className="stack stack--tight" role="radiogroup" aria-label="What happens to the reference">
            <label className="row">
              <input type="radio" name={`ref-${media.localId}`} checked={ref.disposition === "withhold"} disabled={isEdit} onChange={() => setRef({ ...ref, disposition: "withhold", confirmedSafe: false })} />
              <span className="dl-small">Withhold it for source safety. The record says so publicly and keeps a commitment you can reveal against later.{isEdit ? " Only possible at first publish." : ""}</span>
            </label>
            <label className="row">
              <input type="radio" name={`ref-${media.localId}`} checked={ref.disposition === "publish"} onChange={() => setRef({ ...ref, disposition: "publish", confirmedSafe: false })} />
              <span className="dl-small">Publish it alongside, permanently.</span>
            </label>
            {isEdit && (
              <label className="row">
                <input type="radio" name={`ref-${media.localId}`} checked={ref.disposition === "reveal"} onChange={() => setRef({ ...ref, disposition: "reveal", confirmedSafe: false })} />
                <span className="dl-small">Reveal a reference withheld in the previous version (this device holds its commitment).</span>
              </label>
            )}
            {ref.disposition === "publish" && (
              <div className="stack stack--tight media-options__confirm">
                {preview && <img src={preview} alt="The reference image at full size" className="media-options__preview" />}
                <label className="row">
                  <input type="checkbox" checked={ref.confirmedSafe} onChange={(e) => setRef({ ...ref, confirmedSafe: e.target.checked })} />
                  <span className="dl-small">I have looked at the full reference image and it is safe to publish permanently. Faces, places and metadata in it cannot be removed later.</span>
                </label>
              </div>
            )}
          </div>
        )}

        <label className="dl-btn" style={{ justifySelf: "start" }}>
          {media.appleCredentialLocalId ? "Apple's capture record attached" : "Attach Apple's capture record"}
          <input
            type="file"
            hidden
            aria-label={`Apple's capture record for ${media.name}`}
            onChange={async (e) => {
              const f = e.target.files?.[0];
              if (f && (await stage(f, `${media.localId}-apple`))) onChange({ ...media, appleCredentialLocalId: `${media.localId}-apple` });
            }}
          />
        </label>

        <label className="row">
          <input type="checkbox" checked={media.fromIntake ?? false} onChange={(e) => onChange({ ...media, fromIntake: e.target.checked, sourceLinksDevice: false })} />
          <span className="dl-small">This came from a source.</span>
        </label>
        {media.fromIntake && (
          <label className="row">
            <input type="checkbox" checked={media.sourceLinksDevice ?? false} onChange={(e) => onChange({ ...media, sourceLinksDevice: e.target.checked })} />
            <span className="dl-small">The source chose to link their device. If not, a capture record that could identify their device is held back, and the record says why.</span>
          </label>
        )}

        <label className="row">
          <input type="checkbox" checked={media.attest ?? false} onChange={(e) => onChange({ ...media, attest: e.target.checked, linkDevice: false })} />
          <span className="dl-small">Also sign this file individually. Optional: it never changes the score, and it permanently links every file you sign, which can help someone trace a shared source.</span>
        </label>
        {media.attest && (
          <label className="row">
            <input type="checkbox" checked={media.linkDevice ?? false} onChange={(e) => onChange({ ...media, linkDevice: e.target.checked })} />
            <span className="dl-small">Name this device in that signature.</span>
          </label>
        )}
        {error && <p className="dl-small dl-muted">{error}</p>}
      </div>
    </details>
  );
}
