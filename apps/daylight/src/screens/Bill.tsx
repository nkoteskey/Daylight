import { useId, useState } from "react";
import { Link, Navigate, useLocation, useParams } from "react-router-dom";
import { BILL_PILLAR_EXPLAIN, ChainRule, type PillarFact, type PillarKey } from "@daylight/ui";
import { useBackend } from "../backend";
import type { BillVersionView, BillView } from "../backend/Backend";
import { useAsync } from "../components/useAsync";
import { ExternalLink } from "../components/ExternalLink";
import { SAMPLE_MEASURE_ROUTE, legacyBillRoute, measurePath, routeFromPathname } from "../civicRoutes";

/**
 * Civic layer — one bill, rendered as receipts (ADR-0020,
 * `docs/DESIGN_CONTRACT_CIVIC.md`).
 *
 * Hostile reader standard: show, don't characterise; one number, one
 * source; symmetry on display; no conclusions. Every figure on this
 * page links to the document it came from. The score is the bill
 * Daylight Score (same five locked pillars, same chain rule, ADR-0021).
 */
export function Bill() {
  const { pathname } = useLocation();
  const id = routeFromPathname(pathname) || SAMPLE_MEASURE_ROUTE;
  const backend = useBackend();
  const { data, error, loading } = useAsync(() => backend.bill(id), [id]);
  if (loading) return <div className="page">Loading from this device.</div>;
  if (error || !data) return <div className="page dl-muted">{error ?? "Not found."}</div>;
  return <BillPage bill={data} />;
}

/** `/bill/119-hr-1` (the old US route) → `/measure/…` (ADR-0023 §6). */
export function LegacyBillRedirect() {
  const { id = "" } = useParams();
  const route = legacyBillRoute(id);
  return <Navigate to={route ? measurePath(route) : "/feed"} replace />;
}

/** "Congress ID (bioguide)" for the US scheme; otherwise the scheme's own name. */
function personIdLabel(scheme: string): string {
  return scheme === "bioguide" ? "Congress ID (bioguide)" : `ID (${scheme.replace(/_/g, " ")})`;
}

/** A record's link, named by where it opens ("Congress.gov", "House vote 145"). */
function Source({ url, label }: { url: string; label?: string }) {
  return (
    <span className="dl-small">
      <ExternalLink url={url}>{label}</ExternalLink>
    </span>
  );
}

function shortHash(h: string): string {
  return h.length > 16 ? `${h.slice(0, 8)}…${h.slice(-8)}` : h;
}

/** `reported_by_committee` → "Reported by committee": record kinds read as words. */
function kindWords(kind: string): string {
  const w = kind.replace(/_/g, " ");
  return w.charAt(0).toUpperCase() + w.slice(1);
}

