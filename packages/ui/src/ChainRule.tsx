import { useId, useState } from "react";
import { PILLARS, PILLAR_MAX, aggregate, type PillarFact, type PillarKey, type Score } from "./types";

export type ChainRuleScale = "inline" | "feed" | "hero";

/**
 * How the names under the rule read. `full` (default at inline and hero):
 * one row per pillar with its name, value and a plain sentence on what it
 * checks. `compact`: names and values on one wrapping line, for a rule that
 * sits right above a full one (the article byline above the evidence panel).
 */
export type ChainRuleLegend = "full" | "compact";

export interface ChainRuleProps {
  score: Score;
  /** Inline (article, default), feed card, or hero/share. */
  scale?: ChainRuleScale;
  /** Default `full`. Ignored at feed scale, which shows the number only. */
  legend?: ChainRuleLegend;
  /** Copy under the rule, one per pillar: "Capture: 4 of 5 media items verified". */
  facts?: Partial<Record<PillarKey, PillarFact | string>>;
  /** When true each legend entry is a button that expands its fact. Default: true when facts are given. */
  expandable?: boolean;
  /** Called when a pillar is toggled; lets a host scroll to the fact elsewhere. */
  onLinkToggle?: (pillar: PillarKey, expanded: boolean) => void;
  className?: string;
  /** Accessible name prefix; defaults to "Daylight Score". */
  ariaName?: string;
  /** Replaces the sentence under a pillar name, for a record that is not a
   *  story (a bill: `BILL_PILLAR_EXPLAIN`). Pillar names and order never change. */
  explain?: Partial<Record<PillarKey, string>>;
}

/**
 * The chain rule (ADR-0006; DESIGN_CONTRACT_SCORE §"The chain rule").
 *
 * One typographic rule made of five links in locked pillar order, each lit
 * to `pillar / 20`: a dim predawn base with an amber overlay at opacity `t`
 * and a glow `0 0 (10px × t)`. A link at 0 is still visible as haze —
 * absence of evidence is not absence of the pillar. The mono number sits at
 * the end; the legend beneath names each pillar in readable type with its
 * value and what it checks (owner sign-off 2026-11-07). The legend entries
 * are the controls; the drawn links stay a pointer shortcut to the same fact.
 * Never a fill direction, never a percentage, never a colour other than amber.
 */
export function ChainRule({ score, scale = "inline", legend = "full", facts, expandable, onLinkToggle, className, ariaName = "Daylight Score", explain }: ChainRuleProps) {
  const agg = aggregate(score);
  const canExpand = expandable ?? Boolean(facts);
  const [open, setOpen] = useState<PillarKey | null>(null);
  const factId = useId();

  const summary = PILLARS.map((p) => `${p.name} ${score[p.key]} of ${PILLAR_MAX}`).join(", ");
  const label = `${ariaName} ${agg} of 100. ${summary}.`;

  const toggle = (key: PillarKey) => {
    const next = open === key ? null : key;
    setOpen(next);
    onLinkToggle?.(key, next === key);
  };

  const factFor = (key: PillarKey): PillarFact | undefined => {
    const f = facts?.[key];
    if (!f) return undefined;
    return typeof f === "string" ? { pillar: key, fact: f } : f;
  };
  const openFact = open ? factFor(open) : undefined;
  const showLegend = scale !== "feed";

  const factRegion = canExpand && openFact && (
    <div id={factId} className="dl-chain__fact" role="region" aria-live="polite">
      <p>{openFact.fact}</p>
      {openFact.details && openFact.details.length > 0 && (
        <ul>
          {openFact.details.map((d, i) => (
            <li key={i}>{d}</li>
          ))}
        </ul>
      )}
    </div>
  );

  return (
    <div className={["dl-chain", `dl-chain--${scale}`, showLegend ? `dl-chain--legend-${legend}` : null, className].filter(Boolean).join(" ")} role="group" aria-label={label}>
      <div className="dl-chain__row">
        <div className="dl-chain__links" aria-hidden={showLegend ? "true" : undefined}>
          {PILLARS.map((p) => {
            const v = score[p.key];
            const t = Math.max(0, Math.min(1, v / PILLAR_MAX));
            const style = { "--t": t } as React.CSSProperties;
            const linkLabel = `${p.name}: ${v} of ${PILLAR_MAX}`;
            if (canExpand) {
              // With a legend the entries below are the accessible controls;
              // the link is a pointer shortcut kept out of the tab order.
              return (
                <button
                  key={p.key}
                  type="button"
                  className="dl-chain__link"
                  style={style}
                  data-pillar={p.key}
                  data-lit={v > 0 ? "true" : "false"}
                  aria-label={linkLabel}
                  aria-expanded={open === p.key}
                  aria-controls={open === p.key ? factId : undefined}
                  tabIndex={showLegend ? -1 : undefined}
                  onClick={() => toggle(p.key)}
                />
              );
            }
            return (
              <span
                key={p.key}
                className="dl-chain__link"
                style={style}
                data-pillar={p.key}
                data-lit={v > 0 ? "true" : "false"}
                aria-label={linkLabel}
                role="img"
              />
            );
          })}
        </div>
        <div className="dl-chain__num" aria-hidden="true">
          <b>{agg}</b>
          {scale === "feed" ? null : <span className="dl-chain__denom"> / 100</span>}
        </div>
      </div>
      {showLegend && (
        <ul className={`dl-chain__labels dl-chain__labels--${legend}`}>
          {PILLARS.map((p) => {
            const v = score[p.key];
            const t = Math.max(0, Math.min(1, v / PILLAR_MAX));
            const style = { "--t": t } as React.CSSProperties;
            const body = (
              <>
                <span className="dl-chain__name">{legend === "full" ? p.name : p.short}</span>
                <span className="dl-chain__value">{legend === "full" ? `${v} of ${PILLAR_MAX}` : v}</span>
                {legend === "full" && <span className="dl-chain__explain">{explain?.[p.key] ?? p.explain}</span>}
              </>
            );
            return (
              <li key={p.key} className="dl-chain__entry" data-pillar={p.key} style={style}>
                {canExpand ? (
                  <button
                    type="button"
                    className="dl-chain__label"
                    aria-expanded={open === p.key}
                    aria-controls={open === p.key ? factId : undefined}
                    onClick={() => toggle(p.key)}
                  >
                    {body}
                  </button>
                ) : (
                  <div className="dl-chain__label">{body}</div>
                )}
                {legend === "full" && open === p.key && factRegion}
              </li>
            );
          })}
        </ul>
      )}
      {(!showLegend || legend === "compact") && factRegion}
    </div>
  );
}
