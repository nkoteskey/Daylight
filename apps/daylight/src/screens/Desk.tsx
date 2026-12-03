import { useEffect, useMemo, useState } from "react";
import { useNavigate } from "react-router-dom";
import { ChainRule, PILLARS, citationKindLabel, type PillarFact, type PillarKey } from "@daylight/ui";
import { useBackend } from "../backend";
import type { Draft, DraftCitation, DraftMedia, DraftSource, Preflight } from "../backend/Backend";
import { Dialog } from "../components/Dialog";
import { MediaOptions } from "../components/MediaOptions";
import { readBytes } from "../lib/files";
import { useWhoami } from "../components/Shell";

const EMPTY: Draft = { title: "", summary: "", body: "", language: "en", claims: [], media: [], citations: [], sources: [] };

/** Sentences of the body, as candidates for claim annotation. */
export function sentences(body: string): string[] {
  return body
    .split(/(?<=[.!?])\s+(?=[A-Z"“])/)
    .map((s) => s.replace(/\s+/g, " ").trim())
    .filter((s) => s.length > 20);
}

/**
 * The desk is a pre-flight surface, not an editor (PRODUCT_PLAN §2.4).
 * Paste or import Markdown, attach media, annotate claims, attach
 * citations, name or anonymise sources. The chain rule renders live, with
 * one line per unlit link saying how to prove more — never what to say.
 */
export function Desk() {
  const backend = useBackend();
  const nav = useNavigate();
  const { whoami, reload } = useWhoami();
  const [draft, setDraft] = useState<Draft>(EMPTY);
  const [pre, setPre] = useState<Preflight | null>(null);
  const [recoveryPrompt, setRecoveryPrompt] = useState(false);
  const [publishing, setPublishing] = useState(false);
  const [declared, setDeclared] = useState(false);
  const [receipt, setReceipt] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    let live = true;
    const t = setTimeout(() => {
      backend.preflight(draft).then((p) => live && setPre(p), () => live && setPre(null));
    }, 120);
    return () => {
      live = false;
      clearTimeout(t);
    };
  }, [draft, backend]);

  const candidates = useMemo(() => sentences(draft.body), [draft.body]);
  const facts = useMemo(() => Object.fromEntries((pre?.facts ?? []).map((f) => [f.pillar, f])) as Partial<Record<PillarKey, PillarFact>>, [pre]);

  const set = <K extends keyof Draft>(k: K, v: Draft[K]) => setDraft((d) => ({ ...d, [k]: v }));

  const importFile = async (file: File | undefined) => {
    if (!file) return;
    const text = await file.text();
    const first = text.split("\n").find((l) => l.trim());
    if (first && /^#\s+/.test(first) && !draft.title) set("title", first.replace(/^#\s+/, "").trim());
    set("body", text.replace(/^#\s+.*\n?/, ""));
  };

  const attachMedia = async (files: FileList | null) => {
    if (!files) return;
    const list = Array.from(files);
    const items: DraftMedia[] = list.map((f, i) => ({
      localId: `m-${Date.now()}-${i}`,
      name: f.name,
      mime: f.type || "application/octet-stream",
      bytes: f.size,
      role: i === 0 && draft.media.length === 0 ? "primary" : "supporting",
      manifestAttached: false,
    }));
    set("media", [...draft.media, ...items]);
    // Stage the bytes so pre-flight and publish can read them (S-35).
    await Promise.all(
      list.map(async (f, i) => {
        try {
          await backend.stageMedia(items[i].localId, await readBytes(f), f.name, items[i].mime);
        } catch (e) {
          setError(e instanceof Error ? e.message : String(e));
        }
      }),
    );
  };
  const updateMedia = (m: DraftMedia) => set("media", draft.media.map((x) => (x.localId === m.localId ? m : x)));

  const toggleClaim = (s: string) => {
    const idx = draft.claims.indexOf(s);
    if (idx >= 0) setDraft((d) => ({ ...d, claims: d.claims.filter((c) => c !== s), citations: d.citations.filter((c) => c.claimIndex !== idx).map((c) => (c.claimIndex > idx ? { ...c, claimIndex: c.claimIndex - 1 } : c)) }));
    else set("claims", [...draft.claims, s]);
  };

  const addCitation = (claimIndex: number, url: string) => {
    if (!url.trim()) return;
    const c: DraftCitation = { claimIndex, kind: "direct_primary", target: { type: "url", url: url.trim(), archive: true } };
    set("citations", [...draft.citations, c]);
  };

  const addSource = (named: boolean) => {
    const s: DraftSource = { localId: `s-${Date.now()}`, named, displayName: named ? "" : undefined };
    set("sources", [...draft.sources, s]);
  };

  const startPublish = () => {
    setError(null);
    if (whoami?.identity && !whoami.identity.recoveryConfigured) setRecoveryPrompt(true);
    else setPublishing(true);
  };

  const publish = async () => {
    setError(null);
    try {
      const r = await backend.publish({ ...draft, noGeneratedContent: declared });
      setReceipt(r.ref);
      setPublishing(false);
    } catch (e) {
      setError(e instanceof Error ? e.message : String(e));
    }
  };

  if (receipt) {
    return (
      <div className="page page--narrow">
        <div className="page__head">
          <div className="dl-eyebrow">Published</div>
          <h1 className="page__title">Signed, saved, announced.</h1>
          <p>Your story is signed with your key, saved permanently, set as the newest version, and announced on the network.</p>
          <details className="article__tech">
            <summary>Technical details</summary>
            <div className="dl-mono dl-muted">Record ID {receipt.slice(0, 16)} · signed as daylight.publication.v1</div>
          </details>
        </div>
        <div className="row">
          <button type="button" className="dl-btn dl-btn--primary" onClick={() => nav(`/article/${receipt}`)}>
            Open
          </button>
          <button
            type="button"
            className="dl-btn dl-btn--quiet"
            onClick={() => {
              setReceipt(null);
              setDraft(EMPTY);
            }}
          >
            New draft
          </button>
        </div>
      </div>
    );
  }

  return (
    <div className="page">
      <div className="page__head">
        <div className="dl-eyebrow">Desk · before you publish</div>
        <h1 className="page__title">Prove more before you publish.</h1>
        <p>Daylight isn't an editor. Write somewhere else, then paste or import your story here. Attach what backs up each statement and watch the score fill in. The notes suggest how to show more proof, never what to say.</p>
      </div>
      <div className="desk">
        <div className="desk__editor">
          <div className="row">
            <label className="dl-btn">
              Import Markdown
              <input type="file" accept=".md,.markdown,text/markdown,text/plain" hidden onChange={(e) => importFile(e.target.files?.[0])} />
            </label>
            <span className="dl-small dl-muted">Pasting works now. Google Docs and Notion add-ins come later.</span>
          </div>
          <label className="dl-field">
            <span className="dl-label">Title</span>
            <input className="dl-input" value={draft.title} onChange={(e) => set("title", e.target.value)} />
          </label>
          <label className="dl-field">
            <span className="dl-label">Summary (a line or two under the title)</span>
            <input className="dl-input" value={draft.summary ?? ""} onChange={(e) => set("summary", e.target.value)} />
          </label>
          <label className="dl-field">
            <span className="dl-label">Story text (Markdown works)</span>
            <textarea className="dl-textarea" value={draft.body} onChange={(e) => set("body", e.target.value)} placeholder="Paste your story." />
          </label>

          <section className="stack stack--tight" aria-label="Statements">
            <div className="dl-label">Statements · tick each sentence that states a fact</div>
            {candidates.length === 0 && <p className="dl-small dl-muted">Your sentences show up here as you add text.</p>}
            <ul className="claims">
              {candidates.map((s) => {
                const idx = draft.claims.indexOf(s);
                const cited = idx >= 0 && draft.citations.some((c) => c.claimIndex === idx);
                return (
                  <li key={s} className={"claim" + (cited ? " claim--cited" : "")}>
                    <label className="row">
                      <input type="checkbox" checked={idx >= 0} onChange={() => toggleClaim(s)} aria-label={`Mark as a statement of fact: ${s.slice(0, 60)}`} />
                      <span>{s}</span>
                    </label>
                    {idx >= 0 && (
                      <div className="row">
                        <span className="dl-label">Statement {idx + 1}</span>
                        {draft.citations
                          .filter((c) => c.claimIndex === idx)
                          .map((c, i) => (
                            <span key={i} className="dl-small dl-muted">
                              <span className="dl-mono">{c.target.type === "url" ? c.target.url : c.target.ref.slice(0, 12)}</span> · {citationKindLabel(c.kind)}
                            </span>
                          ))}
                        <CitationInput onAdd={(url) => addCitation(idx, url)} />
                      </div>
                    )}
                  </li>
                );
              })}
            </ul>
          </section>

          <section className="stack stack--tight" aria-label="Media">
            <div className="row row--between">
              <div className="dl-label">Media</div>
              <label className="dl-btn">
                Attach media
                <input type="file" multiple hidden onChange={(e) => void attachMedia(e.target.files)} />
              </label>
            </div>
            <ul className="media-list">
              {draft.media.map((m) => (
                <li key={m.localId} className="media-item">
                  <div>
                    <div>
                      {m.name} <span className="dl-muted">· {Math.round(m.bytes / 1024)} KB</span>
                    </div>
                    <div className="row">
                      <select className="dl-select" style={{ width: "auto", padding: "4px 8px" }} value={m.role} aria-label={`Role for ${m.name}`} onChange={(e) => set("media", draft.media.map((x) => (x.localId === m.localId ? { ...x, role: e.target.value as DraftMedia["role"] } : x)))}>
                        <option value="primary">Original (evidence)</option>
                        <option value="supporting">Supporting</option>
                        <option value="archival">From an archive</option>
                        <option value="illustrative">Illustration (never counted as evidence)</option>
                      </select>
                      <label className="dl-btn">
                        {m.manifestAttached ? "Capture record attached" : "Attach capture record (C2PA)"}
                        <input type="file" accept=".c2pa,application/c2pa" hidden onChange={(e) => e.target.files?.length && set("media", draft.media.map((x) => (x.localId === m.localId ? { ...x, manifestAttached: true } : x)))} />
                      </label>
                    </div>
                    <MediaOptions media={m} isEdit={Boolean(draft.edit)} onChange={updateMedia} />
                  </div>
                  <button type="button" className="dl-btn dl-btn--quiet" onClick={() => set("media", draft.media.filter((x) => x.localId !== m.localId))}>
                    Remove
                  </button>
                </li>
              ))}
            </ul>
          </section>

          <section className="stack stack--tight" aria-label="Sources">
            <div className="row row--between">
              <div className="dl-label">Sources</div>
              <div className="row">
                <button type="button" className="dl-btn" onClick={() => addSource(true)}>
                  Named source
                </button>
                <button type="button" className="dl-btn" onClick={() => addSource(false)}>
                  Anonymous source
                </button>
              </div>
            </div>
            <ul className="media-list">
              {draft.sources.map((s) => (
                <li key={s.localId} className="media-item">
                  {s.named ? (
                    <div className="row">
                      <input className="dl-input" style={{ width: 200 }} placeholder="Name as it appears" value={s.displayName ?? ""} onChange={(e) => set("sources", draft.sources.map((x) => (x.localId === s.localId ? { ...x, displayName: e.target.value } : x)))} aria-label="Source name" />
                      <input className="dl-input" style={{ width: 240 }} placeholder="Their ID words (optional)" value={s.identityId ?? ""} onChange={(e) => set("sources", draft.sources.map((x) => (x.localId === s.localId ? { ...x, identityId: e.target.value || undefined } : x)))} aria-label="Source's ID words" />
                    </div>
                  ) : (
                    <div className="dl-small">Anonymous source. This still counts as evidence and doesn't lower the Identity Verification part of the score.</div>
                  )}
                  <button type="button" className="dl-btn dl-btn--quiet" onClick={() => set("sources", draft.sources.filter((x) => x.localId !== s.localId))}>
                    Remove
                  </button>
                </li>
              ))}
            </ul>
          </section>
        </div>

        <aside className="desk__side" aria-label="Pre-flight">
          <div className="dl-label">If you publish now, this carries</div>
          {pre ? <ChainRule score={pre.score} scale="hero" facts={facts} /> : <p className="dl-small dl-muted">Working it out…</p>}
          {pre && (
            <div className="dl-small dl-muted">
              {pre.words} words · {pre.claims} {pre.claims === 1 ? "statement" : "statements"}
              {draft.claims.length === 0 ? " (we count one per 250 words until you tick them)" : " ticked"} · updates as you type
            </div>
          )}
          {pre && pre.notes.length > 0 && (
            <ul className="desk__notes" aria-label="How to light more of the chain">
              {pre.notes.map((n) => (
                <li key={n.pillar} className="desk__note">
                  <span className="dl-label">{PILLARS.find((p) => p.key === n.pillar)?.short}</span>
                  <span>{n.note}</span>
                </li>
              ))}
            </ul>
          )}
          {pre && pre.notes.length === 0 && <p className="dl-small dl-muted">Every link is lit.</p>}
          {error && <p className="dl-small dl-muted">{error}</p>}
          <div className="row">
            <button type="button" className="dl-btn dl-btn--primary" disabled={!draft.title.trim() || !draft.body.trim()} onClick={startPublish}>
              Publish
            </button>
            <span className="dl-small dl-muted">Publishing signs, saves and announces your story.</span>
          </div>
        </aside>
      </div>

      {recoveryPrompt && (
        <Dialog title="Set up a way to get your key back first?" onClose={() => setRecoveryPrompt(false)}>
          <p className="dl-small">
            This gives a locked piece of your key to each of five people you trust. Any three of them together can bring it back. We ask now because once you publish, you have something to lose.
          </p>
          <p className="dl-small dl-muted">
            If you skip and then lose this device, you lose this identity. Anyone can still check what you've published, forever, but nobody, including you, can publish under this byline again or add new versions of those stories.
          </p>
          <div className="row">
            <button
              type="button"
              className="dl-btn dl-btn--primary"
              onClick={async () => {
                await backend.configureRecovery();
                reload();
                setRecoveryPrompt(false);
                setPublishing(true);
              }}
            >
              Set up recovery
            </button>
            <button
              type="button"
              className="dl-btn"
              onClick={() => {
                setRecoveryPrompt(false);
                setPublishing(true);
              }}
            >
              Skip for now
            </button>
          </div>
        </Dialog>
      )}

      {publishing && (
        <Dialog title="Publish" onClose={() => setPublishing(false)}>
          <p className="dl-small">
            “{draft.title}” will be signed with your key and by this device, saved permanently so anyone can check it hasn't changed, and announced. If you edit it later, each edit is a new signed version; nothing is ever overwritten.
          </p>
          <details className="article__tech">
            <summary>Technical details</summary>
            <div className="dl-mono dl-muted">Signed as daylight.publication.v1, then countersigned by this device</div>
          </details>
          {pre && <ChainRule score={pre.score} />}
          <label className="desk__declaration">
            <input type="checkbox" checked={declared} onChange={(e) => setDeclared(e.target.checked)} />
            <span className="dl-small">
              Nothing in this article was produced by a generative AI model. Any transcription, translation or grammar tool I used was checked by a person. This statement is signed with my identity and stays on the record.
            </span>
          </label>
          <div className="row">
            <button type="button" className="dl-btn dl-btn--primary" onClick={publish} disabled={!declared}>
              Sign and publish
            </button>
            <button type="button" className="dl-btn dl-btn--quiet" onClick={() => setPublishing(false)}>
              Back
            </button>
          </div>
        </Dialog>
      )}
    </div>
  );
}

function CitationInput({ onAdd }: { onAdd: (url: string) => void }) {
  const [url, setUrl] = useState("");
  return (
    <span className="row">
      <input className="dl-input" style={{ width: 220, padding: "4px 8px" }} placeholder="Link to the original, or its Record ID" value={url} onChange={(e) => setUrl(e.target.value)} aria-label="Source link" />
      <button
        type="button"
        className="dl-btn"
        onClick={() => {
          onAdd(url);
          setUrl("");
        }}
      >
        Add source
      </button>
    </span>
  );
}