export function BillPage({ bill }: { bill: BillView }) {
  const facts = Object.fromEntries(bill.facts.map((f) => [f.pillar, f])) as Partial<Record<PillarKey, PillarFact>>;
  const seat = bill.sponsor?.seat ?? null;
  const personIds = Object.entries(bill.sponsor?.personIds ?? {});
  return (
    <div className="page stack">
      <div className="page__head">
        <div className="dl-label">Civic · Bill · {bill.citation}</div>
        <h1 className="article__title">{bill.title}</h1>
        <p className="dl-small dl-muted" style={{ margin: 0 }}>
          {bill.sponsor
            ? // Congress.gov names already carry "[R-TX-19]"; don't say it twice.
              `Sponsored by ${bill.sponsor.name}${bill.sponsor.name.includes("[") ? "" : ` (${[bill.sponsor.party, seat].filter(Boolean).join(", ")})`}`
            : "No sponsor listed in the record"}
        </p>
        {bill.policyArea && <p className="dl-small dl-muted" style={{ margin: 0 }}>Policy area: {bill.policyArea}</p>}
        <p className="dl-small" style={{ margin: 0 }}>
          <ExternalLink url={bill.sourceUrl}>Read the bill on Congress.gov</ExternalLink>
        </p>
        {bill.sponsor && personIds.length > 0 && (
          <details className="article__tech">
            <summary>Technical details</summary>
            {personIds.map(([scheme, value]) => (
              <div key={scheme} className="dl-small dl-muted">
                Sponsor's {personIdLabel(scheme)}: <span className="dl-mono">{value}</span>
              </div>
            ))}
          </details>
        )}
      </div>

      <section className="stack stack--tight" aria-label="Daylight Score">
        <div className="dl-label">Daylight Score · bill</div>
        <ChainRule score={bill.score} scale="hero" facts={facts} explain={BILL_PILLAR_EXPLAIN} ariaName="Bill Daylight Score" />
        <p className="dl-small dl-muted">For a bill, the Score shows how well its paper trail is kept: copied from the official record, saved, signed, every draft compared, every document linked. It does not say whether the bill is good or bad.</p>
      </section>

      <section className="stack stack--tight" aria-label="What moved">
        <div className="row row--between">
          <span className="dl-label">What moved</span>
          <span className="dl-small dl-muted">“Early” means there's still time to weigh in</span>
        </div>
        {bill.alerts.length === 0 ? (
          <span className="dl-small dl-muted">Nothing tracked has happened in the record yet.</span>
        ) : (
          <ol className="stack stack--tight" style={{ listStyle: "none", padding: 0, margin: 0 }}>
            {bill.alerts.map((a, i) => (
              <li key={`${a.kind}-${i}`} className="ledger__event">
                <div className="row">
                  <span className="dl-small dl-muted">{a.occurredOn}</span>
                  <span className="dl-label">{kindWords(a.kind)}</span>
                  {a.early && <span className="dl-label">Early</span>}
                </div>
                <span>
                  {a.headline} <Source url={a.sourceUrl} />
                </span>
              </li>
            ))}
          </ol>
        )}
      </section>

      <section className="stack stack--tight" aria-label="Verified constituents">
        <div className="row row--between">
          <span className="dl-label">Verified constituents</span>
          <span className="dl-small dl-muted">Counts only, no names</span>
        </div>
        {bill.counts.length === 0 && <span className="dl-small dl-muted">No verified counts are held for this bill yet.</span>}
        {bill.counts.map((c) => (
          <div key={c.district} className="stack stack--tight" data-testid="district-count">
            <div className="dl-label">{c.district}</div>
            <div className="article__title" aria-label="Verified total">
              {c.verifiedTotal.toLocaleString("en-US")}
            </div>
            <div className="dl-label">verified constituents</div>
            <div className="row">
              <span>
                <b>{c.support.toLocaleString("en-US")}</b> support · {c.pledgedSupport.toLocaleString("en-US")} pledged to vote on it
              </span>
              <span>
                <b>{c.oppose.toLocaleString("en-US")}</b> oppose · {c.pledgedOppose.toLocaleString("en-US")} pledged to vote on it
              </span>
            </div>
            <div className="dl-small dl-muted">
              {c.rejectedTotal.toLocaleString("en-US")} {c.rejectedTotal === 1 ? "stance" : "stances"} not counted, because {c.rejectedTotal === 1 ? "it" : "they"} couldn't be checked or a newer one replaced {c.rejectedTotal === 1 ? "it" : "them"} · signed through {c.signingPath}
            </div>
          </div>
        ))}
      </section>

      <section className="stack stack--tight" aria-label="Text versions">
        <div className="row row--between">
          <span className="dl-label">Text versions</span>
          <span className="dl-small dl-muted">Open a version to see every line that changed</span>
        </div>
        {bill.versions.map((v, i) => (
          <VersionRow key={`${i}-${v.textHash}`} billId={bill.id} index={i} version={v} />
        ))}
      </section>

      <section className="stack stack--tight" aria-label="On the record">
        <div className="row row--between">
          <span className="dl-label">On the record</span>
          <span className="dl-small dl-muted">What was said, next to how they voted</span>
        </div>
        {bill.ledger.length === 0 ? (
          <span className="dl-small dl-muted">No public commitments recorded yet.</span>
        ) : (
          bill.ledger.map((r, i) => (
            <div key={i} className="ledger__event">
              <div className="dl-label">Said</div>
              <div>{r.who}</div>
              <blockquote style={{ margin: 0 }}>“{r.text}”</blockquote>
              <div className="dl-small dl-muted">
                {r.madeOn} · <Source url={r.sourceUrl} />
              </div>
              <div className="dl-label">Vote</div>
              {r.vote ? (
                <div className="dl-small">
                  <b>{kindWords(r.vote.position)}</b> · {r.vote.votedOn} · {r.vote.question} <Source url={r.vote.rollCallUrl} />
                </div>
              ) : (
                <div className="dl-small dl-muted">No recorded vote yet</div>
              )}
              <div className="dl-small">{r.matched == null ? "No stated position to compare" : r.matched ? "vote matched the commitment: yes" : "vote matched the commitment: no"}</div>
            </div>
          ))
        )}
      </section>

      <section className="stack stack--tight" aria-label="Primary sources">
        <div className="dl-label">Primary sources</div>
        {bill.primarySources.map((p) => (
          <div key={p.url} className="row dl-small">
            <ExternalLink url={p.url}>{p.title}</ExternalLink>
            <span className="dl-muted">{kindWords(p.kind)}</span>
          </div>
        ))}
      </section>

      <section className="stack stack--tight" aria-label="Official actions">
        {/* "What moved" already lists the steps that matter; the full list,
            procedural steps included, stays one tap away. */}
        <details className="article__tech">
          <summary>
            Every official action, word for word ({bill.actions.length})
          </summary>
          <div className="stack stack--tight">
            {bill.actions.map((a, i) => (
              <div key={i} className="row dl-small">
                <span className="dl-muted">{a.date}</span>
                <span>
                  {a.text}
                  {a.committee ? ` · ${a.committee}` : ""} <Source url={a.sourceUrl} />
                </span>
              </div>
            ))}
          </div>
        </details>
      </section>

      <section className="stack stack--tight" aria-label="About this record">
        <div className="dl-label">About this record</div>
        {bill.notes.map((n, i) => (
          <p key={i} className="dl-small dl-muted" style={{ margin: 0 }}>
            {n}
          </p>
        ))}
        <p className="dl-small dl-muted" style={{ margin: 0 }}>
          Context notes, when any, sit apart from the score and are labelled “context”, never “disputed”. <Link to="/feed">Back to the feed</Link>.
        </p>
      </section>
    </div>
  );
}

