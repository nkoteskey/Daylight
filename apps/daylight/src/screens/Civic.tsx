import { useMemo, useState } from "react";
import { Link } from "react-router-dom";
import { useBackend } from "../backend";
import type { CivicListView, CivicRefreshView, MeasureRow } from "../backend/Backend";
import { useAsync } from "../components/useAsync";
import { measurePath } from "../civicRoutes";

/**
 * Civic tab: bills this device fetched from govinfo.gov, newest official
 * action first (ADR-0025; `docs/DESIGN_CONTRACT_CIVIC.md`).
 *
 * The list is the record's own words: citation, title, the latest
 * official action and its date. No ranking beyond date, no summary,
 * no verdict. The place picker filters on this device; nothing about
 * it is sent anywhere.
 */
export function Civic() {
  const backend = useBackend();
  const { data, error, loading, reload } = useAsync(() => backend.civicList(), []);
  if (loading && !data) return <div className="page">Loading from this device.</div>;
  if (error || !data) return <div className="page dl-muted">{error ?? "Not found."}</div>;
  return <CivicPage list={data} onChanged={reload} />;
}

/** `ocd-division/country:us/state:ca` → "California, United States"-ish
 *  plain names for the few places we know; otherwise the id's last part. */
export function placeName(division: string): string {
  if (division === "ocd-division/country:us") return "United States (Congress)";
  const last = division.split("/").pop() ?? division;
  const [kind, id] = last.split(":");
  return id ? `${id.toUpperCase()} (${kind.replace(/_/g, " ")})` : division;
}

const EVERYWHERE = "";

function CivicPage({ list, onChanged }: { list: CivicListView; onChanged: () => void }) {
  const backend = useBackend();
  const [place, setPlace] = useState(EVERYWHERE);
  const [refreshing, setRefreshing] = useState(false);
  const [result, setResult] = useState<CivicRefreshView | null>(null);
  const places = useMemo(() => Array.from(new Set(list.rows.map((r) => r.division))).sort(), [list.rows]);
  const rows = place === EVERYWHERE ? list.rows : list.rows.filter((r) => r.division === place);
  const routes = new Set(rows.map((r) => r.route));
  const alerts = list.alerts.filter((a) => routes.has(a.route)).slice(0, 10);

  const refresh = async () => {
    setRefreshing(true);
    try {
      setResult(await backend.civicRefresh());
      onChanged();
    } catch (e) {
      setResult({ measures: 0, problems: [e instanceof Error ? e.message : String(e)] });
    } finally {
      setRefreshing(false);
    }
  };

  return (
    <div className="page stack">
      <div className="page__head">
        <div className="dl-label">Civic</div>
        <h1 className="article__title">Bills</h1>
        <p className="dl-small dl-muted" style={{ margin: 0 }}>
          Newest official action first, copied from {list.source}.
        </p>
      </div>

      <div className="row row--between">
        {places.length > 1 ? (
          <label className="dl-small">
            Place{" "}
            <select value={place} onChange={(e) => setPlace(e.target.value)}>
              <option value={EVERYWHERE}>Everywhere</option>
              {places.map((p) => (
                <option key={p} value={p}>
                  {placeName(p)}
                </option>
              ))}
            </select>
          </label>
        ) : (
          <span className="dl-small dl-muted">{places.length === 1 ? placeName(places[0]) : ""}</span>
        )}
        <button type="button" className="dl-btn dl-btn--quiet" onClick={refresh} disabled={refreshing}>
          {refreshing ? "Checking…" : "Check for new bills"}
        </button>
      </div>
      <p className="dl-small dl-muted" style={{ margin: 0 }}>
        Checking downloads the newest bills from {list.source} all at once. That site sees your IP address, not which bill you open.
        {list.checkedOn ? ` Last checked ${list.checkedOn}.` : ""}
      </p>
      {result && (
        <div className="dl-small dl-muted" role="status">
          {result.measures === 0 ? "Nothing new." : `${result.measures} new or updated.`}
          {result.problems.map((p) => (
            <div key={p}>{p}</div>
          ))}
        </div>
      )}

      {alerts.length > 0 && (
        <section className="stack stack--tight" aria-label="What moved">
          <div className="row row--between">
            <span className="dl-label">What moved</span>
            <span className="dl-small dl-muted">Worked out on this device</span>
          </div>
          <ol className="stack stack--tight" style={{ listStyle: "none", padding: 0, margin: 0 }}>
            {alerts.map((a, i) => (
              <li key={`${a.route}-${a.kind}-${i}`} className="ledger__event">
                <div className="row">
                  <span className="dl-small dl-muted">{a.occurredOn}</span>
                  <Link to={measurePath(a.route)} className="dl-label">
                    {a.citation}
                  </Link>
                  {a.early && <span className="dl-label">Early</span>}
                </div>
                <span>{a.line}</span>
              </li>
            ))}
          </ol>
        </section>
      )}

      <section className="stack stack--tight" aria-label="Bills">
        {rows.length === 0 ? (
          <span className="dl-small dl-muted">
            {list.checkedOn ? "No bills have come in yet." : "Check for new bills to fetch the newest ones."}
          </span>
        ) : (
          <ol className="stack stack--tight" style={{ listStyle: "none", padding: 0, margin: 0 }}>
            {rows.map((r) => (
              <MeasureItem key={r.route} row={r} />
            ))}
          </ol>
        )}
        <span className="dl-small">
          <Link to={measurePath(list.sampleRoute)}>Open the sample bill</Link>
        </span>
      </section>

    </div>
  );
}

function MeasureItem({ row }: { row: MeasureRow }) {
  return (
    <li className="ledger__event" data-testid="measure-row">
      <Link to={measurePath(row.route)} className="dl-label">
        {row.citation}
      </Link>
      <Link to={measurePath(row.route)}>{row.title}</Link>
      {row.latestActionText && (
        <span className="dl-small dl-muted">
          {row.latestActionDate ? `${row.latestActionDate} · ` : ""}
          {row.latestActionText}
        </span>
      )}
    </li>
  );
}
