import { useState } from "react";
import { useBackend } from "../backend";
import type { PanicReceipt } from "../backend/Backend";
import { formatDateTime } from "@daylight/ui";
import { Dialog } from "./Dialog";

/**
 * PANIC (DESIGN_CONTRACT_VERIFICATION §Panic button; PRODUCT_PLAN §2.3):
 * one gesture, confirmed once. Revokes every device enrolment, burns every
 * channel, wipes local key material, publishes a signed Revocation.
 * Reversible within 72 hours by the recovery quorum; permanent after.
 */
export function PanicButton({ onDone }: { onDone?: (r: PanicReceipt) => void }) {
  const backend = useBackend();
  const [confirming, setConfirming] = useState(false);
  const [busy, setBusy] = useState(false);
  const [receipt, setReceipt] = useState<PanicReceipt | null>(null);
  const [error, setError] = useState<string | null>(null);

  const run = async () => {
    setBusy(true);
    setError(null);
    try {
      const r = await backend.panic();
      setReceipt(r);
      setConfirming(false);
      onDone?.(r);
    } catch (e) {
      setError(e instanceof Error ? e.message : String(e));
    } finally {
      setBusy(false);
    }
  };

  if (receipt) {
    return (
      <div className="panic-box" role="status">
        <div className="dl-label">Panic done</div>
        <div>
          {receipt.revokedDevices} {receipt.revokedDevices === 1 ? "device" : "devices"} removed. {receipt.burnedChannels} {receipt.burnedChannels === 1 ? "channel" : "channels"} burned. The keys on this device are wiped. A signed notice that you've gone quiet is posted on your profile.
        </div>
        <div className="dl-small dl-muted">Your recovery contacts can undo this until {formatDateTime(receipt.reversibleUntil)}.</div>
        <details className="article__tech">
          <summary>Technical details</summary>
          <div className="dl-mono dl-muted">Revocation record {receipt.revocationRef.slice(0, 16)}</div>
        </details>
      </div>
    );
  }

  return (
    <div className="panic-box">
      <div className="dl-label">Panic button</div>
      <div>For when you're in danger, for example at a border or in a raid. It removes every device from your key, burns every source channel, wipes the keys on this device, and posts a signed notice on your profile that you've gone quiet. Your recovery contacts can undo it within 72 hours; after that it's permanent.</div>
      <div>
        <button type="button" className="dl-btn dl-btn--amber" onClick={() => setConfirming(true)}>
          Start panic
        </button>
      </div>
      {confirming && (
        <Dialog title="Confirm panic" onClose={() => !busy && setConfirming(false)}>
          <p className="dl-small">
            This removes every device from your key, burns every channel and wipes the keys on this device, right now. Recovery brings back your identity, not the channels. Confirm once; there is no second prompt.
          </p>
          {error && <p className="dl-small dl-muted">{error}</p>}
          <div className="row">
            <button type="button" className="dl-btn dl-btn--primary" disabled={busy} onClick={run}>
              {busy ? "Working…" : "Confirm panic"}
            </button>
            <button type="button" className="dl-btn dl-btn--quiet" disabled={busy} onClick={() => setConfirming(false)}>
              Cancel
            </button>
          </div>
        </Dialog>
      )}
    </div>
  );
}