/** "1 line added, 0 removed, in 1 place": the diff size in words. */
function changeSize(added: number, removed: number, places: number): string {
  return `${added} ${added === 1 ? "line" : "lines"} added, ${removed} removed, in ${places} ${places === 1 ? "place" : "places"}`;
}

/** Changes shown at a time; a long bill opens without rendering every line at once. */
const CHANGES_PER_STEP = 20;

/** One text version: its receipts, and on request every line it changed. */
function VersionRow({ billId, index, version: v }: { billId: string; index: number; version: BillVersionView }) {
  const [open, setOpen] = useState(false);
  const panelId = useId();
  const changed = v.linesAdded != null;
  return (
    <div className="ledger__event">
      <div className="row">
        <span>{v.label}</span>
        <span className="dl-small dl-muted">{v.date ?? "—"}</span>
      </div>
      <div className="row dl-small dl-muted">
        <span>{changed ? changeSize(v.linesAdded ?? 0, v.linesRemoved ?? 0, v.hunks ?? 0) : "First version"}</span>
        <span>{v.stored ? "Saved" : "Not saved"}</span>
        <span>{v.signed ? "Signed" : "Not signed"}</span>
        <Source url={v.sourceUrl} label="Read this draft" />
      </div>
      {v.officialSigner && (
        <div className="dl-small" data-testid="official-signature">
          Signed by the {v.officialSigner}
          {v.officialSignedOn ? ` on ${v.officialSignedOn}` : ""}
          {v.officialPdfUrl ? (
            <>
              {" "}
              <Source url={v.officialPdfUrl} label="Official PDF" />
            </>
          ) : null}
        </div>
      )}
      <details className="article__tech">
        <summary>Technical details</summary>
        <div className="dl-small dl-muted">
          {v.code ? <>Version code: <span className="dl-mono">{v.code}</span> · </> : null}
          Text fingerprint (BLAKE3):{" "}
          <span className="dl-mono" title={v.textHash}>
            {shortHash(v.textHash)}
          </span>
          {v.signed ? " · signed with ML-DSA-65" : ""}
        </div>
      </details>
      {changed && (
        <>
          <button type="button" className="dl-btn dl-btn--quiet bill__changes-toggle" aria-expanded={open} aria-controls={panelId} onClick={() => setOpen(!open)}>
            {open ? "Hide what changed" : "Show what changed"}
          </button>
          <div id={panelId} hidden={!open}>
            {open && <VersionChanges billId={billId} index={index} />}
          </div>
        </>
      )}
    </div>
  );
}

