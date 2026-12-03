/**
 * The chain rule — the canonical rendering of the Daylight Score
 * (ADR-0006; `docs/DESIGN_CONTRACT_SCORE.md` §"The chain rule").
 *
 * One typographic rule of five equal links in locked pillar order, each
 * lit to its value: `t = pillar / 20`, a dim predawn base with an amber
 * overlay at opacity `t` and a glow `0 0 (10px × t)`. The number sits at
 * the end in mono, always `NN / 100`, never larger than the rule. Three
 * scales: inline (3px, labels beneath), card (2px, number only), hero
 * (8px, 40px number). Each label expands to the facts for that pillar —
 * what is known, never a verdict.
 *
 * No framework, no external CSS: the token values from
 * `docs/design/daylight/project/tokens.css` are inlined as custom
 * properties with a paper/night scheme that follows
 * `prefers-color-scheme` unless the host pins one.
 */

import { copy } from "./copy.js";
import { PILLARS, PILLAR_EXPLAIN, PILLAR_MAX, PILLAR_NAMES, PILLAR_SHORT_LABELS, aggregate, asArray, type PillarKey, type Score } from "./score.js";

/** Rendering scale, per the contract. */
export type ChainRuleScale = "inline" | "card" | "hero";
/** Colour scheme: follow the viewer, or pin one. */
export type ChainRuleTheme = "auto" | "light" | "dark";

/** Options for {@link renderChainRule}. */
export interface ChainRuleOptions {
  /** Default `inline`. */
  scale?: ChainRuleScale;
  /** Facts shown when a link is expanded, per pillar. */
  pillarFacts?: Partial<Record<PillarKey, readonly string[]>>;
  /** Default `auto`. */
  theme?: ChainRuleTheme;
  /** Render the labels as expandable buttons (default true where labels are shown). */
  expandable?: boolean;
}

/** Handle returned by {@link renderChainRule}. */
export interface ChainRuleHandle {
  /** The root element that was rendered into. */
  readonly el: HTMLElement;
  /** Re-render with a new score (and optionally new facts) in place, so transitions run. */
  update(score: Score, opts?: Pick<ChainRuleOptions, "pillarFacts">): void;
  /** Expand one pillar's facts, or collapse (`null`). */
  expand(pillar: PillarKey | null): void;
  /** Remove the rendering. */
  destroy(): void;
}

/** A pillar counts as lit when at least half of its evidence is there. */
export const LIT_THRESHOLD = PILLAR_MAX / 2;

/** How many of the five links are lit. */
export function litCount(score: Score): number {
  return asArray(score).filter((v) => v >= LIT_THRESHOLD).length;
}

/** The accessible name of a rendered score. */
export function chainRuleLabel(score: Score): string {
  return copy.ariaLabel(aggregate(score), litCount(score));
}

const STYLE_ID = "dl-chain-style";

