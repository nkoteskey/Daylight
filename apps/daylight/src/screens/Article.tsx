import { useEffect, useRef, useState } from "react";
import { Link, useParams } from "react-router-dom";
import { ChainRule, EvidencePanel, formatDate, formatDateTime, type PillarFact, type PillarKey } from "@daylight/ui";
import { useBackend } from "../backend";
import type { ChallengeInput, MediaView } from "../backend/Backend";
import { Compare } from "../components/Compare";
import { tierLabel } from "../lib/provenance";
import { Dialog } from "../components/Dialog";
import { Markdown } from "../components/Markdown";
import { openExternal } from "../components/ExternalLink";
import { Sheet } from "../components/Sheet";
import { useAsync } from "../components/useAsync";
import { useWhoami } from "../components/Shell";
import { savedFilesReachable, tipPlatform } from "../lib/platform";

/**
 * The article surface (PRODUCT_PLAN §3.2, §3.4). One evidence panel, the
 * same on every screen size: beside the text on desktop; on a phone, after
 * the story and in a sheet ("See the evidence" under the byline), so the
 * story starts on the first screen (ux-review-2026-10-31 D1). The byline
 * under the headline is the name and outlet; who vouched for them is in
 * the panel's "Who wrote it" (D4). Nothing here is desktop-only for readers.
 */
