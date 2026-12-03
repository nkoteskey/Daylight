import { useState } from "react";
import { useNavigate } from "react-router-dom";
import { useBackend } from "../backend";
import { Dialog } from "./Dialog";

/**
 * The identity-creation modal (PRODUCT_PLAN §2.1). Mounted from the
 * masthead "Publish" action (shown while `whoami.identity` is null) and
 * from Settings → "Publish on Daylight" (owner decision,
 * 2026-09-13 — first run lands on the feed; this is what used to be the
 * Onboarding screen's "02 Publish" choice, unchanged, just mounted from
 * two new places instead of a dedicated landing screen).
 *
 * Creates a post-quantum identity key sealed in the OS keystore and
 * enrols this device. Recovery is prompted later, at first publish.
 */
export function PublishIdentityDialog({ onClose, onCreated }: { onClose: () => void; onCreated: () => void }) {
  const backend = useBackend();
  const nav = useNavigate();
  const [name, setName] = useState("");
  const [kind, setKind] = useState<"reporter" | "outlet" | "institution">("reporter");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const create = async () => {
    setBusy(true);
    setError(null);
    try {
      await backend.createIdentity({ displayName: name.trim() || "Unnamed", kind });
      onCreated();
      nav("/desk");
    } catch (e) {
      setError(e instanceof Error ? e.message : String(e));
    } finally {
      setBusy(false);
    }
  };

  return (
    <Dialog title="Create a publishing identity" onClose={() => !busy && onClose()}>
      <p className="dl-small dl-muted">This makes a signing key on this device. It signs everything you publish, and it never leaves the device unless it's locked. This device is added to the key as your first device.</p>
      <label className="dl-field">
        <span className="dl-label">Your name as readers will see it (you choose it; identity checks come separately)</span>
        <input className="dl-input" value={name} onChange={(e) => setName(e.target.value)} placeholder="How your byline reads" />
      </label>
      <label className="dl-field">
        <span className="dl-label">You are</span>
        <select className="dl-select" value={kind} onChange={(e) => setKind(e.target.value as typeof kind)}>
          <option value="reporter">A reporter or editor</option>
          <option value="outlet">An outlet or newsroom</option>
          <option value="institution">An institution publishing original sources</option>
        </select>
      </label>
      {error && <p className="dl-small dl-muted">{error}</p>}
      <div className="row">
        <button type="button" className="dl-btn dl-btn--primary" disabled={busy} onClick={create}>
          {busy ? "Making your key…" : "Make my key"}
        </button>
        <button type="button" className="dl-btn dl-btn--quiet" disabled={busy} onClick={onClose}>
          Cancel
        </button>
      </div>
    </Dialog>
  );
}

/**
 * "Send something to a reporter" (Settings row, and formerly the
 * Onboarding screen's "03" choice). Purely explanatory: this app never
 * makes a submission on the source's behalf, so the row only opens
 * Daylight Source via its deep link.
 */
export function SendToReporterDialog({ onClose }: { onClose: () => void }) {
  return (
    <Dialog title="Send something to a reporter" onClose={onClose}>
      <p className="dl-small">
        Submissions go through <b>Daylight Source</b>, a separate, smaller app that can be installed on a borrowed phone, keeps no history unless you choose to keep a two-way channel open, and never creates a lasting identity.
      </p>
      <p className="dl-small dl-muted">Open Daylight Source from your home screen with the reporter's invite (a QR code or a set of words). If it isn't installed, install it first; this app can't send anything for you.</p>
      {/* No deep link: Daylight Source deliberately registers no URL scheme
          (a registered scheme lets any app confirm it is installed — ADR-0008/0009
          deniability). The old `daylight-source://open` button was inert on iOS. */}
      <div className="row">
        <button type="button" className="dl-btn dl-btn--quiet" onClick={onClose}>
          Back
        </button>
      </div>
    </Dialog>
  );
}
