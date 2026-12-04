import { useState } from "react";
import { Link } from "react-router-dom";
import { ATTESTATION_LAYERS, formatDate, formatDateTime, IdWords, PILLARS, type Theme } from "@daylight/ui";
import { useBackend } from "../backend";
import type { SortMode, SubscriptionKind } from "../backend/Backend";
import { PanicButton } from "../components/PanicButton";
import { PublishIdentityDialog, SendToReporterDialog } from "../components/PublishFlows";
import { useAsync } from "../components/useAsync";
import { useFeedFilters, useWhoami } from "../components/Shell";
import { formula, REQUIRED_PILLAR_MIN, DEFAULT_FILTERS } from "../lib/feedFilters";

/** What each kind of follow is called on screen (docs/PLAIN_WORDS.md). */
const SUB_KIND: Record<SubscriptionKind, string> = { identity: "Reporter", outlet: "Outlet", rss: "RSS feed", topic: "Topic" };

export function Settings() {
  const backend = useBackend();
  const { whoami, reload: reloadWhoami } = useWhoami();
  const { data: devices, reload } = useAsync(() => backend.listDevices(), []);
  const { data: log, reload: reloadLog } = useAsync(() => backend.diagnosticsTail(60), []);
  const { data: feed, reload: reloadFeed } = useAsync(() => backend.openFeed(), []);
  const { filters, setFilters } = useFeedFilters();
  const [publishing, setPublishing] = useState(false);
  const [sending, setSending] = useState(false);
  const [confirmRemoveSamples, setConfirmRemoveSamples] = useState(false);
  const [subKind, setSubKind] = useState<SubscriptionKind>("rss");
  const [subTarget, setSubTarget] = useState("");
  const identity = whoami?.identity;

  // The theme is a reading pref like every other filter now (A3): it
  // writes through the same `setFilters` and Shell applies it to the DOM.
  const pick = (t: Theme) => setFilters({ ...filters, theme: t });

  // "Reset reading filters" (A4) restores every filter, the sort mode
  // and the topic-view lens to default — never the reader's theme choice,
  // which lives in its own "Appearance" section below, and never brings
  // back the feed's Score explainer once it was dismissed.
  const resetFilters = () => setFilters({ ...DEFAULT_FILTERS, theme: filters.theme, scoreExplainerDismissed: filters.scoreExplainerDismissed });

  const toggle = <T,>(list: T[], v: T): T[] => (list.includes(v) ? list.filter((x) => x !== v) : [...list, v]);

  const addSub = async () => {
    if (!subTarget.trim()) return;
    await backend.addSubscription({ kind: subKind, target: subTarget.trim() });
    setSubTarget("");
    reloadFeed();
  };

  return (
    <div className="page page--narrow">
      <div className="page__head">
        <div className="dl-eyebrow">Settings</div>
        <p className="dl-small dl-muted">
          <Link to="/feed">Back to the feed</Link>
        </p>
        <h1 className="page__title">{identity ? "Your feed, your key and your devices" : "You're reading without an account"}</h1>
        <p>
          {identity
            ? "What your feed shows stays on this device and is never shared. Your signing key signs everything you publish."
            : "You have no account here. Your follows and filters stay on this device. To fetch stories, the app joins the Daylight network with a network key of its own, kept on this device; other computers on the network can see this device's address, as websites do. If you want to write, set up publishing below. Otherwise, just read."}
        </p>
      </div>

      <section className="stack stack--tight" aria-label="Reading filters">
        <div className="dl-label">What your feed shows · only on this device</div>
        <p className="dl-small dl-muted">Everything is shown by default, sorted by Daylight Score. These hide stories from you only, never from anyone else.</p>

        <fieldset className="filters__group">
          <legend className="dl-label">Order</legend>
          {(["evidence", "newest"] as SortMode[]).map((s) => (
            <label key={s}>
              <input type="radio" name="sort-mode" checked={filters.sortMode === s} onChange={() => setFilters({ ...filters, sortMode: s })} />
              {s === "evidence" ? "Highest Daylight Score first" : "Newest first"}
            </label>
          ))}
        </fieldset>

        <label className="filters__group">
          <span>
            Lowest score to show: <b>{filters.minScore}</b>
          </span>
          <input type="range" min={0} max={100} step={5} value={filters.minScore} aria-label="Minimum Score" onChange={(e) => setFilters({ ...filters, minScore: Number(e.target.value) })} />
        </label>
        <fieldset className="filters__group">
          <legend className="dl-label">Only show stories that score at least {REQUIRED_PILLAR_MIN} of 20 on</legend>
          {PILLARS.map((p) => (
            <label key={p.key}>
              <input type="checkbox" checked={filters.requiredPillars.includes(p.key)} onChange={() => setFilters({ ...filters, requiredPillars: toggle(filters.requiredPillars, p.key) })} />
              {p.name}
            </label>
          ))}
        </fieldset>
        <fieldset className="filters__group">
          <legend className="dl-label">Only show reporters who have done</legend>
          {ATTESTATION_LAYERS.map((l) => (
            <label key={l.layer}>
              <input type="checkbox" checked={filters.requiredLayers.includes(l.layer)} onChange={() => setFilters({ ...filters, requiredLayers: toggle(filters.requiredLayers, l.layer) })} />
              {l.label}
            </label>
          ))}
        </fieldset>
        <label>
          <input type="checkbox" checked={filters.bondedOnly} onChange={() => setFilters({ ...filters, bondedOnly: !filters.bondedOnly })} />
          Only reporters who have put up a bond
        </label>
        {feed && (
          <fieldset className="filters__group">
            <legend className="dl-label">Block lists</legend>
            {feed.blockList.map((bl) => (
              <label key={bl.id}>
                <input
                  type="checkbox"
                  checked={bl.identityIds.every((id) => filters.blockedIdentityIds.includes(id)) && bl.identityIds.length > 0}
                  disabled={bl.identityIds.length === 0}
                  onChange={(e) =>
                    setFilters({
                      ...filters,
                      blockedIdentityIds: e.target.checked ? Array.from(new Set([...filters.blockedIdentityIds, ...bl.identityIds])) : filters.blockedIdentityIds.filter((id) => !bl.identityIds.includes(id)),
                    })
                  }
                />
                {bl.label} · {bl.identityIds.length}
              </label>
            ))}
            <span className="dl-small dl-muted">Hide everything by the people on a list. You can also block someone from their byline on any story, or import a list as a JSON file.</span>
          </fieldset>
        )}
        <details className="article__tech">
          <summary>The exact rule</summary>
          <pre className="formula" aria-label="Filter formula">{formula(filters)}</pre>
        </details>
        <button type="button" className="dl-btn dl-btn--quiet" onClick={resetFilters}>
          Reset reading filters
        </button>

        <div className="dl-label" style={{ marginTop: 8 }}>
          Following
        </div>
        <ul className="subs">
          {feed?.subscriptions.map((s) => (
            <li key={s.id}>
              <span>
                <span className="dl-muted">{SUB_KIND[s.kind]} · </span>
                {s.label}
              </span>
              <button type="button" className="dl-btn dl-btn--quiet" onClick={() => backend.removeSubscription(s.id).then(reloadFeed)} aria-label={`Unfollow ${s.label}`}>
                Unfollow
              </button>
            </li>
          ))}
        </ul>
        <div className="row">
          <select className="dl-select" style={{ width: "auto" }} value={subKind} onChange={(e) => setSubKind(e.target.value as SubscriptionKind)} aria-label="Subscription kind">
            {(Object.keys(SUB_KIND) as SubscriptionKind[]).map((k) => (
              <option key={k} value={k}>
                {SUB_KIND[k]}
              </option>
            ))}
          </select>
          <input className="dl-input" style={{ flex: 1, minWidth: 120 }} value={subTarget} onChange={(e) => setSubTarget(e.target.value)} placeholder="ID words, web address, or topic" aria-label="Subscription target" />
          <button type="button" className="dl-btn" onClick={addSub}>
            Follow
          </button>
        </div>

        {feed?.hasSamples && (
          <div className="row row--between" style={{ marginTop: 8 }}>
            <div>
              <div className="dl-label">Sample articles</div>
              <p className="dl-small dl-muted">Shown until reporters publish here. If you remove them, they're gone from this device for good.</p>
            </div>
            {confirmRemoveSamples ? (
              <div className="row">
                <button type="button" className="dl-btn dl-btn--amber" onClick={() => backend.removeSampleArticles().then(reloadFeed)}>
                  Remove for good
                </button>
                <button type="button" className="dl-btn dl-btn--quiet" onClick={() => setConfirmRemoveSamples(false)}>
                  Keep them
                </button>
              </div>
            ) : (
              <button type="button" className="dl-btn" onClick={() => setConfirmRemoveSamples(true)}>
                Remove sample articles
              </button>
            )}
          </div>
        )}
      </section>

      <section className="stack stack--tight" aria-label="Appearance">
        <div className="dl-label">Appearance</div>
        <div className="row" role="group" aria-label="Theme">
          {(["system", "dark", "light"] as Theme[]).map((t) => (
            <button key={t} type="button" className="dl-btn" aria-pressed={filters.theme === t} onClick={() => pick(t)}>
              {t === "system" ? "Match my device" : t === "dark" ? "Night" : "Paper"}
            </button>
          ))}
        </div>
      </section>

      <section className="stack stack--tight" aria-label="Send something to a reporter">
        <div className="row row--between">
          <div>
            <div className="dl-label">Send something to a reporter</div>
            <p className="dl-small dl-muted">Uses Daylight Source, a separate app that doesn't keep a lasting identity for you.</p>
          </div>
          <button type="button" className="dl-btn" onClick={() => setSending(true)}>
            Send something
          </button>
        </div>
      </section>

      {!identity && (
        <section className="stack stack--tight" aria-label="Publish on Daylight">
          <div className="row row--between">
            <div>
              <div className="dl-label">Publish on Daylight</div>
              <p className="dl-small dl-muted">Makes a signing key on this device. You can add identity checks later, one at a time.</p>
            </div>
            <button type="button" className="dl-btn dl-btn--primary" onClick={() => setPublishing(true)}>
              Publish
            </button>
          </div>
        </section>
      )}

      {identity && (
        <section className="stack" aria-label="Your key and your devices">
          <div className="stack stack--tight">
            <h2 className="settings__group">Your key and your devices</h2>
            <p className="dl-small dl-muted">
              Your signing key signs everything you publish. Each device you use is added under it. If you replace the key, everything you signed before still checks out, and the old key stays on your public record.
            </p>
          </div>

          {/* UX review §5: an unset recovery stays prominent for reporters, at the top of
              the identity section rather than of the whole page. */}
          <section className="stack stack--tight" aria-label="Recovery">
            <div className="dl-label">Getting your key back</div>
            <div className={identity.recoveryConfigured ? "dl-card dl-small" : "notice notice--amber"}>
              {identity.recoveryConfigured
                ? "Set up: any three of your five chosen contacts can sign to restore your key on a new device."
                : "Not set up yet. If you lose this device, this identity can't be restored and you can't keep publishing under this byline. We'll ask again the next time you publish."}
            </div>
            <div className="row">
              <button type="button" className={identity.recoveryConfigured ? "dl-btn" : "dl-btn dl-btn--primary"} onClick={() => backend.configureRecovery().then(reloadWhoami)}>
                {identity.recoveryConfigured ? "Change contacts" : "Set up"}
              </button>
            </div>
          </section>

          <section className="stack stack--tight" aria-label="Signing key">
            <div className="dl-label">Your signing key</div>
            <div className="dl-card stack stack--tight">
              <IdWords words={identity.fourWords} whose="self" open />
              <p className="dl-small dl-muted">Made on {formatDate(identity.issuedAt)}</p>
              <details className="article__tech">
                <summary>Technical details</summary>
                <div className="dl-mono dl-muted">
                  {identity.fingerprint}
                  <br />
                  ML-DSA-65 · post-quantum only, no classical fallback
                </div>
              </details>
            </div>
            <div className="row">
              <button type="button" className="dl-btn" onClick={() => backend.rotateKey().then(reloadWhoami)}>
                Replace key
              </button>
              <button type="button" className="dl-btn" onClick={() => alert("Export writes a sealed archive through daylight-storage; wired in the shell.")}>
                Save a backup
              </button>
            </div>
          </section>

          <section className="stack stack--tight" aria-label="Devices">
            <div className="row row--between">
              <div className="dl-label">Your devices · {devices?.length ?? 0}</div>
              <button type="button" className="dl-btn" onClick={() => alert("Adding another device works in the installed app, not in this preview.")}>
                Add device
              </button>
            </div>
            <ul className="devices">
              {devices?.map((d) => (
                <li key={d.agentId} className="device">
                  <div>
                    <div>
                      {d.label} <span className="dl-label">{d.role}</span>
                      {d.thisDevice && <span className="dl-label"> · this device</span>}
                    </div>
                    <div className="dl-small dl-muted">
                      Added {formatDate(d.enrolledAt)}
                      {d.lastSeen ? ` · last seen ${formatDateTime(d.lastSeen)}` : ""}
                    </div>
                    <details className="article__tech">
                      <summary>Technical details</summary>
                      <div className="dl-mono dl-muted">{d.fingerprint}</div>
                    </details>
                  </div>
                  {!d.thisDevice && (
                    <button type="button" className="dl-btn dl-btn--quiet" onClick={() => backend.revokeDevice(d.agentId).then(reload)}>
                      Remove
                    </button>
                  )}
                </li>
              ))}
            </ul>
          </section>
        </section>
      )}

      <ProvenanceSettings hasIdentity={Boolean(identity)} />

      {identity && <PanicButton onDone={() => reloadWhoami()} />}

      <section aria-label="Diagnostics" className="stack stack--tight">
        <div className="dl-label">Diagnostics · this device</div>
        <div>{whoami ? (whoami.mesh.connected ? `Connected to the network · ${whoami.mesh.peers} ${whoami.mesh.peers === 1 ? "connection" : "connections"}` : "Not connected to the network") : "Checking the network…"}</div>
        <div className="dl-card dl-mono" style={{ whiteSpace: "pre-wrap", maxHeight: 240, overflow: "auto" }}>
          {log && log.length > 0 ? log.join("\n") : "No log lines yet."}
        </div>
        <div className="row">
          <button type="button" className="dl-btn" onClick={() => reloadLog()}>
            Refresh
          </button>
        </div>
      </section>

      {publishing && (
        <PublishIdentityDialog
          onClose={() => setPublishing(false)}
          onCreated={() => {
            setPublishing(false);
            reloadWhoami();
          }}
        />
      )}
      {sending && <SendToReporterDialog onClose={() => setSending(false)} />}
    </div>
  );
}