export function Article() {
  const { ref = "" } = useParams();
  const backend = useBackend();
  const { whoami } = useWhoami();
  const { data, error, loading } = useAsync(() => backend.getArticle(ref), [ref]);
  const [sheet, setSheet] = useState(false);
  const [challenging, setChallenging] = useState(false);
  const [exported, setExported] = useState<{ line: string; hash: string } | null>(null);
  const [record, setRecord] = useState<{ fileName: string; hash: string } | null>(null);
  const [comparing, setComparing] = useState<MediaView | null>(null);
  const platform = tipPlatform();
  const articleEl = useRef<HTMLDivElement>(null);

  useEffect(() => {
    if (!data) return;
    const hash = window.location.hash.slice(1);
    if (!hash) return;
    // The panel renders twice (aside + phone copy) and CSS hides one, so an
    // id like "evidence-4" exists twice: go to the copy that is shown.
    const matches = Array.from(document.querySelectorAll<HTMLElement>("[id]")).filter((el) => el.id === hash);
    const target = matches.find((el) => el.getClientRects().length > 0) ?? matches[0];
    if (target) scrollToSection(target);
  }, [data]);

  // The desktop aside sticks below the sticky masthead, not under it. The
  // masthead's height changes when its nav wraps, so track it.
  useEffect(() => {
    const el = articleEl.current;
    const masthead = document.querySelector<HTMLElement>(".masthead");
    if (!el || !masthead) return;
    const sync = () => el.style.setProperty("--masthead-h", `${masthead.offsetHeight}px`);
    sync();
    if (typeof ResizeObserver === "undefined") return;
    const ro = new ResizeObserver(sync);
    ro.observe(masthead);
    return () => ro.disconnect();
  }, [data]);

  if (loading) return <div className="page dl-muted">Loading…</div>;
  if (error || !data) return <div className="page dl-muted">{error ?? "We couldn't find this article."}</div>;

  const pub = data.publication;
  const facts = Object.fromEntries(data.pillarFacts.map((f) => [f.pillar, f])) as Partial<Record<PillarKey, PillarFact>>;
  const onTip = async (amountUsd: number) => {
    const r = await backend.tip({ articleRef: pub.ref, amountUsd });
    if (r.externalUrl) await openExternal(r.externalUrl);
  };
  const hrefForRef = (r: string) => `/article/${r}`;

  const panel = (variant: "aside" | "sheet") => (
    <EvidencePanel
      variant={variant}
      score={data.score}
      pillarFacts={data.pillarFacts}
      bylines={data.bylineStack}
      trackRecord={data.trackRecord}
      history={data.versions}
      citations={data.citations}
      challenges={data.challenges}
      coverage={data.coverage}
      tip={data.tip}
      platform={platform}
      onTip={onTip}
      hrefForRef={hrefForRef}
      onFileChallenge={whoami?.identity ? () => setChallenging(true) : undefined}
    />
  );

  return (
    <div className="page">
      <div className="article" ref={articleEl}>
        <div className="article__main">
          {pub.kicker && <div className="article__kicker">{pub.kicker}</div>}
          {pub.kind === "primary_source" && (
            <div className="article__kicker">
              Original document · {pub.documentType}
              {pub.officialReference ? ` · ${pub.officialReference}` : ""}
            </div>
          )}
          <h1 className="article__title">{pub.title}</h1>
          {pub.summary && <p className="article__summary">{pub.summary}</p>}

          <div className="article__byline" id="byline">
            {data.bylineStack.map((b) => (
              <div key={b.identityId} className="article__byline-name">
                <Link to={`/ledger/${b.identityId}`} title="Everything this person has published, changed or held back">
                  {b.displayName}
                </Link>
                {b.outlet ? <span className="dl-muted"> · {b.outlet}</span> : null}
              </div>
            ))}
            <p className="article__meta">
              Published {formatDateTime(pub.publishedAt)} · {data.versions.length} public {data.versions.length === 1 ? "version" : "versions"}
              {data.verifiedOffline ? ". Checked from the copy saved on this device." : ""}
            </p>
            <ChainRule score={data.score} facts={facts} legend="compact" />
            <div className="row">
              <button type="button" className="dl-btn article__sheet-btn" onClick={() => setSheet(true)}>
                See the evidence
              </button>
              {savedFilesReachable() && (
                <button
                  type="button"
                  className="dl-btn"
                  title="A text file with the story and what was checked, readable without Daylight"
                  onClick={async () => {
                    const b = await backend.savePlainRecord(pub.ref);
                    setRecord({ fileName: b.fileName, hash: b.hash });
                  }}
                >
                  Save as plain text
                </button>
              )}
            </div>
            {record && (
              <div className="stack stack--tight">
                <p className="dl-small dl-muted">
                  Saved a plain-text record of this story in Daylight's exports folder, next to any offline copies: the story, what was checked, its edit history and its sources. Any text editor can open it.
                </p>
                <details className="article__tech">
                  <summary>Technical details</summary>
                  <div className="dl-mono dl-muted">
                    {record.fileName} · File fingerprint (BLAKE3) {record.hash.slice(0, 16)}
                  </div>
                </details>
              </div>
            )}
            <details className="article__tech">
              <summary>Technical details</summary>
              <div className="stack stack--tight">
                <div className="dl-mono dl-muted">
                  Version {pub.version} · Record ID {pub.ref.slice(0, 16)}
                </div>
                <div className="row">
                  <button
                    type="button"
                    className="dl-btn"
                    onClick={async () => {
                      const b = await backend.exportBundle(pub.ref);
                      setExported({
                        line: `Saved ${b.fileName} (${Math.round(b.bytes / 1024)} KB). It can be checked later without a network connection.`,
                        hash: b.hash,
                      });
                    }}
                  >
                    Save an offline copy
                  </button>
                </div>
                {exported && (
                  <div className="stack stack--tight">
                    <p className="dl-small dl-muted">{exported.line}</p>
                    <details className="article__tech">
                      <summary>Technical details</summary>
                      <div className="dl-mono dl-muted">File fingerprint (BLAKE3) {exported.hash.slice(0, 16)}</div>
                    </details>
                  </div>
                )}
              </div>
            </details>
          </div>

          <div className="article__body">
            <Markdown source={pub.body} />
          </div>

          {pub.media.length > 0 && (
            <section className="stack" aria-label="Media">
              <div className="dl-label">Photos and video</div>
              {pub.media.map((m) => (
                <figure key={m.ref} className="article__media" style={{ margin: 0 }}>
                  <div className="article__media-frame">{m.src ? <img src={m.src} alt={m.caption ?? ""} /> : `Not loaded yet · ${Math.round(m.bytes / 1024)} KB`}</div>
                  <figcaption className="dl-small dl-muted">{m.caption}</figcaption>
                  <div className="dl-label">
                    {m.manifest === "verified"
                      ? `Signed capture record${m.signedBy ? ` from ${m.signedBy}` : ""}`
                      : m.manifest === "present"
                        ? "Has a capture record, not checked yet"
                        : m.manifest === "failed"
                          ? "The capture record failed its check"
                          : "No capture record"}
                    {m.tier ? ` · ${tierLabel(m.tier)}` : ""}
                  </div>
                  <div className="dl-small dl-muted">{MEDIA_ROLE[m.role]}</div>
                  {m.apple && <div className="dl-small dl-muted">{m.apple.label}{m.apple.state !== "verified" && m.apple.platform ? ` · checked on ${m.apple.platform}` : ""}</div>}
                  {m.attestedBy && <div className="dl-small dl-muted">The reporter also signed this file on its own.</div>}
                  {m.referencePair && (
                    <div className="row">
                      <span className="dl-small dl-muted">
                        {m.referencePair.state === "withheld" ? "The original photo is held back to protect a source" : m.referencePair.state === "revealed" ? "The original photo was made public after this was first published" : "The original photo is published alongside"}
                      </span>
                      <button type="button" className="dl-btn dl-btn--quiet" onClick={() => setComparing(m)}>
                        Compare with the original
                      </button>
                    </div>
                  )}
                </figure>
              ))}
            </section>
          )}

          {data.forecasts.length > 0 && (
            <section className="forecasts" id="forecasts" aria-label="Forecasts">
              <div className="dl-label">Predictions in this story</div>
              {data.forecasts.map((f) => (
                <div key={f.ref} className="forecast">
                  <div>“{f.statement}”</div>
                  <div className="dl-small dl-muted">
                    Made by {f.author} on {formatDate(f.madeAt)}. Due to be settled {formatDate(f.resolvesAt)}.
                    {typeof f.confidenceBps === "number" ? ` The author said they were ${(f.confidenceBps / 100).toFixed(0)} in 100 sure.` : ""}
                  </div>
                  <div className="dl-small dl-muted">Settled by checking: {f.resolutionSource}</div>
                  {f.resolution ? (
                    <div className="dl-small">
                      Settled <b>{f.resolution.outcome}</b> on {formatDate(f.resolution.resolvedAt)} by {f.resolution.resolver}, citing {f.resolution.evidenceCount} {f.resolution.evidenceCount === 1 ? "source" : "sources"}. Shown for context; not scored.
                    </div>
                  ) : (
                    <div className="dl-small dl-muted">Not settled yet.</div>
                  )}
                </div>
              ))}
            </section>
          )}

          {/* Phone: the same panel, after the story. */}
          <div className="article__mobile-panel">{panel("aside")}</div>

          <p className="dl-small dl-muted">
            <Link to="/feed">Back to the feed</Link>
          </p>
        </div>

        <aside className="article__aside" aria-label="Evidence">
          {panel("aside")}
        </aside>
      </div>

      {sheet && (
        <Sheet title="Evidence" onClose={() => setSheet(false)}>
          {panel("sheet")}
        </Sheet>
      )}

      {comparing && <Compare media={comparing} onClose={() => setComparing(null)} />}

      {challenging && <ChallengeDialog publicationRef={pub.ref} onClose={() => setChallenging(false)} />}
    </div>
  );
}

