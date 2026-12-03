import { useCallback, useEffect, useRef, useState } from "react";
import { useSearchParams } from "react-router-dom";
import { useBackend } from "../backend";
import type { MediaCheckView } from "../backend/Backend";
import { useWhoami } from "../components/Shell";
import type { ContentClaimInput } from "../backend/Backend";
import { readBytes } from "../lib/files";
import { isShareId } from "../lib/share";

const EXPLAIN: Record<MediaCheckView["state"], string> = {
  verified_origin: "Signed by a camera, app or tool on the C2PA list of known signers, and not changed since.",
  declared_ai: "The file itself says it was generated or AI-edited.",
  mixed: "A verified capture that also declares an AI edit.",
  unverified: "The signature is intact, but the signer isn't on the list of known signers. Anyone can sign their own files.",
  broken: "The file has a signed record of where it came from, but the record fails its check: the file changed after signing, or it's damaged.",
  artwork: "The file declares itself as artwork made without generative AI (CGI, digital art, a chart).",
  unknown: "Nothing in the file says where it came from. That means unknown, not fake: most sites strip this data.",
};

/**
 * Check an image (ADR-0016). Any reader, no identity needed. The file is
 * checked on this device and never uploaded. Labels read as brightness of
 * one warm hue, never red/green (DESIGN_BRIEF).
 */
export function Check() {
  const backend = useBackend();
  const { whoami } = useWhoami();
  const [params, setParams] = useSearchParams();
  const [name, setName] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const [result, setResult] = useState<MediaCheckView | null>(null);
  const [error, setError] = useState<string | null>(null);
  // A thumbnail of the checked image (ADR-0024 §5): an object URL held only
  // in memory, revoked on Clear, on the next check and on unmount.
  const [thumb, setThumb] = useState<string | null>(null);
  const thumbRef = useRef<string | null>(null);
  const input = useRef<HTMLInputElement>(null);
  // Bumped by every check and by Clear, so a check still running when the
  // reader clears (or picks again) cannot bring its result back.
  const generation = useRef(0);
  // Share ids already taken: the inbox deletes on read, so a second take
  // (StrictMode's double effect, a re-render) would only find nothing.
  const taken = useRef(new Set<string>());

  const showThumb = useCallback((url: string | null) => {
    if (thumbRef.current) URL.revokeObjectURL(thumbRef.current);
    thumbRef.current = url;
    setThumb(url);
  }, []);

  useEffect(() => () => {
    if (thumbRef.current) URL.revokeObjectURL(thumbRef.current);
    thumbRef.current = null;
  }, []);

  const run = useCallback(
    async (label: string, load: () => Promise<{ bytes: Uint8Array; mime: string }>) => {
      const gen = ++generation.current;
      setName(label);
      setBusy(true);
      setResult(null);
      setError(null);
      showThumb(null);
      try {
        const { bytes, mime } = await load();
        if (gen !== generation.current) return;
        // Images only; any other file is shown by its name.
        if (mime.startsWith("image/") && typeof URL.createObjectURL === "function") {
          showThumb(URL.createObjectURL(new Blob([bytes as BlobPart], { type: mime })));
        }
        const checked = await backend.checkMedia(bytes, mime);
        if (gen === generation.current) setResult(checked);
      } catch (e) {
        if (gen === generation.current) setError(e instanceof Error ? e.message : String(e));
      } finally {
        if (gen === generation.current) setBusy(false);
      }
    },
    [backend, showThumb],
  );

  // Clear (ADR-0024 §5): drop the picture, the result and the name from
  // memory and go back to the empty screen. Nothing was stored, so there is
  // nothing else to delete. Resetting the input lets the same file be
  // picked again.
  const clear = () => {
    generation.current++;
    showThumb(null);
    setName(null);
    setResult(null);
    setError(null);
    setBusy(false);
    if (input.current) input.current.value = "";
  };

  const pick = async (file: File | undefined) => {
    if (!file) return;
    await run(file.name, async () => ({ bytes: await readBytes(file), mime: file.type }));
  };

  // "Check this" (NORTH_STAR §A11 item 4): an image shared from another app
  // arrives as `/check?shared=<uuid>` (components/ShareIntake). Take the
  // original bytes out of the share inbox and check them like a picked file.
  const shared = params.get("shared");
  useEffect(() => {
    if (!isShareId(shared) || taken.current.has(shared)) return;
    taken.current.add(shared);
    setParams({}, { replace: true });
    void run("Shared image", async () => {
      const media = await backend.takeSharedMedia(shared);
      if (media.name) setName(media.name);
      return media;
    });
  }, [shared, backend, run, setParams]);

  return (
    <div className="page page--narrow">
      <div className="page__head">
        <div className="dl-eyebrow">Check an image</div>
        <h1 className="page__title">Where did this come from?</h1>
        <p>The check runs on this device. The image is not uploaded or stored anywhere.</p>
      </div>
      <div className="stack">
        <div className="row">
          <label className="dl-btn">
            Choose an image
            <input ref={input} type="file" accept="image/*" hidden aria-label="Choose an image" onChange={(e) => void pick(e.target.files?.[0])} />
          </label>
          {name && (
            <button type="button" className="dl-btn" onClick={clear}>
              Clear
            </button>
          )}
        </div>
        {name && (
          <div className="row check-picked">
            {thumb && <img src={thumb} alt="The picture you checked" className="check-thumb" />}
            <span className="dl-small dl-muted">{busy ? `Checking ${name}…` : name}</span>
          </div>
        )}
        {error && <p className="dl-small dl-muted">Could not check this file: {error}</p>}
        {result && (
          <section className="stack stack--tight" aria-label="Result">
            <div>
              <span className={`check-chip check-chip--${result.state}`}>{result.label}</span>
            </div>
            <p className="dl-small">{EXPLAIN[result.state]}</p>
            {result.evidence.length > 0 && (
              <>
                <div className="dl-label">What the file says</div>
                <ul className="check-evidence">
                  {result.evidence.map((e) => (
                    <li key={e}>{e}</li>
                  ))}
                </ul>
              </>
            )}
            <div className="dl-label">Could it be used on Daylight?</div>
            <p className="dl-small">
              {result.acceptedAsEvidence
                ? "Yes, as evidence. The reporter would still have to sign a statement that it isn't AI-generated."
                : result.illustrationOnly
                  ? "Only as an illustration, never as evidence."
                  : `No: ${result.policyReasons.join("; ")}.`}
            </p>
            <div className="dl-label">What others have said about it</div>
            <p className="dl-small">
              {!result.claims || result.claims.total === 0
                ? "Nobody has said anything about this file that this device knows of. This is looked up on your device, so nobody learns what you checked."
                : `${result.claims.total} signed ${result.claims.total === 1 ? "statement" : "statements"} about this file${result.claims.disputed ? `; someone disagrees with ${result.claims.disputed} of them, so ${result.claims.disputed === 1 ? "that one carries" : "those carry"} no weight` : ""}. Weighed by who vouches for the people who made them: ${result.claims.generatedWeight.toFixed(2)} toward AI-generated, ${result.claims.authenticWeight.toFixed(2)} toward an unedited capture. Each one is a person's statement, not a ruling.`}
            </p>
            <details className="article__tech">
              <summary>Technical details</summary>
              <div className="dl-mono dl-muted check-fp">
                blake3 {result.blake3.slice(0, 16)}…{result.pdq ? ` · pdq ${result.pdq.slice(0, 16)}…` : ""}
              </div>
            </details>
            {whoami?.identity && <ClaimForm result={result} />}
          </section>
        )}
      </div>
    </div>
  );
}