/**
 * Every removed and added line between a version and the one before it,
 * verbatim, with both hashes so the comparison can be checked. Loaded
 * only when opened. No summary and no characterisation: the lines are
 * the receipt.
 */
function VersionChanges({ billId, index }: { billId: string; index: number }) {
  const backend = useBackend();
  const { data, error, loading } = useAsync(() => backend.billVersionDiff(billId, index), [billId, index]);
  const [shown, setShown] = useState(CHANGES_PER_STEP);
  if (loading) return <p className="dl-small dl-muted">Loading both texts from this device.</p>;
  if (error || !data) return <p className="dl-small dl-muted">{error ?? "The texts of these versions aren't saved on this device."}</p>;
  const rest = data.hunks.length - shown;
  return (
    <div className="stack stack--tight bill__changes">
      <p className="dl-small dl-muted">Compared with {data.fromLabel}.</p>
      <details className="article__tech">
        <summary>Technical details</summary>
        <div className="dl-small dl-muted">
          Text fingerprints (BLAKE3), so anyone can check the comparison:{" "}
          <span className="dl-mono" title={data.fromHash}>
            {shortHash(data.fromHash)}
          </span>{" "}
          →{" "}
          <span className="dl-mono" title={data.toHash}>
            {shortHash(data.toHash)}
          </span>
        </div>
      </details>
      {data.hunks.length === 0 && <p className="dl-small dl-muted">No lines changed.</p>}
      {data.hunks.slice(0, shown).map((h, i) => (
        <div key={i} className="dl-diff" role="group" aria-label={`Change ${i + 1} of ${data.hunks.length}`}>
          {h.section && <div className="dl-small"><b>{h.section}</b></div>}
          <div className="dl-small dl-muted">
            Earlier text line {h.oldStart} · this text line {h.newStart}
          </div>
          {h.removed.map((t, k) => (
            <ChangedLine key={`r${k}`} kind="del" text={t} />
          ))}
          {h.added.map((t, k) => (
            <ChangedLine key={`a${k}`} kind="add" text={t} />
          ))}
        </div>
      ))}
      {rest > 0 && (
        <button type="button" className="dl-btn" onClick={() => setShown(shown + CHANGES_PER_STEP)}>
          Show {Math.min(rest, CHANGES_PER_STEP)} more changes ({rest} not shown)
        </button>
      )}
    </div>
  );
}

function ChangedLine({ kind, text }: { kind: "add" | "del"; text: string }) {
  return (
    <div className={`dl-diff__line dl-diff__line--${kind}`}>
      <span className="dl-mono dl-diff__tag" aria-hidden="true">
        {kind === "add" ? "+" : "−"}
      </span>
      <span>
        <span className="dl-visually-hidden">{kind === "add" ? "Added: " : "Removed: "}</span>
        {text}
      </span>
    </div>
  );
}