/** What a piece of media is for, in plain words. */
const MEDIA_ROLE: Record<MediaView["role"], string> = {
  primary: "Main photo or video",
  supporting: "Supporting photo or video",
  archival: "From an archive",
  illustrative: "Illustration",
};

/**
 * Brings a deep-linked section to the top of whatever scrolls it. In the
 * desktop aside, which scrolls on its own, only the aside moves and the story
 * stays put. In the page, the section stops below the sticky masthead
 * instead of under it.
 */
function scrollToSection(el: HTMLElement) {
  const aside = el.closest<HTMLElement>(".article__aside");
  if (aside) {
    aside.scrollTop += el.getBoundingClientRect().top - aside.getBoundingClientRect().top;
    return;
  }
  const masthead = document.querySelector<HTMLElement>(".masthead")?.offsetHeight ?? 0;
  window.scrollTo({ top: window.scrollY + el.getBoundingClientRect().top - masthead - 16 });
}

function ChallengeDialog({ publicationRef, onClose }: { publicationRef: string; onClose: () => void }) {
  const backend = useBackend();
  const [quote, setQuote] = useState("");
  const [basis, setBasis] = useState("");
  const [url, setUrl] = useState("");
  const [done, setDone] = useState<string | null>(null);
  const file = async () => {
    const input: ChallengeInput = { publicationRef, quote, basis, citations: url ? [{ claimIndex: 0, kind: "direct_primary", target: { type: "url", url, archive: true } }] : [] };
    const r = await backend.fileChallenge(input);
    setDone(r.ref);
  };
  return (
    <Dialog title="Challenge a passage" onClose={onClose}>
      {done ? (
        <>
          <p>Your challenge is signed and filed. It shows in the evidence whether or not the writer replies, and in your own track record.</p>
          <div className="dl-mono dl-muted">Record ID {done.slice(0, 16)}</div>
          <button type="button" className="dl-btn" onClick={onClose}>
            Close
          </button>
        </>
      ) : (
        <>
          <p className="dl-evidence__lede">A challenge is a public objection to one passage, signed with your name. You can file one without a source, but it will show that none was given. Daylight never decides who is right.</p>
          <label className="dl-field">
            <span className="dl-label">The passage, copied exactly</span>
            <textarea className="dl-textarea" style={{ minHeight: 80 }} value={quote} onChange={(e) => setQuote(e.target.value)} />
          </label>
          <label className="dl-field">
            <span className="dl-label">Why you object</span>
            <textarea className="dl-textarea" style={{ minHeight: 80 }} value={basis} onChange={(e) => setBasis(e.target.value)} />
          </label>
          <label className="dl-field">
            <span className="dl-label">Link to a source (optional; a copy is saved when you file)</span>
            <input className="dl-input" value={url} onChange={(e) => setUrl(e.target.value)} />
          </label>
          <div className="row">
            <button type="button" className="dl-btn dl-btn--primary" disabled={!quote.trim() || !basis.trim()} onClick={file}>
              Sign and file
            </button>
            <button type="button" className="dl-btn dl-btn--quiet" onClick={onClose}>
              Cancel
            </button>
          </div>
        </>
      )}
    </Dialog>
  );
}
