import { useState } from "react";
import { Link } from "react-router-dom";
import { ATTESTATION_LAYERS, IdWords, formatDate, type AttestationLayer } from "@daylight/ui";
import { useBackend } from "../backend";
import type { AttestationLadder, LadderStatus, ResponseInput } from "../backend/Backend";
import { Dialog } from "../components/Dialog";
import { useAsync } from "../components/useAsync";

const HOW: Record<AttestationLayer, { title: string; fields: { key: string; label: string }[] }> = {
  domain_verified: { title: "Put your signing key on a website you control, at /.well-known/daylight.", fields: [{ key: "domain", label: "Your website" }] },
  cross_platform_link: { title: "Post a short note on each of your other profiles that names your Daylight identity.", fields: [{ key: "profile_url", label: "Link to the profile" }] },
  press_credential: { title: "A press organisation that has done its own website check signs your press card.", fields: [{ key: "issuer", label: "The organisation's ID words" }, { key: "reference", label: "Card number" }] },
  outlet_endorsement: { title: "A news outlet signs a statement naming your role there. It can withdraw it publicly.", fields: [{ key: "outlet", label: "The outlet's ID words" }] },
  peer_endorsement: { title: "Other reporters vouch for you. Each one counts according to their own identity checks.", fields: [{ key: "peer", label: "The reporter's ID words" }] },
};

const STATUS: Record<LadderStatus, string> = {
  complete: "Done",
  current: "Asked, waiting",
  pending: "Not started",
  skipped: "Skipped",
  revoked: "Withdrawn",
};

/**
 * The ladder (DESIGN_CONTRACT_VERIFICATION §Skip semantics): five layers,
 * each strengthens the next, none alone is sufficient, "skip this layer" on
 * every rung. Readers see how far you went; the app never nags.
 */
