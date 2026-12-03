import { useState } from "react";
import { AttestationChips } from "./AttestationChips";
import { ChainRule } from "./ChainRule";
import { IdWords } from "./IdWords";
import { TrackRecord } from "./TrackRecord";
import { formatDate, formatDateTime, plural } from "./format";
import type {
  BylineStack,
  ChallengeView,
  CitationView,
  CoverageEntry,
  PillarFact,
  PillarKey,
  RecordLink,
  Score,
  TipTarget,
  TrackRecordData,
  VersionEntry,
} from "./types";

export interface EvidencePanelProps {
  score: Score;
  pillarFacts: PillarFact[];
  bylines: BylineStack[];
  trackRecord: TrackRecordData;
  history: VersionEntry[];
  citations: CitationView[];
  challenges: ChallengeView[];
  coverage: CoverageEntry[];
  tip: TipTarget;
  /** iOS: tipping opens an external browser (APP_STORE_CONFLICTS). */
  platform?: "ios" | "other";
  /** Sends the tip (or, on iOS, opens the external page). Resolves when settled. */
  onTip?: (amountUsd: number) => Promise<void>;
  /** Resolve a record link to a route. */
  hrefFor?: (link: RecordLink) => string | undefined;
  /** Route for a citation's signed target. */
  hrefForRef?: (ref: string) => string | undefined;
  /** Optional callback when the reader wants to file a challenge. */
  onFileChallenge?: () => void;
  /** Layout hint; the content is identical on both. */
  variant?: "aside" | "sheet";
}

/**
 * The eight-item evidence panel (PRODUCT_PLAN §3.2). Identical on every
 * screen size; the host decides whether it sits beside the text or under
 * the byline and in a sheet. Order and numbering are the contract.
 */
export function EvidencePanel(p: EvidencePanelProps) {
  const facts = Object.fromEntries(p.pillarFacts.map((f) => [f.pillar, f])) as Partial<Record<PillarKey, PillarFact>>;
  return (
    <div className={"dl-evidence" + (p.variant === "sheet" ? " dl-evidence--sheet" : "")} aria-label="Evidence panel">
      <section className="dl-evidence__item" id="evidence-1" aria-labelledby="evidence-1-h">
        <h3 id="evidence-1-h" className="dl-evidence__h">
          <span className="dl-evidence__n">1</span> What was checked
        </h3>
        <ChainRule score={p.score} facts={facts} />
        <p className="dl-evidence__lede">Daylight checks how this story was made and recorded. Whether it is right is yours to judge. Tap any part to see what was found.</p>
      </section>

      <section className="dl-evidence__item" id="evidence-2" aria-labelledby="evidence-2-h">
        <h3 id="evidence-2-h" className="dl-evidence__h">
          <span className="dl-evidence__n">2</span> Who wrote it
        </h3>
        {p.bylines.map((b) => (
          <div key={b.identityId} className="dl-evidence__byline">
            <div className="dl-evidence__name">
              {b.displayName}
              {b.outlet ? <span className="dl-muted"> · {b.outlet}</span> : null}
              <span className="dl-evidence__level"> · {b.level} of 5 identity checks</span>
            </div>
            <AttestationChips stack={b} />
            {b.chips.length === 0 && b.machineAttestations.length === 0 && (
              <p className="dl-evidence__lede">No one has vouched for this person yet.</p>
            )}
          </div>
        ))}
      </section>

      <section className="dl-evidence__item" id="evidence-3" aria-labelledby="evidence-3-h">
        <h3 id="evidence-3-h" className="dl-evidence__h">
          <span className="dl-evidence__n">3</span> Track record
        </h3>
        <TrackRecord data={p.trackRecord} subject={p.bylines.map((b) => b.displayName).join(", ")} hrefFor={p.hrefFor} />
      </section>

      <section className="dl-evidence__item" id="evidence-4" aria-labelledby="evidence-4-h">
        <h3 id="evidence-4-h" className="dl-evidence__h">
          <span className="dl-evidence__n">4</span> Dawnline · Edit history
        </h3>
        <History history={p.history} />
      </section>

      <section className="dl-evidence__item" id="evidence-5" aria-labelledby="evidence-5-h">
        <h3 id="evidence-5-h" className="dl-evidence__h">
          <span className="dl-evidence__n">5</span> Sources
        </h3>
        <Citations citations={p.citations} hrefForRef={p.hrefForRef} />
      </section>

      <section className="dl-evidence__item" id="evidence-6" aria-labelledby="evidence-6-h">
        <h3 id="evidence-6-h" className="dl-evidence__h">
          <span className="dl-evidence__n">6</span> Challenges and replies
        </h3>
        <Challenges challenges={p.challenges} hrefForRef={p.hrefForRef} onFileChallenge={p.onFileChallenge} />
      </section>

      <section className="dl-evidence__item" id="evidence-7" aria-labelledby="evidence-7-h">
        <h3 id="evidence-7-h" className="dl-evidence__h">
          <span className="dl-evidence__n">7</span> Other coverage
        </h3>
        <Coverage coverage={p.coverage} hrefForRef={p.hrefForRef} />
      </section>

      <section className="dl-evidence__item" id="evidence-8" aria-labelledby="evidence-8-h">
        <h3 id="evidence-8-h" className="dl-evidence__h">
          <span className="dl-evidence__n">8</span> Tip
        </h3>
        <TipFlow tip={p.tip} platform={p.platform ?? "other"} onTip={p.onTip} />
      </section>
    </div>
  );
}

