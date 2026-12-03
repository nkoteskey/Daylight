import { useState } from "react";
import { Link } from "react-router-dom";
import { BondChip, ChainRule, IdWords, TrackRecord, formatDate } from "@daylight/ui";
import { useBackend } from "../backend";
import { useAsync } from "../components/useAsync";

/**
 * The outlet console (PRODUCT_PLAN §2.5): newsroom key, roster (enrolled
 * reporter identities with their own keys, never shared keys), endorsement
 * issuance and revocation, the outlet bond if any, the outlet's track record.
 */
export function Outlet() {
  const backend = useBackend();
  const { data: c, error, reload } = useAsync(() => backend.outletConsole(), []);
  const [subject, setSubject] = useState("");
  const [role, setRole] = useState("contributor");

  if (error) return <div className="page dl-muted">{error}</div>;
  if (c === null) return <div className="page dl-muted">You don't run an outlet or institution with this identity.</div>;
  if (!c) return <div className="page">Loading.</div>;

  return (
    <div className="page">
      <div className="page__head">
        <div className="dl-eyebrow">{c.kind === "institution" ? "Your institution" : "Your outlet"}</div>
        <h1 className="page__title">{c.identity.displayName}</h1>
        <p>
          Your reporters publish under their own keys. The newsroom key only vouches for them{c.kind === "institution" ? " and publishes original sources" : ""}.
          {c.domain ? ` Web address checked: ${c.domain}.` : ""}
        </p>
        <IdWords words={c.identity.fourWords} />
        <details className="article__tech">
          <summary>Technical details</summary>
          <div className="dl-mono dl-muted">Newsroom key {c.newsroomKey}</div>
        </details>
        <div className="row">
          <Link className="dl-btn" to="/outlet/institution">
            Publish a primary source
          </Link>
        </div>
      </div>

      <div className="two-col">
        <section className="stack stack--tight" aria-label="Your reporters">
          <div className="dl-label">Your reporters · {c.roster.length}</div>
          <table className="roster">
            <thead>
              <tr>
                <th>Name</th>
                <th>Role</th>
                <th>Identity checks</th>
                <th>Vouched on</th>
              </tr>
            </thead>
            <tbody>
              {c.roster.map((r) => (
                <tr key={r.identityId}>
                  <td>{r.displayName}</td>
                  <td>{r.role}</td>
                  <td>{r.level} of 5</td>
                  <td className="dl-muted">{r.endorsedAt ? formatDate(r.endorsedAt) : "—"}</td>
                </tr>
              ))}
            </tbody>
          </table>
        </section>

        <section className="stack stack--tight" aria-label="Bond">
          <div className="dl-label">Bond</div>
          {c.bond ? (
            <ul className="dl-chips__list">
              <BondChip bond={c.bond} />
            </ul>
          ) : (
            <p className="dl-small dl-muted">No bond. Not having one doesn't count against anyone.</p>
          )}
          <p className="dl-small dl-muted">Money-backed bonds switch on once Autonomi's Trusted Data Layer is ready. Until then, this shows what the signed bond records say.</p>
        </section>
      </div>

      <section className="stack stack--tight" aria-label="Endorsements">
        <div className="dl-label">Reporters you vouch for · {c.endorsementsIssued.filter((e) => !e.revoked).length} active</div>
        <table className="roster">
          <thead>
            <tr>
              <th>Reporter</th>
              <th>Role</th>
              <th>Since</th>
              <th>Status</th>
              <th></th>
            </tr>
          </thead>
          <tbody>
            {c.endorsementsIssued.map((e) => (
              <tr key={e.ref}>
                <td>{e.subject}</td>
                <td>{e.role}</td>
                <td className="dl-muted">{formatDate(e.issuedAt)}</td>
                <td>{e.revoked ? `Withdrawn ${formatDate(e.revoked)}` : "Active"}</td>
                <td>
                  {!e.revoked && (
                    <button type="button" className="dl-btn dl-btn--quiet" onClick={() => backend.revokeEndorsement(e.ref, "revoked by the outlet").then(reload)}>
                      Withdraw (public)
                    </button>
                  )}
                </td>
              </tr>
            ))}
          </tbody>
        </table>
        <div className="row">
          <input className="dl-input" style={{ width: 260 }} placeholder="Reporter's ID words" value={subject} onChange={(e) => setSubject(e.target.value)} aria-label="Reporter's ID words" />
          <input className="dl-input" style={{ width: 160 }} value={role} onChange={(e) => setRole(e.target.value)} aria-label="Role" />
          <button type="button" className="dl-btn" disabled={!subject.trim()} onClick={() => backend.issueEndorsement({ subjectId: subject.trim(), role }).then(() => { setSubject(""); reload(); })}>
            Vouch for this reporter
          </button>
        </div>
      </section>

      <div className="two-col">
        <section className="stack stack--tight" aria-label="Track record">
          <div className="dl-label">Track record · all your reporters</div>
          <TrackRecord data={c.trackRecord} subject={c.identity.displayName} />
        </section>
        <section className="stack stack--tight" aria-label="Publications">
          <div className="dl-label">Recent publications</div>
          {c.publications.map((p) => (
            <div key={p.ref} className="feed-card">
              <Link to={`/article/${p.ref}`} className="feed-card__title" style={{ fontSize: 20 }}>
                {p.title}
              </Link>
              <ChainRule score={p.score} scale="feed" />
              <div className="feed-card__meta">
                <span>{p.kind === "primary_source" ? "Original source" : "Story"}</span>
                <span>{formatDate(p.publishedAt)}</span>
              </div>
            </div>
          ))}
        </section>
      </div>
    </div>
  );
}