/** The stylesheet the renderer injects once per document (exported for SSR and tests). */
export const CHAIN_RULE_CSS = `
.dl-chain{
  --dl-amber-pale:#FFE9B3;--dl-amber-bright:#F4B860;--dl-amber:#E89A3C;--dl-amber-deep:#C77A28;--dl-amber-ember:#8A4A14;
  --dl-bg-deep:#0A0E1A;--dl-bg-elev:#161A26;--dl-ink-cream:#E8E4D9;--dl-ink-muted:#9DA0AD;--dl-ink-faint:#868995;--dl-rule:#2A2F3C;
  --dl-paper:#FAF7F0;--dl-paper-2:#F2EDE0;--dl-ink-deep:#0F1623;--dl-ink-mid:#4A4F5C;--dl-ink-soft:#62666F;--dl-rule-paper:#DCD6C7;
  --dl-ff-sans:'Source Sans 3','Source Sans Pro',-apple-system,BlinkMacSystemFont,'Helvetica Neue',sans-serif;
  --dl-ff-mono:'JetBrains Mono','Berkeley Mono',ui-monospace,Menlo,Consolas,monospace;
  --dl-ff-body:'Source Serif 4','Source Serif Pro',Georgia,serif;
  --dl-glow:244,184,96;
  --dl-lit:var(--dl-amber-deep);--dl-lit-ink:#9A5A1A;--dl-dim:#EADFC6;
  --dl-ink:var(--dl-ink-deep);--dl-ink-2:var(--dl-ink-mid);--dl-ink-3:var(--dl-ink-soft);--dl-hair:var(--dl-rule-paper);
  display:grid;gap:8px;font-family:var(--dl-ff-sans);color:var(--dl-ink);box-sizing:border-box;min-width:0;
}
.dl-chain *,.dl-chain *::before,.dl-chain *::after{box-sizing:border-box}
@media (prefers-color-scheme:dark){
  .dl-chain:not([data-dl-theme="light"]){
    --dl-lit:var(--dl-amber-bright);--dl-lit-ink:var(--dl-amber-bright);--dl-dim:#2A2118;
    --dl-ink:var(--dl-ink-cream);--dl-ink-2:var(--dl-ink-muted);--dl-ink-3:var(--dl-ink-faint);--dl-hair:var(--dl-rule);
  }
}
.dl-chain[data-dl-theme="dark"]{
  --dl-lit:var(--dl-amber-bright);--dl-lit-ink:var(--dl-amber-bright);--dl-dim:#2A2118;
  --dl-ink:var(--dl-ink-cream);--dl-ink-2:var(--dl-ink-muted);--dl-ink-3:var(--dl-ink-faint);--dl-hair:var(--dl-rule);
}
.dl-chain__row{display:grid;grid-template-columns:minmax(0,1fr) auto;align-items:center;gap:16px}
.dl-chain__links{display:grid;grid-template-columns:repeat(5,1fr);gap:6px;height:3px;min-width:0}
.dl-chain__link{display:block;height:100%;background:var(--dl-dim);position:relative;border-radius:1px}
.dl-chain__link::after{content:"";position:absolute;inset:0;border-radius:1px;background:var(--dl-lit);opacity:var(--t);
  box-shadow:0 0 calc(10px * var(--t)) rgba(var(--dl-glow),calc(0.55 * var(--t)))}
.dl-chain__num{font-family:var(--dl-ff-mono);font-size:14px;line-height:1;color:var(--dl-ink-2);font-variant-numeric:tabular-nums;white-space:nowrap}
.dl-chain__num b{font-weight:500;color:var(--dl-ink)}
.dl-chain__labels{display:flex;flex-wrap:wrap;gap:2px 16px;margin:0;padding:0;list-style:none;min-width:0}
.dl-chain__label{all:unset;display:inline-flex;align-items:baseline;gap:6px;min-width:0;padding:3px 0;
  font-family:var(--dl-ff-sans);font-size:14px;font-weight:500;line-height:1.3;color:var(--dl-ink)}
.dl-chain__label b{font-weight:400;font-variant-numeric:tabular-nums;color:var(--dl-ink-2);
  color:color-mix(in oklab,var(--dl-ink-2),var(--dl-lit-ink) calc(100% * var(--t)))}
button.dl-chain__label{cursor:pointer}
button.dl-chain__label:focus-visible{outline:2px solid var(--dl-lit);outline-offset:3px;border-radius:1px}
button.dl-chain__label[aria-expanded="true"] span{text-decoration:underline;text-underline-offset:4px;text-decoration-color:var(--dl-lit)}
.dl-chain__facts{margin:0;padding:10px 0 0;border-top:1px solid var(--dl-hair);font-family:var(--dl-ff-sans);font-size:14px;line-height:1.5;color:var(--dl-ink)}
.dl-chain__facts[hidden]{display:none}
.dl-chain__facts h4{margin:0 0 2px;font-size:14px;font-weight:600;color:var(--dl-ink)}
.dl-chain__facts p{margin:0 0 6px;color:var(--dl-ink-2)}
.dl-chain__facts ul{margin:0;padding:0;list-style:none;display:grid;gap:4px}
.dl-chain__facts li{padding-left:12px;position:relative}
.dl-chain__facts li::before{content:"";position:absolute;left:0;top:.7em;width:6px;height:1px;background:var(--dl-lit)}
.dl-chain--card .dl-chain__links{height:2px}
.dl-chain--card .dl-chain__num{font-size:14px}
.dl-chain--hero{gap:14px}
.dl-chain--hero .dl-chain__links{height:8px;gap:10px}
.dl-chain--hero .dl-chain__link,.dl-chain--hero .dl-chain__link::after{border-radius:2px}
.dl-chain--hero .dl-chain__num{font-size:40px}
.dl-chain--hero .dl-chain__num b{font-weight:400}
.dl-chain--hero .dl-chain__num small{font-size:14px}
@media (prefers-reduced-motion:no-preference){
  .dl-chain--live .dl-chain__link::after,.dl-chain--live .dl-chain__label b{transition:opacity 400ms ease,color 400ms ease}
}
`;