function reasonLabel(r: VersionEntry["reason"]): string {
  switch (r) {
    case "correction":
      return "Correction";
    case "update":
      return "Update";
    case "retraction":
      return "Retraction";
    case "rollback":
      return "Rollback";
    case "style":
      return "Style";
    default:
      return "First version";
  }
}

export function History({ history }: { history: VersionEntry[] }) {
  const [openRef, setOpenRef] = useState<string | null>(history[0]?.ref ?? null);
  if (history.length === 0) return <p className="dl-evidence__lede">No versions yet.</p>;
  const corrections = history.filter((v) => v.reason === "correction").length;
  const forks = new Set(history.filter((v) => v.forked && v.parentRef).map((v) => v.parentRef)).size;
  return (
    <div className="dl-history">
      <p className="dl-evidence__lede">
        {plural(history.length, "version")}, {plural(corrections, "correction")}
        {forks > 0 ? `, ${plural(forks, "split", "splits")}` : ""}. Every change is signed and says why it was made. Earlier versions stay readable.
      </p>
      <ol className="dl-history__list">
        {history.map((v) => {
          const open = openRef === v.ref;
          return (
            <li key={v.ref} className="dl-history__item">
              <button type="button" className="dl-history__head" aria-expanded={open} onClick={() => setOpenRef(open ? null : v.ref)}>
                <span className="dl-history__v">{v.branch ? "Side version" : `Version ${v.version}`}</span>
                <span className="dl-label">{reasonLabel(v.reason)}</span>
                <span className="dl-history__when">{formatDateTime(v.publishedAt)}</span>
              </button>
              {v.note && <p className="dl-history__note">“{v.note}” <span className="dl-muted">— signed by {v.author}</span></p>}
              {!v.linkIntact && <p className="dl-small">This version's link to the one before it failed its check.</p>}
              {v.forked && (
                <p className="dl-small dl-muted">
                  Split: the writers published two different edits of the same earlier version. Different readers may have seen different versions; both are listed here.
                </p>
              )}
              {v.witnessedAt !== undefined && (
                <p className="dl-small dl-muted">
                  First seen by someone outside the byline on {formatDateTime(v.witnessedAt)} ({plural(v.witnessCount ?? 0, "signed receipt")}).
                </p>
              )}
              {v.timeConflict && <p className="dl-small dl-muted">Its date is earlier than the first time anyone outside the byline saw it.</p>}
              {(v.referenceEvents ?? []).map((e) => (
                <p key={e} className="dl-small dl-muted">
                  {e === "reference_withheld"
                    ? "The original photo is held back to protect a source. Its fingerprint was published, so it can be matched if it is made public."
                    : "The original photo was made public, and it matches the fingerprint published earlier."}
                </p>
              ))}
              {open && v.diff.length > 0 && (
                <div className="dl-diff" aria-label={`Changes in version ${v.version}`}>
                  {v.diff.map((d, i) => (
                    <div key={i} className={"dl-diff__line dl-diff__line--" + (d.tag === "+" ? "add" : d.tag === "-" ? "del" : "same")}>
                      <span className="dl-mono dl-diff__tag">{d.tag === "=" ? "·" : d.tag}</span>
                      <span>{d.text}</span>
                    </div>
                  ))}
                </div>
              )}
              <div className="dl-mono dl-muted dl-history__ref">Record ID {v.ref.slice(0, 16)}</div>
            </li>
          );
        })}
      </ol>
    </div>
  );
}

/** What a citation kind is called on screen (docs/PLAIN_WORDS.md). */
export function citationKindLabel(k: CitationView["kind"]): string {
  switch (k) {
    case "direct_primary":
      return "Original source";
    case "archival":
      return "Archived copy";
    case "secondary":
      return "Second-hand source";
    case "quote_attribution":
      return "Quote";
    case "data_source":
      return "Data";
  }
}

export function Citations({ citations, hrefForRef }: { citations: CitationView[]; hrefForRef?: (ref: string) => string | undefined }) {
  if (citations.length === 0) return <p className="dl-evidence__lede">This story cites no sources.</p>;
  return (
    <ol className="dl-cites">
      {citations.map((c) => {
        const r = c.resolution;
        let where: React.ReactNode;
        switch (r.type) {
          case "signed_primary": {
            const href = hrefForRef?.(r.ref) ?? r.href;
            where = (
              <>
                Links to a <b>signed original</b> from {r.publisher}: {href ? <a href={href}>{r.title}</a> : r.title}
                <IdWords words={r.publisherFourWords} whose="publisher" />
              </>
            );
            break;
          }
          case "signed_publication": {
            const href = hrefForRef?.(r.ref) ?? r.href;
            where = (
              <>
                Links to a <b>signed story</b> by {r.byline}: {href ? <a href={href}>{r.title}</a> : r.title}
              </>
            );
            break;
          }
          case "archived_hash":
            where = (
              <>
                A web page, with a <b>saved copy</b> of {r.url} from when this was published.
              </>
            );
            break;
          case "asset_hash":
            where = (
              <>
                Links to a <b>stored document</b>{r.mime ? ` (${r.mime})` : ""}.
              </>
            );
            break;
          case "url_only":
            where = (
              <>
                A web page with <b>no saved copy</b>: {r.url}.
              </>
            );
            break;
        }
        return (
          <li key={c.index} className="dl-cites__item">
            {/* The label heads its own item; below the quote it read as the next item's title. */}
            <div className="dl-label">
              {citationKindLabel(c.kind)}
              {c.selfCitation ? " · the writer's own work" : ""}
              {" · "}
              {c.resolved === true ? "found and matched" : c.resolved === false ? "could not be found" : "not checked yet"}
            </div>
            <div className="dl-cites__claim">“{c.claim}”</div>
            <div className="dl-small dl-muted">{where}</div>
          </li>
        );
      })}
    </ol>
  );
}

export function Challenges({
  challenges,
  hrefForRef,
  onFileChallenge,
}: {
  challenges: ChallengeView[];
  hrefForRef?: (ref: string) => string | undefined;
  onFileChallenge?: () => void;
}) {
  return (
    <div className="dl-challenges">
      {challenges.length === 0 ? (
        <p className="dl-evidence__lede">No one has challenged this version.</p>
      ) : (
        <ol className="dl-challenges__list">
          {challenges.map((c) => (
            <li key={c.ref} className="dl-challenges__item">
              <div className="dl-label">
                {c.challenger.displayName} challenged this on {formatDate(c.filedAt)} ·{" "}
                {c.citationCount > 0 ? `cites ${plural(c.citationCount, "source")}` : "no sources given"}
              </div>
              <blockquote className="dl-challenges__quote">“{c.quote}”</blockquote>
              <IdWords words={c.challenger.fourWords} />
              <p className="dl-small">{c.basis}</p>
              {c.response ? (
                <div className="dl-challenges__response">
                  <div className="dl-label">{c.response.author} replied on {formatDate(c.response.respondedAt)}</div>
                  {c.response.disposition.kind === "accepted" && (
                    <p className="dl-small">
                      Accepted. A correction was published
                      {(() => {
                        const d = c.response.disposition;
                        const href = hrefForRef?.(d.correctionRef) ?? d.correctionHref;
                        return href ? (
                          <>
                            {" "}
                            (<a href={href}>see the correction</a>).
                          </>
                        ) : (
                          <> ({d.correctionRef.slice(0, 12)}).</>
                        );
                      })()}
                    </p>
                  )}
                  {c.response.disposition.kind === "disputed" && (
                    <p className="dl-small">
                      Disagreed, citing {plural(c.response.disposition.citationCount, "source")}: {c.response.disposition.basis}
                    </p>
                  )}
                  {c.response.disposition.kind === "acknowledged" && <p className="dl-small">Seen by the writer. They have not yet said whether they agree.</p>}
                </div>
              ) : (
                <p className="dl-small dl-muted">No reply yet. The challenge stays visible either way.</p>
              )}
            </li>
          ))}
        </ol>
      )}
      {onFileChallenge && (
        <button type="button" className="dl-btn" onClick={onFileChallenge}>
          Challenge a passage
        </button>
      )}
    </div>
  );
}

export function Coverage({ coverage, hrefForRef }: { coverage: CoverageEntry[]; hrefForRef?: (ref: string) => string | undefined }) {
  if (coverage.length === 0) return <p className="dl-evidence__lede">No other story cites the same original documents yet.</p>;
  return (
    <div className="dl-coverage">
      <p className="dl-evidence__lede">Other stories that cite the same original documents. Listed for context, not as recommendations.</p>
      {coverage.map((entry) => {
        const psHref = hrefForRef?.(entry.primarySource.ref) ?? entry.primarySource.href;
        return (
          <div key={entry.primarySource.ref} className="dl-coverage__group">
            <div className="dl-coverage__source">
              <span className="dl-label">Original document from {entry.primarySource.publisher}</span>
              <div>{psHref ? <a href={psHref}>{entry.primarySource.title}</a> : entry.primarySource.title}</div>
            </div>
            <ul className="dl-coverage__list">
              {entry.citedBy.map((c) => {
                const href = hrefForRef?.(c.ref) ?? c.href;
                return (
                  <li key={c.ref}>
                    {href ? <a href={href}>{c.title}</a> : c.title}
                    <span className="dl-small dl-muted">
                      {" "}
                      — {c.byline}
                      {c.outlet ? `, ${c.outlet}` : ""}
                    </span>
                  </li>
                );
              })}
            </ul>
          </div>
        );
      })}
    </div>
  );
}

const SUGGESTED = [5, 15, 50];

export function TipFlow({ tip, platform, onTip }: { tip: TipTarget; platform: "ios" | "other"; onTip?: (amountUsd: number) => Promise<void> }) {
  const [open, setOpen] = useState(false);
  const [amount, setAmount] = useState<number>(15);
  const [custom, setCustom] = useState("");
  const [state, setState] = useState<"idle" | "sending" | "sent" | "failed">("idle");
  const [error, setError] = useState<string | null>(null);
  const many = tip.recipients.length > 1;
  const name = many ? tip.recipients.map((r) => r.displayName).join(", ") : tip.recipients[0]?.displayName ?? "the reporter";

  const value = custom.trim() ? Number(custom) : amount;
  const valid = Number.isFinite(value) && value > 0;

  const send = async () => {
    if (!valid || !onTip) return;
    setState("sending");
    setError(null);
    try {
      await onTip(value);
      setState("sent");
    } catch (e) {
      setState("failed");
      setError(e instanceof Error ? e.message : String(e));
    }
  };

  if (!open) {
    return (
      <button type="button" className="dl-btn dl-btn--quiet" onClick={() => setOpen(true)}>
        {many ? "Tip a reporter" : "Tip this reporter"}
      </button>
    );
  }

  return (
    <div className="dl-tip" aria-label="Tip a reporter">
      <div className="dl-tip__head">
        <div>
          <div className="dl-label">Tip a reporter</div>
          <div className="dl-tip__to">To {name}, directly. Daylight takes nothing.</div>
        </div>
        <div className="dl-tip__fee dl-label">● 0% fee</div>
      </div>
      <ul className="dl-tip__recipients">
        {tip.recipients.map((r) => (
          <li key={r.identityId}>
            <span>{r.displayName}</span>
            <span className="dl-mono dl-muted">
              {r.wallet}
              {many ? ` · ${(r.shareBps / 100).toFixed(0)}%` : ""}
            </span>
          </li>
        ))}
      </ul>
      {state === "sent" ? (
        <p className="dl-tip__sent">Sent.</p>
      ) : (
        <>
          <div className="dl-tip__amounts" role="group" aria-label="Amount">
            {SUGGESTED.map((a) => (
              <button
                key={a}
                type="button"
                className={"dl-btn" + (a === 15 ? " dl-tip__default" : "")}
                aria-pressed={!custom && amount === a}
                onClick={() => {
                  setAmount(a);
                  setCustom("");
                }}
              >
                ${a}
              </button>
            ))}
            <label className="dl-tip__custom">
              <span className="dl-label">Other amount</span>
              <input className="dl-input" inputMode="decimal" value={custom} onChange={(e) => setCustom(e.target.value)} aria-label="Custom amount in dollars" placeholder="___" />
            </label>
          </div>
          <p className="dl-evidence__lede">
            Arrives in about 2 seconds. Daylight takes nothing; the payment network charges about 2 cents.
          </p>
          {platform === "ios" ? (
            <p className="dl-small dl-muted">On iOS this opens the tipping page in your browser; the payment completes there.</p>
          ) : null}
          <div className="dl-tip__actions">
            <button type="button" className="dl-btn dl-btn--primary" disabled={!valid || state === "sending" || !onTip} onClick={send}>
              {platform === "ios" ? "Open tipping page" : state === "sending" ? "Sending" : `Send $${valid ? value : "—"}`}
            </button>
            <button type="button" className="dl-btn dl-btn--quiet" onClick={() => setOpen(false)}>
              Not now
            </button>
          </div>
          {state === "sending" && <p className="dl-small dl-muted">Sending…</p>}
          {state === "failed" && <p className="dl-small">The tip did not go through: {error}</p>}
        </>
      )}
    </div>
  );
}