/**
 * Provenance on this device: whether Apple capture credentials can be
 * checked here and how fresh the revocation list is (NORTH_STAR §A3,
 * §A5), witness mode (§A7.4), and claim batches (ADR-0016).
 */
function ProvenanceSettings({ hasIdentity }: { hasIdentity: boolean }) {
  const backend = useBackend();
  const { data: rev } = useAsync(() => backend.revocationStatus(), []);
  const { data: witnessing, reload: reloadWitness } = useAsync(() => backend.witnessMode(), []);
  const [batchRef, setBatchRef] = useState("");
  const [note, setNote] = useState<string | null>(null);
  return (
    <section className="stack stack--tight" aria-label="Checking photos and videos on this device">
      <div className="dl-label">Checking photos and videos on this device</div>
      <p className="dl-small">
        {rev
          ? rev.appleVerificationAvailable
            ? `Photos and videos signed by an Apple device are checked here (${rev.platform}). ${rev.fetchedAt ? `The list of withdrawn Apple signatures was ${rev.stale ? "last updated" : "checked"} ${formatDateTime(rev.fetchedAt)}.` : "The list of withdrawn Apple signatures hasn't been downloaded yet."}`
            : `Photos and videos signed by an Apple device can't be checked on ${rev.platform} yet: they show as "can be checked only on an Apple device" and count one level lower in the score.`
          : "Checking…"}
      </p>
      {hasIdentity && (
        <label className="row">
          <input
            type="checkbox"
            checked={witnessing ?? false}
            onChange={async (e) => {
              await backend.setWitnessMode(e.target.checked);
              reloadWitness();
            }}
          />
          <span className="dl-small">
            Be a witness for new stories. This device signs a note of when it first got each new version, so backdating shows up. It never records what you read.
          </span>
        </label>
      )}
      <div className="row">
        {hasIdentity && (
          <button
            type="button"
            className="dl-btn"
            onClick={async () => {
              const r = await backend.shareClaimBatch();
              setNote(r ? `Shared your statements · Record ID ${r.slice(0, 16)}` : "You haven't made any statements to share.");
            }}
          >
            Share your statements
          </button>
        )}
        <input className="dl-input" style={{ maxWidth: 260 }} placeholder="Record ID of someone's statements" aria-label="Record ID of someone's statements" value={batchRef} onChange={(e) => setBatchRef(e.target.value)} />
        <button
          type="button"
          className="dl-btn"
          disabled={!batchRef.trim()}
          onClick={async () => {
            try {
              const [ok, bad] = await backend.importClaimBatch(batchRef.trim());
              setNote(`Added ${ok} ${ok === 1 ? "statement" : "statements"}${bad ? `. ${bad} failed their signature check and were left out` : ""}.`);
            } catch (e) {
              setNote(e instanceof Error ? e.message : String(e));
            }
          }}
        >
          Add
        </button>
      </div>
      {note && <p className="dl-small dl-muted">{note}</p>}
    </section>
  );
}