/**
 * Sign a claim about the checked file (ADR-0016): attributed, permanent,
 * and disputable by anyone. Nothing is taken down because of it.
 */
function ClaimForm({ result }: { result: MediaCheckView }) {
  const backend = useBackend();
  const [open, setOpen] = useState(false);
  const [assertion, setAssertion] = useState<ContentClaimInput["assertion"]>("generated");
  const [evidence, setEvidence] = useState("");
  const [done, setDone] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  if (done) return <p className="dl-small dl-muted">Your statement is signed. It goes out the next time you share your statements. Record ID {done.slice(0, 16)}</p>;
  if (!open)
    return (
      <button type="button" className="dl-btn dl-btn--quiet" onClick={() => setOpen(true)}>
        Say something about this file
      </button>
    );
  return (
    <div className="stack stack--tight">
      <p className="dl-evidence__lede">A statement is public and permanent, carries your name, and anyone can dispute it. Readers weigh it by who vouches for you. Nothing is taken down because of it.</p>
      <label className="dl-field">
        <span className="dl-label">What you're saying</span>
        <select className="dl-select" value={assertion} onChange={(e) => setAssertion(e.target.value as ContentClaimInput["assertion"])}>
          <option value="generated">It was made by an AI model</option>
          <option value="ai_composite">It's a camera capture with AI-made parts</option>
          <option value="synthetic">It's pieced together, with computer-made parts</option>
          <option value="authentic_capture">It's an unedited camera capture</option>
        </select>
      </label>
      <label className="dl-field">
        <span className="dl-label">Why you say so (required)</span>
        <textarea className="dl-textarea" style={{ minHeight: 70 }} value={evidence} onChange={(e) => setEvidence(e.target.value)} />
      </label>
      {error && <p className="dl-small dl-muted">{error}</p>}
      <div className="row">
        <button
          type="button"
          className="dl-btn dl-btn--primary"
          disabled={!evidence.trim()}
          onClick={async () => {
            try {
              setDone(await backend.fileContentClaim({ blake3: result.blake3, ...(result.pdq ? { pdq: result.pdq } : {}), assertion, evidence }));
            } catch (e) {
              setError(e instanceof Error ? e.message : String(e));
            }
          }}
        >
          Sign and share
        </button>
        <button type="button" className="dl-btn dl-btn--quiet" onClick={() => setOpen(false)}>
          Cancel
        </button>
      </div>
    </div>
  );
}
