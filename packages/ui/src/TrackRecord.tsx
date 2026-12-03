import { formatDate } from "./format";
import type { RecordLink, TrackRecordData } from "./types";

export interface TrackRecordProps {
  data: TrackRecordData;
  /** Whose record this is, for the heading. */
  subject: string;
  /** Resolve a record link to a route. Defaults to `link.href`. */
  hrefFor?: (link: RecordLink) => string | undefined;
}

/**
 * Track record as facts (PRODUCT_PLAN §1.2): counts with links to the
 * signed records. Not turned into a number. A high correction count can
 * mean a careless reporter or a courageous one; the reader decides.
 */
export function TrackRecord({ data, subject, hrefFor }: TrackRecordProps) {
  const rows: { label: string; links: RecordLink[] }[] = [
    { label: "Corrections", links: data.corrections },
    { label: "Retractions", links: data.retractions },
    { label: "Open challenges", links: data.challengesOpen },
    { label: "Closed challenges", links: data.challengesClosed },
    { label: "Forecasts settled", links: data.forecastsResolved },
    { label: "Forecasts still open", links: data.forecastsOpen },
  ];
  return (
    <div className="dl-track" aria-label={`Track record for ${subject}`}>
      <dl className="dl-track__list">
        {rows.map((r) => (
          <div key={r.label} className="dl-track__row">
            <dt>{r.label}</dt>
            <dd className="dl-track__count">{r.links.length}</dd>
            {r.links.length > 0 && (
              <dd className="dl-track__records">
                <ul className="dl-track__links">
                  {r.links.map((l) => {
                    const href = hrefFor ? hrefFor(l) : l.href;
                    return (
                      <li key={l.ref}>
                        {href ? <a href={href}>{l.label}</a> : <span>{l.label}</span>}
                        <span className="dl-muted"> · {formatDate(l.at)}</span>
                      </li>
                    );
                  })}
                </ul>
              </dd>
            )}
          </div>
        ))}
        {typeof data.medianHoursToResponse === "number" && (
          <div className="dl-track__row">
            <dt>Typical time to reply</dt>
            <dd className="dl-track__count">{data.medianHoursToResponse} hours</dd>
          </div>
        )}
      </dl>
      <p className="dl-evidence__lede">Each count links to the signed records behind it. Daylight does not turn them into a rating.</p>
    </div>
  );
}