export function Attestations() {
  const backend = useBackend();
  const ladder = useAsync(() => backend.listAttestations(), []);
  const requests = useAsync(() => backend.listEndorsementRequests(), []);
  const challenges = useAsync(() => backend.listChallengesToMe(), []);
  const [requesting, setRequesting] = useState<AttestationLayer | null>(null);
  const [payload, setPayload] = useState<Record<string, string>>({});
  const [responding, setResponding] = useState<string | null>(null);
  const [dispute, setDispute] = useState("");

  const apply = (l: AttestationLadder) => {
    ladder.reload();
    return l;
  };

  const respond = async (ref: string, input: ResponseInput) => {
    await backend.respond(ref, input);
    setResponding(null);
    setDispute("");
    challenges.reload();
  };

  return (
    <div className="page page--narrow">
      <div className="page__head">
        <div className="dl-eyebrow">Identity checks · {ladder.data?.level ?? 0} of 5 done</div>
        <h1 className="page__title">Five ways to show readers who you are</h1>
        <p>Daylight doesn't hand out identities. Each check comes from someone you and your readers already know: your website, your other profiles, a press card, your outlet, other reporters. Stop whenever you like. Readers see how many you've done.</p>
      </div>

      <div className="ladder" aria-label="Identity checks">
        {ladder.data?.rungs.map((r) => {
          const meta = ATTESTATION_LAYERS[r.index];
          const muted = r.status === "pending";
          return (
            <div key={r.layer} style={{ display: "contents" }}>
              <div className="ladder__n">
                {String(r.index + 1).padStart(2, "0")}
                <span className={"ladder__dot" + (r.status === "complete" ? " ladder__dot--complete" : r.status === "current" ? " ladder__dot--current" : "")} />
              </div>
              <div className={"ladder__body" + (muted ? " ladder__body--muted" : "")}>
                <div className="row row--between">
                  <span className="dl-label" style={{ color: r.status === "current" ? "var(--lit)" : undefined }}>
                    {meta.label}
                  </span>
                  <span className="dl-small dl-muted">
                    {STATUS[r.status] ?? r.status}
                    {r.at ? ` · ${formatDate(r.at)}` : ""}
                  </span>
                </div>
                <div>{r.what}</div>
                {r.detail && <div className="dl-small dl-muted">{r.detail}</div>}
                {r.status !== "complete" && (
                  <div className="row">
                    <button type="button" className="dl-btn dl-btn--primary" onClick={() => { setRequesting(r.layer); setPayload({}); }}>
                      {r.status === "current" ? "Ask again" : "Start"}
                    </button>
                    <button type="button" className="dl-btn" onClick={() => backend.skipLayer(r.layer).then(apply)}>
                      Skip
                    </button>
                  </div>
                )}
                {r.status === "complete" && (
                  <div className="row">
                    <button type="button" className="dl-btn dl-btn--quiet" onClick={() => alert("Withdrawing a check posts a public, signed record; wired in the shell.")}>
                      Withdraw
                    </button>
                  </div>
                )}
              </div>
            </div>
          );
        })}
      </div>

      <section className="stack stack--tight" aria-label="Requests to vouch">
        <div className="dl-label">People asking you to vouch for them · {requests.data?.length ?? 0}</div>
        {requests.data?.length === 0 && <p className="dl-small dl-muted">Nobody right now.</p>}
        {requests.data?.map((q) => (
          <div key={q.id} className="dl-card stack stack--tight">
            <div>
              {q.from.displayName} asks you to vouch for them {q.layer === "peer_endorsement" ? "as a fellow reporter" : "as a member of your outlet"}
              {q.beat ? ` · covers ${q.beat}` : ""}
              {q.role ? ` · role: ${q.role}` : ""}
            </div>
            <IdWords words={q.from.fourWords} />
            <div className="dl-small dl-muted">
              They have done {q.from.level} of 5 identity checks{q.from.layers.length ? ` (${q.from.layers.map((l) => ATTESTATION_LAYERS.find((x) => x.layer === l)?.label).join(", ")})` : ""}. Asked on {formatDate(q.receivedAt)}. If you vouch, a public record names you. If you hold a bond, vouching for another account of your own can cost you the bond.
            </div>
            <div className="row">
              <button type="button" className="dl-btn dl-btn--primary" onClick={() => backend.endorse(q.id, "sign").then(requests.reload)}>
                Vouch for them
              </button>
              <button type="button" className="dl-btn" onClick={() => backend.endorse(q.id, "decline").then(requests.reload)}>
                Decline
              </button>
            </div>
          </div>
        ))}
      </section>

      <section className="stack stack--tight" aria-label="Challenges to your work">
        <div className="dl-label">Challenges waiting for your reply · {challenges.data?.length ?? 0}</div>
        {challenges.data?.length === 0 && <p className="dl-small dl-muted">None right now. Challenges show on the article whether or not you reply.</p>}
        {challenges.data?.map(({ challenge: c, publication }) => (
          <div key={c.ref} className="dl-card stack stack--tight">
            <div className="dl-label">
              <Link to={`/article/${publication.ref}#evidence-6`}>{publication.title}</Link>
            </div>
            <div className="dl-small dl-muted">
              {c.challenger.displayName} challenged this on {formatDate(c.filedAt)} · {c.citationCount ? `cites ${c.citationCount} ${c.citationCount === 1 ? "source" : "sources"}` : "no sources given"}
            </div>
            <blockquote className="dl-challenges__quote">“{c.quote}”</blockquote>
            <div className="dl-small">{c.basis}</div>
            {responding === c.ref ? (
              <div className="stack stack--tight">
                <textarea className="dl-textarea" style={{ minHeight: 80 }} value={dispute} onChange={(e) => setDispute(e.target.value)} aria-label="Why you disagree" placeholder="Why you stand by what you wrote, with sources." />
                <div className="row">
                  <button type="button" className="dl-btn dl-btn--primary" disabled={!dispute.trim()} onClick={() => respond(c.ref, { kind: "disputed", basis: dispute, citations: [] })}>
                    Sign and post
                  </button>
                  <button type="button" className="dl-btn dl-btn--quiet" onClick={() => setResponding(null)}>
                    Cancel
                  </button>
                </div>
              </div>
            ) : (
              <div className="row">
                <Link className="dl-btn dl-btn--primary" to="/desk">
                  Agree and write a correction
                </Link>
                <button type="button" className="dl-btn" onClick={() => setResponding(c.ref)}>
                  Disagree
                </button>
                <button type="button" className="dl-btn dl-btn--quiet" onClick={() => respond(c.ref, { kind: "acknowledged" })}>
                  Mark as seen
                </button>
              </div>
            )}
          </div>
        ))}
      </section>

      {requesting && (
        <Dialog title={ATTESTATION_LAYERS.find((l) => l.layer === requesting)?.label ?? ""} onClose={() => setRequesting(null)}>
          <p className="dl-small">{HOW[requesting].title}</p>
          {HOW[requesting].fields.map((f) => (
            <label key={f.key} className="dl-field">
              <span className="dl-label">{f.label}</span>
              <input className="dl-input" value={payload[f.key] ?? ""} onChange={(e) => setPayload({ ...payload, [f.key]: e.target.value })} />
            </label>
          ))}
          <div className="row">
            <button
              type="button"
              className="dl-btn dl-btn--primary"
              onClick={async () => {
                await backend.requestAttestation(requesting, payload).then(apply);
                setRequesting(null);
              }}
            >
              Ask for this check
            </button>
            <button type="button" className="dl-btn dl-btn--quiet" onClick={() => setRequesting(null)}>
              Cancel
            </button>
          </div>
        </Dialog>
      )}
    </div>
  );
}