/** Inject the stylesheet into the element's document or shadow root once. */
export function ensureChainRuleStyles(target: Node): void {
  const root = target.getRootNode();
  if (root instanceof ShadowRoot) {
    if (!root.querySelector(`#${STYLE_ID}`)) root.prepend(makeStyle(root.ownerDocument));
    return;
  }
  const doc = target.ownerDocument ?? (root as Document);
  if (doc.getElementById(STYLE_ID)) return;
  doc.head.appendChild(makeStyle(doc));
}

function makeStyle(doc: Document): HTMLStyleElement {
  const style = doc.createElement("style");
  style.id = STYLE_ID;
  style.textContent = CHAIN_RULE_CSS;
  return style;
}

function t(v: number): string {
  return (Math.min(Math.max(v, 0), PILLAR_MAX) / PILLAR_MAX).toFixed(3);
}

let uid = 0;

/** Render the chain rule for `score` into `el`, replacing its contents. */
export function renderChainRule(el: HTMLElement, score: Score, opts: ChainRuleOptions = {}): ChainRuleHandle {
  const doc = el.ownerDocument;
  const scale = opts.scale ?? "inline";
  const showLabels = scale !== "card";
  const expandable = showLabels && (opts.expandable ?? true);
  let facts: Partial<Record<PillarKey, readonly string[]>> = opts.pillarFacts ?? {};
  let current = score;
  let expanded: PillarKey | null = null;
  const id = `dl-chain-${++uid}`;

  ensureChainRuleStyles(el);
  el.replaceChildren();
  el.classList.add("dl-chain", `dl-chain--${scale}`);
  el.setAttribute("role", "group");
  if (opts.theme && opts.theme !== "auto") el.setAttribute("data-dl-theme", opts.theme);
  else el.removeAttribute("data-dl-theme");

  // Links (decorative; the group label and the label row carry the values).
  const links = doc.createElement("div");
  links.className = "dl-chain__links";
  links.setAttribute("aria-hidden", "true");
  const linkEls = PILLARS.map((p) => {
    const i = doc.createElement("i");
    i.className = "dl-chain__link";
    i.dataset["pillar"] = p;
    links.appendChild(i);
    return i;
  });

  // Number, always with "/ 100" except on cards (number only).
  const num = doc.createElement("div");
  num.className = "dl-chain__num";
  const numB = doc.createElement("b");
  num.appendChild(numB);
  if (scale === "hero") {
    const small = doc.createElement("small");
    small.textContent = ` ${copy.outOf}`;
    num.appendChild(small);
  } else if (scale !== "card") {
    num.appendChild(doc.createTextNode(` ${copy.outOf}`));
  }

  // Labels row.
  const labels = doc.createElement("div");
  labels.className = "dl-chain__labels";
  const labelEls: Array<{ el: HTMLElement; value: HTMLElement }> = [];
  const factsEl = doc.createElement("div");
  factsEl.className = "dl-chain__facts";
  factsEl.id = `${id}-facts`;
  factsEl.hidden = true;
  if (showLabels) {
    PILLARS.forEach((p) => {
      const label = doc.createElement(expandable ? "button" : "div");
      label.className = "dl-chain__label";
      label.dataset["pillar"] = p;
      const name = doc.createElement("span");
      name.textContent = PILLAR_SHORT_LABELS[p];
      const value = doc.createElement("b");
      label.append(name, value);
      if (expandable) {
        const b = label as HTMLButtonElement;
        b.type = "button";
        b.setAttribute("aria-expanded", "false");
        b.setAttribute("aria-controls", factsEl.id);
        b.addEventListener("click", () => handle.expand(expanded === p ? null : p));
      }
      labels.appendChild(label);
      labelEls.push({ el: label, value });
    });
  }

  if (scale === "hero") {
    const row = doc.createElement("div");
    row.className = "dl-chain__row";
    row.append(labels, num);
    el.append(links, row);
  } else {
    const row = doc.createElement("div");
    row.className = "dl-chain__row";
    row.append(links, num);
    el.appendChild(row);
    if (showLabels) el.appendChild(labels);
  }
  if (expandable) el.appendChild(factsEl);

  function paint(): void {
    const values = asArray(current);
    el.setAttribute("aria-label", chainRuleLabel(current));
    el.dataset["score"] = String(aggregate(current));
    linkEls.forEach((i, k) => i.style.setProperty("--t", t(values[k]!)));
    numB.textContent = String(aggregate(current));
    labelEls.forEach((l, k) => {
      const p = PILLARS[k]!;
      l.el.style.setProperty("--t", t(values[k]!));
      l.value.textContent = String(values[k]);
      l.el.setAttribute("aria-label", `${PILLAR_NAMES[p]}, ${values[k]} of ${PILLAR_MAX}`);
      l.el.title = PILLAR_NAMES[p];
    });
    if (expanded) renderFacts(expanded);
  }

  function renderFacts(p: PillarKey): void {
    factsEl.replaceChildren();
    const h = doc.createElement("h4");
    h.textContent = copy.factsHeading(PILLAR_NAMES[p], current[p]);
    const what = doc.createElement("p");
    what.textContent = PILLAR_EXPLAIN[p];
    const ul = doc.createElement("ul");
    const list = facts[p] ?? [];
    (list.length ? list : [copy.noFacts]).forEach((f) => {
      const li = doc.createElement("li");
      li.textContent = f;
      ul.appendChild(li);
    });
    factsEl.append(h, what, ul);
  }

  const handle: ChainRuleHandle = {
    el,
    update(next, o) {
      current = next;
      if (o?.pillarFacts) facts = o.pillarFacts;
      paint();
    },
    expand(p) {
      expanded = p;
      labelEls.forEach((l) => l.el.setAttribute("aria-expanded", String(l.el.dataset["pillar"] === p)));
      if (p) {
        renderFacts(p);
        factsEl.hidden = false;
      } else {
        factsEl.hidden = true;
        factsEl.replaceChildren();
      }
    },
    destroy() {
      el.replaceChildren();
      el.classList.remove("dl-chain", `dl-chain--${scale}`, "dl-chain--live");
      el.removeAttribute("role");
      el.removeAttribute("aria-label");
    },
  };

  paint();
  // No motion on first paint; transitions apply to later updates only.
  const arm = (): void => {
    el.classList.add("dl-chain--live");
  };
  const w = doc.defaultView;
  if (w && typeof w.requestAnimationFrame === "function") w.requestAnimationFrame(() => w.requestAnimationFrame(arm));
  else setTimeout(arm, 0);
  return handle;
}
