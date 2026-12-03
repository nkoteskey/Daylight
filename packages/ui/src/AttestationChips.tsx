import { useState } from "react";
import { formatDate, formatMinor } from "./format";
import { IdWords } from "./IdWords";
import type { AttestationChipData, BondChipData, BylineStack } from "./types";

export interface AttestationChipsProps {
  stack: BylineStack;
  /** Inline cap before "+ N more" (contract: three). */
  maxInline?: number;
  /** Render the four words after the chips, behind an "ID words" label. */
  showFourWords?: boolean;
}

/**
 * Byline chips per DESIGN_CONTRACT_VERIFICATION §Stacking and rendering:
 * stack order, at most three inline, overflow collapses to "+ N more", no
 * glyphs, no fill. A stack with zero attestations renders no chips and no
 * placeholder — absence is the signal. Machine attestations (ADR-0007) read
 * "Automated check: …" and are always listed after the human stack — the
 * "+ N more" collapse applies to the five human layers only. The bond chip
 * (ADR-0010) sits last and is its own fact, never folded into anything.
 */
export function AttestationChips({ stack, maxInline = 3, showFourWords = true }: AttestationChipsProps) {
  const [expanded, setExpanded] = useState(false);
  const [openRef, setOpenRef] = useState<string | null>(null);
  const chips = stack.chips;
  const visible = expanded ? chips : chips.slice(0, maxInline);
  const overflow = chips.length - visible.length;

  const renderChip = (c: AttestationChipData) => {
    const open = openRef === c.recordRef;
    return (
      <li key={c.recordRef} className="dl-chipwrap">
        <button
          type="button"
          className={"dl-chip" + (c.machine ? " dl-chip--machine" : "")}
          aria-expanded={open}
          onClick={() => setOpenRef(open ? null : c.recordRef)}
          title={chipTitle(c)}
        >
          {c.machine ? (
            <>
              <span className="dl-chip__tag">Automated check:</span>{" "}
            </>
          ) : null}
          {c.label}
        </button>
        {open && (
          <div className="dl-chip__panel">
            <div className="dl-label">{chipTitle(c)}</div>
            {c.issuer && <div>Issued by {c.issuer}</div>}
            <div className="dl-small dl-muted">
              Issued {formatDate(c.issuedAt)}
              {c.expiresAt ? ` · expires ${formatDate(c.expiresAt)}` : ""}
              {typeof c.strength === "number" ? ` · strength ${Math.round(c.strength * 100)} in 100` : ""}
            </div>
            {c.detail && <div className="dl-small dl-muted">{c.detail}</div>}
            <div className="dl-mono dl-muted">Record ID {c.recordRef.slice(0, 16)}</div>
          </div>
        )}
      </li>
    );
  };

  return (
    <div className="dl-chips" aria-label={`Attestations for ${stack.displayName}`}>
      {(chips.length > 0 || stack.machineAttestations.length > 0 || stack.bond) && (
        <ul className="dl-chips__list">
          {visible.map(renderChip)}
          {overflow > 0 && !expanded && (
            <li className="dl-chipwrap">
              <button type="button" className="dl-chip dl-chip--more" onClick={() => setExpanded(true)} aria-label={`Show ${overflow} more attestations`}>
                + {overflow} more
              </button>
            </li>
          )}
          {stack.machineAttestations.map(renderChip)}
          {stack.bond && <BondChip bond={stack.bond} />}
        </ul>
      )}
      {showFourWords && <IdWords words={stack.fourWords} />}
    </div>
  );
}

/** A machine check is named as one, whatever layer it is filed under (ADR-0007). */
function chipTitle(c: AttestationChipData): string {
  return c.machine ? "Automated check" : layerTitle(c);
}

function layerTitle(c: AttestationChipData): string {
  switch (c.layer) {
    case "domain_verified":
      return "Domain verified";
    case "cross_platform_link":
      return "Cross-platform link";
    case "press_credential":
      return "Press credential";
    case "outlet_endorsement":
      return "Outlet endorsement";
    case "peer_endorsement":
      return "Peer endorsements";
  }
}

export function BondChip({ bond }: { bond: BondChipData }) {
  const [open, setOpen] = useState(false);
  const text =
    bond.status === "slashed"
      ? `Bond ${formatMinor(bond.amountMinor, bond.asset)} · taken after a proven offense`
      : `Bond ${formatMinor(bond.amountMinor, bond.asset)} · held until ${formatDate(bond.lockedUntil)} · never taken`;
  return (
    <li className="dl-chipwrap">
      <button type="button" className="dl-chip dl-chip--bond" aria-expanded={open} onClick={() => setOpen(!open)}>
        {text}
      </button>
      {open && (
        <div className="dl-chip__panel">
          <div className="dl-label">Bond</div>
          <div className="dl-small">
            {bond.funder ? `Money put up by ${bond.funder} on this person's behalf.` : "Money this person put up themselves."} It is held in escrow and can
            only be taken if someone proves one of five specific offenses. It does not count toward the Score.
          </div>
          {bond.status === "slashed" && bond.proofRef && <div className="dl-mono dl-muted">Proof ID {bond.proofRef.slice(0, 16)}</div>}
          <div className="dl-mono dl-muted">Record ID {bond.recordRef.slice(0, 16)}</div>
        </div>
      )}
    </li>
  );
}
