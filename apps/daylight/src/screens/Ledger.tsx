import { Link, useParams } from "react-router-dom";
import { IdWords, formatDateTime } from "@daylight/ui";
import { useBackend } from "../backend";
import { useAsync } from "../components/useAsync";
import { LEDGER_LABEL } from "../lib/provenance";

/**
 * An identity's ledger (NORTH_STAR §A8): every publication, edit,
 * correction, retraction, withheld or revealed reference, fork, timestamp
 * conflict and claim flag this device holds, in time order. Plain counts,
 * no ranking, no grade. Browsing it is local and never recorded.
 */
export function Ledger() {
  const { id = "" } = useParams();
  const backend = useBackend();
  const { data, error, loading } = useAsync(() => backend.identityLedger(id), [id]);
  if (loading) return <div className="page dl-muted">Loading…</div>;
  if (error || !data) return <div className="page dl-muted">{error ?? "We couldn't find this person's record."}</div>;
  const counts = Object.entries(data.counts).sort(([a], [b]) => a.localeCompare(b));
  return (
    <div className="page stack">
      <div>
        <div className="dl-eyebrow">Publishing record</div>
        <h1 className="article__title">{data.displayName}</h1>
        <IdWords words={data.fourWords} />
      </div>
      <p className="dl-small dl-muted">
        Everything saved on this device that this person signed or is named on, newest first. Counts are plain facts: a correction can mean care as easily as carelessness. You decide.
      </p>
      <div className="ledger__counts" aria-label="Counts">
        {counts.length === 0 ? (
          <span className="dl-small dl-muted">Nothing saved on this device yet.</span>
        ) : (
          counts.map(([k, n]) => (
            <span key={k} className="dl-small">
              <b>{n}</b> {LEDGER_LABEL[k] ?? k}
            </span>
          ))
        )}
      </div>
      <ol className="stack stack--tight" style={{ listStyle: "none", padding: 0, margin: 0 }} aria-label="Events">
        {data.events.map((e, i) => (
          <li key={`${e.ref}-${e.kind}-${i}`} className="ledger__event">
            <div className="row">
              <span className="dl-label">{LEDGER_LABEL[e.kind] ?? e.kind}</span>
              <span className="dl-small dl-muted">{formatDateTime(e.at)}</span>
            </div>
            <Link to={`/article/${e.ref}`}>{e.title}</Link>
            <span className="dl-small dl-muted">{e.detail}</span>
          </li>
        ))}
      </ol>
    </div>
  );
}
